//! Sound Setups, the Output Cycle, and the plan for switching between setups.

/// An Output Device as LiteTray remembers it: the MMDevice endpoint ID, plus the
/// name so a missing device can still be shown (setups are never deleted for that).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRef {
    pub id: String,
    pub name: String,
}

/// What a Sound Setup does with App Pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinPolicy {
    /// Apps keep their own pins (Sonar's routing). Saved pins are restored on entry.
    Keep,
    /// Pin Release: every pin is saved and released so all apps follow the default.
    Release,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundSetup {
    pub name: String,
    pub default_output: DeviceRef,
    pub comms_output: DeviceRef,
    pub pins: PinPolicy,
}

/// The parts of Windows' state a Sound Setup controls (endpoint IDs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioState {
    pub default_output: String,
    pub comms_output: String,
}

/// Which default-device role to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultRole {
    /// eConsole and eMultimedia together (what Windows Settings sets as "default").
    Output,
    /// eCommunications.
    Communications,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Save every App Pin to disk, then release it (entering a Release setup).
    ReleasePins,
    SetDefault { role: DefaultRole, device_id: String },
    /// Put the saved App Pins back (entering a Keep setup after a release).
    RestorePins,
}

/// Index of the setup the current state matches, if any (first match wins).
pub fn matching_setup(setups: &[SoundSetup], state: &AudioState) -> Option<usize> {
    setups.iter().position(|s| s.default_output.id == state.default_output && s.comms_output.id == state.comms_output)
}

/// The setup the hotkey goes to next. `current` is the last applied setup, if known.
pub fn next_in_cycle(len: usize, current: Option<usize>) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        Some(i) if i < len => (i + 1) % len,
        _ => 0,
    })
}

/// Actions to go from the state now to `to`. `released` says whether a Pin Release is
/// active now (pins are saved and released).
pub fn plan_switch(to: &SoundSetup, state: &AudioState, released: bool) -> Vec<Action> {
    let mut actions = Vec::new();
    if to.pins == PinPolicy::Release && !released {
        actions.push(Action::ReleasePins);
    }
    if state.default_output != to.default_output.id {
        actions.push(Action::SetDefault { role: DefaultRole::Output, device_id: to.default_output.id.clone() });
    }
    if state.comms_output != to.comms_output.id {
        actions.push(Action::SetDefault { role: DefaultRole::Communications, device_id: to.comms_output.id.clone() });
    }
    if to.pins == PinPolicy::Keep && released {
        actions.push(Action::RestorePins);
    }
    actions
}

/// At startup, re-apply the last setup only if the current state differs from it.
pub fn startup_plan(last: Option<&SoundSetup>, state: &AudioState, released: bool) -> Vec<Action> {
    match last {
        Some(s) => plan_switch(s, state, released),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str) -> DeviceRef {
        DeviceRef { id: id.into(), name: format!("name-{id}") }
    }
    fn sonar() -> SoundSetup {
        SoundSetup { name: "Sonar".into(), default_output: dev("gaming"), comms_output: dev("chat"), pins: PinPolicy::Keep }
    }
    fn vm() -> SoundSetup {
        SoundSetup { name: "Voicemeeter".into(), default_output: dev("vaio"), comms_output: dev("vaio"), pins: PinPolicy::Release }
    }
    fn state(d: &str, c: &str) -> AudioState {
        AudioState { default_output: d.into(), comms_output: c.into() }
    }

    #[test]
    fn matches_setup_by_both_outputs() {
        let s = [sonar(), vm()];
        assert_eq!(matching_setup(&s, &state("gaming", "chat")), Some(0));
        assert_eq!(matching_setup(&s, &state("vaio", "vaio")), Some(1));
        assert_eq!(matching_setup(&s, &state("gaming", "vaio")), None);
    }

    #[test]
    fn cycle_wraps_and_starts_at_first_when_unknown() {
        assert_eq!(next_in_cycle(2, Some(0)), Some(1));
        assert_eq!(next_in_cycle(2, Some(1)), Some(0));
        assert_eq!(next_in_cycle(2, None), Some(0));
        assert_eq!(next_in_cycle(2, Some(5)), Some(0));
        assert_eq!(next_in_cycle(0, None), None);
        assert_eq!(next_in_cycle(1, Some(0)), Some(0));
    }

    #[test]
    fn sonar_to_voicemeeter_releases_pins_first_then_sets_both_defaults() {
        let plan = plan_switch(&vm(), &state("gaming", "chat"), false);
        assert_eq!(
            plan,
            vec![
                Action::ReleasePins,
                Action::SetDefault { role: DefaultRole::Output, device_id: "vaio".into() },
                Action::SetDefault { role: DefaultRole::Communications, device_id: "vaio".into() },
            ]
        );
    }

    #[test]
    fn voicemeeter_to_sonar_sets_defaults_then_restores_pins() {
        let plan = plan_switch(&sonar(), &state("vaio", "vaio"), true);
        assert_eq!(
            plan,
            vec![
                Action::SetDefault { role: DefaultRole::Output, device_id: "gaming".into() },
                Action::SetDefault { role: DefaultRole::Communications, device_id: "chat".into() },
                Action::RestorePins,
            ]
        );
    }

    #[test]
    fn no_double_release_and_no_restore_without_release() {
        assert_eq!(plan_switch(&vm(), &state("vaio", "vaio"), true), vec![]);
        assert_eq!(plan_switch(&sonar(), &state("gaming", "chat"), false), vec![]);
    }

    #[test]
    fn startup_reapplies_only_when_state_differs() {
        assert_eq!(startup_plan(Some(&sonar()), &state("gaming", "chat"), false), vec![]);
        assert_eq!(startup_plan(None, &state("x", "y"), false), vec![]);
        let plan = startup_plan(Some(&sonar()), &state("gaming", "vaio"), false);
        assert_eq!(plan, vec![Action::SetDefault { role: DefaultRole::Communications, device_id: "chat".into() }]);
    }

    #[test]
    fn interrupted_release_is_finished_at_startup() {
        // Last setup was Voicemeeter, but its defaults never got applied (crash mid-switch).
        let plan = startup_plan(Some(&vm()), &state("gaming", "chat"), true);
        assert_eq!(plan.first(), Some(&Action::SetDefault { role: DefaultRole::Output, device_id: "vaio".into() }));
        assert!(!plan.contains(&Action::ReleasePins));
    }
}
