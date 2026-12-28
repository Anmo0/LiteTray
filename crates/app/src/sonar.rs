//! Talks to SteelSeries Sonar's local web API on its own thread (one plain connection that stays
//! open; WinHTTP, built into Windows, only for the encrypted address GG gives Sonar's out on):
//! lists Sonar's real outputs and switches all its output channels (game, chat, media, aux) to
//! one of them (the mic channel stays as it is). Sonar's address changes every launch, so it
//! is found through GG: `coreProps.json` gives GG's local HTTPS address (self-signed, localhost
//! only), whose `/subApps` reply names Sonar's HTTP address.
//!
//! With "Keep Sonar's devices" on, the thread also checks Sonar and puts the saved arrangement back
//! (`litetray_core::sonar::plan`): the only time the mic channel is set. Sonar tells of its own
//! moves (`Ear`), and Windows of its sound starting elsewhere (`Cmd::Stir`): it is looked at right
//! then. Until Sonar has shown on this PC that it does tell, and wherever it doesn't, it is asked
//! twice a second as well (`Trust`).

use litetray_core::lang::{fill, tr};
use litetray_core::headset_switch::{self, Switch};
use litetray_core::http;
use litetray_core::sonar::{self, Device, Saved, OUTPUT_CHANNELS};
use litetray_core::ws::{self, Frame};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, ErrorKind, Write};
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
    /// Mute or unmute Sonar's classic master.
    SetMasterMute(bool),
    /// Read Sonar's current classic master mute state, flip it, and report the new state.
    ToggleMasterMute,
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
    /// Sonar said that something moved.
    Told,
    /// Sonar closed the connection it tells on (its number): it ended, or starts anew.
    Deaf(u32),
    Quit,
}

/// How often Sonar's devices are checked while they are kept: 2 small requests each time.
const KEEP_TICK: Duration = Duration::from_secs(5);

/// How often Sonar is asked which output and mic it uses, for a switch that nothing announces: one
/// request, and its answer is only compared with the last one (`Keeper::watch`).
const WATCH_TICK: Duration = Duration::from_millis(500);

/// The same two once Sonar has shown that it announces its moves here (`Trust`).
const TRUST_WATCH: Duration = Duration::from_secs(30);
const TRUST_KEEP: Duration = Duration::from_secs(120);

/// Something happened: Sonar is looked at at once, and its devices are checked when it had this
/// long to settle (it often says the same thing dozens of times).
const SETTLE: Duration = Duration::from_millis(200);

/// GG or Sonar not there: looked for every `KEEP_TICK` this many times, and then only when a
/// program of SteelSeries' started, or this much later.
const SEARCHES: u32 = 24;
const SEARCH_MAX: Duration = Duration::from_secs(120);

