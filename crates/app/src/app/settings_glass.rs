//! The glass of the Settings window: the screen behind the window, seen through it.
//!
//! A thread keeps a shrunk picture of the screen while Settings is open and paints the window's
//! part of it as glass (`litetray_core::glass`). Moving the window only paints again from the
//! picture; what lies behind the window is photographed again when Settings comes to the front
//! and when the windows behind it change, which is looked at every other second. The picture is painted,
//! not left to Windows' acrylic, because that goes flat whenever the window isn't in front or
//! transparency effects are off, and can't bend anything. Closing Settings ends all of it.

use crate::*;
use litetray::behind;
use litetray_core::glass::{self, Scene};
use litetray_core::placement::cells_on;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use windows::Win32::Foundation::{COLORREF, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_CLOAK, DWMWA_CLOAKED, DWMWA_TEXT_COLOR, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::ClientToScreen;

/// One pixel of the kept picture stands for this many screen pixels each way.
pub(super) const CELL: i32 = 4;
/// How soft a window's glass is, in screen pixels at 100% scaling.
pub(super) const BLUR: f32 = 9.0;

/// What the glass has to look like now.
#[derive(Clone, Default)]
struct Ask {
    hwnd: isize,
    /// Photograph what's behind the window first.
    look: bool,
    moved: bool,
    dark: bool,
    scale: f32,
    /// x, y, width, height, corner radius. A height of 0 reaches down to the same gap as above.
    panes: Vec<(f32, f32, f32, f32, f32)>,
}

/// Lives while Settings is open.
pub(crate) struct SettingsGlass {
    tx: Sender<Ask>,
    hwnd: isize,
    _watch: slint::Timer,
}

impl App {
    /// Settings has a (new) window: starts its glass. The window stays hidden from view until
    /// the first glass is in it, so it doesn't open grey.
    fn start_glass(&mut self, hwnd: isize) {
        attribute(hwnd, DWMWA_CLOAK, 1);
        slint::Timer::single_shot(Duration::from_millis(600), move || attribute(hwnd, DWMWA_CLOAK, 0));
        let (tx, rx) = channel();
        std::thread::spawn(move || work(rx));
        let watch = slint::Timer::default();
        watch.start(slint::TimerMode::Repeated, Duration::from_secs(2), || with_app(|a| a.watch_glass()));
        self.glass = Some(SettingsGlass { tx, hwnd, _watch: watch });
        self.ask_glass(false, false);
    }

    /// Every other second while Settings is in front: is it still the same behind? Also ends the
    /// glass with the window.
    fn watch_glass(&mut self) {
        let Some(g) = &self.glass else { return };
        if !self.settings_win.as_ref().is_some_and(|w| w.window().is_visible()) {
            self.glass = None;
            if let Some(w) = &self.settings_win {
                w.global::<Prefs>().set_glass(Default::default());
            }
            self.settings_closed();
        } else if unsafe { GetForegroundWindow() }.0 as isize == g.hwnd {
            self.ask_glass(false, false);
        }
    }

    /// A very large window is read from further back: everything in it is drawn a step larger, on
    /// top of the monitor's own scaling. The board and the pages lay themselves out for the rest.
    fn fit_settings(&mut self) {
        use slint::winit_030::WinitWindowAccessor;
        let Some(w) = &self.settings_win else { return };
        let win = w.window();
        let Some(base) = win.with_winit_window(|x| x.scale_factor() as f32) else { return };
        let size = win.size();
        let zoom = zoom_for(size.width as f32 / base, size.height as f32 / base);
        if (win.scale_factor() - base * zoom).abs() < 0.001 {
            return;
        }
        // The smallest size stays the same on the screen, so restoring the window doesn't grow it.
        w.global::<Prefs>().set_zoom(zoom);
        win.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: base * zoom });
        win.dispatch_event(slint::platform::WindowEvent::Resized { size: size.to_logical(base * zoom) });
        self.ask_glass(false, true);
    }

    /// Has the glass painted for the window as it is now.
    pub(crate) fn ask_glass(&self, look: bool, moved: bool) {
        let (Some(g), Some(w)) = (&self.glass, &self.settings_win) else { return };
        let scale = w.window().scale_factor();
        let s = scale;
        let p = w.global::<Prefs>();
        // The same places as in settings_nav.slint and settings_board.slint.
        let panes = match (p.get_style(), p.get_page() < 0) {
            (0, _) => vec![(8.0 * s, 8.0 * s, 256.0 * s, 0.0, 20.0 * s)],
            (1, true) => self.board_tiles.iter().filter(|t| t.2 > 0.0).map(|t| (t.0 * s, t.1 * s, t.2 * s, t.3 * s, 16.0 * s)).collect(),
            _ => Vec::new(),
        };
        let _ = g.tx.send(Ask { hwnd: g.hwnd, look, moved, dark: w.get_dark(), scale, panes });
    }

    pub(crate) fn tile_placed(&mut self, n: usize, at: (f32, f32, f32, f32)) {
        // The board can lay out its tiles before the window has its glass.
        if let Some(t) = self.board_tiles.get_mut(n) {
            if *t != at {
                *t = at;
                self.ask_glass(false, false);
            }
        }
    }
}

