//! TEMPORARY BRANCH ONLY: sample devices, and a few commands by file, for pictures on CI.
use crate::*;
fn dir() -> Option<std::path::PathBuf> { std::env::var_os("LITETRAY_DEMO").map(Into::into) }
pub(crate) fn on() -> bool { dir().is_some() }
pub(crate) fn snap(s: Snapshot) -> Snapshot {
    if !on() { return s; }
    let dev = |i: &str, n: &str| litetray::audio::Device { id: i.into(), name: n.into() };
    let names = [("Browser", 0.7), ("Discord call", 1.0), ("Discord sounds", 0.4), ("Game", 0.9), ("Music", 0.55), ("System sounds", 0.6)];
    let sessions = names.iter().enumerate().map(|(i, (n, v))| litetray::audio::AppSession { pid: 100 + i as u32, name: (*n).into(), volume: *v, muted: false, playing: ["Music", "Discord call"].contains(n), exe_path: None, description: None }).collect();
    Snapshot { outputs: vec![dev("a", "Headset (Wireless)"), dev("b", "Speakers (USB Audio)"), dev("c", "Monitor (HDMI)")], default_output: "a".into(), comms_output: "a".into(), master: 0.64, master_muted: false, sessions }
}
pub(crate) fn batteries(v: Vec<batteries::Status>) -> Vec<batteries::Status> {
    if !on() { return v; }
    use batteries::{Kind, Level, Status};
    let b = |k: &str, n: &str, kind, percent, charging| Status { key: k.into(), name: n.into(), kind, level: Level::Battery(litetray_core::battery::Reading { percent, charging }) };
    vec![b("m", "Mouse", Kind::Mouse, 82, false), b("h", "Headset", Kind::Headset, 64, true), b("k", "Keyboard", Kind::Keyboard, 41, false)]
}
pub(crate) fn sonar(s: Option<sonar::State>) -> Option<sonar::State> {
    if !on() { return s; }
    let dev = |i: &str, n: &str| litetray_core::sonar::Device { id: i.into(), name: n.into() };
    Some(sonar::State { outputs: vec![dev("h", "Headset (Wireless)"), dev("m", "Monitor (HDMI)")], current: Some("h".into()), ..Default::default() })
}
impl App {
    pub(crate) fn demo_monitors(&mut self) {
        if on() {
            self.monitors.clear();
            for (e, n) in [("AAA", "Main monitor"), ("BBB", "Side monitor")] { self.monitors.push(Mon { edid: e.into(), name: n.into(), tx: None, level: 60, hw_max: 100, pending_delta: 0 }); }
        }
    }
    pub(crate) fn demo_cmd(&mut self) {
        let Some(f) = dir().map(|d| d.join(if in_windows() { "w.txt" } else { "r.txt" })) else { return };
        let Ok(t) = std::fs::read_to_string(&f) else { return };
        let _ = std::fs::remove_file(&f);
        for c in t.split_whitespace() {
            let Some((k, v)) = c.split_once('=') else { continue };
            let n: i32 = v.parse().unwrap_or(0);
            match k {
                "settings" => self.open_settings(),
                "page" => if let Some(w) = &self.settings_win { w.global::<Prefs>().set_page(n) },
                "tab" => if let Some(w) = &self.settings_win { w.global::<Custom>().set_tab(n) }, //NEW
                "huge" => if let Some(w) = &self.settings_win { use slint::winit_030::WinitWindowAccessor; w.window().with_winit_window(|x| x.set_max_inner_size(Some(slint::winit_030::winit::dpi::PhysicalSize::new(4000u32, 3000u32)))); },
                "snap" => if let Some(w) = &self.settings_win {
                    if let Ok(b) = w.window().take_snapshot() {
                        let mut out = Vec::new();
                        for p in b.as_slice() { out.extend_from_slice(&[p.r, p.g, p.b, p.a]); }
                        let _ = std::fs::write(dir().unwrap().join(format!("{v}-{}x{}.rgba", b.width(), b.height())), out);
                    }
                },
                "low" => { let v = vec![batteries::Status { key: "k".into(), name: "Keyboard".into(), kind: batteries::Kind::Keyboard, level: batteries::Level::Battery(litetray_core::battery::Reading { percent: 8, charging: false }) }]; self.low_armed.clear(); self.demo_low(v) }
                "call" => { use litetray_core::prayer as p; let l = p::Lang::from_code(v); let m = Notice::new(glyph::MOSQUE, notice::GOLD, &p::call_text(3, l)).detail(&p::clock_in(924, l)); self.say(About::Prayer, &m) } //NEW
                "left" => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
                    if let litetray_core::pomodoro::State::Running { ends_ms, .. } = &mut self.pomodoro.state { *ends_ms = (now + n as i64 * 1000) as u64 }
                    self.tick_pomodoro();
                }
                "do" => self.pomodoro_do(match v { "click" => Do::Click, "stop" => Do::Stop, "skip" => Do::Skip, _ => Do::Restart }),
                _ => {}
            }
        }
        let _ = std::fs::write(f.with_extension("ok"), "ok");
    }
}

pub fn note(t: String) {
    use std::io::Write;
    let Some(d) = dir() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("note.txt")) { let _ = writeln!(f, "{t}"); }
}
