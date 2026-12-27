//! Talks to SteelSeries Sonar's local web API on its own thread (one plain connection that stays
//! open; WinHTTP, built into Windows, only for the encrypted address GG gives Sonar's out on):
//! lists Sonar's real outputs and switches all its output channels (game, chat, media, aux) to
//! one of them (the mic channel stays as it is). Sonar's address changes every launch, so it
//! is found through GG: `coreProps.json` gives GG's local HTTPS address (self-signed, localhost
//! only), whose `/subApps` reply names Sonar's HTTP address.
//!
//! With "Keep Sonar's devices" on, the thread also checks Sonar and puts the saved arrangement back
//! (`litetray_core::sonar::plan`): the only time the mic channel is set. It asks twice a second
//! while something is going on, and next to never otherwise (see `Pace`).

use litetray_core::lang::{fill, tr};
use litetray_core::headset_switch::{self, Switch};
use litetray_core::http;
use litetray_core::sonar::{self, Device, Saved, OUTPUT_CHANNELS};
use std::cell::RefCell;
use std::io::{BufReader, ErrorKind, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

pub enum Cmd {
    Refresh,
    /// Send every output channel to this device id.
    Set(String),
    /// Sonar's own master volume, 0.0-1.0 (the Windows volume of its devices does nothing).
    SetMaster(f32),
    /// The headset switch: this headset (its name) turned on (true) or off. Moves Sonar's output
    /// to the headset, and back to where it was (`headset_switch::sonar_target`).
    Headset(bool, String),
    /// Keep Sonar's devices as saved (None = stop).
    Keep(Option<Saved>),
    /// Read Sonar's Device Manager into a new save, on top of this older one (`State::saved`).
    Save(Saved),
    /// Something happened that Sonar may move its output or mic on: a device came or went, its own
    /// sound started somewhere else, GG's window came to the front or left it.
    Stir,
    Quit,
}

/// How often Sonar is checked while its devices are kept: about 3 small requests each time.
const KEEP_TICK: Duration = Duration::from_secs(5);

/// How often Sonar is asked which output and mic it uses while it may move, so a switch is shown right away:
/// one request of about a millisecond.
const WATCH_TICK: Duration = Duration::from_millis(500);

/// How long Sonar is watched that closely after something happened, and how often it is checked
/// when nothing did.
const BRISK: Duration = Duration::from_secs(12);
const CALM_TICK: Duration = Duration::from_secs(60);

/// With GG or Sonar not there, the search for them is this much rarer at most.
const SEARCH_MAX: Duration = Duration::from_secs(600);

/// At most one "LiteTray put your list back" notice this often.
const RESTORE_NOTICE_EVERY: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub outputs: Vec<Device>,
    pub current: Option<String>,
    /// Sonar's master volume, 0.0-1.0.
    pub master: Option<f32>,
    /// The output the headset switch just moved Sonar to (its name), for the notice.
    pub moved: Option<String>,
    /// Notices from keeping Sonar's devices (what was put back, new devices).
    pub notices: Vec<String>,
    /// Reply to `Cmd::Save`.
    pub saved: Option<Saved>,
}

