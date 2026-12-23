//! Where the menu opens and the glass it is made of.
//!
//! The screen is read just before the menu shows, so nothing has to be left out of the picture,
//! and the glass is painted into its first frame: it opens finished. Windows keeps it hidden
//! ("cloaked") for the few milliseconds until that frame is drawn. The picture lives as long as
//! the menu is open, and closing the menu lets go of it.

use super::settings_glass::{attribute, Desk, BLUR};
use crate::*;
use litetray_core::glass::{self, Scene};
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use windows::Win32::Graphics::Dwm::DWMWA_CLOAK;

/// The corners of its panes, as in menu.slint.
const RADIUS: f32 = 14.0;
/// Between the menu and the edges of the screen, in screen pixels.
const GAP: i32 = 12;
/// Longest wait for the first frame and for the list of apps that play now.
const PATIENCE: Duration = Duration::from_millis(250);
const APPS_WAIT: Duration = Duration::from_millis(70);

/// Lives while the menu is open.
pub(crate) struct MenuGlass {
    desk: Option<Desk>,
    work: RECT,
    /// The tray icon it belongs to: its right edge.
    right: i32,
    /// What the glass in it was painted for: size, theme, scale, panes.
    painted: Option<(i32, i32, bool, f32, Vec<(f32, f32, f32, f32, f32)>)>,
    since: Instant,
    /// How long after the click the screen was read and the glass painted, for the log.
    looked: Duration,
    ready: Duration,
    /// The apps that play now are known, so they stand first.
    pub(crate) sorted: bool,
    shown: bool,
}

impl MenuGlass {
    pub(crate) fn on_screen(&self) -> bool {
        self.shown
    }
}

impl App {
    /// Bottom-right above the tray icon, inside the work area of its monitor.
    pub(crate) fn show_menu(&mut self) {
        let anchor = self.tray.rect().unwrap_or_else(|| {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            RECT { left: p.x, top: p.y, right: p.x, bottom: p.y }
        });
        let work = popup_work(&anchor);
        let dpi = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) }).2;
        let scale = dpi.max(96) as f32 / 96.0;
        self.flyout.set_listing(false);
        self.menu = Some(MenuGlass { desk: None, work, right: anchor.right, painted: None, since: Instant::now(), looked: Duration::ZERO, ready: Duration::ZERO, sorted: false, shown: false });
        let r = self.menu_place(scale);
        if let Some(m) = &mut self.menu {
            // With room above it: it may still grow (Sonar's outputs, a device).
            m.desk = Desk::part(RECT { left: r.left - 24, top: (r.top - 160).max(work.top), right: r.right + GAP, bottom: work.bottom });
            m.looked = m.since.elapsed();
        }
        self.paint_menu(scale);
        if let Some(m) = &mut self.menu {
            m.ready = m.since.elapsed();
        }
        // The very first time there is no window to hide yet, so it starts off the screen.
        match self.flyout_hwnd {
            Some(h) => attribute(h.0 as isize, DWMWA_CLOAK, 1),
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
            slint::Timer::single_shot(wait, move || with_app(move |a| {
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
    }

    fn hook_flyout(&mut self) {
        if self.flyout_hwnd.is_some() {
            return;
        }
        self.flyout_hwnd = popup_setup(self.flyout.window(), POPUP_FLYOUT);
        if let Some(h) = self.flyout_hwnd {
            attribute(h.0 as isize, DWMWA_CLOAK, 1);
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
        let ready = m.painted.as_ref().is_some_and(|p| p.2 == dark) && (m.sorted || m.since.elapsed() >= APPS_WAIT);
        if !m.shown && (ready || m.since.elapsed() >= PATIENCE) {
            m.shown = true;
            attribute(h.0 as isize, DWMWA_CLOAK, 0);
            paths::log(&format!("menu: screen read at {} ms, painted at {}, open at {}", m.looked.as_millis(), m.ready.as_millis(), m.since.elapsed().as_millis()));
        }
    }

    /// Where it goes now, in screen pixels; also tells it how much room there is.
    fn menu_place(&self, scale: f32) -> RECT {
        let Some(m) = &self.menu else { return RECT::default() };
        self.flyout.set_room((m.work.bottom - m.work.top - 2 * GAP) as f32 / scale);
        let (w, h) = ((400.0 * scale).round() as i32, (self.flyout.get_tall() * scale).round() as i32);
        let x = (m.right - w).clamp(m.work.left + GAP, (m.work.right - w - GAP).max(m.work.left + GAP));
        let y = (m.work.bottom - h - GAP).max(m.work.top);
        RECT { left: x, top: y, right: x + w, bottom: y + h }
    }

    /// Its content changed its shape, or the theme or scaling changed.
    pub(crate) fn shape_menu(&mut self) {
        if self.menu.is_none() || !self.flyout.window().is_visible() {
            return;
        }
        let scale = self.flyout.window().scale_factor();
        let r = self.menu_place(scale);
        self.paint_menu(scale);
        self.flyout.window().set_position(slint::PhysicalPosition::new(r.left, r.top));
    }

    fn paint_menu(&mut self, scale: f32) {
        let r = self.menu_place(scale);
        let f = &self.flyout;
        let (w, h, dark, down) = (r.right - r.left, r.bottom - r.top, f.get_dark(), f.get_scrolled());
        let panes: Vec<_> = f.get_spots().iter().filter(|p| p.w > 0.0 && p.h > 0.0).map(|p| (p.x * scale, (p.y + down) * scale, p.w * scale, p.h * scale, RADIUS * scale)).collect();
        let now = (w, h, dark, scale, panes);
        let Some(m) = &mut self.menu else { return };
        if w <= 0 || h <= 0 || m.painted.as_ref() == Some(&now) {
            return;
        }
        let mut scene = m.desk.as_ref().and_then(|d| d.scene(r, BLUR * scale)).unwrap_or_else(|| Scene::plain(if dark { 0x101014 } else { 0xF0F0F4 }));
        scene.light_up(litetray::appicon::accent(), dark);
        let px = glass::window(&scene, w, h, &now.4, dark, scale);
        f.set_glass(slint::Image::from_rgb8(slint::SharedPixelBuffer::clone_from_slice(&px, w as u32, h as u32)));
        f.set_glass_dark(dark);
        m.painted = Some(now);
    }
}
