//! The menu that opens from the tray icon: what it shows, and opening and closing it.

use crate::*;

impl App {
    /// The master volume as shown, 0 to 1: Sonar's own when Sonar is the default output.
    pub(crate) fn master(&self) -> f32 {
        if self.master_is_sonar() { self.sonar.as_ref().and_then(|s| s.master).unwrap_or(self.snap.master) } else { self.snap.master }
    }

    pub(crate) fn app_rows(&self, scale: f32) -> Vec<AppRow> {
        self.snap
            .sessions
            .iter()
            .map(|s| AppRow { pid: s.pid as i32, name: self.icons.label(s.pid, &s.name).into(), volume: s.volume, muted: s.muted, icon: self.icons.get(s.pid, &s.name, scale), playing: s.playing })
            .collect()
    }

    fn menu_scale(&self) -> f32 {
        self.menu.as_ref().map(|m| m.scale).unwrap_or_else(|| self.flyout.made().map_or(1.0, |f| f.window().scale_factor().max(1.0)))
    }

    /// The same in the menu's order.
    fn menu_rows(&self) -> Vec<AppRow> {
        let mut rows: Vec<_> = self.snap.sessions.iter().map(|s| self.menu_apps.iter().position(|n| *n == s.name).unwrap_or(usize::MAX)).zip(self.app_rows(self.menu_scale())).collect();
        rows.sort_by_key(|r| r.0);
        rows.into_iter().map(|r| r.1).collect()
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
        sync(f.get_apps(), self.menu_rows(), |m| f.set_apps(m));
        f.set_lead(self.monitors.iter().position(|m| m.level >= 0).unwrap_or(0) as i32);
        sync(f.get_monitors(), self.monitor_rows(), |m| f.set_monitors(m));
    }

    /// The menu, the battery card and what Settings shows live, as far as they are there.
    pub(crate) fn update_flyout(&self) {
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
        self.update_live();
    }

    fn fill_menu(&self, f: &Flyout) {
        let setups = self.settings.setups.iter().enumerate().map(|(i, s)| Choice { name: s.name.as_str().into(), active: Some(i) == self.current }).collect();
        sync(f.get_setups(), setups, |m| f.set_setups(m));
        let outputs = self
            .sonar
            .iter()
            .flat_map(|s| s.outputs.iter().map(|d| Choice { name: litetray_core::sonar::short_name(&d.name).into(), active: s.current.as_deref() == Some(d.id.as_str()) }))
            .collect();
        sync(f.get_outputs(), outputs, |m| f.set_outputs(m));
        let out = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.clone()).unwrap_or_else(|| tr("Output").into());
        let short = if self.master_is_sonar() { tr("Sonar master").to_string() } else { out.split(" (").next().unwrap_or(&out).to_string() };
        f.set_output_name(short.into());
        self.update_sliders();
        f.set_link(self.settings.brightness_link);
        f.set_keep_awake(self.keep_awake);
        f.set_apollo_shown(self.settings.apollo);
        f.set_apollo(self.apollo_on);
        f.set_status(self.status.as_str().into());
        sync(f.get_batteries(), self.present_batteries().into_iter().map(|b| self.board_battery(b)).collect(), |m| f.set_batteries(m));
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
        self.fill_menu(&self.flyout);
        self.show_menu(click);
    }

    /// A pane's name was pressed: its page in Settings, in front.
    pub(crate) fn settings_from_menu(&mut self, page: i32) {
        self.hide_menu();
        self.open_settings();
        let Some(w) = &self.settings_win else { return };
        w.global::<Prefs>().set_page(page);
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
