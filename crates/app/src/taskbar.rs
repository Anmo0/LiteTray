//! Battery strip inside the taskbars (the primary one and each secondary one, e.g. on the
//! ZOWIE), at their far left, left of Start: per device a device glyph, a battery glyph and the
//! percentage, like Windows' own battery readout; then the next prayer and the time left to
//! it; then, when it's on, the Pomodoro timer. Each group is a button with its own hover
//! highlight: a click opens the battery card or the prayer card above the strip that was
//! clicked, or starts/pauses the Pomodoro; a right-click on the Pomodoro stops it, and holding the left
//! button down on it opens its controls. Each item
//! carries its own text size, so the countdowns can be drawn larger than the battery levels.
//!
//! Each strip is a layered child of its taskbar window, so it hides with the taskbar (a
//! full-screen game) and needs no topmost fight. A child of another process's window shares
//! that thread's input queue, so the strips run on their own small thread: if the UI thread is
//! busy, the taskbar never waits on it. Explorer restarts and monitor changes destroy or add
//! taskbars. The main window hears about those (TaskbarCreated, a display change, the work area
//! changing) and calls `Strip::recheck`, which looks again a few times over the next seconds
//! (Explorer brings secondary taskbars up a little after the primary one), and so does losing a
//! strip with its taskbar. A check every five minutes catches anything missed, and nothing runs
//! while the strip has no items.
//!
//! Arabic countdowns are drawn in a face of their own (`ARABIC_FONT`): Segoe UI Variable has no
//! Arabic, and what GDI put in its place was hinted for old screens, with jagged, cramped letters.

use litetray_core::readout::{arabic_pieces, Piece};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// Segoe Fluent Icons code point for the device (mouse, headphones).
    pub device: char,
    /// Segoe Fluent Icons battery glyph (none for the prayer readout).
    pub battery: Option<char>,
    pub text: String,
    /// 0xRRGGBB for the battery glyph (white, red when low, green when charging).
    pub tint: u32,
    /// Items of one group share a hover highlight and a click.
    pub group: u8,
    /// Text size in px at 100% scaling: TEXT_PX for the batteries, larger for countdowns
    /// (drawn semibold when larger, so they read at a glance).
    pub text_px: u8,
    /// Numbers alone ("24:59") in the Arabic countdowns' face too, to match them.
    pub arabic: bool,
}

pub const GROUP_BATTERIES: u8 = 0;
pub const GROUP_PRAYER: u8 = 1;
pub const GROUP_POMODORO: u8 = 2;
/// Added to the group in a click's lParam when it was the right button.
pub const RIGHT_CLICK: isize = 0x100;
/// Added when the left button was held down; the middle of the group, in pixels from the strip's
/// left edge, is in the bits from 16 up.
pub const LONG_PRESS: isize = 0x200;
/// How long the button is held for that. Longer than a slow click, short enough not to wait for.
pub const LONG_PRESS_MS: u32 = 500;
/// Alone with the group: the mouse rests on it, and a click may follow.
pub const HOVER: isize = 0x400;
const HOVER_MS: u32 = 60;
const TIMER_HOLD: usize = 1;
const TIMER_HOVER: usize = 2;
/// The battery percentages' text size (like Windows' own clock).
pub const TEXT_PX: u8 = 12;
/// `device` value that draws a minaret (Segoe Fluent Icons has none) instead of a glyph.
pub const MINARET: char = '\0';

/// Is (u, v) inside the minaret? u: 0..1 across, v: 0..1 top to bottom.
fn minaret_at(u: f32, v: f32) -> bool {
    let dx = (u - 0.5).abs();
    let circle = |cx: f32, cy: f32, r: f32| (u - cx).powi(2) + (v - cy).powi(2) <= r * r;
    // Crescent on the finial.
    let crescent = circle(0.5, 0.075, 0.075) && !circle(0.56, 0.05, 0.065);
    let pole = dx < 0.035 && (0.13..0.22).contains(&v);
    let cone = (0.2..0.38).contains(&v) && dx < 0.05 + (v - 0.2) / 0.18 * 0.17;
    let balcony = (0.38..0.45).contains(&v) && dx < 0.34;
    let shaft = (0.45..0.93).contains(&v) && dx < 0.19;
    let ring = (0.63..0.68).contains(&v) && dx < 0.27;
    let base = (0.92..1.0).contains(&v) && dx < 0.32;
    crescent || pole || cone || balcony || shaft || ring || base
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

/// Thread message: taskbars may have come or gone, look again soon.
const WM_RECHECK: u32 = WM_APP + 1;
/// After a recheck: look again after each of these waits (ms), then fall back to `STEADY_MS`.
const BURST_MS: [u32; 4] = [500, 1500, 4000, 8000];
/// The slow fallback check while the strip shows something.
const STEADY_MS: u32 = 300_000;

impl Strip {
    pub fn set(&self, items: Vec<Item>) {
        let _ = self.tx.send(items);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
        }
    }

    /// Explorer restarted or the displays changed: re-attach and re-place the strips.
    pub fn recheck(&self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_RECHECK, WPARAM(0), LPARAM(0));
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

/// Persistent 32-bit DIB section owned by a taskbar strip (recreated only when its size changes).
struct StripDib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl StripDib {
    unsafe fn new(w: i32, h: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(None);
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
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) => {
                let old = SelectObject(dc, bmp.into());
                Some(Self { dc, bmp, old, bits: bits as *mut u32, w, h })
            }
            Err(_) => {
                let _ = DeleteDC(dc);
                None
            }
        }
    }

    unsafe fn px(&mut self) -> &mut [u32] {
        std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
    }
}

