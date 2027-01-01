//! Settings file: a small INI-style text file in the user profile.
//! `[setup NAME]` sections, in file order, are the Output Cycle.

use crate::brightness::Calibration;
use crate::setup::{DeviceRef, PinPolicy, SoundSetup};

/// What OBS does when a Sound Setup is applied: switch to `scene`, and make sure each named
/// audio input captures its device (`(input name, device name)`; the device is matched by name
/// to an output on this PC, so a reinstalled device with a new id still matches).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObsRule {
    pub setup: String,
    pub scene: String,
    pub audio: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub cycle_hotkey: String,
    /// EDID ID of the monitor that shows on-screen notices; empty = the primary monitor.
    pub notice_monitor: String,
    pub brightness_link: bool,
    pub first_run_done: bool,
    /// Name of the last applied setup.
    pub last_setup: Option<String>,
    /// A Pin Release is active (pins saved to the snapshot file and released).
    pub pins_released: bool,
    pub setups: Vec<SoundSetup>,
    /// (monitor EDID ID, calibration).
    pub monitors: Vec<(String, Calibration)>,
    /// Battery devices kept off the taskbar strip; every other detected device shows there.
    pub tray_hidden: Vec<String>,
    /// Layout fix (wrong keyboard layout text) is on.
    pub layout_fix: bool,
    /// Its shortcuts work in full-screen games too. Off: a game in front gets them.
    pub fix_in_games: bool,
    /// Start TranslucentTB again when it stops.
    pub keep_translucenttb: bool,
    /// Keep Wallpaper Engine's wallpaper as the Windows wallpaper (shown when it's off).
    pub keep_wallpaper: bool,
    /// Integrations, off for a new install and turned on from Settings (an install from
    /// before they existed keeps them on, see from_text).
    /// SteelSeries Sonar: output picker, Sonar master volume.
    pub sonar: bool,
    /// Voicemeeter: started in the background when a setup outputs to it.
    pub voicemeeter: bool,
    /// OBS: scene and audio inputs follow the Sound Setup (`[obs SETUP]` rules).
    pub obs_sync: bool,
    /// Apollo (game streaming): a panel switch starts and stops its service.
    pub apollo: bool,
    /// The interface in Arabic (`language = ar`), else in English.
    pub arabic: bool,
    /// Prayer times on the taskbar, with a card of today's times.
    pub prayer: bool,
    /// City for prayer times (see prayer::CITIES).
    pub prayer_city: String,
    /// Language of the prayer card and readout: "ar" (default) or "en".
    pub prayer_lang: String,
    /// Minutes from adhan to iqama: Fajr, Dhuhr, Asr, Maghrib, Isha.
    pub iqama: [u32; 5],
    /// Look of the prayer card, an index into PRAYER_STYLES (owner, 2026-12-15: classic,
    /// timeline and mihrab, picked in Settings).
    pub prayer_style: u32,
    /// A notice on the screen when a prayer's time comes.
    pub prayer_notice: bool,
    /// Look for a newer release on GitHub every few days.
    pub check_updates: bool,
    /// When the last update check ran (Unix seconds; 0 = never).
    pub last_update_check: u64,
    /// Also take test versions (GitHub pre-releases), so the owner gets a release before friends.
    pub beta_updates: bool,
    /// Layout fix hotkeys: smart, to Arabic, to English, undo (radd's defaults).
    pub fix_hotkeys: [String; 4],
    /// OBS rules per Sound Setup (`[obs SETUP]` sections).
    pub obs: Vec<ObsRule>,
    /// A hotkey mutes and unmutes the microphone.
    pub mic_mute: bool,
    pub mic_hotkey: String,
    /// A hotkey mutes and unmutes the system master volume (Windows or Sonar master).
    pub sound_mute: bool,
    pub sound_mute_hotkey: String,
    /// Switch the sound when a headset turns on and off (`headset_switch` module).
    pub headset_switch: bool,
    /// The watched battery device: its key and the name it had when picked.
    pub headset_key: String,
    pub headset_name: String,
    /// Sound Setups (by name) for when it turns on and when it turns off.
    pub headset_on: String,
    pub headset_off: String,
    /// Keep SteelSeries Sonar's Device Manager as the owner saved it (`sonar::plan`): the order
    /// and the excluded devices of its output and mic lists, by name, saved with a button.
    pub sonar_keep: bool,
    pub sonar_saved: crate::sonar::Saved,
    /// Look of the battery card, an index into BATTERY_STYLES (owner, 2026-12-15: every
    /// design offered, picked in Settings).
    pub battery_style: u32,
    /// The battery card has a Razer mouse's DPI and polling rate (owner, 2026-12-27: off until
    /// turned on).
    pub mouse_on_card: bool,
    /// Look of LiteTray's on-screen notices, an index into notice::STYLES.
    pub notice_style: u32,
    /// Battery and update messages as on-screen notices too, instead of Windows
    /// notifications (which stay in the notification center).
    pub notice_all: bool,
    /// How see-through the glass of every window and notice is (`glass::Clear`).
    pub glass: crate::glass::Clear,
    /// The colour picked for it, 0xRRGGBB. None: LiteTray's own (`auto`).
    pub glass_colour: Option<u32>,
    /// Look of the Settings window, an index into SETTINGS_STYLES (owner, 2026-12-22: every
    /// new design offered, picked in Settings; the old look removed).
    pub settings_style: u32,
    /// Low-battery notification below this percent (5..=50; owner, 2026-12-12: default 10).
    pub low_battery: u8,
    /// The Pomodoro timer shows on the taskbar strip.
    pub pomodoro: bool,
    /// Minutes of a Pomodoro focus and of its break.
    pub pomodoro_focus: u32,
    pub pomodoro_break: u32,
    /// A sound when a focus or a break ends (its on-screen notice shows either way).
    pub pomodoro_sound: bool,
    /// Text size (px at 100% scaling) of the prayer and Pomodoro countdowns on the taskbar
    /// (owner, 2026-12-12: larger than the battery percentages). See COUNTER_SIZES.
    pub counter_size: u32,
    /// What shows, in which order, and how long messages stay (Settings > Customise).
    pub custom: crate::custom::Custom,
    /// Battery devices that show nowhere: not on the taskbar, in the menu or on the card. Their
    /// low-battery message still comes.
    pub battery_hidden: Vec<String>,
    /// Shortcuts that make the monitors brighter and darker, and by how many percent.
    pub bright_keys: bool,
    pub bright_up: String,
    pub bright_down: String,
    pub bright_step: u32,
    /// The user's own buttons in the menu (`[button]` sections), in their order.
    pub buttons: Vec<crate::buttons::Button>,
}

