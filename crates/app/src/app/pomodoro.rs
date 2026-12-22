//! The Pomodoro timer on the taskbar strip: a click starts, pauses and resumes it, a right-click
//! stops it, and a long press opens its controls (`PomodoroPanel`). It counts the seconds while it
//! runs and only then wakes for them; behind a full-screen app on the only screen, where nobody
//! sees the taskbar, once a minute does.
//!
//! The end of a focus or a break is LiteTray's own on-screen notice with buttons (`Osd::ask`),
//! not a Windows notification: Windows drops those without a word while Do not disturb is on, by
//! itself in a full-screen app, and once the user has turned them off for the app.

use crate::*;
use litetray_core::pomodoro::{clock, minutes, Ended, Last, Phase, State, MAX_BREAK_MIN, MAX_FOCUS_MIN, STEP_MIN};
use litetray_core::prayer as p;

/// Segoe Fluent Icons: Stopwatch (focus and ready), Cafe (break), Pause, CheckMark, Stop.
const GLYPH_TIMER: char = '\u{E916}';
const GLYPH_BREAK: char = '\u{EC32}';
const GLYPH_PAUSE: char = '\u{E769}';
const GLYPH_DONE: char = '\u{E73E}';
const GLYPH_STOPPED: char = '\u{E71A}';
const FOCUS_RED: u32 = 0xFF6B6B;
const BREAK_GREEN: u32 = 0x6CCB5F;
const IDLE_GREY: u32 = 0xC8C8C8;

/// How long the controls may take to come up and settle.
const PANEL_OPENS: Duration = Duration::from_millis(800);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// What a button in the controls, a notice or a menu asks for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Do {
    /// Start, pause or resume.
    Click,
    Skip,
    Restart,
    Stop,
    /// This many steps of minutes more (or fewer) for what is running.
    Add(i32),
    /// A few more minutes of focus from the break that just began.
    MoreFocus,
    /// A new focus, unless one is under way already.
    Focus,
}

/// The buttons of the two notices, by index.
fn focus_answer(i: usize) {
    if i == 1 {
        with_app(|a| a.pomodoro_do(Do::MoreFocus));
    }
}

fn break_answer(_: usize) {
    with_app(|a| a.pomodoro_do(Do::Focus));
}

impl App {
    fn pomodoro_arabic(&self) -> bool {
        p::Lang::from_code(&self.settings.prayer_lang) == p::Lang::Ar
    }

    pub(crate) fn pomodoro_do(&mut self, what: Do) {
        if !self.settings.pomodoro {
            return;
        }
        let (now, focus, rest) = (now_ms(), self.settings.pomodoro_focus, self.settings.pomodoro_break);
        // It may have run out since the last wake: that comes first.
        self.tick_pomodoro();
        let t = &mut self.pomodoro;
        match what {
            Do::Click => t.click(now, focus),
            Do::Skip => t.skip(now, focus, rest),
            Do::Restart => t.restart(now, focus, rest),
            Do::Stop => t.stop(),
            Do::Add(steps) => t.add(now, steps * STEP_MIN as i32),
            Do::MoreFocus => t.more_focus(now, STEP_MIN),
            Do::Focus if t.phase() != Some(Phase::Focus) => t.skip(now, focus, rest),
            Do::Focus => {}
        }
        paths::log(&format!("pomodoro {what:?} -> {:?} {:?}", t.state, t.last));
        // Whatever the notice on screen asked is answered.
        if let Some(osd) = &self.osd {
            osd.unask();
        }
        self.tick_pomodoro();
        self.update_live();
    }

    /// New lengths, from the controls or from Settings. What is running keeps its end; they
    /// apply from the next focus or break.
    pub(crate) fn pomodoro_lengths(&mut self, focus: i32, rest: i32) {
        self.settings.pomodoro_focus = focus.clamp(1, MAX_FOCUS_MIN as i32) as u32;
        self.settings.pomodoro_break = rest.clamp(1, MAX_BREAK_MIN as i32) as u32;
        save_settings(&self.settings);
        if let Some(w) = &self.settings_win {
            let s = w.global::<Prefs>();
            s.set_pomodoro_focus(self.settings.pomodoro_focus as i32);
            s.set_pomodoro_break(self.settings.pomodoro_break as i32);
        }
        self.tick_pomodoro();
        self.update_live();
    }

