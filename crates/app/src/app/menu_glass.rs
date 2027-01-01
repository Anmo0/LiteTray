//! Where the menu opens and the glass it is made of.
//!
//! Windows blurs what is behind each pane, live; between them there is no window to see. The picture that lies over it is painted into the
//! menu's first frame: it opens finished. Windows keeps it hidden ("cloaked") for the few
//! milliseconds until that frame is drawn. Closing the menu lets go of the picture.

use super::settings_glass::attribute;
use crate::*;
use litetray::live_glass;
use litetray_core::glass::{self, Look};
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_WINDOW_CORNER_PREFERENCE};

/// The corners of its panes, as in menu.slint.
const RADIUS: f32 = glass::MENU_RADIUS;
/// Between the menu and the edges of the screen, in screen pixels.
const GAP: i32 = 12;
/// Longest wait for the first frame and for the list of apps that play now.
const PATIENCE: Duration = Duration::from_millis(250);
const APPS_WAIT: Duration = Duration::from_millis(70);

/// A pane's place in the menu: x, y, width, height, corner radius.
type Spot = (f32, f32, f32, f32, f32);

/// Lives while the menu is open.
pub(crate) struct MenuGlass {
    /// Windows gives no live glass now, so the menu is solid.
    solid: bool,
    work: RECT,
    /// The tray icon (or real click point) it belongs to.
    anchor: RECT,
    /// Target monitor scale factor, used for exact-pixel app icons and glass.
    pub(crate) scale: f32,
    /// What the glass in it was painted for: size, look, panes.
    painted: Option<(i32, i32, Look, Vec<Spot>)>,
    since: Instant,
    /// How long after the click the glass was painted, for the log.
    ready: Duration,
    /// The apps that play now are known, so they stand first.
    pub(crate) sorted: bool,
    shown: bool,
    under: live_glass::Panes,
}

/// A window of panes that stand alone has no corners, edge or shadow of its own; a solid one has
/// Windows' own.
pub(crate) fn stand_alone(hwnd: HWND, on: bool) {
    const DO_NOT_ROUND: u32 = 1;
    const ROUND: u32 = 2;
    const NO_COLOUR: u32 = 0xFFFF_FFFE;
    const DEFAULT_COLOUR: u32 = 0xFFFF_FFFF;
    attribute(hwnd.0 as isize, DWMWA_WINDOW_CORNER_PREFERENCE, if on { DO_NOT_ROUND } else { ROUND });
    attribute(hwnd.0 as isize, DWMWA_BORDER_COLOR, if on { NO_COLOUR } else { DEFAULT_COLOUR });
}

impl MenuGlass {
    fn lay(&mut self, hwnd: HWND) {
        if let Some(p) = self.painted.as_ref().filter(|_| !self.solid) {
            self.under.lay(hwnd, &p.3);
        }
    }

    pub(crate) fn on_screen(&self) -> bool {
        self.shown
    }
}

