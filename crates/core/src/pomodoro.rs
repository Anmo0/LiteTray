//! Pomodoro timer: focus, then a break, shown on the taskbar strip.
//!
//! A click starts a focus, pauses it and resumes it. When a focus ends the break starts by
//! itself; when the break ends the timer waits for the next click (the user decides when to
//! focus again). The controls opened from the taskbar can also skip, restart and stop, and add
//! or take minutes from what is running. Once it runs the readout counts the seconds (owner,
//! 2026-12-22), so it wakes once a second then; waiting, paused or unseen it doesn't.
//!
//! A round counts as finished only when its focus ran to the end: `last` says how the round
//! before went, and a focus that was stopped or skipped is never `Finished`.

/// What the timer is counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Focus,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State {
    /// Waiting for a click to start a focus.
    Ready,
    /// Counting down; ends at `ends_ms` (milliseconds on the caller's clock).
    Running { phase: Phase, ends_ms: u64 },
    /// Paused with `left_ms` to go.
    Paused { phase: Phase, left_ms: u64 },
}

/// How the round before went, while the timer waits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Last {
    /// None yet, or its focus was skipped.
    #[default]
    Nothing,
    /// Its focus ran to the end.
    Finished,
    /// Stopped before its focus was over.
    Stopped,
}

/// What just ended (for the notification).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Focus over; the break has started.
    Focus,
    /// Focus over, and its break too, while nothing could be shown (the PC slept).
    FocusAndBreak,
    /// Break over; ready for the next focus.
    Break,
}

pub const DEFAULT_FOCUS_MIN: u32 = 25;
pub const DEFAULT_BREAK_MIN: u32 = 5;
pub const MAX_FOCUS_MIN: u32 = 180;
pub const MAX_BREAK_MIN: u32 = 60;
/// One press of the controls adds or takes this many minutes.
pub const STEP_MIN: u32 = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pomodoro {
    pub state: State,
    pub last: Last,
    /// The whole length of what is running or paused, added minutes included.
    total_ms: u64,
    /// This round's focus ran to its end.
    focused: bool,
}

impl Default for State {
    fn default() -> Self {
        State::Ready
    }
}

const MINUTE: u64 = 60_000;

fn mins_ms(m: u32) -> u64 {
    m.max(1) as u64 * MINUTE
}

impl Pomodoro {
    fn run(&mut self, phase: Phase, starts_ms: u64, total_ms: u64) {
        self.total_ms = total_ms;
        self.state = State::Running { phase, ends_ms: starts_ms + total_ms };
    }

    fn start_focus(&mut self, now_ms: u64, focus_min: u32) {
        self.focused = false;
        self.last = Last::Nothing;
        self.run(Phase::Focus, now_ms, mins_ms(focus_min));
    }

    /// Start, pause or resume.
    pub fn click(&mut self, now_ms: u64, focus_min: u32) {
        match self.state {
            State::Ready => self.start_focus(now_ms, focus_min),
            State::Running { phase, ends_ms } => self.state = State::Paused { phase, left_ms: ends_ms.saturating_sub(now_ms) },
            State::Paused { phase, left_ms } => self.state = State::Running { phase, ends_ms: now_ms + left_ms },
        }
    }

    /// Back to Ready, whatever it was doing. The round counts only if its focus was over.
    pub fn stop(&mut self) {
        if self.state != State::Ready {
            self.last = if self.focused { Last::Finished } else { Last::Stopped };
        }
        self.state = State::Ready;
    }

    /// On to what comes next, now: from a focus to its break, from a break to a new focus.
    pub fn skip(&mut self, now_ms: u64, focus_min: u32, break_min: u32) {
        match self.phase() {
            Some(Phase::Focus) => self.run(Phase::Break, now_ms, mins_ms(break_min)),
            _ => self.start_focus(now_ms, focus_min),
        }
    }

    /// The running (or paused) focus or break again, from its full length.
    pub fn restart(&mut self, now_ms: u64, focus_min: u32, break_min: u32) {
        match self.phase() {
            Some(Phase::Break) => self.run(Phase::Break, now_ms, mins_ms(break_min)),
            _ => self.start_focus(now_ms, focus_min),
        }
    }