/// Steps offered for the brightness shortcuts.
pub const BRIGHT_STEPS: [u32; 4] = [5, 10, 20, 25];
/// Longest time from an adhan to its iqama that can be set, in minutes.
pub const MAX_IQAMA_MIN: u32 = 60;

/// Sizes offered for the taskbar countdowns: normal (like the battery text), large, larger.
pub const COUNTER_SIZES: [u32; 3] = [12, 15, 18];
pub const DEFAULT_COUNTER_SIZE: u32 = 15;

/// Prayer card styles as saved in settings.ini, in the order of the Settings menu.
pub const PRAYER_STYLES: [&str; 3] = ["classic", "timeline", "mihrab"];
/// Looks of the Settings window, likewise.
pub const SETTINGS_STYLES: [&str; 2] = ["live", "board"];
/// Battery card styles, likewise.
pub const BATTERY_STYLES: [&str; 5] = ["classic", "bars", "rings", "cells", "segments"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            cycle_hotkey: "Ctrl+Alt+S".into(),
            notice_monitor: String::new(),
            brightness_link: false,
            first_run_done: false,
            last_setup: None,
            pins_released: false,
            setups: Vec::new(),
            monitors: Vec::new(),
            tray_hidden: Vec::new(),
            layout_fix: true,
            fix_in_games: false,
            keep_translucenttb: false,
            keep_wallpaper: false,
            sonar: false,
            voicemeeter: false,
            obs_sync: false,
            apollo: false,
            arabic: false,
            prayer: true,
            prayer_city: "Riyadh".into(),
            prayer_lang: "ar".into(),
            iqama: crate::prayer::DEFAULT_IQAMA,
            prayer_style: 0,
            prayer_notice: true,
            check_updates: true,
            last_update_check: 0,
            beta_updates: false,
            fix_hotkeys: ["Ctrl+K".into(), "Ctrl+Alt+A".into(), "Ctrl+Alt+E".into(), "Ctrl+Shift+Z".into()],
            obs: Vec::new(),
            mic_mute: false,
            mic_hotkey: "Ctrl+Alt+M".into(),
            sound_mute: false,
            sound_mute_hotkey: "Ctrl+Alt+V".into(),
            headset_switch: false,
            headset_key: String::new(),
            headset_name: String::new(),
            headset_on: String::new(),
            headset_off: String::new(),
            sonar_keep: false,
            sonar_saved: crate::sonar::Saved::default(),
            battery_style: 0,
            mouse_on_card: false,
            notice_style: 0,
            notice_all: false,
            glass: Default::default(),
            glass_colour: None,
            settings_style: 0,
            low_battery: crate::battery::LOW_PERCENT,
            pomodoro: false,
            pomodoro_focus: crate::pomodoro::DEFAULT_FOCUS_MIN,
            pomodoro_break: crate::pomodoro::DEFAULT_BREAK_MIN,
            pomodoro_sound: false,
            counter_size: DEFAULT_COUNTER_SIZE,
            custom: Default::default(),
            battery_hidden: Vec::new(),
            bright_keys: true,
            bright_up: "Ctrl+Alt+Up".into(),
            bright_down: "Ctrl+Alt+Down".into(),
            bright_step: 10,
            buttons: Vec::new(),
        }
    }
}

impl Settings {
    pub fn calibration(&self, edid: &str) -> Calibration {
        self.monitors.iter().find(|(k, _)| k == edid).map(|(_, c)| *c).unwrap_or_default()
    }

    pub fn set_calibration(&mut self, edid: &str, c: Calibration) {
        match self.monitors.iter_mut().find(|(k, _)| k == edid) {
            Some(slot) => slot.1 = c,
            None => self.monitors.push((edid.to_string(), c)),
        }
    }

