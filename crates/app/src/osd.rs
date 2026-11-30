//! On-screen notice (~1.5 s): a small dark pill on the notice monitor (the ZOWIE).
//! It never activates or takes focus and ignores the mouse, so a full-screen game on
//! the primary screen is never disturbed.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_HIDE: usize = 7;
static mut TEXT: Vec<u16> = Vec::new();

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let bg = CreateSolidBrush(COLORREF(0x00262626));
            FillRect(hdc, &rc, bg);
            let _ = DeleteObject(bg.into());
            let h = rc.bottom * 9 / 20;
            let font = CreateFontW(-h, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Display"));
            let old = SelectObject(hdc, font.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x00FFFFFF));
            // Windows can paint this window before the first notice; DrawTextW faults on an empty buffer.
            #[allow(static_mut_refs)]
            let mut t = TEXT.clone();
            if !t.is_empty() {
                DrawTextW(hdc, &mut t, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            }
            SelectObject(hdc, old);
            let _ = DeleteObject(font.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_HIDE => {
            let _ = KillTimer(Some(hwnd), TIMER_HIDE);
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub struct Osd {
    hwnd: HWND,
}

impl Osd {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
            let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: w!("LiteTrayOsd"), ..Default::default() };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                w!("LiteTrayOsd"),
                PCWSTR::null(),
                WS_POPUP,
                0, 0, 10, 10, None, None, Some(hinst), None,
            )?;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 235, LWA_ALPHA);
            Ok(Self { hwnd })
        }
    }

    /// Shows `text` near the bottom centre of `monitor` (work-area coordinates).
    pub fn show(&self, text: &str, monitor: RECT, dpi: u32) {
        let scale = |v: i32| v * dpi as i32 / 96;
        let (w, h) = (scale(320), scale(56));
        let x = monitor.left + (monitor.right - monitor.left - w) / 2;
        let y = monitor.bottom - h - scale(96);
        unsafe {
            TEXT = text.encode_utf16().collect();
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, h, h);
            let _ = SetWindowRgn(self.hwnd, Some(rgn), false);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
            SetTimer(Some(self.hwnd), TIMER_HIDE, 1500, None);
        }
    }
}
