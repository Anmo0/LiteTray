//! Battery strip inside the taskbars (the primary one and each secondary one, e.g. on the
//! ZOWIE), at their far left, left of Start: per device a device glyph, a battery glyph and the
//! percentage, like Windows' own battery readout. The strip is one button (one hover
//! highlight); a click opens the battery card above the strip that was clicked.
//!
//! Each strip is a layered child of its taskbar window, so it hides with the taskbar (a
//! full-screen game) and needs no topmost fight. A child of another process's window shares
//! that thread's input queue, so the strips run on their own small thread: if the UI thread is
//! busy, the taskbar never waits on it. Explorer restarts and monitor changes destroy or add
//! taskbars; a 2 s thread timer recreates and re-places the strips.

use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// Segoe Fluent Icons code point for the device (mouse, headphones).
    pub device: char,
    /// Segoe Fluent Icons battery glyph.
    pub battery: char,
    pub text: String,
    /// 0xRRGGBB for the battery glyph (white, red when low, green when charging).
    pub tint: u32,
}

/// Fluent battery glyph for a level, in steps of 10%.
pub fn battery_glyph(percent: u32, charging: bool) -> char {
    let i = ((percent + 5) / 10).min(10);
    let code = match (charging, i) {
        (false, 10) => 0xE83F,
        (false, i) => 0xE850 + i,
        (true, 10) => 0xE83E,
        (true, i) => 0xE85A + i,
    };
    char::from_u32(code).unwrap_or('?')
}

pub struct Strip {
    tx: Sender<Vec<Item>>,
    thread: u32,
}

impl Strip {
    pub fn set(&self, items: Vec<Item>) {
        let _ = self.tx.send(items);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
        }
    }
}

/// Starts the strip thread. A click is posted to `notify` as `click_msg`, with the clicked
/// strip's HWND in wParam (to place the card above it).
pub fn spawn(notify: HWND, click_msg: u32) -> Strip {
    let (tx, rx) = channel::<Vec<Item>>();
    let (id_tx, id_rx) = std::sync::mpsc::sync_channel::<u32>(1);
    let notify = notify.0 as isize;
    std::thread::Builder::new()
        .name("taskbar-strip".into())
        .spawn(move || run(rx, id_tx, HWND(notify as _), click_msg))
        .expect("strip thread");
    Strip { tx, thread: id_rx.recv().unwrap_or(0) }
}

struct One {
    parent: HWND,
    hwnd: HWND,
    /// Mouse over this strip: one highlight behind all devices.
    hover: bool,
}

struct State {
    strips: Vec<One>,
    items: Vec<Item>,
    notify: HWND,
    click_msg: u32,
    hinst: HINSTANCE,
}

static mut STATE: Option<State> = None;