    pub fn to_text(&self) -> String {
        let mut o = String::from("[general]\n");
        o += &format!("cycle_hotkey = {}\n", or_none(&self.cycle_hotkey));
        o += &format!("notice_monitor = {}\n", self.notice_monitor);
        o += &format!("brightness_link = {}\n", self.brightness_link);
        o += &format!("first_run_done = {}\n", self.first_run_done);
        if let Some(l) = &self.last_setup {
            o += &format!("last_setup = {l}\n");
        }
        o += &format!("pins_released = {}\n", self.pins_released);
        o += &format!("tray_hidden = {}\n", self.tray_hidden.join(","));
        o += &format!("layout_fix = {}\n", self.layout_fix);
        o += &format!("fix_in_games = {}\n", self.fix_in_games);
        o += &format!("keep_translucenttb = {}\n", self.keep_translucenttb);
        o += &format!("keep_wallpaper = {}\n", self.keep_wallpaper);
        o += &format!("sonar = {}\nvoicemeeter = {}\nobs_sync = {}\n", self.sonar, self.voicemeeter, self.obs_sync);
        o += &format!("apollo = {}\n", self.apollo);
        o += &format!("language = {}\n", if self.arabic { "ar" } else { "en" });
        let iq: Vec<String> = self.iqama.iter().map(u32::to_string).collect();
        o += &format!("prayer = {}\nprayer_city = {}\nprayer_lang = {}\niqama = {}\n", self.prayer, self.prayer_city, self.prayer_lang, iq.join(","));
        o += &format!("prayer_style = {}\nprayer_notice = {}\n", PRAYER_STYLES[(self.prayer_style as usize).min(PRAYER_STYLES.len() - 1)], self.prayer_notice);
        o += &format!("check_updates = {}\nlast_update_check = {}\n", self.check_updates, self.last_update_check);
        o += &format!("beta_updates = {}\n", self.beta_updates);
        for (k, v) in FIX_KEYS.iter().zip(&self.fix_hotkeys) {
            o += &format!("{k} = {}\n", or_none(v));
        }
        o += &format!("mic_mute = {}\nmic_hotkey = {}\n", self.mic_mute, self.mic_hotkey);
        o += &format!("sound_mute = {}\nsound_mute_hotkey = {}\n", self.sound_mute, self.sound_mute_hotkey);
        o += &format!(
            "headset_switch = {}\nheadset_key = {}\nheadset_name = {}\nheadset_on = {}\nheadset_off = {}\n",
            self.headset_switch, self.headset_key, self.headset_name, self.headset_on, self.headset_off
        );
        let sv = &self.sonar_saved;
        o += &format!(
            "sonar_keep = {}\nsonar_outputs = {}\nsonar_outputs_excluded = {}\nsonar_mics = {}\nsonar_mics_excluded = {}\n",
            self.sonar_keep,
            sv.outputs.join(" | "),
            sv.outputs_excluded.join(" | "),
            sv.mics.join(" | "),
            sv.mics_excluded.join(" | ")
        );
        o += &format!("battery_style = {}\n", BATTERY_STYLES[(self.battery_style as usize).min(BATTERY_STYLES.len() - 1)]);
        o += &format!("mouse_on_card = {}\n", self.mouse_on_card);
        o += &format!("notice_style = {}\n", crate::notice::STYLES[(self.notice_style as usize).min(crate::notice::STYLES.len() - 1)]);
        o += &format!("notice_all = {}\n", self.notice_all);
        o += &format!("glass = {}\n", self.glass.percent());
        o += &format!("glass_colour = {}\n", self.glass_colour.map_or("auto".into(), |c| format!("#{c:06X}")));
        o += &format!("settings_style = {}\n", SETTINGS_STYLES[(self.settings_style as usize).min(SETTINGS_STYLES.len() - 1)]);
        o += &format!("low_battery = {}\n", self.low_battery);
        o += &format!("pomodoro = {}\npomodoro_focus = {}\npomodoro_break = {}\npomodoro_sound = {}\n", self.pomodoro, self.pomodoro_focus, self.pomodoro_break, self.pomodoro_sound);
        o += &format!("counter_size = {}\n", self.counter_size);
        o += &self.custom.to_text();
        o += &format!("battery_hidden = {}\n", self.battery_hidden.join(","));
        o += &format!("bright_keys = {}\nbright_up = {}\nbright_down = {}\nbright_step = {}\n", self.bright_keys, or_none(&self.bright_up), or_none(&self.bright_down), self.bright_step);
        for b in &self.buttons {
            o += &b.to_text();
        }
        for s in &self.setups {
            o += &format!("\n[setup {}]\n", s.name);
            o += &format!("default_id = {}\ndefault_name = {}\n", s.default_output.id, s.default_output.name);
            o += &format!("comms_id = {}\ncomms_name = {}\n", s.comms_output.id, s.comms_output.name);
            o += &format!("pins = {}\n", if s.pins == PinPolicy::Release { "release" } else { "keep" });
        }
        for (k, c) in &self.monitors {
            o += &format!("\n[monitor {k}]\nmin = {}\nmax = {}\n", c.min, c.max);
        }
        for r in &self.obs {
            o += &format!("\n[obs {}]\nscene = {}\n", r.setup, r.scene);
            let audio: Vec<String> = r.audio.iter().map(|(i, d)| format!("{i} => {d}")).collect();
            o += &format!("audio = {}\n", audio.join(" ; "));
        }
        o
    }

    /// The OBS rule for a setup, if any.
    pub fn obs_rule(&self, setup: &str) -> Option<&ObsRule> {
        self.obs.iter().find(|r| r.setup == setup)
    }

