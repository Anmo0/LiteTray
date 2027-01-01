//! LiteTray is two processes. The one that is always there has the tray icon, the taskbar strip,
//! the hotkeys, the notices and everything that watches something; it never loads the UI library.
//! The windows (the menu, the cards, the Pomodoro's controls, Settings) live in a second one, the
//! same exe started with `--windows`. It comes when the mouse rests on the tray icon or the strip,
//! or at the latest with the click, and goes shortly after the last window closed, so all that
//! windows need (most of what LiteTray used to hold in memory all day) goes back to Windows.
//!
//! They talk in lines of JSON over the second one's input and output. Down go `Shown` (all that
//! a window can show) and `Open`; up go `Act`s, what the user did. The app's methods are the same in
//! both: one that changes something hands it up with `tell` when it runs beside the windows, and one
//! that refreshes a window sends `Shown` down when it runs in the resident process.

use crate::*;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, OnceCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// How the second process is started.
pub(crate) const WINDOWS_ARG: &str = "--windows";
/// How long it stays after its last window closed, so that opening one again is instant.
const LINGER: Duration = Duration::from_secs(15);

/// What the user did in a window.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Act {
    /// The settings file's new text.
    Settings(String),
    /// The glass is being picked: how see-through, its colour (0xRRGGBB, None: LiteTray's own).
    Glass(u8, Option<u32>),
    /// Got the order to open something.
    Opening,
    /// It opened: worth fresh readings.
    Opened(Kind),
    /// Settings was closed on this page.
    SettingsLeft(i32),
    Apply(usize, bool),
    SonarOutput(usize),
    SonarMaster(f32),
    SonarMasterMute(bool),
    MasterMuted(bool),
    SonarKeep,
    SonarSave,
    Level(usize, i32),
    Link(bool),
    KeepAwake(bool),
    Apollo(bool),
    Integration(usize, bool),
    Hotkeys,
    /// Settings listens for a shortcut's new keys, or no longer.
    HoldKeys(bool),
    /// Ask again for the shortcuts that another program had.
    ClaimKeys,
    ReadMic,
    WatchHeadset,
    MouseOnCard,
    Mouse(batteries::Change),
    Pomodoro(Do),
    Notice(Notice, u32),
    /// Look for an update: only if a check is due, or now.
    UpdateIfDue,
    UpdateCheck,
    UpdateInstall,
    Measure,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Kind {
    Menu,
    Card,
    Settings,
}

/// What to open (or close, when it is open), beside which taskbar strip.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Open {
    /// Mouse click coordinates when opened by clicking the tray / hidden icon.
    Menu(Option<(i32, i32)>),
    Card(isize),
    /// The strip and the prayer readout's middle in it.
    Prayer(isize, i32),
    /// The strip and the counter's middle in it.
    Pomodoro(Option<(isize, i32)>),
    Settings,
}

#[derive(Serialize, Deserialize)]
enum Down {
    Shown(Box<Shown>),
    /// And where the tray icon is.
    Open(Open, Option<[i32; 4]>),
    /// The mouse rests where a click would open this.
    Ready(Open),
}

/// All that a window can show and doesn't find out by itself.
#[derive(Serialize, Deserialize)]
struct Shown {
    /// How many acts it knows of. One that doesn't know the last act yet is out of date.
    heard: u32,
    /// Counts the times the pages of Settings have to be filled anew.
    refill: u32,
    /// Counts the Sound Setups applied: the outputs are to be read again.
    applied: u32,
    settings: String,
    settings_page: Option<i32>,
    released: bool,
    current: Option<usize>,
    /// EDID id, name, level, the largest value it takes.
    monitors: Vec<(String, String, i32, u32)>,
    keep_awake: bool,
    fix_suspended: bool,
    apollo_on: bool,
    apollo_busy: bool,
    batteries: Vec<batteries::Status>,
    mouse: Option<batteries::Mouse>,
    mouse_note: String,
    sonar: Option<sonar::State>,
    pomodoro: litetray_core::pomodoro::Pomodoro,
    update: Option<litetray_core::update::Release>,
    status: String,
    held: [Held; litetray_core::shortcuts::COUNT],
    update_status: String,
    usage_status: String,
    #[serde(default)]
    master_muted: bool,
    #[serde(default)]
    start_with_windows: Option<bool>,
}

// ---- Beside the windows ----

static IN_WINDOWS: AtomicBool = AtomicBool::new(false);
/// How many acts went up, and the settings as the other side has them.
static TOLD: Mutex<(u32, String)> = Mutex::new((0, String::new()));