    /// Adds minutes to what is running or paused, or takes some away (at least one stays: ending
    /// it is what skip and stop are for).
    pub fn add(&mut self, now_ms: u64, minutes: i32) {
        let Some(left) = self.phase().map(|_| self.left_ms(now_ms, 0)) else { return };
        let by = minutes as i64 * MINUTE as i64;
        let new = if by < 0 { (left as i64 + by).max(MINUTE.min(left) as i64) as u64 } else { (left + by as u64).min(mins_ms(MAX_FOCUS_MIN).max(left)) };
        self.total_ms = (self.total_ms + new).saturating_sub(left).max(new);
        match &mut self.state {
            State::Running { ends_ms, .. } => *ends_ms = now_ms + new,
            State::Paused { left_ms, .. } => *left_ms = new,
            State::Ready => {}
        }
    }

    /// Back to work for a few more minutes from the break that just started. The round stays
    /// finished, and a full break follows.
    pub fn more_focus(&mut self, now_ms: u64, minutes: u32) {
        if self.phase() == Some(Phase::Break) {
            self.run(Phase::Focus, now_ms, mins_ms(minutes));
        }
    }

    /// Moves on when the running phase is over. Call it when the wake from `next_wake_ms` comes
    /// (and after the PC wakes from sleep: a long sleep may have passed both phases, but only
    /// one notification is given for them).
    pub fn tick(&mut self, now_ms: u64, break_min: u32) -> Option<Ended> {
        let State::Running { phase, ends_ms } = self.state else { return None };
        if now_ms < ends_ms {
            return None;
        }
        if phase == Phase::Focus {
            self.focused = true;
            // The break counts from when the focus ended, so a late wake doesn't stretch it.
            self.run(Phase::Break, ends_ms, mins_ms(break_min));
            if now_ms < ends_ms + self.total_ms {
                return Some(Ended::Focus);
            }
        }
        self.state = State::Ready;
        self.last = if self.focused { Last::Finished } else { Last::Nothing };
        Some(if phase == Phase::Focus { Ended::FocusAndBreak } else { Ended::Break })
    }

    fn left_ms(&self, now_ms: u64, focus_min: u32) -> u64 {
        match self.state {
            State::Ready => mins_ms(focus_min),
            State::Running { ends_ms, .. } => ends_ms.saturating_sub(now_ms),
            State::Paused { left_ms, .. } => left_ms,
        }
    }

    /// Seconds left in the current phase (the full focus length while Ready).
    pub fn left_secs(&self, now_ms: u64, focus_min: u32) -> u32 {
        self.left_ms(now_ms, focus_min).div_ceil(1000) as u32
    }

    /// How much of the current phase has gone, 0 to 1 (0 while Ready).
    pub fn progress(&self, now_ms: u64) -> f32 {
        if self.state == State::Ready || self.total_ms == 0 {
            return 0.0;
        }
        (1.0 - self.left_ms(now_ms, 0) as f32 / self.total_ms as f32).clamp(0.0, 1.0)
    }

    /// The round as one line, focus then break: the focus's share of it, and how far along it is.
    pub fn round(&self, now_ms: u64, focus_min: u32, break_min: u32) -> (f32, f32) {
        let running = |p| if self.phase() == Some(p) { Some(self.total_ms) } else { None };
        let focus = running(Phase::Focus).unwrap_or(mins_ms(focus_min)) as f32;
        let brk = running(Phase::Break).unwrap_or(mins_ms(break_min)) as f32;
        let share = focus / (focus + brk);
        let done = self.progress(now_ms);
        (share, if self.phase() == Some(Phase::Break) { share + (1.0 - share) * done } else { share * done })
    }

    /// Milliseconds until the shown second changes (with `seen`: the readout is in sight) or the
    /// phase ends, at most a minute; None while nothing counts down.
    pub fn next_wake_ms(&self, now_ms: u64, seen: bool) -> Option<u64> {
        let State::Running { ends_ms, .. } = self.state else { return None };
        let left = ends_ms.saturating_sub(now_ms);
        // What is shown changes when `left` crosses a whole second (or minute).
        let step = if seen { 1000 } else { MINUTE };
        let to_next = left % step;
        Some(if to_next == 0 { left.min(step) } else { to_next }.max(1))
    }

