//! TEMPORARY BRANCH ONLY: sample data and a remote control for screenshots on CI.
use crate::*;
pub(crate) fn on() -> bool { std::env::var_os("LITETRAY_DEMO").is_some() }
fn dir() -> std::path::PathBuf { std::env::var_os("LITETRAY_DEMO").unwrap().into() }
pub(crate) fn icon(name: &str) -> slint::Image {
    std::fs::read(dir().join(format!("icons/{}.rgba", if name == "msedgewebview2" { "WhatsApp" } else { name }))).map(|b| slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&b, 32, 32))).unwrap_or_default()
}
impl App {
    fn demo_apps(&mut self, n: usize) {
        let names = [("brave", 0.7, 1), ("claude", 1.0, 0), ("discord_media", 0.4, 1), ("ego", 1.0, 0), ("Gemini", 1.0, 0), ("msedgewebview2", 0.55, 0), ("Muse.Root", 1.0, 0), ("obs-browser-page", 1.0, 0), ("obs64", 0.8, 1), ("steam", 1.0, 0), ("steamwebhelper", 1.0, 0), ("System sounds", 0.6, 0)];
        self.snap.sessions = names.iter().take(n).enumerate().map(|(i, (n, v, _))| litetray::audio::AppSession { pid: 100 + i as u32, name: (*n).into(), volume: *v, muted: false }).collect();
        self.demo_order();
    }
    pub(crate) fn demo_audio(&mut self) { self.update_flyout(); }
    fn demo_order(&mut self) {}
    fn demo_setups(&mut self, n: usize) {
        let r = |i: &str, n: &str| DeviceRef { id: i.into(), name: n.into() };
        let all = [("Sonar", "c", "SteelSeries Sonar - Gaming"), ("Voicemeeter", "b", "Speakers (VB-Audio Voicemeeter VAIO)"), ("Desk speakers", "s", "Speakers (Realtek)"), ("TV", "t", "TV (NVIDIA)"), ("Night", "n", "Night")];
        self.settings.setups = all.iter().take(n).map(|(n, i, d)| SoundSetup { name: (*n).into(), default_output: r(i, d), comms_output: r(i, d), pins: PinPolicy::Keep }).collect();
    }
    fn demo_outputs(&mut self, n: usize) {
        let all = ["Arctis Nova 7", "Steam Streaming Speakers", "GAMING DONGLE", "VG27AQ3A"];
        self.sonar = (n > 0).then(|| sonar::State { outputs: all.iter().take(n).map(|n| litetray_core::sonar::Device { id: (*n).into(), name: (*n).into() }).collect(), current: Some("Arctis Nova 7".into()), master: Some(0.64), moved: None, notices: vec![], saved: None });
        self.snap.default_output = if n > 0 { "c" } else { "s" }.into();
        self.settings.sonar = n > 0;
    }
    fn demo_batteries(&mut self, n: usize) {
        use batteries::{Kind, Level, Status};
        use litetray_core::battery::Reading;
        let b = |k: &str, n: &str, kind, level| Status { key: k.into(), name: n.into(), kind, level };
        let l = |p, c| Level::Battery(Reading { percent: p, charging: c });
        self.batteries = vec![b("1", "Viper V3 Pro", Kind::Mouse, l(36, false)), b("2", "Arctis Nova 7", Kind::Headset, l(98, false)), b("3", "MX Keys Mini", Kind::Keyboard, l(8, false)), b("4", "DualSense", Kind::Controller, l(60, true))].into_iter().take(n).collect();
    }
    fn demo_monitors(&mut self, n: usize) {
        self.monitors.clear();
        for (e, n, l) in [("AUS27EF", "VG27AQ3A", 29), ("BNQ7F32", "ZOWIE XL LCD", 13)].into_iter().take(n) {
            let (tx, rx) = std::sync::mpsc::channel();
            std::mem::forget(rx);
            self.monitors.push(Mon { edid: e.into(), name: n.into(), tx, level: l, hw_max: 100 });
        }
    }
    pub(crate) fn demo_start(&mut self) {
        let dev = |i: &str, n: &str| litetray::audio::Device { id: i.into(), name: n.into() };
        self.snap = Snapshot { outputs: vec![dev("b", "Speakers (VB-Audio Voicemeeter VAIO)"), dev("c", "SteelSeries Sonar - Gaming"), dev("s", "Speakers (Realtek)")], default_output: "c".into(), comms_output: "c".into(), master: 0.64, sessions: vec![] };
        self.current = Some(0);
        self.demo_apps(12);
        self.demo_setups(2);
        self.demo_outputs(4);
        self.demo_monitors(2);
        self.demo_batteries(2);
        self.low_armed = vec![("3".into(), false)];
        self.battery_last.clear();
        self.settings.tray_hidden = vec!["3".into(), "4".into()];
        self.settings.apollo = true;
        self.settings.prayer = true;
        self.settings.prayer_city = "Riyadh".into();
        self.settings.cycle_hotkey = "Ctrl+Alt+S".into();
        self.tick_prayer();
        self.refresh_battery_icons();
        self.update_flyout();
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
            let n: usize = v.parse().unwrap_or(0);
            match k {
                "apps" => self.demo_apps(n),
                "setups" => self.demo_setups(n),
                "outs" => self.demo_outputs(n),
                "bats" => self.demo_batteries(n),
                "mons" => self.demo_monitors(n),
                "apollo" => self.settings.apollo = n == 1,
                "awake" => self.keep_awake = n == 1,
                "link" => { self.settings.brightness_link = n == 1; if n == 1 { self.monitors.iter_mut().for_each(|m| m.level = 29) } }
                "status" => self.status = if n == 1 { "Voicemeeter: Output not found: Speakers (VB-Audio Voicemeeter VAIO)".into() } else { String::new() },
                _ => {}
            }
        }
        self.refresh_battery_icons();
        self.update_flyout();
        let _ = std::fs::write(dir().join("done.txt"), "ok");
    }
}
