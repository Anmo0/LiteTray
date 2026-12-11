//! LiteTray: one small tray app for Sound Setups, app volume, monitor brightness,
//! Keep Awake and device batteries. The UI thread runs Slint's event loop; a hidden
//! Win32 window on the same thread receives tray, hotkey and system messages.
#![windows_subsystem = "windows"]

slint::include_modules!();

use litetray::audio_thread::{self, Event, Snapshot};
use litetray::{apollo, batteries, usage, ddc, icon, keeper, layout_fix, obs, updater, osd::Osd, paths, sonar, sys, taskbar, tray::TrayIcon, tray::WM_TRAY};
use litetray_core::brightness::{step, Calibration};
use litetray_core::settings::{parse_hotkey, Settings};
use litetray_core::setup::{matching_setup, next_in_cycle, DeviceRef, PinPolicy, SoundSetup};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

const HK_CYCLE: i32 = 1;
const HK_BRIGHT_UP: i32 = 2;
const HK_BRIGHT_DOWN: i32 = 3;
/// Layout fix: smart, to Arabic, to English, undo.
const HK_FIX: [i32; 4] = [10, 11, 12, 13];
const WM_SHOW_FLYOUT: u32 = WM_APP + 2;
/// The battery strip in the taskbar was clicked.
const WM_STRIP_CLICK: u32 = WM_APP + 3;
const TIMER_DISPLAY: usize = 1;
const TIMER_RESUME: usize = 2;
const MENU_SETTINGS: usize = 1;
const MENU_STARTUP: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_RESTART_EXPLORER: usize = 4;
const MENU_UPDATE: usize = 5;
const KEEP_AWAKE_DOT: u32 = 0x3DDC84;

struct Mon {
    edid: String,
    name: String,
    tx: Sender<ddc::Cmd>,
    /// Level 0..=100 the owner sees; -1 until read.
    level: i32,
    hw_max: u32,
}

/// A city found by the online search, with its names in both languages.
#[derive(Clone)]
struct FoundCity {
    en: String,
    ar: String,
    area_en: String,
    area_ar: String,
    lat: f64,
    lon: f64,
    /// UTC offset for Saudi places (Saudi time); None = found online, use the PC's.
    tz: Option<f64>,
}

struct App {
    settings: Settings,
    hwnd: HWND,
    tray: TrayIcon,
    osd: Option<Osd>,
    audio: Sender<audio_thread::Cmd>,
    snap: Snapshot,
    released: bool,
    current: Option<usize>,
    monitors: Vec<Mon>,
    keep_awake: bool,
    flyout: Flyout,
    flyout_hwnd: Option<HWND>,
    flyout_hidden_at: Instant,
    settings_win: Option<SettingsWindow>,
    status: String,
    hotkey_status: String,
    fix_tx: layout_fix::FixSender,
    /// A full-screen app is in front, so the layout fix hotkeys are released.
    fix_suspended: bool,
    fix_status: String,
    /// The "shortcut taken" notice was shown this session (once is enough).
    fix_taken_told: bool,
    batteries: Vec<batteries::Status>,
    battery_tx: Sender<batteries::Cmd>,
    /// Battery Icons in the tray, by device key.
    strip: taskbar::Strip,
    sonar_tx: Sender<sonar::Cmd>,
    obs_tx: Sender<obs::Cmd>,
    /// Sonar's outputs and the current one; None while Sonar isn't reachable.
    sonar: Option<sonar::State>,
    /// Until this moment the master slider's own value wins over Sonar's read-back (a drag
    /// in progress must not be pulled back by a slightly older reading).
    master_dragged_until: Instant,
    card: BatteryCard,
    card_hwnd: Option<HWND>,
    card_hidden_at: Instant,
    /// Screen rectangle of the strip that opened the card.
    card_anchor: Option<RECT>,
    /// Low-battery alert state per device key (see core::battery::low_battery_alert).
    low_armed: Vec<(String, bool)>,
    /// Last good battery reading per device and when it came. A failed read (Synapse or GG
    /// busy) keeps it for a while, so a device doesn't blink off the strip and shift it.
    battery_last: Vec<(Instant, batteries::Status)>,
    keeper_tx: Sender<keeper::Cmd>,
    /// App icons for the volume rows.
    icons: IconCache,
    updater_tx: Sender<updater::Cmd>,
    /// A newer release found on GitHub.
    update: Option<litetray_core::update::Release>,
    update_status: String,
    usage_status: String,
    /// Cities from the last online search, and its status line in Settings.
    found: Vec<FoundCity>,
    city_search_status: String,
    /// The version the user was last told about (one notification per version).
    update_told: Option<String>,
    /// Started with --update-now: check at once and install whatever is newer.
    update_now: bool,
    /// TranslucentTB keeps closing; the tray menu offers to restart Explorer.
    ttb_stuck: bool,
    /// Apollo's service is running (read when the panel opens and after each switch).
    apollo_on: bool,
    /// A start, stop or setup of Apollo is in progress.
    apollo_busy: bool,
    prayer_card: PrayerCard,
    prayer_hwnd: Option<HWND>,
    prayer_hidden_at: Instant,
    prayer_anchor: Option<RECT>,
    /// The prayer readout last sent to the taskbar strip (it is redrawn only when it changes).
    prayer_item: Option<taskbar::Item>,
    /// Today's prayer times and Hijri date, worked out once per date and place.
    prayer_day: Option<litetray_core::prayer::Day>,
    /// The next prayer tick: at the turn of each minute, or each second while the card is open.
    prayer_timer: slint::Timer,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
static mut TASKBAR_CREATED: u32 = 0;

/// Runs `f` on the app; if it's busy (re-entrant call), retries on the next loop turn.
fn with_app(f: impl FnOnce(&mut App) + 'static) {
    let f = RefCell::new(Some(f));
    let done = APP.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => {
            if let (Some(app), Some(f)) = (g.as_mut(), f.borrow_mut().take()) {
                f(app);
            }
            true
        }
        Err(_) => false,
    });
    if !done {
        if let Some(f) = f.into_inner() {
            slint::Timer::single_shot(Duration::ZERO, move || with_app(f));
        }
    }
}

fn post(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_app(f));
}

fn save_settings(s: &Settings) {
    let _ = paths::write_atomic(&paths::settings_file(), &s.to_text());
}

fn monitor_info(h: windows::Win32::Graphics::Gdi::HMONITOR) -> (RECT, RECT, u32) {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dx, mut dy) = (96u32, 96u32);
    unsafe {
        let _ = GetMonitorInfoW(h, &mut mi);
        let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    (mi.rcMonitor, mi.rcWork, dx)
}

/// Opens a URI (e.g. ms-settings:) on a short-lived thread with its own COM apartment.
fn open_uri(uri: PCWSTR) {
    let uri: Vec<u16> = unsafe { uri.as_wide() }.iter().copied().chain(Some(0)).collect();
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE);
        ShellExecuteW(None, w!("open"), PCWSTR(uri.as_ptr()), None, None, SW_SHOWNORMAL);
    });
}

impl App {
    // ---------- tray, icon, notices ----------

