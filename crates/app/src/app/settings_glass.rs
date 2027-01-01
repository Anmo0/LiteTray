//! The glass of the Settings window.
//!
//! Windows blurs what is behind the window, live (`live_glass::behind_window`); a thread paints the
//! see-through picture that lies over it (`litetray_core::glass`), again only when the window's
//! size, theme or panes change. Moving the window or anything behind it costs LiteTray nothing.

use super::settings_frame;
use crate::*;
use litetray::live_glass;
use litetray_core::glass::{self, Look};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_CLOAK, DWMWA_TEXT_COLOR, DWMWINDOWATTRIBUTE};

/// What the glass has to look like now.
#[derive(Clone, PartialEq)]
struct Ask {
    gen: u64,
    hwnd: isize,
    look: Look,
    /// The sidebar's pane, and whether it stands on the right. Its place follows from the size the
    /// window has when it is painted: Slint still reports the old one while a resize comes in.
    sidebar: Option<bool>,
    /// Where the parts of the window start: under its title bar.
    under: i32,
    /// The board's: x, y, width, height, corner radius.
    panes: Vec<(f32, f32, f32, f32, f32)>,
}

/// Lives while Settings is open.
pub(crate) struct SettingsGlass {
    tx: Sender<Ask>,
    hwnd: isize,
    solid: bool,
    next_gen: Cell<u64>,
    shown_gen: u64,
    uncloaked: bool,
}

impl SettingsGlass {
    pub(crate) fn hwnd(&self) -> isize {
        self.hwnd
    }
}

impl App {
    /// Settings has a (new) window: starts its glass. The window stays hidden from view until
    /// the first glass is in it, so it doesn't open empty.
    fn start_glass(&mut self, hwnd: isize) {
        hear_keys(HWND(hwnd as _));
        attribute(hwnd, DWMWA_CLOAK, 1);
        after(Duration::from_millis(600), move || attribute(hwnd, DWMWA_CLOAK, 0));
        let (tx, rx) = channel();
        std::thread::spawn(move || work(rx));
        let solid = !live_glass::behind_window(HWND(hwnd as _), true);
        settings_frame::start(hwnd);
        self.glass = Some(SettingsGlass { tx, hwnd, solid, next_gen: Cell::new(0), shown_gen: 0, uncloaked: false });
        self.ask_glass();
    }

    /// Settings was closed: ends its glass with it.
    pub(crate) fn end_glass(&mut self) {
        settings_frame::end();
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
        let sidebar = (p.get_style() == 0).then(lang::arabic);
        let bar = settings_frame::bar(g.hwnd);
        p.set_bar(bar as f32 / scale);
        p.set_filled(unsafe { IsZoomed(HWND(g.hwnd as _)) }.as_bool());
        let under = (bar as f32 - 6.0 * scale).max(0.0) as i32;
        // The same places as in settings_board.slint.
        let panes = match (p.get_style(), p.get_page() < 0) {
            (1, true) => self.board_tiles.iter().enumerate().filter(|(n, t)| t.2 > 0.0 && self.settings.custom.tile_shown(*n)).map(|(_, t)| (t.0 * s, t.1 * s, t.2 * s, t.3 * s, glass::TILE_RADIUS * s)).collect(),
            _ => Vec::new(),
        };
        let gen = g.next_gen.get().wrapping_add(1);
        g.next_gen.set(gen);
        let _ = g.tx.send(Ask { gen, hwnd: g.hwnd, look: self.look(w.get_dark(), g.solid, scale), sidebar, under, panes });
        settings_frame::look_through(if g.solid { None } else { self.settings.glass.lens(w.get_dark()) });
    }

    /// The glass as picked in Settings.
    pub(crate) fn look(&self, dark: bool, solid: bool, scale: f32) -> Look {
        Look { dark, solid, scale, clear: self.settings.glass, tint: self.settings.glass_colour.map(glass::rgb) }
    }

    /// Everything of glass is as picked in Settings, also what is open now.
    pub(crate) fn dress_glass(&mut self) {
        let look = self.look(true, false, 1.0);
        // The notices are in the resident process, and nothing else of glass is.
        if !in_windows() {
            return osd::dress(look.clear, look.tint);
        }
        DRESSED.set(Some(look));
        if let Some(w) = self.flyout.made() {
            tell(w.global(), &look);
        }
        if let Some(w) = self.card.made() {
            tell(w.global(), &look);
        }
        if let Some(w) = &self.settings_win {
            tell(w.global(), &look);
        }
        self.tell_glass();
        self.ask_glass();
        if self.flyout.made().is_some() {
            self.shape_menu();
        }
        if self.card.is_open() {
            self.paint_card();
        }
    }

    /// What Settings > Customise > Glass and window shows as picked.
    pub(crate) fn tell_glass(&self) {
        let Some(w) = &self.settings_win else { return };
        let p = w.global::<Prefs>();
        p.set_glass_off(!sys::transparency());
        p.set_glass_clear(self.settings.glass.percent() as f32);
        p.set_glass_auto(self.settings.glass_colour.is_none());
        if let Some(c) = self.settings.glass_colour {
            p.set_glass_colour(slint::Color::from_argb_encoded(0xFF00_0000 | c));
        }
    }

