//! Every shortcut LiteTray has, as one list: what it does, its keys, whether it is on, and whether
//! two of them want the same keys. Settings > Shortcuts shows and changes them; the app registers
//! them with Windows (`app::shortcuts`).

use crate::settings::{parse_hotkey, Settings};

pub const COUNT: usize = 9;
pub const CYCLE: usize = 0;
pub const MUTE: usize = 1;
pub const MIC: usize = 2;
pub const BRIGHTER: usize = 3;
pub const DARKER: usize = 4;
/// The layout fix's four: smart, to Arabic, to English, undo.
pub const FIX: usize = 5;

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CTRL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

/// Keys with a name of their own, as settings.ini and the page write them. (Not letters, digits
/// and F1 to F24. No name has a plus in it, or `Ctrl++` couldn't be read.)
const KEYS: [(&str, u32); 49] = [
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Space", 0x20),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Backspace", 0x08),
    ("Pause", 0x13),
    ("Esc", 0x1B),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("PrintScreen", 0x2C),
    ("ScrollLock", 0x91),
    ("Num0", 0x60),
    ("Num1", 0x61),
    ("Num2", 0x62),
    ("Num3", 0x63),
    ("Num4", 0x64),
    ("Num5", 0x65),
    ("Num6", 0x66),
    ("Num7", 0x67),
    ("Num8", 0x68),
    ("Num9", 0x69),
    ("Num*", 0x6A),
    ("NumPlus", 0x6B),
    ("Num-", 0x6D),
    ("Num.", 0x6E),
    ("Num/", 0x6F),
    // By their place on a US keyboard, which an Arabic one shares.
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
    ("NextTrack", 0xB0),
    ("PreviousTrack", 0xB1),
    ("StopMedia", 0xB2),
    ("PlayPause", 0xB3),
    ("Calculator", 0xB7),
];

/// The virtual-key code of a key by its name.
pub(crate) fn key_code(name: &str) -> Option<u32> {
    let b = name.as_bytes();
    if b.len() == 1 && b[0].is_ascii_alphanumeric() {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some((_, vk)) = KEYS.iter().find(|k| k.0.eq_ignore_ascii_case(name)) {
        return Some(*vk);
    }
    match name.to_ascii_lowercase().as_str() {
        "escape" => Some(0x1B),
        "pgup" => Some(0x21),
        "pgdn" => Some(0x22),
        "ins" => Some(0x2D),
        "del" => Some(0x2E),
        k => k.strip_prefix('f').and_then(|n| n.parse().ok()).filter(|n| (1..=24).contains(n)).map(|n: u32| 0x6F + n),
    }
}

/// How a key is written. None: it can't be (part of) a shortcut.
pub fn key_name(vk: u32) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => KEYS.iter().find(|k| k.1 == vk).map(|k| k.0.to_string()),
    }
}

/// The modifiers in the order everybody writes them.
pub fn modifier_names(mods: u32) -> Vec<&'static str> {
    [(MOD_CTRL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")].into_iter().filter(|m| mods & m.0 != 0).map(|m| m.1).collect()
}

/// `Ctrl+Alt+S` for these keys.
pub fn written(mods: u32, vk: u32) -> Option<String> {
    let mut all: Vec<String> = modifier_names(mods).into_iter().map(String::from).collect();
    all.push(key_name(vk)?);
    Some(all.join("+"))
}

/// What to say about keys someone pressed to make them a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    Fine,
    /// No shortcut can have this key.
    Unknown,
    /// On its own (or with Shift) the key would no longer type or do anything elsewhere.
    Alone,
    /// Copy, cut or paste: no program could any more, nor the layout fix itself.
    Clipboard,
    /// Nearly every program does something else with these, which it then no longer gets.
    Common,
}

pub fn judge(mods: u32, vk: u32) -> Judged {
    if key_name(vk).is_none() {
        return Judged::Unknown;
    }
    // F13 and up are on no keyboard: a mouse or a macro key sends them. Pause, Scroll Lock and the
    // media keys do nothing that is missed.
    let free_alone = matches!(vk, 0x7C..=0x87 | 0x13 | 0x91 | 0xB0..=0xB7);
    if mods & !MOD_SHIFT == 0 && !free_alone && !(mods == MOD_SHIFT && matches!(vk, 0x70..=0x7B)) {
        return Judged::Alone;
    }
    match (mods, vk as u8) {
        (MOD_CTRL, b'C' | b'V' | b'X') => Judged::Clipboard,
        (MOD_CTRL, b'A' | b'F' | b'N' | b'O' | b'P' | b'S' | b'T' | b'W' | b'Y' | b'Z' | 0x0D | 0x08 | 0x09) => Judged::Common,
        // Alt+F4 closes a window, Alt+Enter and Alt+Left are used all over.
        (MOD_ALT, 0x73 | 0x0D | 0x25 | 0x27 | 0x09) => Judged::Common,
        _ => Judged::Fine,
    }
}

