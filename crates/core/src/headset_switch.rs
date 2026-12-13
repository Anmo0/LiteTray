//! Switch the sound when a headset turns on: watch one battery device, and pick one Sound Setup
//! when it shows up and another when it goes away. Pure state; the app reads the batteries and
//! applies the setups.

/// Missed checks before the headset counts as off: one failed read is often just a headset
/// that answered late.
pub const OFF_ROUNDS: u8 = 2;

/// How often the battery thread asks the watched headset alone (milliseconds), so turning it on
/// switches the sound within about 2 seconds and turning it off within about 3. One small HID
/// request each time.
pub const WATCH_TICK_MS: u64 = 2000;

/// Devices with no quick check (Logitech, Bluetooth, Xbox) are looked for this often (seconds)
/// while they're off, instead of at the next slow 2-minute round.
pub const WATCH_SECS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Switch {
    On,
    Off,
}

/// The watched headset's state between battery rounds.
#[derive(Default, Debug)]
pub struct Watch {
    on: Option<bool>,
    misses: u8,
}

impl Watch {
    /// One battery round: `seen` = the headset answered (a level, or connected). The first
    /// round only learns the state, so starting LiteTray never switches the sound by itself.
    pub fn step(&mut self, seen: bool) -> Option<Switch> {
        match (self.on, seen) {
            (None, s) => {
                self.on = Some(s);
                self.misses = 0;
                None
            }
            (Some(false), true) => {
                self.on = Some(true);
                self.misses = 0;
                Some(Switch::On)
            }
            (Some(true), false) => {
                self.misses += 1;
                if self.misses >= OFF_ROUNDS {
                    self.on = Some(false);
                    self.misses = 0;
                    Some(Switch::Off)
                } else {
                    None
                }
            }
            (Some(true), true) => {
                self.misses = 0;
                None
            }
            (Some(false), false) => None,
        }
    }

    /// Forget the state (another headset picked, or the feature turned off and on again).
    pub fn reset(&mut self) {
        *self = Watch::default();
    }

    /// True while the headset is known to be on.
    pub fn is_on(&self) -> bool {
        self.on == Some(true)
    }
}

/// Words that name every headset, so they say nothing about which output is this one.
const GENERIC: &[&str] = &["wireless", "headset", "headphones", "headphone", "speakers", "speaker", "gaming", "game", "chat", "usb", "audio", "bluetooth", "hands-free", "stereo", "dongle"];

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 3 && !GENERIC.contains(w) && !w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

/// First guess when the feature is turned on: the setup whose default output shares the most
/// words with the headset's name is the "on" setup; the first other setup is the "off" one.
/// `outputs` = each setup's default output name, in setup order.
pub fn guess_setups(device: &str, outputs: &[&str]) -> (Option<usize>, Option<usize>) {
    let on = best_match(device, outputs);
    let off = (0..outputs.len()).find(|&i| Some(i) != on);
    (on, off)
}

/// How many words (past the generic ones) `output` shares with the headset's name.
fn score(device: &str, output: &str) -> usize {
    let want = words(device);
    words(output).iter().filter(|w| want.contains(w)).count()
}

/// The output named most like the headset (the first on a tie), if any shares a word with it.
pub fn best_match(device: &str, outputs: &[&str]) -> Option<usize> {
    (0..outputs.len()).filter(|&i| score(device, outputs[i]) > 0).max_by_key(|&i| (score(device, outputs[i]), std::cmp::Reverse(i)))
}

/// Where SteelSeries Sonar's output goes when the headset turns on or off. With Sonar, Windows
/// plays to Sonar's own virtual devices and Sonar picks the real device, so switching the
/// Windows default alone never reaches the headset. `outputs` = Sonar's real outputs (names),
/// `current` = the one Sonar plays through now, `before` = the one it played through before the
/// headset turned on. On: the headset's output, unless Sonar is already there. Off: only while
/// Sonar still plays through the headset (otherwise it was moved by hand): back to `before`,
/// else the first output not named like the headset. None = leave Sonar as it is.
pub fn sonar_target(sw: Switch, device: &str, outputs: &[&str], current: Option<usize>, before: Option<usize>) -> Option<usize> {
    let headset = best_match(device, outputs)?;
    match sw {
        Switch::On => (current != Some(headset)).then_some(headset),
        Switch::Off => {
            if current != Some(headset) {
                return None;
            }
            // Speakers or the monitor, never another headset or dongle that may sit unworn
            // (owner, 2026-12-13: "when the headset turns off, switch to my monitor's output").
            // Back to where it played before, if that isn't worn. With nothing remembered, the
            // desk's speakers or monitor come before outputs that play in another room, like
            // "Speakers (Steam Streaming Speakers)" (owner, 2026-12-13: that one is the living
            // room TV, listed first by Sonar).
            let other = |i: usize| i != headset && score(device, outputs[i]) == 0;
            let speaker = |i: usize| other(i) && !is_headset_output(outputs[i]);
            let desk = |i: usize| speaker(i) && !is_elsewhere_output(outputs[i]);
            let at = |b: Option<usize>, ok: &dyn Fn(usize) -> bool| b.filter(|&b| b < outputs.len() && ok(b));
            let first = |ok: &dyn Fn(usize) -> bool| (0..outputs.len()).find(|&i| ok(i));
            at(before, &speaker).or_else(|| first(&desk)).or_else(|| first(&speaker)).or_else(|| at(before, &other)).or_else(|| first(&other))
        }
    }
}