    pub fn phase(&self) -> Option<Phase> {
        match self.state {
            State::Ready => None,
            State::Running { phase, .. } | State::Paused { phase, .. } => Some(phase),
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }
}

/// Time left as a clock counts it: "24:59", "1:05:00".
pub fn clock(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// "5 minutes" in words, in Arabic or English.
pub fn minutes(n: u32, arabic: bool) -> String {
    match (arabic, n) {
        (false, 1) => "1 minute".into(),
        (false, _) => format!("{n} minutes"),
        (true, 1) => "دقيقة".into(),
        (true, 2) => "دقيقتين".into(),
        (true, 3..=10) => format!("{n} دقائق"),
        (true, _) => format!("{n} دقيقة"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: u64 = 60_000;

    #[test]
    fn progress_follows_the_phase_and_holds_while_paused() {
        let mut p = Pomodoro::default();
        assert_eq!(p.progress(0), 0.0);
        p.click(0, 20);
        assert_eq!(p.progress(5 * M), 0.25);
        p.click(10 * M, 20);
        assert_eq!(p.progress(99 * M), 0.5);
        p.click(99 * M, 20);
        p.tick(109 * M, 5);
        assert!((p.progress(110 * M) - 0.2).abs() < 0.001);
    }

    #[test]
    fn click_starts_pauses_and_resumes() {
        let mut p = Pomodoro::default();
        assert_eq!(p.left_secs(0, 25), 25 * 60, "ready shows the focus length");
        p.click(1_000, 25);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 1_000 + 25 * M });
        p.click(1_000 + 10 * M, 25);
        assert_eq!(p.state, State::Paused { phase: Phase::Focus, left_ms: 15 * M });
        assert_eq!(p.next_wake_ms(5 * M, true), None, "paused: no wakes");
        // An hour later, resume: still 15 minutes to go.
        p.click(100 * M, 25);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 115 * M });
        assert_eq!(p.left_secs(100 * M, 25), 15 * 60);
    }

    #[test]
    fn focus_runs_into_the_break_then_waits() {
        let mut p = Pomodoro::default();
        p.click(0, 25);
        assert_eq!(p.tick(24 * M, 5), None);
        assert_eq!(p.tick(25 * M, 5), Some(Ended::Focus));
        assert_eq!(p.state, State::Running { phase: Phase::Break, ends_ms: 30 * M });
        assert_eq!(p.tick(29 * M, 5), None);
        assert_eq!(p.tick(30 * M + 500, 5), Some(Ended::Break));
        assert_eq!(p.state, State::Ready);
        assert_eq!(p.tick(31 * M, 5), None);
    }

    #[test]
    fn a_late_wake_does_not_stretch_the_break() {
        let mut p = Pomodoro::default();
        p.click(0, 25);
        // Woken 3 minutes late (sleep): the break has 2 minutes left, not 5.
        assert_eq!(p.tick(28 * M, 5), Some(Ended::Focus));
        assert_eq!(p.left_secs(28 * M, 25), 2 * 60);
        // Asleep through the whole break: one notice for both, and ready.
        let mut p = Pomodoro::default();
        p.click(0, 25);
        assert_eq!(p.tick(8 * 60 * M, 5), Some(Ended::FocusAndBreak));
        assert_eq!((p.state, p.last), (State::Ready, Last::Finished));
        assert_eq!(p.tick(8 * 60 * M + 1, 5), None, "told once");
    }

    #[test]
    fn sleep_in_the_middle_or_while_paused() {
        // Asleep for ten minutes of a focus that is still going: it goes on by the clock.
        let mut p = Pomodoro::default();
        p.click(0, 25);
        assert_eq!(p.tick(15 * M, 5), None);
        assert_eq!(p.left_secs(15 * M, 25), 10 * 60);
        assert_eq!(p.next_wake_ms(15 * M, true), Some(1000), "and wakes for its next second");
        // Paused before a night's sleep: nothing was lost and nothing ended.
        p.click(15 * M, 25);
        assert_eq!(p.tick(9 * 60 * M, 5), None);
        p.click(9 * 60 * M, 25);
        assert_eq!(p.left_secs(9 * 60 * M, 25), 10 * 60);
        // Asleep during the break.
        let mut p = Pomodoro::default();
        p.click(0, 25);
        p.tick(25 * M, 5);
        assert_eq!(p.tick(9 * 60 * M, 5), Some(Ended::Break));
        assert_eq!(p.last, Last::Finished);
    }

