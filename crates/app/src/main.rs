//! LiteTray: one small tray app for Sound Setups, app volume, monitor brightness,
//! Keep Awake and device batteries. A hidden Win32 window receives tray, hotkey and system
//! messages; the windows, and the UI library they need, are in a second process that exists only
//! while one is open (`app::link`).
#![windows_subsystem = "windows"]

slint::include_modules!();

use litetray::audio_thread::{self, Event, Snapshot};
use litetray::{apollo, batteries, mic, usage, ddc, icon, keeper, layout_fix, obs, ondemand::OnDemand, pump, updater, osd, osd::Osd, paths, sonar, sys, taskbar, tray::TrayIcon, tray::WM_TRAY};
use litetray_core::lang::{self, fill, tr};
use litetray_core::brightness::{step, Calibration};
use litetray_core::custom::Kind as About;
use litetray_core::notice::{self, glyph, Notice};
use litetray_core::settings::{parse_hotkey, Settings};
use litetray_core::setup::{matching_setup, next_in_cycle, DeviceRef, PinPolicy, SoundSetup};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

mod app;
use app::*;

const HK_CYCLE: i32 = 1;
const HK_BRIGHT_UP: i32 = 2;
const HK_BRIGHT_DOWN: i32 = 3;
const HK_MIC: i32 = 4;
const HK_MUTE: i32 = 5;
/// Layout fix: smart, to Arabic, to English, undo.
const HK_FIX: [i32; 4] = [10, 11, 12, 13];
const WM_SHOW_FLYOUT: u32 = WM_APP + 2;
/// The battery strip in the taskbar was clicked.
const WM_STRIP_CLICK: u32 = WM_APP + 3;
const TIMER_DISPLAY: usize = 1;
const TIMER_RESUME: usize = 2;
const TIMER_HOVER: usize = 3;
const MENU_SETTINGS: usize = 1;
const MENU_STARTUP: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_RESTART_EXPLORER: usize = 4;
const MENU_UPDATE: usize = 5;
const MENU_MIC: usize = 6;
const MENU_POMODORO: usize = 7;
const MENU_POMODORO_STOP: usize = 8;
const MENU_POMODORO_PANEL: usize = 9;
const MENU_MUTE: usize = 10;
const KEEP_AWAKE_DOT: u32 = 0x3DDC84;
/// Segoe Fluent Icons MicOff, drawn red on the tray icon while the microphone is muted.
const MIC_OFF: char = '\u{EC54}';
const MIC_OFF_RED: u32 = 0xFF6B6B;

