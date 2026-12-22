//! TEMPORARY BRANCH ONLY: which tray notifications Windows takes, and what it says about them.
use litetray::{icon, tray::WM_TRAY};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_TRAY {
        let e = lp.0 as u32 & 0xFFFF;
        let n = match e { 0x402 => "BALLOONSHOW", 0x403 => "BALLOONHIDE", 0x404 => "BALLOONTIMEOUT", 0x405 => "BALLOONUSERCLICK", _ => "" };
        if !n.is_empty() { println!("      callback {n}"); }
        return LRESULT(0);
    }
    DefWindowProcW(h, m, wp, lp)
}

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let out = std::env::args().nth(2).unwrap_or_default();
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: w!("Probe"), ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Probe"), w!("Probe"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst), None).unwrap();
        let pump = |d: Duration| { let t = Instant::now(); let mut m = MSG::default(); while t.elapsed() < d { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(Duration::from_millis(10)); } };
        let small = windows::Win32::UI::Controls::LoadIconWithScaleDown(None, IDI_APPLICATION, 16, 16).ok();
        let base = || NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP | NIF_ICON, uCallbackMessage: WM_TRAY, hIcon: small.unwrap_or_default(), ..Default::default() };
        let mut nid = base();
        println!("add: {}", Shell_NotifyIconW(NIM_ADD, &nid).as_bool());
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        println!("version 4: {}", Shell_NotifyIconW(NIM_SETVERSION, &nid).as_bool());
        pump(Duration::from_secs(1));
        let put = |d: &mut [u16], s: &str| for (i, c) in s.encode_utf16().take(d.len() - 1).enumerate() { d[i] = c; };
        let big = || icon::make(64, icon::Glyph::Symbol('\u{E916}'), 0xFFFFFF, None);
        for (name, flags, ic) in [
            ("1 user+large, no icon (Pomodoro, updates today)", NIIF_USER | NIIF_LARGE_ICON, None),
            ("2 user+large, 64 px icon (batteries today)", NIIF_USER | NIIF_LARGE_ICON, big()),
            ("3 user, no icon", NIIF_USER, None),
            ("4 info", NIIF_INFO, None),
        ] {
            let mut n = base();
            n.uFlags = NIF_INFO;
            n.dwInfoFlags = flags;
            if let Some(i) = ic { n.hBalloonIcon = i; }
            put(&mut n.szInfoTitle, &name[..1.min(name.len())].repeat(3));
            put(&mut n.szInfo, name);
            SetLastError(WIN32_ERROR(0));
            let ok = Shell_NotifyIconW(NIM_MODIFY, &n).as_bool();
            println!("{name}: returned {ok}, last error {:?}, state {:?}", GetLastError(), SHQueryUserNotificationState());
            use std::io::Write; let _ = std::io::stdout().flush();
            pump(Duration::from_millis(2200));
            if !out.is_empty() { let _ = std::process::Command::new("powershell").args(["-NoProfile", "-File", ".github/tmp/shot.ps1", &format!("{out}\\probe-{}.png", &name[..1])]).status(); }
            pump(Duration::from_secs(secs));
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &base());
    }
}
