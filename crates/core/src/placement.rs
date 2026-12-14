//! Where popups (the flyout, the battery card, the prayer card) may reach down to.

/// A rectangle in screen pixels: left, top, right, bottom.
pub type Rect = (i32, i32, i32, i32);

/// The lowest y a popup's bottom edge may use on a monitor.
///
/// Normally that is the work area's bottom, which already stops above the taskbar. An
/// auto-hide taskbar reserves no space, so the work area runs to the screen's bottom and a
/// popup placed there ends up under the taskbar when it slides in. So when this monitor's
/// taskbar sits on the bottom edge, the limit is also kept above its full height, whether it is
/// shown or hidden right now (hidden, Windows slides the same-sized window off the screen).
/// `taskbar` is this monitor's taskbar window, if found.
pub fn popup_bottom(work_bottom: i32, monitor: Rect, taskbar: Option<Rect>) -> i32 {
    let Some((l, t, r, b)) = taskbar else { return work_bottom };
    let (w, h) = (r - l, b - t);
    let middle = (monitor.1 + monitor.3) / 2;
    // A bottom taskbar is wider than tall and lies in the lower half (or below the screen
    // while hidden). Top, left and right taskbars don't touch where popups open.
    if h <= 0 || w <= h || t < middle {
        return work_bottom;
    }
    work_bottom.min(monitor.3 - h)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Rect = (0, 0, 2560, 1440);

    #[test]
    fn shown_taskbar_changes_nothing() {
        // The work area already stops at the taskbar's top.
        assert_eq!(popup_bottom(1392, MON, Some((0, 1392, 2560, 1440))), 1392);
    }

    #[test]
    fn auto_hide_hidden_keeps_above_its_height() {
        // Hidden: 2 px left on screen, the rest below it; the work area is the whole screen.
        assert_eq!(popup_bottom(1440, MON, Some((0, 1438, 2560, 1486))), 1392);
    }

    #[test]
    fn auto_hide_shown_keeps_above_it() {
        assert_eq!(popup_bottom(1440, MON, Some((0, 1392, 2560, 1440))), 1392);
    }

    #[test]
    fn no_taskbar_found_uses_work_area() {
        assert_eq!(popup_bottom(1440, MON, None), 1440);
    }

    #[test]
    fn top_and_side_taskbars_are_ignored() {
        assert_eq!(popup_bottom(1440, MON, Some((0, 0, 2560, 48))), 1440);
        assert_eq!(popup_bottom(1440, MON, Some((0, 0, 48, 1440))), 1440);
        assert_eq!(popup_bottom(1440, MON, Some((2512, 0, 2560, 1440))), 1440);
    }

    #[test]
    fn second_monitor_with_offset() {
        // A side screen at -1920,200 (1920x1080) with an auto-hidden 48 px taskbar.
        let mon = (-1920, 200, 0, 1280);
        assert_eq!(popup_bottom(1280, mon, Some((-1920, 1278, 0, 1326))), 1232);
    }
}