struct Mon {
    edid: String,
    name: String,
    /// To its worker. None beside the windows.
    tx: Option<OnDemand<ddc::Cmd>>,
    /// Level 0..=100 the owner sees; -1 until read.
    level: i32,
    hw_max: u32,
    /// Queued hotkey delta if pressed before the first DDC read returned.
    pending_delta: i32,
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
    app_born: Instant,
    hwnd: HWND,
    tray: TrayIcon,
    /// Cached `(size, keep_awake, mic_muted)` for the current tray HICON.
    tray_icon_key: Option<(i32, bool, bool)>,
    osd: Option<Osd>,
    audio: Sender<audio_thread::Cmd>,
    snap: Snapshot,
    snap_at: Option<Instant>,
    last_prewarm: Option<Instant>,
    released: bool,
    current: Option<usize>,
    monitors: Vec<Mon>,
    monitors_gen: u64,
    monitors_loading: bool,
    pending_bright_delta: i32,
    keep_awake: bool,
    flyout: Made<Flyout>,
    flyout_hwnd: Option<HWND>,
    flyout_hidden_at: Instant,
    /// Its glass while it is open, and the order of its apps.
    menu: Option<app::MenuGlass>,
    menu_apps: Vec<String>,
    /// Keep awake was on since the menu or Settings opened, so it shows although it is hidden.
    awake_seen: Cell<bool>,
    /// The settings from before a part of Customise went back to the original.
    before: Before,
    /// The pages the boards were last laid out for.
    boards_for: Cell<Option<litetray_core::custom::Line<7>>>,
    settings_win: Option<SettingsWindow>,
    /// The page Settings showed when it was closed.
    settings_left: Option<i32>,
    /// The glass of the Settings window, while it is open.
    glass: Option<app::SettingsGlass>,
    /// When the glass was last changed in Settings, until that is saved.
    glass_at: Option<Instant>,
    /// Where the board's tiles lie in it: x, y, width, height.
    board_tiles: [(f32, f32, f32, f32); 8],
    status: String,
    /// How each shortcut is doing (`app::shortcuts`), whether they are let go while Settings listens
    /// for new keys, and whether someone was told that one is taken (once a session is enough).
    held: [Held; litetray_core::shortcuts::COUNT],
    keys_held: bool,
    taken_told: bool,
    /// Beside the windows: the shortcut that waits for new keys, what there is to say about one, and
    /// whether a taken one is being watched.
    taking: Option<Taking>,
    word: Option<Word>,
    taken_watched: bool,
    /// A button of the user's own that is being added in Settings.
    adding: Adding,
    fix_tx: layout_fix::FixSender,
    /// A full-screen app is in front, so the layout fix hotkeys are released.
    fix_suspended: bool,
    batteries: Vec<batteries::Status>,
    battery_tx: Sender<batteries::Cmd>,
    /// The Razer mouse's settings as the card shows them (None: no such mouse, it hasn't answered
    /// yet, or the card isn't to show them).
    mouse: Option<batteries::Mouse>,
    /// What the mouse itself last said, to go back to when it doesn't take a change.
    mouse_read: Option<batteries::Mouse>,
    /// The number of the last change asked for: an answer from before it is out of date.
    mouse_change: u32,
    /// The readouts on the taskbar (None beside the windows).
    strip: Option<taskbar::Strip>,
    /// Lazy-spawned only while Sonar integration is enabled.
    sonar_tx: Option<Sender<sonar::Cmd>>,
    obs_tx: OnDemand<obs::Cmd>,
    /// Sonar's outputs and the current one; None while Sonar isn't reachable.
    sonar: Option<sonar::State>,
    /// A "Save Sonar's arrangement" waits for the Sonar thread's reply.
    sonar_save_pending: bool,
    /// A global mute hotkey toggle was dispatched to Sonar; fall back to Windows if Sonar is unreachable.
    sonar_mute_toggle_pending: bool,
    /// Sonar's devices are being kept, and GG was the window in front when last looked.
    sonar_kept: bool,
    gg_in_front: bool,
    /// A game that is out of LiteTray's reach is in front: what is cut there is looked at.
    copies_watched: bool,
    /// Until this moment the master slider's own value wins over Sonar's read-back (a drag
    /// in progress must not be pulled back by a slightly older reading).
    master_dragged_until: Instant,
    card: Made<BatteryCard>,
    /// The line under the mouse's settings.
    mouse_note: String,
    card_hwnd: Option<HWND>,
    /// The live glass under the card; `card_solid`: Windows has none to give, so it is solid.
    card_glass: litetray::live_glass::Panes,
    card_solid: bool,
    card_hidden_at: Instant,
    /// Screen rectangle of the strip that opened the card.
    card_anchor: Option<RECT>,
    /// Low-battery alert state per device key (see core::battery::low_battery_alert).
    low_armed: Vec<(String, bool)>,
    /// Last good battery reading per device and when it came. A failed read (Synapse or GG
    /// busy) keeps it for a while, so a device doesn't blink off the strip and shift it.
    battery_last: Vec<(Instant, batteries::Status)>,
    /// Lazy-spawned only while TranslucentTB or Wallpaper Engine keeper is enabled.
    keeper_tx: Option<Sender<keeper::Cmd>>,
    /// Active foreground event hook (installed only while layout_fix, sonar_kept, or Pomodoro runs).
    fg_hook: Option<windows::Win32::UI::Accessibility::HWINEVENTHOOK>,
    /// Cached installation checks and Start-with-Windows state for Settings/tray menu.
    installed_cache: RefCell<Option<[bool; 6]>>,
    startup_cache: Cell<Option<bool>>,
    /// App icons for the volume rows.
    icons: IconCache,
    updater_tx: OnDemand<updater::Cmd>,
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
    prayer_card: Made<PrayerCard>,
    prayer_hwnd: Option<HWND>,
    prayer_hidden_at: Instant,
    prayer_anchor: Option<POINT>,
    /// The prayer readout last sent to the taskbar strip (it is redrawn only when it changes).
    prayer_item: Option<taskbar::Item>,
    /// Today's prayer times and Hijri date, worked out once per date and place.
    prayer_day: Option<litetray_core::prayer::Day>,
    /// The next prayer tick: at the turn of each minute, or each second while the card is open.
    prayer_timer: Tick,
    prayer_caller: litetray_core::prayer::Caller,
    /// The default microphones are muted (shown on the tray icon).
    mic_muted: bool,
    /// The headset the sound switch watches (on/off between battery rounds).
    headset_watch: litetray_core::headset_switch::Watch,
    /// The Batteries page's line under "Let your AI add a device" after a copy.
    ai_prompt_status: String,
    /// The Pomodoro timer, its readout last sent to the strip, and its next wake.
    pomodoro: litetray_core::pomodoro::Pomodoro,
    pomodoro_item: Option<taskbar::Item>,
    pomodoro_timer: Tick,
    /// The readout's sign and the minutes left when Settings last heard of them.
    pomodoro_minute: Option<(char, u32)>,
    /// Its controls (made when first opened) and the point on the taskbar they open at.
    pomodoro_panel: Option<PomodoroPanel>,
    pomodoro_hwnd: Option<HWND>,
    pomodoro_hidden_at: Instant,
    pomodoro_anchor: POINT,
    /// The process with the windows, and what it is to hear of (`app::link`).
    below: Below,
    /// Counts the times Settings has to be filled anew, and the Sound Setups applied.
    refill: Cell<u32>,
    applied: u32,
    /// Beside the windows: since when none is open, and whether this process is on its way out.
    rests_since: Instant,
    leaving: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
static mut TASKBAR_CREATED: u32 = 0;

/// Runs `f` on the app; if it's busy (re-entrant call), tries again a moment later.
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
            after(Duration::from_millis(10), move || with_app(f));
        }
    }
}

