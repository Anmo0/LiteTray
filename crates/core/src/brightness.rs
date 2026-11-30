//! Monitor Brightness calibration and Brightness Link.
//! The owner sees one "level" 0..=100 per monitor; calibration maps it onto the range
//! of the monitor's own DDC/CI value (VCP 0x10), so a weaker panel (the ZOWIE) can be
//! given a higher range and both look alike when linked.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calibration {
    /// Monitor value at level 0.
    pub min: u32,
    /// Monitor value at level 100.
    pub max: u32,
}

impl Default for Calibration {
    fn default() -> Self {
        Self { min: 0, max: 100 }
    }
}

impl Calibration {
    /// Monitor value for a level. Values are clamped to the monitor's `hw_max`.
    pub fn to_monitor(&self, level: u32, hw_max: u32) -> u32 {
        let level = level.min(100);
        let v = if self.max <= self.min { self.min } else { self.min + ((self.max - self.min) * level + 50) / 100 };
        v.min(hw_max)
    }

    /// Level shown for a value read from the monitor (nearest level).
    pub fn to_level(&self, value: u32) -> u32 {
        if self.max <= self.min {
            return 0;
        }
        let span = self.max - self.min;
        let v = value.clamp(self.min, self.max) - self.min;
        (v * 100 + span / 2) / span
    }
}

/// A level moved by a hotkey step (±10), kept in 0..=100.
pub fn step(level: u32, delta: i32) -> u32 {
    (level as i64 + delta as i64).clamp(0, 100) as u32
}

/// Brightness Link: one level applied to every monitor through its own calibration.
pub fn linked(level: u32, monitors: &[(Calibration, u32)]) -> Vec<u32> {
    monitors.iter().map(|(c, hw_max)| c.to_monitor(level, *hw_max)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_calibration_is_identity() {
        let c = Calibration::default();
        for v in [0, 1, 50, 99, 100] {
            assert_eq!(c.to_monitor(v, 100), v);
            assert_eq!(c.to_level(v), v);
        }
    }

    #[test]
    fn calibrated_range_maps_ends_and_middle() {
        let c = Calibration { min: 20, max: 100 };
        assert_eq!(c.to_monitor(0, 100), 20);
        assert_eq!(c.to_monitor(100, 100), 100);
        assert_eq!(c.to_monitor(50, 100), 60);
        assert_eq!(c.to_level(60), 50);
        assert_eq!(c.to_level(10), 0, "below min reads as 0");
    }

    #[test]
    fn inverted_or_out_of_range_values_are_clamped() {
        let c = Calibration { min: 30, max: 150 };
        assert_eq!(c.to_monitor(100, 100), 100, "never above the monitor's max");
        assert_eq!(c.to_monitor(250, 100), 100);
        let flat = Calibration { min: 40, max: 40 };
        assert_eq!(flat.to_monitor(70, 100), 40);
        assert_eq!(flat.to_level(40), 0);
    }

    #[test]
    fn value_read_from_monitor_round_trips() {
        // Levels → values is many-to-one when the range is under 100, so the UI keeps
        // the level; what must hold is that a value read back maps to itself.
        let c = Calibration { min: 15, max: 85 };
        for value in 15..=85 {
            assert_eq!(c.to_monitor(c.to_level(value), 100), value, "value {value}");
        }
    }

    #[test]
    fn hotkey_step_clamps() {
        assert_eq!(step(50, 10), 60);
        assert_eq!(step(95, 10), 100);
        assert_eq!(step(5, -10), 0);
        assert_eq!(step(100, 10), 100);
    }

    #[test]
    fn link_uses_each_calibration() {
        let zowie = Calibration { min: 30, max: 100 };
        let asus = Calibration::default();
        assert_eq!(linked(50, &[(zowie, 100), (asus, 100)]), vec![65, 50]);
    }
}
