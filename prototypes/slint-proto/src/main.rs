//! ADR 0001 throwaway: tray icon + flyout + one slider, Slint (winit backend).
//! Args: `--show` keeps the flyout open; `--show-then-hide` opens it, then hides after 1 s.
#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::mem::size_of;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

slint::slint! {
    import { Slider } from "std-widgets.slint";
    export component Flyout inherits Window {
        no-frame: true;
        always-on-top: true;
        width: 300px;
        height: 80px;
        Slider { x: 10px; y: 25px; width: 280px; minimum: 0; maximum: 100; value: 50; }
    }
}

const WM_TRAY: u32 = WM_APP + 1;

thread_local! {
    static UI: RefCell<Option<slint::Weak<Flyout>>> = const { RefCell::new(None) };
}

fn show_at(x: i32, y: i32) {
    UI.with(|u| {
        if let Some(ui) = u.borrow().as_ref().and_then(|w| w.upgrade()) {
            ui.window().set_position(slint::PhysicalPosition::new(x - 300, y - 80));
            let _ = ui.show();
        }
    });
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        match (lp.0 as u32) & 0xFFFF {
            WM_LBUTTONUP => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = slint::invoke_from_event_loop(move || show_at(pt.x, pt.y));
            }
            WM_RBUTTONUP => {
                let nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                let _ = slint::quit_event_loop();
            }
            _ => {}
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let ui = Flyout::new()?;
    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW { lpfnWndProc: Some(msg_proc), hInstance: hinst, lpszClassName: w!("SlintProtoMsg"), ..Default::default() };
        RegisterClassW(&wc);
        let msgwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("SlintProtoMsg"), w!("proto"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(hinst), None)?;
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: msgwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: LoadIconW(None, IDI_APPLICATION)?,
            ..Default::default()
        };
        for (i, c) in "Slint proto".encode_utf16().enumerate() {
            nid.szTip[i] = c;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }

    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--show" || arg == "--show-then-hide" {
        show_at(-100, 1200); // ZOWIE screen, left of the primary
    }
    let _timer = slint::Timer::default();
    if arg == "--show-then-hide" {
        let weak = ui.as_weak();
        _timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_secs(1), move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
        });
    }
    slint::run_event_loop_until_quit()?;
    Ok(())
}
