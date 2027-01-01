//! Renders LiteTray's real windows with neutral sample data and saves a screenshot of each,
//! for the README (no real apps, devices or monitors). cargo run -p litetray --release --example demo_shots -- <out dir> [ar]
slint::include_modules!();

use litetray::{capture, taskbar};
use litetray_core::lang::{fill, set_arabic, tr};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn choices(names: &[(&str, bool)]) -> ModelRc<Choice> {
    model(names.iter().map(|(n, a)| Choice { name: (*n).into(), active: *a }).collect())
}

/// The menu's batteries: those of the card, without their words.
fn gauges() -> ModelRc<BoardBattery> {
    model(batteries().into_iter().filter(|b| b.level >= 0).map(|b| BoardBattery { device: b.device, name: b.name, level: b.level, charging: b.charging, low: b.low }).collect())
}

fn battery(device: char, name: &str, percent: u32, charging: bool) -> BatteryRow {
    let tint = if charging { Color::from_rgb_u8(0x6C, 0xCB, 0x5F) } else { Color::from_rgb_u8(0xFF, 0xFF, 0xFF) };
    BatteryRow {
        device: device.to_string().into(),
        name: name.into(),
        percent: format!("{percent}%").into(),
        battery: taskbar::battery_glyph(percent, charging).to_string().into(),
        status: (if charging { tr("Charging") } else { tr("On battery") }).into(),
        tint,
        level: percent as i32,
        charging,
        low: !charging && percent < 10,
    }
}

fn batteries() -> Vec<BatteryRow> {
    vec![
        battery('\u{E962}', "Wireless mouse", 82, false),
        battery('\u{E7F6}', "Wireless headset", 64, true),
        BatteryRow { device: "\u{E7F6}".into(), name: "USB headset".into(), percent: "".into(), battery: "".into(), status: tr("Connected").into(), tint: Color::from_rgb_u8(255, 255, 255), level: -1, charging: false, low: false },
    ]
}

fn pick(name: &str, in_tray: bool) -> BatteryPick {
    let gauge = BoardBattery { device: "\u{E962}".into(), name: name.into(), level: 82, charging: false, low: false };
    BatteryPick { name: name.into(), in_tray, place: if in_tray { 0 } else { 1 }, gauge, status: "82%, on battery".into() }
}

fn hwnd(w: &slint::Window) -> windows::Win32::Foundation::HWND {
    let wh = w.window_handle();
    match wh.window_handle().unwrap().as_raw() {
        RawWindowHandle::Win32(h) => windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _),
        _ => unreachable!(),
    }
}