fn run(rx: Receiver<Vec<Item>>, id_tx: std::sync::mpsc::SyncSender<u32>, notify: HWND, click_msg: u32) {
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = id_tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
        let hinst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: w!("LiteTrayStrip"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        #[allow(static_mut_refs)]
        {
            STATE = Some(State { strips: Vec::new(), items: Vec::new(), notify, click_msg, hinst });
        }
        // Thread timer (no window): survives the strips being destroyed with Explorer.
        let _ = SetTimer(None, 0, 2000, None);
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            #[allow(static_mut_refs)]
            let st = STATE.as_mut().unwrap();
            if msg.hwnd.is_invalid() {
                match msg.message {
                    WM_APP => {
                        if let Some(items) = rx.try_iter().last() {
                            st.items = items;
                            ensure(st);
                            for i in 0..st.strips.len() {
                                render(st, i);
                            }
                        }
                    }
                    WM_TIMER => {
                        if ensure(st) {
                            for i in 0..st.strips.len() {
                                render(st, i);
                            }
                        } else {
                            for one in &st.strips {
                                place(one);
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Every taskbar: the primary `Shell_TrayWnd` and each `Shell_SecondaryTrayWnd`.
unsafe fn taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    if let Ok(p) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
        out.push(p);
    }
    let mut after: Option<HWND> = None;
    while let Ok(h) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
        if h.is_invalid() {
            break;
        }
        out.push(h);
        after = Some(h);
    }
    out
}

/// Brings the strips in line with the taskbars that exist now. True if any strip was created.
unsafe fn ensure(st: &mut State) -> bool {
    let bars = if st.items.is_empty() { Vec::new() } else { taskbars() };
    // Drop strips whose taskbar is gone (or that Explorer destroyed).
    st.strips.retain(|o| {
        let keep = bars.contains(&o.parent) && IsWindow(Some(o.hwnd)).as_bool();
        if !keep && IsWindow(Some(o.hwnd)).as_bool() {
            let _ = DestroyWindow(o.hwnd);
        }
        keep
    });
    let mut created = false;
    for p in bars {
        if st.strips.iter().any(|o| o.parent == p) {
            continue;
        }
        if let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, w!("LiteTrayStrip"), w!("LiteTray batteries"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, Some(p), None, Some(st.hinst), None) {
            st.strips.push(One { parent: p, hwnd: h, hover: false });
            created = true;
        }
    }
    created
}

/// Far left of the taskbar, left of Start (owner, 2026-11-30), where Windows puts its weather
/// widget. Client coordinates of the taskbar window.
unsafe fn origin(parent: HWND) -> i32 {
    8 * GetDpiForWindow(parent).max(96) as i32 / 96
}

unsafe fn place(one: &One) {
    let (mut r, mut pr) = (RECT::default(), RECT::default());
    let _ = GetWindowRect(one.hwnd, &mut r);
    let _ = GetWindowRect(one.parent, &mut pr);
    let x = origin(one.parent);
    if r.left - pr.left != x || r.top != pr.top {
        let _ = SetWindowPos(one.hwnd, Some(HWND_TOP), x, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Draws the items for strip `idx` and pushes them with UpdateLayeredWindow.
unsafe fn render(st: &State, idx: usize) {
    let Some(one) = st.strips.get(idx) else { return };
    let dpi = GetDpiForWindow(one.parent).max(96) as i32;
    let s = |v: i32| v * dpi / 96;
    let mut pr = RECT::default();
    let _ = GetWindowRect(one.parent, &mut pr);
    let h = pr.bottom - pr.top;
    if h <= 0 {
        return;
    }
    let (glyph_px, text_px, gap, between, pad) = (s(16), s(12), s(4), s(14), s(6));

    let dc = CreateCompatibleDC(None);
    let text_font = CreateFontW(-text_px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI Variable Text"));
    let icon_font = CreateFontW(-glyph_px, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe Fluent Icons"));
    let measure = |font: HFONT, t: &str| -> i32 {
        let old = SelectObject(dc, font.into());
        let w: Vec<u16> = t.encode_utf16().collect();
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
        SelectObject(dc, old);
        sz.cx
    };
    let mut width = pad;
    let mut parts = Vec::new();
    for (i, it) in st.items.iter().enumerate() {
        if i > 0 {
            width += between;
        }
        let dw = measure(icon_font, &it.device.to_string());
        let bw = measure(icon_font, &it.battery.to_string());
        let tw = measure(text_font, &it.text);
        parts.push((width, dw, bw, tw));
        width += dw + gap + bw + gap + tw;
    }
    width += pad;

    // White glyphs/text on black; luminance becomes alpha, coloured per part.
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteObject(text_font.into());
        let _ = DeleteObject(icon_font.into());
        let _ = DeleteDC(dc);
        return;
    };
    let old_bmp = SelectObject(dc, dib.into());
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (width * h) as usize);
    px.fill(0);
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0x00FFFFFF));
    let mut tints: Vec<(i32, i32, u32)> = Vec::new();
    let text_col = 0xFFFFFF;
    for (it, (x, dw, bw, tw)) in st.items.iter().zip(&parts) {
        let draw = |font: HFONT, t: &str, x: i32, w: i32| {
            let old = SelectObject(dc, font.into());
            let mut buf: Vec<u16> = t.encode_utf16().collect();
            let mut rc = RECT { left: x, top: 0, right: x + w, bottom: h };
            DrawTextW(dc, &mut buf, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        };
        draw(icon_font, &it.device.to_string(), *x, *dw);
        tints.push((*x, *x + dw, text_col));
        let bx = x + dw + gap;
        draw(icon_font, &it.battery.to_string(), bx, *bw);
        tints.push((bx, bx + bw, it.tint));
        let tx = bx + bw + gap;
        draw(text_font, &it.text, tx, *tw);
        tints.push((tx, tx + tw, text_col));
    }
    let _ = GdiFlush();
    // Hover highlight: a rounded rectangle like a taskbar button's (inset 4px top and bottom).
    let (inset, radius) = (s(4) as f32, s(4) as f32);
    let bg_cover = |x: i32, y: i32| -> f32 {
        let (l, t, r, b) = (0.0f32, inset, width as f32, h as f32 - inset);
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        if fx < l || fx > r || fy < t || fy > b {
            return 0.0;
        }
        let dx = (l + radius - fx).max(fx - (r - radius)).max(0.0);
        let dy = (t + radius - fy).max(fy - (b - radius)).max(0.0);
        (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
    };
    for y in 0..h {
        for x in 0..width {
            let i = (y * width + x) as usize;
            let p = px[i];
            let a = ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF);
            let c = tints.iter().find(|(l, r, _)| x >= *l && x < *r).map(|t| t.2).unwrap_or(text_col);
            let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
            let (mut oa, mut or, mut og, mut ob) = (a, r * a / 255, g * a / 255, b * a / 255);
            if one.hover {
                // White at ~8% under the glyphs (premultiplied "over").
                let bc = (bg_cover(x, y) * 21.0) as u32 * (255 - a) / 255;
                oa += bc;
                or += bc;
                og += bc;
                ob += bc;
            }
            // Alpha 1 everywhere so clicks between glyphs still land on the strip.
            oa = oa.max(1);
            px[i] = (oa << 24) | (or.min(oa) << 16) | (og.min(oa) << 8) | ob.min(oa);
        }
    }

    let _ = SetWindowPos(one.hwnd, Some(HWND_TOP), origin(one.parent), 0, width, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let size = SIZE { cx: width, cy: h };
    let src = POINT::default();
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let _ = UpdateLayeredWindow(one.hwnd, None, None, Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
    SelectObject(dc, old_bmp);
    let _ = DeleteObject(dib.into());
    let _ = DeleteObject(text_font.into());
    let _ = DeleteObject(icon_font.into());
    let _ = DeleteDC(dc);
}

unsafe fn set_hover(hwnd: HWND, on: bool) {
    #[allow(static_mut_refs)]
    let Some(st) = STATE.as_mut() else { return };
    let Some(i) = st.strips.iter().position(|o| o.hwnd == hwnd) else { return };
    if st.strips[i].hover == on {
        return;
    }
    st.strips[i].hover = on;
    if on {
        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        let _ = TrackMouseEvent(&mut tme);
    }
    render(st, i);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONUP => {
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_ref() {
                let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(hwnd.0 as usize), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            set_hover(hwnd, true);
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            set_hover(hwnd, false);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
