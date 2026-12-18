//! On-screen notice (~2 s): a small dark pill on the notice monitor (the ZOWIE), as wide as
//! its text, with a thin border and a blue dot.
//! It never activates or takes focus and ignores the mouse, so a full-screen game on
//! the primary screen is never disturbed.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_HIDE: usize = 7;
static mut TEXT: Vec<u16> = Vec::new();
/// Font height and side padding in pixels, for the monitor's DPI (set by `show`).
static mut FONT_PX: i32 = 18;
static mut PAD_PX: i32 = 22;

const BG: COLORREF = COLORREF(0x00202020);
const BORDER: COLORREF = COLORREF(0x00404040);
/// #4C8DFF, the accent dot (COLORREF is BGR).
const ACCENT: COLORREF = COLORREF(0x00FF8D4C);

fn font(px: i32) -> HFONT {
    unsafe { CreateFontW(-px, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Display")) }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (font_px, pad) = (FONT_PX, PAD_PX);
            // Background with a thin border, rounded like the window's region.
            let bg = CreateSolidBrush(BG);
            let pen = CreatePen(PS_SOLID, 1, BORDER);
            let old_brush = SelectObject(hdc, bg.into());
            let old_pen = SelectObject(hdc, pen.into());
            let _ = RoundRect(hdc, 0, 0, rc.right, rc.bottom, rc.bottom, rc.bottom);
            // The accent dot.
            let dot = font_px / 2;
            let acc = CreateSolidBrush(ACCENT);
            let null_pen = GetStockObject(NULL_PEN);
            SelectObject(hdc, acc.into());
            SelectObject(hdc, null_pen);
            let cy = rc.bottom / 2;
            let _ = Ellipse(hdc, pad, cy - dot / 2, pad + dot, cy + dot / 2 + 1);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(bg.into());
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(acc.into());
            // The text, after the dot.
            let f = font(font_px);
            let old = SelectObject(hdc, f.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x00F2F2F2));
            let mut text_rc = RECT { left: pad + dot + pad / 2, right: rc.right - pad, ..rc };
            // Windows can paint this window before the first notice; DrawTextW faults on an empty buffer.
            #[allow(static_mut_refs)]
            let mut t = TEXT.clone();
            if !t.is_empty() {
                DrawTextW(hdc, &mut t, &mut text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            }
            SelectObject(hdc, old);
            let _ = DeleteObject(f.into());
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

    /// Shows `text` near the bottom centre of `monitor` (work-area coordinates), as wide as
    /// the text needs (up to most of the monitor).
    pub fn show(&self, text: &str, monitor: RECT, dpi: u32) {
        let scale = |v: i32| v * dpi as i32 / 96;
        let (font_px, pad, h) = (scale(19), scale(24), scale(52));
        let wide: Vec<u16> = text.encode_utf16().collect();
        let text_w = unsafe {
            let hdc = GetDC(Some(self.hwnd));
            let f = font(font_px);
            let old = SelectObject(hdc, f.into());
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &wide, &mut size);
            SelectObject(hdc, old);
            let _ = DeleteObject(f.into());
            ReleaseDC(Some(self.hwnd), hdc);
            size.cx
        };
        let dot = font_px / 2;
        let max_w = (monitor.right - monitor.left) * 3 / 4;
        let w = (pad + dot + pad / 2 + text_w + pad).clamp(scale(160), max_w);
        let x = monitor.left + (monitor.right - monitor.left - w) / 2;
        let y = monitor.bottom - h - scale(96);
        unsafe {
            TEXT = wide;
            FONT_PX = font_px;
            PAD_PX = pad;
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, h, h);
            let _ = SetWindowRgn(self.hwnd, Some(rgn), false);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
            SetTimer(Some(self.hwnd), TIMER_HIDE, 2000, None);
        }
    }
}
