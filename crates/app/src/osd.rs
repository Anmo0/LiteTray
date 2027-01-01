//! On-screen notices, on the notice monitor, in the look and the place picked in
//! Settings > Customise. They are painted by `litetray_core::notice` into a window that exists only
//! while a notice shows.
//! A notice never activates or takes focus and ignores the mouse, so a full-screen game on
//! the primary screen is never disturbed.
//!
//! One kind asks something (`Osd::ask`): it has buttons, and it stays until it is answered or its
//! reader has been at the PC long enough to see it. Any other notice that comes meanwhile shows
//! for its own time and then gives the place back. It never takes the focus either.

use crate::live_glass::Pane;
use litetray_core::glass::{Clear, Rgb};
use litetray_core::notice::{self, Face, Mask, Notice};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, TrackMouseEvent, LASTINPUTINFO, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_HIDE: usize = 7;
/// How long one stays that only shows itself in Settings. The others' times are the user's
/// (`litetray_core::custom::Messages`).
pub const LOOK_MS: u32 = 2500;

/// Where notices show, and in which look.
#[derive(Clone, Copy)]
pub struct Spot {
    /// An index into `notice::STYLES`.
    pub style: u32,
    /// An index into `custom::PLACES`.
    pub place: u8,
    /// The work area and scale of their monitor.
    pub work: RECT,
    pub dpi: u32,
}

/// Shows the notices. It holds nothing itself: what is on screen is kept with its window.
pub struct Osd(());

impl Osd {
    pub fn new() -> windows::core::Result<Self> {
        Ok(Self(()))
    }

    /// Shows a notice for `ms`.
    pub fn show(&self, n: &Notice, spot: Spot, ms: u32) {
        if let Err(e) = show_painted(n, spot, ms, false) {
            crate::paths::log(&format!("notice not shown: {e}"));
        }
    }

    /// Shows a notice with buttons and keeps it there; `on` gets the index of the one pressed (not
    /// the cross). Once someone is at the PC it stays for `stays` ms. False when it can't be shown.
    pub fn ask(&self, n: &Notice, spot: Spot, stays: u32, on: fn(usize)) -> bool {
        ASKED.with(|a| *a.borrow_mut() = Some(Asked { n: n.clone(), spot, stays, on, since: now_ticks(), seen: None }));
        show_asked()
    }

    /// Takes the question off the screen: it was answered elsewhere, or no longer holds.
    pub fn unask(&self) {
        if ASKED.with(|a| a.borrow_mut().take()).is_some() && PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.asks)) {
            close_painted();
        }
    }
}

thread_local! {
    /// The glass picked in Settings: how see-through, and its colour.
    static GLASS: Cell<(Clear, Option<Rgb>)> = const { Cell::new((Clear::DESIGNED, None)) };
}

/// Notices are of this glass from now on, the one on screen too.
pub fn dress(clear: Clear, tint: Option<Rgb>) {
    if GLASS.replace((clear, tint)) == (clear, tint) {
        return;
    }
    PAINTED.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut().filter(|p| p.laid.glass) {
            (p.laid.clear, p.laid.glass_tint) = (clear, tint);
            let mut pic = notice::paint(&p.laid);
            if p.upload(&mut pic).is_ok() {
                if let Some(g) = &mut p.glass {
                    g.look_through(clear.lens(!p.laid.light));
                }
                let _ = p.frame();
            }
        }
    });
}

/// How often it is looked at whether someone has seen the question.
const SEEN_MS: u32 = 2000;

/// The question on screen, or waiting for another notice to leave.
struct Asked {
    n: Notice,
    spot: Spot,
    /// How long it stays once someone is at the PC.
    stays: u32,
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
    let Some((n, spot)) = ASKED.with(|a| a.borrow().as_ref().map(|a| (a.n.clone(), a.spot))) else { return false };
    let shown = show_painted(&n, spot, SEEN_MS, true).is_ok();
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
        a.seen.is_some_and(|t| now_ticks().wrapping_sub(t) >= a.stays)
    })
}

/// The painted notice on screen now.
struct Painted {
    hwnd: HWND,
    /// It is the question: it has buttons and takes the mouse.
    asks: bool,
    /// The live glass under it. None for a solid look, or when Windows has none to give.
    glass: Option<Pane>,
    laid: notice::Laid,
    /// Persistent layered DIB section (reused across all animation frames without reallocating).
    dib: Option<Dib>,
    dib_size: (i32, i32),
    /// Cached Windows client-area-animation setting, refreshed on `WM_SETTINGCHANGE`.
    animate: bool,
    /// Where the finished notice's picture goes.
    at: POINT,
    /// It stands at the top of the screen, and so comes down to its place instead of up.
    from_top: bool,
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
    /// Uploads `pic` into the persistent DIB (reallocating only when dimensions change), then frees
    /// the temporary CPU pixel vector.
    fn upload(&mut self, pic: &mut notice::Picture) -> windows::core::Result<()> {
        if self.dib.is_none() || self.dib_size != (pic.w, pic.h) {
            self.dib = None;
            let mut dib = Dib::new(pic.w, pic.h)?;
            dib.px().fill(0);
            self.dib = Some(dib);
            self.dib_size = (pic.w, pic.h);
        }
        if let Some(dib) = &mut self.dib {
            dib.px().copy_from_slice(&pic.px);
            unsafe {
                let _ = GdiFlush();
            }
        }
        pic.px.clear();
        pic.px.shrink_to_fit();
        Ok(())
    }

