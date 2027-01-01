//! LiteTray's shortcuts: registering them with Windows, and Settings > Shortcuts, where one is
//! changed by pressing it. What there is and what may be one is `litetray_core::shortcuts`.
//!
//! Windows gives a shortcut to the first program that asks and tells the others only that they
//! can't have it, not who does. So a taken one is said to be taken, no more, and asked for again
//! whenever another window comes to the front, and every other second while the page is open.
//!
//! The keys are heard by the Settings window itself (`hear_keys`), not through a keyboard hook: that
//! is how programs that spy on typing do it, and antivirus programs look for it. A press that
//! another program has as its shortcut doesn't come down here, but the key still comes up: that is
//! how it is noticed.

use crate::*;
use litetray_core::shortcuts::{self, judge, key_name, modifier_names, written, Judged, BRIGHTER, COUNT, CYCLE, FIX, MIC, MUTE};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};

/// Their numbers with Windows, in the list's order.
const HK: [i32; COUNT] = [HK_CYCLE, HK_MUTE, HK_MIC, HK_BRIGHT_UP, HK_BRIGHT_DOWN, HK_FIX[0], HK_FIX[1], HK_FIX[2], HK_FIX[3]];
/// Only to see whether some keys are free.
const HK_TRY: i32 = 0x70;

/// How a shortcut is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum Held {
    #[default]
    Off,
    Works,
    /// Another program has the keys, or Windows itself.
    Taken,
    /// LiteTray's own shortcut of this number has the same keys.
    Twin(u8),
    /// The file says something that isn't a shortcut.
    Unreadable,
    /// A full-screen game is in front and gets them.
    Game,
}

impl Held {
    fn fails(self) -> bool {
        matches!(self, Held::Taken | Held::Twin(_) | Held::Unreadable)
    }
}

fn register(hwnd: HWND, id: i32, (mods, vk): (u32, u32)) -> bool {
    unsafe { RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, vk) }.is_ok()
}

// ---- In the resident process ----

impl App {
    /// All of them, anew.
    pub(crate) fn register_hotkeys(&mut self) {
        if in_windows() {
            return self.tell(Act::Hotkeys);
        }
        self.register_some(0..COUNT);
        self.sync_foreground_hook();
    }

    /// The layout fix's, which a game in front may get instead.
    pub(crate) fn register_fix_hotkeys(&mut self) {
        if in_windows() {
            return self.tell(Act::Hotkeys);
        }
        self.register_some(FIX..COUNT);
    }

    fn register_some(&mut self, which: std::ops::Range<usize>) {
        for i in which.clone() {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), HK[i]);
            }
        }
        // New keys are being pressed in Settings: LiteTray's own are to get there too.
        if self.keys_held {
            return;
        }
        for i in which {
            let s = &self.settings;
            self.held[i] = if !s.keys_on(i) {
                Held::Off
            } else if let Some(t) = s.twin(i) {
                Held::Twin(t as u8)
            } else if i >= FIX && self.fix_suspended && !s.fix_in_games {
                Held::Game
            } else {
                match parse_hotkey(s.keys(i)) {
                    None => Held::Unreadable,
                    Some(k) if register(self.hwnd, HK[i], k) => Held::Works,
                    Some(_) => Held::Taken,
                }
            };
        }
        self.tell_taken();
        self.show_below();
    }

    /// Says it once: otherwise the shortcut just does nothing and nobody can tell why.
    fn tell_taken(&mut self) {
        let taken: Vec<&str> = (0..COUNT).filter(|i| self.held[*i] == Held::Taken).map(|i| self.settings.keys(i)).collect();
        if taken.is_empty() {
            return;
        }
        let taken = taken.join(", ");
        paths::log(&format!("shortcuts taken: {taken}"));
        if !self.taken_told && self.osd.is_some() {
            self.taken_told = true;
            self.warn(&fill("{} is used by another program. Close it, or choose other keys in Settings > Shortcuts.", &[&taken]));
        }
    }

    /// Asks again for those another program had.
    pub(crate) fn claim_keys(&mut self) {
        if in_windows() {
            return self.tell_only(Act::ClaimKeys);
        }
        if self.keys_held || !self.held.contains(&Held::Taken) {
            return;
        }
        let mut news = false;
        for i in 0..COUNT {
            if let (Held::Taken, Some(k)) = (self.held[i], parse_hotkey(self.settings.keys(i))) {
                if register(self.hwnd, HK[i], k) {
                    paths::log(&format!("shortcut free again: {}", self.settings.keys(i)));
                    self.held[i] = Held::Works;
                    news = true;
                }
            }
        }
        if news {
            self.show_below();
            if !self.held.contains(&Held::Taken) {
                // Not from within the hook that may have called this.
                post(|a| a.sync_foreground_hook());
            }
        }
    }

    /// Settings listens for new keys, or is done with that.
    pub(crate) fn hold_keys(&mut self, on: bool) {
        self.keys_held = on;
        self.register_hotkeys();
    }
}

