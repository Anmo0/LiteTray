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

/// Whether a window with this `style` (GWL_STYLE) is a full-screen app, as games are: it has no
/// title bar and covers its whole monitor.
///
/// A maximised window is not one. Apps that draw their own title bar may drop Windows' (ChatGPT
/// does, only while maximised), and where the taskbar hides itself, or isn't on that monitor, a
/// maximised window covers all of it too. It still has the border to drag its size with, which
/// full-screen windows don't.
pub fn is_fullscreen(style: u32, window: Rect, monitor: Rect) -> bool {
    const CAPTION: u32 = 0x00C0_0000;
    const MAXIMIZED: u32 = 0x0100_0000;
    const SIZING_BORDER: u32 = 0x0004_0000;
    let maximized_app = style & MAXIMIZED != 0 && style & SIZING_BORDER != 0;
    style & CAPTION != CAPTION && !maximized_app && window.0 <= monitor.0 && window.1 <= monitor.1 && window.2 >= monitor.2 && window.3 >= monitor.3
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

/// Resolves a trustworthy anchor rect for a popup opened from the system tray (or Hidden Icons
/// overflow). On Arabic/RTL Windows 11, `Shell_NotifyIconGetRect` can return an unmirrored rect
/// on the opposite side of the screen (or an empty rect) for icons inside the XAML overflow.
/// When a mouse click position is available and `tray` disagrees with it, the real click position
/// wins; when opened without a mouse click, `notify` (`TrayNotifyWnd`) catches opposite-side rects.
pub fn tray_anchor(tray: Option<Rect>, click: Option<(i32, i32)>, monitor: Rect, notify: Option<Rect>) -> Rect {
    let valid = |r: Rect| r.2 > r.0 && r.3 > r.1 && r.2 >= monitor.0 - 64 && r.0 <= monitor.2 + 64 && r.3 >= monitor.1 - 64 && r.1 <= monitor.3 + 64;
    let tray = tray.filter(|&r| valid(r));
    if let Some((cx, cy)) = click {
        if let Some(r) = tray {
            // An icon or overflow chevron near the user's real click is trustworthy; an opposite-side
            // RTL overflow bug puts `r` hundreds/thousands of pixels away from `cx`.
            if cx >= r.0 - 160 && cx <= r.2 + 160 {
                return r;
            }
        }
        return (cx, cy, cx, cy);
    }
    if let Some(r) = tray {
        if let Some(n) = notify.filter(|&n| n.2 > n.0 && n.3 > n.1) {
            let mid = (monitor.0 + monitor.2) / 2;
            let tray_left = (r.0 + r.2) / 2 < mid;
            let notify_left = (n.0 + n.2) / 2 < mid;
            if tray_left != notify_left {
                return n;
            }
        }
        return r;
    }
    notify.filter(|&n| n.2 > n.0 && n.3 > n.1).unwrap_or((monitor.2, monitor.3, monitor.2, monitor.3))
}

/// Horizontal position of a popup anchored to a screen edge (the tray flyout or the battery card):
/// snaps cleanly to the right edge of `work` when the anchor sits in the right half (English tray,
/// Arabic strip) and to the left edge of `work` when the anchor sits in the left half (Arabic tray,
/// English strip), matching Windows 11's own Quick Settings flyout.
pub fn flyout_x(anchor: Rect, width: i32, work: Rect, gap: i32) -> i32 {
    let left_half = (anchor.0 + anchor.2) / 2 < (work.0 + work.2) / 2;
    if left_half {
        work.0 + gap
    } else {
        (work.2 - width - gap).max(work.0 + gap)
    }
}

/// The top left corner of a notice of this size on the screen with this work area, in one of
/// `custom::PLACES` (three at the top from left to right, three at the bottom).
pub fn notice(size: (i32, i32), work: Rect, place: u8, scale: f32) -> (i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let edge = px(24.0);
    let x = match place % 3 {
        0 => work.0 + edge,
        1 => work.0 + (work.2 - work.0 - size.0) / 2,
        _ => work.2 - size.0 - edge,
    };
    let y = match place {
        0..=2 => work.1 + edge,
        // In the middle it keeps clear of what apps have at their lower edge, as it always did.
        4 => work.3 - size.1 - px(96.0),
        _ => work.3 - size.1 - edge,
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_screen_is_a_game_and_not_a_maximised_app() {
        const SCREEN: Rect = (0, 0, 2560, 1440);
        // A game without a border (WS_POPUP), on the main and on a side screen.
        assert!(is_fullscreen(0x9400_0000, SCREEN, SCREEN));
        assert!(is_fullscreen(0x9400_0000, (-1920, 200, 0, 1280), (-1920, 200, 0, 1280)));
        // A game that is maximised as well, and a browser after F11: no sizing border either way.
        assert!(is_fullscreen(0x9500_0000, SCREEN, SCREEN));
        assert!(is_fullscreen(0x1603_0000, SCREEN, SCREEN));
        // ChatGPT as its window was measured: with a title bar, and maximised without one. The
        // taskbar hides itself, so maximised is the whole monitor.
        assert!(!is_fullscreen(0x14C7_0000, (308, 129, 1398, 902), SCREEN));
        assert!(!is_fullscreen(0x1507_0000, SCREEN, SCREEN));
        // Maximised with the frame past the edges, as most apps are.
        assert!(!is_fullscreen(0x15CF_0000, (-8, -8, 2568, 1448), SCREEN));
        // The taskbar is there, so not all of the monitor is covered.
        assert!(!is_fullscreen(0x9400_0000, (0, 0, 2560, 1392), SCREEN));
    }

    #[test]
    fn arabic_hidden_icon_bug_falls_back_to_click_side() {
        let work = (0, 0, 2560, 1392);
        // Arabic Windows 11: user clicked LiteTray inside Hidden Icons on the LEFT (x=180),
        // while Shell_NotifyIconGetRect returned an unmirrored rect on the RIGHT (2300..2332).
        let anchor = tray_anchor(Some((2300, 1392, 2332, 1440)), Some((180, 1340)), MON, Some((0, 1392, 320, 1440)));
        assert_eq!(anchor, (180, 1340, 180, 1340));
        assert_eq!(flyout_x(anchor, 400, work, 12), 12);
        // Arabic pinned icon reported accurately near the click: snaps flush to the left screen edge.
        let anchor = tray_anchor(Some((164, 1392, 196, 1440)), Some((180, 1416)), MON, Some((0, 1392, 320, 1440)));
        assert_eq!(anchor, (164, 1392, 196, 1440));
        assert_eq!(flyout_x(anchor, 400, work, 12), 12);
        // Arabic keyboard/programmatic open with wrong-side tray rect: corrected via TrayNotifyWnd.
        let anchor = tray_anchor(Some((2300, 1392, 2332, 1440)), None, MON, Some((0, 1392, 320, 1440)));
        assert_eq!(anchor, (0, 1392, 320, 1440));
        assert_eq!(flyout_x(anchor, 400, work, 12), 12);
        // English pinned icon on the right (even several icons left of the clock): snaps flush to the right screen edge.
        let anchor = tray_anchor(Some((2240, 1392, 2272, 1440)), Some((2256, 1416)), MON, Some((2210, 1392, 2560, 1440)));
        assert_eq!(anchor, (2240, 1392, 2272, 1440));
        assert_eq!(flyout_x(anchor, 400, work, 12), 2560 - 400 - 12);
        // Battery card on Arabic right-side strip aligns flush to the right edge.
        assert_eq!(flyout_x((2190, 1392, 2552, 1440), 340, work, 12), 2560 - 340 - 12);
        // Battery card on English left-side strip aligns flush to the left edge.
        assert_eq!(flyout_x((8, 1392, 375, 1440), 340, work, 12), 12);
    }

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

    #[test]
    fn a_notice_goes_where_it_is_wanted() {
        let work = (-1920, 0, 0, 1040);
        let at = |place| notice((400, 80), work, place, 1.0);
        assert_eq!([0, 1, 2].map(at), [(-1896, 24), (-1160, 24), (-424, 24)]);
        assert_eq!([3, 4, 5].map(at), [(-1896, 936), (-1160, 864), (-424, 936)]);
        assert_eq!(notice((800, 160), (0, 0, 3840, 2100), crate::custom::BOTTOM, 2.0), (1520, 1748));
    }
}
