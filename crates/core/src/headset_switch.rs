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
    let want = words(device);
    let score = |o: &str| words(o).iter().filter(|w| want.contains(w)).count();
    let on = (0..outputs.len()).filter(|&i| score(outputs[i]) > 0).max_by_key(|&i| (score(outputs[i]), std::cmp::Reverse(i)));
    let off = (0..outputs.len()).find(|&i| Some(i) != on);
    (on, off)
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
}