    #[test]
    fn a_round_counts_only_when_its_focus_ran_to_the_end() {
        let mut p = Pomodoro::default();
        p.stop();
        assert_eq!(p.last, Last::Nothing, "stop with nothing running says nothing");
        p.click(0, 25);
        p.stop();
        assert_eq!((p.state, p.last), (State::Ready, Last::Stopped));
        // A new start clears it.
        p.click(0, 25);
        assert_eq!(p.last, Last::Nothing);
        // Stopped while paused, a second before the end: still not finished.
        p.click(25 * M - 1000, 25);
        p.stop();
        assert_eq!(p.last, Last::Stopped);
        // Stopped in the break: the focus was done.
        p.click(0, 25);
        p.tick(25 * M, 5);
        p.stop();
        assert_eq!(p.last, Last::Finished);
        // Its focus skipped, its break taken to the end: not finished.
        p.click(0, 25);
        p.skip(10 * M, 25, 5);
        assert_eq!(p.state, State::Running { phase: Phase::Break, ends_ms: 15 * M });
        assert_eq!(p.tick(15 * M, 5), Some(Ended::Break));
        assert_eq!(p.last, Last::Nothing);
        // Skipped and then stopped in the break.
        p.click(0, 25);
        p.skip(10 * M, 25, 5);
        p.stop();
        assert_eq!(p.last, Last::Stopped);
    }

