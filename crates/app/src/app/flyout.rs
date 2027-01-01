//! The menu that opens from the tray icon: what it shows, and opening and closing it.

use crate::*;
use litetray_core::custom;

impl App {
    /// The master volume as shown, 0 to 1: Sonar's own when Sonar is the default output.
    pub(crate) fn master(&self) -> f32 {
        if self.master_is_sonar() { self.sonar.as_ref().and_then(|s| s.master).unwrap_or(self.snap.master) } else { self.snap.master }
    }

    pub(crate) fn app_rows(&self, scale: f32) -> Vec<AppRow> {
        self.snap
            .sessions
            .iter()
            .enumerate()
            .map(|(i, s)| AppRow {
                pid: s.pid as i32,
                name: self.icons.label(s).into(),
                volume: s.volume,
                muted: s.muted,
                icon: self.icons.get(s, scale, i < 5),
                playing: s.playing,
            })
            .collect()
    }

    pub(crate) fn menu_scale(&self) -> f32 {
        self.menu.as_ref().map(|m| m.scale).unwrap_or_else(|| self.flyout.made().map_or(1.0, |f| f.window().scale_factor().max(1.0)))
    }

    /// Best-effort scale factor for icon prewarming: uses the active menu's scale, or the monitor
    /// under the mouse cursor during hover prewarm (important on mixed-DPI multi-monitor setups).
    pub(crate) fn cursor_or_menu_scale(&self) -> f32 {
        if let Some(m) = &self.menu {
            return m.scale;
        }
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            let mon = unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) };
            let dpi = monitor_info(mon).2;
            if dpi >= 96 {
                return dpi as f32 / 96.0;
            }
        }
        self.menu_scale()
    }

    /// The same in the menu's order, prioritizing the <=5 visible rows first for icon loading.
    fn menu_rows(&self) -> Vec<AppRow> {
        let scale = self.menu_scale();
        let mut ordered: Vec<(usize, &litetray::audio::AppSession)> = self
            .snap
            .sessions
            .iter()
            .map(|s| (self.menu_apps.iter().position(|n| *n == s.name).unwrap_or(usize::MAX), s))
            .collect();
        ordered.sort_by_key(|r| r.0);
        ordered
            .into_iter()
            .enumerate()
            .map(|(i, (_, s))| AppRow {
                pid: s.pid as i32,
                name: self.icons.label(s).into(),
                volume: s.volume,
                muted: s.muted,
                icon: self.icons.get(s, scale, i < 5),
                playing: s.playing,
            })
            .collect()
    }

    /// Called on the UI thread when the background COM STA icon worker finishes an icon.
    pub(crate) fn on_icon_ready(&mut self, path: String, px: u32, buf: Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>) {
        if !self.icons.finish(path, px, buf) {
            return;
        }
        if self.flyout.is_open() || self.settings_win.as_ref().is_some_and(|w| w.window().is_visible()) {
            self.update_sliders();
            self.fill_menu_buttons();
            self.fill_buttons();
            self.fill_programs();
        }
    }

    /// New sessions came in. Until the menu is on the screen its apps may still be sorted anew;
    /// after that each stays where it is.
    pub(crate) fn order_apps(&mut self) {
        use litetray_core::mixer;
        let rows: Vec<_> = self.snap.sessions.iter().map(|s| mixer::AppRow { pid: s.pid, name: s.name.clone(), volume: s.volume, muted: s.muted, playing: s.playing }).collect();
        let settled = self.menu.as_ref().is_some_and(|m| m.on_screen());
        self.menu_apps = mixer::order(&rows, if settled { &self.menu_apps } else { &[] });
        if let Some(m) = &mut self.menu {
            m.sorted = true;
        }
    }

    pub(crate) fn monitor_rows(&self) -> Vec<MonitorRow> {
        self.monitors.iter().map(|m| MonitorRow { name: m.name.as_str().into(), level: m.level }).collect()
    }

    /// Only the slider rows (master, apps, monitors), here and in Settings: cheap enough to run
    /// on every drag step.
    pub(crate) fn update_sliders(&self) {
        if !in_windows() {
            return self.show_below();
        }
        self.update_levels();
        let Some(f) = self.flyout.made() else { return };
        f.set_master(self.master());
        f.set_master_muted(self.master_muted());
        sync(f.get_apps(), if self.in_menu(custom::APPS) { self.menu_rows() } else { Vec::new() }, |m| f.set_apps(m));
        f.set_lead(self.monitors.iter().position(|m| m.level >= 0).unwrap_or(0) as i32);
        sync(f.get_monitors(), self.monitor_rows(), |m| f.set_monitors(m));
    }

    /// Updates flyout and battery card without running `update_live()` (used when
    /// `update_settings_window()` is immediately called next, avoiding a double `update_live`).
    pub(crate) fn update_flyout_no_live(&self) {
        if !in_windows() {
            return self.show_below();
        }
        if let Some(c) = self.card.made() {
            c.set_style(self.settings.battery_style as i32);
            sync(c.get_batteries(), self.battery_rows(), |m| c.set_batteries(m));
        }
        if let Some(f) = self.flyout.made() {
            self.fill_menu(f);
        }
    }

    /// The menu, the battery card and what Settings shows live, as far as they are there.
    pub(crate) fn update_flyout(&self) {
        if !in_windows() {
            return self.show_below();
        }
        self.update_flyout_no_live();
        self.update_live();
    }

    fn fill_menu(&self, f: &Flyout) {
        sync(f.get_order(), self.menu_order(), |m| f.set_order(m));
        f.set_awake_shown(self.awake_shown());
        f.set_close_shown(self.in_menu(custom::CLOSE));
        // Everything else is as it was the next time LiteTray starts.
        f.set_stops(
            match (self.pomodoro.phase().is_some(), self.keep_awake) {
                (true, true) => tr("The Pomodoro and Keep awake stop."),
                (true, false) => tr("The Pomodoro stops."),
                (false, true) => tr("Keep awake turns off."),
                _ => "",
            }
            .into(),
        );
        let setups = self.settings.setups.iter().filter(|_| self.in_menu(custom::SETUPS)).enumerate().map(|(i, s)| Choice { name: s.name.as_str().into(), active: Some(i) == self.current }).collect();
        sync(f.get_setups(), setups, |m| f.set_setups(m));
        let outputs = self
            .sonar
            .iter()
            .filter(|_| self.in_menu(custom::OUTPUTS))
            .flat_map(|s| s.outputs.iter().map(|d| Choice { name: litetray_core::sonar::short_name(&d.name).into(), active: s.current.as_deref() == Some(d.id.as_str()) }))
            .collect();
        sync(f.get_outputs(), outputs, |m| f.set_outputs(m));
        let out = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.clone()).unwrap_or_else(|| tr("Output").into());
        let short = if self.master_is_sonar() { tr("Sonar master").to_string() } else { out.split(" (").next().unwrap_or(&out).to_string() };
        f.set_output_name(short.into());
        self.update_sliders();
        self.fill_menu_buttons();
        f.set_link(self.settings.brightness_link);
        f.set_keep_awake(self.keep_awake);
        f.set_apollo_shown(self.apollo_shown());
        f.set_apollo(self.apollo_on);
        f.set_status(self.status.as_str().into());
        sync(f.get_batteries(), self.shown_batteries().into_iter().map(|b| self.board_battery(b)).collect(), |m| f.set_batteries(m));
    }

    pub(crate) fn toggle_flyout(&mut self, click: Option<POINT>) {
        if self.hand_over(Open::Menu(click.map(|p| (p.x, p.y)))) {
            return;
        }
        if self.flyout.is_open() {
            self.hide_menu();
            return;
        }
        // A click on the tray icon first deactivates (hides) the menu; don't reopen it.
        if self.flyout_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        self.tell(Act::Opened(Kind::Menu));
        self.awake_seen.set(false);
        self.icons.look_again();
        self.flyout.set_asking(false);
        self.fill_menu(&self.flyout);
        self.show_menu(click);
    }

    /// A pane's name was pressed: its page in Settings, in front.
    pub(crate) fn settings_from_menu(&mut self, page: i32) {
        self.hide_menu();
        self.open_settings();
        let Some(w) = &self.settings_win else { return };
        w.global::<Prefs>().set_page(page);
        if page == 8 {
            // "Choose what shows", from a menu with nothing in it.
            w.global::<Custom>().set_tab(0);
        }
        if let Ok(RawWindowHandle::Win32(h)) = w.window().window_handle().window_handle().map(|h| h.as_raw()) {
            let hwnd = HWND(h.hwnd.get() as _);
            unsafe {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            }
        }
        self.ask_glass();
    }
}
