//! Battery strip inside the taskbar, just left of the notification area: per device a device
//! glyph, a battery glyph and the percentage, like Windows' own battery readout. A click
//! opens the battery card.
//!
//! The strip is a layered child window of `Shell_TrayWnd`, so it hides with the taskbar (a
//! full-screen game) and needs no topmost fight. A child of another process's window shares
//! that thread's input queue, so the strip runs on its own small thread: if the UI thread is
//! busy, the taskbar never waits on it. Explorer restarts destroy the strip; a 2 s thread timer
//! recreates and re-places it.

use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// Segoe Fluent Icons code point for the device (mouse, headphones).
    pub device: char,
    /// Segoe Fluent Icons battery glyph.
    pub battery: char,
    pub text: String,
    /// 0xRRGGBB for the battery glyph (white, amber when low, green when charging).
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
    hwnd: std::sync::Arc<std::sync::atomic::AtomicIsize>,
}

impl Strip {
    pub fn set(&self, items: Vec<Item>) {
        let _ = self.tx.send(items);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
        }
    }

    /// Screen rectangle of the strip, if it is showing.
    pub fn rect(&self) -> Option<RECT> {
        let h = HWND(self.hwnd.load(std::sync::atomic::Ordering::Relaxed) as _);
        let mut r = RECT::default();
        unsafe { (!h.is_invalid() && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok()).then_some(r) }
    }
}

/// Starts the strip thread. Clicks are posted to `notify` as `click_msg`.
pub fn spawn(notify: HWND, click_msg: u32) -> Strip {
    let (tx, rx) = channel::<Vec<Item>>();
    let (id_tx, id_rx) = std::sync::mpsc::sync_channel::<u32>(1);
    let shared = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(0));
    let hw = shared.clone();
    let notify = notify.0 as isize;
    std::thread::Builder::new()
        .name("taskbar-strip".into())
        .spawn(move || run(rx, id_tx, hw, HWND(notify as _), click_msg))
        .expect("strip thread");
    Strip { tx, thread: id_rx.recv().unwrap_or(0), hwnd: shared }
}

struct State {
    hwnd: HWND,
    parent: HWND,
    items: Vec<Item>,
    notify: HWND,
    click_msg: u32,
}

static mut STATE: Option<State> = None;

fn run(rx: Receiver<Vec<Item>>, id_tx: std::sync::mpsc::SyncSender<u32>, shared: std::sync::Arc<std::sync::atomic::AtomicIsize>, notify: HWND, click_msg: u32) {
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = id_tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
        let hinst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: w!("LiteTrayStrip"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        #[allow(static_mut_refs)]
        {
            STATE = Some(State { hwnd: HWND::default(), parent: HWND::default(), items: Vec::new(), notify, click_msg });
        }
        // Thread timer (no window): survives the strip being destroyed with Explorer.
        let _ = SetTimer(None, 0, 2000, None);
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            #[allow(static_mut_refs)]
            let st = STATE.as_mut().unwrap();
            if msg.hwnd.is_invalid() {
                match msg.message {
                    WM_APP => {
                        if let Some(items) = rx.try_iter().last() {
                            st.items = items;
                            ensure(st, hinst);
                            render(st);
                        }
                    }
                    WM_TIMER => {
                        let was = st.hwnd;
                        ensure(st, hinst);
                        if st.hwnd != was {
                            render(st);
                        } else {
                            place(st);
                        }
                    }
                    _ => {}
                }
                shared.store(st.hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// (Re)creates the strip inside the current taskbar.
unsafe fn ensure(st: &mut State, hinst: HINSTANCE) {
    let parent = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
    if parent.is_invalid() || st.items.is_empty() {
        if !st.hwnd.is_invalid() && IsWindow(Some(st.hwnd)).as_bool() {
            let _ = ShowWindow(st.hwnd, SW_HIDE);
        }
        return;
    }
    if st.parent == parent && IsWindow(Some(st.hwnd)).as_bool() {
        return;
    }
    if !st.hwnd.is_invalid() && IsWindow(Some(st.hwnd)).as_bool() {
        let _ = DestroyWindow(st.hwnd);
    }
    st.parent = parent;
    st.hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, w!("LiteTrayStrip"), w!("LiteTray batteries"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, Some(parent), None, Some(hinst), None).unwrap_or_default();
}

/// Width the strip needs, its height, and the left edge of the notification area (client coords).
unsafe fn geometry(st: &State, width: i32) -> Option<(i32, i32, i32)> {
    let tray = FindWindowExW(Some(st.parent), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok()?;
    let (mut pr, mut tr) = (RECT::default(), RECT::default());
    GetWindowRect(st.parent, &mut pr).ok()?;
    GetWindowRect(tray, &mut tr).ok()?;
    let h = pr.bottom - pr.top;
    let x = tr.left - pr.left - width - (4 * GetDpiForWindow(st.parent).max(96) as i32 / 96);
    Some((x, 0, h))
}

unsafe fn place(st: &State) {
    if st.hwnd.is_invalid() {
        return;
    }
    let mut r = RECT::default();
    let _ = GetWindowRect(st.hwnd, &mut r);
    if let Some((x, y, _)) = geometry(st, r.right - r.left) {
        let mut pr = RECT::default();
        let _ = GetWindowRect(st.parent, &mut pr);
        if r.left - pr.left != x || r.top - pr.top != y {
            let _ = SetWindowPos(st.hwnd, Some(HWND_TOP), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// Draws the items into a premultiplied BGRA buffer and pushes it with UpdateLayeredWindow.
unsafe fn render(st: &mut State) {
    if st.hwnd.is_invalid() {
        return;
    }
    let dpi = GetDpiForWindow(st.parent).max(96) as i32;
    let s = |v: i32| v * dpi / 96;
    let mut pr = RECT::default();
    let _ = GetWindowRect(st.parent, &mut pr);
    let h = pr.bottom - pr.top;
    let (glyph_px, text_px, gap, between, pad) = (s(16), s(12), s(4), s(14), s(6));

    // Measure.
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

    // Draw white glyphs/text on black, then turn luminance into alpha with each part's colour.
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(dc);
        return;
    };
    let old_bmp = SelectObject(dc, dib.into());
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (width * h) as usize);
    px.fill(0);
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0x00FFFFFF));
    // Spans of x with their colour, filled in as we draw.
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
    for y in 0..h {
        for x in 0..width {
            let i = (y * width + x) as usize;
            let p = px[i];
            let a = ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF);
            let c = tints.iter().find(|(l, r, _)| x >= *l && x < *r).map(|t| t.2).unwrap_or(text_col);
            let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
            // Alpha 1 everywhere so clicks between glyphs still land on the strip.
            let a = a.max(1);
            px[i] = (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255);
        }
    }

    // Size and place, then push the pixels.
    if let Some((x, y, _)) = geometry(st, width) {
        let _ = SetWindowPos(st.hwnd, Some(HWND_TOP), x, y, width, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let mut wr = RECT::default();
        let _ = GetWindowRect(st.hwnd, &mut wr);
        let size = SIZE { cx: width, cy: h };
        let src = POINT::default();
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(st.hwnd, None, None, Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
    }
    SelectObject(dc, old_bmp);
    let _ = DeleteObject(dib.into());
    let _ = DeleteObject(text_font.into());
    let _ = DeleteObject(icon_font.into());
    let _ = DeleteDC(dc);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONUP => {
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_ref() {
                let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

