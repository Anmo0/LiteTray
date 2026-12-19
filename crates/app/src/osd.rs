//! On-screen notice (2.5 s): a dark pill on the notice monitor (the ZOWIE), as wide as
//! its text, with a thin border and a blue dot. Long text goes on two lines in a smaller font,
//! in a pill of the same height.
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
static mut FONT_PX: i32 = 42;
static mut PAD_PX: i32 = 48;

const BG: COLORREF = COLORREF(0x00202020);
const BORDER: COLORREF = COLORREF(0x006A6A6A);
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
            let pen = CreatePen(PS_SOLID, 2, BORDER);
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
                if t.contains(&NEWLINE) {
                    // DT_VCENTER is for one line only: centre the two lines by their height.
                    let mut size = text_rc;
                    let lines_h = DrawTextW(hdc, &mut t, &mut size, DT_LEFT | DT_NOPREFIX | DT_CALCRECT);
                    text_rc.top = (rc.bottom - lines_h) / 2;
                    DrawTextW(hdc, &mut t, &mut text_rc, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
                } else {
                    DrawTextW(hdc, &mut t, &mut text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
                }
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

const NEWLINE: u16 = b'\n' as u16;

/// `text` split at the space that makes its two lines closest in width (None = no space).
fn two_lines(text: &[u16], width: impl Fn(&[u16]) -> i32) -> Option<(Vec<u16>, i32)> {
    let widest = |i: usize| width(&text[..i]).max(width(&text[i + 1..]));
    let spaces = (1..text.len().saturating_sub(1)).filter(|&i| text[i] == b' ' as u16);
    let (w, i) = spaces.map(|i| (widest(i), i)).min()?;
    let mut t = text.to_vec();
    t[i] = NEWLINE;
    Some((t, w))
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
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 248, LWA_ALPHA);
            Ok(Self { hwnd })
        }
    }

    /// Shows `text` near the bottom centre of `monitor` (work-area coordinates), as wide as
    /// the text needs (up to most of the monitor). Always the same height: long text gets two
    /// lines in a smaller font instead.
    pub fn show(&self, text: &str, monitor: RECT, dpi: u32) {
        let scale = |v: i32| v * dpi as i32 / 96;
        let (mut font_px, pad, h) = (scale(42), scale(48), scale(112));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let measure = |font_px: i32, t: &[u16]| unsafe {
            let hdc = GetDC(Some(self.hwnd));
            let f = font(font_px);
            let old = SelectObject(hdc, f.into());
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, t, &mut size);
            SelectObject(hdc, old);
            let _ = DeleteObject(f.into());
            ReleaseDC(Some(self.hwnd), hdc);
            size.cx
        };
        let mut text_w = measure(font_px, &wide);
        if text_w > scale(560) {
            let small = scale(32);
            if let Some((t, w)) = two_lines(&wide, |t| measure(small, t)) {
                (font_px, wide, text_w) = (small, t, w);
            }
        }
        let dot = font_px / 2;
        let max_w = (monitor.right - monitor.left) * 3 / 4;
        let w = (pad + dot + pad / 2 + text_w + pad).clamp(scale(320), max_w);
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
            SetTimer(Some(self.hwnd), TIMER_HIDE, 2500, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_splits_at_the_most_even_space() {
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let len = |t: &[u16]| t.len() as i32;
        assert_eq!(two_lines(&u("New in Sonar: Headphones Realtek"), len), Some((u("New in Sonar:\nHeadphones Realtek"), 18)));
        assert_eq!(two_lines(&u("Word"), len), None);
        assert_eq!(two_lines(&[], len), None);
    }
}