impl Drop for StripDib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct One {
    parent: HWND,
    hwnd: HWND,
    /// The group under the mouse: one highlight behind all of its items.
    hover: Option<u8>,
    /// The left button is down on this group, and nothing has come of it yet.
    pressed: Option<u8>,
    /// (group, left, right) of each group as last drawn, for hover and clicks.
    ranges: Vec<(u8, i32, i32)>,
    /// The taskbar's scale and height it was drawn for.
    drawn: (u32, i32),
    /// Reusable DIB section for UpdateLayeredWindow.
    dib: Option<StripDib>,
}

/// The scale and height of a taskbar.
unsafe fn shape(parent: HWND) -> (u32, i32) {
    let mut r = RECT::default();
    let _ = GetWindowRect(parent, &mut r);
    (GetDpiForWindow(parent).max(96), r.bottom - r.top)
}

impl One {
    fn group_at(&self, x: i32) -> Option<u8> {
        self.ranges.iter().find(|(_, l, r)| x >= *l && x < *r).map(|g| g.0)
    }
}

struct State {
    strips: Vec<One>,
    items: Vec<Item>,
    notify: HWND,
    click_msg: u32,
    hinst: HINSTANCE,
    /// The thread timer's id (0: none running).
    timer: usize,
    /// Index into `BURST_MS` of the next wait, or `BURST_MS.len()` when back to the slow check.
    burst: usize,
    /// (dpi, text px, text font) and (dpi, icon font): made once and kept, instead of fonts
    /// created and deleted on every redraw. A PC has one or two DPIs and the strip two or three
    /// text sizes, so this stays tiny.
    fonts: Vec<(i32, u8, HFONT)>,
    icon_fonts: Vec<(i32, HFONT)>,
    /// (dpi, text px, the Arabic face at `OVER` times that size).
    arabic_fonts: Vec<(i32, u8, HFONT)>,
    /// Arabic texts as drawn, for (dpi, text px, light): the Pomodoro counts every second, and the
    /// prayer countdown beside it needn't be drawn again for that.
    pictures: Vec<((i32, u8, bool, String), std::rc::Rc<Drawn>)>,
    parts: Vec<Part>,
    /// The glyphs and other texts on the taskbars now, as drawn.
    cells: Vec<Cell>,
    /// The taskbar is light, so what is on it is drawn dark.
    light: bool,
}

/// The Arabic letters and digits of IBM Plex Sans Arabic, medium (THIRD_PARTY.md): open, even
/// letters that stay clear at 12 to 18 px, and digits that are all equally wide, so the text
/// stands still while it counts down.
static ARABIC_FONT: &[u8] = include_bytes!("../fonts/litetray_arabic.ttf");

/// The name of that face for GDI, loaded on first use. Private to this process, and gone with it.
pub fn arabic_face() -> PCWSTR {
    static LOADED: std::sync::Once = std::sync::Once::new();
    LOADED.call_once(|| unsafe {
        let count = 0u32;
        let _ = AddFontMemResourceEx(ARABIC_FONT.as_ptr() as _, ARABIC_FONT.len() as u32, None, &count);
    });
    w!("LiteTray Arabic")
}

/// Height of its digits, as a share of the text size.
const ARABIC_DIGITS: f32 = 0.698;
/// Arabic text is drawn this many times larger and averaged down: every edge comes out smooth,
/// where GDI's own small text would be bent to the pixel grid.
const OVER: i32 = 8;

/// Text as coverage, 0 to 255, `w` pixels to a row.
struct Drawn {
    w: i32,
    h: i32,
    /// The row the letters stand on.
    base: i32,
    px: Vec<u8>,
}

unsafe fn arabic_font(st: &mut State, dpi: i32, px: u8) -> HFONT {
    if let Some(&(_, _, f)) = st.arabic_fonts.iter().find(|f| f.0 == dpi && f.1 == px) {
        return f;
    }
    let f = CreateFontW(-(px as i32 * dpi * OVER / 96), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, arabic_face());
    st.arabic_fonts.push((dpi, px, f));
    f
}

/// The same before it is turned into ink: for each pixel the sum over its `OVER` by `OVER` dots.
struct Dots {
    w: i32,
    h: i32,
    base: i32,
    sums: Vec<u16>,
}

impl Dots {
    fn ink(&self, light: bool) -> Drawn {
        // Light strokes on a dark bar look thinner than dark ones on a light bar.
        let power = if light { 1.0 } else { 0.84 };
        let ink = |&sum: &u16| if sum == 0 { 0 } else { ((sum as f32 / (OVER * OVER * 255) as f32).min(1.0).powf(power) * 255.0) as u8 };
        Drawn { w: self.w, h: self.h, base: self.base, px: self.sums.iter().map(ink).collect() }
    }
}

/// A word, or a digit or sign of a number, drawn once: the countdowns only change their digits, so
/// a new one is mostly put together from these.
struct Part {
    dpi: i32,
    px: u8,
    text: String,
    /// Where it starts within its first pixel, in dots.
    phase: i32,
    /// How far on the next one starts, in dots.
    advance: i32,
    dots: std::rc::Rc<Dots>,
}

/// More than a day of countdowns takes; then it starts over.
const MAX_PARTS: usize = 96;

