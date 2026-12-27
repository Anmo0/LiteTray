//! The least a Windows program can use, to know the floor: `bare sleep|window|tray`.
#![windows_subsystem = "windows"]
use litetray::tray::TrayIcon;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn p(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "sleep" {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let wc = WNDCLASSW { lpfnWndProc: Some(p), hInstance: hinst, lpszClassName: w!("Bare"), ..Default::default() };
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Bare"), w!("Bare"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst), None).unwrap();
        let mut t = TrayIcon::new(h, 1);
        if mode == "tray" {
            t.set(litetray::icon::make(16, litetray::icon::Glyph::Symbol('\u{E767}'), 0xFFFFFF, None), "bare");
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}
