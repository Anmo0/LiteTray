//! On-screen notices, on the notice monitor. The classic look is a dark pill as wide as its text,
//! with a thin border and a blue dot; long text goes on two lines in a smaller font, in a pill of
//! the same height. The other looks (Settings > General) are painted by `litetray_core::notice`
//! into a window that exists only while a notice shows.
//! A notice never activates or takes focus and ignores the mouse, so a full-screen game on
//! the primary screen is never disturbed.
//!
//! One kind asks something (`Osd::ask`): it has buttons, and it stays until it is answered or its
//! reader has been at the PC long enough to see it. Any other notice that comes meanwhile shows
//! for its own time and then gives the place back. It never takes the focus either.

use litetray_core::glass::Scene;
use litetray_core::notice::{self, Face, Mask, Notice};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, TrackMouseEvent, LASTINPUTINFO, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_HIDE: usize = 7;
/// How long a notice stays.
pub const SHORT_MS: u32 = 2500;
/// One that asks for something (charge the mouse, take a break) stays longer.
pub const LONG_MS: u32 = 6000;
/// A prayer's time has come (owner, 2026-12-24: 3 seconds).
pub const PRAYER_MS: u32 = 3000;
static mut TEXT: Vec<u16> = Vec::new();
/// Font height and side padding in pixels, for the monitor's DPI (set by `show`).
static mut FONT_PX: i32 = 42;
static mut PAD_PX: i32 = 48;
/// It is a prayer's: a gold mosque stands in the dot's place, on the right of an Arabic text.
static mut PRAYER: bool = false;

const BG: COLORREF = COLORREF(0x00202020);
const BORDER: COLORREF = COLORREF(0x006A6A6A);
/// #4C8DFF, the accent dot (COLORREF is BGR).
const ACCENT: COLORREF = COLORREF(0x00FF8D4C);

fn font(px: i32, arabic: bool) -> HFONT {
    // The Arabic face is one weight, heavy enough as it is.
    let (face, weight) = if arabic { (crate::taskbar::arabic_face(), FW_NORMAL) } else { (w!("Segoe UI Variable Display"), FW_SEMIBOLD) };
    unsafe { CreateFontW(-px, 0, 0, 0, weight.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face) }
}

