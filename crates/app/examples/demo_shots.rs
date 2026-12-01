//! Renders LiteTray's real windows with neutral sample data and saves a screenshot of each,
//! for the README (no real apps, devices or monitors). cargo run -p litetray --release --example demo_shots -- <out dir>
slint::include_modules!();

use litetray::{capture, taskbar};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn chips(names: &[(&str, bool)]) -> ModelRc<ChipRow> {
    let chips: Vec<SetupChip> = names.iter().enumerate().map(|(i, (n, a))| SetupChip { name: (*n).into(), active: *a, index: i as i32 }).collect();
    model(vec![ChipRow { chips: model(chips) }])
}

fn battery(device: char, name: &str, percent: u32, charging: bool) -> BatteryRow {
    let tint = if charging { Color::from_rgb_u8(0x6C, 0xCB, 0x5F) } else { Color::from_rgb_u8(0xFF, 0xFF, 0xFF) };
    BatteryRow {
        device: device.to_string().into(),
        name: name.into(),
        percent: format!("{percent}%").into(),
        battery: taskbar::battery_glyph(percent, charging).to_string().into(),
        status: (if charging { "Charging" } else { "On battery" }).into(),
        tint,
    }
}

fn batteries() -> Vec<BatteryRow> {
    vec![
        battery('\u{E962}', "Wireless mouse", 82, false),
        battery('\u{E7F6}', "Wireless headset", 64, true),
        BatteryRow { device: "\u{E7F6}".into(), name: "USB headset".into(), percent: "".into(), battery: "".into(), status: "Connected".into(), tint: Color::from_rgb_u8(255, 255, 255) },
    ]
}

fn hwnd(w: &slint::Window) -> windows::Win32::Foundation::HWND {
    let wh = w.window_handle();
    match wh.window_handle().unwrap().as_raw() {
        RawWindowHandle::Win32(h) => windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _),
        _ => unreachable!(),
    }
}

fn shot(w: &slint::Window, out: &PathBuf, name: &str) {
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

    let f = Flyout::new().unwrap();
    f.set_setup_rows(chips(&[("Sonar", true), ("Voicemeeter", false), ("Speakers", false)]));
    f.set_sonar_rows(chips(&[("Headset", true), ("Monitor speakers", false), ("Desk speakers", false)]));
    f.set_output_name("Sonar master".into());
    f.set_master(0.8);
    let apps = [("Browser", 0.7), ("Discord call", 1.0), ("Discord sounds", 0.4), ("Game", 0.9), ("Music", 0.55), ("System sounds", 0.6)];
    f.set_apps(model(apps.iter().enumerate().map(|(i, (n, v))| AppRow { pid: i as i32 + 1, name: (*n).into(), volume: *v }).collect()));
    f.set_monitors(model(vec![MonitorRow { name: "Main monitor".into(), level: 60 }, MonitorRow { name: "Side monitor".into(), level: 45 }]));
    f.set_link(false);
    f.set_keep_awake(true);
    f.set_batteries(model(batteries()));
    f.set_status("".into());
    f.window().set_position(slint::PhysicalPosition::new(200, 100));
    f.show().unwrap();

    let card = BatteryCard::new().unwrap();
    card.set_batteries(model(batteries()));
    card.window().set_position(slint::PhysicalPosition::new(700, 100));
    card.show().unwrap();

    let s = SettingsWindow::new().unwrap();
    s.set_devices(model(vec![
        "SteelSeries Sonar - Gaming".into(),
        "SteelSeries Sonar - Chat".into(),
        "Speakers (VB-Audio Voicemeeter VAIO)".into(),
        "Speakers".into(),
    ]));
    s.set_setups(model(vec![
        SetupEdit { name: "Sonar".into(), default_index: 0, comms_index: 1, release: false },
        SetupEdit { name: "Voicemeeter".into(), default_index: 2, comms_index: 2, release: true },
    ]));
    s.set_hotkey("Ctrl+Alt+S".into());
    s.set_calibrations(model(vec![
        CalibrationEdit { name: "Main monitor".into(), min: 0, max: 100 },
        CalibrationEdit { name: "Side monitor".into(), min: 10, max: 90 },
    ]));
    s.set_monitor_names(model(vec!["Main monitor".into(), "Side monitor".into()]));
    s.set_notice_monitor(0);
    s.set_start_with_windows(true);
    s.set_batteries(model(vec![
        BatteryPick { name: "Wireless mouse".into(), in_tray: true },
        BatteryPick { name: "Wireless headset".into(), in_tray: true },
        BatteryPick { name: "USB headset".into(), in_tray: false },
    ]));
    s.set_layout_fix(true);
    s.window().set_position(slint::PhysicalPosition::new(1150, 60));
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