impl Settings {
    /// The keys of shortcut `i` as written; empty when it has none.
    pub fn keys(&self, i: usize) -> &str {
        match i {
            CYCLE => &self.cycle_hotkey,
            MUTE => &self.sound_mute_hotkey,
            MIC => &self.mic_hotkey,
            BRIGHTER => &self.bright_up,
            DARKER => &self.bright_down,
            _ => self.fix_hotkeys.get(i.wrapping_sub(FIX)).map_or("", String::as_str),
        }
    }

    fn keys_mut(&mut self, i: usize) -> Option<&mut String> {
        Some(match i {
            CYCLE => &mut self.cycle_hotkey,
            MUTE => &mut self.sound_mute_hotkey,
            MIC => &mut self.mic_hotkey,
            BRIGHTER => &mut self.bright_up,
            DARKER => &mut self.bright_down,
            _ => self.fix_hotkeys.get_mut(i.wrapping_sub(FIX))?,
        })
    }

    /// The tool shortcut `i` belongs to is on. (Cycling through the setups has no switch.)
    pub fn keys_allowed(&self, i: usize) -> bool {
        match i {
            CYCLE => true,
            MUTE => self.sound_mute,
            MIC => self.mic_mute,
            BRIGHTER | DARKER => self.bright_keys,
            _ => self.layout_fix,
        }
    }

    /// It is there to be pressed.
    pub fn keys_on(&self, i: usize) -> bool {
        self.keys_allowed(i) && !self.keys(i).is_empty()
    }

    /// Gives it these keys, and turns it on with them.
    pub fn set_keys(&mut self, i: usize, keys: &str) {
        if let Some(k) = self.keys_mut(i) {
            *k = keys.to_string();
        }
        match i {
            MUTE => self.sound_mute = true,
            MIC => self.mic_mute = true,
            BRIGHTER | DARKER if !self.bright_keys => {
                // The other one was off as well, and stays so.
                let other = BRIGHTER + DARKER - i;
                self.bright_keys = true;
                if let Some(k) = self.keys_mut(other) {
                    k.clear();
                }
            }
            _ => {}
        }
    }

    /// Takes its keys away. The two that are nothing but a shortcut are switched off and remember
    /// theirs, for when they are switched on again.
    pub fn clear_keys(&mut self, i: usize) {
        match i {
            MUTE => self.sound_mute = false,
            MIC => self.mic_mute = false,
            _ => {
                if let Some(k) = self.keys_mut(i) {
                    k.clear();
                }
                if self.bright_up.is_empty() && self.bright_down.is_empty() {
                    self.show_bright_keys(false);
                }
            }
        }
    }

    /// The switch of the brightness shortcuts: on with no keys at all is on with the usual ones.
    pub fn show_bright_keys(&mut self, on: bool) {
        self.bright_keys = on;
        if self.bright_up.is_empty() && self.bright_down.is_empty() {
            let d = Settings::default();
            (self.bright_up, self.bright_down) = (d.bright_up, d.bright_down);
        }
    }

    /// The keys it came with.
    pub fn original_keys(i: usize) -> String {
        Settings::default().keys(i).to_string()
    }

    /// Another shortcut of LiteTray's that is on and has these keys.
    pub fn who_has(&self, mods: u32, vk: u32, but: usize) -> Option<usize> {
        (0..COUNT).find(|i| *i != but && self.keys_on(*i) && parse_hotkey(self.keys(*i)) == Some((mods, vk)))
    }