    #[test]
    fn skip_and_restart() {
        let mut p = Pomodoro::default();
        p.click(0, 25);
        p.tick(25 * M, 5);
        p.skip(26 * M, 25, 5);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 51 * M }, "the break skipped: the next focus");
        p.click(30 * M, 25);
        p.restart(40 * M, 25, 5);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 65 * M }, "from the start, and running");
        p.tick(65 * M, 5);
        p.restart(68 * M, 25, 5);
        assert_eq!(p.state, State::Running { phase: Phase::Break, ends_ms: 73 * M });
        p.tick(73 * M, 5);
        assert_eq!(p.last, Last::Finished, "a restarted break leaves the focus done");
    }

    #[test]
    fn minutes_added_and_taken_from_what_runs() {
        let mut p = Pomodoro::default();
        p.add(0, 5);
        assert_eq!(p.state, State::Ready, "nothing to add to");
        p.click(0, 25);
        p.add(10 * M, 5);
        assert_eq!(p.left_secs(10 * M, 25), 20 * 60);
        assert!((p.progress(10 * M) - 10.0 / 30.0).abs() < 0.001, "ten of what is now thirty");
        p.add(10 * M, -5);
        p.add(10 * M, -5);
        assert_eq!(p.left_secs(10 * M, 25), 10 * 60);
        assert_eq!(p.progress(10 * M), 0.5);
        // Never below a minute, and never ended by taking minutes.
        p.add(10 * M, -30);
        assert_eq!(p.left_secs(10 * M, 25), 60);
        p.add(10 * M + 30_000, -5);
        assert_eq!(p.left_secs(10 * M + 30_000, 25), 30, "in the last minute it stays as it is");
        // While paused.
        p.click(10 * M + 30_000, 25);
        p.add(99 * M, 5);
        assert_eq!(p.state, State::Paused { phase: Phase::Focus, left_ms: 5 * M + 30_000 });
        // As long as a focus may be, no longer.
        for _ in 0..50 {
            p.add(99 * M, 5);
        }
        assert_eq!(p.left_secs(99 * M, 25), MAX_FOCUS_MIN * 60);
        // In a break too.
        let mut p = Pomodoro::default();
        p.click(0, 25);
        p.tick(25 * M, 5);
        p.add(26 * M, 5);
        assert_eq!(p.tick(30 * M, 5), None);
        assert_eq!(p.tick(35 * M, 5), Some(Ended::Break));
    }

    #[test]
    fn a_length_changed_while_it_runs() {
        let mut p = Pomodoro::default();
        p.click(0, 25);
        // 25 becomes 50 in Settings: this focus keeps its end and its progress, the next has 50.
        assert_eq!(p.left_secs(5 * M, 50), 20 * 60);
        assert!((p.progress(5 * M) - 0.2).abs() < 0.001);
        // The break ahead takes its new length.
        assert_eq!(p.tick(25 * M, 10), Some(Ended::Focus));
        assert_eq!(p.left_secs(25 * M, 50), 10 * 60);
        // Changed again during the break: this one keeps its end.
        assert_eq!(p.tick(34 * M, 1), None);
        assert_eq!(p.tick(35 * M, 1), Some(Ended::Break));
        assert_eq!(p.left_secs(35 * M, 50), 50 * 60, "waiting shows the new focus length");
        p.click(40 * M, 50);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 90 * M });
    }

    #[test]
    fn a_few_more_minutes_after_the_focus() {
        let mut p = Pomodoro::default();
        p.more_focus(0, 5);
        assert_eq!(p.state, State::Ready);
        p.click(0, 25);
        p.tick(25 * M, 5);
        p.more_focus(26 * M, 5);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 31 * M });
        let mut q = p.clone();
        q.stop();
        assert_eq!(q.last, Last::Finished, "the round was finished before the extra minutes");
        assert_eq!(p.tick(31 * M, 5), Some(Ended::Focus));
        assert_eq!(p.left_secs(31 * M, 25), 5 * 60, "a full break after them");
    }

    #[test]
    fn the_round_as_a_line() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001;
        let mut p = Pomodoro::default();
        assert!(near(p.round(0, 20, 5), (0.8, 0.0)));
        p.click(0, 20);
        assert!(near(p.round(10 * M, 20, 5), (0.8, 0.4)));
        p.tick(20 * M, 5);
        assert!(near(p.round(20 * M, 20, 5), (0.8, 0.8)));
        assert!(near(p.round(25 * M, 20, 5), (0.8, 1.0)));
    }

    #[test]
    fn wakes_once_a_second_in_sight_and_once_a_minute_out_of_it() {
        let mut p = Pomodoro::default();
        assert_eq!(p.next_wake_ms(0, true), None, "waiting: no wakes");
        p.click(0, 25);
        assert_eq!(p.next_wake_ms(0, true), Some(1000));
        assert_eq!(p.next_wake_ms(20_300, true), Some(700), "back on the second after a late wake");
        assert_eq!(p.next_wake_ms(25 * M - 300, true), Some(300), "the end isn't missed");
        assert_eq!(p.next_wake_ms(0, false), Some(M));
        assert_eq!(p.next_wake_ms(20_000, false), Some(40_000));
        assert_eq!(p.next_wake_ms(25 * M - 10_000, false), Some(10_000), "last 10 s: wake at the end");
        assert_eq!(p.next_wake_ms(25 * M + 5, true), Some(1), "overdue: wake at once");
        p.stop();
        assert_eq!(p.next_wake_ms(0, true), None);
        assert_eq!(p.phase(), None);
    }

    #[test]
    fn the_time_left_as_a_clock() {
        assert_eq!([0, 7, 60, 1499, 1500, 3600, 10_800 - 1].map(clock).join(" "), "0:00 0:07 1:00 24:59 25:00 1:00:00 2:59:59");
    }

    #[test]
    fn minutes_in_words() {
        let m = |ar| [1, 2, 5, 10, 25].map(|n| minutes(n, ar)).join(", ");
        assert_eq!(m(false), "1 minute, 2 minutes, 5 minutes, 10 minutes, 25 minutes");
        assert_eq!(m(true), "دقيقة, دقيقتين, 5 دقائق, 10 دقائق, 25 دقيقة");
    }

    #[test]
    fn zero_minutes_counts_as_one() {
        let mut p = Pomodoro::default();
        p.click(0, 0);
        assert_eq!(p.left_secs(0, 0), 60);
    }
}
