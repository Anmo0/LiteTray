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

/// Where a popup may really go when it is about to move or change its size: never past an edge of
/// `work` (its bottom as from `popup_bottom`), so never behind the taskbar. `was` is where it
/// stands, `to` what is asked for: x, y, width, height. One that only changes its size keeps the
/// edge it hangs on: in the lower half its bottom, so it grows upwards.
pub fn keep_in(was: Rect, to: (i32, i32, i32, i32), moved: bool, work: Rect, gap: i32) -> (i32, i32) {
    let (x, mut y, w, h) = to;
    if !moved && (was.1 + was.3) / 2 > (work.1 + work.3) / 2 {
        y = was.3 - h;
    }
    (x.min(work.2 - gap - w).max(work.0), y.min(work.3 - gap - h).max(work.1))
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

    #[test]
    fn a_popup_that_grows_never_goes_behind_the_taskbar() {
        let work = (0, 0, 2560, 1392);
        // The owner's battery card (2026-12-27): the mouse's settings came back while it was open,
        // and it reached down to 1547 on a screen of 1440.
        let was = (12, 1174, 352, 1380);
        assert_eq!(keep_in(was, (12, 1174, 340, 373), false, work, 12), (12, 1007));
        // And back, without leaving a gap under it.
        assert_eq!(keep_in((12, 1007, 352, 1380), (12, 1007, 340, 206), false, work, 12), (12, 1174));
        // Moved there by a size that was out of date.
        assert_eq!(keep_in(was, (12, 1174, 340, 373), true, work, 12), (12, 1007));
        // A place that is fine stays, also for one that hangs from a taskbar at the top.
        assert_eq!(keep_in(was, (400, 300, 340, 373), true, work, 12), (400, 300));
        assert_eq!(keep_in((400, 60, 740, 260), (400, 60, 340, 373), false, (0, 48, 2560, 1440), 12), (400, 60));
        // Right edge; taller than the screen: its top shows.
        assert_eq!(keep_in(was, (2400, 900, 340, 373), true, work, 12), (2208, 900));
        assert_eq!(keep_in(was, (12, 1174, 340, 1500), false, work, 12), (12, 0));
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
}