    /// The one before `i` in the list that has the same keys: only the first gets them.
    pub fn twin(&self, i: usize) -> Option<usize> {
        let (m, vk) = parse_hotkey(self.keys(i))?;
        self.who_has(m, vk, i).filter(|t| *t < i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_read_back_as_it_is_written() {
        let mut names = std::collections::HashSet::new();
        for vk in 0..=0xFF {
            let Some(name) = key_name(vk) else { continue };
            assert!(names.insert(name.clone()), "two keys are called {name}");
            for mods in 0..16 {
                let w = written(mods, vk).unwrap();
                assert_eq!(parse_hotkey(&w), Some((mods, vk)), "{w}");
            }
        }
        assert_eq!(names.len(), KEYS.len() + 36 + 24);
        assert_eq!(written(MOD_SHIFT | MOD_ALT | MOD_CTRL, b'S' as u32).as_deref(), Some("Ctrl+Alt+Shift+S"));
        assert_eq!(key_name(0x11), None, "a modifier is no key of its own");
    }

    #[test]
    fn what_can_be_a_shortcut() {
        let j = |s: &str| {
            let (m, vk) = parse_hotkey(s).unwrap();
            judge(m, vk)
        };
        for s in ["Ctrl+K", "Ctrl+Alt+S", "F13", "Shift+F5", "Win+J", "Alt+F5", "PlayPause", "Pause", "Ctrl+Shift+Z", "Ctrl+Num0"] {
            assert_eq!(j(s), Judged::Fine, "{s}");
        }
        for s in ["K", "Shift+K", "F5", "Space", "Up", "Shift+Home", "7"] {
            assert_eq!(j(s), Judged::Alone, "{s}");
        }
        assert_eq!(j("Ctrl+V"), Judged::Clipboard);
        assert_eq!(j("Ctrl+S"), Judged::Common);
        assert_eq!(j("Alt+F4"), Judged::Common);
        assert_eq!(judge(MOD_CTRL, 0x5D), Judged::Unknown);
        // Nothing LiteTray comes with is turned down.
        assert!((0..COUNT).all(|i| j(&Settings::original_keys(i)) == Judged::Fine));
    }

    #[test]
    fn setting_turns_on_and_clearing_turns_off() {
        let mut s = Settings::default();
        assert!(!s.keys_on(MIC) && s.keys_on(CYCLE));
        s.set_keys(MIC, "Ctrl+F9");
        assert!(s.mic_mute && s.keys_on(MIC));
        s.clear_keys(MIC);
        assert_eq!((s.mic_mute, s.keys(MIC)), (false, "Ctrl+F9"));
        s.clear_keys(CYCLE);
        assert!(!s.keys_on(CYCLE));
        s.clear_keys(FIX + 2);
        assert!(s.keys_on(FIX) && !s.keys_on(FIX + 2));
    }

    #[test]
    fn brightness_goes_off_with_its_last_key() {
        let mut s = Settings::default();
        s.clear_keys(BRIGHTER);
        assert!(s.bright_keys && !s.keys_on(BRIGHTER) && s.keys_on(DARKER));
        s.clear_keys(DARKER);
        assert!(!s.bright_keys);
        // Setting one of them doesn't bring the other back.
        let mut one = s.clone();
        one.set_keys(DARKER, "Ctrl+F7");
        assert!(one.bright_keys && !one.keys_on(BRIGHTER) && one.keys_on(DARKER));
        // Its switch does bring both.
        s.show_bright_keys(true);
        assert_eq!((s.keys(BRIGHTER), s.keys(DARKER)), ("Ctrl+Alt+Up", "Ctrl+Alt+Down"));
    }

    #[test]
    fn two_with_the_same_keys_are_noticed() {
        let mut s = Settings::default();
        assert!((0..COUNT).all(|i| s.twin(i).is_none()));
        s.set_keys(MUTE, "ctrl + alt + s");
        assert_eq!((s.twin(MUTE), s.twin(CYCLE)), (Some(CYCLE), None));
        assert_eq!(s.who_has(MOD_CTRL | MOD_ALT, b'S' as u32, CYCLE), Some(MUTE));
        // One that is off is in nobody's way.
        s.clear_keys(MUTE);
        assert_eq!(s.twin(MUTE), Some(CYCLE));
        assert_eq!(s.who_has(MOD_CTRL | MOD_ALT, b'S' as u32, CYCLE), None);
    }

    #[test]
    fn a_shortcut_without_keys_stays_so() {
        let mut s = Settings::default();
        for i in [CYCLE, BRIGHTER, FIX + 1] {
            s.clear_keys(i);
        }
        let back = Settings::from_text(&s.to_text());
        assert_eq!(back, s);
        // An empty line, as older versions could leave one, is still the key it came with.
        assert_eq!(Settings::from_text("[general]\ncycle_hotkey = \nfix_undo =\n"), Settings::default());
    }
}