    /// Says what ended and what comes next.
    fn pomodoro_notice(&self, ended: Ended) {
        let ar = self.pomodoro_arabic();
        let say = |a: &str, e: &str| if ar { a.to_string() } else { e.to_string() };
        let (rest, focus) = (minutes(self.settings.pomodoro_break, ar), minutes(self.settings.pomodoro_focus, ar));
        let start = say("ابدأ التركيز", "Start focus");
        let (glyph, tint, title, sub, actions, on): (_, _, _, _, _, fn(usize)) = match ended {
            Ended::Focus => (
                glyph::DONE,
                notice::GREEN,
                say("اكتملت جولة التركيز", "Focus finished"),
                if ar { format!("بدأت استراحة {rest}") } else { format!("A break of {rest} has started") },
                vec![say("خذ الاستراحة", "Take the break"), say(&format!("{} زيادة", minutes(STEP_MIN, true)), &format!("{STEP_MIN} more minutes"))],
                focus_answer,
            ),
            Ended::FocusAndBreak => (
                glyph::DONE,
                notice::GREEN,
                say("اكتملت الجولة واستراحتها", "Focus and break finished"),
                say("خلص وقتها والجهاز نايم", "Their time ran out while the PC slept"),
                vec![start],
                break_answer,
            ),
            Ended::Break => (
                glyph::FOCUS,
                notice::RED,
                say("انتهت الاستراحة", "Break over"),
                if ar { format!("جولة التركيز الجاية {focus}") } else { format!("The next focus is {focus}") },
                vec![start],
                break_answer,
            ),
        };
        paths::log(&format!("pomodoro ended: {ended:?}"));
        if self.settings.pomodoro_sound {
            sys::reminder_sound();
        }
        let labels: Vec<&str> = actions.iter().map(String::as_str).collect();
        let n = Notice::new(glyph, tint, &title).detail(&sub).actions(&labels);
        let (work, dpi) = self.notice_place();
        if !self.osd.as_ref().is_some_and(|o| o.ask(&n, self.settings.notice_style, work, dpi, on)) {
            self.tray.notify_with(&title, &sub, None);
        }
    }

