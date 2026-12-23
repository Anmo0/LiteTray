//! TEMPORARY BRANCH ONLY: sample data and a remote control for screenshots on CI.
use crate::*;
/// Sample clock: `clock=HHMMSS` sets the time in Makkah; it runs on from there.
static CLOCK: std::sync::Mutex<Option<(u64, std::time::Instant)>> = std::sync::Mutex::new(None);
pub(crate) fn now() -> std::time::SystemTime {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let t = SystemTime::now();
    if !on() { return t }
    let (set, at) = *CLOCK.lock().unwrap().get_or_insert((14 * 3600 + 49 * 60, std::time::Instant::now()));
    let day = t.duration_since(UNIX_EPOCH).unwrap().as_secs() / 86_400;
    UNIX_EPOCH + Duration::from_secs(day * 86_400) + Duration::from_secs(set) - Duration::from_secs(3 * 3600) + at.elapsed()
}
pub(crate) fn on() -> bool { std::env::var_os("LITETRAY_DEMO").is_some() }
/// The release the pictures are for.
pub(crate) fn version() -> &'static str { if on() { "2.0.0" } else { env!("LT_VERSION") } }
fn dir() -> std::path::PathBuf { std::env::var_os("LITETRAY_DEMO").unwrap().into() }
impl App {
    pub(crate) fn demo_start(&mut self) {
        let dev = |i: &str, n: &str| litetray::audio::Device { id: i.into(), name: n.into() };
        let names = [("Browser", 0.7), ("Discord call", 1.0), ("Discord sounds", 0.4), ("Game", 0.9), ("Music", 0.55)];
        let mut sessions: Vec<_> = names.iter().enumerate().map(|(i, (n, v))| litetray::audio::AppSession { pid: 100 + i as u32, name: (*n).into(), volume: *v, muted: false, playing: ["Music", "Discord call"].contains(n) }).collect();
        sessions.push(litetray::audio::AppSession { pid: 1, name: "System sounds".into(), volume: 0.6, muted: false, playing: false });
        self.snap = Snapshot { outputs: vec![dev("a", "Headset (Wireless)"), dev("b", "Speakers (USB Audio)"), dev("c", "Monitor (HDMI)")], default_output: "a".into(), comms_output: "a".into(), master: 0.64, sessions };
        let r = |i: &str, n: &str| DeviceRef { id: i.into(), name: n.into() };
        self.settings.setups = vec![
            SoundSetup { name: "Headset".into(), default_output: r("a", "Headset (Wireless)"), comms_output: r("a", "Headset (Wireless)"), pins: PinPolicy::Keep },
            SoundSetup { name: "Speakers".into(), default_output: r("b", "Speakers (USB Audio)"), comms_output: r("b", "Speakers (USB Audio)"), pins: PinPolicy::Keep },
        ];
        self.order_apps();
        self.current = Some(0);
        self.monitors.clear();
        for (e, n) in [("AAA", "Main monitor"), ("BBB", "Side monitor")] {
            let (tx, rx) = std::sync::mpsc::channel();
            std::mem::forget(rx);
            self.monitors.push(Mon { edid: e.into(), name: n.into(), tx, level: 60, hw_max: 100 });
        }
        use batteries::{Kind, Level, Status};
        use litetray_core::battery::Reading;
        let b = |k: &str, n: &str, kind, level| Status { key: k.into(), name: n.into(), kind, level };
        let l = |p, c| Level::Battery(Reading { percent: p, charging: c });
        let v = vec![b("1", "Mouse", Kind::Mouse, l(82, false)), b("2", "Headset", Kind::Headset, l(64, true)), b("3", "Keyboard", Kind::Keyboard, l(8, false))];
        self.low_armed = vec![("3".into(), false)];
        self.battery_last.clear();
        self.batteries = v;
        self.settings.tray_hidden = vec!["3".into()];
        let s = &mut self.settings;
        (s.prayer, s.pomodoro, s.layout_fix, s.mic_mute, s.brightness_link) = (true, true, true, true, true);
        (s.sonar, s.voicemeeter, s.obs_sync, s.keep_translucenttb) = (false, true, true, true);
        (s.prayer_city, s.headset_switch, s.headset_key, s.headset_name) = ("Makkah".into(), true, "2".into(), "Headset".into());
        s.cycle_hotkey = "Ctrl+Alt+S".into();
        (self.settings.headset_on, self.settings.headset_off) = ("Headset".into(), "Speakers".into());
        (self.settings.check_updates, self.settings.last_update_check) = (true, 4_000_000_000);
        self.update_status = "You have the latest version.".into();
        self.tick_prayer();
        if self.pomodoro.state == litetray_core::pomodoro::State::Ready && std::env::var_os("LITETRAY_IDLE").is_none() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
            self.pomodoro.click(now, 25);
            if let litetray_core::pomodoro::State::Running { ends_ms, .. } = &mut self.pomodoro.state { *ends_ms = now + 13 * 60_000 - 5000 }
        }
        self.tick_pomodoro();
        self.refresh_battery_icons();
        self.update_flyout();
        self.update_settings_window();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(100), || with_app(|a| a.demo_cmd()));
        std::mem::forget(t);
    }
    fn demo_cmd(&mut self) {
        let f = dir().join("cmd.txt");
        let Ok(t) = std::fs::read_to_string(&f) else { return };
        let _ = std::fs::remove_file(&f);
        for c in t.split_whitespace() {
            let Some((k, v)) = c.split_once('=') else { continue };
            let n: i32 = v.parse().unwrap_or(0);
            match k {
                "look" => { self.settings.settings_style = n as u32; self.dress_settings(); self.update_settings_window(); }
                "page" => if let Some(w) = &self.settings_win { w.global::<Prefs>().set_page(n) },
                "open" => self.open_settings(),
                // Lets the window be larger than the CI screen, for the 2560x1440 pictures.
                "huge" => if let Some(w) = &self.settings_win { use slint::winit_030::WinitWindowAccessor; w.window().with_winit_window(|x| x.set_max_inner_size(Some(slint::winit_030::winit::dpi::PhysicalSize::new(4000u32, 3000u32)))); },
                "close" => if let Some(w) = &self.settings_win { let _ = w.hide(); },
                "snap" => if let Some(w) = &self.settings_win {
                    if let Ok(b) = w.window().take_snapshot() {
                        let mut out = format!("P6 {} {} 255\n", b.width(), b.height()).into_bytes();
                        for p in b.as_slice() { out.extend_from_slice(&[p.r, p.g, p.b]); }
                        let _ = std::fs::write(dir().join(format!("{v}.ppm")), out);
                    }
                },
                "size" => { self.settings.counter_size = n as u32; self.prayer_item = None; self.pomodoro_item = None; self.tick_prayer(); self.tick_pomodoro(); self.refresh_battery_icons(); }
                "lang" => { self.settings.prayer_lang = v.into(); self.prayer_item = None; self.pomodoro_item = None; self.tick_prayer(); self.tick_pomodoro(); }
                "clock" => { *CLOCK.lock().unwrap() = Some(((n / 10000 * 3600 + n / 100 % 100 * 60 + n % 100) as u64, Instant::now())); self.tick_prayer(); }
                "keep" => {}
                "style" => self.settings.notice_style = n as u32,
                "bright" => self.show_notice(&Notice::new(glyph::BRIGHTNESS, notice::AMBER, "Brightness 60%").value("60%", Some(60)), 9000),
                "sound" => self.show_notice(&Notice::new(device_glyph(batteries::Kind::Headset), notice::BLUE, "Headset").detail("Sound setup"), 9000),
                "mic" => self.show_notice(&Notice::new(glyph::MIC_OFF, notice::RED, "Microphone muted"), 9000),
                "lang2" => { self.settings.prayer_lang = v.into(); self.prayer_item = None; self.pomodoro_item = None; self.tick_prayer(); self.tick_pomodoro(); }
                "left" => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
                    if let litetray_core::pomodoro::State::Running { ends_ms, .. } = &mut self.pomodoro.state { *ends_ms = (now + n as i64 * 1000) as u64 }
                    self.tick_pomodoro();
                }
                "do" => self.pomodoro_do(match v { "click" => Do::Click, "stop" => Do::Stop, "skip" => Do::Skip, "restart" => Do::Restart, _ => Do::Focus }),
                "bstyle" => { self.settings.battery_style = n as u32; self.update_flyout(); }
                "pstyle" => { self.settings.prayer_style = n as u32; }
                "card" => { let h = HWND(n as isize as *mut _); self.card_hidden_at = Instant::now() - Duration::from_secs(5); self.toggle_card(h) }
                "pcard" => { let h = HWND(n as isize as *mut _); self.prayer_hidden_at = Instant::now() - Duration::from_secs(5); self.toggle_prayer(h) }
                "panel" => { let h = HWND(n as isize as *mut _); self.pomodoro_hidden_at = Instant::now() - Duration::from_secs(5); self.toggle_pomodoro_panel(Some((h, 330))) }
                "flyout" => { self.flyout_hidden_at = Instant::now() - Duration::from_secs(5); self.toggle_flyout() }
                _ => {}
            }
        }
        let _ = std::fs::write(dir().join("done.txt"), "ok");
    }
}