/// Draws the pieces from right to left: what `dots` draws in one go, from its parts.
unsafe fn draw_arabic(st: &mut State, dpi: i32, px: u8, pieces: &[Piece], light: bool) -> Option<Drawn> {
    let font = arabic_font(st, dpi, px);
    let em = px as f32 * dpi as f32 / 96.0;
    if st.parts.len() > MAX_PARTS {
        st.parts.clear();
    }
    // Measured only the first time, as drawing a text is most of the work.
    let known: Vec<(String, i32)> = st.parts.iter().filter(|p| p.px == px && p.dpi == dpi).map(|p| (p.text.clone(), p.advance)).collect();
    let advance = |t: &str| known.iter().find(|k| k.0 == t).map_or_else(|| advance(font, t), |k| k.1);
    let parts = &mut st.parts;
    let mut part = |text: &str, phase: i32| -> Option<(i32, std::rc::Rc<Dots>)> {
        if let Some(p) = parts.iter().find(|p| p.text == text && p.phase == phase && p.px == px && p.dpi == dpi) {
            return Some((p.advance, p.dots.clone()));
        }
        let (dots, advance) = dots(font, em, &[Piece { text: text.to_string(), gap: 0.0 }], Some(phase))?;
        let dots = std::rc::Rc::new(dots);
        parts.push(Part { dpi, px, text: text.to_string(), phase, advance, dots: dots.clone() });
        Some((advance, dots))
    };
    // (its parts, the gap to its right, its width) for each piece. A word's letters join, so it stays whole.
    let mut words: Vec<(Vec<&str>, i32, i32)> = Vec::new();
    for p in pieces {
        let number = p.text.chars().all(|c| c.is_ascii_digit() || c == ':');
        let split: Vec<&str> = if number { p.text.split_inclusive(|_| true).collect() } else { vec![&p.text] };
        let mut width = 0;
        for t in &split {
            width += advance(t);
        }
        words.push((split, (p.gap * em * OVER as f32) as i32, width));
    }
    // One pixel on each side for tails that reach past their letter.
    let w = (words.iter().map(|x| x.1 + x.2).sum::<i32>() + OVER - 1) / OVER + 2;
    let mut all: Option<Dots> = None;
    let mut end = w * OVER - OVER;
    for (split, gap, width) in &words {
        end -= gap + width;
        let mut x = end;
        for t in split {
            let (advance, d) = part(t, x % OVER)?;
            let all = all.get_or_insert_with(|| Dots { w, h: d.h, base: d.base, sums: vec![0; (w * d.h) as usize] });
            let left = x / OVER - part_side(em);
            for (i, sum) in d.sums.iter().enumerate().filter(|(_, s)| **s > 0) {
                let at = left + i as i32 % d.w;
                if (0..w).contains(&at) {
                    all.sums[(i as i32 / d.w * w + at) as usize] += sum;
                }
            }
            x += advance;
        }
    }
    Some(all?.ink(light))
}

/// How far on from `text` the next one starts, in dots.
unsafe fn advance(font: HFONT, text: &str) -> i32 {
    let dc = CreateCompatibleDC(None);
    let old = SelectObject(dc, font.into());
    let t: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &t, &mut sz);
    SelectObject(dc, old);
    let _ = DeleteDC(dc);
    sz.cx
}

/// Pixels on each side of a part drawn by itself, for tails that reach under its neighbours.
fn part_side(em: f32) -> i32 {
    em as i32 / 3 + 1
}

/// The pieces' dots and their width. With `phase`, the text starts that many dots into the pixel
/// after its left side instead of ending at the last but one.
unsafe fn dots(font: HFONT, em: f32, pieces: &[Piece], phase: Option<i32>) -> Option<(Dots, i32)> {
    let dc = CreateCompatibleDC(None);
    let old_font = SelectObject(dc, font.into());
    let big = em * OVER as f32;
    let words: Vec<(Vec<u16>, i32, i32)> = pieces
        .iter()
        .map(|p| {
            let t: Vec<u16> = p.text.encode_utf16().collect();
            let mut sz = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &t, &mut sz);
            (t, (p.gap * big) as i32, sz.cx)
        })
        .collect();
    // One pixel on each side for tails that reach past their letter.
    let width = words.iter().map(|x| x.1 + x.2).sum::<i32>();
    let side = if phase.is_some() { part_side(em) } else { 1 };
    let w = (width + phase.unwrap_or(0) + OVER - 1) / OVER + 2 * side;
    let h = (em * 2.0) as i32;
    let base = (em * 1.35) as i32;
    let (bw, bh) = (w * OVER, h * OVER);
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw, biHeight: -bh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
    let drawn = dib.ok().map(|dib| {
        let old_bmp = SelectObject(dc, dib.into());
        let src = std::slice::from_raw_parts_mut(bits as *mut u32, (bw * bh) as usize);
        src.fill(0);
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FFFFFF));
        SetTextAlign(dc, TA_BASELINE | TA_LEFT);
        let mut x = phase.map_or(bw - OVER, |p| side * OVER + p + width);
        for (t, gap, width) in &words {
            x -= gap + width;
            let _ = TextOutW(dc, x, base * OVER, t);
        }
        let _ = GdiFlush();
        let mut sums = vec![0u16; (w * h) as usize];
        for (y, line) in src.chunks(bw as usize).enumerate() {
            let row = &mut sums[y / OVER as usize * w as usize..][..w as usize];
            for (sum, dots) in row.iter_mut().zip(line.chunks(OVER as usize)) {
                *sum += dots.iter().map(|c| (c >> 8 & 0xFF) as u16).sum::<u16>();
            }
        }
        SelectObject(dc, old_bmp);
        let _ = DeleteObject(dib.into());
        (Dots { w, h, base, sums }, width)
    });
    SelectObject(dc, old_font);
    let _ = DeleteDC(dc);
    drawn
}