    /// The glass was changed in Settings: shown at once, and saved when it has been left alone for a
    /// moment rather than at every step of the slider.
    pub(crate) fn glass_picked(&mut self) {
        self.dress_glass();
        // A notice on the screen follows too.
        self.tell_only(Act::Glass(self.settings.glass.percent(), self.settings.glass_colour));
        let at = Instant::now();
        self.glass_at = Some(at);
        self.fill_customise();
        after(Duration::from_millis(450), move || with_app(move |a| {
            if a.glass_at == Some(at) {
                a.glass_at = None;
                save_settings(&a.settings);
            }
        }));
    }

    /// Windows' "Transparency effects" may have been switched: the open window follows.
    pub(crate) fn recheck_transparency(&mut self) {
        let Some(g) = &mut self.glass else { return };
        if g.solid == sys::transparency() {
            g.solid = !live_glass::behind_window(HWND(g.hwnd as _), true);
            self.ask_glass();
            self.tell_glass();
        }
    }

    pub(crate) fn tile_placed(&mut self, n: usize, at: (f32, f32, f32, f32)) {
        // While the window opens it is without a size for a moment, and its return to the size it
        // had isn't told.
        if at.2 <= 0.0 || at.3 <= 0.0 {
            return;
        }
        // The board can lay out its tiles before the window has its glass.
        if let Some(t) = self.board_tiles.get_mut(n) {
            if *t != at {
                *t = at;
                self.ask_glass();
            }
        }
    }
}

thread_local! {
    /// The glass as last picked, for a window that is made after that.
    static DRESSED: std::cell::Cell<Option<Look>> = const { std::cell::Cell::new(None) };
}

/// Gives a window made just now the glass that is picked.
pub(crate) fn as_dressed(to: Glass) {
    if let Some(look) = DRESSED.get() {
        tell(to, &look);
    }
}

/// What a window's own parts need to know of the glass under them (ui/glass.slint).
fn tell(to: Glass, look: &Look) {
    let [dark, light] = [true, false].map(|d| glass::card(d, look.tint).map(|c| slint::Color::from_rgb_f32(c[0], c[1], c[2])));
    to.set_more(look.clear.more());
    to.set_dark_top(dark[0]);
    to.set_dark_bottom(dark[1]);
    to.set_light_top(light[0]);
    to.set_light_bottom(light[1]);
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
        let (sized, moved_only) = match e {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => (true, false),
            WindowEvent::Moved(_) => (false, true),
            WindowEvent::Focused(true) => (false, false),
            _ => return EventResult::Propagate,
        };
        let hwnd = match win.window_handle().window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => return EventResult::Propagate,
        };
        with_app(move |a| {
            // Once Settings' HWND is established, moving the window without changing its size or
            // monitor DPI requires no glass repaint or layout zoom check.
            if moved_only && a.glass.as_ref().is_some_and(|g| g.hwnd == hwnd) {
                return;
            }
            if sized || moved_only {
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
    let mut last: Option<(isize, Look, Option<bool>, i32, Vec<(f32, f32, f32, f32, f32)>, i32, i32)> = None;
    while let Ok(ask) = rx.recv() {
        // Only the newest state counts.
        let ask = rx.try_iter().last().unwrap_or(ask);
        let Some((w, h)) = inside(HWND(ask.hwnd as _)) else { continue };
        let key = (ask.hwnd, ask.look, ask.sidebar, ask.under, ask.panes.clone(), w, h);
        if last.as_ref() == Some(&key) {
            continue;
        }
        let mut panes = ask.panes.clone();
        panes.extend(ask.sidebar.map(|right| glass::sidebar(w, h, ask.look.scale, right, ask.under as f32)));
        let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
        glass::window_into(w, h, &panes, ask.look, buf.make_mut_bytes());
        // The title bar can't be glass on every PC (Windows may colour it with the accent), so it
        // takes the glass's own tone (0x00BBGGRR).
        let dark = ask.look.dark;
        let bar = match ask.look.tint {
            Some(_) => ask.look.bar().iter().rev().fold(0, |all, v| all << 8 | (v * 255.0).round() as u32),
            None => if dark { 0x211C1B } else { 0xF8F5F3 },
        };
        let (id, gen) = (ask.hwnd, ask.gen);
        last = Some(key);
        post(move |a| {
            let (Some(win), Some(g)) = (&a.settings_win, &mut a.glass) else { return };
            if g.hwnd != id || gen <= g.shown_gen {
                return;
            }
            g.shown_gen = gen;
            attribute(id, DWMWA_CAPTION_COLOR, bar);
            attribute(id, DWMWA_TEXT_COLOR, if dark { 0xFFFFFF } else { 0x1A1A1A });
            let p = win.global::<Prefs>();
            p.set_glass(slint::Image::from_rgba8_premultiplied(buf));
            p.set_glass_dark(dark);
            win.global::<Panes>().set_painted(true);
            if !g.uncloaked {
                g.uncloaked = true;
                after(Duration::from_millis(60), move || {
                    settings_frame::open();
                    attribute(id, DWMWA_CLOAK, 0);
                });
            }
        });
    }
}
