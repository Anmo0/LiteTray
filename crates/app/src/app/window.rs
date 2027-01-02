//! Popup windows and the hidden message window that receives tray, hotkey and system messages.

use crate::*;
use std::sync::atomic::Ordering::Relaxed;

pub(crate) const POPUP_FLYOUT: usize = 1;
pub(crate) const POPUP_CARD: usize = 2;
pub(crate) const POPUP_PRAYER: usize = 3;
pub(crate) const POPUP_POMODORO: usize = 4;
/// How many of the next windows are popups. Slint creates a window on the event loop's next round
/// after its component is made (`is_popup` takes one off then).
static POPUPS_DUE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn next_is_popup() {
    POPUPS_DUE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Is the window being created now a popup?
pub(crate) fn is_popup() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    POPUPS_DUE.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)).is_ok()
}

/// A card window as a popup: no taskbar button, hides when it loses focus, rounded corners.
pub(crate) fn popup_setup(win: &slint::Window, which: usize) -> Option<HWND> {
    let wh = win.window_handle();
    let h = wh.window_handle().ok()?;
    let RawWindowHandle::Win32(w) = h.as_raw() else { return None };
    let hwnd = HWND(w.hwnd.get() as _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
        let _ = SetWindowSubclass(hwnd, Some(popup_subclass), which, which);
        let round: i32 = 2; // DWMWCP_ROUND
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd, windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _, 4);
    }
    Some(hwnd)
}

/// Every popup, whatever makes it grow or move: Windows asks before it does, and the place is put
/// right then, so not one frame of it lies behind the taskbar. (Placing a popup again after it grew
/// went wrong more than once: its new size comes later than one thinks.)
unsafe fn keep_above_taskbar(hwnd: HWND, p: &mut WINDOWPOS) {
    let (moved, sized) = (!p.flags.contains(SWP_NOMOVE), !p.flags.contains(SWP_NOSIZE));
    let mut was = RECT::default();
    if !(moved || sized) || GetWindowRect(hwnd, &mut was).is_err() {
        return;
    }
    let (x, y) = if moved { (p.x, p.y) } else { (was.left, was.top) };
    let (mut w, mut h) = if sized { (p.cx, p.cy) } else { (was.right - was.left, was.bottom - was.top) };
    // Popups wait off the screen until they are ready.
    if x <= -30000 || w <= 0 || h <= 0 {
        return;
    }
    // Moved to a monitor with another scale it gets that one's size right after.
    if moved && !sized {
        let there = monitor_info(MonitorFromRect(&RECT { left: x, top: y, right: x + w, bottom: y + h }, MONITOR_DEFAULTTONEAREST)).2 as i32;
        let here = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(1) as i32;
        (w, h) = (w * there / here, h * there / here);
    }
    let work = popup_work(&if moved { RECT { left: x, top: y, right: x + w, bottom: y + h } } else { was });
    let (nx, ny) = litetray_core::placement::keep_in((was.left, was.top, was.right, was.bottom), (x, y, w, h), moved, (work.left, work.top, work.right, work.bottom), 12);
    if (nx, ny) != (x, y) {
        (p.x, p.y) = (nx, ny);
        p.flags &= !SWP_NOMOVE;
    }
}

