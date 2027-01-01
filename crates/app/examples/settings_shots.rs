//! Renders the Settings window with sample data and saves a screenshot of every page, to check
//! the layout. Opens on the side screen and never takes focus.
//! cargo run -p litetray --release --example settings_shots -- <out dir> [x y [look 0-1 [ar [width height]]]]
//! With `ar` it is the Arabic window.
slint::include_modules!();

use litetray::capture;
use litetray_core::lang::{fill, tr};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn pick(name: &str, in_tray: bool) -> BatteryPick {
    let gauge = BoardBattery { device: "\u{E962}".into(), name: name.into(), level: 82, charging: false, low: false };
    BatteryPick { name: name.into(), in_tray, place: if in_tray { 0 } else { 1 }, gauge, status: tr("On battery").into() }
}

/// What the sidebar and the board say now.
fn now(p: &Prefs) {
    let live = |t: &str, tone: i32, level: f32| LiveInfo { text: t.into(), tone, level };
    p.set_live(model(vec![
        live(&fill("Version {}", &[&"2.2.0"]), 0, -1.0),
        live("Arctis Nova 7", 0, 0.8),
        live("60%", 0, 0.6),
        live("Viper V3 Pro 8%", 2, 0.0),
        live(&fill("in {}", &[&"1:05"]), 0, 0.4),
        live(&fill("{0}, {1} left", &[&tr("Focus"), &litetray_core::pomodoro::minutes(12, litetray_core::lang::arabic())]), 3, 0.5),
        live("Ctrl+K", 0, -1.0),
        live(&fill("{} on", &[&2]), 0, -1.0),
    ]));
    p.set_version(fill("Version {}", &[&"2.2.0"]).into());
    p.set_output_now("Arctis Nova 7".into());
    p.set_output_detail(fill("Next setup: {}", &[&"Ctrl+Alt+S"]).into());
    p.set_volume(80.0);
    p.set_board_setups(model([("Headset", true), ("Speakers", false)].iter().map(|(n, a)| BoardSetup { name: (*n).into(), output: "".into(), active: *a }).collect()));
    let app = |n: &str, v: f32| AppRow { pid: 1, name: n.into(), volume: v, muted: false, icon: Default::default(), playing: true };
    p.set_apps(model(vec![app("Browser", 0.7), app(&fill("{} call", &[&"Discord"]), 1.0), app(tr("System sounds"), 0.4)]));
    p.set_monitors(model(vec![MonitorRow { name: "Main monitor".into(), level: 60 }, MonitorRow { name: "Side monitor".into(), level: 45 }]));
    p.set_brightness(60);
    p.set_brightness_detail(fill("{} monitors, together", &[&2]).into());
    let b = |n: &str, level: i32, charging: bool, low: bool| BoardBattery { device: "\u{E962}".into(), name: n.into(), level, charging, low };
    p.set_board_batteries(model(vec![b("Viper V3 Pro", 8, false, true), b("Arctis Nova 7", 64, true, false)]));
    p.set_board_read(2);
    use litetray_core::prayer::Lang;
    let speech = if litetray_core::lang::arabic() { Lang::Ar } else { Lang::En };
    p.set_prayer_next(speech.name(3).into());
    p.set_prayer_left(fill("in {}", &[&"1:05"]).into());
    p.set_prayer_place(if speech == Lang::Ar { "جازان" } else { "Jazan" }.into());
    p.set_prayer_now(0.4);
    p.set_prayer_times(model((0..6).map(|i| PrayerTime { name: speech.name(i).into(), time: litetray_core::prayer::clock_in(300 + i as u32 * 170, speech).into(), next: i == 3, past: i < 3, minor: i == 1 }).collect()));
    p.set_pomodoro(true);
    p.set_pomodoro_time(litetray_core::pomodoro::minutes(12, speech == Lang::Ar).into());
    p.set_pomodoro_detail(fill("Focus, then a break of {}", &[&litetray_core::pomodoro::minutes(5, speech == Lang::Ar)]).into());
    p.set_pomodoro_state(1);
    p.set_pomodoro_tone(3);
    p.set_pomodoro_progress(0.5);
    p.set_found(2);
    p.set_connected_title(fill("{} on", &[&2]).into());
    p.set_connected("SteelSeries Sonar, Voicemeeter".into());
    p.set_not_found("OBS Studio".into());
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
    let arabic = args.get(5).is_some_and(|a| a == "ar");
    litetray_core::lang::set_arabic(arabic);
    slint::select_bundled_translation(if arabic { "ar" } else { "" }).unwrap();
    if let (Some(w), Some(h)) = (args.get(6).and_then(|v| v.parse().ok()), args.get(7).and_then(|v| v.parse().ok())) {
        s.window().set_size(slint::PhysicalSize::new(w, h));
    }
    let p = s.global::<Prefs>();
    p.set_language(arabic as i32);
    now(&p);
    p.set_style(args.get(4).and_then(|v| v.parse().ok()).unwrap_or(0));
    p.set_devices(model(vec!["Headset (Arctis Nova 7)".into(), "Speakers (Realtek)".into(), "Monitor (NVIDIA HD Audio)".into()]));
    p.set_setups(model(vec![
        SetupEdit { name: "Headset".into(), default_index: 0, comms_index: 0, release: false },
        SetupEdit { name: "Speakers".into(), default_index: 1, comms_index: 0, release: true },
    ]));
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
    let names = [tr("Next sound setup"), tr("Mute the sound"), tr("Mute the microphone"), tr("Brighter"), tr("Darker"), tr("Fix the selected text"), tr("Always to Arabic"), tr("Always to English"), tr("Undo")];
    let keys: Vec<KeyRow> = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let k = litetray_core::settings::Settings::original_keys(i);
            KeyRow { id: i as i32, name: (*n).into(), said: k.as_str().into(), keys: model(k.split('+').map(slint::SharedString::from).collect()), on: i != 2, allowed: true, ..Default::default() }
        })
        .collect();
    p.set_keys(model(keys));
    p.set_keys_on(8);
    let integ = |name: &str, detail: &str, found: bool, enabled: bool| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled };
    p.set_integrations(model(vec![
        integ("SteelSeries Sonar", tr("Pick Sonar's output in the panel; the volume slider sets Sonar's master."), true, true),
        integ("Voicemeeter", tr("Started in the background when a sound setup plays to it."), true, false),
        integ("OBS Studio", tr("Switches scene and audio inputs with the sound setup ([obs] rules in settings.ini)."), false, false),
    ]));
    p.set_check_updates(true);
    p.set_update_status(fill("You have the latest version ({}).", &[&"2.2.0"]).into());
    p.set_prayer(true);
    p.set_prayer_cities(model(vec!["جازان (Jazan)".into(), "الرياض (Riyadh)".into()]));
    p.set_prayer_city(0);
    p.set_city_query("Cairo".into());
    p.set_city_search_status(tr("Pick your city:").into());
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
        if p == 8 && std::env::var_os("KEEP").is_some() {
            return;
        }
        if p == 8 {
            let _ = slint::quit_event_loop();
            return;
        }
        s.global::<Prefs>().set_page(if p == 0 && s.global::<Prefs>().get_style() == 1 { -1 } else { p });
        page.set(p + 1);
    });
    slint::run_event_loop().unwrap();
}