    /// Moves the timer on, redraws its readout when it changed and sleeps until the next change.
    /// Also called after the PC wakes and when its settings change.
    pub(crate) fn tick_pomodoro(&mut self) {
        if !self.settings.pomodoro {
            self.pomodoro = Default::default();
            self.pomodoro_timer.stop();
            self.pomodoro_minute = None;
            self.hide_pomodoro_panel();
            if let Some(osd) = &self.osd {
                osd.unask();
            }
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
            self.pomodoro_notice(ended);
        }
        let open = self.pomodoro_open();
        // `fix_suspended`: a full-screen app is in front.
        let seen = open || !self.fix_suspended || taskbar::taskbars().len() > 1;
        match self.pomodoro.next_wake_ms(now, seen) {
            Some(ms) => self.pomodoro_timer.start(slint::TimerMode::SingleShot, Duration::from_millis(ms), || with_app(|a| a.tick_pomodoro())),
            None => self.pomodoro_timer.stop(),
        }
        let left = self.pomodoro.left_secs(now, self.settings.pomodoro_focus);
        // Paused keeps the colour of what is paused.
        let tint_of = |phase| if phase == Phase::Focus { FOCUS_RED } else { BREAK_GREEN };
        let (device, tint) = match (self.pomodoro.state, self.pomodoro.last) {
            (State::Ready, Last::Finished) => (GLYPH_DONE, BREAK_GREEN),
            (State::Ready, Last::Stopped) => (GLYPH_STOPPED, IDLE_GREY),
            (State::Ready, Last::Nothing) => (GLYPH_TIMER, IDLE_GREY),
            (State::Paused { phase, .. }, _) => (GLYPH_PAUSE, tint_of(phase)),
            (State::Running { phase: Phase::Focus, .. }, _) => (GLYPH_TIMER, FOCUS_RED),
            (State::Running { phase: Phase::Break, .. }, _) => (GLYPH_BREAK, BREAK_GREEN),
        };
        let text = match (self.pomodoro.state, self.pomodoro.last) {
            (State::Ready, Last::Finished) => if ar { "اكتملت" } else { "Finished" }.to_string(),
            (State::Ready, Last::Stopped) => if ar { "توقفت" } else { "Stopped" }.to_string(),
            (State::Ready, _) => p::short_in(left, lang),
            _ => clock(left),
        };
        let item = taskbar::Item { device, battery: None, text, tint, group: taskbar::GROUP_POMODORO, text_px: self.settings.counter_size as u8, arabic: ar };
        if self.pomodoro_item.as_ref() != Some(&item) {
            self.pomodoro_item = Some(item);
            self.refresh_battery_icons();
            // Settings goes by the minute.
            let minute = Some((device, left.div_ceil(60)));
            if self.pomodoro_minute != minute {
                self.pomodoro_minute = minute;
                self.update_live();
            }
        }
        if open {
            self.fill_pomodoro_panel(now);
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

    // ---- The controls ----

    fn pomodoro_open(&self) -> bool {
        self.pomodoro_panel.as_ref().is_some_and(|w| w.window().is_visible())
    }

    pub(crate) fn hide_pomodoro_panel(&self) {
        if let Some(w) = &self.pomodoro_panel {
            let _ = w.hide();
        }
    }

    /// Opens the controls beside the taskbar that holds `strip`, over the counter (whose middle is
    /// `x` pixels into it); with no strip, over the tray icon. Closes them if they are open.
    pub(crate) fn toggle_pomodoro_panel(&mut self, strip: Option<(HWND, i32)>) {
        if self.pomodoro_open() {
            self.hide_pomodoro_panel();
            return;
        }
        // The start of this same press has just closed them by taking the focus away.
        let press = Duration::from_millis(taskbar::LONG_PRESS_MS as u64 + 300);
        if !self.settings.pomodoro || (strip.is_some() && self.pomodoro_hidden_at.elapsed() < press) {
            return;
        }
        let mut r = RECT::default();
        self.pomodoro_anchor = match strip {
            Some((h, x)) if unsafe { GetWindowRect(h, &mut r) }.is_ok() => POINT { x: r.left + x, y: (r.top + r.bottom) / 2 },
            _ => self.tray.rect().map(|r| POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }).unwrap_or_default(),
        };
        if self.pomodoro_panel.is_none() {
            NEXT_IS_POPUP.store(true, std::sync::atomic::Ordering::Relaxed);
            let Ok(w) = PomodoroPanel::new() else { return };
            wire_pomodoro(&w);
            self.pomodoro_panel = Some(w);
        }
        self.fill_pomodoro_panel(now_ms());
        let Some(w) = &self.pomodoro_panel else { return };
        w.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = w.show();
        NEXT_IS_POPUP.store(false, std::sync::atomic::Ordering::Relaxed);
        if self.pomodoro_hwnd.is_none() {
            self.pomodoro_hwnd = popup_setup(w.window(), POPUP_POMODORO);
        }
        self.pomodoro_opened_at = Instant::now();
        self.tick_pomodoro();
        post(|a| a.place_pomodoro_panel());
    }

    fn place_pomodoro_panel(&mut self) {
        let Some(w) = self.pomodoro_panel.as_ref().filter(|w| w.window().is_visible()) else { return };
        let at = self.pomodoro_anchor;
        let mon = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
        let (screen, work, dpi) = monitor_info(mon);
        let four = |r: RECT| (r.left, r.top, r.right, r.bottom);
        // The size it will have on that monitor, which may have another scale than the last one.
        let px = |v: f32| (v * dpi as f32 / 96.0).round() as i32;
        let size = (px(w.get_wide()), px(w.get_high()));
        let (x, y) = litetray_core::placement::beside_taskbar(size, (at.x, at.y), four(screen), four(work), taskbar_rect(mon), px(12.0));
        w.window().set_position(slint::PhysicalPosition::new(x, y));
        self.focus_pomodoro_panel();
    }

    /// Gives the controls the focus, so they hear the keyboard and close at a click elsewhere, and
    /// sees to it that they keep it while they open: the first time, Windows takes it back as soon
    /// as the window has come up.
    fn focus_pomodoro_panel(&mut self) {
        let Some(hwnd) = self.pomodoro_hwnd.filter(|_| self.pomodoro_open()) else { return };
        let front = || unsafe { GetForegroundWindow() } == hwnd;
        paths::log(&format!("focus: front {} free {} after {:?}", front(), focus_is_free(), self.pomodoro_opened_at.elapsed()));
        if !front() {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
        if self.pomodoro_opened_at.elapsed() < PANEL_OPENS && (front() || focus_is_free()) {
            slint::Timer::single_shot(Duration::from_millis(80), || with_app(|a| a.focus_pomodoro_panel()));
        }
    }

    /// The focus went elsewhere: the controls close, unless they are still opening and nothing
    /// else has it.
    pub(crate) fn on_pomodoro_panel_left(&mut self) {
        if self.pomodoro_opened_at.elapsed() < PANEL_OPENS && focus_is_free() {
            self.focus_pomodoro_panel();
            return;
        }
        self.pomodoro_hidden_at = Instant::now();
        self.hide_pomodoro_panel();
    }

    fn fill_pomodoro_panel(&self, now: u64) {
        let Some(w) = &self.pomodoro_panel else { return };
        let (t, s, ar) = (&self.pomodoro, &self.settings, self.pomodoro_arabic());
        let lang = p::Lang::from_code(&s.prayer_lang);
        let say = |a: &str, e: &str| SharedString::from(if ar { a } else { e });
        let phase = t.phase();
        let left = t.left_secs(now, s.pomodoro_focus);
        let time_in = |secs: u32| {
            let local = (now / 1000) as i64 + (sys::utc_offset_hours() * 3600.0) as i64 + secs as i64;
            p::clock_in((local.rem_euclid(86_400) / 60) as u32, lang)
        };
        let title = match (t.state, t.last) {
            (State::Ready, Last::Nothing) => say("جاهز للتركيز", "Ready to focus"),
            (State::Ready, Last::Finished) => say("اكتملت الجولة", "Round finished"),
            (State::Ready, Last::Stopped) => say("توقفت الجولة قبل ما تكتمل", "Round stopped before the end"),
            (State::Running { phase: Phase::Focus, .. }, _) => say("تركيز", "Focus"),
            (State::Running { phase: Phase::Break, .. }, _) => say("استراحة", "Break"),
            (State::Paused { phase: Phase::Focus, .. }, _) => say("التركيز موقف مؤقتا", "Focus paused"),
            (State::Paused { phase: Phase::Break, .. }, _) => say("الاستراحة موقفة مؤقتا", "Break paused"),
        };
        let rest = minutes(s.pomodoro_break, ar);
        let detail = match t.state {
            State::Ready if t.last != Last::Nothing => say(&format!("الجولة الجاية {} وبعدها استراحة {rest}", minutes(s.pomodoro_focus, ar)), &format!("Next: {}, then a break of {rest}", minutes(s.pomodoro_focus, ar))),
            State::Ready => say(&format!("بعدها استراحة {rest}"), &format!("Then a break of {rest}")),
            State::Running { phase: Phase::Focus, .. } => say(&format!("تنتهي {} وبعدها استراحة {rest}", time_in(left)), &format!("Ends at {}, then a break of {rest}", time_in(left))),
            State::Running { phase: Phase::Break, .. } => say(&format!("تنتهي {}", time_in(left)), &format!("Ends at {}", time_in(left))),
            State::Paused { .. } => say("الوقت واقف لين تكمل", "The time stands still until you resume"),
        };
        let length = |n: u32| SharedString::from(if ar { minutes(n, true) } else { format!("{n} min") });
        let later = |p| if phase == Some(p) { say("من الجولة الجاية", "From the next round") } else { SharedString::default() };
        w.set_dark(!sys::light_apps());
        w.set_rtl(ar);
        w.set_words(PomodoroWords {
            title,
            detail,
            main: match t.state {
                State::Ready => say("ابدأ التركيز", "Start focus"),
                State::Running { .. } => say("إيقاف مؤقت", "Pause"),
                State::Paused { .. } => say("كمل", "Resume"),
            },
            skip: say("تخطي", "Skip"),
            restart: say("من البداية", "Restart"),
            stop: say("إنهاء", "Stop"),
            focus: say("مدة التركيز", "Focus length"),
            focus_note: later(Phase::Focus),
            rest: say("مدة الاستراحة", "Break length"),
            rest_note: later(Phase::Break),
            focus_length: length(s.pomodoro_focus),
            rest_length: length(s.pomodoro_break),
            settings: say("كل إعدادات البومودورو", "All Pomodoro settings"),
            less: say("وقت أقل", "less time"),
            more: say("وقت أكثر", "more time"),
        });
        w.set_state(match t.state {
            State::Ready => 0,
            State::Running { .. } => 1,
            State::Paused { .. } => 2,
        });
        w.set_phase(match phase {
            None => 0,
            Some(Phase::Focus) => 1,
            Some(Phase::Break) => 2,
        });
        w.set_last(match t.last {
            Last::Nothing => 0,
            Last::Finished => 1,
            Last::Stopped => 2,
        });
        w.set_time(clock(left).into());
        let (share, at) = t.round(now, s.pomodoro_focus, s.pomodoro_break);
        w.set_share(share);
        w.set_at(if t.state == State::Ready && t.last == Last::Finished { 1.0 } else { at });
        w.set_can_take(phase.is_some() && left > 60);
        w.set_focus_min(s.pomodoro_focus as i32);
        w.set_rest_min(s.pomodoro_break as i32);
    }

    /// Settings, on the Pomodoro page.
    fn open_pomodoro_settings(&mut self) {
        self.hide_pomodoro_panel();
        self.open_settings();
        if let Some(w) = &self.settings_win {
            w.global::<Prefs>().set_page(5);
        }
    }
}

fn wire_pomodoro(w: &PomodoroPanel) {
    w.on_main(|| with_app(|a| a.pomodoro_do(Do::Click)));
    w.on_skip(|| with_app(|a| a.pomodoro_do(Do::Skip)));
    w.on_restart(|| with_app(|a| a.pomodoro_do(Do::Restart)));
    w.on_stop(|| with_app(|a| a.pomodoro_do(Do::Stop)));
    w.on_add(|n| with_app(move |a| a.pomodoro_do(Do::Add(n))));
    w.on_lengths(|f, b| with_app(move |a| a.pomodoro_lengths(f, b)));
    w.on_settings(|| with_app(|a| a.open_pomodoro_settings()));
    w.on_dismiss(|| with_app(|a| a.hide_pomodoro_panel()));
}