/// Width of the mark beside the text: the dot, or a prayer's mosque.
fn mark_px(font_px: i32, prayer: bool) -> i32 {
    if prayer { font_px * 5 / 4 } else { font_px / 2 }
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
            // Windows can paint this window before the first notice; DrawTextW faults on an empty buffer.
            #[allow(static_mut_refs)]
            let mut t = TEXT.clone();
            let arabic = PRAYER && notice::is_rtl(&String::from_utf16_lossy(&t));
            // The accent dot, or the mosque.
            let dot = mark_px(font_px, PRAYER);
            let acc = CreateSolidBrush(ACCENT);
            let null_pen = GetStockObject(NULL_PEN);
            SelectObject(hdc, acc.into());
            SelectObject(hdc, null_pen);
            let cy = rc.bottom / 2;
            if PRAYER {
                let mix = |a: u32, b: u32, g: u8| (a * (255 - g as u32) + b * g as u32) / 255;
                if let Ok(mut dib) = Dib::new(dot, dot) {
                    for (p, g) in dib.px().iter_mut().zip(notice::mosque(dot).a) {
                        *p = [16, 8, 0].map(|s| mix(BG.0 >> s & 255, notice::GOLD >> s & 255, g) << s).iter().sum();
                    }
                    let _ = BitBlt(hdc, if arabic { rc.right - pad - dot } else { pad }, cy - dot / 2, dot, dot, Some(dib.hdc), 0, 0, SRCCOPY);
                }
            } else {
                let _ = Ellipse(hdc, pad, cy - dot / 2, pad + dot, cy + dot / 2 + 1);
            }
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(bg.into());
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(acc.into());
            // The text, after the dot.
            let f = font(font_px, arabic);
            let old = SelectObject(hdc, f.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x00F2F2F2));
            let mut text_rc = RECT { left: pad + dot + pad / 2, right: rc.right - pad, ..rc };
            if arabic {
                (text_rc.left, text_rc.right) = (pad, rc.right - pad - dot - pad / 2);
            }
            if !t.is_empty() {
                if t.contains(&NEWLINE) {
                    // DT_VCENTER is for one line only: centre the two lines by their height.
                    let mut size = text_rc;
                    let lines_h = DrawTextW(hdc, &mut t, &mut size, DT_LEFT | DT_NOPREFIX | DT_CALCRECT);
                    text_rc.top = (rc.bottom - lines_h) / 2;
                    DrawTextW(hdc, &mut t, &mut text_rc, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
                } else {
                    DrawTextW(hdc, &mut t, &mut text_rc, if arabic { DT_RIGHT | DT_RTLREADING } else { DT_LEFT } | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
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
            show_asked();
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

    /// Shows a notice near the bottom centre of `monitor` for `ms`, in look `style` (an index
    /// into `notice::STYLES`).
    pub fn show(&self, n: &Notice, style: u32, monitor: RECT, dpi: u32, ms: u32) {
        if style == 0 {
            close_painted();
            self.show_classic(n, monitor, dpi, ms);
            return;
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_HIDE);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        if show_painted(n, style, monitor, dpi, ms, false).is_err() {
            self.show_classic(n, monitor, dpi, ms);
        }
    }

    /// Shows a notice with buttons and keeps it there; `on` gets the index of the one pressed (not
    /// the cross). False when it can't be shown.
    pub fn ask(&self, n: &Notice, style: u32, monitor: RECT, dpi: u32, on: fn(usize)) -> bool {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_HIDE);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        // The classic pill has no buttons; the solid capsule is the look nearest to it.
        let style = if style == 0 { CAPSULE } else { style };
        ASKED.with(|a| *a.borrow_mut() = Some(Asked { n: n.clone(), style, monitor, dpi, on, since: now_ticks(), seen: None }));
        show_asked()
    }

    /// Takes the question off the screen: it was answered elsewhere, or no longer holds.
    pub fn unask(&self) {
        if ASKED.with(|a| a.borrow_mut().take()).is_some() && PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.asks)) {
            close_painted();
        }
    }

    /// The pill: the notice's text near the bottom centre of `monitor` (work-area coordinates), as wide as
    /// the text needs (up to most of the monitor). Always the same height: long text gets two
    /// lines in a smaller font instead.
    fn show_classic(&self, n: &Notice, monitor: RECT, dpi: u32, ms: u32) {
        let (text, prayer) = (n.text.as_str(), n.glyph == notice::glyph::MOSQUE);
        let scale = |v: i32| v * dpi as i32 / 96;
        let (mut font_px, pad, h) = (scale(42), scale(48), scale(112));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let measure = |font_px: i32, t: &[u16]| unsafe {
            let hdc = GetDC(Some(self.hwnd));
            let f = font(font_px, prayer && n.rtl());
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
        let dot = mark_px(font_px, prayer);
        let max_w = (monitor.right - monitor.left) * 3 / 4;
        let w = (pad + dot + pad / 2 + text_w + pad).clamp(scale(320), max_w);
        let x = monitor.left + (monitor.right - monitor.left - w) / 2;
        let y = monitor.bottom - h - scale(96);
        unsafe {
            TEXT = wide;
            FONT_PX = font_px;
            PAD_PX = pad;
            PRAYER = prayer;
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, h, h);
            let _ = SetWindowRgn(self.hwnd, Some(rgn), false);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
            SetTimer(Some(self.hwnd), TIMER_HIDE, ms, None);
        }
    }
}

/// Index of the capsule in `notice::STYLES`.
const CAPSULE: u32 = 4;
/// How long a question stays once someone is at the PC, and how often that is looked at.
const SEEN_MS: u32 = 20_000;
const LOOK_MS: u32 = 2000;

/// The question on screen, or waiting for another notice to leave.
struct Asked {
    n: Notice,
    style: u32,
    monitor: RECT,
    dpi: u32,
    on: fn(usize),
    /// When it first showed, and when the keyboard or mouse was first used after that.
    since: u32,
    seen: Option<u32>,
}

thread_local! {
    static ASKED: RefCell<Option<Asked>> = const { RefCell::new(None) };
}

fn now_ticks() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount() }
}

/// (Re)shows the question, if there is one. False when there is none or it can't be painted.
fn show_asked() -> bool {
    let Some((n, style, monitor, dpi)) = ASKED.with(|a| a.borrow().as_ref().map(|a| (a.n.clone(), a.style, a.monitor, a.dpi))) else { return false };
    if PAINTED.with(|p| p.borrow().is_none()) {
        // A notice that has just closed is still on screen until the next frame, and would end up
        // in the picture behind this one.
        unsafe {
            let _ = DwmFlush();
            let _ = DwmFlush();
        }
    }
    let shown = show_painted(&n, style, monitor, dpi, LOOK_MS, true).is_ok();
    if !shown {
        ASKED.with(|a| a.borrow_mut().take());
    }
    shown
}