fn post(f: impl FnOnce(&mut App) + Send + 'static) {
    if in_windows() {
        let _ = slint::invoke_from_event_loop(move || with_app(f));
    } else {
        pump::post(move || with_app(f));
    }
}

/// Runs `f` once, that much later, on the UI thread.
fn after(wait: Duration, f: impl FnOnce() + 'static) {
    if in_windows() {
        slint::Timer::single_shot(wait, f);
    } else {
        pump::after(wait, f);
    }
}

/// One appointment at a time, on whichever event loop runs here.
#[derive(Default)]
struct Tick {
    pump: pump::Timer,
    slint: slint::Timer,
}

impl Tick {
    fn once(&self, wait: Duration, f: fn()) {
        if in_windows() {
            self.slint.start(slint::TimerMode::SingleShot, wait, f);
        } else {
            self.pump.once(wait, f);
        }
    }

    fn stop(&self) {
        self.pump.stop();
        self.slint.stop();
    }
}

/// The language of everything on screen from now on.
fn speak(arabic: bool) {
    lang::set_arabic(arabic);
    if in_windows() {
        let _ = slint::select_bundled_translation(if arabic { "ar" } else { "" });
    }
}

fn save_settings(s: &Settings) {
    if in_windows() {
        return tell_settings(s);
    }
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

/// The work area a popup opened at `anchor` may use. Its bottom stays above the taskbar of that
/// monitor even when the taskbar auto-hides (the work area then runs to the screen's bottom, and
/// a popup there would end up under the taskbar when it slides in).
fn popup_work(anchor: &RECT) -> RECT {
    let mon = unsafe { MonitorFromRect(anchor, MONITOR_DEFAULTTONEAREST) };
    let (screen, mut work, _) = monitor_info(mon);
    work.bottom = litetray_core::placement::popup_bottom(work.bottom, (screen.left, screen.top, screen.right, screen.bottom), taskbar_rect(mon));
    work
}

/// The taskbar window of a monitor: left, top, right, bottom.
fn taskbar_rect(mon: windows::Win32::Graphics::Gdi::HMONITOR) -> Option<litetray_core::placement::Rect> {
    taskbar::taskbars().into_iter().filter(|h| unsafe { MonitorFromWindow(*h, MONITOR_DEFAULTTONEAREST) } == mon).find_map(|h| {
        let mut r = RECT::default();
        unsafe { GetWindowRect(h, &mut r) }.ok().map(|_| (r.left, r.top, r.right, r.bottom))
    })
}

/// Opens a URI (e.g. ms-settings:) on a short-lived thread with its own COM apartment.
fn open_uri(uri: PCWSTR) {
    let uri: Vec<u16> = unsafe { uri.as_wide() }.iter().copied().chain(Some(0)).collect();
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE);
        ShellExecuteW(None, w!("open"), PCWSTR(uri.as_ptr()), None, None, SW_SHOWNORMAL);
    });
}