/// This is the process with the windows.
pub(crate) fn in_windows() -> bool {
    IN_WINDOWS.load(Ordering::Relaxed)
}

fn send_up(told: &mut (u32, String), act: &Act) {
    let Ok(mut line) = serde_json::to_vec(act) else { return };
    line.push(b'\n');
    told.0 += 1;
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&line).and_then(|_| out.flush());
}

/// Hands changed settings up; the other side saves and follows them.
pub(crate) fn tell_settings(s: &Settings) {
    let text = s.to_text();
    let mut told = TOLD.lock().unwrap();
    if told.1 != text {
        told.1 = text.clone();
        send_up(&mut told, &Act::Settings(text));
    }
}

/// Reads what comes down. The other side ending ends this one.
fn listen_below() {
    std::thread::Builder::new()
        .name("link".into())
        .spawn(|| {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(Down::Shown(s)) => post(move |a| a.on_shown(*s)),
                    Ok(Down::Open(o, tray)) => post(move |a| a.on_open(o, tray)),
                    Ok(Down::Ready(o)) => post(move |a| {
                        a.ready(o);
                        if matches!(o, Open::Menu(_)) {
                            a.prewarm_menu();
                        }
                        a.rest();
                    }),
                    Err(e) => paths::log(&format!("link: {e}")),
                }
            }
            let _ = slint::quit_event_loop();
        })
        .expect("link thread");
}

/// Marks this process as the one with the windows and gets it ready. Its event loop comes next.
pub(crate) fn begin_windows() {
    IN_WINDOWS.store(true, Ordering::Relaxed);
    listen_below();
}

/// A window that is made when it is first needed, so each run of the second process makes only the
/// ones that open, and the resident one none.
pub(crate) struct Made<T>(OnceCell<T>, fn() -> T);

impl<T> Made<T> {
    pub(crate) fn new(make: fn() -> T) -> Self {
        Made(OnceCell::new(), make)
    }

    pub(crate) fn made(&self) -> Option<&T> {
        self.0.get()
    }
}

impl<T: ComponentHandle> Made<T> {
    pub(crate) fn is_open(&self) -> bool {
        self.0.get().is_some_and(|w| w.window().is_visible())
    }
}

impl<T> std::ops::Deref for Made<T> {
    type Target = T;
    fn deref(&self) -> &T {
        if !in_windows() {
            paths::log("a window is made in the resident process");
        }
        self.0.get_or_init(self.1)
    }
}

impl App {
    /// Hands up what the user did, after any change of the settings it goes with.
    pub(crate) fn tell(&self, act: Act) {
        tell_settings(&self.settings);
        self.tell_only(act);
    }

    /// The same without the settings.
    pub(crate) fn tell_only(&self, act: Act) {
        send_up(&mut TOLD.lock().unwrap(), &act);
    }

    /// Hover prewarm for the menu: throttled so resting the mouse doesn't spam refreshes, fetches
    /// fresh audio sessions and warms the visible top-5 icons at the cursor monitor's exact DPI.
    pub(crate) fn prewarm_menu(&mut self) {
        if self.flyout.is_open() {
            return;
        }
        if self.last_prewarm.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        self.last_prewarm = Some(Instant::now());
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        let scale = self.cursor_or_menu_scale();
        self.prewarm_buttons(scale);
        if !self.snap.sessions.is_empty() {
            self.icons.prewarm(&self.snap.sessions, scale, 5);
        }
    }

    /// Makes the window for this, if it isn't there, without showing it. False until the event
    /// loop has made it one of Windows' windows, on its next round.
    fn ready(&self, what: Open) -> bool {
        fn there<T: ComponentHandle>(w: &Made<T>) -> bool {
            use slint::winit_030::WinitWindowAccessor;
            w.window().with_winit_window(|_| ()).is_some()
        }
        match what {
            Open::Menu(_) => there(&self.flyout),
            Open::Card(_) => there(&self.card),
            Open::Prayer(_, _) => there(&self.prayer_card),
            Open::Pomodoro(_) | Open::Settings => true,
        }
    }