    /// Puts the notice where it is at this moment. True while it is still moving.
    fn frame(&mut self) -> windows::core::Result<bool> {
        let part = |t: Instant, ms: f32| (t.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0);
        let (come, go) = if self.animate { (part(self.shown, COME_MS), self.leaving.map_or(0.0, |t| part(t, GO_MS))) } else { (1.0, 0.0) };
        // Quick at first, then settling.
        let come = 1.0 - (1.0 - come).powi(3);
        let way = ((1.0 - come) * 18.0 * self.scale) as i32 + (go * go * 10.0 * self.scale) as i32;
        let y = self.at.y + if self.from_top { -way } else { way };
        let there = (come * (1.0 - go) * 1.6).min(1.0);
        if let Some(dib) = &self.dib {
            put_dib(self.hwnd, dib, self.dib_size.0, self.dib_size.1, self.at.x, y, (there * 255.0) as u8)?;
        }
        if let Some(g) = &mut self.glass {
            let m = notice::margin(self.scale);
            g.place(self.hwnd, self.at.x + m, y + m, (self.laid.w, self.laid.h), self.laid.radius, there)?;
        }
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
            let animate = PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.animate));
            if animate {
                PAINTED.with(|p| p.borrow_mut().iter_mut().for_each(|p| p.leaving = Some(Instant::now())));
                SetTimer(Some(hwnd), TIMER_MOVE, 10, None);
            } else {
                close_painted();
                show_asked();
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            let m = moves();
            PAINTED.with(|p| {
                if let Some(p) = p.borrow_mut().as_mut() {
                    p.animate = m;
                }
            });
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_TIMER if wp.0 == TIMER_MOVE => {
            let gone = PAINTED.with(|p| p.borrow().as_ref().and_then(|p| p.leaving).is_some_and(|t| t.elapsed().as_secs_f32() * 1000.0 >= GO_MS));
            if gone {
                close_painted();
                show_asked();
            } else if !PAINTED.with(|p| p.borrow_mut().as_mut().is_some_and(|p| p.frame().unwrap_or(false))) {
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
    PAINTED.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut().filter(|p| p.asks && p.laid.hover != to) {
            p.laid.hover = to;
            let mut pic = notice::paint(&p.laid);
            if p.upload(&mut pic).is_ok() {
                let _ = p.frame();
            }
        }
    });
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

fn show_painted(n: &Notice, spot: Spot, ms: u32, asks: bool) -> windows::core::Result<()> {
    let Spot { style, place, work, dpi } = spot;
    let scale = dpi as f32 / 96.0;
    let wide = work.right - work.left;
    let mut laid = notice::layout(style, n, scale, wide * 3 / 4, &mut text_mask);
    // Light or dark with the rest of the app.
    laid.light = crate::sys::light_apps();
    (laid.clear, laid.glass_tint) = GLASS.get();
    let lens = laid.clear.lens(!laid.light);
    let m = notice::margin(scale);
    let (x, y) = litetray_core::placement::notice((laid.w, laid.h), (work.left, work.top, work.right, work.bottom), place, scale);
    let (at, from_top) = (POINT { x: x - m, y: y - m }, place < 3);
    // One that takes the mouse and one that doesn't are different windows; so are glass and solid.
    if PAINTED.with(|p| p.borrow().as_ref().is_some_and(|p| p.asks != asks || p.laid.glass != laid.glass || p.laid.radius != laid.radius)) {
        close_painted();
    }
    let hwnd = match PAINTED.with(|p| p.borrow().as_ref().map(|p| p.hwnd)) {
        Some(h) => {
            // In place, whether it stood still or was already on its way out.
            let animate = moves();
            let uploaded = PAINTED.with(|p| {
                let mut p = p.borrow_mut();
                let p = p.as_mut().unwrap();
                if p.leaving.take().is_some() {
                    p.shown = Instant::now() - Duration::from_millis(120);
                }
                laid.solid = p.glass.is_none();
                if let Some(g) = &mut p.glass {
                    g.look_through(lens);
                }
                let mut pic = notice::paint(&laid);
                (p.laid, p.at, p.from_top, p.scale, p.animate) = (laid, at, from_top, scale, animate);
                p.upload(&mut pic)
            });
            if let Err(e) = uploaded {
                close_painted();
                return Err(e);
            }
            h
        }
        None => {
            let glass = if laid.glass { Pane::new(lens).map_err(|e| crate::paths::log(&format!("no live glass: {e}"))).ok() } else { None };
            laid.solid = glass.is_none();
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
            let mut pic = notice::paint(&laid);
            let mut painted = Painted { hwnd, asks, glass, laid, dib: None, dib_size: (0, 0), animate: moves(), at, from_top, scale, shown: Instant::now(), leaving: None };
            if let Err(e) = painted.upload(&mut pic) {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
            PAINTED.with(|p| *p.borrow_mut() = Some(painted));
            hwnd
        }
    };
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
    }
    // After the notice is on top, as its glass goes right under it.
    if let Err(e) = PAINTED.with(|p| p.borrow_mut().as_mut().unwrap().frame()) {
        close_painted();
        return Err(e);
    }
    unsafe {
        SetTimer(Some(hwnd), TIMER_MOVE, 10, None);
        SetTimer(Some(hwnd), TIMER_HIDE, ms, None);
    }
    Ok(())
}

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

/// Puts an already-uploaded DIB in a layered window, edges and shadow included, `alpha` of it.
fn put_dib(hwnd: HWND, dib: &Dib, w: i32, h: i32, x: i32, y: i32, alpha: u8) -> windows::core::Result<()> {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    let (to, size, from) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT::default());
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