/// A new component is made in the language in use: left alone, Slint goes by that of Windows, and
/// it can be told only once there is one.
fn spoken<T>(c: Result<T, slint::PlatformError>) -> T {
    let c = c.expect("window");
    speak(lang::arabic());
    c
}

impl App {
    fn new(settings: Settings, hwnd: HWND) -> App {
        let beside = in_windows();
        let app_born = Instant::now();
        let long_ago = app_born - Duration::from_secs(1);
        let (keep_ttb, keep_wp, sonar_on) = (settings.keep_translucenttb, settings.keep_wallpaper, settings.sonar);
        // Beside the windows nothing is watched: these have no one at the other end.
        fn nobody<T>() -> Sender<T> {
            std::sync::mpsc::channel().0
        }
        App {
            released: settings.pins_released,
            app_born,
            tray: TrayIcon::new(hwnd, 1),
            tray_icon_key: None,
            osd: if beside { None } else { Osd::new().ok() },
            audio: audio_thread::spawn(settings.pins_released, beside, |ev| post(move |a| a.on_audio(ev))),
            settings,
            hwnd,
            snap: Snapshot::default(),
            snap_at: None,
            last_prewarm: None,
            current: None,
            monitors: Vec::new(),
            monitors_gen: 0,
            monitors_loading: false,
            pending_bright_delta: 0,
            keep_awake: false,
            flyout: Made::new(|| {
                next_is_popup();
                let f = spoken(Flyout::new());
                wire_flyout(&f);
                app::as_dressed(f.global());
                f
            }),
            flyout_hwnd: None,
            flyout_hidden_at: long_ago,
            menu: None,
            menu_apps: Vec::new(),
            awake_seen: Cell::new(false),
            before: Default::default(),
            boards_for: Cell::new(None),
            settings_win: None,
            settings_left: None,
            glass: None,
            glass_at: None,
            board_tiles: Default::default(),
            status: String::new(),
            held: Default::default(),
            keys_held: false,
            taken_told: false,
            taking: None,
            word: None,
            taken_watched: false,
            adding: Adding::default(),
            fix_tx: layout_fix::sender(|o| {
                // Say why nothing happened, or the shortcut just looks broken. Not where the owner
                // copies and pastes: no notices there (owner, 2027-01-02).
                let why = match o {
                    layout_fix::Outcome::Skipped("nothing selected") => Some(tr("Layout fix: select the text first, then press the shortcut.")),
                    layout_fix::Outcome::Skipped("admin window") => Some(tr("Layout fix can't type into an app run as administrator.")),
                    layout_fix::Outcome::Skipped("clipboard busy") => Some(tr("Layout fix: the clipboard is busy, try again.")),
                    layout_fix::Outcome::Skipped("text changed") => Some(tr("Layout fix: couldn't find the fixed text to undo it.")),
                    _ => None,
                };
                if let Some(t) = why {
                    post(move |a| a.warn(t));
                }
                // A change of the clipboard that isn't a game's, LiteTray's own included, is nothing to note.
                if matches!(o, layout_fix::Outcome::Skipped("not from a game")) {
                    return;
                }
                paths::log(&match o {
                    layout_fix::Outcome::Converted(d) => format!("layout fix: converted {d:?}"),
                    layout_fix::Outcome::Undone => "layout fix: undone".to_string(),
                    layout_fix::Outcome::ToPaste { fixed } => format!("layout fix: {} on the clipboard (app run as administrator)", if fixed { "fixed" } else { "put back" }),
                    layout_fix::Outcome::Skipped(why) => format!("layout fix: skipped ({why})"),
                });
            }),
            fix_suspended: false,
            batteries: Vec::new(),
            battery_tx: if beside { nobody() } else { batteries::spawn(|v| post(move |a| a.on_batteries(v)), |k, on| post(move |a| a.headset_seen(&k, on)), |m, n| post(move |a| a.on_mouse(m, n))) },
            mouse: None,
            mouse_read: None,
            mouse_change: 0,
            strip: (!beside).then(|| taskbar::spawn(hwnd, WM_STRIP_CLICK)),
            sonar_tx: (!beside && sonar_on).then(|| sonar::spawn(|s| post(move |a| a.on_sonar(s)))),
            obs_tx: obs::worker(|o| post(move |a| a.on_obs(o))),
            keeper_tx: (!beside && (keep_ttb || keep_wp)).then(|| keeper::spawn(keep_ttb, keep_wp, app_born, |e| post(move |a| a.on_keeper(e)))),
            fg_hook: None,
            installed_cache: RefCell::new(None),
            startup_cache: Cell::new(None),
            ttb_stuck: false,
            apollo_on: false,
            apollo_busy: false,
            prayer_card: Made::new(|| {
                next_is_popup();
                spoken(PrayerCard::new())
            }),
            prayer_hwnd: None,
            prayer_hidden_at: long_ago,
            prayer_anchor: None,
            prayer_item: None,
            prayer_day: None,
            prayer_timer: Tick::default(),
            prayer_caller: Default::default(),
            icons: IconCache::default(),
            updater_tx: updater::worker(|e| post(move |a| a.on_updater(e))),
            update: None,
            update_status: String::new(),
            usage_status: String::new(),
            found: Vec::new(),
            city_search_status: String::new(),
            update_told: None,
            update_now: std::env::args().any(|a| a == "--update-now"),
            sonar: None,
            sonar_save_pending: false,
            sonar_mute_toggle_pending: false,
            sonar_kept: false,
            gg_in_front: false,
            copies_watched: false,
            master_dragged_until: Instant::now(),
            card: Made::new(|| {
                next_is_popup();
                let c = spoken(BatteryCard::new());
                wire_card(&c);
                app::as_dressed(c.global());
                c
            }),
            mouse_note: String::new(),
            card_hwnd: None,
            card_glass: Default::default(),
            card_solid: false,
            card_hidden_at: long_ago,
            card_anchor: None,
            low_armed: Vec::new(),
            battery_last: Vec::new(),
            mic_muted: false,
            headset_watch: Default::default(),
            ai_prompt_status: String::new(),
            pomodoro: Default::default(),
            pomodoro_item: None,
            pomodoro_timer: Tick::default(),
            pomodoro_minute: None,
            pomodoro_panel: None,
            pomodoro_hwnd: None,
            pomodoro_hidden_at: long_ago,
            pomodoro_anchor: POINT::default(),
            below: Below::default(),
            refill: Cell::new(0),
            applied: 0,
            rests_since: Instant::now(),
            leaving: false,
        }
    }