    fn refresh_tray(&mut self) {
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd) }.max(96);
        let size = icon::tray_size(dpi);
        // The logo from the exe's resources (2 = with the Keep Awake dot); drawn glyph as fallback.
        let ic = unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let id = if self.keep_awake { 2usize } else { 1 };
            windows::Win32::UI::Controls::LoadIconWithScaleDown(Some(hinst), PCWSTR(id as *const u16), size, size).ok()
        }
        .or_else(|| icon::make(size, icon::Glyph::Symbol('\u{E767}'), 0xFFFFFF, self.keep_awake.then_some(KEEP_AWAKE_DOT)));
        let setup = self.current.and_then(|i| self.settings.setups.get(i)).map(|s| s.name.as_str()).unwrap_or("—");
        let tip = format!("LiteTray · {setup}{}", if self.keep_awake { " · Keep Awake on" } else { "" });
        self.tray.set(ic, &tip);
    }

    /// The notice goes on the notice monitor (the ZOWIE), found by EDID; primary otherwise.
    fn notice(&self, text: &str) {
        let Some(osd) = &self.osd else { return };
        let target = ddc::displays().into_iter().find(|(_, gdi, _)| ddc::edid_of_gdi(gdi).as_deref() == Some(self.settings.notice_monitor.as_str()));
        let h = match target {
            Some((h, _, _)) => h,
            None => unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) },
        };
        let (_, work, dpi) = monitor_info(h);
        osd.show(text, work, dpi);
    }

    // ---------- hotkeys ----------

    fn register_hotkeys(&mut self) {
        unsafe {
            for id in [HK_CYCLE, HK_BRIGHT_UP, HK_BRIGHT_DOWN] {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.hotkey_status.clear();
        let reg = |id: i32, spec: &str| -> Result<(), String> {
            let (m, vk) = parse_hotkey(spec).ok_or_else(|| format!("Can't read hotkey \"{spec}\"."))?;
            unsafe { RegisterHotKey(Some(self.hwnd), id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, vk) }
                .map_err(|_| format!("{spec} is already used by another app."))
        };
        if let Err(e) = reg(HK_CYCLE, &self.settings.cycle_hotkey.clone()) {
            self.hotkey_status = e;
        }
        let _ = reg(HK_BRIGHT_UP, "Ctrl+Alt+Up");
        let _ = reg(HK_BRIGHT_DOWN, "Ctrl+Alt+Down");
        self.register_fix_hotkeys();
    }

    /// Layout fix hotkeys; released while a full-screen game is in front.
    fn register_fix_hotkeys(&mut self) {
        for id in HK_FIX {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.fix_status.clear();
        if !self.settings.layout_fix || self.fix_suspended {
            return;
        }
        let mut taken = Vec::new();
        for (id, spec) in HK_FIX.iter().zip(self.settings.fix_hotkeys.clone()) {
            let ok = parse_hotkey(&spec).map(|(m, vk)| unsafe { RegisterHotKey(Some(self.hwnd), *id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, vk) }.is_ok()).unwrap_or(false);
            if !ok {
                taken.push(spec);
            }
        }
        if !taken.is_empty() {
            self.fix_status = format!("In use by another app (radd?): {}", taken.join(", "));
            paths::log(&format!("layout fix: {}", self.fix_status));
            // Otherwise the shortcut just does nothing and the owner can't tell why.
            if !self.fix_taken_told && self.osd.is_some() {
                self.fix_taken_told = true;
                self.notice(&format!("{} is used by another app (radd?). Close it and LiteTray's layout fix takes over.", taken.join(", ")));
            }
        }
    }

    fn on_foreground_change(&mut self) {
        let full = layout_fix::foreground_is_fullscreen();
        if full != self.fix_suspended {
            self.fix_suspended = full;
            paths::log(&format!("layout fix hotkeys {}", if full { "released (full-screen app)" } else { "back" }));
            self.register_fix_hotkeys();
        } else if !self.fix_status.is_empty() && !full {
            // A shortcut was taken (radd running): claim it once the other app lets go.
            self.register_fix_hotkeys();
        }
    }

    // ---------- sound setups ----------

    fn apply(&mut self, i: usize, notify: bool) {
        if let Some(s) = self.settings.setups.get(i) {
            // The Voicemeeter setup needs the Voicemeeter app running (owner, 2026-11-30).
            if self.settings.voicemeeter && (s.default_output.name.contains("Voicemeeter") || s.comms_output.name.contains("Voicemeeter")) {
                sys::ensure_voicemeeter();
            }
            let _ = self.audio.send(audio_thread::Cmd::Apply { setup: s.clone(), notify });
        }
    }

    fn cycle(&mut self) {
        let cur = self.current.or_else(|| matching_setup(&self.settings.setups, &self.state()));
        if let Some(i) = next_in_cycle(self.settings.setups.len(), cur) {
            self.apply(i, true);
        } else {
            self.notice("No Sound Setups yet");
        }
    }

    fn state(&self) -> litetray_core::setup::AudioState {
        litetray_core::setup::AudioState { default_output: self.snap.default_output.clone(), comms_output: self.snap.comms_output.clone() }
    }

    fn on_audio(&mut self, ev: Event) {
        paths::log("on_audio");
        match ev {
            Event::Snapshot(s) => {
                self.snap = s;
                if let Some(i) = matching_setup(&self.settings.setups, &self.state()) {
                    self.current = Some(i);
                }
                self.ensure_default_setups();
                self.update_flyout();
                self.update_settings_window();
                self.refresh_tray();
            }
            Event::Applied { name, released, notify, error } => {
                self.released = released;
                self.current = self.settings.setups.iter().position(|s| s.name == name);
                self.settings.last_setup = Some(name.clone());
                self.settings.pins_released = released;
                save_settings(&self.settings);
                self.status = error.clone().unwrap_or_default();
                if notify {
                    match &error {
                        Some(e) => self.notice(&format!("{name}: {e}")),
                        None => self.notice(&name),
                    }
                }
                if error.is_none() {
                    self.sync_obs(&name);
                }
                let _ = self.audio.send(audio_thread::Cmd::Refresh);
            }
            Event::PinsUnsupported(msg) => {
                self.status = format!("App Pins can't be saved on this Windows build ({msg}). Sound Setups still switch outputs.");
                self.update_flyout();
            }
        }
    }

    /// When there are no setups yet: the Sonar and Voicemeeter setups if those integrations are
    /// on and their devices exist; otherwise one setup per output, so the hotkey switches
    /// between your speakers and headphones out of the box.
    fn ensure_default_setups(&mut self) {
        if !self.settings.setups.is_empty() || self.snap.outputs.is_empty() {
            return;
        }
        self.add_integration_setup(0);
        self.add_integration_setup(1);
        if self.settings.setups.is_empty() {
            let plain: Vec<_> = self.snap.outputs.iter().filter(|d| !is_virtual_output(&d.name)).take(4).cloned().collect();
            if plain.len() >= 2 {
                let short = |n: &str| n.split(" (").next().unwrap_or(n).to_string();
                for d in &plain {
                    // "Headphones (2- Arctis Nova 7)": the short name, or the part in brackets
                    // when another output has the same short name.
                    let mut name = short(&d.name);
                    if plain.iter().filter(|o| short(&o.name) == name).count() > 1 {
                        if let Some(inner) = d.name.split_once(" (").map(|(_, r)| r.trim_end_matches(')')) {
                            name = inner.split_once("- ").filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|(_, r)| r).unwrap_or(inner).to_string();
                        }
                    }
                    let dev = DeviceRef { id: d.id.clone(), name: d.name.clone() };
                    self.settings.setups.push(SoundSetup { name, default_output: dev.clone(), comms_output: dev, pins: PinPolicy::Keep });
                }
            }
        }
        if !self.settings.setups.is_empty() {
            save_settings(&self.settings);
        }
    }

    /// Adds the Sonar (0) or Voicemeeter (1) setup when that integration is on, its devices
    /// exist and no setup by that name is there yet.
    fn add_integration_setup(&mut self, which: usize) {
        let find = |needle: &str| self.snap.outputs.iter().find(|d| d.name.contains(needle)).map(|d| DeviceRef { id: d.id.clone(), name: d.name.clone() });
        let setup = match which {
            0 if self.settings.sonar => match (find("Sonar - Gaming"), find("Sonar - Chat")) {
                (Some(g), Some(c)) => Some(SoundSetup { name: "Sonar".into(), default_output: g, comms_output: c, pins: PinPolicy::Keep }),
                _ => None,
            },
            1 if self.settings.voicemeeter => find("Voicemeeter VAIO").map(|v| SoundSetup { name: "Voicemeeter".into(), default_output: v.clone(), comms_output: v, pins: PinPolicy::Release }),
            _ => None,
        };
        if let Some(s) = setup {
            if !self.settings.setups.iter().any(|x| x.name == s.name) {
                self.settings.setups.push(s);
            }
        }
    }
    fn setup_from_current(&self) -> Option<SoundSetup> {
        let name_of = |id: &str| self.snap.outputs.iter().find(|d| d.id == id).map(|d| d.name.clone()).unwrap_or_default();
        if self.snap.default_output.is_empty() {
            return None;
        }
        let mut n = self.settings.setups.len() + 1;
        while self.settings.setups.iter().any(|s| s.name == format!("Setup {n}")) {
            n += 1;
        }
        Some(SoundSetup {
            name: format!("Setup {n}"),
            default_output: DeviceRef { id: self.snap.default_output.clone(), name: name_of(&self.snap.default_output) },
            comms_output: DeviceRef { id: self.snap.comms_output.clone(), name: name_of(&self.snap.comms_output) },
            pins: PinPolicy::Keep,
        })
    }

    // ---------- brightness ----------

    fn set_level(&mut self, i: usize, level: i32) {
        let level = level.clamp(0, 100);
        let targets: Vec<usize> = if self.settings.brightness_link { (0..self.monitors.len()).collect() } else { vec![i] };
        for t in targets {
            let cal = self.settings.calibration(&self.monitors[t].edid);
            let m = &mut self.monitors[t];
            m.level = level;
            let _ = m.tx.send(ddc::Cmd::Set(cal.to_monitor(level as u32, m.hw_max)));
        }
    }

    fn bright_step(&mut self, delta: i32) {
        paths::log(&format!("bright step {delta}"));
        if self.monitors.is_empty() {
            self.notice("No DDC/CI monitors");
            return;
        }
        if self.settings.brightness_link {
            let base = self.monitors.iter().map(|m| m.level).find(|&l| l >= 0).unwrap_or(50);
            self.set_level(0, step(base as u32, delta) as i32);
        } else {
            for i in 0..self.monitors.len() {
                let base = self.monitors[i].level.max(0) as u32;
                self.set_level(i, step(base, delta) as i32);
            }
        }
        let lv: Vec<String> = self.monitors.iter().map(|m| format!("{}%", m.level)).collect();
        self.notice(&format!("Brightness {}", if self.settings.brightness_link { lv[0].clone() } else { lv.join(" · ") }));
        self.update_flyout();
    }

    fn on_ddc_read(&mut self, edid: &str, cur: u32, max: u32) {
        paths::log(&format!("ddc read {edid} {cur}/{max}"));
        let cal = self.settings.calibration(edid);
        if let Some(m) = self.monitors.iter_mut().find(|m| m.edid == edid) {
            m.hw_max = max;
            m.level = cal.to_level(cur) as i32;
        }
        self.update_flyout();
    }

    fn load_monitors(&mut self) {
        self.monitors.clear();
        for m in ddc::monitors() {
            let name = ddc::friendly_name(&m.edid).unwrap_or_else(|| m.edid.clone());
            let edid = m.edid.clone();
            let tx = ddc::spawn_worker(m, |e, c, x| {
                let e = e.to_string();
                post(move |a| a.on_ddc_read(&e, c, x));
            });
            let _ = tx.send(ddc::Cmd::Read);
            self.monitors.push(Mon { edid, name, tx, level: -1, hw_max: 100 });
        }
    }

    fn reread_monitors(&mut self) {
        for m in &self.monitors {
            let _ = m.tx.send(ddc::Cmd::Read);
        }
    }

    // ---------- flyout ----------

    /// Rows are updated in place: replacing a model rebuilds its rows, and a slider being
    /// dragged would be destroyed mid-drag (Link made every drag step do that).
    /// The default output is one of Sonar's virtual devices and Sonar answers: the master
    /// slider then drives Sonar's own master volume.
    fn master_is_sonar(&self) -> bool {
        let default_name = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.as_str()).unwrap_or("");
        self.settings.sonar && default_name.contains("SteelSeries Sonar") && self.sonar.as_ref().is_some_and(|s| s.master.is_some())
    }

    /// Only the slider rows (master, apps, monitors): cheap enough to run on every drag step.
    fn update_sliders(&self) {
        let f = &self.flyout;
        let master = if self.master_is_sonar() { self.sonar.as_ref().and_then(|s| s.master).unwrap_or(self.snap.master) } else { self.snap.master };
        f.set_master(master);
        let apps: Vec<AppRow> = self.snap.sessions.iter().map(|s| AppRow { pid: s.pid as i32, name: s.name.as_str().into(), volume: s.volume, icon: self.icons.get(s.pid, &s.name) }).collect();
        sync(f.get_apps(), apps, |m| f.set_apps(m));
        let mons: Vec<MonitorRow> = self.monitors.iter().map(|m| MonitorRow { name: m.name.as_str().into(), level: m.level }).collect();
        sync(f.get_monitors(), mons, |m| f.set_monitors(m));
    }

    fn update_flyout(&self) {
        let f = &self.flyout;
        let chips: Vec<SetupChip> = self.settings.setups.iter().enumerate().map(|(i, s)| SetupChip { name: s.name.as_str().into(), active: Some(i) == self.current, index: i as i32 }).collect();
        f.set_setup_rows(chip_rows(chips));
        let outs: Vec<SetupChip> = match &self.sonar {
            Some(s) => s
                .outputs
                .iter()
                .enumerate()
                .map(|(i, d)| SetupChip { name: litetray_core::sonar::short_name(&d.name).into(), active: s.current.as_deref() == Some(d.id.as_str()), index: i as i32 })
                .collect(),
            None => Vec::new(),
        };
        f.set_sonar_rows(chip_rows(outs));
        let out = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.clone()).unwrap_or_else(|| "Output".into());
        let short = if self.master_is_sonar() { "Sonar master".to_string() } else { out.split(" (").next().unwrap_or(&out).to_string() };
        f.set_output_name(short.into());
        self.update_sliders();
        let mons: Vec<MonitorRow> = self.monitors.iter().map(|m| MonitorRow { name: m.name.as_str().into(), level: m.level }).collect();
        sync(f.get_monitors(), mons, |m| f.set_monitors(m));
        f.set_link(self.settings.brightness_link);
        f.set_keep_awake(self.keep_awake);
        f.set_apollo_shown(self.settings.apollo);
        f.set_apollo(self.apollo_on);
        f.set_status(self.status.as_str().into());
        let bats = self.battery_rows();
        sync(f.get_batteries(), bats.clone(), |m| f.set_batteries(m));
        sync(self.card.get_batteries(), bats, |m| self.card.set_batteries(m));
    }

    fn toggle_flyout(&mut self) {
        if self.flyout.window().is_visible() {
            let _ = self.flyout.hide();
            return;
        }
        // A click on the tray icon first deactivates (hides) the flyout; don't reopen it.
        if self.flyout_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        let _ = self.battery_tx.send(batteries::Cmd::ReadNow);
        if self.settings.sonar {
            let _ = self.sonar_tx.send(sonar::Cmd::Refresh);
        }
        if self.settings.apollo && !self.apollo_busy {
            self.apollo_on = apollo::running();
        }
        self.reread_monitors();
        self.update_flyout();
        self.flyout.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.flyout.show();
        self.hook_flyout();
        post(|a| a.place_flyout());
    }

    fn hook_flyout(&mut self) {
        if self.flyout_hwnd.is_some() {
            return;
        }
        let wh = self.flyout.window().window_handle();
        let Ok(h) = wh.window_handle() else { return };
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let hwnd = HWND(w.hwnd.get() as _);
            unsafe {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
                let _ = SetWindowSubclass(hwnd, Some(popup_subclass), 1, POPUP_FLYOUT);
                // Windows 11 rounded corners (8px) with the system border: the outer radius
                // the flyout's inner elements are measured from.
                let round: i32 = 2; // DWMWCP_ROUND
                let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE,
                    &round as *const i32 as _,
                    4,
                );
            }
            self.flyout_hwnd = Some(hwnd);
        }
    }

    /// Bottom-right above the tray icon, inside the work area of its monitor.
    fn place_flyout(&mut self) {
        let size = self.flyout.window().size();
        let anchor = self.tray.rect().unwrap_or_else(|| {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            RECT { left: p.x, top: p.y, right: p.x, bottom: p.y }
        });
        let (_, work, _) = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) });
        let gap = 12;
        let w = size.width as i32;
        let h = size.height as i32;
        let x = (anchor.right - w).clamp(work.left + gap, (work.right - w - gap).max(work.left));
        let y = (work.bottom - h - gap).max(work.top);
        self.flyout.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.flyout_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    // ---------- settings window ----------

    /// (id, display name) for the device pickers: active outputs, plus any missing device a
    /// setup still uses (setups are never deleted because a device is missing).
    fn device_list(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self.snap.outputs.iter().map(|d| (d.id.clone(), d.name.clone())).collect();
        for s in &self.settings.setups {
            for d in [&s.default_output, &s.comms_output] {
                if !v.iter().any(|(id, _)| id == &d.id) {
                    v.push((d.id.clone(), format!("{} (missing)", d.name)));
                }
            }
        }
        v
    }

    fn update_settings_window(&self) {
        let Some(w) = &self.settings_win else { return };
        let devs = self.device_list();
        let idx = |id: &str| devs.iter().position(|(d, _)| d == id).map(|i| i as i32).unwrap_or(-1);
        w.set_devices(ModelRc::new(VecModel::from(devs.iter().map(|(_, n)| SharedString::from(n.as_str())).collect::<Vec<_>>())));
        let setups: Vec<SetupEdit> = self
            .settings
            .setups
            .iter()
            .map(|s| SetupEdit { name: s.name.as_str().into(), default_index: idx(&s.default_output.id), comms_index: idx(&s.comms_output.id), release: s.pins == PinPolicy::Release })
            .collect();
        w.set_setups(ModelRc::new(VecModel::from(setups)));
        w.set_hotkey(self.settings.cycle_hotkey.as_str().into());
        w.set_hotkey_status(self.hotkey_status.as_str().into());
        let cals: Vec<CalibrationEdit> = self
            .monitors
            .iter()
            .map(|m| {
                let c = self.settings.calibration(&m.edid);
                CalibrationEdit { name: m.name.as_str().into(), min: c.min as i32, max: c.max as i32 }
            })
            .collect();
        w.set_calibrations(ModelRc::new(VecModel::from(cals)));
        w.set_monitor_names(ModelRc::new(VecModel::from(self.monitors.iter().map(|m| SharedString::from(m.name.as_str())).collect::<Vec<_>>())));
        w.set_notice_monitor(self.monitors.iter().position(|m| m.edid == self.settings.notice_monitor).map(|i| i as i32).unwrap_or(-1));
        w.set_start_with_windows(sys::starts_with_windows());
        w.set_layout_fix(self.settings.layout_fix);
        w.set_prayer(self.settings.prayer);
        w.set_prayer_lang(if litetray_core::prayer::Lang::from_code(&self.settings.prayer_lang) == litetray_core::prayer::Lang::En { 1 } else { 0 });
        let (labels, current) = self.city_menu();
        w.set_prayer_cities(ModelRc::new(VecModel::from(labels.into_iter().map(SharedString::from).collect::<Vec<_>>())));
        w.set_prayer_city(current as i32);
        w.set_city_results(ModelRc::new(VecModel::from(self.found_labels().into_iter().map(SharedString::from).collect::<Vec<_>>())));
        w.set_city_search_status(self.city_search_status.as_str().into());
        w.set_fix_status(if self.fix_status.is_empty() { format!("Smart {} · Arabic {} · English {} · Undo {}", self.settings.fix_hotkeys[0], self.settings.fix_hotkeys[1], self.settings.fix_hotkeys[2], self.settings.fix_hotkeys[3]).into() } else { self.fix_status.as_str().into() });
        let picks: Vec<BatteryPick> = self
            .present_batteries()
            .iter()
            .map(|s| BatteryPick { name: s.name.as_str().into(), in_tray: !self.settings.tray_hidden.iter().any(|h| *h == s.key) })
            .collect();
        w.set_batteries(ModelRc::new(VecModel::from(picks)));
        w.set_integrations(ModelRc::new(VecModel::from(self.integration_rows())));
        w.set_check_updates(self.settings.check_updates);
        w.set_beta_updates(self.settings.beta_updates);
        w.set_update_status(self.update_status.as_str().into());
        w.set_usage_status(self.usage_status.as_str().into());
        w.set_update_version(self.update.as_ref().map(|r| r.version.as_str()).unwrap_or("").into());
    }

    fn open_settings(&mut self) {
        paths::log("open_settings");
        if self.settings_win.is_none() {
            let Ok(w) = SettingsWindow::new() else { return };
            wire_settings(&w);
            self.settings_win = Some(w);
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        self.update_settings_window();
        if let Some(w) = &self.settings_win {
            let _ = w.show();
        }
    }

    fn device_ref(&self, index: i32) -> Option<DeviceRef> {
        let devs = self.device_list();
        let (id, name) = devs.get(usize::try_from(index).ok()?)?.clone();
        Some(DeviceRef { id, name: name.trim_end_matches(" (missing)").to_string() })
    }

    // ---------- batteries ----------

    fn on_batteries(&mut self, mut v: Vec<batteries::Status>) {
        paths::log(&format!("on_batteries {v:?}"));
        // The odd read fails: hold the last good level for 3 minutes (a failed read makes the
        // battery thread read again in 15 s, so a good one comes well within that).
        for s in v.iter_mut() {
            match s.level {
                batteries::Level::Battery(_) => {
                    self.battery_last.retain(|(_, l)| l.key != s.key);
                    self.battery_last.push((Instant::now(), s.clone()));
                }
                _ => {
                    if let Some((at, l)) = self.battery_last.iter().find(|(_, l)| l.key == s.key) {
                        if at.elapsed() < Duration::from_secs(180) {
                            s.level = l.level.clone();
                        }
                    }
                }
            }
        }
        // A detected device whose read failed isn't in the list at all: keep it too. Not Bluetooth
        // ones: Windows' own connected flag says when they're gone.
        let held = Duration::from_secs(180);
        for (at, l) in &self.battery_last {
            if at.elapsed() < held && !l.key.starts_with("bt:") && !v.iter().any(|s| s.key == l.key) {
                v.push(l.clone());
            }
        }
        self.battery_last.retain(|(at, _)| at.elapsed() < held);
        for s in &v {
            if let batteries::Level::Battery(r) = s.level {
                let slot = match self.low_armed.iter_mut().find(|(k, _)| *k == s.key) {
                    Some(slot) => slot,
                    None => {
                        self.low_armed.push((s.key.clone(), true));
                        self.low_armed.last_mut().unwrap()
                    }
                };
                if litetray_core::battery::low_battery_alert(&mut slot.1, r) {
                    // "Charge your mouse" with the device's own glyph, not a warning sign.
                    let kind = s.kind.noun();
                    let pic = icon::make(64, icon::Glyph::Symbol(device_glyph(s.kind)), 0xFFFFFF, Some(battery_tint(r.percent as u32, false)));
                    self.tray.notify_with(&format!("Charge your {kind}"), &format!("{} is at {}%.", s.name, r.percent), pic);
                }
            }
        }
        // Reads come every 15 s to 2 minutes: only redraw when something changed (and never reset Settings
        // while it's being edited).
        let same = self.batteries.len() == v.len() && self.batteries.iter().zip(&v).all(|(a, b)| a.key == b.key && a.level == b.level);
        if same {
            return;
        }
        self.batteries = v;
        self.refresh_battery_icons();
        self.update_flyout();
        self.update_settings_window();
    }

    /// The devices this PC has, as listed in Settings (and by index in its toggle callback):
    /// nobody sees a list of someone else's hardware.
    fn present_batteries(&self) -> Vec<&batteries::Status> {
        self.batteries.iter().filter(|s| !matches!(s.level, batteries::Level::Unknown)).collect()
    }

    /// Rows for the battery card and the flyout.
    fn battery_rows(&self) -> Vec<BatteryRow> {
        // Only devices that are here: a new user doesn't see a list of someone else's hardware.
        self.batteries
            .iter()
            .filter(|s| !matches!(s.level, batteries::Level::Unknown))
            .map(|s| {
                let (percent, battery, status, tint) = match &s.level {
                    batteries::Level::Battery(r) => (
                        format!("{}%", r.percent),
                        taskbar::battery_glyph(r.percent as u32, r.charging).to_string(),
                        if r.charging { "Charging" } else { "On battery" },
                        battery_tint(r.percent as u32, r.charging),
                    ),
                    batteries::Level::Connected => (String::new(), String::new(), "Connected", 0xFFFFFF),
                    batteries::Level::Unknown => ("\u{2014}".to_string(), String::new(), "Not found", 0xFFFFFF),
                };
                BatteryRow {
                    device: device_glyph(s.kind).to_string().into(),
                    name: s.name.as_str().into(),
                    percent: percent.into(),
                    battery: battery.into(),
                    status: status.into(),
                    tint: slint::Color::from_rgb_u8((tint >> 16) as u8, (tint >> 8) as u8, tint as u8),
                }
            })
            .collect()
    }

    /// The taskbar strip shows every device with a battery reading, except those hidden in Settings.
    fn refresh_battery_icons(&mut self) {
        let items: Vec<taskbar::Item> = self
            .batteries
            .iter()
            .filter(|s| !self.settings.tray_hidden.iter().any(|h| *h == s.key))
            .filter_map(|s| match &s.level {
                batteries::Level::Battery(r) => Some(taskbar::Item {
                    device: device_glyph(s.kind),
                    battery: Some(taskbar::battery_glyph(r.percent as u32, r.charging)),
                    text: format!("{}%", r.percent),
                    tint: battery_tint(r.percent as u32, r.charging),
                    group: taskbar::GROUP_BATTERIES,
                }),
                _ => None,
            })
            .collect();
        let mut items = items;
        items.extend(self.prayer_item.clone());
        self.strip.set(items);
    }

    /// Opens the battery card above the strip that was clicked (primary or ZOWIE taskbar).
    fn toggle_card(&mut self, strip: HWND) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(strip, &mut r) }.is_ok() {
            self.card_anchor = Some(r);
        }
        if self.card.window().is_visible() {
            let _ = self.card.hide();
            return;
        }
        if self.card_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        let _ = self.battery_tx.send(batteries::Cmd::ReadNow);
        self.update_flyout();
        self.card.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.card.show();
        if self.card_hwnd.is_none() {
            if let Ok(h) = self.card.window().window_handle().window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    let hwnd = HWND(w.hwnd.get() as _);
                    unsafe {
                        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
                        let _ = SetWindowSubclass(hwnd, Some(popup_subclass), 2, POPUP_CARD);
                        let round: i32 = 2; // DWMWCP_ROUND
                        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd, windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _, 4);
                    }
                    self.card_hwnd = Some(hwnd);
                }
            }
        }
        post(|a| a.place_card());
    }

    // ---------- prayer times ----------

    /// The Settings city menu (a found city first, when one is chosen, then the Saudi list) and
    /// which entry is the current city.
    fn city_menu(&self) -> (Vec<String>, usize) {
        let list = litetray_core::prayer::cities_in_menu_order();
        let mut labels: Vec<String> = list.iter().map(|c| format!("{} ({})", c.ar, c.name)).collect();
        let setting = &self.settings.prayer_city;
        if setting.contains('|') {
            let c = litetray_core::prayer::city_from_setting(setting, 0.0);
            labels.insert(0, if c.ar == c.name { c.name.to_string() } else { format!("{} ({})", c.ar, c.name) });
            return (labels, 0);
        }
        let current = litetray_core::prayer::city_by_name(setting);
        (labels, list.iter().position(|c| c.name == current.name).unwrap_or(0))
    }

    /// Search results as shown: the name in the card's language, then region and country.
    fn found_labels(&self) -> Vec<String> {
        let ar = litetray_core::prayer::Lang::from_code(&self.settings.prayer_lang) == litetray_core::prayer::Lang::Ar;
        self.found.iter().map(|f| format!("{} — {}", if ar { &f.ar } else { &f.en }, if ar { &f.area_ar } else { &f.area_en })).collect()
    }

    fn set_prayer_city(&mut self, setting: String) {
        self.settings.prayer_city = setting;
        save_settings(&self.settings);
        self.prayer_item = None;
        self.tick_prayer();
        self.update_settings_window();
    }

    /// Finds a city: every Saudi town and village from the built-in list at once, then cities
    /// elsewhere online (Open-Meteo's free geocoding, no account). Only the typed name is sent,
    /// and only when the user presses Search.
    fn search_city(&mut self, q: String) {
        let q = q.trim().to_string();
        if q.chars().count() < 2 {
            return;
        }
        self.found = litetray_core::prayer::search_saudi(&q, 8)
            .into_iter()
            .map(|p| {
                let join = |r: &str, sa: &str, sep: &str| if r.is_empty() { sa.to_string() } else { format!("{r}{sep}{sa}") };
                FoundCity {
                    en: p.en.to_string(),
                    ar: if p.ar.is_empty() { p.en.to_string() } else { p.ar.to_string() },
                    area_en: join(p.region_en, "Saudi Arabia", ", "),
                    area_ar: join(p.region_ar, "السعودية", "، "),
                    lat: p.lat,
                    lon: p.lon,
                    tz: Some(3.0),
                }
            })
            .collect();
        let saudi = self.found.len();
        self.city_search_status = if saudi > 0 { "Pick your city (still looking outside Saudi Arabia…)".into() } else { "Searching…".into() };
        self.update_settings_window();
        std::thread::spawn(move || {
            let ask = |lang: &str| -> Result<Vec<litetray_core::prayer::Found>, String> {
                let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=8&language={lang}&format=json", litetray_core::prayer::url_encode(&q));
                let body = litetray::net::get(&url, "application/json", 8000)?;
                Ok(litetray_core::prayer::parse_found(&String::from_utf8_lossy(&body), if lang == "ar" { "، " } else { ", " }))
            };
            let result = ask("en").and_then(|en| ask("ar").map(|ar| (en, ar)));
            post(move |a| {
                match result {
                    Ok((en, ar)) => {
                        // Saudi places come from the built-in list (more of them, Saudi time).
                        let world: Vec<FoundCity> = en
                            .into_iter()
                            .filter(|e| e.country != "SA")
                            .map(|e| {
                                let a_ = ar.iter().find(|x| x.id == e.id);
                                FoundCity {
                                    ar: a_.map(|x| x.name.clone()).unwrap_or_else(|| e.name.clone()),
                                    area_ar: a_.map(|x| x.area.clone()).unwrap_or_else(|| e.area.clone()),
                                    en: e.name,
                                    area_en: e.area,
                                    lat: e.lat,
                                    lon: e.lon,
                                    tz: None,
                                }
                            })
                            .collect();
                        a.found.truncate(saudi);
                        a.found.extend(world);
                        a.city_search_status = if a.found.is_empty() { "No city found by that name.".into() } else { "Pick your city:".into() };
                    }
                    // Offline Saudi results still stand when the internet is out.
                    Err(e) => {
                        a.city_search_status = if saudi > 0 { "Pick your city (cities outside Saudi Arabia need an internet connection)".into() } else { format!("Search failed: {e}") };
                    }
                }
                a.update_settings_window();
            });
        });
    }

    /// Runs every second: the taskbar readout (redrawn when its text changes) and, while open,
    /// the prayer card's countdowns.
    fn tick_prayer(&mut self) {
        use litetray_core::prayer as p;
        if !self.settings.prayer {
            if self.prayer_item.take().is_some() {
                self.refresh_battery_icons();
            }
            if self.prayer_card.window().is_visible() {
                let _ = self.prayer_card.hide();
            }
            // Off: no ticks at all until it is turned on again (which ticks from Settings).
            self.prayer_timer.stop();
            return;
        }
        let city = p::city_from_setting(&self.settings.prayer_city, sys::utc_offset_hours());
        let unix_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let (y, m, d, now) = p::local(unix_ms / 1000, city.tz);
        // The readout changes only at the turn of a minute (each second while the card is
        // open), so sleep until then instead of waking every second.
        let wait = p::next_tick_ms(unix_ms, self.prayer_card.window().is_visible());
        self.prayer_timer.start(slint::TimerMode::SingleShot, Duration::from_millis(wait), || with_app(|a| a.tick_prayer()));
        let lang = p::Lang::from_code(&self.settings.prayer_lang);
        let ar = lang == p::Lang::Ar;
        // Hijri dates only from Windows' Umm al-Qura calendar (owner, 2026-12-05).
        let day = p::Day::cached(&mut self.prayer_day, (y, m, d), &city, sys::umm_al_qura);
        let (hijri, today, fajr_tomorrow) = (day.hijri, day.today, day.fajr_tomorrow);
        let n = p::next(now, &today, fajr_tomorrow, &self.settings.iqama);
        let name = lang.name(n.prayer);
        // Before the adhan: "العصر 1س 05د"; between adhan and iqama: "الإقامة 12د" in green.
        let iqama_word = if ar { "الإقامة" } else { "Iqama" };
        let (text, tint) = if now < n.adhan { (format!("{name} {}", p::short_in(n.adhan - now, lang)), 0xFFFFFF) } else { (format!("{iqama_word} {}", p::short_in(n.iqama - now, lang)), 0x6CCB5F) };
        let item = taskbar::Item { device: taskbar::MINARET, battery: None, text, tint, group: taskbar::GROUP_PRAYER };
        if self.prayer_item.as_ref() != Some(&item) {
            self.prayer_item = Some(item);
            self.refresh_battery_icons();
        }
        if self.prayer_card.window().is_visible() {
            let c = &self.prayer_card;
            c.set_rtl(ar);
            c.set_face(if ar { sys::arabic_face() } else { "Segoe UI Variable Text" }.into());
            c.set_title_text(if ar { "مواقيت الصلاة" } else { "Prayer Times" }.into());
            // Once the adhan has gone, count the time since it (owner, 2026-12-05: not "Now").
            let passed = now >= n.adhan;
            c.set_adhan_label(match (ar, passed) {
                (true, false) => "الأذان بعد",
                (true, true) => "مضى على الأذان",
                (false, false) => "Adhan in",
                (false, true) => "Since the adhan",
            }
            .into());
            c.set_iqama_label(if ar { "الإقامة بعد" } else { "Iqama in" }.into());
            c.set_col_today(if ar { "اليوم" } else { "Today" }.into());
            c.set_col_adhan(if ar { "الأذان" } else { "Adhan" }.into());
            c.set_col_iqama(if ar { "الإقامة" } else { "Iqama" }.into());
            c.set_hijri(hijri.map(|h| p::hijri_text(h, lang)).unwrap_or_default().into());
            c.set_city(if ar { city.ar.as_ref() } else { city.name.as_ref() }.into());
            let tomorrow = n.prayer == 0 && n.adhan >= 86_400;
            c.set_next_name(if tomorrow { if ar { format!("{name} غدًا") } else { format!("{name} (tomorrow)") } } else { name.to_string() }.into());
            let at = |secs: u32| p::clock_in(secs / 60, lang);
            c.set_adhan_in(p::countdown_in(if passed { now - n.adhan } else { n.adhan - now }, lang).into());
            c.set_adhan_at(at(n.adhan).into());
            c.set_iqama_in(p::countdown_in(n.iqama.saturating_sub(now), lang).into());
            c.set_iqama_at(at(n.iqama).into());
            let mut k = 0;
            let rows: Vec<PrayerRow> = (0..6)
                .map(|i| {
                    // Sunrise has no iqama: its column shows when the sunrise time ends instead.
                    let iqama = if i == 1 {
                        p::clock_in(today[1] + p::SUNRISE_ENDS, lang)
                    } else {
                        let s = p::clock_in(today[i] + self.settings.iqama[k], lang);
                        k += 1;
                        s
                    };
                    PrayerRow { name: lang.name(i).into(), adhan: p::clock_in(today[i], lang).into(), iqama: iqama.into(), next: i == n.prayer && n.adhan < 86_400 }
                })
                .collect();
            sync(c.get_rows(), rows, |m| c.set_rows(m));
        }
    }

    fn toggle_prayer(&mut self, strip: HWND) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(strip, &mut r) }.is_ok() {
            self.prayer_anchor = Some(r);
        }
        if self.prayer_card.window().is_visible() {
            let _ = self.prayer_card.hide();
            return;
        }
        if self.prayer_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        self.prayer_card.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.prayer_card.show();
        self.tick_prayer();
        if self.prayer_hwnd.is_none() {
            self.prayer_hwnd = popup_setup(self.prayer_card.window(), POPUP_PRAYER);
        }
        // The rows arrive with the first tick and the window grows after its next layout:
        // place it now and again once the size is final, so it never hangs off the screen.
        post(|a| a.place_prayer());
        slint::Timer::single_shot(Duration::from_millis(60), || with_app(|a| a.place_prayer()));
    }

    /// Above the taskbar strip, its right edge at the strip's right end (where the prayer
    /// readout is), inside the monitor's work area.
    fn place_prayer(&mut self) {
        let size = self.prayer_card.window().size();
        let anchor = self.prayer_anchor.or_else(|| self.tray.rect()).unwrap_or_default();
        let (_, work, _) = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) });
        let gap = 12;
        let (w, h) = (size.width as i32, size.height as i32);
        let x = (anchor.right - w).max(anchor.left).clamp(work.left + gap, (work.right - w - gap).max(work.left));
        let y = (work.bottom - h - gap).max(work.top);
        self.prayer_card.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.prayer_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    /// Above the battery strip, left edges aligned (the strip sits at the taskbar's far left),
    /// inside the work area of that taskbar's monitor.
    fn place_card(&mut self) {
        let size = self.card.window().size();
        let anchor = self.card_anchor.or_else(|| self.tray.rect()).unwrap_or_default();
        let (_, work, _) = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) });
        let gap = 12;
        let (w, h) = (size.width as i32, size.height as i32);
        let x = anchor.left.clamp(work.left + gap, (work.right - w - gap).max(work.left));
        let y = (work.bottom - h - gap).max(work.top);
        self.card.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.card_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
    /// OBS follows the Sound Setup: its scene, and each named audio input on the right device
    /// (owner, 2026-11-30: Voicemeeter = scene "2p", Sonar = scene "Record").
    fn sync_obs(&mut self, setup: &str) {
        if !self.settings.obs_sync {
            return;
        }
        let Some(rule) = self.settings.obs_rule(setup).cloned() else { return };
        let mut audio = Vec::new();
        for (input, device) in &rule.audio {
            match self.snap.outputs.iter().find(|d| d.name.contains(device.as_str())) {
                Some(d) => audio.push((input.clone(), d.id.clone())),
                None => paths::log(&format!("obs: no output matches \"{device}\" for {input}")),
            }
        }
        let _ = self.obs_tx.send(obs::Cmd::Apply { scene: rule.scene, audio });
    }

    fn on_obs(&mut self, o: obs::Outcome) {
        paths::log(&format!("obs {o:?}"));
        match o {
            obs::Outcome::Done { scene, fixed } if fixed.is_empty() => self.notice(&format!("OBS \u{2192} {scene}")),
            obs::Outcome::Done { scene, fixed } => self.notice(&format!("OBS \u{2192} {scene} (fixed {})", fixed.join(", "))),
            obs::Outcome::NotRunning => {}
            obs::Outcome::Failed(e) => self.notice(&format!("OBS: {e}")),
        }
    }

    fn on_sonar(&mut self, s: Option<sonar::State>) {
        paths::log(&format!("sonar {s:?}"));
        let rows_changed = self.sonar.as_ref().map(|s| s.outputs.len()) != s.as_ref().map(|s| s.outputs.len());
        let mut s = if self.settings.sonar { s } else { None };
        // While the master slider is being dragged, keep its value rather than an older reading.
        if Instant::now() < self.master_dragged_until {
            if let (Some(new), Some(old)) = (s.as_mut(), self.sonar.as_ref()) {
                new.master = old.master;
            }
        }
        self.sonar = s;
        self.update_flyout();
        // The Sonar row arrives after the flyout opened: once it has grown, move it back up
        // so it doesn't run past the taskbar.
        if rows_changed && self.flyout.window().is_visible() {
            slint::Timer::single_shot(Duration::from_millis(40), || with_app(|a| a.place_flyout()));
        }
    }

    /// Sends all of Sonar's output channels to one device (the mic stays where it is).
    fn set_sonar_output(&mut self, i: usize) {
        let Some(s) = self.sonar.as_mut() else { return };
        let Some(d) = s.outputs.get(i).cloned() else { return };
        s.current = Some(d.id.clone());
        // Sonar plays through this device: make sure Windows doesn't have it muted.
        let _ = self.audio.send(audio_thread::Cmd::Unmute(d.id.clone()));
        let _ = self.sonar_tx.send(sonar::Cmd::Set(d.id));
        self.notice(&format!("Sonar \u{2192} {}", litetray_core::sonar::short_name(&d.name)));
        self.update_flyout();
    }

    fn set_keep_awake(&mut self, on: bool) {
        paths::log(&format!("keep awake {on}"));
        self.keep_awake = on;
        sys::keep_awake(on);
        self.refresh_tray();
        self.update_flyout();
    }

    /// The panel's Apollo switch: start or stop its service off the UI thread.
    fn set_apollo(&mut self, on: bool) {
        if self.apollo_busy {
            self.update_flyout();
            return;
        }
        paths::log(&format!("apollo {on}"));
        self.apollo_busy = true;
        self.apollo_on = on;
        self.notice(if on { "Starting Apollo\u{2026}" } else { "Stopping Apollo\u{2026}" });
        std::thread::spawn(move || {
            let r = apollo::set_running(on);
            post(move |a| a.on_apollo(on, r));
        });
    }

    fn on_apollo(&mut self, wanted: bool, r: Result<bool, String>) {
        self.apollo_busy = false;
        match r {
            Ok(running) => {
                self.apollo_on = running;
                let text = match (wanted, running) {
                    (true, true) => "Apollo is on",
                    (false, false) => "Apollo is off",
                    (true, false) => "Apollo didn't start",
                    (false, true) => "Apollo is still running",
                };
                self.notice(text);
            }
            Err(e) => {
                paths::log(&format!("apollo: {e}"));
                self.apollo_on = apollo::running();
                self.notice(&format!("Apollo: {e}"));
            }
        }
        self.update_flyout();
    }

    /// The one-time elevated step (UAC) that lets the switch control Apollo's service.
    fn apollo_setup(&mut self) {
        self.apollo_busy = true;
        std::thread::spawn(|| {
            let r = apollo::setup();
            post(move |a| {
                a.apollo_busy = false;
                match r {
                    Ok(()) => {
                        a.apollo_on = apollo::running();
                        a.notice("Apollo: use the switch in the panel to start and stop it");
                    }
                    Err(e) => {
                        paths::log(&format!("apollo setup: {e}"));
                        a.settings.apollo = false;
                        save_settings(&a.settings);
                        a.notice(&format!("Apollo not set up: {e}"));
                    }
                }
                a.update_flyout();
                a.update_settings_window();
            });
        });
    }

    fn exit(&mut self) {
        let _ = self.audio.send(audio_thread::Cmd::Quit);
        let _ = self.battery_tx.send(batteries::Cmd::Quit);
        let _ = self.sonar_tx.send(sonar::Cmd::Quit);
        let _ = self.obs_tx.send(obs::Cmd::Quit);
        let _ = self.keeper_tx.send(keeper::Cmd::Quit);
        let _ = self.updater_tx.send(updater::Cmd::Quit);
        sys::keep_awake(false);
        self.tray.remove();
        let _ = slint::quit_event_loop();
    }

    fn on_keeper(&mut self, e: keeper::Event) {
        paths::log(&format!("keeper: {e:?}"));
        match e {
            keeper::Event::TtbGaveUp => {
                self.ttb_stuck = true;
                self.notice("TranslucentTB keeps closing. Tray menu: Restart Explorer");
            }
            keeper::Event::WallpaperSaved => self.notice("Wallpaper kept for when Wallpaper Engine is off"),
            // After a crash its helper often stays stuck in Explorer (tested 2026-12-01: the new
            // TranslucentTB ran but the taskbar stayed solid until Explorer restarted).
            keeper::Event::TtbRestarted => {
                self.ttb_stuck = true;
                self.notice("TranslucentTB restarted. Taskbar not clear? Tray menu: Restart Explorer");
            }
        }
    }

    // ---------- updates ----------

    /// Asks GitHub when the last check is 3 days old (or never ran), if checks are on.
    fn maybe_check_updates(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if self.settings.check_updates && litetray_core::update::check_due(now, self.settings.last_update_check) {
            let _ = self.updater_tx.send(updater::Cmd::Check { beta: self.settings.beta_updates });
        }
    }

    fn install_update(&mut self) {
        if let Some(r) = self.update.clone() {
            let _ = self.updater_tx.send(updater::Cmd::Install(r));
        }
    }

    fn on_updater(&mut self, e: updater::Event) {
        paths::log(&format!("updater {e:?}"));
        match e {
            updater::Event::Checked { at } => {
                self.settings.last_update_check = at;
                save_settings(&self.settings);
            }
            updater::Event::Available(r) => {
                self.update_status = format!("LiteTray {} is available (you have {}).", r.version, env!("CARGO_PKG_VERSION"));
                if self.update_told.as_deref() != Some(r.version.as_str()) {
                    self.update_told = Some(r.version.clone());
                    self.tray.notify("LiteTray update", &format!("Version {} is ready. Right-click the tray icon and choose Update.", r.version));
                }
                self.update = Some(r);
                if self.update_now {
                    self.install_update();
                }
            }
            updater::Event::UpToDate => {
                self.update = None;
                self.update_status = format!("You have the latest version ({}).", env!("CARGO_PKG_VERSION"));
            }
            updater::Event::CheckFailed(e) => self.update_status = format!("Couldn't check for updates: {e}"),
            updater::Event::Downloading(v) => {
                self.update_status = format!("Downloading {v}\u{2026}");
                self.notice(&format!("Updating to {v}\u{2026}"));
            }
            updater::Event::Restarting(_) => {
                self.exit();
                return;
            }
            updater::Event::InstallFailed(e) => {
                self.update_status = format!("Update failed: {e}");
                self.notice("Update failed");
            }
        }
        self.update_settings_window();
    }

    // ---------- integrations ----------

    /// (name, what it does, installed here, turned on), in the Settings order.
    fn integration_rows(&self) -> Vec<IntegrationRow> {
        use sys::installed;
        let s = &self.settings;
        [
            ("SteelSeries Sonar", "Pick Sonar's output in the panel; the volume slider sets Sonar's master.", installed::sonar(), s.sonar),
            ("Voicemeeter", "Started in the background when a Sound Setup outputs to it.", installed::voicemeeter(), s.voicemeeter),
            ("OBS Studio", "Switches scene and audio inputs with the Sound Setup ([obs] rules in settings.ini).", installed::obs(), s.obs_sync),
            ("TranslucentTB", "Started again if it stops; offers an Explorer restart when its taskbar effect gets stuck.", installed::translucenttb(), s.keep_translucenttb),
            ("Wallpaper Engine", "Its picture stays as your Windows wallpaper when you turn it off.", installed::wallpaper_engine(), s.keep_wallpaper),
            ("Apollo", "A switch in the panel starts and stops game streaming; Apollo no longer starts with Windows (asks for admin once).", apollo::installed(), s.apollo),
        ]
        .into_iter()
        .map(|(name, detail, found, enabled)| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled })
        .collect()
    }

    fn set_integration(&mut self, i: usize, on: bool) {
        match i {
            0 => {
                self.settings.sonar = on;
                if on {
                    let _ = self.sonar_tx.send(sonar::Cmd::Refresh);
                    self.add_integration_setup(0);
                } else {
                    self.sonar = None;
                }
            }
            1 => {
                self.settings.voicemeeter = on;
                if on {
                    self.add_integration_setup(1);
                }
            }
            2 => self.settings.obs_sync = on,
            3 => self.settings.keep_translucenttb = on,
            4 => self.settings.keep_wallpaper = on,
            5 => {
                self.settings.apollo = on;
                if on && !apollo::ready() {
                    self.apollo_setup();
                }
            }
            _ => return,
        }
        if i >= 3 {
            let _ = self.keeper_tx.send(keeper::Cmd::Set { ttb: self.settings.keep_translucenttb, wallpaper: self.settings.keep_wallpaper });
        }
        save_settings(&self.settings);
        self.update_flyout();
        self.update_settings_window();
    }

    fn context_menu(&mut self) {        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(m, MF_STRING, MENU_SETTINGS, w!("Settings"));
            let flags = if sys::starts_with_windows() { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(m, flags, MENU_STARTUP, w!("Start with Windows"));
            if let Some(r) = &self.update {
                let label = windows::core::HSTRING::from(format!("Update to {}", r.version));
                let _ = AppendMenuW(m, MF_STRING, MENU_UPDATE, &label);
            }
            if self.ttb_stuck {
                let _ = AppendMenuW(m, MF_STRING, MENU_RESTART_EXPLORER, w!("Restart Explorer (clear the taskbar again)"));
            }
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(m, MF_STRING, MENU_EXIT, w!("Exit"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(m);
            match cmd.0 as usize {
                MENU_SETTINGS => self.open_settings(),
                MENU_STARTUP => {
                    let _ = sys::set_start_with_windows(!sys::starts_with_windows());
                }
                MENU_EXIT => self.exit(),
                MENU_UPDATE => self.install_update(),
                MENU_RESTART_EXPLORER => {
                    self.ttb_stuck = false;
                    sys::restart_explorer();
                }
                _ => {}
            }
        }
    }
}

const POPUP_FLYOUT: usize = 1;
const POPUP_CARD: usize = 2;
const POPUP_PRAYER: usize = 3;
/// How many Slint windows are created at startup as popups (flyout, prayer card, battery card).
const POPUP_WINDOWS: usize = 3;

/// A card window as a popup: no taskbar button, hides when it loses focus, rounded corners.
fn popup_setup(win: &slint::Window, which: usize) -> Option<HWND> {
    let wh = win.window_handle();
    let h = wh.window_handle().ok()?;
    let RawWindowHandle::Win32(w) = h.as_raw() else { return None };
    let hwnd = HWND(w.hwnd.get() as _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
        let _ = SetWindowSubclass(hwnd, Some(popup_subclass), which, which);
        let round: i32 = 2; // DWMWCP_ROUND
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd, windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _, 4);
    }
    Some(hwnd)
}