impl App {
    /// Resolves a trustworthy screen anchor for the tray icon, protecting against Windows 11's
    /// Arabic/RTL Hidden Icons overflow bug where `Shell_NotifyIconGetRect` reports the opposite side.
    pub(crate) fn resolve_tray_anchor(&self, click: Option<POINT>) -> RECT {
        let tray = self.tray.rect();
        let mon = unsafe {
            if let Some(p) = click {
                MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
            } else if let Some(r) = tray.filter(|r| r.right > r.left && r.bottom > r.top) {
                MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST)
            } else {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
            }
        };
        let (screen, _, _) = monitor_info(mon);
        let four = |r: RECT| (r.left, r.top, r.right, r.bottom);
        let (l, t, r, b) = litetray_core::placement::tray_anchor(
            tray.map(four),
            click.map(|p| (p.x, p.y)),
            four(screen),
            taskbar::notify_rect(mon),
        );
        RECT { left: l, top: t, right: r, bottom: b }
    }

    /// Above the tray edge (right side on English Windows, left side on Arabic Windows).
    pub(crate) fn show_menu(&mut self, click: Option<POINT>) {
        let anchor = self.resolve_tray_anchor(click);
        let work = popup_work(&anchor);
        let dpi = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) }).2;
        let scale = dpi.max(96) as f32 / 96.0;
        self.flyout.set_listing(false);
        let mut under = live_glass::Panes::default();
        let solid = !under.ready(1);
        // When hover prewarm already fetched a fresh session snapshot, skip the 70ms APPS_WAIT stall.
        let fresh_snap = self.snap_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        self.menu = Some(MenuGlass { under, solid, work, anchor, scale, painted: None, since: Instant::now(), ready: Duration::ZERO, sorted: fresh_snap, shown: false });
        // Ensure app icons match the target monitor's exact physical DPI before first draw.
        self.update_sliders();
        self.fill_menu_buttons();
        let r = self.menu_place(scale);
        self.paint_menu(scale);
        if let Some(m) = &mut self.menu {
            m.ready = m.since.elapsed();
        }
        // The very first time there is no window to hide yet, so it starts off the screen.
        match self.flyout_hwnd {
            Some(h) => {
                attribute(h.0 as isize, DWMWA_CLOAK, 1);
                stand_alone(h, !solid);
            }
            None => self.flyout.window().set_position(slint::PhysicalPosition::new(-32000, -32000)),
        }
        let _ = self.flyout.show();
        self.hook_flyout();
        self.flyout.window().set_position(slint::PhysicalPosition::new(r.left, r.top));
        if let Some(hwnd) = self.flyout_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
        let since = self.menu.as_ref().map(|m| m.since);
        for wait in [APPS_WAIT, PATIENCE] {
            after(wait, move || with_app(move |a| {
                if a.menu.as_ref().map(|m| m.since) == since {
                    a.reveal_menu();
                }
            }));
        }
    }

    pub(crate) fn hide_menu(&mut self) {
        if let Some(h) = self.flyout_hwnd {
            attribute(h.0 as isize, DWMWA_CLOAK, 1);
        }
        let _ = self.flyout.hide();
        self.flyout_hidden_at = Instant::now();
        self.menu = None;
        self.flyout.set_glass(Default::default());
        self.rest();
    }

    fn hook_flyout(&mut self) {
        if self.flyout_hwnd.is_some() {
            return;
        }
        self.flyout_hwnd = popup_setup(self.flyout.window(), POPUP_FLYOUT);
        if let Some(h) = self.flyout_hwnd {
            attribute(h.0 as isize, DWMWA_CLOAK, 1);
            stand_alone(h, self.menu.as_ref().is_some_and(|m| !m.solid));
        }
        self.flyout.window().on_winit_window_event(|_, e| {
            match e {
                // Posted, so it comes after this frame is drawn.
                WindowEvent::RedrawRequested => with_app(|a| {
                    if a.menu.as_ref().is_some_and(|m| !m.shown) {
                        post(|a| a.reveal_menu());
                    }
                }),
                WindowEvent::ScaleFactorChanged { .. } => post(|a| a.shape_menu()),
                _ => {}
            }
            EventResult::Propagate
        });
    }

    /// Shows the finished menu: glass for this theme and size, and the playing apps in front. Not
    /// longer than `PATIENCE`.
    fn reveal_menu(&mut self) {
        let (Some(h), dark) = (self.flyout_hwnd, self.flyout.get_dark()) else { return };
        let Some(m) = &mut self.menu else { return };
        let ready = m.painted.as_ref().is_some_and(|p| p.2.dark == dark) && (m.sorted || m.since.elapsed() >= APPS_WAIT);
        if !m.shown && (ready || m.since.elapsed() >= PATIENCE) {
            m.shown = true;
            m.lay(h);
            attribute(h.0 as isize, DWMWA_CLOAK, 0);
            paths::log(&format!("menu: painted at {} ms, open at {}", m.ready.as_millis(), m.since.elapsed().as_millis()));
        }
    }

    /// Where it goes now, in screen pixels; also tells it how much room there is.
    fn menu_place(&self, scale: f32) -> RECT {
        let Some(m) = &self.menu else { return RECT::default() };
        self.flyout.set_room((m.work.bottom - m.work.top - 2 * GAP) as f32 / scale);
        let (w, h) = ((412.0 * scale).round() as i32, (self.flyout.get_tall() * scale).round() as i32);
        let x = litetray_core::placement::flyout_x(
            (m.anchor.left, m.anchor.top, m.anchor.right, m.anchor.bottom),
            w,
            (m.work.left, m.work.top, m.work.right, m.work.bottom),
            GAP,
        );
        let y = (m.work.bottom - h - GAP).max(m.work.top);
        RECT { left: x, top: y, right: x + w, bottom: y + h }
    }

    /// Its content changed its shape, or the theme or scaling changed.
    pub(crate) fn shape_menu(&mut self) {
        if self.menu.is_none() || !self.flyout.is_open() {
            return;
        }
        let scale = self.flyout.window().scale_factor();
        let rescaled = self.menu.as_mut().is_some_and(|m| {
            let changed = (m.scale - scale).abs() > 0.001;
            m.scale = scale;
            changed
        });
        if rescaled {
            self.update_sliders();
            self.fill_menu_buttons();
        }
        let r = self.menu_place(scale);
        self.paint_menu(scale);
        self.flyout.window().set_position(slint::PhysicalPosition::new(r.left, r.top));
        self.lay_menu();
    }

    /// The menu moved, changed its size or came to the front: its glass goes with it.
    pub(crate) fn lay_menu(&mut self) {
        if let (Some(h), Some(m)) = (self.flyout_hwnd, &mut self.menu) {
            if m.shown {
                m.lay(h);
            }
        }
    }

    fn paint_menu(&mut self, scale: f32) {
        let r = self.menu_place(scale);
        let f = &self.flyout;
        let (w, h, dark, down) = (r.right - r.left, r.bottom - r.top, f.get_dark(), f.get_scrolled());
        let panes: Vec<Spot> = f.get_spots().iter().filter(|p| p.w > 0.0 && p.h > 0.0).map(|p| (p.x * scale, (p.y + down) * scale, p.w * scale, p.h * scale, RADIUS.min(p.h / 2.0) * scale)).collect();
        let look = self.look(dark, self.menu.as_ref().is_some_and(|m| m.solid), scale);
        let now = (w, h, look, panes);
        let Some(m) = &mut self.menu else { return };
        if w <= 0 || h <= 0 || m.painted.as_ref() == Some(&now) {
            return;
        }
        m.under.look_through(look.clear.lens(dark));
        let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
        glass::floating_into(w, h, &now.3, look, buf.make_mut_bytes());
        f.set_glass(slint::Image::from_rgba8_premultiplied(buf));
        f.set_glass_dark(dark);
        m.painted = Some(now);
    }
}