/// The flyout and the battery card hide when they lose focus, like Windows' own flyouts.
pub(crate) unsafe extern "system" fn popup_subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, which: usize) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGING && lp.0 != 0 {
        let r = DefSubclassProc(hwnd, msg, wp, lp);
        keep_above_taskbar(hwnd, &mut *(lp.0 as *mut WINDOWPOS));
        return r;
    }
    if msg == WM_WINDOWPOSCHANGED && (which == POPUP_CARD || which == POPUP_FLYOUT) {
        with_app(move |a| if which == POPUP_CARD { a.lay_card() } else { a.lay_menu() });
    }
    // LITETRAY_KEEP_FLYOUT keeps them open for screenshots during testing.
    if msg == WM_ACTIVATE && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE && std::env::var_os("LITETRAY_KEEP_FLYOUT").is_none() {
        post(move |a| {
            if which == POPUP_PRAYER {
                a.prayer_hidden_at = Instant::now();
                let _ = a.prayer_card.hide();
                a.rest();
            } else if which == POPUP_CARD {
                a.hide_card();
            } else if which == POPUP_POMODORO {
                a.pomodoro_hidden_at = Instant::now();
                a.hide_pomodoro_panel();
            } else {
                a.hide_menu();
            }
        });
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Foreground window changed: release or restore the layout fix hotkeys for full-screen games.
pub(crate) unsafe extern "system" fn on_foreground(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    with_app(|a| a.on_foreground_change());
}

/// How long the mouse has to rest on the tray icon before the menu is made ready.
const HOVER_MS: u32 = 60;
static HOVERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The hidden window beside the windows: Windows doesn't tell hidden windows that have an owner
/// when it turns light or dark, so the popups would keep the old theme.
pub(crate) unsafe extern "system" fn beside_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_SETTINGCHANGE && lp.0 != 0 && PCWSTR(lp.0 as _).as_wide() == w!("ImmersiveColorSet").as_wide() {
        post(|a| a.recheck_transparency());
        // Telling one of them is enough for all.
        let popup = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().and_then(|a| a.flyout_hwnd.or(a.card_hwnd).or(a.prayer_hwnd).or(a.pomodoro_hwnd))));
        if let Some(h) = popup {
            SendMessageW(h, msg, Some(wp), Some(lp));
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

pub(crate) unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    #[allow(static_mut_refs)]
    if msg == TASKBAR_CREATED && msg != 0 {
        with_app(|a| {
            a.tray.mark_lost();
            a.tray_icon_key = None;
            a.refresh_tray();
            a.refresh_battery_icons();
            if let Some(tx) = &a.keeper_tx {
                let _ = tx.send(keeper::Cmd::ExplorerRestarted);
            }
            a.recheck_strip();
        });
        return LRESULT(0);
    }
    match msg {
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                WM_MOUSEMOVE => {
                    if !HOVERS.swap(true, Relaxed) {
                        SetTimer(Some(hwnd), TIMER_HOVER, HOVER_MS, None);
                    }
                }
                // NOTIFYICON_VERSION_4: NIN_SELECT (mouse click) and NIN_KEYSELECT (keyboard).
                0x400 => {
                    let mut p = POINT::default();
                    let click = GetCursorPos(&mut p).is_ok().then_some(p);
                    with_app(move |a| a.toggle_flyout(click));
                }
                0x401 => with_app(|a| a.toggle_flyout(None)),
                WM_CONTEXTMENU => with_app(|a| a.context_menu()),
                _ => {}
            }
            LRESULT(0)
        }
        WM_SHOW_FLYOUT => {
            with_app(|a| a.toggle_flyout(None));
            LRESULT(0)
        }
        // The mouse came onto a group of the strip.
        WM_STRIP_CLICK if lp.0 & taskbar::HOVER != 0 => {
            let strip = wp.0 as isize;
            match lp.0 as u8 {
                taskbar::GROUP_PRAYER => with_app(move |a| a.expect(Open::Prayer(strip, 0))),
                taskbar::GROUP_POMODORO => {}
                _ => with_app(move |a| a.expect(Open::Card(strip))),
            }
            LRESULT(0)
        }
        WM_STRIP_CLICK => {
            let strip = HWND(wp.0 as _);
            let right = lp.0 & taskbar::RIGHT_CLICK != 0;
            let x = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            if lp.0 as u8 == taskbar::GROUP_PRAYER {
                with_app(move |a| a.toggle_prayer(strip, x));
            } else if lp.0 as u8 == taskbar::GROUP_POMODORO {
                let held = lp.0 & taskbar::LONG_PRESS != 0;
                with_app(move |a| if held { a.toggle_pomodoro_panel(Some((strip, x))) } else { a.pomodoro_do(if right { Do::Stop } else { Do::Click }) });
            } else {
                with_app(move |a| a.toggle_card(strip));
            }
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            with_app(|a| a.fix_tx.send(layout_fix::Cmd::Copied));
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wp.0 as i32 {
                HK_CYCLE => with_app(|a| a.cycle()),
                HK_BRIGHT_UP => with_app(|a| a.bright_step(a.settings.bright_step as i32)),
                HK_BRIGHT_DOWN => with_app(|a| a.bright_step(-(a.settings.bright_step as i32))),
                HK_MIC => with_app(|a| a.toggle_mic()),
                HK_MUTE => with_app(|a| a.toggle_master_mute(true)),
                id @ 10..=12 => with_app(move |a| {
                    let mode = [layout_fix::Mode::Smart, layout_fix::Mode::ToArabic, layout_fix::Mode::ToEnglish][(id - 10) as usize];
                    a.fix_tx.send(layout_fix::Cmd::Fix(mode));
                }),
                13 => with_app(|a| {
                    a.fix_tx.send(layout_fix::Cmd::Undo);
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
            // Debounced: monitors appear and vanish in bursts.
            SetTimer(Some(hwnd), TIMER_DISPLAY, 1500, None);
            if msg == WM_DEVICECHANGE {
                with_app(|a| a.sonar_stirs());
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => {
            // The taskbar moved, resized or changed height: put the strips back in place.
            with_app(|a| a.recheck_strip());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // Windows turned light or dark: the strips change their ink.
        WM_SETTINGCHANGE if lp.0 != 0 && PCWSTR(lp.0 as _).as_wide() == w!("ImmersiveColorSet").as_wide() => {
            with_app(|a| a.recheck_strip());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // The clock or the time zone was set: the minute's wake may be up to a minute off now.
        WM_TIMECHANGE => {
            with_app(|a| a.tick_prayer());
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                // Monitors ignore DDC/CI for a few seconds after wake (R14).
                SetTimer(Some(hwnd), TIMER_RESUME, 4000, None);
            }
            LRESULT(1)
        }
        WM_TIMER => {
            let _ = KillTimer(Some(hwnd), wp.0);
            match wp.0 {
                TIMER_DISPLAY => with_app(|a| {
                    // A monitor added or removed adds or drops a secondary taskbar.
                    a.recheck_strip();
                    // A charging cable plugged in or out is a device change too.
                    let _ = a.battery_tx.send(batteries::Cmd::DevicesChanged);
                    a.sonar_stirs();
                    a.load_monitors();
                    a.update_flyout();
                }),
                TIMER_RESUME => with_app(|a| {
                    a.sonar_stirs();
                    a.reread_monitors();
                    // The clock jumped while asleep: show the right prayer at once.
                    a.tick_prayer();
                    a.tick_pomodoro();
                }),
                TIMER_HOVER => {
                    HOVERS.store(false, Relaxed);
                    // Still there, so not just on the way past it.
                    let mut p = POINT::default();
                    let _ = GetCursorPos(&mut p);
                    with_app(move |a| {
                        if a.tray.rect().is_some_and(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                            a.expect(Open::Menu(None));
                        }
                    });
                }
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