/// A text as GDI draws it in the middle of its place, white on black, and how wide it is.
struct Cell {
    font: HFONT,
    text: String,
    h: i32,
    drawn: std::rc::Rc<Drawn>,
    used: bool,
}

/// `text` in `font` on a bar `h` high: drawn the first time only.
unsafe fn cell(st: &mut State, font: HFONT, text: &str, h: i32) -> std::rc::Rc<Drawn> {
    if let Some(c) = st.cells.iter_mut().find(|c| c.font == font && c.h == h && c.text == text) {
        c.used = true;
        return c.drawn.clone();
    }
    let dc = CreateCompatibleDC(None);
    let old_font = SelectObject(dc, font.into());
    let mut t: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &t, &mut sz);
    let w = sz.cx.max(1);
    let mut px = vec![0u8; (w * h) as usize];
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    if let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        let old_bmp = SelectObject(dc, dib.into());
        let src = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        src.fill(0);
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FFFFFF));
        let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(dc, &mut t, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = GdiFlush();
        for (p, s) in px.iter_mut().zip(src.iter()) {
            *p = ((s >> 16) & 0xFF).max((s >> 8) & 0xFF).max(s & 0xFF) as u8;
        }
        SelectObject(dc, old_bmp);
        let _ = DeleteObject(dib.into());
    }
    SelectObject(dc, old_font);
    let _ = DeleteDC(dc);
    let drawn = std::rc::Rc::new(Drawn { w: sz.cx, h, base: 0, px });
    st.cells.push(Cell { font, text: text.to_string(), h, drawn: drawn.clone(), used: true });
    drawn
}

/// The minaret `w` by `mh` in the middle of a bar `h` high (4x4 dots a pixel).
fn minaret(st: &mut State, w: i32, mh: i32, h: i32) -> std::rc::Rc<Drawn> {
    let (font, text) = (HFONT::default(), MINARET.to_string());
    if let Some(c) = st.cells.iter_mut().find(|c| c.font == font && c.h == h && c.drawn.w == w && c.text == text) {
        c.used = true;
        return c.drawn.clone();
    }
    let mut px = vec![0u8; (w * h) as usize];
    let top = (h - mh) / 2;
    for y in 0..mh {
        for x in 0..w {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = x as f32 + (sx as f32 + 0.5) / 4.0;
                    let v = y as f32 + (sy as f32 + 0.5) / 4.0;
                    if minaret_at(u / w as f32, v / mh as f32) {
                        hits += 1;
                    }
                }
            }
            px[((top + y) * w + x) as usize] = (hits * 255 / 16) as u8;
        }
    }
    let drawn = std::rc::Rc::new(Drawn { w, h, base: 0, px });
    st.cells.push(Cell { font, text, h, drawn: drawn.clone(), used: true });
    drawn
}

/// Windows' own setting for the taskbar (Settings > Personalization > Colors).
fn light_taskbar() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    r.is_ok() && v == 1
}

/// A colour meant for a dark taskbar, in the shade of it that reads on a light one.
fn on_light(c: u32) -> u32 {
    match c {
        0xFF6B6B => 0xC42B1C,
        0x6CCB5F => 0x0F7B0F,
        0xC8C8C8 => 0x5C5C5C,
        0xFFFFFF => 0x1A1A1A,
        _ => c,
    }
}

