//! The glass of the Settings window.
//!
//! Windows blurs what is behind the window, live (`live_glass::behind_window`); a thread paints the
//! see-through picture that lies over it (`litetray_core::glass`), again only when the window's
//! size, theme or panes change. Moving the window or anything behind it costs LiteTray nothing.

use crate::*;
use litetray::live_glass;
use litetray_core::glass;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_CLOAK, DWMWA_TEXT_COLOR, DWMWINDOWATTRIBUTE};

/// What the glass has to look like now.
#[derive(Clone, Default, PartialEq)]
struct Ask {
    hwnd: isize,
    dark: bool,
    solid: bool,
    scale: f32,
    /// x, y, width, height, corner radius. A height of 0 reaches down to the same gap as above.
    panes: Vec<(f32, f32, f32, f32, f32)>,
}

/// Lives while Settings is open.
pub(crate) struct SettingsGlass {
    tx: Sender<Ask>,
    hwnd: isize,
    solid: bool,
}

impl App {
    /// Settings has a (new) window: starts its glass. The window stays hidden from view until
    /// the first glass is in it, so it doesn't open empty.
    fn start_glass(&mut self, hwnd: isize) {
        attribute(hwnd, DWMWA_CLOAK, 1);
        slint::Timer::single_shot(Duration::from_millis(600), move || attribute(hwnd, DWMWA_CLOAK, 0));
        let (tx, rx) = channel();
        std::thread::spawn(move || work(rx));
        let solid = !live_glass::behind_window(HWND(hwnd as _), true);
        self.glass = Some(SettingsGlass { tx, hwnd, solid });
        self.ask_glass();
    }

    /// Settings was closed: ends its glass with it.
    pub(crate) fn end_glass(&mut self) {
        self.glass = None;
        if let Some(w) = &self.settings_win {
            w.global::<Prefs>().set_glass(Default::default());
        }
        self.settings_closed();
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
        self.ask_glass();
    }

    /// Has the glass painted for the window as it is now.
    pub(crate) fn ask_glass(&self) {
        let (Some(g), Some(w)) = (&self.glass, &self.settings_win) else { return };
        let scale = w.window().scale_factor();
        let s = scale;
        let p = w.global::<Prefs>();
        // The same places as in settings_nav.slint and settings_board.slint.
        let panes = match (p.get_style(), p.get_page() < 0) {
            // The sidebar, on the right in Arabic.
            (0, _) => {
                let x = if lang::arabic() { w.window().size().width as f32 - 264.0 * s } else { 8.0 * s };
                vec![(x, 8.0 * s, 256.0 * s, 0.0, 20.0 * s)]
            }
            (1, true) => self.board_tiles.iter().filter(|t| t.2 > 0.0).map(|t| (t.0 * s, t.1 * s, t.2 * s, t.3 * s, 16.0 * s)).collect(),
            _ => Vec::new(),
        };
        let _ = g.tx.send(Ask { hwnd: g.hwnd, dark: w.get_dark(), solid: g.solid, scale, panes });
    }

    pub(crate) fn tile_placed(&mut self, n: usize, at: (f32, f32, f32, f32)) {
        // The board can lay out its tiles before the window has its glass.
        if let Some(t) = self.board_tiles.get_mut(n) {
            if *t != at {
                *t = at;
                self.ask_glass();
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

/// Follows the window's own events: a new window, another size, closed.
pub(crate) fn follow(w: &SettingsWindow) {
    use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
    w.window().on_close_requested(|| {
        post(|a| a.end_glass());
        slint::CloseRequestResponse::HideWindow
    });
    w.window().on_winit_window_event(|win, e| {
        let sized = match e {
            WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => true,
            WindowEvent::Focused(true) => false,
            _ => return EventResult::Propagate,
        };
        let hwnd = match win.window_handle().window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => return EventResult::Propagate,
        };
        with_app(move |a| {
            if sized {
                post(|a| a.fit_settings());
            }
            if a.glass.as_ref().is_none_or(|g| g.hwnd != hwnd) {
                a.start_glass(hwnd);
            } else {
                a.ask_glass();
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

/// The size of the window's inside. None while it is minimized or gone.
fn inside(hwnd: HWND) -> Option<(i32, i32)> {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r).ok()?;
        (!IsIconic(hwnd).as_bool() && r.right >= 8 && r.bottom >= 8).then_some((r.right, r.bottom))
    }
}

fn work(rx: Receiver<Ask>) {
    let mut last = None;
    while let Ok(ask) = rx.recv() {
        // Only the newest state counts.
        let ask = rx.try_iter().last().unwrap_or(ask);
        let Some((w, h)) = inside(HWND(ask.hwnd as _)) else { continue };
        let now = Some((ask.clone(), w, h));
        if last == now {
            continue;
        }
        let panes: Vec<_> = ask.panes.iter().map(|p| (p.0, p.1, p.2, if p.3 > 0.0 { p.3 } else { h as f32 - 2.0 * p.1 }, p.4)).collect();
        let px = glass::window(w, h, &panes, ask.dark, ask.solid, ask.scale);
        // The title bar can't be glass on every PC (Windows may colour it with the accent), so it
        // takes the glass's own tone (0x00BBGGRR).
        attribute(ask.hwnd, DWMWA_CAPTION_COLOR, if ask.dark { 0x211C1B } else { 0xF8F5F3 });
        attribute(ask.hwnd, DWMWA_TEXT_COLOR, if ask.dark { 0xFFFFFF } else { 0x1A1A1A });
        let (first, id) = (last.is_none(), ask.hwnd);
        last = now;
        post(move |a| {
            let Some(win) = &a.settings_win else { return };
            if a.glass.as_ref().is_none_or(|g| g.hwnd != id) {
                return;
            }
            let p = win.global::<Prefs>();
            p.set_glass(slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&px, w as u32, h as u32)));
            p.set_glass_dark(ask.dark);
            win.global::<Panes>().set_painted(true);
            if first {
                slint::Timer::single_shot(Duration::from_millis(60), move || attribute(id, DWMWA_CLOAK, 0));
            }
        });
    }
}