// ---- Beside the windows ----

/// A shortcut waiting for its new keys.
pub(crate) struct Taking {
    row: usize,
    /// The modifiers that are down, and all that were since none was.
    mods: u32,
    most: u32,
    /// The last key that came down.
    down: u32,
    since: Instant,
}

/// What there is to say about one shortcut after a press.
pub(crate) struct Word {
    row: usize,
    text: String,
    bad: bool,
    /// Keys another shortcut of LiteTray's has, which it could give up for this one.
    offer: Option<(String, usize)>,
}

/// What the Settings window does with the keyboard: nothing, all of it goes to `App::heard`, or
/// that is over and the keys still have to come up.
static HEARS: AtomicU8 = AtomicU8::new(0);
const NOT: u8 = 0;
const ALL: u8 = 1;
const REST: u8 = 2;

fn modifiers() -> u32 {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    [(VK_MENU, shortcuts::MOD_ALT), (VK_CONTROL, shortcuts::MOD_CTRL), (VK_SHIFT, shortcuts::MOD_SHIFT), (VK_LWIN, shortcuts::MOD_WIN), (VK_RWIN, shortcuts::MOD_WIN)].into_iter().filter(|m| down(m.0)).fold(0, |all, m| all | m.1)
}

/// The Settings window has a window of Windows' now: its keys can be heard.
pub(crate) fn hear_keys(hwnd: HWND) {
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(hearing), 1, 0);
    }
}