/// The strip's text font for `dpi` and `px` (semibold above the battery text size).
unsafe fn text_font(st: &mut State, dpi: i32, px: u8) -> HFONT {
    if let Some(&(_, _, f)) = st.fonts.iter().find(|f| f.0 == dpi && f.1 == px) {
        return f;
    }
    let weight = if px > TEXT_PX { FW_SEMIBOLD } else { FW_NORMAL };
    let f = CreateFontW(-(px as i32 * dpi / 96), 0, 0, 0, weight.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI Variable Text"));
    st.fonts.push((dpi, px, f));
    f
}

/// The strip's icon font (Segoe Fluent Icons) for `dpi`.
unsafe fn icon_font(st: &mut State, dpi: i32) -> HFONT {
    if let Some(&(_, f)) = st.icon_fonts.iter().find(|f| f.0 == dpi) {
        return f;
    }
    let f = CreateFontW(-(16 * dpi / 96), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe Fluent Icons"));
    st.icon_fonts.push((dpi, f));
    f
}

/// (Re)arms the thread timer for the next check: the next burst wait, the slow check, or none
/// while there is nothing to show.
unsafe fn arm(st: &mut State) {
    let wait = if st.items.is_empty() { None } else { Some(BURST_MS.get(st.burst).copied().unwrap_or(STEADY_MS)) };
    match wait {
        // A thread timer (no window) survives the strips being destroyed with Explorer. Passing
        // the running timer's id replaces its interval instead of adding a second timer.
        Some(ms) => st.timer = SetTimer(None, st.timer, ms, None),
        None if st.timer != 0 => {
            let _ = KillTimer(None, st.timer);
            st.timer = 0;
        }
        None => {}
    }
}

/// One check: create strips for new taskbars (redrawing everything if any were made, or if a
/// taskbar turned light or dark or changed its scale), or just keep the existing ones in place.
unsafe fn check(st: &mut State) {
    let was = std::mem::replace(&mut st.light, light_taskbar());
    let made = ensure(st);
    if made || was != st.light || st.strips.iter().any(|o| o.drawn != shape(o.parent)) {
        for i in 0..st.strips.len() {
            render(st, i);
        }
    } else {
        for one in &st.strips {
            place(one);
        }
    }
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
            STATE = Some(State { strips: Vec::new(), items: Vec::new(), notify, click_msg, hinst, timer: 0, burst: BURST_MS.len(), fonts: Vec::new(), icon_fonts: Vec::new(), arabic_fonts: Vec::new(), pictures: Vec::new(), parts: Vec::new(), cells: Vec::new(), light: light_taskbar() });
        }
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            #[allow(static_mut_refs)]
            let st = STATE.as_mut().unwrap();
            if msg.hwnd.is_invalid() {
                match msg.message {
                    WM_APP => {
                        // Battery rounds often bring the same items again: nothing to redraw then.
                        if let Some(items) = rx.try_iter().last().filter(|i| *i != st.items) {
                            let was_empty = st.items.is_empty();
                            st.items = items;
                            // New and lost taskbars are told (`WM_RECHECK`), so a counter's next
                            // second needn't go looking for them.
                            if was_empty || st.items.is_empty() || st.strips.iter().any(|o| !IsWindow(Some(o.hwnd)).as_bool()) {
                                ensure(st);
                            }
                            for i in 0..st.strips.len() {
                                render(st, i);
                            }
                            if was_empty != st.items.is_empty() {
                                // Something to show at last (often right after sign-in, while
                                // Explorer is still bringing up taskbars): look a few times soon.
                                st.burst = if was_empty { 0 } else { BURST_MS.len() };
                                arm(st);
                            }
                        }
                    }
                    WM_RECHECK => {
                        check(st);
                        st.burst = 0;
                        arm(st);
                    }
                    WM_TIMER => {
                        check(st);
                        if st.burst < BURST_MS.len() {
                            st.burst += 1;
                            arm(st);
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
pub fn taskbars() -> Vec<HWND> {
    unsafe { taskbars_() }
}

/// Screen rectangle of the primary taskbar's notification area (`TrayNotifyWnd`) if it sits on
/// `mon` — used to verify which side the tray is on in Arabic/RTL Windows.
pub fn notify_rect(mon: HMONITOR) -> Option<litetray_core::placement::Rect> {
    unsafe {
        let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok()?;
        if MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST) != mon {
            return None;
        }
        let notify = FindWindowExW(Some(tray), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok()?;
        let mut r = RECT::default();
        GetWindowRect(notify, &mut r).ok()?;
        (r.right > r.left && r.bottom > r.top).then_some((r.left, r.top, r.right, r.bottom))
    }
}

/// Only the main screen's taskbar gets a strip.
static MAIN_ONLY: AtomicBool = AtomicBool::new(false);

/// Sets that; `Strip::recheck` follows it.
pub fn main_only(on: bool) {
    MAIN_ONLY.store(on, Ordering::Relaxed);
}

unsafe fn taskbars_() -> Vec<HWND> {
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
    let mut bars = if st.items.is_empty() { Vec::new() } else { taskbars_() };
    if MAIN_ONLY.load(Ordering::Relaxed) {
        let main = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok();
        bars.retain(|b| Some(*b) == main);
    }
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
        if let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOINHERITLAYOUT, w!("LiteTrayStrip"), w!("LiteTray batteries"), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, Some(p), None, Some(st.hinst), None) {
            // On Arabic Windows `Shell_TrayWnd` has WS_EX_LAYOUTRTL and Windows still passes it
            // to child windows despite WS_EX_NOINHERITLAYOUT. Clearing it on the strip keeps its
            // mouse coordinates left-to-right to match the DIB painted by UpdateLayeredWindow,
            // while SetWindowPos still positions the strip in its parent's coordinate space.
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            if ex & WS_EX_LAYOUTRTL.0 as isize != 0 {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !(WS_EX_LAYOUTRTL.0 as isize));
            }
            st.strips.push(One { parent: p, hwnd: h, hover: None, pressed: None, ranges: Vec::new(), drawn: (0, 0), dib: None });
            created = true;
        }
    }
    created
}

/// True when `parent` mirrors child coordinates from its right edge (Arabic Windows taskbar).
unsafe fn parent_is_rtl(parent: HWND) -> bool {
    GetWindowLongPtrW(parent, GWL_EXSTYLE) & WS_EX_LAYOUTRTL.0 as isize != 0
}

/// True when the taskbar puts the system tray (clock, hidden icons) on the left edge, so our
/// strip belongs on the far right instead of the far left.
unsafe fn taskbar_is_rtl(parent: HWND) -> bool {
    if parent_is_rtl(parent) {
        return true;
    }
    if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
        if parent_is_rtl(primary) {
            return true;
        }
        if let Ok(notify) = FindWindowExW(Some(primary), None, w!("TrayNotifyWnd"), PCWSTR::null()) {
            let (mut pr, mut nr) = (RECT::default(), RECT::default());
            if GetWindowRect(primary, &mut pr).is_ok() && GetWindowRect(notify, &mut nr).is_ok() && nr.right > nr.left {
                return (nr.left + nr.right) < (pr.left + pr.right);
            }
        }
    }
    false
}

/// Distance from the taskbar's outer edge (8 px at 100% scaling).
unsafe fn margin(parent: HWND) -> i32 {
    8 * GetDpiForWindow(parent).max(96) as i32 / 96
}

/// Client x inside `parent` for a strip of `width` pixels: far left on LTR Windows, far right on
/// Arabic/RTL Windows (opposite the clock and hidden icons).
unsafe fn strip_x(parent: HWND, width: i32) -> i32 {
    let m = margin(parent);
    if parent_is_rtl(parent) {
        // Parent mirrors child coordinates: x = m places the strip `m` pixels from the right edge.
        m
    } else if taskbar_is_rtl(parent) {
        let mut pr = RECT::default();
        if GetWindowRect(parent, &mut pr).is_ok() {
            ((pr.right - pr.left) - width - m).max(m)
        } else {
            m
        }
    } else {
        m
    }
}

unsafe fn place(one: &One) {
    let (mut r, mut pr) = (RECT::default(), RECT::default());
    let _ = GetWindowRect(one.hwnd, &mut r);
    let _ = GetWindowRect(one.parent, &mut pr);
    let m = margin(one.parent);
    let aligned = if taskbar_is_rtl(one.parent) { pr.right - r.right == m } else { r.left - pr.left == m };
    if !aligned || r.top != pr.top {
        let x = strip_x(one.parent, (r.right - r.left).max(1));
        let _ = SetWindowPos(one.hwnd, Some(HWND_TOP), x, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Draws the items for strip `idx` and pushes them with UpdateLayeredWindow.
unsafe fn render(st: &mut State, idx: usize) {
    let Some(one) = st.strips.get_mut(idx) else { return };
    one.drawn = shape(one.parent);
    let dpi = GetDpiForWindow(one.parent).max(96) as i32;
    let icon_font = icon_font(st, dpi);
    let mut sizes: Vec<u8> = st.items.iter().map(|i| i.text_px).collect();
    sizes.sort_unstable();
    sizes.dedup();
    let text_fonts: Vec<(u8, HFONT)> = sizes.into_iter().map(|px| (px, text_font(st, dpi, px))).collect();
    // Arabic texts are drawn first: they are pictures of their own by the time they are placed.
    let light = st.light;
    let items = st.items.clone();
    let arabic: Vec<Option<std::rc::Rc<Drawn>>> = items
        .iter()
        .map(|it| {
            let pieces = arabic_pieces(&it.text).or_else(|| it.arabic.then(|| vec![Piece { text: it.text.clone(), gap: 0.0 }]))?;
            let key = (dpi, it.text_px, light, it.text.clone());
            if let Some((_, d)) = st.pictures.iter().find(|p| p.0 == key) {
                return Some(d.clone());
            }
            let d = std::rc::Rc::new(draw_arabic(st, dpi, it.text_px, &pieces, light)?);
            st.pictures.push((key, d.clone()));
            Some(d)
        })
        .collect();
    // Only what is on the taskbars now is worth keeping.
    st.pictures.retain(|(k, _)| items.iter().any(|i| i.text == k.3));
    let mut pr = RECT::default();
    let _ = GetWindowRect(st.strips[idx].parent, &mut pr);
    let h = pr.bottom - pr.top;
    if h <= 0 {
        return;
    }
    // The device's glyph, the battery's and the text of each item (the text only if not Arabic).
    let glyphs: Vec<(std::rc::Rc<Drawn>, Option<std::rc::Rc<Drawn>>, Option<std::rc::Rc<Drawn>>)> = items
        .iter()
        .zip(&arabic)
        .map(|(it, arabic)| {
            let device = if it.device == MINARET { minaret(st, 13 * dpi / 96, (18 * dpi / 96).min(h), h) } else { cell(st, icon_font, &it.device.to_string(), h) };
            let battery = it.battery.map(|b| cell(st, icon_font, &b.to_string(), h));
            let text = arabic.is_none().then(|| {
                let font = text_fonts.iter().find(|f| f.0 == it.text_px).map(|f| f.1).unwrap_or_default();
                cell(st, font, &it.text, h)
            });
            (device, battery, text)
        })
        .collect();
    // A second taskbar of another height has its own, drawn again only when both change.
    if idx + 1 == st.strips.len() {
        st.cells.retain_mut(|c| std::mem::take(&mut c.used));
    }
    let one = &st.strips[idx];
    let s = |v: i32| v * dpi / 96;
    let (gap, between) = (s(4), s(14));
    // Countdowns stand further apart than the batteries of one group.
    let pad_of = |g: u8| if g == GROUP_BATTERIES { s(6) } else { s(9) };

    let width_of = |d: &Option<std::rc::Rc<Drawn>>| d.as_ref().map_or(0, |d| d.w);
    // Groups are drawn as separate buttons: each gets its own padding and hover highlight.
    let mut width = 0;
    let mut parts = Vec::new();
    let mut ranges: Vec<(u8, i32, i32)> = Vec::new();
    for (i, it) in st.items.iter().enumerate() {
        let new_group = i == 0 || st.items[i - 1].group != it.group;
        if new_group {
            if let Some(last) = ranges.last_mut() {
                width += pad_of(last.0);
                last.2 = width;
                width += s(2);
            }
            ranges.push((it.group, width, 0));
            width += pad_of(it.group);
        } else {
            width += between;
        }
        let (device, battery, text) = &glyphs[i];
        let dw = device.w;
        let bw = if it.battery.is_some() { width_of(battery) + gap } else { 0 };
        let tw = arabic[i].as_ref().map_or_else(|| width_of(text), |a| a.w);
        let gap = if it.battery.is_some() { gap } else { s(6) };
        parts.push((width, dw, bw, tw, gap));
        width += dw + gap + bw + tw;
    }
    if let Some(last) = ranges.last_mut() {
        width += pad_of(last.0);
        last.2 = width;
    }
    if width <= 0 {
        return;
    }
    // Held down it is brighter, like a taskbar button.
    let glow = if one.pressed.is_some() && one.pressed == one.hover { 38.0 } else { 21.0 };
    let hover = one.hover.and_then(|g| ranges.iter().find(|r| r.0 == g)).map(|r| (r.1, r.2));

    let mut tints: Vec<(i32, i32, u32)> = Vec::new();
    let ink = |c: u32| if light { on_light(c) } else { c };
    let text_col = ink(0xFFFFFF);
    // (left edge, top edge, picture)
    let mut pictures: Vec<(i32, i32, &Drawn)> = Vec::new();
    for (i, (it, (x, dw, bw, tw, gap))) in st.items.iter().zip(&parts).enumerate() {
        let (device, battery, text) = &glyphs[i];
        pictures.push((*x, 0, device));
        tints.push((*x, *x + dw, if it.battery.is_some() { text_col } else { ink(it.tint) }));
        let bx = x + dw + gap;
        if let Some(b) = battery {
            pictures.push((bx, 0, b));
            tints.push((bx, bx + bw - gap, ink(it.tint)));
        }
        let tx = bx + bw;
        if let Some(a) = &arabic[i] {
            // Its digits centred on the bar, like the batteries' own.
            let em = a.h as f32 / 2.0;
            pictures.push((tx, (h as f32 / 2.0 + em * ARABIC_DIGITS / 2.0).round() as i32 - a.base, a));
        } else if let Some(t) = text {
            pictures.push((tx, 0, t));
        }
        tints.push((tx, tx + tw, text_col));
    }
    // Precompute column tint table (first-match-wins, default text_col in gaps).
    let mut col_tint = vec![text_col; width as usize];
    for &(l, r, col) in tints.iter().rev() {
        let lo = l.clamp(0, width) as usize;
        let hi = r.clamp(0, width) as usize;
        col_tint[lo..hi].fill(col);
    }

    // Reuse persistent DIB for this strip unless its dimensions changed.
    let need_dib = st.strips[idx].dib.as_ref().is_none_or(|d| d.w != width || d.h != h);
    if need_dib {
        st.strips[idx].dib = None;
        let Some(d) = StripDib::new(width, h) else { return };
        st.strips[idx].dib = Some(d);
    }
    let Some(dib) = st.strips[idx].dib.as_mut() else { return };
    let px = dib.px();
    px.fill(0);
    for (left, top, d) in pictures {
        for (i, c) in d.px.iter().enumerate().filter(|(_, c)| **c > 0) {
            let (x, y) = (left + i as i32 % d.w, top + i as i32 / d.w);
            if y >= 0 && y < h && x < width {
                let (p, c) = (&mut px[(y * width + x) as usize], *c as u32);
                *p = (*p).max(c << 16 | c << 8 | c);
            }
        }
    }
    // Hover highlight: a rounded rectangle like a taskbar button's (inset 4px top and bottom).
    let (inset, radius) = (s(4) as f32, s(4) as f32);
    let (hl, hr) = hover.unwrap_or((0, 0));
    let bg_cover = |x: i32, y: i32| -> f32 {
        let (l, t, r, b) = (hl as f32, inset, hr as f32, h as f32 - inset);
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        if fx < l || fx > r || fy < t || fy > b {
            return 0.0;
        }
        let dx = (l + radius - fx).max(fx - (r - radius)).max(0.0);
        let dy = (t + radius - fy).max(fy - (b - radius)).max(0.0);
        (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
    };
    for y in 0..h {
        let row = (y * width) as usize;
        for x in 0..width {
            let i = row + x as usize;
            let p = px[i];
            // Nearly all of it: nothing drawn here (alpha 1, see below).
            if p == 0 && hover.is_none() {
                px[i] = 1 << 24;
                continue;
            }
            let a = ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF);
            let c = col_tint[x as usize];
            let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
            let (mut oa, mut or, mut og, mut ob) = (a, r * a / 255, g * a / 255, b * a / 255);
            if hover.is_some() {
                // White at ~8% under the glyphs (premultiplied "over").
                let bc = (bg_cover(x, y) * glow) as u32 * (255 - a) / 255;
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
    let _ = GdiFlush();
    let dc = dib.dc;

    // Explorer's thread takes part in this, so only when something of it isn't so already.
    let one = &st.strips[idx];
    let mut r = RECT::default();
    let _ = GetWindowRect(one.hwnd, &mut r);
    let m = margin(one.parent);
    let expected_left = if taskbar_is_rtl(one.parent) { pr.right - m - width } else { pr.left + m };
    let there = (r.left, r.top, r.right, r.bottom) == (expected_left, pr.top, expected_left + width, pr.top + h);
    if !there || !IsWindowVisible(one.hwnd).as_bool() || GetWindow(one.hwnd, GW_HWNDPREV).is_ok_and(|w| !w.is_invalid()) {
        let x = strip_x(one.parent, width);
        let _ = SetWindowPos(one.hwnd, Some(HWND_TOP), x, 0, width, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    st.strips[idx].ranges = ranges;
    let one = &st.strips[idx];
    let size = SIZE { cx: width, cy: h };
    let src = POINT::default();
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let _ = UpdateLayeredWindow(one.hwnd, None, None, Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
}

/// `x` is the mouse's client x, or None when it left the strip.
unsafe fn set_hover(hwnd: HWND, x: Option<i32>) {
    #[allow(static_mut_refs)]
    let Some(st) = STATE.as_mut() else { return };
    let Some(i) = st.strips.iter().position(|o| o.hwnd == hwnd) else { return };
    let g = x.and_then(|x| st.strips[i].group_at(x));
    if st.strips[i].hover == g {
        return;
    }
    let was = st.strips[i].hover;
    st.strips[i].hover = g;
    // Off the group the press comes to nothing.
    if st.strips[i].pressed != g {
        st.strips[i].pressed = None;
        let _ = KillTimer(Some(hwnd), TIMER_HOLD);
    }
    if g.is_some() {
        SetTimer(Some(hwnd), TIMER_HOVER, HOVER_MS, None);
    }
    if was.is_none() {
        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        let _ = TrackMouseEvent(&mut tme);
    }
    render(st, i);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Its taskbar went (or this thread dropped it, which the check finds in order).
        WM_NCDESTROY => {
            let _ = PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), WM_RECHECK, WPARAM(0), LPARAM(0));
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // A click is told when the button comes up; on the Pomodoro it may turn out a long press.
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            set_hover(hwnd, Some(x));
            #[allow(static_mut_refs)]
            if let Some(i) = STATE.as_ref().and_then(|st| st.strips.iter().position(|o| o.hwnd == hwnd)) {
                let st = STATE.as_mut().unwrap();
                st.strips[i].pressed = st.strips[i].group_at(x);
                if st.strips[i].pressed == Some(GROUP_POMODORO) {
                    SetTimer(Some(hwnd), TIMER_HOLD, LONG_PRESS_MS, None);
                }
                render(st, i);
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_HOLD => {
            let _ = KillTimer(Some(hwnd), TIMER_HOLD);
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_mut() {
                if let Some(o) = st.strips.iter_mut().find(|o| o.hwnd == hwnd) {
                    // Letting go afterwards is no click.
                    let held = o.pressed.take();
                    if let Some((g, l, r)) = held.and_then(|h| o.ranges.iter().find(|r| r.0 == h)) {
                        let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(hwnd.0 as usize), LPARAM(*g as isize | LONG_PRESS | ((l + r) as isize / 2) << 16));
                    }
                }
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_HOVER => {
            let _ = KillTimer(Some(hwnd), TIMER_HOVER);
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_ref() {
                if let Some(g) = st.strips.iter().find(|o| o.hwnd == hwnd).and_then(|o| o.hover) {
                    let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(hwnd.0 as usize), LPARAM(g as isize | HOVER));
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = KillTimer(Some(hwnd), TIMER_HOLD);
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_mut() {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                if let Some(i) = st.strips.iter().position(|o| o.hwnd == hwnd) {
                    let pressed = st.strips[i].pressed.take();
                    if let Some((g, l, r)) = pressed.and_then(|g| st.strips[i].ranges.iter().find(|r| r.0 == g).copied()) {
                        if st.strips[i].group_at(x) == Some(g) {
                            let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(hwnd.0 as usize), LPARAM(g as isize | ((l + r) as isize / 2) << 16));
                        }
                    }
                    render(st, i);
                }
            }
            LRESULT(0)
        }
        // Right-click on the Pomodoro stops it; anywhere else the taskbar's own menu shows.
        WM_RBUTTONUP => {
            #[allow(static_mut_refs)]
            if let Some(st) = STATE.as_ref() {
                let x = (lp.0 & 0xFFFF) as i16 as i32;
                let g = st.strips.iter().find(|o| o.hwnd == hwnd).and_then(|o| o.group_at(x));
                if g == Some(GROUP_POMODORO) {
                    let _ = PostMessageW(Some(st.notify), st.click_msg, WPARAM(hwnd.0 as usize), LPARAM(GROUP_POMODORO as isize | RIGHT_CLICK));
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEMOVE => {
            set_hover(hwnd, Some((lp.0 & 0xFFFF) as i16 as i32));
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            set_hover(hwnd, None);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_put_together_are_the_ones_drawn_whole() {
        for (dpi, px) in [(96, 15u8), (120, 17), (144, 15), (192, 13)] {
            for text in ["24:59", "05:00", "11:47", "العصر ٢ س ٠٥ د", "العصر 2 س 05 د", "المغرب 47 د"] {
                for light in [false, true] {
                    unsafe {
                        let mut st = State { strips: Vec::new(), items: Vec::new(), notify: HWND::default(), click_msg: 0, hinst: HINSTANCE::default(), timer: 0, burst: 0, fonts: Vec::new(), icon_fonts: Vec::new(), arabic_fonts: Vec::new(), pictures: Vec::new(), parts: Vec::new(), cells: Vec::new(), light };
                        let pieces = arabic_pieces(text).unwrap_or_else(|| vec![Piece { text: text.into(), gap: 0.0 }]);
                        let whole = dots(arabic_font(&mut st, dpi, px), px as f32 * dpi as f32 / 96.0, &pieces, None).unwrap().0.ink(light);
                        for _ in 0..2 {
                            let made = draw_arabic(&mut st, dpi, px, &pieces, light).unwrap();
                            assert_eq!((made.w, made.h, made.base), (whole.w, whole.h, whole.base), "{text} {dpi} {px}");
                            assert!(whole.px.iter().any(|p| *p > 200));
                            assert!(made.px == whole.px, "{text} {dpi} {px}");
                        }
                    }
                }
            }
        }
    }
}