    /// The taskbars may have changed: the strips look again.
    fn recheck_strip(&self) {
        if let Some(s) = &self.strip {
            s.recheck();
        }
    }
}

/// A hidden top-level window (not HWND_MESSAGE) so broadcasts like TaskbarCreated arrive.
fn hidden_window(class: PCWSTR, proc_: WNDPROC) -> HWND {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).expect("module").into();
        let wc = WNDCLASSW { lpfnWndProc: proc_, hInstance: hinst, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("LiteTray"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst), None).expect("window")
    }
}

fn main() {
    paths::install_crash_logger();
    let args: Vec<String> = std::env::args().collect();
    let asked = |what: &str| args.iter().any(|a| a == what);
    // Child process: photograph Wallpaper Engine's wallpaper, set it, and exit (see keeper).
    if asked("--wallpaper-snapshot") {
        std::process::exit(litetray::wallpaper::snapshot());
    }
    // Child process: one HTTPS request, its answer on the output (see apart).
    if let Some(code) = litetray::apart::serve(&args) {
        std::process::exit(code);
    }
    // The UI thread is a COM STA: ShellExecute (and winit's OLE use) need it.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    if asked(WINDOWS_ARG) {
        return windows_main();
    }
    // After an update the new exe waits here for the old process to exit (it holds the mutex).
    updater::finish_update(&args);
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
        settings.arabic = sys::windows_in_arabic();
    }
    speak(settings.arabic);
    pump::start();
    unsafe {
        TASKBAR_CREATED = RegisterWindowMessageW(w!("TaskbarCreated"));
    }
    let hwnd = hidden_window(w!("LiteTrayMsg"), Some(msg_proc));
    APP.with(|a| *a.borrow_mut() = Some(App::new(settings, hwnd)));

    with_app(|a| {
        a.dress_glass();
        taskbar::main_only(a.settings.custom.main_taskbar);
        paths::log("start: tray");
        a.refresh_tray();
        paths::log("start: hotkeys");
        a.register_hotkeys();
        a.read_mic();
        a.watch_headset();
        a.mouse_on_card();
        a.sync_sonar_keep();
        paths::log("start: monitors");
        a.load_monitors();
        paths::log("start: audio refresh");
        let _ = a.audio.send(audio_thread::Cmd::RefreshOutputs);
        // Re-apply the last setup only if the current state differs (plan is empty otherwise).
        if let Some(i) = a.settings.last_setup.as_ref().and_then(|n| a.settings.setups.iter().position(|s| &s.name == n)) {
            a.apply(i, false);
        }
        a.sync_foreground_hook();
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
            a.check_updates();
        }
    });
    after(Duration::from_secs(60), || with_app(|a| a.maybe_check_updates()));
    after(Duration::from_secs(40), sys::tidy_heap);
    // Prayer readout and card countdowns (each tick schedules the next one).
    with_app(|a| a.tick_prayer());
    with_app(|a| a.tick_pomodoro());
    let hourly = pump::Timer::default();
    hourly.every(Duration::from_secs(3600), || with_app(|a| a.maybe_check_updates()));

    // An install that starts through the Run key moves to the sign-in task (starts at once).
    std::thread::spawn(sys::upgrade_startup);

    paths::log("start: event loop");
    pump::run();
    paths::log("event loop ended");
    APP.with(|a| a.borrow_mut().take());
}

/// The process with the windows (`app::link`).
fn windows_main() {
    // The popups must never get a taskbar button. Winit re-applies its own styles on every show
    // (dropping WS_EX_TOOLWINDOW), so they get a hidden owner window at creation instead: Windows
    // never gives owned windows a taskbar button. Settings stays a normal window.
    let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("LiteTrayOwner"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap_or_default();
    let owner = owner.0 as isize;
    let _ = slint::BackendSelector::new()
        .with_winit_window_attributes_hook(move |a| {
            use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
            if is_popup() {
                a.with_owner_window(owner)
            } else {
                a
            }
        })
        .select();
    let hwnd = hidden_window(w!("LiteTrayWindows"), Some(beside_proc));
    begin_windows();
    APP.with(|a| *a.borrow_mut() = Some(App::new(Settings::default(), hwnd)));
    with_app(|a| a.rest());
    let _ = slint::run_event_loop_until_quit();
    APP.with(|a| a.borrow_mut().take());
}