    /// Unknown keys and sections are ignored; missing values keep their defaults.
    pub fn from_text(text: &str) -> Self {
        enum Sec {
            None,
            General,
            Setup(String, [Option<String>; 5]),
            Monitor(String, Calibration),
            Obs(ObsRule),
            Button(crate::buttons::Button),
        }
        fn flush(sec: Sec, s: &mut Settings) {
            match sec {
                Sec::Setup(name, [Some(did), dn, Some(cid), cn, pins]) => s.setups.push(SoundSetup {
                    name,
                    default_output: DeviceRef { id: did, name: dn.unwrap_or_default() },
                    comms_output: DeviceRef { id: cid, name: cn.unwrap_or_default() },
                    pins: if pins.as_deref() == Some("release") { PinPolicy::Release } else { PinPolicy::Keep },
                }),
                Sec::Monitor(k, c) => s.monitors.push((k, c)),
                Sec::Obs(r) if !r.scene.is_empty() => s.obs.push(r),
                Sec::Button(b) => {
                    crate::buttons::add(&mut s.buttons, b);
                }
                _ => {}
            }
        }
        let mut s = Settings::default();
        let mut sec = Sec::None;
        let mut saw_integrations = false;
        let mut legacy_tray: Option<Vec<String>> = None;
        let mut saw_hidden = false;
        for line in text.lines().map(str::trim) {
            if let Some(h) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                flush(std::mem::replace(&mut sec, Sec::None), &mut s);
                sec = if h == "general" {
                    Sec::General
                } else if h == "button" {
                    Sec::Button(Default::default())
                } else if let Some(n) = h.strip_prefix("setup ").map(str::trim).filter(|n| !n.is_empty()) {
                    Sec::Setup(n.to_string(), Default::default())
                } else if let Some(n) = h.strip_prefix("monitor ").map(str::trim).filter(|n| !n.is_empty()) {
                    Sec::Monitor(n.to_string(), Calibration::default())
                } else if let Some(n) = h.strip_prefix("obs ").map(str::trim).filter(|n| !n.is_empty()) {
                    Sec::Obs(ObsRule { setup: n.to_string(), ..Default::default() })
                } else {
                    Sec::None
                };
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim().to_string());
            match &mut sec {
                Sec::General => match k {
                    "cycle_hotkey" if !v.is_empty() => s.cycle_hotkey = keys(v),
                    "notice_monitor" if !v.is_empty() => s.notice_monitor = v,
                    "brightness_link" => s.brightness_link = v == "true",
                    "first_run_done" => s.first_run_done = v == "true",
                    "last_setup" if !v.is_empty() => s.last_setup = Some(v),
                    "pins_released" => s.pins_released = v == "true",
                    "layout_fix" => s.layout_fix = v == "true",
                    "fix_in_games" => s.fix_in_games = v == "true",
                    "keep_translucenttb" => s.keep_translucenttb = v == "true",
                    "keep_wallpaper" => s.keep_wallpaper = v == "true",
                    "sonar" | "voicemeeter" | "obs_sync" => {
                        saw_integrations = true;
                        let on = v == "true";
                        match k {
                            "sonar" => s.sonar = on,
                            "voicemeeter" => s.voicemeeter = on,
                            _ => s.obs_sync = on,
                        }
                    }
                    "apollo" => s.apollo = v == "true",
                    "language" => s.arabic = v.eq_ignore_ascii_case("ar"),
                    "prayer" => s.prayer = v != "false",
                    "prayer_city" if !v.is_empty() => s.prayer_city = v,
                    "prayer_lang" if !v.is_empty() => s.prayer_lang = v,
                    "prayer_notice" => s.prayer_notice = v != "false",
                    "prayer_style" => {
                        if let Some(i) = PRAYER_STYLES.iter().position(|n| *n == v) {
                            s.prayer_style = i as u32;
                        }
                    }
                    "iqama" => {
                        let n: Vec<u32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if let Ok(a) = <[u32; 5]>::try_from(n) {
                            s.iqama = a;
                        }
                    }
                    "check_updates" => s.check_updates = v != "false",
                    "last_update_check" => s.last_update_check = v.parse().unwrap_or(0),
                    "beta_updates" => s.beta_updates = v == "true",
                    "mic_mute" => s.mic_mute = v == "true",
                    "mic_hotkey" if !v.is_empty() => s.mic_hotkey = v,
                    "sound_mute" => s.sound_mute = v == "true",
                    "sound_mute_hotkey" if !v.is_empty() => s.sound_mute_hotkey = v,
                    "headset_switch" => s.headset_switch = v == "true",
                    "headset_key" => s.headset_key = v,
                    "headset_name" => s.headset_name = v,
                    "headset_on" => s.headset_on = v,
                    "headset_off" => s.headset_off = v,
                    "sonar_keep" => s.sonar_keep = v == "true",
                    "sonar_outputs" => s.sonar_saved.outputs = names(&v),
                    "sonar_outputs_excluded" => s.sonar_saved.outputs_excluded = names(&v),
                    "sonar_mics" => s.sonar_saved.mics = names(&v),
                    "sonar_mics_excluded" => s.sonar_saved.mics_excluded = names(&v),
                    "notice_all" => s.notice_all = v == "true",
                    "notice_style" => {
                        if let Some(i) = crate::notice::STYLES.iter().position(|n| *n == v) {
                            s.notice_style = i as u32;
                        }
                    }
                    "glass" => {
                        if let Ok(n) = v.parse::<u8>() {
                            s.glass = crate::glass::Clear::new(n);
                        }
                    }
                    "glass_colour" => s.glass_colour = v.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()),
                    "settings_style" => {
                        if let Some(i) = SETTINGS_STYLES.iter().position(|n| *n == v) {
                            s.settings_style = i as u32;
                        }
                    }
                    "mouse_on_card" => s.mouse_on_card = v == "true",
                    "battery_style" => {
                        if let Some(i) = BATTERY_STYLES.iter().position(|n| *n == v) {
                            s.battery_style = i as u32;
                        }
                    }
                    "low_battery" => {
                        if let Ok(n) = v.parse::<u8>() {
                            s.low_battery = n.clamp(crate::battery::LOW_MIN, crate::battery::LOW_MAX);
                        }
                    }
                    "pomodoro" => s.pomodoro = v == "true",
                    "pomodoro_sound" => s.pomodoro_sound = v == "true",
                    "pomodoro_focus" => {
                        if let Ok(n) = v.parse::<u32>() {
                            s.pomodoro_focus = n.clamp(1, crate::pomodoro::MAX_FOCUS_MIN);
                        }
                    }
                    "pomodoro_break" => {
                        if let Ok(n) = v.parse::<u32>() {
                            s.pomodoro_break = n.clamp(1, crate::pomodoro::MAX_BREAK_MIN);
                        }
                    }
                    "counter_size" => {
                        if let Some(n) = v.parse::<u32>().ok().filter(|n| COUNTER_SIZES.contains(n)) {
                            s.counter_size = n;
                        }
                    }
                    k if FIX_KEYS.contains(&k) && !v.is_empty() => {
                        let i = FIX_KEYS.iter().position(|f| *f == k).unwrap();
                        s.fix_hotkeys[i] = keys(v);
                    }
                    k if s.custom.read(k, &v) => {}
                    "tray_hidden" => {
                        saw_hidden = true;
                        s.tray_hidden = list(&v);
                    }
                    "battery_hidden" => s.battery_hidden = list(&v),
                    "bright_keys" => s.bright_keys = v != "false",
                    "bright_up" if !v.is_empty() => s.bright_up = keys(v),
                    "bright_down" if !v.is_empty() => s.bright_down = keys(v),
                    "bright_step" => {
                        if let Some(n) = v.parse::<u32>().ok().filter(|n| BRIGHT_STEPS.contains(n)) {
                            s.bright_step = n;
                        }
                    }
                    "tray_batteries" => legacy_tray = Some(list(&v)),
                    _ => {}
                },
                Sec::Setup(_, f) => {
                    let i = match k {
                        "default_id" => 0,
                        "default_name" => 1,
                        "comms_id" => 2,
                        "comms_name" => 3,
                        "pins" => 4,
                        _ => continue,
                    };
                    if !v.is_empty() {
                        f[i] = Some(v);
                    }
                }
                Sec::Monitor(_, c) => match (k, v.parse::<u32>()) {
                    ("min", Ok(n)) => c.min = n,
                    ("max", Ok(n)) => c.max = n,
                    _ => {}
                },
                Sec::Obs(r) => match k {
                    "scene" => r.scene = v,
                    // "Input => Device name ; Input 2 => Device name 2"
                    "audio" => {
                        r.audio = v
                            .split(" ; ")
                            .filter_map(|p| p.split_once("=>"))
                            .map(|(i, d)| (i.trim().to_string(), d.trim().to_string()))
                            .filter(|(i, d)| !i.is_empty() && !d.is_empty())
                            .collect()
                    }
                    _ => {}
                },
                Sec::Button(b) => b.read(k, &v),
                Sec::None => {}
            }
        }
        flush(sec, &mut s);
        // Before 1.4 the strip showed only devices picked in tray_batteries, out of the built-in
        // ones. Keep that choice: the built-ins that weren't picked stay hidden.
        if let (false, Some(picked)) = (saw_hidden, legacy_tray) {
            if !picked.is_empty() {
                s.tray_hidden = ["viper", "nova7"].iter().filter(|k| !picked.iter().any(|p| p == *k)).map(|k| k.to_string()).collect();
            }
        }
        // The GAMING DONGLE left the battery list (owner, 2026-12-22: it has no battery to read).
        // Its "on" only meant plugged in, so a headset switch set to it never fired.
        s.tray_hidden.retain(|k| k != REMOVED_DONGLE);
        if s.headset_key == REMOVED_DONGLE {
            s.headset_key.clear();
            s.headset_name.clear();
        }
        // A settings file from before integrations existed belongs to the owner's own install,
        // which used Sonar, Voicemeeter and OBS: keep them on so nothing changes for it.
        if !saw_integrations && s.first_run_done {
            s.sonar = true;
            s.voicemeeter = true;
            s.obs_sync = true;
        }
        s
    }
}

