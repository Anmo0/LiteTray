//! Keeper: the logic behind keeping TranslucentTB running and keeping Wallpaper Engine's
//! wallpaper as the Windows wallpaper (so the desktop isn't black when Wallpaper Engine is off).

/// Wallpaper Engine's current selection for `user`, as a stable fingerprint
/// ("Monitor0=path|Monitor1=path", sorted). Falls back to the first user that has one.
/// None when the config has no selection.
pub fn we_selection(config_json: &str, user: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(config_json).ok()?;
    let pick = |u: &serde_json::Value| -> Option<String> {
        let sel = u.get("general")?.get("wallpaperconfig")?.get("selectedwallpapers")?.as_object()?;
        let mut parts: Vec<String> = sel
            .iter()
            .filter_map(|(m, w)| Some(format!("{m}={}", w.get("file")?.as_str()?)))
            .collect();
        if parts.is_empty() {
            return None;
        }
        parts.sort();
        Some(parts.join("|"))
    };
    let obj = v.as_object()?;
    obj.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(user))
        .and_then(|(_, u)| pick(u))
        .or_else(|| obj.values().find_map(pick))
}

/// Limits restarts of a program that keeps dying: at most `MAX` restarts in `WINDOW_S` seconds,
/// then it gives up (and stays given up until `reset`).
#[derive(Default, Debug)]
pub struct RestartGuard {
    times: Vec<u64>,
    gave_up: bool,
}

impl RestartGuard {
    pub const MAX: usize = 3;
    pub const WINDOW_S: u64 = 180;

    /// Called when the program is found not running at `now_s` (seconds). True: restart it.
    /// False: too many restarts lately; `just_gave_up` tells the caller to notify once.
    pub fn attempt(&mut self, now_s: u64) -> bool {
        if self.gave_up {
            return false;
        }
        self.times.retain(|&t| now_s.saturating_sub(t) < Self::WINDOW_S);
        if self.times.len() >= Self::MAX {
            self.gave_up = true;
            return false;
        }
        self.times.push(now_s);
        true
    }

    pub fn gave_up(&self) -> bool {
        self.gave_up
    }

    /// Start over (Explorer restarted, or the program was seen running for a while).
    pub fn reset(&mut self) {
        self.times.clear();
        self.gave_up = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: &str = r#"{
        "?installdirectory": "E:/x",
        "Other": {"general": {"wallpaperconfig": {"selectedwallpapers": {"Monitor0": {"file": "D:/o/scene.pkg"}}}}},
        "TechTroniX": {"general": {"wallpaperconfig": {"layout": null, "selectedwallpapers": {
            "Monitor1": {"file": "E:/w/2/scene.pkg"},
            "Monitor0": {"file": "E:/w/1/scene.pkg"}
        }}}},
        "Empty": {"general": {"wallpaperconfig": {"selectedwallpapers": {}}}}
    }"#;

    #[test]
    fn selection_is_the_users_own_sorted_by_monitor() {
        assert_eq!(we_selection(CFG, "techtronix").as_deref(), Some("Monitor0=E:/w/1/scene.pkg|Monitor1=E:/w/2/scene.pkg"));
    }

    #[test]
    fn selection_falls_back_to_any_user_and_handles_junk() {
        assert_eq!(we_selection(CFG, "nobody").as_deref(), Some("Monitor0=D:/o/scene.pkg"));
        assert_eq!(we_selection(CFG, "Empty").as_deref(), Some("Monitor0=D:/o/scene.pkg"));
        assert_eq!(we_selection("not json", "x"), None);
        assert_eq!(we_selection("{}", "x"), None);
    }

    #[test]
    fn guard_allows_three_restarts_per_window_then_gives_up() {
        let mut g = RestartGuard::default();
        assert!(g.attempt(0));
        assert!(g.attempt(10));
        assert!(g.attempt(20));
        assert!(!g.attempt(30));
        assert!(g.gave_up());
        assert!(!g.attempt(1000), "stays given up");
        g.reset();
        assert!(g.attempt(1000));
    }

    #[test]
    fn guard_forgets_old_restarts() {
        let mut g = RestartGuard::default();
        assert!(g.attempt(0));
        assert!(g.attempt(100));
        assert!(g.attempt(200));
        assert!(g.attempt(300), "the one at 0 and 100 are older than the window");
        assert!(!g.gave_up());
    }
}
