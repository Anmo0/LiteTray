//! Popup windows and the hidden message window that receives tray, hotkey and system messages.

use crate::*;

pub(crate) const POPUP_FLYOUT: usize = 1;
pub(crate) const POPUP_CARD: usize = 2;
pub(crate) const POPUP_PRAYER: usize = 3;
pub(crate) const POPUP_POMODORO: usize = 4;
/// The next Slint window created is a popup too (the Pomodoro's controls, made when first opened).
pub(crate) static NEXT_IS_POPUP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// How many Slint windows are created at startup as popups (flyout, prayer card, battery card).
pub(crate) const POPUP_WINDOWS: usize = 3;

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

/// Gives a popup the focus, so it hears the keyboard and hides at a click elsewhere. While the
/// mouse button is still down on the taskbar (a long press) Windows can refuse that; joining the
/// input of the thread in front for a moment gets it through. True when the popup is in front.
pub(crate) fn take_focus(hwnd: HWND) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let front = GetForegroundWindow();
        if front != hwnd && !front.is_invalid() {
            let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, None));
            if AttachThreadInput(me, other, true).as_bool() {
                let _ = SetForegroundWindow(hwnd);
                let _ = AttachThreadInput(me, other, false);
            }
        }
        GetForegroundWindow() == hwnd
    }
}

/// The flyout and the battery card hide when they lose focus, like Windows' own flyouts.
pub(crate) unsafe extern "system" fn popup_subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, which: usize) -> LRESULT {
    // LITETRAY_KEEP_FLYOUT keeps them open for screenshots during testing.
    if msg == WM_ACTIVATE && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE && std::env::var_os("LITETRAY_KEEP_FLYOUT").is_none() {
        post(move |a| {
            if which == POPUP_PRAYER {
                a.prayer_hidden_at = Instant::now();
                let _ = a.prayer_card.hide();
            } else if which == POPUP_CARD {
                a.card_hidden_at = Instant::now();
                let _ = a.card.hide();
            } else if which == POPUP_POMODORO {
                a.pomodoro_hidden_at = Instant::now();
                a.hide_pomodoro_panel();
            } else {
                a.flyout_hidden_at = Instant::now();
                let _ = a.flyout.hide();
            }
        });
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Foreground window changed: release or restore the layout fix hotkeys for full-screen games.
pub(crate) unsafe extern "system" fn on_foreground(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    with_app(|a| a.on_foreground_change());
}

pub(crate) unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    #[allow(static_mut_refs)]
    if msg == TASKBAR_CREATED && msg != 0 {
        with_app(|a| {
            a.tray.mark_lost();
            a.refresh_tray();
            a.refresh_battery_icons();
            let _ = a.keeper_tx.send(keeper::Cmd::ExplorerRestarted);
            a.strip.recheck();
        });
        return LRESULT(0);
    }
    match msg {
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                // NOTIFYICON_VERSION_4: NIN_SELECT (WM_USER) and NIN_KEYSELECT (WM_USER+1).
                0x400 | 0x401 => with_app(|a| a.toggle_flyout()),
                WM_CONTEXTMENU => with_app(|a| a.context_menu()),
                _ => {}
            }
            LRESULT(0)
        }
        WM_SHOW_FLYOUT => {
            with_app(|a| a.toggle_flyout());
            LRESULT(0)
        }
        WM_STRIP_CLICK => {
            let strip = HWND(wp.0 as _);
            let right = lp.0 & taskbar::RIGHT_CLICK != 0;
            if lp.0 as u8 == taskbar::GROUP_PRAYER {
                with_app(move |a| a.toggle_prayer(strip));
            } else if lp.0 as u8 == taskbar::GROUP_POMODORO {
                let (held, x) = (lp.0 & taskbar::LONG_PRESS != 0, (lp.0 >> 16) as i32);
                with_app(move |a| if held { a.toggle_pomodoro_panel(Some((strip, x))) } else { a.pomodoro_do(if right { Do::Stop } else { Do::Click }) });
            } else {
                with_app(move |a| a.toggle_card(strip));
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wp.0 as i32 {
                HK_CYCLE => with_app(|a| a.cycle()),
                HK_BRIGHT_UP => with_app(|a| a.bright_step(10)),
                HK_BRIGHT_DOWN => with_app(|a| a.bright_step(-10)),
                HK_MIC => with_app(|a| a.toggle_mic()),
                id @ 10..=12 => with_app(move |a| {
                    let mode = [layout_fix::Mode::Smart, layout_fix::Mode::ToArabic, layout_fix::Mode::ToEnglish][(id - 10) as usize];
                    let _ = a.fix_tx.send(layout_fix::Cmd::Fix(mode));
                }),
                13 => with_app(|a| {
                    let _ = a.fix_tx.send(layout_fix::Cmd::Undo);
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
            // Debounced: monitors appear and vanish in bursts.
            SetTimer(Some(hwnd), TIMER_DISPLAY, 1500, None);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => {
            // The taskbar moved, resized or changed height: put the strips back in place.
            with_app(|a| a.strip.recheck());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // Windows turned light or dark: the strips change their ink.
        WM_SETTINGCHANGE if lp.0 != 0 && PCWSTR(lp.0 as _).as_wide() == w!("ImmersiveColorSet").as_wide() => {
            with_app(|a| a.strip.recheck());
            DefWindowProcW(hwnd, msg, wp, lp)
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
                    a.strip.recheck();
                    // A charging cable plugged in or out is a device change too.
                    let _ = a.battery_tx.send(batteries::Cmd::DevicesChanged);
                    a.load_monitors();
                    a.update_flyout();
                }),
                TIMER_RESUME => with_app(|a| {
                    a.reread_monitors();
                    // The clock jumped while asleep: show the right prayer at once.
                    a.tick_prayer();
                    a.tick_pomodoro();
                }),
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
