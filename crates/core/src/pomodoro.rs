//! Pomodoro timer: focus, then a break, shown on the taskbar strip.
//!
//! A click starts a focus, pauses it and resumes it. When a focus ends the break starts by
//! itself; when the break ends the timer waits for the next click (the user decides when to
//! focus again). The readout shows whole minutes, so a running timer wakes once a minute at
//! most, never every second.

/// What the timer is counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Waiting for a click to start a focus.
    Ready,
    /// Counting down; ends at `ends_ms` (milliseconds on the caller's clock).
    Running { phase: Phase, ends_ms: u64 },
    /// Paused with `left_ms` to go.
    Paused { phase: Phase, left_ms: u64 },
}

/// A phase that just ended (for the notification).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Focus over; the break has started.
    Focus,
    /// Break over; ready for the next focus.
    Break,
}

pub const DEFAULT_FOCUS_MIN: u32 = 25;
pub const DEFAULT_BREAK_MIN: u32 = 5;
pub const MAX_FOCUS_MIN: u32 = 180;
pub const MAX_BREAK_MIN: u32 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pomodoro {
    pub state: State,
}

impl Default for Pomodoro {
    fn default() -> Self {
        Self { state: State::Ready }
    }
}

fn mins_ms(m: u32) -> u64 {
    m.max(1) as u64 * 60_000
}

impl Pomodoro {
    /// Start, pause or resume.
    pub fn click(&mut self, now_ms: u64, focus_min: u32) {
        self.state = match self.state {
            State::Ready => State::Running { phase: Phase::Focus, ends_ms: now_ms + mins_ms(focus_min) },
            State::Running { phase, ends_ms } => State::Paused { phase, left_ms: ends_ms.saturating_sub(now_ms) },
            State::Paused { phase, left_ms } => State::Running { phase, ends_ms: now_ms + left_ms },
        };
    }

    /// Back to Ready, whatever it was doing.
    pub fn stop(&mut self) {
        self.state = State::Ready;
    }

    /// Moves on when the running phase is over. Call it when the wake from `next_wake_ms` comes
    /// (and after the PC wakes from sleep: a long sleep may have passed both phases, but only
    /// one notification is given, for the phase that was running).
    pub fn tick(&mut self, now_ms: u64, break_min: u32) -> Option<Ended> {
        let State::Running { phase, ends_ms } = self.state else { return None };
        if now_ms < ends_ms {
            return None;
        }
        match phase {
            Phase::Focus => {
                // The break counts from when the focus ended, so a late wake doesn't stretch it.
                let ends_ms = ends_ms + mins_ms(break_min);
                self.state = if now_ms < ends_ms { State::Running { phase: Phase::Break, ends_ms } } else { State::Ready };
                Some(Ended::Focus)
            }
            Phase::Break => {
                self.state = State::Ready;
                Some(Ended::Break)
            }
        }
    }

    /// Seconds left in the current phase (the full focus length while Ready).
    pub fn left_secs(&self, now_ms: u64, focus_min: u32) -> u32 {
        let ms = match self.state {
            State::Ready => mins_ms(focus_min),
            State::Running { ends_ms, .. } => ends_ms.saturating_sub(now_ms),
            State::Paused { left_ms, .. } => left_ms,
        };
        ms.div_ceil(1000) as u32
    }

    /// How much of the current phase has gone, 0 to 1 (0 while Ready).
    pub fn progress(&self, now_ms: u64, focus_min: u32, break_min: u32) -> f32 {
        let (phase, left) = match self.state {
            State::Ready => return 0.0,
            State::Running { phase, ends_ms } => (phase, ends_ms.saturating_sub(now_ms)),
            State::Paused { phase, left_ms } => (phase, left_ms),
        };
        let all = mins_ms(if phase == Phase::Focus { focus_min } else { break_min });
        (1.0 - left as f32 / all as f32).clamp(0.0, 1.0)
    }

    /// Milliseconds until the readout (whole minutes, rounded up) changes or the phase ends;
    /// None while nothing counts down.
    pub fn next_wake_ms(&self, now_ms: u64) -> Option<u64> {
        let State::Running { ends_ms, .. } = self.state else { return None };
        let left = ends_ms.saturating_sub(now_ms);
        // The shown minute changes when `left` crosses a whole minute.
        let to_minute = left % 60_000;
        Some(if to_minute == 0 { left.min(60_000) } else { to_minute }.max(1))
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

#[cfg(test)]
mod tests {
    use super::*;

    const M: u64 = 60_000;

    #[test]
    fn progress_follows_the_phase_and_holds_while_paused() {
        let mut p = Pomodoro::default();
        assert_eq!(p.progress(0, 20, 5), 0.0);
        p.click(0, 20);
        assert_eq!(p.progress(5 * 60_000, 20, 5), 0.25);
        p.click(10 * 60_000, 20);
        assert_eq!(p.progress(99 * 60_000, 20, 5), 0.5);
        p.click(99 * 60_000, 20);
        p.tick(109 * 60_000, 5);
        assert!((p.progress(110 * 60_000, 20, 5) - 0.2).abs() < 0.001);
        // A focus made shorter while it runs doesn't go below nothing.
        let mut p = Pomodoro::default();
        p.click(0, 30);
        assert_eq!(p.progress(0, 10, 5), 0.0);
    }

    #[test]
    fn click_starts_pauses_and_resumes() {
        let mut p = Pomodoro::default();
        assert_eq!(p.left_secs(0, 25), 25 * 60, "ready shows the focus length");
        p.click(1_000, 25);
        assert_eq!(p.state, State::Running { phase: Phase::Focus, ends_ms: 1_000 + 25 * M });
        p.click(1_000 + 10 * M, 25);
        assert_eq!(p.state, State::Paused { phase: Phase::Focus, left_ms: 15 * M });
        assert_eq!(p.next_wake_ms(5 * M), None, "paused: no wakes");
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
        // Asleep through the whole break: one notice, and ready.
        let mut p = Pomodoro::default();
        p.click(0, 25);
        assert_eq!(p.tick(40 * M, 5), Some(Ended::Focus));
        assert_eq!(p.state, State::Ready);
    }

    #[test]
    fn wakes_once_a_minute_at_most() {
        let mut p = Pomodoro::default();
        p.click(0, 25);
        assert_eq!(p.next_wake_ms(0), Some(M), "at a whole minute: a minute away");
        assert_eq!(p.next_wake_ms(20_000), Some(40_000), "24:40 left shows 25, changes to 24 in 40 s");
        assert_eq!(p.next_wake_ms(25 * M - 10_000), Some(10_000), "last 10 s: wake at the end");
        assert_eq!(p.next_wake_ms(25 * M + 5), Some(1), "overdue: wake at once");
        p.stop();
        assert_eq!(p.next_wake_ms(0), None);
        assert_eq!(p.phase(), None);
    }

    #[test]
    fn zero_minutes_counts_as_one() {
        let mut p = Pomodoro::default();
        p.click(0, 0);
        assert_eq!(p.left_secs(0, 0), 60);
    }
}