/// A shortcut whose keys were taken away is written as `none`: an empty line was always the one it
/// came with.
const NO_KEYS: &str = "none";

fn or_none(keys: &str) -> &str {
    if keys.is_empty() { NO_KEYS } else { keys }
}

fn keys(v: String) -> String {
    if v.eq_ignore_ascii_case(NO_KEYS) { String::new() } else { v }
}

/// The key the GAMING DONGLE had in the battery list.
const REMOVED_DONGLE: &str = "dongle";

fn list(v: &str) -> Vec<String> {
    v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}

/// Device names, which may hold commas, are kept with " | " between them.
fn names(v: &str) -> Vec<String> {
    v.split('|').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}

const FIX_KEYS: [&str; 4] = ["fix_smart", "fix_arabic", "fix_english", "fix_undo"];

/// A hotkey as RegisterHotKey wants it: (MOD_* flags, virtual-key code).
pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let parts: Vec<String> = s.split('+').map(|p| p.trim().to_ascii_lowercase()).collect();
    let (key, mods) = parts.split_last()?;
    let mut m = 0;
    for p in mods {
        m |= match p.as_str() {
            "alt" => 0x1,
            "ctrl" | "control" => 0x2,
            "shift" => 0x4,
            "win" => 0x8,
            _ => return None,
        };
    }
    Some((m, crate::shortcuts::key_code(key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::{Button, Kind};

    #[test]
    fn a_button_that_makes_no_sense_is_dropped() {
        let t = "[button]\nname = A\nkind = folder\nopen = C:\\A\n[button]\nname = B\nkind = site\nopen = javascript:x\n[button]\nopen = C:\\C\n[button]\nname = D\nkind = folder\nopen = C:\\A\n";
        let s = Settings::from_text(t);
        assert_eq!(s.buttons.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["A"]);
    }

    fn sample() -> Settings {
        Settings {
            cycle_hotkey: "F13".into(),
            notice_monitor: "BNQ7F32".into(),
            brightness_link: true,
            first_run_done: true,
            last_setup: Some("Voicemeeter".into()),
            pins_released: true,
            setups: vec![
                SoundSetup {
                    name: "Sonar".into(),
                    default_output: DeviceRef { id: "{0.0.0.00000000}.{29732a4e}".into(), name: "SteelSeries Sonar - Gaming".into() },
                    comms_output: DeviceRef { id: "{0.0.0.00000000}.{a1798f92}".into(), name: "SteelSeries Sonar - Chat".into() },
                    pins: PinPolicy::Keep,
                },
                SoundSetup {
                    name: "Voicemeeter".into(),
                    default_output: DeviceRef { id: "{0.0.0.00000000}.{88b25cde}".into(), name: "Speakers (VB-Audio Voicemeeter VAIO)".into() },
                    comms_output: DeviceRef { id: "{0.0.0.00000000}.{88b25cde}".into(), name: "Speakers (VB-Audio Voicemeeter VAIO)".into() },
                    pins: PinPolicy::Release,
                },
            ],
            monitors: vec![("BNQ7F32".into(), Calibration { min: 30, max: 100 }), ("AUS27EF".into(), Calibration::default())],
            tray_hidden: vec!["nova7".into()],
            layout_fix: false,
            fix_in_games: true,
            keep_translucenttb: false,
            keep_wallpaper: false,
            sonar: true,
            voicemeeter: false,
            obs_sync: true,
            apollo: true,
            arabic: true,
            prayer: false,
            prayer_city: "Jazan".into(),
            prayer_lang: "en".into(),
            iqama: [20, 15, 15, 5, 15],
            prayer_style: 2,
            prayer_notice: false,
            check_updates: false,
            last_update_check: 1_796_000_000,
            beta_updates: true,
            fix_hotkeys: ["F14".into(), "Ctrl+Alt+1".into(), "Ctrl+Alt+2".into(), "Ctrl+Alt+Z".into()],
            obs: vec![
                ObsRule {
                    setup: "Sonar".into(),
                    scene: "Record".into(),
                    audio: vec![("Game".into(), "SteelSeries Sonar - Gaming".into()), ("Discord".into(), "SteelSeries Sonar - Chat".into())],
                },
                ObsRule { setup: "Voicemeeter".into(), scene: "2p".into(), audio: vec![("Audio Output Capture".into(), "Voicemeeter VAIO".into())] },
            ],
            mic_mute: true,
            mic_hotkey: "F15".into(),
            sound_mute: true,
            sound_mute_hotkey: "Ctrl+Alt+V".into(),
            headset_switch: true,
            headset_key: "nova7".into(),
            headset_name: "Arctis Nova 7".into(),
            headset_on: "Arctis Nova 7".into(),
            headset_off: "Monitor speakers".into(),
            sonar_keep: true,
            sonar_saved: crate::sonar::Saved {
                outputs: vec!["Headphones (2- Arctis Nova 7)".into(), "VG27AQ3A (NVIDIA High Definition Audio)".into()],
                outputs_excluded: vec!["Headphones (GAMING DONGLE)".into(), "Realtek Digital Output (2- Realtek(R) Audio)".into()],
                mics: vec!["Microphone (HyperX Quadcast)".into()],
                mics_excluded: vec![],
            },
            battery_style: 3,
            mouse_on_card: true,
            notice_style: 2,
            notice_all: true,
            glass: crate::glass::Clear::new(85),
            glass_colour: Some(0x3D7BFF),
            settings_style: 1,
            low_battery: 20,
            pomodoro: true,
            pomodoro_focus: 50,
            pomodoro_break: 10,
            pomodoro_sound: true,
            counter_size: 18,
            custom: {
                let mut c = crate::custom::Custom::default();
                c.menu.step(2, -2);
                c.menu_parts.show(crate::custom::AWAKE, false);
                c.messages.stay(crate::custom::Kind::Sound, 2);
                c
            },
            battery_hidden: vec!["nova7".into()],
            bright_keys: false,
            bright_up: "F16".into(),
            bright_down: "F17".into(),
            bright_step: 5,
            buttons: vec![
                Button { kind: Kind::Program, name: "Steam".into(), target: r"shell:AppsFolder\{6D809377}\Steam\steam.exe".into(), hidden: false },
                Button { kind: Kind::Site, name: "a = b ] c".into(), target: "https://example.com/a?b=c=d#[e]".into(), hidden: true },
            ],
        }
    }

    #[test]
    fn obs_rules_parse_with_spaces_and_equals_in_names() {
        let t = "[obs Sonar]\nscene = My Scene = 1\naudio = Game => SteelSeries Sonar - Gaming ; Audio Output Capture => Speakers (VB-Audio Voicemeeter VAIO)\n[obs Empty]\naudio = X => Y\n";
        let s = Settings::from_text(t);
        assert_eq!(s.obs.len(), 1, "a rule without a scene is dropped");
        assert_eq!(s.obs[0].scene, "My Scene = 1");
        assert_eq!(s.obs[0].audio[1], ("Audio Output Capture".into(), "Speakers (VB-Audio Voicemeeter VAIO)".into()));
        assert_eq!(s.obs_rule("Sonar").map(|r| r.audio.len()), Some(2));
        assert!(s.obs_rule("Voicemeeter").is_none());
    }

    #[test]
    fn new_install_starts_plain() {
        let d = Settings::default();
        assert!(!d.keep_translucenttb && !d.keep_wallpaper && !d.sonar && !d.voicemeeter && !d.obs_sync);
        assert!(d.check_updates, "update checks are on by default");
        assert!(!d.beta_updates, "friends get finished versions only");
        assert_eq!(d.notice_monitor, "", "notices go to the primary monitor");
    }

    #[test]
    fn owners_old_settings_keep_their_integrations() {
        // A file written before integrations existed, by an install that had run before.
        let old = "[general]\nfirst_run_done = true\nkeep_translucenttb = true\nkeep_wallpaper = true\n";
        let s = Settings::from_text(old);
        assert!(s.sonar && s.voicemeeter && s.obs_sync, "the owner's install keeps Sonar, Voicemeeter and OBS");
        assert!(s.keep_translucenttb && s.keep_wallpaper);
        // Once written with the switches, they are taken as they are.
        let s = Settings::from_text("[general]\nfirst_run_done = true\nsonar = false\nvoicemeeter = true\nobs_sync = false\n");
        assert!(!s.sonar && s.voicemeeter && !s.obs_sync);
        // A brand-new install never gets them switched on by this rule.
        assert!(!Settings::from_text("[general]\nfirst_run_done = false\n").sonar);
    }
    #[test]
    fn a_saved_gaming_dongle_is_dropped() {
        // Up to 1.5 the battery list had the GAMING DONGLE (no battery to read, always "on").
        // A headset switch set to it goes back to "pick a headset"; the rest stays.
        let s = Settings::from_text("[general]\ntray_hidden = dongle,nova7\nheadset_switch = true\nheadset_key = dongle\nheadset_name = GAMING DONGLE headset\nheadset_on = Sonar\nheadset_off = Monitor\n");
        assert_eq!(s.tray_hidden, vec!["nova7".to_string()]);
        assert_eq!((s.headset_key.as_str(), s.headset_name.as_str()), ("", ""));
        assert!(s.headset_switch);
        assert_eq!((s.headset_on.as_str(), s.headset_off.as_str()), ("Sonar", "Monitor"));
        // Another headset's pick isn't touched.
        let s = Settings::from_text("[general]\nheadset_switch = true\nheadset_key = nova7\nheadset_name = Arctis Nova 7\n");
        assert_eq!((s.headset_key.as_str(), s.headset_name.as_str()), ("nova7", "Arctis Nova 7"));
    }
    #[test]
    fn old_tray_picks_become_hidden_built_ins() {
        // 1.3 picked strip devices out of the three built-ins: the unpicked ones stay off.
        let s = Settings::from_text("[general]\ntray_batteries = viper,nova7\n");
        assert!(s.tray_hidden.is_empty());
        let s = Settings::from_text("[general]\ntray_batteries = viper\n");
        assert_eq!(s.tray_hidden, vec!["nova7".to_string()]);
        // Nothing picked (every new install before 1.4): show every detected device.
        assert!(Settings::from_text("[general]\ntray_batteries = \n").tray_hidden.is_empty());
        // Once saved in the new form, the old key no longer matters.
        assert!(Settings::from_text("[general]\ntray_hidden = \ntray_batteries = viper\n").tray_hidden.is_empty());
    }

    #[test]
    fn battery_pomodoro_and_counter_defaults_and_limits() {
        let d = Settings::default();
        assert_eq!(d.low_battery, 10, "alert at 10% by default");
        assert!(!d.pomodoro, "the timer is off until turned on");
        assert!(!d.pomodoro_sound, "silent until asked for");
        assert_eq!((d.pomodoro_focus, d.pomodoro_break), (25, 5));
        assert_eq!(d.counter_size, 15, "countdowns larger than the battery text");
        let s = Settings::from_text("[general]\nlow_battery = 90\npomodoro_focus = 0\npomodoro_break = 500\ncounter_size = 13\n");
        assert_eq!(s.low_battery, 50);
        assert_eq!((s.pomodoro_focus, s.pomodoro_break), (1, 60));
        assert_eq!(s.counter_size, 15, "a size not offered keeps the default");
        assert_eq!(d.prayer_style, 0, "the classic card by default");
        assert_eq!(d.battery_style, 0);
        assert!(!d.mouse_on_card, "the mouse's settings are off until turned on");
        // An update changes nobody's notices by itself; Settings opens on the live sidebar.
        assert_eq!((d.notice_style, d.notice_all, d.settings_style), (0, false, 0));
        assert_eq!(d.glass.percent(), 50, "the glass as it was designed");
        assert_eq!(Settings::from_text("[general]\nglass = 120\n").glass.percent(), 100);
        assert_eq!(Settings::from_text("[general]\nglass = clear\n").glass, d.glass);
        assert_eq!(d.glass_colour, None);
        assert_eq!(Settings::from_text("[general]\nglass_colour = #3d7bff\n").glass_colour, Some(0x3D7BFF));
        assert_eq!(Settings::from_text("[general]\nglass_colour = blue\n").glass_colour, None);
        let s = Settings::from_text("[general]\nnotice_style = ring\nsettings_style = board\n");
        assert_eq!((s.notice_style, s.settings_style), (3, 1));
        // The first look is gone (owner, 2026-12-22): who had it gets the live sidebar.
        assert_eq!(Settings::from_text("[general]\nsettings_style = classic\n").settings_style, 0);
        // A look that was dropped: back to the sidebar, and saved as that.
        let s = Settings::from_text("[general]\nsettings_style = pictures\n");
        assert_eq!(s.settings_style, 0);
        assert!(s.to_text().contains("settings_style = live\n"));
        assert_eq!(Settings::from_text("[general]\nbattery_style = rings\n").battery_style, 2);
        assert_eq!(Settings::from_text("[general]\nprayer_style = timeline\n").prayer_style, 1);
        assert_eq!(Settings::from_text("[general]\nprayer_style = neon\n").prayer_style, 0, "an unknown style keeps the classic card");
        assert_eq!(Settings::from_text("[general]\nlow_battery = x\n").low_battery, 10);
    }

    #[test]
    fn round_trip_keeps_everything_in_order() {
        let s = sample();
        assert_eq!(Settings::from_text(&s.to_text()), s);
    }

    #[test]
    fn empty_or_junk_gives_defaults() {
        assert_eq!(Settings::from_text(""), Settings::default());
        assert_eq!(Settings::from_text("nonsense\n[weird]\nx=y\n=\n"), Settings::default());
    }

    #[test]
    fn values_may_contain_equals_and_spaces() {
        let t = "[setup My Setup]\ndefault_id = a=b\ndefault_name =  Speakers (X) \ncomms_id=c\ncomms_name=C\npins=release\n";
        let s = Settings::from_text(t);
        assert_eq!(s.setups.len(), 1);
        assert_eq!(s.setups[0].name, "My Setup");
        assert_eq!(s.setups[0].default_output.id, "a=b");
        assert_eq!(s.setups[0].default_output.name, "Speakers (X)");
        assert_eq!(s.setups[0].pins, PinPolicy::Release);
    }

    #[test]
    fn setup_missing_a_device_id_is_dropped() {
        let s = Settings::from_text("[setup Broken]\ndefault_id=a\n");
        assert!(s.setups.is_empty());
    }

    #[test]
    fn hotkeys_parse() {
        assert_eq!(parse_hotkey("Ctrl+Alt+S"), Some((0x2 | 0x1, b'S' as u32)));
        assert_eq!(parse_hotkey("ctrl + alt + up"), Some((0x3, 0x26)));
        assert_eq!(parse_hotkey("Ctrl+Alt+Down"), Some((0x3, 0x28)));
        assert_eq!(parse_hotkey("F13"), Some((0, 0x7C)));
        assert_eq!(parse_hotkey("Shift+Win+F24"), Some((0x4 | 0x8, 0x87)));
        assert_eq!(parse_hotkey("Ctrl+Alt+7"), Some((0x3, b'7' as u32)));
        assert_eq!(parse_hotkey("Ctrl+Shift+Space"), Some((0x6, 0x20)));
        assert_eq!(parse_hotkey("Alt+Pause"), Some((0x1, 0x13)));
        assert_eq!(parse_hotkey("Ctrl+"), None);
        assert_eq!(parse_hotkey("Ctrl+F25"), None);
        assert_eq!(parse_hotkey("Hyper+S"), None);
    }

    /// An update changes nothing for someone who has never arranged anything.
    #[test]
    fn a_file_from_before_customising_looks_as_it_did() {
        let mut old = sample();
        old.custom = Default::default();
        (old.battery_hidden, old.bright_keys) = (Vec::new(), true);
        (old.bright_up, old.bright_down, old.bright_step) = ("Ctrl+Alt+Up".into(), "Ctrl+Alt+Down".into(), 10);
        let new = ["menu", "tray_menu", "taskbar", "settings_pages", "message", "battery_hidden", "bright_"];
        let text: String = old.to_text().lines().filter(|l| !new.iter().any(|n| l.starts_with(n))).map(|l| format!("{l}\n")).collect();
        assert_eq!(Settings::from_text(&text), old);
    }
}