    fn on_open(&mut self, what: Open, tray: Option<[i32; 4]>) {
        if self.leaving {
            return;
        }
        if !self.ready(what) {
            // Not with `post`: the loop goes through all that is posted before it makes windows.
            return after(Duration::from_millis(1), move || with_app(move |a| a.on_open(what, tray)));
        }
        self.tell(Act::Opening);
        paths::log(&format!("open {what:?}"));
        self.tray.at = tray.map(|r| RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] });
        self.rest();
        let strip = |h: isize| HWND(h as _);
        match what {
            Open::Menu(click) => self.toggle_flyout(click.map(|(x, y)| POINT { x, y })),
            Open::Card(h) => self.toggle_card(strip(h)),
            Open::Prayer(h, x) => self.toggle_prayer(strip(h), x),
            Open::Pomodoro(at) => self.toggle_pomodoro_panel(at.map(|(h, x)| (strip(h), x))),
            Open::Settings => self.open_settings(),
        }
    }

    fn on_shown(&mut self, s: Shown) {
        {
            let mut told = TOLD.lock().unwrap();
            // It doesn't know what was done here since: the next one will.
            if s.heard < told.0 {
                return;
            }
            told.1.clone_from(&s.settings);
        }
        let mut new = Settings::from_text(&s.settings);
        if self.glass_at.is_some() {
            // It is being picked right now, and saved in a moment.
            (new.glass, new.glass_colour) = (self.settings.glass, self.settings.glass_colour);
        }
        let changed = new != self.settings;
        if new.arabic != lang::arabic() {
            speak(new.arabic);
        }
        self.settings = new;
        if self.settings_left.is_none() {
            self.settings_left = s.settings_page;
        }
        self.released = s.released;
        self.current = s.current;
        self.monitors = s.monitors.into_iter().map(|(edid, name, level, hw_max)| Mon { edid, name, tx: None, level, hw_max, pending_delta: 0 }).collect();
        self.keep_awake = s.keep_awake;
        self.fix_suspended = s.fix_suspended;
        (self.apollo_on, self.apollo_busy) = (s.apollo_on, s.apollo_busy);
        self.batteries = s.batteries;
        self.sonar = s.sonar;
        self.update = s.update;
        self.status = s.status;
        let held = std::mem::replace(&mut self.held, s.held) != self.held;
        (self.update_status, self.usage_status) = (s.update_status, s.usage_status);
        self.snap.master_muted = s.master_muted;
        if let Some(sw) = s.start_with_windows {
            self.startup_cache.set(Some(sw));
        }
        if (&self.mouse, &self.mouse_note) != (&s.mouse, &s.mouse_note) {
            (self.mouse, self.mouse_note) = (s.mouse, s.mouse_note);
            self.show_mouse();
        }
        if self.applied != s.applied {
            self.applied = s.applied;
            let _ = self.audio.send(audio_thread::Cmd::Refresh);
        }
        let ran = std::mem::replace(&mut self.pomodoro, s.pomodoro) != self.pomodoro;
        if changed || ran {
            self.tick_pomodoro();
        }
        if changed {
            self.tick_prayer();
            self.dress_glass();
        }
        if self.refill.replace(s.refill) != s.refill || changed {
            self.update_flyout_no_live();
            self.update_settings_window();
        } else {
            self.update_flyout();
        }
        if held {
            self.fill_keys();
            self.watch_taken();
        }
    }

    /// A window closed (or none is open yet): when it stays that way this process goes.
    pub(crate) fn rest(&mut self) {
        if !in_windows() {
            return;
        }
        self.rests_since = Instant::now();
        after(LINGER + Duration::from_millis(50), || with_app(|a| {
            let open = a.flyout.is_open() || a.card.is_open() || a.prayer_card.is_open() || a.pomodoro_panel.as_ref().is_some_and(|w| w.window().is_visible()) || a.settings_win.as_ref().is_some_and(|w| w.window().is_visible());
            if !open && litetray::opener::busy() {
                return a.rest();
            }
            if !open && a.rests_since.elapsed() >= LINGER {
                a.leaving = true;
                paths::log("windows: leaving");
                let _ = slint::quit_event_loop();
            }
        }));
    }
}

// ---- In the resident process ----

/// The process with the windows, while it runs.
pub(crate) struct Windows {
    child: Child,
    to: ChildStdin,
    /// Acts that came from it.
    heard: u32,
}

/// What the resident process keeps for the windows.
#[derive(Default)]
pub(crate) struct Below {
    windows: Option<Windows>,
    /// `Shown` goes down at the end of this round of the event loop.
    due: Cell<bool>,
    /// An order the windows haven't confirmed, and whether it is given for the second time.
    asked: Option<(Open, bool)>,
}

impl App {
    /// Has the other process open something. False when this is that process.
    pub(crate) fn hand_over(&mut self, what: Open) -> bool {
        if in_windows() {
            return false;
        }
        self.order(what, false);
        true
    }

    fn order(&mut self, what: Open, again: bool) {
        self.below.asked = Some((what, again));
        self.wake_windows();
        let tray = self.tray.rect().map(|r| [r.left, r.top, r.right, r.bottom]);
        if let Some(w) = &self.below.windows {
            // The click was heard here, so only this process may pass on the right to the focus.
            let _ = unsafe { AllowSetForegroundWindow(w.child.id()) };
        }
        self.send_down(&Down::Open(what, tray));
    }