/// Outputs that are worn: "Headphones (GAMING DONGLE)", "Headset Earphone (...)" and the like.
fn is_headset_output(name: &str) -> bool {
    let n = name.to_lowercase();
    ["headphone", "headset", "earphone", "hands-free", "dongle", "earbud", "buds"].iter().any(|w| n.contains(w))
}

/// Outputs that play somewhere other than the desk: Steam streaming to another screen, virtual
/// cables.
fn is_elsewhere_output(name: &str) -> bool {
    let n = name.to_lowercase();
    ["steam streaming", "virtual", "voicemeeter", "vb-audio", "cable", "broadcast", "remote audio"].iter().any(|w| n.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_round_only_learns() {
        let mut w = Watch::default();
        assert_eq!(w.step(true), None);
        assert!(w.is_on());
        let mut w = Watch::default();
        assert_eq!(w.step(false), None);
        assert!(!w.is_on());
    }

    #[test]
    fn turns_on_at_once_and_off_after_two_misses() {
        let mut w = Watch::default();
        w.step(false);
        assert_eq!(w.step(true), Some(Switch::On));
        assert_eq!(w.step(true), None);
        assert_eq!(w.step(false), None, "one missed read isn't off");
        assert_eq!(w.step(true), None, "it answered again");
        assert_eq!(w.step(false), None);
        assert_eq!(w.step(false), Some(Switch::Off));
        assert_eq!(w.step(false), None, "switches once");
        assert_eq!(w.step(true), Some(Switch::On));
    }

    #[test]
    fn reset_forgets() {
        let mut w = Watch::default();
        w.step(true);
        w.reset();
        assert_eq!(w.step(false), None, "learns again instead of switching off");
    }

    #[test]
    fn guesses_the_headset_setup() {
        let outputs = ["Speakers (Realtek(R) Audio)", "Headphones (Arctis Nova 7)", "Arctis Nova 7 Chat"];
        assert_eq!(guess_setups("Arctis Nova 7", &outputs), (Some(1), Some(0)));
        assert_eq!(guess_setups("WH-1000XM5", &["Speakers (Realtek)", "Headphones (WH-1000XM5)"]), (Some(1), Some(0)));
        // Only generic words in common: no guess for "on".
        assert_eq!(guess_setups("Wireless headset", &["Speakers", "Headphones (USB Audio)"]), (None, Some(0)));
        assert_eq!(guess_setups("Viper", &[]), (None, None));
    }

    // Sonar's real outputs on the owner's PC (2026-11-30).
    // (Sonar's API also lists Voicemeeter and digital outputs; LiteTray leaves those out.)
    const SONAR: [&str; 3] = ["Headphones (GAMING DONGLE)", "VG27AQ3A (NVIDIA High Definition Audio)", "Headphones (2- Arctis Nova 7)"];

    #[test]
    fn sonar_moves_to_the_headset_and_back() {
        // On: from the monitor to the Nova 7.
        assert_eq!(sonar_target(Switch::On, "Arctis Nova 7", &SONAR, Some(1), None), Some(2));
        assert_eq!(sonar_target(Switch::On, "Arctis Nova 7", &SONAR, Some(2), None), None, "already there");
        // Off: back where it was before.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &SONAR, Some(2), Some(1)), Some(1));
        // Off with nothing remembered (LiteTray started with the headset on): the monitor, not
        // the dongle headset listed first.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &SONAR, Some(2), None), Some(1));
        // Off when it was on the dongle headset before: still the monitor.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &SONAR, Some(2), Some(0)), Some(1));
        // Only headsets left: the other one rather than nothing.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &["Headphones (GAMING DONGLE)", "Headphones (Arctis Nova 7)"], Some(1), None), Some(0));
        // Off after Sonar was moved by hand: leave it.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &SONAR, Some(0), Some(1)), None);
        // No output named like the headset: nothing to do.
        assert_eq!(sonar_target(Switch::On, "Viper V3 Pro", &SONAR, Some(1), None), None);
        // The owner's Sonar also lists Steam's streaming speakers, first: off still goes to the monitor.
        let steam = ["Speakers (Steam Streaming Speakers)", "Headphones (GAMING DONGLE)", "VG27AQ3A (NVIDIA High Definition Audio)", "Headphones (2- Arctis Nova 7)"];
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &steam, Some(3), None), Some(2));
        // It played on the living room TV (Steam streaming) before: back there.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &steam, Some(3), Some(0)), Some(0));
        // Only the streaming output and the headset: the streaming one beats nothing.
        assert_eq!(sonar_target(Switch::Off, "Arctis Nova 7", &steam[..1].iter().chain(&steam[3..]).copied().collect::<Vec<_>>(), Some(1), None), Some(0));
        assert_eq!(sonar_target(Switch::On, "Arctis Nova 7", &[], None, None), None);
    }
}