unsafe extern "system" fn hearing(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let hears = HEARS.load(Relaxed);
    if hears == NOT {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let (vk, up, again) = (wp.0 as u32, msg == WM_KEYUP || msg == WM_SYSKEYUP, lp.0 & 1 << 30 != 0);
            let mods = modifiers();
            if hears == ALL && (up || !again) {
                with_app(move |a| a.heard(vk, up, mods));
            } else if hears == REST && up && mods == 0 {
                HEARS.store(NOT, Relaxed);
            }
            LRESULT(0)
        }
        WM_CHAR | WM_DEADCHAR | WM_SYSCHAR | WM_SYSDEADCHAR => LRESULT(0),
        // Alt on its own would open the window's menu.
        WM_SYSCOMMAND if wp.0 as u32 & 0xFFF0 == SC_KEYMENU => LRESULT(0),
        WM_KILLFOCUS => {
            with_app(|a| a.left_alone());
            HEARS.store(NOT, Relaxed);
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN => {
            with_app(|a| a.stop_taking());
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}

/// `Ctrl+Alt+Up` as the keys to draw: Ctrl, Alt, ↑.
pub(crate) fn drawn(keys: &str) -> Vec<SharedString> {
    let one = |k: &str| match k.to_ascii_lowercase().as_str() {
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        _ => SharedString::from(k),
    };
    keys.split('+').map(str::trim).filter(|k| !k.is_empty()).map(one).collect()
}

/// Ctrl+Alt+Up and Ctrl+Alt+Down as one row of keys: Ctrl, Alt, ↑ ↓.
pub(crate) fn both_drawn(up: &str, down: &str) -> Vec<SharedString> {
    let (up, down) = (drawn(up), drawn(down));
    if up.is_empty() || down.is_empty() {
        return [up, down].concat();
    }
    let same = up.iter().zip(&down).take_while(|(a, b)| a == b).count().min(up.len() - 1).min(down.len() - 1);
    let mut keys = up[..same].to_vec();
    keys.push(format!("{} {}", up[same..].join("+"), down[same..].join("+")).into());
    keys
}

fn name_of(i: usize) -> &'static str {
    match i {
        CYCLE => tr("Next sound setup"),
        MUTE => tr("Mute the sound"),
        MIC => tr("Mute the microphone"),
        BRIGHTER => tr("Brighter"),
        shortcuts::DARKER => tr("Darker"),
        FIX => tr("Fix the selected text"),
        6 => tr("Always to Arabic"),
        7 => tr("Always to English"),
        _ => tr("Undo"),
    }
}

impl App {
    /// How many there are to press, and how many of them don't work.
    pub(crate) fn count_keys(&self) -> (usize, usize) {
        ((0..COUNT).filter(|i| self.settings.keys_on(*i)).count(), self.held.iter().filter(|h| h.fails()).count())
    }

    /// The rows of Settings > Shortcuts, which other pages show too.
    pub(crate) fn fill_keys(&self) {
        let Some(w) = &self.settings_win else { return };
        let (p, s) = (w.global::<Prefs>(), &self.settings);
        let rows = (0..COUNT).map(|i| {
            let (taking, word) = (self.taking.as_ref().filter(|t| t.row == i), self.word.as_ref().filter(|w| w.row == i));
            let on = s.keys_on(i);
            let (mut note, mut bad) = match self.held[i] {
                _ if !on => (String::new(), false),
                Held::Taken => (tr("Doesn't work: another program has these keys.").to_string(), true),
                Held::Twin(t) => (fill("Doesn't work: \"{}\" has the same keys.", &[&name_of(t as usize)]), true),
                Held::Unreadable => (fill("Can't read \"{}\". Press new keys.", &[&s.keys(i)]), true),
                _ => (String::new(), false),
            };
            if let Some(w) = word {
                (note, bad) = (w.text.clone(), w.bad);
            }
            if note.is_empty() {
                note = match i {
                    CYCLE if s.setups.len() < 2 => tr("Needs two setups on the Sound page."),
                    MUTE => tr("Windows sound, from anywhere, even in a game."),
                    MIC => tr("For the default microphones, the one Discord uses included."),
                    FIX => tr("To Arabic or to English, whichever was meant."),
                    _ => "",
                }
                .into();
            }
            let keys = match taking {
                Some(t) => modifier_names(t.mods).into_iter().map(SharedString::from).collect(),
                None if on => drawn(s.keys(i)),
                None => Vec::new(),
            };
            KeyRow {
                id: i as i32,
                name: name_of(i).into(),
                said: if on { s.keys(i).into() } else { "".into() },
                keys: ModelRc::new(VecModel::from(keys)),
                note: note.into(),
                bad,
                fails: on && self.held[i].fails(),
                on,
                allowed: i < FIX || s.layout_fix,
                changed: if on { s.keys(i) != Settings::original_keys(i) } else { i != MUTE && i != MIC || s.keys(i) != Settings::original_keys(i) },
                taking: taking.is_some(),
                offer: word.is_some_and(|w| w.offer.is_some()),
            }
        });
        p.set_keys(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
        let (on, failing) = self.count_keys();
        p.set_keys_on(on as i32);
        p.set_keys_failing(failing as i32);
        p.set_keys_taken(self.held.contains(&Held::Taken));
        p.set_bright_shown(ModelRc::new(VecModel::from(both_drawn(&s.bright_up, &s.bright_down))));
    }

    /// While the page shows one that another program has, it is asked for every other second, so
    /// closing that program is seen to help.
    pub(crate) fn watch_taken(&mut self) {
        let looks = |a: &App| a.held.contains(&Held::Taken) && a.settings_win.as_ref().is_some_and(|w| w.window().is_visible() && w.global::<Prefs>().get_page() == 6);
        if self.taken_watched || !looks(self) {
            return;
        }
        self.taken_watched = true;
        after(Duration::from_secs(2), move || with_app(move |a| {
            a.taken_watched = false;
            if looks(a) {
                a.claim_keys();
                a.watch_taken();
            }
        }));
    }

    /// A shortcut's keys were pressed with the mouse: the next ones on the keyboard are to be it.
    fn take_keys(&mut self, row: usize) {
        if row >= COUNT || (row >= FIX && !self.settings.layout_fix) {
            return;
        }
        self.word = None;
        let since = Instant::now();
        self.taking = Some(Taking { row, mods: 0, most: 0, down: 0, since });
        HEARS.store(ALL, Relaxed);
        self.tell_only(Act::HoldKeys(true));
        self.fill_keys();
        // Left like this, LiteTray's shortcuts would stay away.
        after(Duration::from_secs(20), move || with_app(move |a| {
            if a.taking.as_ref().is_some_and(|t| t.since == since) {
                a.stop_taking();
            }
        }));
    }

    /// Done listening: LiteTray's shortcuts are back, with what was changed.
    pub(crate) fn stop_taking(&mut self) {
        if self.taking.take().is_none() {
            return;
        }
        HEARS.store(if modifiers() != 0 { REST } else { NOT }, Relaxed);
        self.tell(Act::HoldKeys(false));
        self.fill_keys();
    }

    /// Settings isn't in front any more while it listened.
    fn left_alone(&mut self) {
        let Some(t) = &self.taking else { return };
        if t.most != 0 {
            self.word = Some(Word { row: t.row, text: tr("That press went to another program or to Windows. Try other keys.").into(), bad: true, offer: None });
        }
        self.stop_taking();
    }

    fn heard(&mut self, vk: u32, up: bool, mods: u32) {
        let Some(t) = &mut self.taking else { return };
        if mods != 0 || !up {
            t.most |= mods;
        }
        let (row, most, lost) = (t.row, t.most, up && t.down != vk);
        t.mods = mods;
        // Ctrl, Shift, Alt and Win, as Windows numbers them here.
        if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C) {
            if mods == 0 {
                t.most = 0;
            }
            return self.fill_keys();
        }
        if !up {
            t.down = vk;
            return if vk == VK_ESCAPE.0 as u32 && mods == 0 { self.stop_taking() } else { self.pressed(row, mods, vk) };
        }
        // It came up without having come down: someone else has this as a shortcut. (Print Screen
        // never comes down.)
        if lost && (most != 0 || vk == 0x2C) {
            self.pressed(row, most, vk);
        }
    }

    /// Keys were pressed for shortcut `row`.
    fn pressed(&mut self, row: usize, mods: u32, vk: u32) {
        let keys = written(mods, vk).unwrap_or_default();
        let key = key_name(vk).unwrap_or_default();
        let no = match judge(mods, vk) {
            Judged::Unknown => Some(tr("That key can't be part of a shortcut. Try another.").to_string()),
            Judged::Alone => Some(fill("{} needs Ctrl, Alt or Win with it, or it stops working everywhere else.", &[&key])),
            Judged::Clipboard => Some(fill("{} copies, cuts or pastes in every program. Press something else.", &[&keys])),
            Judged::Fine | Judged::Common => None,
        };
        if let Some(text) = no {
            // Still listening.
            self.word = Some(Word { row, text, bad: true, offer: None });
            return self.fill_keys();
        }
        let same = self.settings.keys_on(row) && parse_hotkey(self.settings.keys(row)) == Some((mods, vk));
        let word = |text: String, bad| Some(Word { row, text, bad, offer: None });
        if let Some(other) = self.settings.who_has(mods, vk, row) {
            self.word = Some(Word { row, text: fill("{0} is already \"{1}\".", &[&keys, &name_of(other)]), bad: true, offer: Some((keys, other)) });
        } else if !self.keys_free((mods, vk)) {
            self.word = if same { None } else { word(fill("{} is used by another program or by Windows, so it stays as it was.", &[&keys]), true) };
        } else {
            self.word = if judge(mods, vk) == Judged::Common { word(fill("Other programs no longer get {} while LiteTray runs.", &[&keys]), false) } else { None };
            self.give_keys(row, &keys);
        }
        self.stop_taking();
    }

    /// Nobody has them. LiteTray's own were let go when listening began.
    fn keys_free(&self, keys: (u32, u32)) -> bool {
        let free = register(self.hwnd, HK_TRY, keys);
        if free {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), HK_TRY);
            }
        }
        free
    }

    fn give_keys(&mut self, row: usize, keys: &str) {
        self.settings.set_keys(row, keys);
        self.keys_changed(row);
    }

    /// Follows a change of shortcut `row`.
    fn keys_changed(&mut self, row: usize) {
        save_settings(&self.settings);
        self.register_hotkeys();
        if row == MIC {
            self.read_mic();
        }
        self.update_settings_window();
    }
}