/// How much larger a window of this size (in the monitor's own units) draws itself.
fn zoom_for(w: f32, h: f32) -> f32 {
    if w >= 2100.0 && h >= 1080.0 {
        1.3
    } else if w >= 1600.0 && h >= 900.0 {
        1.15
    } else {
        1.0
    }
}

/// Follows the window's own events: new window, moved, resized, brought to the front.
pub(crate) fn follow(w: &SettingsWindow) {
    use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
    w.window().on_winit_window_event(|win, e| {
        let (look, moved) = match e {
            WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => (false, true),
            WindowEvent::Focused(true) => (true, false),
            _ => return EventResult::Propagate,
        };
        let hwnd = match win.window_handle().window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => return EventResult::Propagate,
        };
        with_app(move |a| {
            if moved {
                post(|a| a.fit_settings());
            }
            if a.glass.as_ref().is_none_or(|g| g.hwnd != hwnd) {
                a.start_glass(hwnd);
            } else {
                a.ask_glass(look, moved);
            }
        });
        EventResult::Propagate
    });
}

pub(super) fn attribute(hwnd: isize, what: DWMWINDOWATTRIBUTE, value: u32) {
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(hwnd as _), what, &value as *const u32 as _, 4);
    }
}

/// The desktop, or a part of it, shrunk.
pub(super) struct Desk {
    at: RECT,
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Desk {
    fn new() -> Option<Desk> {
        let m = |i| unsafe { GetSystemMetrics(i) };
        let (x, y) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
        let (w, h) = (m(SM_CXVIRTUALSCREEN) / CELL, m(SM_CYVIRTUALSCREEN) / CELL);
        Desk::part(RECT { left: x, top: y, right: x + w * CELL, bottom: y + h * CELL })
    }

    /// As much of `at` as whole cells cover, as it is on the screen now.
    pub(super) fn part(at: RECT) -> Option<Desk> {
        let (w, h) = ((at.right - at.left) / CELL, (at.bottom - at.top) / CELL);
        let at = RECT { right: at.left + w * CELL, bottom: at.top + h * CELL, ..at };
        Some(Desk { at, w, h, px: osd::grab(at, CELL)? })
    }

    /// `r` widened to whole cells and cut to the desktop, in cells.
    fn cells(&self, r: RECT, more: i32) -> (i32, i32, i32, i32) {
        let f = |v: i32, max: i32| v.div_euclid(CELL).clamp(0, max);
        let (x0, y0) = (f(r.left - self.at.left - more, self.w), f(r.top - self.at.top - more, self.h));
        (x0, y0, f(r.right - self.at.left + more + CELL - 1, self.w), f(r.bottom - self.at.top + more + CELL - 1, self.h))
    }

    /// Photographs the desktop again; true when it has changed. What the window covers is looked
    /// at `through` it, or stays as it was last seen. Settings is never hidden from anyone else's
    /// screenshots or recordings.
    fn look(&mut self, hwnd: HWND, through: bool) -> bool {
        let under = self.cells(whole(hwnd), 24);
        let mut changed = 0;
        if let Some(px) = osd::grab(self.at, CELL) {
            changed += self.renew((0, 0, self.w, self.h), &px, under);
        }
        if through {
            // One monitor at a time: see `cells_on`.
            let on: Vec<_> = ddc::displays().iter().filter_map(|(_, _, m)| cells_on(under, (self.at.left, self.at.top), CELL, (m.left, m.top, m.right, m.bottom))).collect();
            let at = |c: &(i32, i32, i32, i32)| RECT { left: self.at.left + c.0 * CELL, top: self.at.top + c.1 * CELL, right: self.at.left + c.2 * CELL, bottom: self.at.top + c.3 * CELL };
            let looks = behind::look(hwnd, CELL, &on.iter().map(at).collect::<Vec<_>>());
            paths::log(&format!("settings glass: looked, {} of {} parts", looks.iter().flatten().count(), on.len()));
            for (part, px) in on.iter().zip(looks) {
                changed += px.map_or(0, |px| self.renew(*part, &px, (0, 0, 0, 0)));
            }
        }
        let (x0, y0, x1, y1) = under;
        // A blinking cursor isn't worth painting for.
        changed * 2000 > ((x1 - x0) * (y1 - y0)) as usize
    }

    /// Takes over a new picture of the cells `area`, but for those in `skip`. How many differ.
    fn renew(&mut self, area: (i32, i32, i32, i32), px: &[u32], skip: (i32, i32, i32, i32)) -> usize {
        let mut changed = 0;
        for (y, new) in (area.1..area.3).zip(px.chunks((area.2 - area.0).max(1) as usize)) {
            let from = (y * self.w + area.0) as usize;
            for (x, (o, n)) in (area.0..).zip(self.px[from..from + new.len()].iter_mut().zip(new)) {
                if x >= skip.0 && x < skip.2 && y >= skip.1 && y < skip.3 {
                    continue;
                }
                let far = |s: u32| (*o >> s & 255).abs_diff(*n >> s & 255) > 6;
                changed += (far(16) || far(8) || far(0)) as usize;
                *o = *n;
            }
        }
        changed
    }

    /// The part behind `r`, for painting; past the desktop's edge the nearest pixel.
    pub(super) fn scene(&self, r: RECT, blur: f32) -> Option<Scene> {
        let (w, h) = ((r.right - r.left + CELL - 1) / CELL, (r.bottom - r.top + CELL - 1) / CELL);
        let (x0, y0) = ((r.left - self.at.left).div_euclid(CELL), (r.top - self.at.top).div_euclid(CELL));
        let px: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| self.px[((y0 + y).clamp(0, self.h - 1) * self.w + (x0 + x).clamp(0, self.w - 1)) as usize]).collect();
        Scene::new(w, h, CELL, &px, blur)
    }
}

