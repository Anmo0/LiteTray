//! The Pomodoro timer on the taskbar strip: a click starts, pauses and resumes it, a
//! right-click stops it. It wakes only when the shown minute changes or a phase ends.

use crate::*;
use litetray_core::pomodoro::{Ended, Phase, State};

/// Segoe Fluent Icons: Stopwatch (focus and ready), Cafe (break), Pause.
const GLYPH_TIMER: char = '\u{E916}';
const GLYPH_BREAK: char = '\u{EC32}';
const GLYPH_PAUSE: char = '\u{E769}';
const FOCUS_RED: u32 = 0xFF6B6B;
const BREAK_GREEN: u32 = 0x6CCB5F;
const IDLE_GREY: u32 = 0xC8C8C8;

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl App {
    /// Left click on the strip or the tray menu: start, pause or resume.
    pub(crate) fn pomodoro_click(&mut self) {
        if !self.settings.pomodoro {
            return;
        }
        self.pomodoro.click(now_ms(), self.settings.pomodoro_focus);
        self.tick_pomodoro();
    }

    /// Right click on the strip or the tray menu: back to ready.
    pub(crate) fn pomodoro_stop(&mut self) {
        self.pomodoro.stop();
        self.tick_pomodoro();
    }

    /// Moves the timer on, redraws its readout when it changed and sleeps until the next change.
    /// Also called after the PC wakes and when its settings change.
    pub(crate) fn tick_pomodoro(&mut self) {
        use litetray_core::prayer as p;
        if !self.settings.pomodoro {
            self.pomodoro.stop();
            self.pomodoro_timer.stop();
            if self.pomodoro_item.take().is_some() {
                self.refresh_battery_icons();
            }
            self.update_live();
            return;
        }
        let now = now_ms();
        let lang = p::Lang::from_code(&self.settings.prayer_lang);
        let ar = lang == p::Lang::Ar;
        if let Some(ended) = self.pomodoro.tick(now, self.settings.pomodoro_break) {
            let (title, text) = match (ended, ar) {
                (Ended::Focus, true) => ("انتهى وقت التركيز".to_string(), format!("استرح {} دقائق.", self.settings.pomodoro_break)),
                (Ended::Focus, false) => ("Focus time is over".to_string(), format!("Take a {}-minute break.", self.settings.pomodoro_break)),
                (Ended::Break, true) => ("انتهت الاستراحة".to_string(), "اضغط على المؤقت في شريط المهام لتبدأ التركيز من جديد.".to_string()),
                (Ended::Break, false) => ("Break is over".to_string(), "Click the timer on the taskbar to start the next focus.".to_string()),
            };
            let (g, tint) = if ended == Ended::Focus { (glyph::BREAK, notice::GREEN) } else { (glyph::FOCUS, notice::RED) };
            let n = Notice::new(g, tint, &format!("{title}: {text}")).detail(text.trim_end_matches('.'));
            self.alert(n, &title, &text, || None);
        }
        match self.pomodoro.next_wake_ms(now) {
            Some(ms) => self.pomodoro_timer.start(slint::TimerMode::SingleShot, Duration::from_millis(ms), || with_app(|a| a.tick_pomodoro())),
            None => self.pomodoro_timer.stop(),
        }
        let (device, tint) = match self.pomodoro.state {
            State::Ready => (GLYPH_TIMER, IDLE_GREY),
            State::Paused { .. } => (GLYPH_PAUSE, IDLE_GREY),
            State::Running { phase: Phase::Focus, .. } => (GLYPH_TIMER, FOCUS_RED),
            State::Running { phase: Phase::Break, .. } => (GLYPH_BREAK, BREAK_GREEN),
        };
        let text = p::short_in(self.pomodoro.left_secs(now, self.settings.pomodoro_focus), lang);
        let item = taskbar::Item { device, battery: None, text, tint, group: taskbar::GROUP_POMODORO, text_px: self.settings.counter_size as u8 };
        if self.pomodoro_item.as_ref() != Some(&item) {
            self.pomodoro_item = Some(item);
            self.refresh_battery_icons();
            self.update_live();
        }
    }

    /// The tray menu's label for the click action.
    pub(crate) fn pomodoro_menu_label(&self) -> &'static str {
        match self.pomodoro.state {
            State::Ready => "Start Pomodoro",
            State::Running { .. } => "Pause Pomodoro",
            State::Paused { .. } => "Resume Pomodoro",
        }
    }
}