/// Has the question been up long enough? It waits for someone who is away, but not for one in a
/// full-screen game or film: that one is there, and the question lies over it.
fn asked_long_enough() -> bool {
    let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    ASKED.with(|a| {
        let mut a = a.borrow_mut();
        let Some(a) = a.as_mut() else { return true };
        let used = !known || last.dwTime.wrapping_sub(a.since) as i32 > 0;
        if a.seen.is_none() && (used || crate::layout_fix::foreground_is_fullscreen()) {
            a.seen = Some(now_ticks());
        }
        a.seen.is_some_and(|t| now_ticks().wrapping_sub(t) >= SEEN_MS)
    })
}

/// The painted notice on screen now.
struct Painted {
    hwnd: HWND,
    /// It is the question: it has buttons and takes the mouse.
    asks: bool,
    /// The screen behind it and the screen point of that picture's corner. Kept while the window
    /// shows, so a notice that follows at once doesn't photograph the one before it.
    behind: Scene,
    area: RECT,
    monitor: RECT,
    laid: notice::Laid,
    /// Where the finished notice's picture goes.
    at: POINT,
    scale: f32,
    shown: Instant,
    leaving: Option<Instant>,
}

thread_local! {
    static PAINTED: RefCell<Option<Painted>> = const { RefCell::new(None) };
}

const TIMER_MOVE: usize = 8;
/// How long the glass takes to form and to go.
const COME_MS: f32 = 260.0;
const GO_MS: f32 = 150.0;

impl Painted {
    /// Paints the notice as it is at this moment. True while it is still moving.
    fn frame(&self) -> windows::core::Result<bool> {
        let part = |t: Instant, ms: f32| (t.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0);
        let (come, go) = if moves() { (part(self.shown, COME_MS), self.leaving.map_or(0.0, |t| part(t, GO_MS))) } else { (1.0, 0.0) };
        // Quick at first, then settling.
        let come = 1.0 - (1.0 - come).powi(3);
        let y = self.at.y + ((1.0 - come) * 18.0 * self.scale) as i32 + (go * go * 10.0 * self.scale) as i32;
        let there = come * (1.0 - go);
        let pic = notice::paint(&self.laid, &self.behind, self.at.x - self.area.left, y - self.area.top, 0.25 + 0.75 * there);
        put(self.hwnd, &pic, self.at.x, y, ((there * 1.6).min(1.0) * 255.0) as u8)?;
        Ok(come < 1.0 || self.leaving.is_some())
    }
}

/// Windows' own setting for animations (Accessibility > Visual effects).
fn moves() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    on.as_bool()
}