/// A number for the windows that stand behind this one: which, where, and what they are called
/// (a browser's title changes with its page).
fn stage_of(hwnd: HWND) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut sum = DefaultHasher::new();
    let mut next = unsafe { GetWindow(hwnd, GW_HWNDNEXT) };
    while let Ok(h) = next {
        unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4);
            if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && cloaked == 0 {
                let r = whole(h);
                let mut title = [0u16; 128];
                let n = GetWindowTextW(h, &mut title);
                (h.0 as isize, r.left, r.top, r.right, r.bottom, &title[..n.max(0) as usize]).hash(&mut sum);
            }
            next = GetWindow(h, GW_HWNDNEXT);
        }
    }
    sum.finish()
}

/// The window with its frame, in screen pixels.
fn whole(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

/// The window's inside, in screen pixels. None while it is minimized or gone.
fn inside(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let (mut r, mut p) = (RECT::default(), POINT::default());
        GetClientRect(hwnd, &mut r).ok()?;
        if IsIconic(hwnd).as_bool() || r.right < 8 || r.bottom < 8 || !ClientToScreen(hwnd, &mut p).as_bool() {
            return None;
        }
        Some(RECT { left: p.x, top: p.y, right: p.x + r.right, bottom: p.y + r.bottom })
    }
}