/// At most one "LiteTray put your list back" notice this often.
const RESTORE_NOTICE_EVERY: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub outputs: Vec<Device>,
    pub current: Option<String>,
    /// Sonar's master volume, 0.0-1.0.
    pub master: Option<f32>,
    /// Sonar's classic master mute state.
    #[serde(default)]
    pub master_muted: Option<bool>,
    /// Set only in reply to `Cmd::ToggleMasterMute`, so the app shows the mute notice.
    #[serde(default)]
    pub mute_toggled: Option<bool>,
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
    let own = tx.clone();
    std::thread::Builder::new()
        .name("sonar".into())
        .spawn(move || {
            let mut ear = Ear::new(own);
            let mut addr: Option<(String, u16)> = None;
            // The output Sonar played through before the headset turned on (its id).
            let mut before: Option<String> = None;
            let mut keeper = Keeper::default();
            let mut pace = Pace::new(Trust::load(crate::paths::dir().join("sonar_watch.txt")));
            loop {
                let cmd = if keeper.saved.is_some() {
                    match rx.recv_timeout(pace.wait(addr.is_some())) {
                        Ok(c) => c,
                        Err(RecvTimeoutError::Timeout) => {
                            let mut found = false;
                            let mut notices = if pace.watch_due() { keeper.watch(&mut addr, &mut found) } else { Vec::new() };
                            // A switch is shown before the full check, which can take a second.
                            if notices.is_empty() && pace.round_due() {
                                if addr.is_some() || pace.worth_a_search() {
                                    notices = keeper.round(&mut addr, &mut found);
                                }
                                pace.checked(addr.is_some());
                            }
                            ear.listen(addr.as_ref());
                            pace.looked(found, ear.open.is_some());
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
                let mut master_mute = None;
                let mut toggle_mute = false;
                let mut headset = None;
                let mut save = None;
                let mut quit = false;
                let mut only_stirred = true;
                for c in std::iter::once(cmd).chain(rx.try_iter()) {
                    match c {
                        Cmd::Keep(s) => {
                            keeper = Keeper { saved: s, ..Keeper::default() };
                            if keeper.saved.is_none() {
                                ear.listen(None);
                            }
                            pace.stir();
                        }
                        Cmd::Stir => {
                            pace.stir();
                            continue;
                        }
                        Cmd::Told => {
                            pace.told();
                            continue;
                        }
                        Cmd::Deaf(n) => {
                            // Not one that LiteTray itself closed for another.
                            if n == ear.n {
                                ear.listen(None);
                                pace.stir();
                            }
                            continue;
                        }
                        Cmd::Save(old) => save = Some(old),
                        Cmd::Set(id) => {
                            set = Some(id);
                            headset = None;
                        }
                        Cmd::SetMaster(v) => master = Some(v),
                        Cmd::SetMasterMute(m) => {
                            master_mute = Some(m);
                            toggle_mute = false;
                        }
                        Cmd::ToggleMasterMute => {
                            toggle_mute = !toggle_mute;
                            master_mute = None;
                        }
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
                let mut state = None;
                let mut moved = None;
                let mut mute_toggled = None;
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
                    if toggle_mute {
                        let cur = request(&host, port, "GET", "/volumeSettings/classic")
                            .filter(|(c, _)| *c == 200)
                            .and_then(|(_, b)| sonar::parse_master_muted(&b))
                            .unwrap_or(false);
                        let next = !cur;
                        if matches!(request(&host, port, "PUT", &sonar::master_mute_path(next)), Some((200, _))) {
                            mute_toggled = Some(next);
                        }
                    } else if let Some(m) = master_mute {
                        let _ = request(&host, port, "PUT", &sonar::master_mute_path(m));
                    }
                    if let Some(mut s) = read_state(&host, port) {
                        if let Some(old) = &save {
                            s.saved = request(&host, port, "GET", "/fallbackSettings/lists")
                                .filter(|(c, _)| *c == 200)
                                .map(|(_, b)| Saved::from_lists(&sonar::parse_lists(&b), old))
                                // Empty: the app says Sonar's devices couldn't be read.
                                .or(Some(Saved::default()));
                        }
                        s.mute_toggled = mute_toggled;
                        state = Some(s);
                        break;
                    }
                }
                // A move from the panel or the headset switch has its own notice already.
                if let Some(id) = &set {
                    keeper.last[0] = Some(id.clone());
                    keeper.calm = None;
                    keeper.seen.clear();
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

/// Whether Sonar announces here what it does. Nobody documents it, so it has to show it: only after
/// `ENOUGH` moves that it told of, and none that it didn't, is it asked less than twice a second.
/// One move that came unannounced (another program can move Sonar, and Sonar doesn't repeat that)
/// and it is asked twice a second on this PC for good. Kept in a file.
struct Trust {
    told_of: u32,
    never: bool,
    /// A move was found and Sonar hasn't said so yet: until when it may, and whether something else
    /// explains it.
    open: Option<(Instant, bool)>,
    /// When the last one counted: one move can be seen twice, in the outputs and in the lists.
    counted: Option<Instant>,
    file: std::path::PathBuf,
}

const ENOUGH: u32 = 4;

/// Sonar's word and the move it is about are this close together.
const TOGETHER: Duration = Duration::from_secs(3);

impl Trust {
    fn load(file: std::path::PathBuf) -> Self {
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        let told_of = kept.trim().strip_prefix("announced ").and_then(|n| n.parse().ok()).unwrap_or(0);
        Self { told_of, never: kept.starts_with("ask"), open: None, counted: None, file }
    }

    fn earned(&self) -> bool {
        !self.never && self.told_of >= ENOUGH
    }

    /// Something had changed in Sonar. `told`: it said so just before; `explained`: something else
    /// that LiteTray was told of can be the reason.
    fn found(&mut self, told: bool, explained: bool) {
        if told {
            self.count();
        } else {
            self.open = Some((Instant::now() + TOGETHER, explained));
        }
    }

    /// Sonar said something: about the move that was just found, if there is one.
    fn told(&mut self) {
        if self.open.take().is_some() {
            self.count();
        }
    }

    fn count(&mut self) {
        self.open = None;
        let again = self.counted.replace(Instant::now()).is_some_and(|t| t.elapsed() < TOGETHER);
        if !again && !self.never && self.told_of < ENOUGH {
            self.told_of += 1;
            self.keep(&format!("announced {}\n", self.told_of));
        }
    }

    /// Nothing came for the move that was found. `listening`: it could have.
    fn settle(&mut self, listening: bool) {
        let Some((until, explained)) = self.open else { return };
        if Instant::now() < until {
            return;
        }
        self.open = None;
        if listening && !explained && !self.never {
            self.never = true;
            self.keep("ask twice a second: Sonar moved here without saying so\n");
        }
    }

    fn keep(&self, text: &str) {
        crate::paths::log(&format!("sonar watch: {}", text.trim()));
        let _ = crate::paths::write_atomic(&self.file, text);
    }
}

/// When Sonar is looked at next.
struct Pace {
    watch: Instant,
    round: Instant,
    trust: Trust,
    /// Sonar's word is enough for now: it earned it, its line is open and GG's window, where
    /// Sonar is moved by hand, isn't in front.
    easy: bool,
    /// When Sonar, and when something else, last said something.
    said: Option<Instant>,
    stirred: Option<Instant>,
    /// Rounds in a row that didn't find Sonar.
    away: u32,
    /// The last search, and the processes that ran then.
    searched: Instant,
    ran: Vec<u32>,
}

impl Pace {
    fn new(trust: Trust) -> Self {
        let now = Instant::now();
        Self { watch: now + WATCH_TICK, round: now + KEEP_TICK, trust, easy: false, said: None, stirred: Some(now), away: 0, searched: now, ran: Vec::new() }
    }

    /// Something happened that Sonar may have moved on.
    fn stir(&mut self) {
        self.stirred = Some(Instant::now());
        self.look_now();
    }

    /// Sonar said that something moved.
    fn told(&mut self) {
        self.said = Some(Instant::now());
        self.trust.told();
        self.look_now();
    }

    fn look_now(&mut self) {
        let now = Instant::now();
        self.watch = now;
        self.round = self.round.min(now + SETTLE);
        self.away = 0;
    }

    /// How long to wait before the next look. With no address there is nothing to ask in between.
    fn wait(&self, reachable: bool) -> Duration {
        let next = if reachable { self.watch.min(self.round) } else { self.round };
        next.saturating_duration_since(Instant::now())
    }

    fn watch_due(&self) -> bool {
        Instant::now() >= self.watch
    }

    fn round_due(&self) -> bool {
        Instant::now() >= self.round
    }

    /// A round ran, and Sonar answered or not.
    fn checked(&mut self, reachable: bool) {
        self.away = if reachable { 0 } else { self.away.saturating_add(1) };
        self.round = Instant::now() + if self.easy { TRUST_KEEP } else { KEEP_TICK };
    }

    /// Sonar was looked at. `found`: something had changed; `listening`: its line is open.
    fn looked(&mut self, found: bool, listening: bool) {
        let recent = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < TOGETHER);
        self.trust.settle(listening);
        if found {
            // After the PC slept, word of what happened meanwhile may come late or never.
            let slept = self.watch.elapsed() > TRUST_WATCH;
            self.trust.found(recent(self.said), slept || recent(self.stirred) || gg_in_front());
        }
        // Right after some news things may still be moving.
        self.easy = self.trust.earned() && self.trust.open.is_none() && listening && !recent(self.said) && !recent(self.stirred) && !gg_in_front();
        let now = Instant::now();
        let next = now + if self.easy { TRUST_WATCH } else { WATCH_TICK };
        // A round alone doesn't put the next look off.
        self.watch = if self.watch <= now { next } else { self.watch.min(next) };
        if !self.easy {
            self.round = self.round.min(now + KEEP_TICK);
        }
    }

    /// Asking GG where Sonar is takes a process of its own. When that found nothing for a while it
    /// waits for something of SteelSeries' to start.
    fn worth_a_search(&mut self) -> bool {
        let now = crate::keeper::pids();
        let news = now.iter().any(|&p| self.ran.binary_search(&p).is_err() && crate::audio::exe_path(p).is_some_and(|e| of_steelseries(&e)));
        self.ran = now;
        if news {
            self.away = 0;
        }
        let yes = self.away < SEARCHES || self.searched.elapsed() > SEARCH_MAX;
        if yes {
            self.searched = Instant::now();
        }
        yes
    }
}

/// An exe (name or path) of SteelSeries': GG or Sonar's engine.
pub(crate) fn of_steelseries(exe: &str) -> bool {
    exe.rsplit('\\').next().unwrap_or(exe).to_ascii_lowercase().starts_with("steelseries")
}

/// Listens to what Sonar tells its own window: that it moved an output or the mic by itself, or
/// that a device came, went, or (a wireless headset) turned on or off. Not everything: it doesn't
/// repeat what it was told to do over its web API. The thread sleeps until Sonar says something.
struct Ear {
    tx: Sender<Cmd>,
    open: Option<(String, u16, TcpStream)>,
    /// This Sonar doesn't take it, or closed it just now: tried again a little later.
    again: Option<Instant>,
    /// Which connection this is.
    n: u32,
}

impl Ear {
    fn new(tx: Sender<Cmd>) -> Self {
        Self { tx, open: None, again: None, n: 0 }
    }

    /// Listens at this address from now on (None: no more).
    fn listen(&mut self, addr: Option<&(String, u16)>) {
        if self.open.as_ref().map(|o| (&o.0, o.1)) == addr.map(|a| (&a.0, a.1)) {
            return;
        }
        if let Some((_, _, s)) = self.open.take() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        let Some((host, port)) = addr else { return };
        if self.again.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.again = Some(Instant::now() + Duration::from_secs(30));
        self.open = self.start(host, *port).map(|s| (host.clone(), *port, s));
        crate::paths::log(&format!("sonar tells of its moves: {}", self.open.is_some()));
    }

    fn start(&mut self, host: &str, port: u16) -> Option<TcpStream> {
        let mut conn = connect(host, port)?;
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        conn.get_mut().write_all(ws::greeting(host, port, "/sock", clock.to_le_bytes()).as_bytes()).ok()?;
        if !http::switched(&mut conn).ok()? {
            return None;
        }
        conn.get_ref().set_read_timeout(None).ok()?;
        let ours = conn.get_ref().try_clone().ok()?;
        self.n += 1;
        let (tx, n) = (self.tx.clone(), self.n);
        std::thread::Builder::new()
            .name("sonar-tells".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                hear(&mut conn, &tx);
                let _ = tx.send(Cmd::Deaf(n));
            })
            .ok()?;
        Some(ours)
    }
}

/// Until the connection ends.
fn hear(conn: &mut BufReader<TcpStream>, tx: &Sender<Cmd>) {
    while let Ok(frame) = ws::read_frame(conn) {
        let ok = match frame {
            Frame::Text(m) if sonar::tells_of_a_move(&String::from_utf8_lossy(&m)) => tx.send(Cmd::Told).is_ok(),
            Frame::Ping(m) => conn.get_mut().write_all(&ws::pong(&m)).is_ok(),
            Frame::Close => false,
            _ => true,
        };
        if !ok {
            break;
        }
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
    /// The bytes of the last answer `watch` went through.
    seen: Vec<u8>,
}

impl Keeper {
    /// The quick check between rounds: only whether the output or the mic moved (`found`).
    fn watch(&mut self, addr: &mut Option<(String, u16)>, found: &mut bool) -> Vec<String> {
        let Some((host, port)) = addr.clone() else { return Vec::new() };
        if self.last.iter().all(Option::is_none) {
            return Vec::new(); // Nothing to compare with before the first round.
        }
        let get = |path: &str| request(&host, port, "GET", path).filter(|(c, _)| *c == 200).map(|(_, b)| b);
        let red = match ask_again(&host, port, "/classicRedirections", &mut self.seen) {
            Some(None) => return Vec::new(),
            Some(Some((200, red))) => red,
            _ => {
                self.seen.clear();
                *addr = None; // The next round looks for Sonar again.
                return Vec::new();
            }
        };
        if self.calm.as_ref().is_some_and(|c| c.1 == red) {
            return Vec::new();
        }
        let red = sonar::parse_redirections(&red);
        let current = ["game", "mic"].map(|ch| red.iter().find(|(c, _)| c == ch).map(|(_, d)| d.clone()));
        if current == self.last {
            return Vec::new();
        }
        *found = true;
        let Some(lists) = get("/fallbackSettings/lists") else {
            self.seen.clear();
            return Vec::new();
        };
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
    /// `found`: Sonar isn't as it was at the last one.
    fn round(&mut self, addr: &mut Option<(String, u16)>, found: &mut bool) -> Vec<String> {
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
        *found = self.calm.take().is_some();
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
    let vol_json = request(host, port, "GET", "/volumeSettings/classic").filter(|(c, _)| *c == 200).map(|(_, b)| b);
    let master = vol_json.as_deref().and_then(sonar::parse_master_volume);
    let master_muted = vol_json.as_deref().and_then(sonar::parse_master_muted);
    Some(State { outputs: sonar::parse_outputs(&devices), current: sonar::current_output(&r).map(str::to_string), master, master_muted, mute_toggled: None, moved: None, notices: Vec::new(), saved: None })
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
    exchange(host, port, &http::request_text(verb, host, port, path), |conn| {
        let r = http::read_reply(conn)?;
        Ok(((r.code, r.body), r.keep))
    })
}

/// The same for a GET that is asked over and over: `Some(None)` when the answer is, byte for byte,
/// the one in `seen`, which takes a third less than reading it.
fn ask_again(host: &str, port: u16, path: &str, seen: &mut Vec<u8>) -> Option<Option<(u32, String)>> {
    let (answer, now) = exchange(host, port, &http::request_text("GET", host, port, path), |conn| {
        let at_hand = conn.fill_buf()?;
        let all = at_hand.len();
        let body = http::after_headers(at_hand).unwrap_or_default();
        if !body.is_empty() && body == &seen[..] {
            conn.consume(all);
            return Ok(((None, None), true));
        }
        let body = body.to_vec();
        let r = http::read_reply(conn)?;
        // Only an answer that came in one piece can be compared next time.
        let whole = body.len() == r.body.len() || body.ends_with(b"\r\n0\r\n\r\n");
        Ok(((Some((r.code, r.body)), Some(if whole { body } else { Vec::new() })), r.keep))
    })?;
    if let Some(now) = now {
        *seen = now;
    }
    Some(answer)
}

/// Sends `text` over the connection to Sonar and has `read` take the reply; it says whether the
/// connection stays.
fn exchange<T>(host: &str, port: u16, text: &str, read: impl Fn(&mut BufReader<TcpStream>) -> std::io::Result<(T, bool)>) -> Option<T> {
    // The connection to Sonar, and the address it goes to.
    thread_local!(static OPEN: RefCell<Option<(String, u16, BufReader<TcpStream>)>> = const { RefCell::new(None) });
    let ask = |conn: &mut BufReader<TcpStream>| {
        conn.get_mut().write_all(text.as_bytes())?;
        read(conn)
    };
    OPEN.with_borrow_mut(|open| {
        let kept = open.take().filter(|(h, p, _)| h == host && *p == port).map(|o| o.2);
        let fresh = kept.is_none();
        let mut conn = match kept {
            Some(c) => c,
            None => connect(host, port)?,
        };
        let mut reply = ask(&mut conn);
        // Sonar closes a connection that was quiet for long: then once more on a new one. That is
        // safe, as every request reads or sets a whole value. A new one wouldn't cure a timeout.
        if !fresh && reply.as_ref().is_err_and(|e| !matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)) {
            conn = connect(host, port)?;
            reply = ask(&mut conn);
        }
        let (reply, keep) = reply.ok()?;
        if keep {
            *open = Some((host.to_string(), port, conn));
        }
        Some(reply)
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

    fn trust(name: &str) -> Trust {
        let file = std::env::temp_dir().join(format!("litetray-trust-{name}-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&file);
        Trust::load(file)
    }

    #[test]
    fn sonar_is_asked_twice_a_second_until_it_has_shown_that_it_tells() {
        let mut p = Pace::new(trust("shows"));
        fn look(p: &mut Pace, found: bool, listening: bool) {
            p.watch = p.watch.min(Instant::now());
            p.looked(found, listening);
        }
        let soon = |p: &Pace| p.wait(true) <= WATCH_TICK;
        for n in 0..ENOUGH {
            look(&mut p, false, true);
            assert!(soon(&p) && !p.trust.earned(), "after {n}");
            p.trust.counted = None;
            // Its word comes just before the move is seen, or just after.
            if n % 2 == 0 {
                p.told();
                assert!(p.wait(true).is_zero());
                look(&mut p, true, true);
                // The same move, seen in the lists too.
                look(&mut p, true, true);
                assert_eq!(p.trust.told_of, n + 1);
            } else {
                p.said = None;
                look(&mut p, true, true);
                p.told();
            }
        }
        assert!(p.trust.earned() && Trust::load(p.trust.file.clone()).earned());
        // Right after the news it is still watched closely, and then no more.
        look(&mut p, false, true);
        assert!(soon(&p));
        (p.said, p.stirred) = (None, None);
        look(&mut p, false, true);
        p.checked(true);
        assert!(p.wait(true) > WATCH_TICK * 4);
        // Not without its line, and at once when something happens.
        assert!(p.round.saturating_duration_since(Instant::now()) > KEEP_TICK);
        look(&mut p, false, false);
        assert!(soon(&p) && p.round.saturating_duration_since(Instant::now()) <= KEEP_TICK);
        look(&mut p, false, true);
        p.stir();
        assert!(p.wait(true).is_zero());
        // One that came unannounced: closely again from then on.
        (p.said, p.stirred) = (None, None);
        look(&mut p, true, true);
        assert!(soon(&p) && !p.easy);
        // A check of the lists in between doesn't put the next look off.
        p.watch = Instant::now() + WATCH_TICK / 2;
        p.looked(false, true);
        assert!(p.wait(true) <= WATCH_TICK / 2);
        let _ = std::fs::remove_file(&p.trust.file);
    }

    #[test]
    fn a_move_that_came_unannounced_ends_the_trust_for_good() {
        let mut t = trust("ends");
        (t.told_of, t.never) = (ENOUGH, false);
        let late = |t: &mut Trust| t.open = t.open.map(|(_, e)| (Instant::now(), e));
        // One that something else explains doesn't, nor one while its line was closed.
        for (explained, listening) in [(true, true), (false, false)] {
            t.found(false, explained);
            t.settle(listening);
            assert!(t.open.is_some(), "it may still say so");
            late(&mut t);
            t.settle(listening);
            assert!(t.earned() && t.open.is_none());
        }
        t.found(false, false);
        late(&mut t);
        t.settle(true);
        t.count();
        assert!(!t.earned() && !Trust::load(t.file.clone()).earned() && Trust::load(t.file.clone()).never);
        let _ = std::fs::remove_file(&t.file);
    }

    #[test]
    fn gg_is_asked_less_when_sonar_stays_away() {
        let mut p = Pace::new(trust("away"));
        assert!(p.worth_a_search());
        for _ in 0..SEARCHES {
            p.checked(false);
        }
        assert!(!p.worth_a_search() && p.wait(false) <= KEEP_TICK);
        p.stir();
        assert!(p.worth_a_search());
    }

    /// One connection to a server like Sonar.
    fn answer_like_sonar(s: TcpStream) {
        let (mut c, mut asked, mut n) = (BufReader::new(s), String::new(), 0);
        while c.read_line(&mut asked).is_ok_and(|k| k > 0) {
            if !asked.ends_with("\r\n\r\n") {
                continue;
            }
            if asked.contains("/sock") {
                let told = br#"{"event":"SONAR_EVENT_REDIRECTION_STATUS_UPDATE","data":null}"#;
                let volume = br#"{"event":"SONAR_EVENT_VOLUME_DATA"}"#;
                c.get_mut().write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n").unwrap();
                for m in [&volume[..], &told[..]] {
                    c.get_mut().write_all(&[&[0x81, m.len() as u8], m].concat()).unwrap();
                }
                return;
            }
            n += 1;
            let body = if n < 3 { "[1]" } else { "[2]" };
            // The date in the headers changes, the answer doesn't.
            c.get_mut().write_all(format!("HTTP/1.1 200 OK\r\nDate: {n}\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{body}\r\n0\r\n\r\n").as_bytes()).unwrap();
            asked.clear();
        }
    }

    #[test]
    fn its_word_is_heard_and_the_same_answer_is_recognized() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming() {
                std::thread::spawn(move || answer_like_sonar(s.unwrap()));
            }
        });
        let mut seen = Vec::new();
        let mut again = || ask_again("127.0.0.1", port, "/x", &mut seen).unwrap();
        assert_eq!(again(), Some((200, "[1]".into())));
        assert_eq!(again(), None);
        assert_eq!(again(), Some((200, "[2]".into())));
        assert_eq!(again(), None);
        let (tx, rx) = channel();
        let mut ear = Ear::new(tx);
        ear.listen(Some(&("127.0.0.1".into(), port)));
        assert!(ear.open.is_some());
        let next = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(next(), Cmd::Told) && matches!(next(), Cmd::Deaf(1)));
        assert!(rx.try_recv().is_err());
    }
}
