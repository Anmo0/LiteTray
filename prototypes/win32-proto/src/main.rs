//! ADR 0001 throwaway: tray icon + popup flyout + one slider, plain Win32.
//! Args: `--show` keeps the flyout open; `--show-then-hide` opens it, then hides after 1 s.
#![windows_subsystem = "windows"]

use std::mem::size_of;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const HIDE_TIMER: usize = 1;
static mut FLYOUT: isize = 0;

fn flyout() -> HWND {
    unsafe { HWND(FLYOUT as _) }
}

unsafe fn show_flyout(x: i32, y: i32, activate: bool) {
    let w = 300;
    let h = 80;
    let flags = if activate { SWP_SHOWWINDOW } else { SWP_SHOWWINDOW | SWP_NOACTIVATE };
    let _ = SetWindowPos(flyout(), Some(HWND_TOPMOST), x - w, y - h, w, h, flags);
    if activate {
        let _ = SetForegroundWindow(flyout());
    }
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match (lp.0 as u32) & 0xFFFF {
                WM_LBUTTONUP => {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    show_flyout(pt.x, pt.y, true);
                }
                WM_RBUTTONUP => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == HIDE_TIMER => {
            let _ = KillTimer(Some(hwnd), HIDE_TIMER);
            let _ = ShowWindow(flyout(), SW_HIDE);
            LRESULT(0)
        }
        WM_DESTROY => {
            let nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn flyout_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ACTIVATE && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE {
        let _ = ShowWindow(hwnd, SW_HIDE);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn main() -> Result<()> {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
        let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        let _ = InitCommonControlsEx(&icc);

        let wc = WNDCLASSW { lpfnWndProc: Some(msg_proc), hInstance: hinst, lpszClassName: w!("ProtoMsg"), ..Default::default() };
        RegisterClassW(&wc);
        let wc2 = WNDCLASSW {
            lpfnWndProc: Some(flyout_proc),
            hInstance: hinst,
            lpszClassName: w!("ProtoFlyout"),
            hbrBackground: windows::Win32::Graphics::Gdi::GetSysColorBrush(windows::Win32::Graphics::Gdi::COLOR_WINDOW),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc2);

        let msgwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("ProtoMsg"), w!("proto"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(hinst), None)?;
        let fly = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("ProtoFlyout"),
            w!("flyout"),
            WS_POPUP | WS_BORDER,
            0, 0, 300, 80, None, None, Some(hinst), None,
        )?;
        FLYOUT = fly.0 as isize;
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            TRACKBAR_CLASSW,
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(TBS_HORZ),
            10, 20, 270, 30, Some(fly), None, Some(hinst), None,
        )?;

        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: msgwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: LoadIconW(None, IDI_APPLICATION)?,
            ..Default::default()
        };
        for (i, c) in "Win32 proto".encode_utf16().enumerate() {
            nid.szTip[i] = c;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let arg = std::env::args().nth(1).unwrap_or_default();
        if arg == "--show" || arg == "--show-then-hide" {
            // Automated runs: on the ZOWIE screen (left of the primary), never take focus.
            show_flyout(-100, 1200, false);
        }
        if arg == "--show-then-hide" {
            SetTimer(Some(msgwnd), HIDE_TIMER, 1000, None);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