unsafe extern "system" fn painted_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wp.0 == TIMER_HIDE => {
            let asks = PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.asks && p.leaving.is_none()));
            if asks {
                // The timer goes on until someone has had the time to see it.
                if !asked_long_enough() {
                    return LRESULT(0);
                }
                ASKED.with(|a| a.borrow_mut().take());
            }
            let _ = KillTimer(Some(hwnd), TIMER_HIDE);
            if moves() {
                PAINTED.with(|p| p.borrow_mut().iter_mut().for_each(|p| p.leaving = Some(Instant::now())));
                SetTimer(Some(hwnd), TIMER_MOVE, 10, None);
            } else {
                close_painted();
                show_asked();
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_MOVE => {
            let gone = PAINTED.with(|p| p.borrow().as_ref().and_then(|p| p.leaving).is_some_and(|t| t.elapsed().as_secs_f32() * 1000.0 >= GO_MS));
            if gone {
                close_painted();
                show_asked();
            } else if !PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.frame().unwrap_or(false))) {
                let _ = KillTimer(Some(hwnd), TIMER_MOVE);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            set_hover(button_under(lp));
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut tme);
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            set_hover(None);
            LRESULT(0)
        }
        WM_SETCURSOR if PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.laid.hover.is_some())) => {
            SetCursor(LoadCursorW(None, IDC_HAND).ok());
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            if let Some(i) = button_under(lp) {
                let asked = ASKED.with(|a| a.borrow_mut().take());
                close_painted();
                if let Some(a) = asked.filter(|a| i < a.n.actions.len()) {
                    (a.on)(i);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// The question's button at a mouse message's point.
fn button_under(lp: LPARAM) -> Option<usize> {
    let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32);
    PAINTED.with(|p| {
        let p = p.borrow();
        let p = p.as_ref().filter(|p| p.asks && p.leaving.is_none())?;
        let m = notice::margin(p.scale);
        p.laid.button_at(x - m, y - m)
    })
}

fn set_hover(to: Option<usize>) {
    let changed = PAINTED.with(|p| p.borrow_mut().as_mut().filter(|p| p.asks && p.laid.hover != to).map(|p| p.laid.hover = to)).is_some();
    if changed {
        PAINTED.with(|p| p.borrow().as_ref().map(|p| p.frame()));
    }
}

/// Closes the painted notice and frees its picture.
fn close_painted() {
    let old = PAINTED.with(|p| p.borrow_mut().take());
    if let Some(p) = old {
        unsafe {
            let _ = DestroyWindow(p.hwnd);
        }
    }
}

fn show_painted(n: &Notice, style: u32, monitor: RECT, dpi: u32, ms: u32, asks: bool) -> windows::core::Result<()> {
    let scale = dpi as f32 / 96.0;
    let s = |v: i32| v * dpi as i32 / 96;
    let mon_w = monitor.right - monitor.left;
    let laid = notice::layout(style, n, scale, mon_w * 3 / 4, &mut text_mask);
    let m = notice::margin(scale);
    let at = POINT { x: monitor.left + (mon_w - laid.w) / 2 - m, y: monitor.bottom - laid.h - s(96) - m };
    // The screen the glass can show: around the notice, as far as its edge bends the light. A
    // little wider, so the next message mostly fits in it too.
    let need = RECT { left: at.x, top: at.y, right: at.x + laid.w + 2 * m, bottom: at.y + laid.h + 2 * m };
    let fits = |p: &Painted| p.monitor == monitor && p.area.left <= need.left && p.area.top <= need.top && p.area.right >= need.right;
    // One that takes the mouse and one that doesn't are different windows.
    if PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| !fits(p) || p.asks != asks)) {
        close_painted();
        // Until the next frame the old notice is still in a picture of the screen.
        unsafe {
            let _ = DwmFlush();
            let _ = DwmFlush();
        }
    }
    let known = PAINTED.with(|p| {
        let mut p = p.borrow_mut();
        let Some(p) = p.as_mut() else { return None };
        // In place, whether it stood still or was already on its way out.
        if p.leaving.take().is_some() {
            p.shown = Instant::now() - Duration::from_millis(120);
        }
        p.at = at;
        Some(p.hwnd)
    });
    let hwnd = match known {
        Some(h) => {
            PAINTED.with(|p| p.borrow_mut().as_mut().unwrap().laid = laid);
            h
        }
        None => {
            let wide = (need.right - need.left).max(s(760)).min(mon_w) / 2;
            let mid = (monitor.left + monitor.right) / 2;
            let area = RECT { left: mid - wide, top: need.top.min(monitor.bottom - s(420)), right: mid + wide, bottom: need.bottom + s(24) };
            let (cw, ch) = ((area.right - area.left) / CELL, (area.bottom - area.top) / CELL);
            let behind = grab(area, CELL).and_then(|px| Scene::new(cw, ch, CELL, &px, notice::BLUR * scale)).unwrap_or_else(|| Scene::plain(0x202126));
            let hwnd = unsafe {
                let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
                let wc = WNDCLASSW { lpfnWndProc: Some(painted_proc), hInstance: hinst, lpszClassName: w!("LiteTrayNotice"), ..Default::default() };
                RegisterClassW(&wc);
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | if asks { WINDOW_EX_STYLE(0) } else { WS_EX_TRANSPARENT },
                    w!("LiteTrayNotice"),
                    PCWSTR::null(),
                    WS_POPUP,
                    at.x, at.y, 10, 10, None, None, Some(hinst), None,
                )?
            };
            PAINTED.with(|p| *p.borrow_mut() = Some(Painted { hwnd, asks, behind, area, monitor, laid, at, scale, shown: Instant::now(), leaving: None }));
            hwnd
        }
    };
    if let Err(e) = PAINTED.with(|p| p.borrow().as_ref().unwrap().frame()) {
        close_painted();
        return Err(e);
    }
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        SetTimer(Some(hwnd), TIMER_MOVE, 10, None);
        SetTimer(Some(hwnd), TIMER_HIDE, ms, None);
    }
    Ok(())
}

/// One pixel of the picture behind a notice stands for this many screen pixels each way.
const CELL: i32 = 2;

/// A 32-bit picture GDI can draw into, freed when it goes.
struct Dib {
    hdc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    len: usize,
}

impl Dib {
    fn new(w: i32, h: i32) -> windows::core::Result<Dib> {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) => Ok(Dib { hdc, bmp, old: SelectObject(hdc, bmp.into()), bits: bits as *mut u32, len: (w * h) as usize }),
                Err(e) => {
                    let _ = DeleteDC(hdc);
                    Err(e)
                }
            }
        }
    }

    /// Its pixels (0x00RRGGBB, top row first).
    fn px(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.len)
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.hdc);
        }
    }
}

