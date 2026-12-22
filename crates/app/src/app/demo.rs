//! TEMPORARY BRANCH ONLY: a remote control for screenshots on CI.
use crate::*;
use litetray_core::pomodoro::{Phase, State};
fn dir() -> Option<std::path::PathBuf> { std::env::var_os("LITETRAY_DEMO").map(Into::into) }
impl App {
    pub(crate) fn demo_start(&mut self) {
        if dir().is_none() { return }
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(100), || with_app(|a| a.demo_cmd()));
        std::mem::forget(t);
    }
    fn demo_cmd(&mut self) {
        let f = dir().unwrap().join("cmd.txt");
        let Ok(t) = std::fs::read_to_string(&f) else { return };
        let _ = std::fs::remove_file(&f);
        let mut said = String::new();
        for c in t.split_whitespace() {
            let Some((k, v)) = c.split_once('=') else { continue };
            let n: i64 = v.parse().unwrap_or(0);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
            match k {
                // The running phase ends this many seconds from now (or ended then), as after a sleep:
                // "ends" also sets the wake, "slept" leaves it to what Windows says on waking.
                "ends" | "slept" => {
                    if let State::Running { ends_ms, .. } = &mut self.pomodoro.state { *ends_ms = (now + n * 1000) as u64 }
                    if k == "ends" { self.tick_pomodoro() }
                }
                "do" => self.pomodoro_do(match v { "click" => Do::Click, "stop" => Do::Stop, "skip" => Do::Skip, "restart" => Do::Restart, _ => Do::Focus }),
                "style" => self.settings.notice_style = n as u32,
                "lang" => { self.settings.prayer_lang = v.into(); self.prayer_item = None; self.pomodoro_item = None; self.tick_prayer(); self.tick_pomodoro(); }
                "size" => { self.settings.counter_size = n as u32; self.prayer_item = None; self.pomodoro_item = None; self.tick_prayer(); self.tick_pomodoro(); }
                "notice" => self.show_notice(&Notice::new(glyph::BRIGHTNESS, notice::AMBER, "Brightness 60%").value("60%", Some(60)), osd::SHORT_MS),
                "settings" => { self.open_settings(); if let Some(w) = &self.settings_win { w.global::<Prefs>().set_page(5) } }
                "close" => if let Some(w) = &self.settings_win { let _ = w.hide(); },
                "phase" => if n == 2 { if let State::Running { phase, .. } = &mut self.pomodoro.state { *phase = Phase::Break } },
                _ => {}
            }
        }
        said += &format!("{:?} {:?} focus {} break {}", self.pomodoro.state, self.pomodoro.last, self.settings.pomodoro_focus, self.settings.pomodoro_break);
        if let Some(w) = &self.settings_win { let p = w.global::<Prefs>(); said += &format!(" | settings {} {} {} {}", p.get_pomodoro_focus(), p.get_pomodoro_break(), p.get_pomodoro_time(), p.get_pomodoro_detail()); }
        let _ = std::fs::write(dir().unwrap().join("done.txt"), said);
    }
}
