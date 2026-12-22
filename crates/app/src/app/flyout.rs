//! The flyout panel: its sliders and where it opens.

use crate::*;

impl App {
    /// The master volume as shown, 0 to 1: Sonar's own when Sonar is the default output.
    pub(crate) fn master(&self) -> f32 {
        if self.master_is_sonar() { self.sonar.as_ref().and_then(|s| s.master).unwrap_or(self.snap.master) } else { self.snap.master }
    }

    pub(crate) fn app_rows(&self) -> Vec<AppRow> {
        self.snap.sessions.iter().map(|s| AppRow { pid: s.pid as i32, name: s.name.as_str().into(), volume: s.volume, icon: self.icons.get(s.pid, &s.name) }).collect()
    }

    pub(crate) fn monitor_rows(&self) -> Vec<MonitorRow> {
        self.monitors.iter().map(|m| MonitorRow { name: m.name.as_str().into(), level: m.level }).collect()
    }

    /// Only the slider rows (master, apps, monitors), here and in Settings: cheap enough to run
    /// on every drag step.
    pub(crate) fn update_sliders(&self) {
        let f = &self.flyout;
        f.set_master(self.master());
        sync(f.get_apps(), self.app_rows(), |m| f.set_apps(m));
        sync(f.get_monitors(), self.monitor_rows(), |m| f.set_monitors(m));
        self.update_levels();
    }

    pub(crate) fn update_flyout(&self) {
        let f = &self.flyout;
        let chips: Vec<SetupChip> = self.settings.setups.iter().enumerate().map(|(i, s)| SetupChip { name: s.name.as_str().into(), active: Some(i) == self.current, index: i as i32 }).collect();
        f.set_setup_rows(chip_rows(chips));
        let outs: Vec<SetupChip> = match &self.sonar {
            Some(s) => s
                .outputs
                .iter()
                .enumerate()
                .map(|(i, d)| SetupChip { name: litetray_core::sonar::short_name(&d.name).into(), active: s.current.as_deref() == Some(d.id.as_str()), index: i as i32 })
                .collect(),
            None => Vec::new(),
        };
        f.set_sonar_rows(chip_rows(outs));
        let out = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.clone()).unwrap_or_else(|| "Output".into());
        let short = if self.master_is_sonar() { "Sonar master".to_string() } else { out.split(" (").next().unwrap_or(&out).to_string() };
        f.set_output_name(short.into());
        self.update_sliders();
        f.set_link(self.settings.brightness_link);
        f.set_keep_awake(self.keep_awake);
        f.set_apollo_shown(self.settings.apollo);
        f.set_apollo(self.apollo_on);
        f.set_status(self.status.as_str().into());
        let bats = self.battery_rows();
        sync(f.get_batteries(), bats.clone(), |m| f.set_batteries(m));
        self.card.set_style(self.settings.battery_style as i32);
        sync(self.card.get_batteries(), bats, |m| self.card.set_batteries(m));
        self.update_live();
    }

    pub(crate) fn toggle_flyout(&mut self) {
        if self.flyout.window().is_visible() {
            let _ = self.flyout.hide();
            return;
        }
        // A click on the tray icon first deactivates (hides) the flyout; don't reopen it.
        if self.flyout_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        let _ = self.battery_tx.send(batteries::Cmd::ReadNow);
        if self.settings.sonar {
            let _ = self.sonar_tx.send(sonar::Cmd::Refresh);
        }
        if self.settings.apollo && !self.apollo_busy {
            self.apollo_on = apollo::running();
        }
        self.reread_monitors();
        self.update_flyout();
        self.flyout.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.flyout.show();
        self.hook_flyout();
        post(|a| a.place_flyout());
    }

    pub(crate) fn hook_flyout(&mut self) {
        if self.flyout_hwnd.is_some() {
            return;
        }
        let wh = self.flyout.window().window_handle();
        let Ok(h) = wh.window_handle() else { return };
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let hwnd = HWND(w.hwnd.get() as _);
            unsafe {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
                let _ = SetWindowSubclass(hwnd, Some(popup_subclass), 1, POPUP_FLYOUT);
                // Windows 11 rounded corners (8px) with the system border: the outer radius
                // the flyout's inner elements are measured from.
                let round: i32 = 2; // DWMWCP_ROUND
                let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE,
                    &round as *const i32 as _,
                    4,
                );
            }
            self.flyout_hwnd = Some(hwnd);
        }
    }

    /// Bottom-right above the tray icon, inside the work area of its monitor.
    pub(crate) fn place_flyout(&mut self) {
        let size = self.flyout.window().size();
        let anchor = self.tray.rect().unwrap_or_else(|| {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            RECT { left: p.x, top: p.y, right: p.x, bottom: p.y }
        });
        let work = popup_work(&anchor);
        let gap = 12;
        let w = size.width as i32;
        let h = size.height as i32;
        let x = (anchor.right - w).clamp(work.left + gap, (work.right - w - gap).max(work.left));
        let y = (work.bottom - h - gap).max(work.top);
        self.flyout.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.flyout_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

}