/// Starts the worker. `on` gets the state after every refresh or switch; None = Sonar not reachable.
pub fn spawn(on: impl Fn(Option<State>) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("sonar".into())
        .spawn(move || {
            let mut addr: Option<(String, u16)> = None;
            // The output Sonar played through before the headset turned on (its id).
            let mut before: Option<String> = None;
            let mut keeper = Keeper::default();
            let mut pace = Pace::new(crate::paths::dir().join("sonar_watch.txt"));
            loop {
                let cmd = if keeper.saved.is_some() {
                    match rx.recv_timeout(pace.wait(addr.is_some())) {
                        Ok(c) => c,
                        Err(RecvTimeoutError::Timeout) => {
                            if pace.brisk() && gg_in_front() {
                                pace.stir();
                            }
                            // With nothing going on the full check alone does.
                            let mut notices = if pace.brisk() { keeper.watch(&mut addr) } else { Vec::new() };
                            // A switch is shown before the full check, which can take a second.
                            if notices.is_empty() && pace.round_due() {
                                notices = keeper.round(&mut addr);
                                pace.checked(addr.is_some());
                            }
                            if !notices.is_empty() {
                                pace.found();
                            }
                            if !notices.is_empty() {
                                if let Some((host, port)) = addr.clone() {
                                    if let Some(mut s) = read_state(&host, port) {
                                        s.notices = notices;
                                        on(Some(s));
                                    }
                                }
                            }
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    match rx.recv() {
                        Ok(c) => c,
                        Err(_) => break,
                    }
                };
                // Coalesce: only the newest switch matters; a refresh rides along.
                let mut set = None;
                let mut master = None;
                let mut headset = None;
                let mut save = None;
                let mut quit = false;
                let mut only_stirred = true;
                for c in std::iter::once(cmd).chain(rx.try_iter()) {
                    match c {
                        Cmd::Keep(s) => {
                            keeper = Keeper { saved: s, ..Keeper::default() };
                            pace.stir();
                        }
                        Cmd::Stir => {
                            pace.stir();
                            continue;
                        }
                        Cmd::Save(old) => save = Some(old),
                        Cmd::Set(id) => {
                            set = Some(id);
                            headset = None;
                        }
                        Cmd::SetMaster(v) => master = Some(v),
                        Cmd::Headset(on, device) => {
                            headset = Some((on, device));
                            set = None;
                        }
                        Cmd::Refresh => {}
                        Cmd::Quit => quit = true,
                    }
                    only_stirred = false;
                }
                if quit {
                    break;
                }
                if only_stirred {
                    continue;
                }
                if set.is_some() || headset.is_some() {
                    pace.stir();
                }
                let mut state = None;
                let mut moved = None;
                for attempt in 0..2 {
                    if addr.is_none() || attempt == 1 {
                        addr = discover();
                    }
                    let Some((host, port)) = addr.clone() else { break };
                    // The headset switch decides from Sonar's outputs as they are now.
                    if let Some((on, device)) = &headset {
                        let Some(now) = read_state(&host, port) else { continue };
                        let names: Vec<&str> = now.outputs.iter().map(|d| d.name.as_str()).collect();
                        let index = |id: &Option<String>| id.as_ref().and_then(|id| now.outputs.iter().position(|d| &d.id == id));
                        let sw = if *on { Switch::On } else { Switch::Off };
                        let target = headset_switch::sonar_target(sw, device, &names, index(&now.current), index(&before));
                        crate::paths::log(&format!("sonar headset {sw:?} {device}: {:?} -> {:?}", now.current, target.map(|t| &now.outputs[t].name)));
                        if let Some(t) = target {
                            set = Some(now.outputs[t].id.clone());
                            moved = Some(now.outputs[t].name.clone());
                        }
                        before = if *on && target.is_some() { now.current.clone() } else { None };
                        headset = None;
                    }
                    if let Some(id) = &set {
                        for ch in OUTPUT_CHANNELS {
                            let _ = request(&host, port, "PUT", &sonar::redirect_path(ch, id));
                        }
                    }
                    if let Some(v) = master {
                        let _ = request(&host, port, "PUT", &sonar::master_volume_path(v));
                    }
                    if let Some(mut s) = read_state(&host, port) {
                        if let Some(old) = &save {
                            s.saved = request(&host, port, "GET", "/fallbackSettings/lists")
                                .filter(|(c, _)| *c == 200)
                                .map(|(_, b)| Saved::from_lists(&sonar::parse_lists(&b), old))
                                // Empty: the app says Sonar's devices couldn't be read.
                                .or(Some(Saved::default()));
                        }
                        state = Some(s);
                        break;
                    }
                }
                // A move from the panel or the headset switch has its own notice already.
                if let Some(id) = &set {
                    keeper.last[0] = Some(id.clone());
                    keeper.calm = None;
                }
                if let Some(s) = state.as_mut() {
                    s.moved = moved;
                }
                on(state);
            }
        })
        .expect("sonar thread");
    tx
}

/// How often Sonar is asked.
///
/// Sonar says nothing by itself, so a switch only shows by asking. Asking twice a second around the
/// clock was nearly all the processor time LiteTray used, so it does so only while something is
/// going on (`Cmd::Stir`), and otherwise checks now and then. If those checks keep finding switches
/// nothing announced, this PC's Sonar is watched closely all the time, as before, and that is
/// remembered in a file.
struct Pace {
    brisk_until: Instant,
    next_round: Instant,
    /// Switches the rare checks came upon.
    missed: u32,
    always: bool,
    /// Rounds in a row that didn't find Sonar.
    away: u32,
    /// Rounds in a row with nothing going on.
    quiet: u32,
    file: std::path::PathBuf,
}

impl Pace {
    fn new(file: std::path::PathBuf) -> Self {
        let now = Instant::now();
        Self { brisk_until: now + BRISK, next_round: now + KEEP_TICK, missed: 0, always: file.exists(), away: 0, quiet: 0, file }
    }

    fn stir(&mut self) {
        let now = Instant::now();
        // The arrangement is checked as soon as things started moving, and then every few seconds.
        if !self.brisk() {
            self.next_round = now;
        }
        self.brisk_until = now + BRISK;
        (self.away, self.quiet) = (0, 0);
    }

    fn brisk(&self) -> bool {
        self.always || Instant::now() < self.brisk_until
    }

    /// How long to wait before the next look. With no address there is nothing to ask in between.
    fn wait(&self, reachable: bool) -> Duration {
        if self.brisk() && reachable {
            WATCH_TICK
        } else {
            self.next_round.saturating_duration_since(Instant::now()).max(WATCH_TICK)
        }
    }

    fn round_due(&self) -> bool {
        Instant::now() >= self.next_round
    }

    /// A round ran, and Sonar answered or not.
    fn checked(&mut self, reachable: bool) {
        self.away = if reachable { 0 } else { self.away + 1 };
        let tick = match self.away {
            0 if self.brisk() => KEEP_TICK,
            // Rarer once two of these found nothing.
            0 => {
                self.quiet += 1;
                if self.quiet > 2 { CALM_TICK * 2 } else { CALM_TICK }
            }
            n => (KEEP_TICK * 2u32.pow((n - 1).min(10))).min(SEARCH_MAX),
        };
        self.next_round = Instant::now() + tick;
    }

    /// Something had changed in Sonar.
    fn found(&mut self) {
        if self.brisk() {
            return;
        }
        self.missed += 1;
        crate::paths::log(&format!("sonar: moved with nothing to tell it by ({})", self.missed));
        if self.missed >= 2 {
            self.always = true;
            let _ = crate::paths::write_atomic(&self.file, "watched twice a second: its switches can't be told any other way here\n");
        }
        self.stir();
    }
}

/// Keeping Sonar's devices between checks.
#[derive(Default)]
struct Keeper {
    saved: Option<Saved>,
    /// Could the best saved output, and mic, be used at the last check.
    was: [Option<bool>; 2],
    /// New devices already reported (keys).
    told: Vec<String>,
    restore_told: Option<Instant>,
    /// The output and mic Sonar used at the last check, to tell the owner when either moves,
    /// whoever moved it (Sonar's own backup switch is often first).
    last: [Option<String>; 2],
    /// Sonar's device lists and channels, word for word, when a round last found nothing to do.
    /// As long as Sonar answers the same, there still isn't.
    calm: Option<(String, String)>,
}

impl Keeper {
    /// The quick check between rounds: only whether the output or the mic moved.
    fn watch(&mut self, addr: &mut Option<(String, u16)>) -> Vec<String> {
        let Some((host, port)) = addr.clone() else { return Vec::new() };
        if self.last.iter().all(Option::is_none) {
            return Vec::new(); // Nothing to compare with before the first round.
        }
        let get = |path: &str| request(&host, port, "GET", path).filter(|(c, _)| *c == 200).map(|(_, b)| b);
        let Some(red) = get("/classicRedirections") else {
            *addr = None; // The next round looks for Sonar again.
            return Vec::new();
        };
        if self.calm.as_ref().is_some_and(|c| c.1 == red) {
            return Vec::new();
        }
        let red = sonar::parse_redirections(&red);
        let current = ["game", "mic"].map(|ch| red.iter().find(|(c, _)| c == ch).map(|(_, d)| d.clone()));
        if current == self.last {
            return Vec::new();
        }
        let Some(lists) = get("/fallbackSettings/lists") else { return Vec::new() };
        self.calm = None;
        self.switch_notices(&sonar::parse_lists(&lists), current, [false, false])
    }

    /// Notices for an output or mic that isn't the one of the last check (or that LiteTray just
    /// `moved`); the output last, as the last one wins.
    fn switch_notices(&mut self, lists: &[sonar::Entry], current: [Option<String>; 2], moved: [bool; 2]) -> Vec<String> {
        let mut notices = Vec::new();
        for (i, (role, label)) in [("game", "Sonar"), (sonar::MIC_ROLE, tr("Mic"))].into_iter().enumerate().rev() {
            let changed = self.last[i].is_some() && current[i] != self.last[i];
            if changed || moved[i] {
                if let Some(e) = current[i].as_ref().and_then(|id| lists.iter().find(|e| e.role == role && &e.id == id)) {
                    let name = if i == 0 { sonar::short_name(&e.label) } else { sonar::inner_name(&e.label) };
                    notices.push(format!("{label} \u{2192} {}", short(&name)));
                }
            }
        }
        self.last = current;
        notices
    }

    /// One check: puts back what drifted, returns the notices.
    fn round(&mut self, addr: &mut Option<(String, u16)>) -> Vec<String> {
        let Some(saved) = self.saved.clone() else { return Vec::new() };
        // The owner may be arranging Sonar's Device Manager right now: don't fight it.
        if gg_in_front() {
            return Vec::new();
        }
        if addr.is_none() {
            *addr = discover();
        }
        let Some((host, port)) = addr.clone() else { return Vec::new() };
        let get = |path: &str| request(&host, port, "GET", path).filter(|(c, _)| *c == 200).map(|(_, b)| b);
        let (Some(lists), Some(red)) = (get("/fallbackSettings/lists"), get("/classicRedirections")) else {
            *addr = None; // Sonar restarted on another port, or is gone.
            return Vec::new();
        };
        let answer = (lists, red);
        if self.calm.as_ref() == Some(&answer) {
            return Vec::new();
        }
        self.calm = None;
        let lists = sonar::parse_lists(&answer.0);
        let red = sonar::parse_redirections(&answer.1);
        let channel = |ch: &str| red.iter().find(|(c, _)| c == ch).map(|(_, d)| d.as_str());
        let top = |names: &[String], role: &str| names.first().map(|n| lists.iter().any(|e| e.role == role && e.usable() && sonar::key(&e.label) == sonar::key(n)));
        let tops = [top(&saved.outputs, "game"), top(&saved.mics, sonar::MIC_ROLE)];
        let came = |i: usize| self.was[i] == Some(false) && tops[i] == Some(true);
        let now = sonar::Now { lists: &lists, output: channel("game"), mic: channel("mic"), output_came_back: came(0), mic_came_back: came(1) };
        self.was = tops;
        // Notices, least important first: the notice window shows one line, the last one wins.
        let mut notices = Vec::new();
        let mut list_fixed = false;
        let mut moved: [Option<String>; 2] = [None, None];
        let plan = sonar::plan(&saved, &now);
        let calm = plan.is_empty();
        for a in plan {
            crate::paths::log(&format!("sonar keep {a:?}"));
            let mut ok = true;
            for p in sonar::act_paths(&a) {
                ok &= matches!(request(&host, port, "PUT", &p), Some((200, _)));
                // Sonar logs a warning past 3 calls in half a second.
                std::thread::sleep(Duration::from_millis(150));
            }
            match a {
                sonar::Act::Output { id, .. } if ok => moved[0] = Some(id),
                sonar::Act::Mic { id, .. } if ok => moved[1] = Some(id),
                sonar::Act::Output { .. } | sonar::Act::Mic { .. } => {}
                _ => list_fixed |= ok,
            }
        }
        if list_fixed && self.restore_told.is_none_or(|t| t.elapsed() > RESTORE_NOTICE_EVERY) {
            self.restore_told = Some(Instant::now());
            notices.push(tr("Sonar order restored").into());
        }
        for name in sonar::unknown_devices(&saved, &lists) {
            let k = sonar::key(&name);
            if !self.told.contains(&k) {
                self.told.push(k);
                notices.push(fill("New in Sonar: {}", &[&short(&sonar::inner_name(&name))]));
            }
        }
        // The output and the mic: the device used now (after LiteTray's own move, if any).
        let current = [moved[0].clone().or_else(|| now.output.map(str::to_string)), moved[1].clone().or_else(|| now.mic.map(str::to_string))];
        notices.extend(self.switch_notices(&lists, current, [moved[0].is_some(), moved[1].is_some()]));
        self.calm = calm.then_some(answer);
        notices
    }
}

/// A device name cut to fit the one-line notice.
fn short(name: &str) -> String {
    const MAX: usize = 22;
    if name.chars().count() <= MAX {
        name.to_string()
    } else {
        format!("{}\u{2026}", name.chars().take(MAX - 1).collect::<String>().trim_end())
    }
}

/// SteelSeries GG (where Sonar's Device Manager is) is the window in front.
pub fn gg_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    // The list of every process is slow to get: only for one that won't say its name itself, and
    // once while it stays in front.
    thread_local!(static REFUSED: RefCell<(u32, bool)> = const { RefCell::new((0, false)) });
    let is_gg = |n: &str| n.to_lowercase().starts_with("steelseriesgg");
    if pid == 0 {
        return false;
    }
    if let Some(p) = crate::audio::exe_path(pid) {
        return is_gg(p.rsplit('\\').next().unwrap_or(&p));
    }
    REFUSED.with_borrow_mut(|r| {
        if r.0 != pid {
            *r = (pid, crate::audio::process_name(pid).is_some_and(|n| is_gg(&n)));
        }
        r.1
    })
}

fn read_state(host: &str, port: u16) -> Option<State> {
    let (code, devices) = request(host, port, "GET", "/audioDevices?onlyConnected=true")?;
    if code != 200 {
        return None;
    }
    let (code, redirections) = request(host, port, "GET", "/classicRedirections")?;
    if code != 200 {
        return None;
    }
    let r = sonar::parse_redirections(&redirections);
    let master = request(host, port, "GET", "/volumeSettings/classic").filter(|(c, _)| *c == 200).and_then(|(_, b)| sonar::parse_master_volume(&b));
    Some(State { outputs: sonar::parse_outputs(&devices), current: sonar::current_output(&r).map(str::to_string), master, moved: None, notices: Vec::new(), saved: None })
}

/// Sonar's (host, port), via GG.
fn discover() -> Option<(String, u16)> {
    let props = std::fs::read_to_string(r"C:\ProgramData\SteelSeries\GG\coreProps.json").ok()?;
    let key = "\"ggEncryptedAddress\":";
    let i = props.find(key)? + key.len();
    let gg: String = props[i..].trim_start().trim_start_matches('"').chars().take_while(|c| *c != '"').collect();
    let (host, port) = split_host(&gg)?;
    // The process for the question is only worth starting when GG is there to answer it.
    let at = (host.as_str(), port).to_socket_addrs().ok()?.next()?;
    drop(TcpStream::connect_timeout(&at, Duration::from_secs(1)).ok()?);
    let url = sonar::sonar_address(&crate::apart::ask_gg(&host, port, "/subApps")?)?;
    split_host(url.trim_start_matches("http://").trim_end_matches('/'))
}

fn split_host(s: &str) -> Option<(String, u16)> {
    let (h, p) = s.rsplit_once(':')?;
    Some((h.to_string(), p.parse().ok()?))
}

/// One HTTP request to Sonar: (status, body).
fn request(host: &str, port: u16, verb: &str, path: &str) -> Option<(u32, String)> {
    // The connection to Sonar, and the address it goes to.
    thread_local!(static OPEN: RefCell<Option<(String, u16, BufReader<TcpStream>)>> = const { RefCell::new(None) });
    let text = http::request_text(verb, host, port, path);
    OPEN.with_borrow_mut(|open| {
        let kept = open.take().filter(|(h, p, _)| h == host && *p == port).map(|o| o.2);
        let fresh = kept.is_none();
        let mut conn = match kept {
            Some(c) => c,
            None => connect(host, port)?,
        };
        let mut reply = ask(&mut conn, &text);
        // Sonar closes a connection that was quiet for long: then once more on a new one. That is
        // safe, as every request reads or sets a whole value. A new one wouldn't cure a timeout.
        if !fresh && reply.as_ref().is_err_and(|e| !matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)) {
            conn = connect(host, port)?;
            reply = ask(&mut conn, &text);
        }
        let reply = reply.ok()?;
        if reply.keep {
            *open = Some((host.to_string(), port, conn));
        }
        Some((reply.code, reply.body))
    })
}