/// The flyout and the battery card hide when they lose focus, like Windows' own flyouts.
unsafe extern "system" fn popup_subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, which: usize) -> LRESULT {
    // LITETRAY_KEEP_FLYOUT keeps them open for screenshots during testing.
    if msg == WM_ACTIVATE && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE && std::env::var_os("LITETRAY_KEEP_FLYOUT").is_none() {
        post(move |a| {
            if which == POPUP_PRAYER {
                a.prayer_hidden_at = Instant::now();
                let _ = a.prayer_card.hide();
            } else if which == POPUP_CARD {
                a.card_hidden_at = Instant::now();
                let _ = a.card.hide();
            } else {
                a.flyout_hidden_at = Instant::now();
                let _ = a.flyout.hide();
            }
        });
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Foreground window changed: release or restore the layout fix hotkeys for full-screen games.
unsafe extern "system" fn on_foreground(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    with_app(|a| a.on_foreground_change());
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    #[allow(static_mut_refs)]
    if msg == TASKBAR_CREATED && msg != 0 {
        with_app(|a| {
            a.tray.mark_lost();
            a.refresh_tray();
            a.refresh_battery_icons();
            let _ = a.keeper_tx.send(keeper::Cmd::ExplorerRestarted);
            a.strip.recheck();
        });
        return LRESULT(0);
    }
    match msg {
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                // NOTIFYICON_VERSION_4: NIN_SELECT (WM_USER) and NIN_KEYSELECT (WM_USER+1).
                0x400 | 0x401 => with_app(|a| a.toggle_flyout()),
                WM_CONTEXTMENU => with_app(|a| a.context_menu()),
                _ => {}
            }
            LRESULT(0)
        }
        WM_SHOW_FLYOUT => {
            with_app(|a| a.toggle_flyout());
            LRESULT(0)
        }
        WM_STRIP_CLICK => {
            let strip = HWND(wp.0 as _);
            if lp.0 as u8 == taskbar::GROUP_PRAYER {
                with_app(move |a| a.toggle_prayer(strip));
            } else {
                with_app(move |a| a.toggle_card(strip));
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wp.0 as i32 {
                HK_CYCLE => with_app(|a| a.cycle()),
                HK_BRIGHT_UP => with_app(|a| a.bright_step(10)),
                HK_BRIGHT_DOWN => with_app(|a| a.bright_step(-10)),
                id @ 10..=12 => with_app(move |a| {
                    let mode = [layout_fix::Mode::Smart, layout_fix::Mode::ToArabic, layout_fix::Mode::ToEnglish][(id - 10) as usize];
                    let _ = a.fix_tx.send(layout_fix::Cmd::Fix(mode));
                }),
                13 => with_app(|a| {
                    let _ = a.fix_tx.send(layout_fix::Cmd::Undo);
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
            // Debounced: monitors appear and vanish in bursts.
            SetTimer(Some(hwnd), TIMER_DISPLAY, 1500, None);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => {
            // The taskbar moved, resized or changed height: put the strips back in place.
            with_app(|a| a.strip.recheck());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_POWERBROADCAST => {
            if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                // Monitors ignore DDC/CI for a few seconds after wake (R14).
                SetTimer(Some(hwnd), TIMER_RESUME, 4000, None);
            }
            LRESULT(1)
        }
        WM_TIMER => {
            let _ = KillTimer(Some(hwnd), wp.0);
            match wp.0 {
                TIMER_DISPLAY => with_app(|a| {
                    // A monitor added or removed adds or drops a secondary taskbar.
                    a.strip.recheck();
                    // A charging cable plugged in or out is a device change too.
                    let _ = a.battery_tx.send(batteries::Cmd::DevicesChanged);
                    a.load_monitors();
                    a.update_flyout();
                }),
                TIMER_RESUME => with_app(|a| {
                    a.reread_monitors();
                    // The clock jumped while asleep: show the right prayer at once.
                    a.tick_prayer();
                }),
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn wire_flyout(f: &Flyout) {
    f.on_setup_clicked(|i| with_app(move |a| a.apply(i as usize, true)));
    f.on_sonar_output_clicked(|i| with_app(move |a| a.set_sonar_output(i as usize)));
    // Each move also updates the slider rows, so the number beside a slider follows it while
    // it is dragged (it used to stay put until the flyout reopened).
    f.on_master_moved(|v| with_app(move |a| {
        if a.master_is_sonar() {
            // Sonar ignores its devices' Windows volume: set Sonar's own master instead.
            if let Some(s) = a.sonar.as_mut() {
                s.master = Some(v);
            }
            a.master_dragged_until = Instant::now() + Duration::from_millis(800);
            let _ = a.sonar_tx.send(sonar::Cmd::SetMaster(v));
        } else {
            a.snap.master = v;
            let _ = a.audio.send(audio_thread::Cmd::SetMaster(v));
        }
        a.update_sliders();
    }));
    f.on_app_moved(|pid, v| with_app(move |a| {
        if let Some(s) = a.snap.sessions.iter_mut().find(|s| s.pid == pid as u32) {
            s.volume = v;
        }
        let _ = a.audio.send(audio_thread::Cmd::SetApp(pid as u32, v));
        a.update_sliders();
    }));
    f.on_monitor_moved(|i, level| with_app(move |a| {
        a.set_level(i as usize, level);
        a.update_sliders();
    }));
    f.on_link_toggled(|on| with_app(move |a| {
        a.settings.brightness_link = on;
        save_settings(&a.settings);
        if on {
            let base = a.monitors.iter().map(|m| m.level).find(|&l| l >= 0).unwrap_or(50);
            a.set_level(0, base);
            a.update_flyout();
        }
    }));
    f.on_keep_awake_toggled(|on| with_app(move |a| a.set_keep_awake(on)));
    f.on_apollo_toggled(|on| with_app(move |a| a.set_apollo(on)));
}

fn wire_settings(w: &SettingsWindow) {
    w.on_add_from_current(|| with_app(|a| {
        if let Some(s) = a.setup_from_current() {
            a.settings.setups.push(s);
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_setup_changed(|i, e| with_app(move |a| {
        let i = i as usize;
        let (d, c) = (a.device_ref(e.default_index), a.device_ref(e.comms_index));
        let Some(s) = a.settings.setups.get_mut(i) else { return };
        let renamed = s.name != e.name.as_str();
        if !e.name.trim().is_empty() {
            s.name = e.name.trim().to_string();
        }
        if let Some(d) = d {
            s.default_output = d;
        }
        if let Some(c) = c {
            s.comms_output = c;
        }
        s.pins = if e.release { PinPolicy::Release } else { PinPolicy::Keep };
        save_settings(&a.settings);
        // Rebuilding the list while typing a name would steal the text box's focus.
        if !renamed {
            a.update_settings_window();
        }
        a.update_flyout();
    }));
    w.on_move_setup(|from, to| with_app(move |a| {
        let (f, t) = (from as usize, to as usize);
        if f < a.settings.setups.len() && t < a.settings.setups.len() {
            a.settings.setups.swap(f, t);
            a.current = a.current.map(|c| if c == f { t } else if c == t { f } else { c });
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_delete_setup(|i| with_app(move |a| {
        let i = i as usize;
        if i < a.settings.setups.len() {
            a.settings.setups.remove(i);
            a.current = None;
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_apply_hotkey(|t| with_app(move |a| {
        a.settings.cycle_hotkey = t.trim().to_string();
        a.register_hotkeys();
        save_settings(&a.settings);
        a.update_settings_window();
    }));
    w.on_calibration_changed(|i, min, max| with_app(move |a| {
        if let Some(m) = a.monitors.get(i as usize) {
            let edid = m.edid.clone();
            a.settings.set_calibration(&edid, Calibration { min: min.max(0) as u32, max: max.max(0) as u32 });
            save_settings(&a.settings);
            let lv = a.monitors[i as usize].level;
            if lv >= 0 {
                a.set_level(i as usize, lv);
            }
        }
    }));
    w.on_notice_monitor_changed(|i| with_app(move |a| {
        if let Some(m) = a.monitors.get(i as usize) {
            a.settings.notice_monitor = m.edid.clone();
            save_settings(&a.settings);
            a.notice("Notices show here");
        }
    }));
    w.on_start_with_windows_toggled(|on| {
        let _ = sys::set_start_with_windows(on);
    });
    w.on_battery_toggled(|i, on| with_app(move |a| {
        let Some(key) = a.present_batteries().get(i as usize).map(|s| s.key.clone()) else { return };
        a.settings.tray_hidden.retain(|k| *k != key);
        if !on {
            a.settings.tray_hidden.push(key);
        }
        save_settings(&a.settings);
        a.refresh_battery_icons();
    }));
    // Reads every HID device (a second or so), so off the UI thread; opens the file when done.
    w.on_save_device_list(|| {
        std::thread::spawn(|| {
            let path = paths::dir().join("devices.txt");
            if paths::write_atomic(&path, &batteries::device_report()).is_ok() {
                let p: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain(Some(0)).collect();
                open_uri(PCWSTR(p.as_ptr()));
            }
        });
    });
    // Samples LiteTray's own CPU, memory and handles for ten minutes, then opens usage.txt.
    w.on_measure_usage(|| with_app(|a| {
        let started = usage::start(|text| {
            let path = paths::dir().join("usage.txt");
            let saved = paths::write_atomic(&path, &text).is_ok();
            if saved {
                let p: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain(Some(0)).collect();
                open_uri(PCWSTR(p.as_ptr()));
            }
            post(move |a| {
                a.usage_status = if saved { "Saved to usage.txt in LiteTray's settings folder.".into() } else { "Couldn't save usage.txt.".into() };
                a.update_settings_window();
            });
        });
        if started {
            a.usage_status = format!("Measuring for {} minutes. Use your PC as usual; the results open by themselves.", usage::MINUTES);
            a.update_settings_window();
        }
    }));
    w.on_layout_fix_toggled(|on| with_app(move |a| {
        a.settings.layout_fix = on;
        save_settings(&a.settings);
        a.register_fix_hotkeys();
        a.update_settings_window();
    }));
    w.on_prayer_toggled(|on| with_app(move |a| {
        a.settings.prayer = on;
        save_settings(&a.settings);
        a.tick_prayer();
    }));
    w.on_prayer_lang_changed(|i| with_app(move |a| {
        a.settings.prayer_lang = if i == 1 { "en" } else { "ar" }.into();
        save_settings(&a.settings);
        a.prayer_item = None;
        a.tick_prayer();
    }));
    w.on_prayer_city_changed(|i| with_app(move |a| {
        // The menu is the found city (when one is chosen) and then the Saudi list.
        let found = a.settings.prayer_city.contains('|');
        let i = i as usize;
        if found && i == 0 {
            return;
        }
        let list = litetray_core::prayer::cities_in_menu_order();
        if let Some(c) = list.get(if found { i - 1 } else { i }) {
            a.set_prayer_city(c.name.to_string());
        }
    }));
    w.on_city_search(|q| with_app(move |a| a.search_city(q.to_string())));
    w.on_city_pick(|i| with_app(move |a| {
        if let Some(f) = a.found.get(i as usize).cloned() {
            a.set_prayer_city(litetray_core::prayer::city_setting(&f.en, &f.ar, f.lat, f.lon, f.tz));
            a.found.clear();
            a.city_search_status.clear();
            a.update_settings_window();
        }
    }));
    w.on_open_tray_settings(|| open_uri(w!("ms-settings:taskbar")));
    w.on_integration_toggled(|i, on| with_app(move |a| a.set_integration(i as usize, on)));
    w.on_check_updates_toggled(|on| with_app(move |a| {
        a.settings.check_updates = on;
        save_settings(&a.settings);
        a.maybe_check_updates();
    }));
    w.on_beta_updates_toggled(|on| with_app(move |a| {
        a.settings.beta_updates = on;
        save_settings(&a.settings);
        // Switched on: look for a test version now rather than in up to 3 days.
        if on && a.settings.check_updates {
            let _ = a.updater_tx.send(updater::Cmd::Check { beta: true });
        }
    }));
    w.on_check_now(|| with_app(|a| {
        a.update_status = "Checking\u{2026}".into();
        a.update_settings_window();
        let _ = a.updater_tx.send(updater::Cmd::Check { beta: a.settings.beta_updates });
    }));
    w.on_install_update(|| with_app(|a| a.install_update()));
    let _ = w.as_weak();
}

fn main() {
    paths::install_crash_logger();
    // Child process: photograph Wallpaper Engine's wallpaper, set it, and exit (see keeper).
    if std::env::args().any(|a| a == "--wallpaper-snapshot") {
        std::process::exit(litetray::wallpaper::snapshot());
    }
    // The UI thread is a COM STA: ShellExecute (and winit's OLE use) need it.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    // After an update the new exe waits here for the old process to exit (it holds the mutex).
    updater::finish_update(&std::env::args().collect::<Vec<_>>());
    let Some(_mutex) = sys::single_instance() else {
        unsafe {
            if let Ok(h) = FindWindowW(w!("LiteTrayMsg"), PCWSTR::null()) {
                let _ = PostMessageW(Some(h), WM_SHOW_FLYOUT, WPARAM(0), LPARAM(0));
            }
        }
        return;
    };
    let mut settings = std::fs::read_to_string(paths::settings_file()).map(|t| Settings::from_text(&t)).unwrap_or_default();
    // A new install: the layout fix only for people who type Arabic.
    if !settings.first_run_done {
        settings.layout_fix = sys::has_arabic_layout();
    }

    // The flyout and the battery card must never get a taskbar button. Winit re-applies its own
    // styles on every show (dropping WS_EX_TOOLWINDOW), so they get a hidden owner window at
    // creation instead: Windows never gives owned windows a taskbar button. They are the first
    // three Slint windows created (flyout here, then the prayer and battery cards in App below);
    // Settings, created later on demand, stays a normal window.
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CREATED: AtomicUsize = AtomicUsize::new(0);
        let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("LiteTrayOwner"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap_or_default();
        let owner = owner.0 as isize;
        let _ = slint::BackendSelector::new()
            .with_winit_window_attributes_hook(move |a| {
                use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
                if CREATED.fetch_add(1, Ordering::Relaxed) < POPUP_WINDOWS {
                    a.with_owner_window(owner)
                } else {
                    a
                }
            })
            .select();
    }

    let flyout = Flyout::new().expect("flyout");
    wire_flyout(&flyout);

    let hwnd = unsafe {
        TASKBAR_CREATED = RegisterWindowMessageW(w!("TaskbarCreated"));
        let hinst: HINSTANCE = GetModuleHandleW(None).expect("module").into();
        let wc = WNDCLASSW { lpfnWndProc: Some(msg_proc), hInstance: hinst, lpszClassName: w!("LiteTrayMsg"), ..Default::default() };
        RegisterClassW(&wc);
        // A hidden top-level window (not HWND_MESSAGE) so broadcasts like TaskbarCreated arrive.
        CreateWindowExW(WS_EX_TOOLWINDOW, w!("LiteTrayMsg"), w!("LiteTray"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst), None).expect("window")
    };

    let audio = audio_thread::spawn(settings.pins_released, |ev| post(move |a| a.on_audio(ev)));
    let (keep_ttb, keep_wp) = (settings.keep_translucenttb, settings.keep_wallpaper);
    let app = App {
        released: settings.pins_released,
        settings,
        hwnd,
        tray: TrayIcon::new(hwnd, 1),
        osd: Osd::new().ok(),
        audio,
        snap: Snapshot::default(),
        current: None,
        monitors: Vec::new(),
        keep_awake: false,
        flyout,
        flyout_hwnd: None,
        flyout_hidden_at: Instant::now() - Duration::from_secs(1),
        settings_win: None,
        status: String::new(),
        hotkey_status: String::new(),
        fix_tx: layout_fix::spawn(|o| {
            // Say why nothing happened, or the shortcut just looks broken.
            let why = match o {
                layout_fix::Outcome::Skipped("nothing selected") => Some("Layout fix: select the text first, then press the shortcut."),
                layout_fix::Outcome::Skipped("admin window") => Some("Layout fix can't type into an app run as administrator."),
                layout_fix::Outcome::Skipped("clipboard busy") => Some("Layout fix: the clipboard is busy, try again."),
                _ => None,
            };
            if let Some(t) = why {
                post(move |a| a.notice(t));
            }
            paths::log(&match o {
                layout_fix::Outcome::Converted(d) => format!("layout fix: converted {d:?}"),
                layout_fix::Outcome::Undone => "layout fix: undone".to_string(),
                layout_fix::Outcome::Skipped(why) => format!("layout fix: skipped ({why})"),
            });
        }),
        fix_suspended: false,
        fix_status: String::new(),
        fix_taken_told: false,
        batteries: Vec::new(),
        battery_tx: batteries::spawn(|v| post(move |a| a.on_batteries(v))),
        strip: taskbar::spawn(hwnd, WM_STRIP_CLICK),
        sonar_tx: sonar::spawn(|s| post(move |a| a.on_sonar(s))),
        obs_tx: obs::spawn(|o| post(move |a| a.on_obs(o))),
        keeper_tx: keeper::spawn(keep_ttb, keep_wp, |e| post(move |a| a.on_keeper(e))),
        ttb_stuck: false,
        apollo_on: false,
        apollo_busy: false,
        prayer_card: PrayerCard::new().expect("prayer card"),
        prayer_hwnd: None,
        prayer_hidden_at: Instant::now() - Duration::from_secs(1),
        prayer_anchor: None,
        prayer_item: None,
        prayer_day: None,
        prayer_timer: slint::Timer::default(),
        icons: IconCache::default(),
        updater_tx: updater::spawn(|e| post(move |a| a.on_updater(e))),
        update: None,
        update_status: String::new(),
        usage_status: String::new(),
        found: Vec::new(),
        city_search_status: String::new(),
        update_told: None,
        update_now: std::env::args().any(|a| a == "--update-now"),
        sonar: None,
        master_dragged_until: Instant::now(),
        card: BatteryCard::new().expect("battery card"),
        card_hwnd: None,
        card_hidden_at: Instant::now() - Duration::from_secs(1),
        card_anchor: None,
        low_armed: Vec::new(),
        battery_last: Vec::new(),
    };
    APP.with(|a| *a.borrow_mut() = Some(app));

    with_app(|a| {
        paths::log("start: tray");
        a.refresh_tray();
        paths::log("start: hotkeys");
        a.register_hotkeys();
        paths::log("start: monitors");
        a.load_monitors();
        paths::log("start: audio refresh");
        let _ = a.audio.send(audio_thread::Cmd::Refresh);
        // Re-apply the last setup only if the current state differs (plan is empty otherwise).
        if let Some(i) = a.settings.last_setup.as_ref().and_then(|n| a.settings.setups.iter().position(|s| &s.name == n)) {
            a.apply(i, false);
        }
        unsafe {
            let _ = windows::Win32::UI::Accessibility::SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        if !a.settings.first_run_done {
            a.settings.first_run_done = true;
            save_settings(&a.settings);
            paths::log("first run: tray settings page");
            open_uri(w!("ms-settings:taskbar"));
            paths::log("first run: settings window");
            post(|a| a.open_settings());
        }
    });

    // Update check: a minute after start, then hourly (it only asks GitHub every 3 days).
    with_app(|a| {
        if a.update_now {
            let _ = a.updater_tx.send(updater::Cmd::Check { beta: a.settings.beta_updates });
        }
    });
    slint::Timer::single_shot(Duration::from_secs(60), || with_app(|a| a.maybe_check_updates()));
    // Prayer readout and card countdowns (each tick schedules the next one).
    with_app(|a| a.tick_prayer());
    let hourly = slint::Timer::default();
    hourly.start(slint::TimerMode::Repeated, Duration::from_secs(3600), || with_app(|a| a.maybe_check_updates()));

    // An install that starts through the Run key moves to the sign-in task (starts at once).
    std::thread::spawn(sys::upgrade_startup);

    paths::log("start: event loop");
    let _ = slint::run_event_loop_until_quit();
    paths::log("event loop ended");
    APP.with(|a| a.borrow_mut().take());
}

/// App icons for the volume rows, read once per exe (pid -> exe path -> image). The UI thread
/// is a COM STA, which the Shell's image factory needs.
#[derive(Default)]
struct IconCache {
    paths: RefCell<std::collections::HashMap<u32, Option<String>>>,
    images: RefCell<std::collections::HashMap<String, slint::Image>>,
}

impl IconCache {
    fn get(&self, pid: u32, name: &str) -> slint::Image {
        let path = self
            .paths
            .borrow_mut()
            .entry(pid)
            .or_insert_with(|| {
                if name == "System sounds" {
                    std::env::var("SystemRoot").ok().map(|r| format!(r"{r}\System32\SndVol.exe"))
                } else {
                    litetray::audio::exe_path(pid)
                }
            })
            .clone();
        let Some(path) = path else { return slint::Image::default() };
        self.images
            .borrow_mut()
            .entry(path.clone())
            .or_insert_with(|| {
                litetray::appicon::exe_icon(&path, 32)
                    .map(|(w, h, px)| slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&px, w, h)))
                    .unwrap_or_default()
            })
            .clone()
    }
}

/// Sonar's and Voicemeeter's virtual devices: not offered as plain setups for a new user.
fn is_virtual_output(name: &str) -> bool {
    ["SteelSeries Sonar", "Voicemeeter", "VB-Audio"].iter().any(|n| name.contains(n))
}

/// Segoe Fluent Icons glyph for a tracked device.
fn device_glyph(kind: batteries::Kind) -> char {
    match kind {
        batteries::Kind::Mouse => '\u{E962}',    // Mouse
        batteries::Kind::Headset => '\u{E7F6}',  // Headphone
        batteries::Kind::Keyboard => '\u{E765}', // Keyboard
        batteries::Kind::Controller => '\u{E7FC}', // Game
        batteries::Kind::Other => '\u{E702}',    // Bluetooth
    }
}

/// Battery glyph colour: green while charging, red when low, white otherwise.
fn battery_tint(percent: u32, charging: bool) -> u32 {
    if charging {
        0x6CCB5F
    } else if percent < litetray_core::battery::LOW_PERCENT as u32 {
        0xFF6B6B
    } else {
        0xFFFFFF
    }
}
/// Wraps chips into lines that fit the flyout (380 px wide, 16 px padding each side), so no
/// chip runs into the window edge where it can't be clicked. Widths are measured with the
/// chip's font (Segoe UI 13 px) plus its 12 px padding each side and 1 px border.
fn chip_rows(chips: Vec<SetupChip>) -> ModelRc<ChipRow> {
    const AVAILABLE: i32 = 380 - 2 * 16;
    const SPACING: i32 = 6;
    let width = |text: &str| -> i32 {
        unsafe {
            use windows::Win32::Graphics::Gdi::*;
            let dc = CreateCompatibleDC(None);
            let font = CreateFontW(-13, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, w!("Segoe UI"));
            let old = SelectObject(dc, font.into());
            let w: Vec<u16> = text.encode_utf16().collect();
            let mut sz = windows::Win32::Foundation::SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = DeleteDC(dc);
            sz.cx + 2 * 12 + 2 + 4 // text, padding, border, a little slack
        }
    };
    let mut rows: Vec<Vec<SetupChip>> = Vec::new();
    let mut used = 0;
    for c in chips {
        let w = width(c.name.as_str());
        match rows.last_mut() {
            Some(row) if used + SPACING + w <= AVAILABLE => {
                used += SPACING + w;
                row.push(c);
            }
            _ => {
                used = w;
                rows.push(vec![c]);
            }
        }
    }
    ModelRc::new(VecModel::from(rows.into_iter().map(|r| ChipRow { chips: ModelRc::new(VecModel::from(r)) }).collect::<Vec<_>>()))
}
/// Updates a model's rows in place: replacing a model rebuilds its rows, and a slider being
/// dragged would be destroyed mid-drag (Link made every drag step do that).
fn sync<T: Clone + PartialEq + 'static>(cur: ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if let Some(vm) = cur.as_any().downcast_ref::<VecModel<T>>() {
        if vm.row_count() == rows.len() {
            for (i, r) in rows.into_iter().enumerate() {
                if vm.row_data(i).as_ref() != Some(&r) {
                    vm.set_row_data(i, r);
                }
            }
        } else {
            vm.set_vec(rows);
        }
        return;
    }
    set(ModelRc::new(VecModel::from(rows)));
}