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

/// Where a popup of `size` opens for something on the taskbar whose middle is at `at`: beside the
/// taskbar, whichever edge it is on, as near to that point as the monitor allows. An auto-hide
/// taskbar counts with its full height (or width) here too. `gap` is kept to every side.
pub fn beside_taskbar(size: (i32, i32), at: (i32, i32), monitor: Rect, work: Rect, taskbar: Option<Rect>, gap: i32) -> (i32, i32) {
    let (w, h) = size;
    let (mut l, mut t, mut r, mut b) = work;
    let along = |v: i32, len: i32, from: i32, to: i32| (v - len / 2).min(to - gap - len).max(from + gap);
    let bar = taskbar.unwrap_or((monitor.0, monitor.3, monitor.2, monitor.3));
    let (bw, bh) = (bar.2 - bar.0, bar.3 - bar.1);
    if bw >= bh {
        // Along the bottom or the top.
        if (bar.1 + bar.3) / 2 >= (monitor.1 + monitor.3) / 2 {
            b = b.min(monitor.3 - bh);
            (along(at.0, w, l, r), (b - gap - h).max(t))
        } else {
            t = t.max(monitor.1 + bh);
            (along(at.0, w, l, r), t + gap)
        }
    } else if (bar.0 + bar.2) / 2 >= (monitor.0 + monitor.2) / 2 {
        r = r.min(monitor.2 - bw);
        ((r - gap - w).max(l), along(at.1, h, t, b))
    } else {
        l = l.max(monitor.0 + bw);
        (l + gap, along(at.1, h, t, b))
    }
}

/// The cells of `area` (cells of `cell` pixels, counted from the screen point `origin`) that lie
/// wholly on `monitor`, or None when there are none. A picture of the screen is taken one monitor
/// at a time: Windows' magnification.dll reads outside its memory, and ends the process, when a
/// part reaches over a monitor's edge.
pub fn cells_on(area: Rect, origin: (i32, i32), cell: i32, monitor: Rect) -> Option<Rect> {
    let up = |v: i32| (v + cell - 1).div_euclid(cell);
    let (l, t) = (area.0.max(up(monitor.0 - origin.0)), area.1.max(up(monitor.1 - origin.1)));
    let (r, b) = (area.2.min((monitor.2 - origin.0).div_euclid(cell)), area.3.min((monitor.3 - origin.1).div_euclid(cell)));
    (l < r && t < b).then_some((l, t, r, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_opens_beside_the_taskbar_on_any_edge() {
        let size = (340, 400);
        let place = |at, work, bar| beside_taskbar(size, at, MON, work, bar, 12);
        // Bottom: over the counter, and never off the left edge.
        let work = (0, 0, 2560, 1392);
        assert_eq!(place((900, 1416), work, Some((0, 1392, 2560, 1440))), (730, 980));
        assert_eq!(place((60, 1416), work, Some((0, 1392, 2560, 1440))), (12, 980));
        assert_eq!(place((2550, 1416), work, Some((0, 1392, 2560, 1440))).0, 2560 - 12 - 340);
        // Bottom, auto-hide: hidden or shown, the same place.
        assert_eq!(place((900, 1416), MON, Some((0, 1438, 2560, 1486))), (730, 980));
        assert_eq!(place((900, 1416), MON, Some((0, 1392, 2560, 1440))), (730, 980));
        // Top, shown and auto-hide.
        assert_eq!(place((900, 24), (0, 48, 2560, 1440), Some((0, 0, 2560, 48))), (730, 60));
        assert_eq!(place((900, 24), MON, Some((0, -46, 2560, 2))), (730, 60));
        // Left and right.
        assert_eq!(place((30, 700), (60, 0, 2560, 1440), Some((0, 0, 60, 1440))), (72, 500));
        assert_eq!(place((30, 700), MON, Some((-58, 0, 2, 1440))), (72, 500));
        assert_eq!(place((2530, 20), (0, 0, 2500, 1440), Some((2500, 0, 2560, 1440))), (2500 - 12 - 340, 12));
        // No taskbar found: above the bottom of the work area.
        assert_eq!(place((900, 1416), work, None), (730, 980));
        // A monitor to the left, with a popup taller than there is room for.
        let mon = (-1280, 200, 0, 500);
        assert_eq!(beside_taskbar(size, (-1200, 490), mon, (-1280, 200, 0, 460), Some((-1280, 460, 0, 500)), 12), (-1268, 200));
    }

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

    #[test]
    fn a_picture_stays_on_one_monitor() {
        // Settings maximized on the owner's main screen and a margin around it: the part
        // (-32, 0) to (2560, 1424), which crashed magnification.dll.
        let (origin, area) = ((-1920, 0), (472, 0, 1120, 356));
        let (main, side) = ((0, 0, 2560, 1440), (-1920, 200, 0, 1280));
        assert_eq!(cells_on(area, origin, 4, main), Some((480, 0, 1120, 356)));
        assert_eq!(cells_on(area, origin, 4, side), Some((472, 50, 480, 320)));
        assert_eq!(cells_on((500, 0, 600, 100), origin, 4, side), None, "nothing of it there");
        // A monitor that starts or ends inside a cell gives only its whole cells.
        assert_eq!(cells_on((0, 0, 100, 100), (0, 0), 4, (6, 3, 205, 203)), Some((2, 1, 51, 50)));
    }
}