fn connect(host: &str, port: u16) -> Option<BufReader<TcpStream>> {
    let at = (host, port).to_socket_addrs().ok()?.next()?;
    let s = TcpStream::connect_timeout(&at, Duration::from_secs(2)).ok()?;
    let _ = s.set_nodelay(true);
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(3))).ok()?;
    Some(BufReader::new(s))
}

fn ask(conn: &mut BufReader<TcpStream>, text: &str) -> std::io::Result<http::Reply> {
    conn.get_mut().write_all(text.as_bytes())?;
    http::read_reply(conn)
}

/// GG's own address over HTTPS, in the process `apart` starts for it. Its certificate is
/// self-signed, so it isn't checked, and nothing but this PC is ever asked this way.
pub(crate) fn ask_gg(host: &str, port: u16, path: &str) -> Option<String> {
    if host != "127.0.0.1" && host != "localhost" {
        return None;
    }
    request_https(host, port, "GET", path).filter(|(code, _)| *code == 200).map(|(_, body)| body)
}

fn request_https(host: &str, port: u16, verb: &str, path: &str) -> Option<(u32, String)> {
    unsafe {
        let session = WinHttpOpen(w!("LiteTray"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 2000, 2000, 3000, 3000);
        let out = (|| {
            let conn = WinHttpConnect(session, &HSTRING::from(host), port, 0);
            if conn.is_null() {
                return None;
            }
            let req = WinHttpOpenRequest(conn, &HSTRING::from(verb), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE);
            let result = (|| {
                if req.is_null() {
                    return None;
                }
                let ignore: u32 = 0x100 | 0x200 | 0x1000 | 0x2000; // unknown CA, wrong usage, CN, date
                let _ = WinHttpSetOption(Some(req), WINHTTP_OPTION_SECURITY_FLAGS, Some(&ignore.to_le_bytes()));
                WinHttpSendRequest(req, None, None, 0, 0, 0).ok()?;
                WinHttpReceiveResponse(req, std::ptr::null_mut()).ok()?;
                let mut code: u32 = 0;
                let mut size = 4u32;
                WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut size, std::ptr::null_mut()).ok()?;
                let mut body = Vec::new();
                let mut buf = [0u8; 8192];
                loop {
                    let mut n = 0u32;
                    if WinHttpReadData(req, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).is_err() || n == 0 {
                        break;
                    }
                    body.extend_from_slice(&buf[..n as usize]);
                }
                Some((code, String::from_utf8_lossy(&body).into_owned()))
            })();
            if !req.is_null() {
                let _ = WinHttpCloseHandle(req);
            }
            let _ = WinHttpCloseHandle(conn);
            result
        })();
        let _ = WinHttpCloseHandle(session);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonar_is_asked_often_only_while_something_goes_on() {
        let file = std::env::temp_dir().join(format!("litetray-pace-{}.txt", std::process::id()));
        let mut p = Pace::new(file.clone());
        assert_eq!(p.wait(true), WATCH_TICK);
        let calm = |p: &mut Pace| {
            p.brisk_until = Instant::now();
            p.checked(true);
        };
        calm(&mut p);
        assert!(p.wait(true) > CALM_TICK - Duration::from_secs(1) && !p.round_due());
        p.stir();
        assert!(p.wait(true) == WATCH_TICK && p.round_due());
        // Not there: asked for less and less often, until something happens.
        for _ in 0..12 {
            p.checked(false);
        }
        assert!(p.wait(false) > SEARCH_MAX - Duration::from_secs(1));
        p.stir();
        p.checked(false);
        assert!(p.wait(false) <= KEEP_TICK);
        // Switches that come out of nowhere twice: watched all the time, also after a restart.
        calm(&mut p);
        p.found();
        assert!(!p.always);
        calm(&mut p);
        p.found();
        calm(&mut p);
        assert!(p.wait(true) == WATCH_TICK && Pace::new(file.clone()).always);
        let _ = std::fs::remove_file(file);
    }
}
