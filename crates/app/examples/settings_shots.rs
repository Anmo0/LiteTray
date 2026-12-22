//! Renders the Settings window with sample data and saves a screenshot of every page, to check
//! the layout. Opens on the side screen and never takes focus.
//! cargo run -p litetray --release --example settings_shots -- <out dir> [x y [look 0-2]]
slint::include_modules!();

use litetray::capture;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn pick(name: &str, in_tray: bool) -> BatteryPick {
    let gauge = BoardBattery { device: "\u{E962}".into(), name: name.into(), level: 82, charging: false, low: false };
    BatteryPick { name: name.into(), in_tray, gauge, status: "82%, on battery".into() }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).expect("out dir"));
    let (x, y) = (args.get(2).and_then(|v| v.parse().ok()).unwrap_or(-1880), args.get(3).and_then(|v| v.parse().ok()).unwrap_or(60));
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED);
    }
    let _ = slint::BackendSelector::new().with_winit_window_attributes_hook(|a| a.with_active(false)).select();

    let s = SettingsWindow::new().unwrap();
    let p = s.global::<Prefs>();
    p.set_style(args.get(4).and_then(|v| v.parse().ok()).unwrap_or(0));
    p.set_devices(model(vec!["Headset (Arctis Nova 7)".into(), "Speakers (Realtek)".into(), "Monitor (NVIDIA HD Audio)".into()]));
    p.set_setups(model(vec![
        SetupEdit { name: "Headset".into(), default_index: 0, comms_index: 0, release: false },
        SetupEdit { name: "Speakers".into(), default_index: 1, comms_index: 0, release: true },
    ]));
    p.set_hotkey("Ctrl+Alt+S".into());
    p.set_calibrations(model(vec![
        CalibrationEdit { name: "Main monitor".into(), min: 0, max: 100 },
        CalibrationEdit { name: "Side monitor".into(), min: 30, max: 100 },
    ]));
    p.set_monitor_names(model(vec!["Main monitor".into(), "Side monitor".into()]));
    p.set_notice_monitor(1);
    p.set_start_with_windows(true);
    p.set_batteries(model(vec![
        pick("Viper V3 Pro", true),
        pick("Arctis Nova 7", true),
        pick("MX Keys Mini", false),
    ]));
    p.set_layout_fix(true);
    let keys = |k: &str| model(["Ctrl", "Alt", k].iter().map(|k| slint::SharedString::from(*k)).collect());
    p.set_shortcuts(model([("Fix the selected text", "Space"), ("Always to Arabic", "A"), ("Always to English", "E"), ("Undo", "Z")].iter().map(|(n, k)| Shortcut { name: (*n).into(), keys: keys(k) }).collect()));
    let integ = |name: &str, detail: &str, found: bool, enabled: bool| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled };
    p.set_integrations(model(vec![
        integ("SteelSeries Sonar", "Pick Sonar's output in the panel; the volume slider sets Sonar's master.", true, true),
        integ("Voicemeeter", "Started in the background when a Sound Setup outputs to it.", true, false),
        integ("OBS Studio", "Switches scene and audio inputs with the Sound Setup.", false, false),
    ]));
    p.set_check_updates(true);
    p.set_update_status("You have the latest version.".into());
    p.set_prayer(true);
    p.set_prayer_cities(model(vec!["جازان (Jazan)".into(), "الرياض (Riyadh)".into()]));
    p.set_prayer_city(0);
    p.set_city_query("Cairo".into());
    p.set_city_search_status("Pick your city:".into());
    p.set_city_results(model(vec!["القاهرة — القاهرة، مصر".into(), "القاهرة — إلينوي، الولايات المتحدة".into()]));
    s.window().set_position(slint::PhysicalPosition::new(x, y));
    s.show().unwrap();

    let w = s.as_weak();
    let page = std::cell::Cell::new(0);
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(900), move || {
        let s = w.unwrap();
        let p = page.get();
        if p > 0 {
            let wh = s.window().window_handle();
            if let RawWindowHandle::Win32(h) = wh.window_handle().unwrap().as_raw() {
                match capture::window(windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _)) {
                    Ok(f) => {
                        let _ = f.save_bmp(&out.join(format!("settings_{}.bmp", p - 1)));
                    }
                    Err(e) => println!("page {}: {e}", p - 1),
                }
            }
        }
        if p == 7 && std::env::var_os("KEEP").is_some() {
            return;
        }
        if p == 7 {
            let _ = slint::quit_event_loop();
            return;
        }
        s.global::<Prefs>().set_page(p);
        page.set(p + 1);
    });
    slint::run_event_loop().unwrap();
}