/// A part of the screen shrunk by `cell` each way (0x00RRGGBB, top row first). None when it can't
/// be read.
pub fn grab(r: RECT, cell: i32) -> Option<Vec<u32>> {
    let (w, h) = ((r.right - r.left) / cell, (r.bottom - r.top) / cell);
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut dib = Dib::new(w, h).ok()?;
    unsafe {
        let screen = GetDC(None);
        SetStretchBltMode(dib.hdc, HALFTONE);
        let _ = SetBrushOrgEx(dib.hdc, 0, 0, None);
        let ok = StretchBlt(dib.hdc, 0, 0, w, h, Some(screen), r.left, r.top, w * cell, h * cell, SRCCOPY);
        ReleaseDC(None, screen);
        if !ok.as_bool() {
            return None;
        }
    }
    Some(dib.px().to_vec())
}

/// Puts a finished picture in a layered window, edges and shadow included, `alpha` of it.
fn put(hwnd: HWND, pic: &notice::Picture, x: i32, y: i32, alpha: u8) -> windows::core::Result<()> {
    let mut dib = Dib::new(pic.w, pic.h)?;
    dib.px().copy_from_slice(&pic.px);
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    let (to, size, from) = (POINT { x, y }, SIZE { cx: pic.w, cy: pic.h }, POINT::default());
    unsafe { UpdateLayeredWindow(hwnd, None, Some(&to), Some(&size), Some(dib.hdc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA) }
}

/// Draws a text white on black; how bright each pixel gets is how much the text covers it.
fn text_mask(face: Face, px: i32, text: &str, max_w: i32, max_lines: i32) -> Mask {
    if face == Face::Icon && text.starts_with(notice::glyph::MOSQUE) {
        return notice::mosque(px * 6 / 5);
    }
    let arabic = face != Face::Icon && notice::is_rtl(text);
    let (name, weight) = match face {
        // The countdowns' own Arabic face; Segoe UI Variable has no Arabic.
        _ if arabic => (crate::taskbar::arabic_face(), FW_NORMAL),
        Face::Icon => (w!("Segoe Fluent Icons"), FW_NORMAL),
        Face::Regular => (w!("Segoe UI Variable Text"), FW_NORMAL),
        Face::Semibold => (w!("Segoe UI Variable Display"), FW_SEMIBOLD),
        Face::Bold => (w!("Segoe UI Variable Display"), FW_BOLD),
    };
    let mut t: Vec<u16> = text.encode_utf16().collect();
    if t.is_empty() || max_w <= 0 {
        return Mask::default();
    }
    unsafe {
        let f = CreateFontW(-px, 0, 0, 0, weight.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, name);
        let mut flags = DT_NOPREFIX | DT_END_ELLIPSIS;
        flags |= if max_lines == 1 { DT_SINGLELINE } else { DT_WORDBREAK | DT_EDITCONTROL };
        // The ring look centres its lines; the others start them at the text's own side.
        if max_lines == 3 {
            flags |= DT_CENTER;
        }
        if notice::is_rtl(text) {
            flags |= DT_RTLREADING;
            if max_lines != 3 {
                flags |= DT_RIGHT;
            }
        }
        // Measure on a throwaway DC first.
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, f.into());
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let mut rc = RECT { left: 0, top: 0, right: max_w, bottom: 0 };
        DrawTextW(dc, &mut t.clone(), &mut rc, flags | DT_CALCRECT);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let w = rc.right.clamp(1, max_w);
        let line_h = rc.bottom.clamp(1, tm.tmHeight * max_lines);
        // Room for letters that hang below the line (Arabic from a fallback font).
        let h = line_h + if face == Face::Icon { 0 } else { px / 4 };
        let mut a = Vec::new();
        if let Ok(mut dib) = Dib::new(w, h) {
            let old = SelectObject(dib.hdc, f.into());
            SetBkMode(dib.hdc, TRANSPARENT);
            SetTextColor(dib.hdc, COLORREF(0x00FFFFFF));
            let mut rc = RECT { left: 0, top: 0, right: w, bottom: line_h };
            DrawTextW(dib.hdc, &mut t, &mut rc, flags | if line_h < h && max_lines == 1 { DT_NOCLIP } else { DRAW_TEXT_FORMAT(0) });
            SelectObject(dib.hdc, old);
            a = dib.px().iter().map(|p| (p >> 8 & 255) as u8).collect();
        }
        let _ = DeleteObject(f.into());
        if a.is_empty() {
            return Mask::default();
        }
        Mask { w, h, line_h, a }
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