fn shot(w: &slint::Window, out: &Path, name: &str) {
    match capture::window(hwnd(w)) {
        Ok(f) => {
            f.save_bmp(&out.join(format!("{name}.bmp"))).unwrap();
            println!("{name}: {}x{}", f.width, f.height);
        }
        Err(e) => println!("{name}: {e}"),
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("out dir"));
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED);
    }

    // On the side screen, and never in front of what is being played.
    let _ = slint::BackendSelector::new().with_winit_window_attributes_hook(|a| a.with_active(false)).select();
    let f = Flyout::new().unwrap();
    let arabic = std::env::args().nth(2).is_some_and(|a| a == "ar");
    set_arabic(arabic);
    slint::select_bundled_translation(if arabic { "ar" } else { "" }).unwrap();
    f.set_setups(choices(&[("Sonar", true), ("Voicemeeter", false), ("Speakers", false)]));
    f.set_outputs(choices(&[("Headset", true), ("Monitor speakers", false), ("Desk speakers", false)]));
    f.set_output_name(tr("Sonar master").into());
    f.set_master(0.8);
    // Icons of well-known apps (looked up on this PC; a missing one just shows no icon).
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let discord = std::fs::read_dir(format!(r"{local}\Discord"))
        .ok()
        .and_then(|d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("app-"))).max())
        .map(|p| p.join("Discord.exe").to_string_lossy().into_owned())
        .unwrap_or_default();
    let root = std::env::var("SystemRoot").unwrap_or_default();
    let (call, sounds) = (fill("{} call", &[&"Discord"]), fill("{} sounds", &[&"Discord"]));
    let apps = [
        ("Browser", 0.7, r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".to_string()),
        (call.as_str(), 1.0, discord.clone()),
        (sounds.as_str(), 0.4, discord),
        ("Game", 0.9, r"C:\Program Files (x86)\Steam\steam.exe".to_string()),
        ("Music", 0.55, r"C:\Program Files\Windows Media Player\wmplayer.exe".to_string()),
        (tr("System sounds"), 0.6, format!(r"{root}\System32\SndVol.exe")),
    ];
    let icon = |p: &str| {
        litetray::appicon::exe_icon(p, 18)
            .map(|(w, h, px)| slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&px, w, h)))
            .unwrap_or_default()
    };
    f.set_apps(model(apps.iter().enumerate().map(|(i, (n, v, p))| AppRow { pid: i as i32 + 1, name: (*n).into(), volume: *v, muted: false, icon: icon(p), playing: i < 3 }).collect()));
    f.set_monitors(model(vec![MonitorRow { name: "Main monitor".into(), level: 60 }, MonitorRow { name: "Side monitor".into(), level: 45 }]));
    f.set_link(false);
    f.set_keep_awake(true);
    f.set_batteries(gauges());
    f.set_status("".into());
    f.window().set_position(slint::PhysicalPosition::new(-1900, 220));
    f.show().unwrap();

    let card = BatteryCard::new().unwrap();
    card.set_batteries(model(batteries()));
    card.window().set_position(slint::PhysicalPosition::new(-1480, 220));
    card.show().unwrap();

    let s = SettingsWindow::new().unwrap();
    let p = s.global::<Prefs>();
    p.set_output_now("Wireless headset".into());
    p.set_output_detail("Next setup: Ctrl+Alt+S".into());
    p.set_volume(80.0);
    p.set_live(model((0..8).map(|_| LiveInfo { text: "".into(), tone: 0, level: -1.0 }).collect()));
    p.set_devices(model(vec![
        "SteelSeries Sonar - Gaming".into(),
        "SteelSeries Sonar - Chat".into(),
        "Speakers (VB-Audio Voicemeeter VAIO)".into(),
        "Speakers".into(),
    ]));
    p.set_setups(model(vec![
        SetupEdit { name: "Sonar".into(), default_index: 0, comms_index: 1, release: false },
        SetupEdit { name: "Voicemeeter".into(), default_index: 2, comms_index: 2, release: true },
    ]));
    p.set_hotkey("Ctrl+Alt+S".into());
    p.set_calibrations(model(vec![
        CalibrationEdit { name: "Main monitor".into(), min: 0, max: 100 },
        CalibrationEdit { name: "Side monitor".into(), min: 10, max: 90 },
    ]));
    p.set_monitor_names(model(vec!["Main monitor".into(), "Side monitor".into()]));
    p.set_notice_monitor(0);
    p.set_start_with_windows(true);
    p.set_batteries(model(vec![
        pick("Wireless mouse", true),
        pick("Wireless headset", true),
        pick("USB headset", false),
    ]));
    p.set_layout_fix(true);
    let integ = |name: &str, detail: &str, found: bool, enabled: bool| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled };
    p.set_integrations(model(vec![
        integ("SteelSeries Sonar", "Pick Sonar's output in the panel; the volume slider sets Sonar's master.", true, true),
        integ("Voicemeeter", "Started in the background when a Sound Setup outputs to it.", true, false),
        integ("OBS Studio", "Switches scene and audio inputs with the Sound Setup ([obs] rules in settings.ini).", false, false),
        integ("TranslucentTB", "Started again if it stops; offers an Explorer restart when its taskbar effect gets stuck.", true, true),
        integ("Wallpaper Engine", "Its picture stays as your Windows wallpaper when you turn it off.", false, false),
    ]));
    p.set_check_updates(true);
    p.set_update_status("You have the latest version.".into());
    s.window().set_size(slint::PhysicalSize::new(940, 660));
    s.window().set_position(slint::PhysicalPosition::new(-1100, 220));
    s.show().unwrap();

    let (fw, cw, sw) = (f.as_weak(), card.as_weak(), s.as_weak());
    slint::Timer::single_shot(std::time::Duration::from_millis(1200), move || {
        shot(fw.unwrap().window(), &out, "flyout");
        shot(cw.unwrap().window(), &out, "battery_card");
        shot(sw.unwrap().window(), &out, "settings");
        let _ = slint::quit_event_loop();
    });
    slint::run_event_loop().unwrap();
}