fn work(rx: Receiver<Ask>) {
    let mut desk: Option<Desk> = None;
    // What stood behind the window when it was last photographed, and when that was.
    let mut stage = 0;
    let mut seen = Instant::now();
    let mut last = Ask::default();
    // Set while the window moves: when that ends, look again at what is behind it now.
    let mut settling = false;
    let mut painted = false;
    loop {
        let mut settled = false;
        let mut ask = match rx.recv_timeout(if settling { Duration::from_millis(220) } else { Duration::from_secs(3600) }) {
            Ok(a) => a,
            Err(RecvTimeoutError::Timeout) if settling => {
                settling = false;
                settled = true;
                Ask { look: false, moved: false, ..last.clone() }
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Only the newest state counts.
        while let Ok(a) = rx.try_recv() {
            ask = Ask { look: ask.look || a.look, moved: ask.moved || a.moved, ..a };
        }
        settling |= ask.moved;
        let hwnd = HWND(ask.hwnd as _);
        let Some(r) = inside(hwnd) else { continue };
        let mut changed = false;
        if desk.is_none() {
            // The window is still cloaked, so the screen can be read as it is.
            unsafe {
                let _ = DwmFlush();
                let _ = DwmFlush();
            }
            desk = Desk::new();
            changed = true;
            stage = stage_of(hwnd);
            seen = Instant::now();
        } else if let Some(d) = &mut desk {
            let now = stage_of(hwnd);
            if now != stage || ask.look && seen.elapsed() > Duration::from_millis(1500) {
                changed = d.look(hwnd, true);
                (stage, seen) = (now, Instant::now());
            } else if settled {
                // What the window has just uncovered can be read off the screen.
                changed = d.look(hwnd, false);
            }
        }
        let same = ask.dark == last.dark && ask.panes == last.panes && ask.scale == last.scale && !ask.moved;
        last = ask.clone();
        if painted && same && !changed {
            continue;
        }
        let mut scene = desk.as_ref().and_then(|d| d.scene(r, BLUR * ask.scale)).unwrap_or_else(|| Scene::plain(if ask.dark { 0x101014 } else { 0xF0F0F4 }));
        scene.light_up(litetray::appicon::accent(), ask.dark);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let panes: Vec<_> = ask.panes.iter().map(|p| (p.0, p.1, p.2, if p.3 > 0.0 { p.3 } else { h as f32 - 2.0 * p.1 }, p.4)).collect();
        let px = glass::window(&scene, w, h, &panes, ask.dark, ask.scale);
        // The title bar takes the colour of the glass right under it.
        let top = &px[..(w * 3) as usize];
        let tone = [0, 1, 2].map(|c| (top.iter().skip(c).step_by(3).map(|v| *v as u32).sum::<u32>() / w as u32).min(255));
        attribute(ask.hwnd, DWMWA_CAPTION_COLOR, COLORREF(tone[0] | tone[1] << 8 | tone[2] << 16).0);
        attribute(ask.hwnd, DWMWA_TEXT_COLOR, if ask.dark { 0xFFFFFF } else { 0x1A1A1A });
        let (first, id) = (!painted, ask.hwnd);
        painted = true;
        post(move |a| {
            let Some(win) = &a.settings_win else { return };
            if a.glass.as_ref().is_none_or(|g| g.hwnd != id) {
                return;
            }
            let p = win.global::<Prefs>();
            p.set_glass(slint::Image::from_rgb8(slint::SharedPixelBuffer::clone_from_slice(&px, w as u32, h as u32)));
            p.set_glass_dark(ask.dark);
            win.global::<Panes>().set_painted(true);
            if first {
                slint::Timer::single_shot(Duration::from_millis(60), move || attribute(id, DWMWA_CLOAK, 0));
            }
        });
    }
}
