//! Monitor brightness over DDC/CI.

use crate::*;

impl App {
    pub(crate) fn bright_step(&mut self, delta: i32) {
        paths::log(&format!("bright step {delta}"));
        if self.monitors.is_empty() {
            if self.monitors_loading {
                self.pending_bright_delta += delta;
            } else {
                self.warn(tr("No DDC/CI monitors"));
            }
            return;
        }
        if self.settings.brightness_link {
            if let Some(base) = self.monitors.iter().map(|m| m.level).find(|&l| l >= 0) {
                self.set_level(0, step(base as u32, delta) as i32);
            } else {
                // No monitor has answered its first DDC read yet: queue the delta instead of
                // jumping from an assumed 50%.
                self.pending_bright_delta += delta;
                self.reread_monitors();
                return;
            }
        } else {
            let mut any_known = false;
            for i in 0..self.monitors.len() {
                let cur = self.monitors[i].level;
                if cur < 0 {
                    self.monitors[i].pending_delta += delta;
                    if let Some(tx) = &self.monitors[i].tx {
                        tx.send(ddc::Cmd::Read);
                    }
                } else {
                    any_known = true;
                    self.set_level(i, step(cur as u32, delta) as i32);
                }
            }
            if !any_known {
                return;
            }
        }
        self.show_brightness_notice();
        self.update_flyout();
    }

    fn show_brightness_notice(&self) {
        let lv: Vec<String> = self.monitors.iter().filter(|m| m.level >= 0).map(|m| format!("{}%", m.level)).collect();
        if lv.is_empty() {
            return;
        }
        let one = self.settings.brightness_link || lv.len() == 1;
        let shown = if one { lv[0].clone() } else { lv.join(" · ") };
        let level = one.then(|| self.monitors.iter().find(|m| m.level >= 0).map_or(0, |m| m.level.clamp(0, 100) as u8));
        self.show_notice(&Notice::new(glyph::BRIGHTNESS, notice::AMBER, &fill("Brightness {}", &[&shown])).value(&shown, level), osd::SHORT_MS);
    }

    pub(crate) fn on_ddc_read(&mut self, edid: &str, cur: u32, max: u32) {
        paths::log(&format!("ddc read {edid} {cur}/{max}"));
        let cal = self.settings.calibration(edid);
        let Some(idx) = self.monitors.iter().position(|m| m.edid == edid) else { return };
        self.monitors[idx].hw_max = max;
        self.monitors[idx].level = cal.to_level(cur) as i32;
        let mut applied_pending = false;
        if self.settings.brightness_link && self.pending_bright_delta != 0 {
            let d = std::mem::take(&mut self.pending_bright_delta);
            let base = self.monitors[idx].level.max(0) as u32;
            self.set_level(0, step(base, d) as i32);
            applied_pending = true;
        } else if !self.settings.brightness_link {
            let d = std::mem::take(&mut self.monitors[idx].pending_delta) + std::mem::take(&mut self.pending_bright_delta);
            if d != 0 {
                let base = self.monitors[idx].level.max(0) as u32;
                self.set_level(idx, step(base, d) as i32);
                applied_pending = true;
            }
        }
        if applied_pending {
            self.show_brightness_notice();
        }
        self.update_flyout();
    }

    /// Enumerates DDC/CI monitors and EDID friendly names on a short-lived worker thread so
    /// startup and `WM_DEVICECHANGE` never block the message pump. Stale generations are ignored,
    /// and known levels carry over by EDID.
    pub(crate) fn load_monitors(&mut self) {
        self.monitors_gen = self.monitors_gen.wrapping_add(1);
        let gen = self.monitors_gen;
        self.monitors_loading = true;
        let _ = std::thread::Builder::new().name("ddc-enum".into()).spawn(move || {
            let found: Vec<(ddc::Monitor, String)> = ddc::monitors()
                .into_iter()
                .map(|m| {
                    let name = ddc::friendly_name(&m.edid).unwrap_or_else(|| m.edid.clone());
                    (m, name)
                })
                .collect();
            post(move |a| a.on_monitors_loaded(gen, found));
        });
    }

    fn on_monitors_loaded(&mut self, gen: u64, found: Vec<(ddc::Monitor, String)>) {
        if gen != self.monitors_gen {
            return;
        }
        self.monitors_loading = false;
        let prev: std::collections::HashMap<String, (i32, u32, i32)> = self
            .monitors
            .drain(..)
            .map(|m| (m.edid, (m.level, m.hw_max, m.pending_delta)))
            .collect();
        for (m, name) in found {
            let edid = m.edid.clone();
            let (level, hw_max, pending_delta) = prev.get(&edid).copied().unwrap_or((-1, 100, 0));
            let tx = ddc::worker(m, |e, c, x| {
                let e = e.to_string();
                post(move |a| a.on_ddc_read(&e, c, x));
            });
            tx.send(ddc::Cmd::Read);
            self.monitors.push(Mon { edid, name, tx: Some(tx), level, hw_max, pending_delta });
        }
        if self.monitors.is_empty() && self.pending_bright_delta != 0 {
            self.pending_bright_delta = 0;
            self.warn(tr("No DDC/CI monitors"));
        }
        self.update_flyout();
        self.update_settings_window();
    }

    pub(crate) fn reread_monitors(&mut self) {
        for tx in self.monitors.iter().filter_map(|m| m.tx.as_ref()) {
            tx.send(ddc::Cmd::Read);
        }
    }

}