pub(crate) fn wire_shortcuts(win: &SettingsWindow) {
    let w = win.global::<Prefs>();
    w.on_key_pressed(|i| with_app(move |a| a.take_keys(i.max(0) as usize)));
    w.on_key_left(|| with_app(|a| a.stop_taking()));
    w.on_key_cleared(|i| with_app(move |a| {
        a.word = None;
        a.settings.clear_keys(i.max(0) as usize);
        a.keys_changed(i.max(0) as usize);
    }));
    w.on_key_original(|i| with_app(move |a| {
        let row = i.max(0) as usize;
        let keys = Settings::original_keys(row);
        a.word = None;
        match parse_hotkey(&keys).and_then(|(m, vk)| a.settings.who_has(m, vk, row)) {
            Some(other) => {
                a.word = Some(Word { row, text: fill("{0} is already \"{1}\".", &[&keys, &name_of(other)]), bad: true, offer: Some((keys, other)) });
                a.fill_keys();
            }
            None => a.give_keys(row, &keys),
        }
    }));
    // The other shortcut gives its keys up.
    w.on_key_offer_taken(|i| with_app(move |a| {
        let row = i.max(0) as usize;
        let Some((keys, other)) = a.word.take_if(|w| w.row == row).and_then(|w| w.offer) else { return };
        a.settings.clear_keys(other);
        a.give_keys(row, &keys);
        if other == MIC {
            a.read_mic();
        }
    }));
    w.on_keys_looked_at(|| with_app(|a| {
        // What was said about a press is old by now.
        if a.word.take().is_some() {
            a.fill_keys();
        }
        a.watch_taken();
    }));
}