    /// The mouse rests where a click would open this: has it at hand by then.
    pub(crate) fn expect(&mut self, what: Open) {
        self.wake_windows();
        self.send_down(&Down::Ready(what));
    }

    /// Starts the process with the windows unless it runs. It opens nothing by itself.
    fn wake_windows(&mut self) {
        if in_windows() || self.below.windows.is_some() {
            return;
        }
        let started = std::env::current_exe().and_then(|exe| Command::new(exe).arg(WINDOWS_ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn());
        let mut child = match started {
            Ok(c) => c,
            Err(e) => {
                paths::log(&format!("windows: not started: {e}"));
                return;
            }
        };
        let id = child.id();
        paths::log(&format!("windows: started {id}"));
        usage::with(id);
        if let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) {
            let _ = std::thread::Builder::new().name("link".into()).spawn(move || {
                for line in BufReader::new(from).lines().map_while(Result::ok) {
                    match serde_json::from_str(&line) {
                        Ok(act) => post(move |a| a.on_act(id, act)),
                        Err(e) => paths::log(&format!("link: {e}")),
                    }
                }
                post(move |a| a.windows_gone(id));
            });
            self.below.windows = Some(Windows { child, to, heard: 0 });
            self.send_shown();
        }
    }

    fn windows_gone(&mut self, id: u32) {
        if self.below.windows.as_ref().is_none_or(|w| w.child.id() != id) {
            return;
        }
        paths::log("windows: gone");
        if let Some(mut w) = self.below.windows.take() {
            let _ = w.child.wait();
            usage::without(HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&w.child)));
        }
        sys::tidy_heap();
        if self.keys_held {
            self.hold_keys(false);
        }
        // The click came while it was on its way out.
        if let Some((what, false)) = self.below.asked.take() {
            self.order(what, true);
        }
    }

    fn send_down(&mut self, d: &Down) {
        let Some(w) = &mut self.below.windows else { return };
        if let Ok(mut line) = serde_json::to_vec(d) {
            line.push(b'\n');
            // A broken pipe is heard by its reader too (`windows_gone`).
            let _ = w.to.write_all(&line);
        }
    }

    /// Something that a window can show has changed.
    pub(crate) fn show_below(&self) {
        if self.below.windows.is_some() && !self.below.due.replace(true) {
            post(|a| a.send_shown());
        }
    }

    fn send_shown(&mut self) {
        self.below.due.set(false);
        let Some(heard) = self.below.windows.as_ref().map(|w| w.heard) else { return };
        let s = Shown {
            heard,
            refill: self.refill.get(),
            applied: self.applied,
            settings: self.settings.to_text(),
            settings_page: self.settings_left,
            released: self.released,
            current: self.current,
            monitors: self.monitors.iter().map(|m| (m.edid.clone(), m.name.clone(), m.level, m.hw_max)).collect(),
            keep_awake: self.keep_awake,
            fix_suspended: self.fix_suspended,
            apollo_on: self.apollo_on,
            apollo_busy: self.apollo_busy,
            batteries: self.batteries.clone(),
            mouse: self.mouse,
            mouse_note: self.mouse_note.clone(),
            sonar: self.sonar.clone(),
            pomodoro: self.pomodoro.clone(),
            update: self.update.clone(),
            status: self.status.clone(),
            held: self.held,
            update_status: self.update_status.clone(),
            usage_status: self.usage_status.clone(),
            master_muted: self.snap.master_muted,
            start_with_windows: self.startup_cache.get(),
        };
        self.send_down(&Down::Shown(Box::new(s)));
    }

    fn on_act(&mut self, id: u32, act: Act) {
        match self.below.windows.as_mut().filter(|w| w.child.id() == id) {
            Some(w) => w.heard += 1,
            None => return,
        }
        match act {
            Act::Settings(text) => self.take_settings(&text),
            // Only seen, not saved yet: there is nothing to show below.
            Act::Glass(clear, tint) => return osd::dress(litetray_core::glass::Clear::new(clear), tint.map(litetray_core::glass::rgb)),
            Act::Opening => self.below.asked = None,
            Act::Opened(what) => self.read_afresh(what),
            Act::SettingsLeft(page) => self.settings_left = Some(page),
            Act::Apply(i, notify) => self.apply(i, notify),
            Act::SonarOutput(i) => self.set_sonar_output(i),
            Act::SonarMaster(v) => self.sonar_master(v),
            Act::SonarMasterMute(m) => self.sonar_master_mute(m),
            Act::MasterMuted(m) => {
                self.snap.master_muted = m;
            }
            Act::SonarKeep => self.sync_sonar_keep(),
            Act::SonarSave => self.save_sonar_arrangement(),
            Act::Level(i, level) => self.set_level(i, level),
            Act::Link(on) => self.link_monitors(on),
            Act::KeepAwake(on) => self.set_keep_awake(on),
            Act::Apollo(on) => self.set_apollo(on),
            Act::Integration(i, on) => self.set_integration(i, on),
            Act::Hotkeys => {
                self.register_hotkeys();
                self.update_settings_window();
            }
            Act::HoldKeys(on) => self.hold_keys(on),
            Act::ClaimKeys => self.claim_keys(),
            Act::ReadMic => self.read_mic(),
            Act::WatchHeadset => self.watch_headset(),
            Act::MouseOnCard => self.mouse_on_card(),
            Act::Mouse(c) => self.change_mouse(c),
            Act::Pomodoro(what) => self.pomodoro_do(what),
            Act::Notice(n, ms) => self.show_notice(&n, ms),
            Act::UpdateIfDue => self.maybe_check_updates(),
            Act::UpdateCheck => self.check_updates(),
            Act::UpdateInstall => self.install_update(),
            Act::Measure => self.measure_usage(),
            Act::Exit => return self.exit(),
        }
        self.show_below();
    }

    /// The settings as changed in a window: saved, and followed at once. What needs more than the
    /// settings to follow (hotkeys, the headset switch, ...) comes as an act of its own.
    fn take_settings(&mut self, text: &str) {
        let old = self.settings.clone();
        let mut new = Settings::from_text(text);
        // These are this side's own; the window may not have the latest yet.
        new.last_setup.clone_from(&old.last_setup);
        new.pins_released = old.pins_released;
        new.last_update_check = old.last_update_check;
        new.first_run_done = old.first_run_done;
        new.sonar_saved.clone_from(&old.sonar_saved);
        if new == old {
            return;
        }
        // The setup in use may have moved in the list, or left it.
        if let Some(name) = self.current.and_then(|i| old.setups.get(i)).map(|s| s.name.clone()) {
            let renamed = old.setups.len() == new.setups.len();
            self.current = new.setups.iter().position(|s| s.name == name).or(self.current.filter(|_| renamed));
        }
        self.settings = new;
        save_settings(&self.settings);
        self.dress_glass();
        if self.settings.arabic != old.arabic {
            self.set_language(self.settings.arabic);
            return;
        }
        if self.settings.layout_fix != old.layout_fix {
            self.sync_foreground_hook();
        }
        if self.settings.sonar != old.sonar {
            self.ensure_sonar();
        }
        if self.settings.keep_translucenttb != old.keep_translucenttb || self.settings.keep_wallpaper != old.keep_wallpaper {
            self.ensure_keeper();
        }
        let s = &self.settings;
        let of = |s: &Settings| (s.prayer, s.prayer_city.clone(), s.prayer_lang.clone(), s.counter_size, s.iqama);
        if of(s) != of(&old) {
            self.prayer_item = None;
            self.tick_prayer();
        }
        let s = &self.settings;
        let of = |s: &Settings| (s.pomodoro, s.pomodoro_focus, s.pomodoro_break, s.counter_size, s.prayer_lang.clone(), s.custom.strip, s.custom.main_taskbar);
        if of(s) != of(&old) {
            self.pomodoro_item = None;
            self.tick_pomodoro();
        }
        if self.settings.custom.main_taskbar != old.custom.main_taskbar {
            taskbar::main_only(self.settings.custom.main_taskbar);
            self.recheck_strip();
        }
        self.refresh_battery_icons();
        self.refresh_tray();
    }

    /// A window opened: what it shows is read again.
    fn read_afresh(&mut self, what: Kind) {
        if what != Kind::Card {
            // Resident only needs outputs/defaults/master (sessions are read by `--windows`).
            let _ = self.audio.send(audio_thread::Cmd::RefreshOutputs);
        }
        if what != Kind::Settings {
            let _ = self.battery_tx.send(batteries::Cmd::ReadNow);
        }
        if what == Kind::Menu {
            if self.settings.sonar {
                self.ensure_sonar();
                if let Some(tx) = &self.sonar_tx {
                    let _ = tx.send(sonar::Cmd::Refresh);
                }
            }
            if self.settings.apollo && !self.apollo_busy {
                self.apollo_on = apollo::running();
            }
            self.reread_monitors();
        }
    }
}
