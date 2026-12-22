//! TEMPORARY BRANCH ONLY: sample data and a remote control for screenshots on CI.
use crate::*;
pub(crate) fn on() -> bool { std::env::var_os("LITETRAY_DEMO").is_some() }
fn dir() -> std::path::PathBuf { std::env::var_os("LITETRAY_DEMO").unwrap().into() }
impl App {
    pub(crate) fn demo_start(&mut self) {
        let dev = |i: &str, n: &str| litetray::audio::Device { id: i.into(), name: n.into() };
        let pids: Vec<u32> = std::env::var("LITETRAY_PIDS").unwrap_or_default().split(',').filter_map(|p| p.parse().ok()).collect();
        let names = [("Edge", 0.7), ("Discord", 1.0), ("Counter-Strike 2", 0.9), ("Spotify", 0.55), ("OBS Studio", 0.8)];
        let mut sessions: Vec<_> = names.iter().enumerate().map(|(i, (n, v))| litetray::audio::AppSession { pid: pids.get(i % pids.len().max(1)).copied().unwrap_or(0), name: (*n).into(), volume: *v, muted: false }).collect();
        sessions.push(litetray::audio::AppSession { pid: 1, name: "System sounds".into(), volume: 0.6, muted: false });
        self.snap = Snapshot { outputs: vec![dev("a", "Arctis Nova 7 (SteelSeries)"), dev("b", "Speakers (VB-Audio Voicemeeter VAIO)"), dev("c", "SteelSeries Sonar - Gaming"), dev("d", "VG27AQ3A (NVIDIA High Definition Audio)")], default_output: "a".into(), comms_output: "a".into(), master: 0.64, sessions };
        let r = |i: &str, n: &str| DeviceRef { id: i.into(), name: n.into() };
        self.settings.setups = vec![
            SoundSetup { name: "Sonar".into(), default_output: r("a", "Arctis Nova 7 (SteelSeries)"), comms_output: r("a", "Arctis Nova 7 (SteelSeries)"), pins: PinPolicy::Keep },
            SoundSetup { name: "Voicemeeter".into(), default_output: r("b", "Speakers (VB-Audio Voicemeeter VAIO)"), comms_output: r("b", "Speakers (VB-Audio Voicemeeter VAIO)"), pins: PinPolicy::Keep },
        ];
        self.current = Some(0);
        self.monitors.clear();
        for (e, n) in [("AUS27EF", "VG27AQ3A"), ("BNQ7F32", "ZOWIE XL LCD")] {
            let (tx, rx) = std::sync::mpsc::channel();
            std::mem::forget(rx);
            self.monitors.push(Mon { edid: e.into(), name: n.into(), tx, level: 29, hw_max: 100 });
        }
        use batteries::{Kind, Level, Status};
        use litetray_core::battery::Reading;
        let b = |k: &str, n: &str, kind, level| Status { key: k.into(), name: n.into(), kind, level };
        let l = |p, c| Level::Battery(Reading { percent: p, charging: c });
        let v = vec![b("1", "Viper V3 Pro", Kind::Mouse, l(54, false)), b("2", "Arctis Nova 7", Kind::Headset, l(100, false)), b("3", "MX Keys Mini", Kind::Keyboard, l(8, false)), b("4", "GAMING DONGLE 2.4G", Kind::Headset, Level::Connected)];
        self.low_armed = vec![("3".into(), false)];
        self.battery_last.clear();
        self.batteries = v;
        self.settings.tray_hidden = vec!["3".into(), "4".into()];
        let s = &mut self.settings;
        (s.prayer, s.pomodoro, s.layout_fix, s.mic_mute, s.brightness_link) = (true, true, true, true, true);
        (s.sonar, s.voicemeeter, s.obs_sync, s.keep_translucenttb) = (true, true, true, true);
        (s.prayer_city, s.headset_switch, s.headset_key, s.headset_name) = ("Riyadh".into(), true, "2".into(), "Arctis Nova 7".into());
        s.cycle_hotkey = "Ctrl+Alt+S".into();
        self.update_status = "You have the latest version.".into();
        self.tick_prayer();
        if self.pomodoro.state == litetray_core::pomodoro::State::Ready && std::env::var_os("LITETRAY_IDLE").is_none() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
            self.pomodoro.state = litetray_core::pomodoro::State::Running { phase: litetray_core::pomodoro::Phase::Focus, ends_ms: now + 13 * 60_000 - 5000 };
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
                _ => {}
            }
        }
        let _ = std::fs::write(dir().join("done.txt"), "ok");
    }
}
