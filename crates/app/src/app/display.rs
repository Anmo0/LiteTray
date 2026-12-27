//! Monitor brightness over DDC/CI.

use crate::*;

impl App {
    pub(crate) fn bright_step(&mut self, delta: i32) {
        paths::log(&format!("bright step {delta}"));
        if self.monitors.is_empty() {
            self.warn(tr("No DDC/CI monitors"));
            return;
        }
        if self.settings.brightness_link {
            let base = self.monitors.iter().map(|m| m.level).find(|&l| l >= 0).unwrap_or(50);
            self.set_level(0, step(base as u32, delta) as i32);
        } else {
            for i in 0..self.monitors.len() {
                let base = self.monitors[i].level.max(0) as u32;
                self.set_level(i, step(base, delta) as i32);
            }
        }
        let lv: Vec<String> = self.monitors.iter().map(|m| format!("{}%", m.level)).collect();
        let one = self.settings.brightness_link || lv.len() == 1;
        let shown = if one { lv[0].clone() } else { lv.join(" · ") };
        let level = one.then(|| self.monitors[0].level.clamp(0, 100) as u8);
        self.show_notice(&Notice::new(glyph::BRIGHTNESS, notice::AMBER, &fill("Brightness {}", &[&shown])).value(&shown, level), osd::SHORT_MS);
        self.update_flyout();
    }

    pub(crate) fn on_ddc_read(&mut self, edid: &str, cur: u32, max: u32) {
        paths::log(&format!("ddc read {edid} {cur}/{max}"));
        let cal = self.settings.calibration(edid);
        if let Some(m) = self.monitors.iter_mut().find(|m| m.edid == edid) {
            m.hw_max = max;
            m.level = cal.to_level(cur) as i32;
        }
        self.update_flyout();
    }

    pub(crate) fn load_monitors(&mut self) {
        if app::demo::on() { return; }
        self.monitors.clear();
        for m in ddc::monitors() {
            let name = ddc::friendly_name(&m.edid).unwrap_or_else(|| m.edid.clone());
            let edid = m.edid.clone();
            let tx = ddc::spawn_worker(m, |e, c, x| {
                let e = e.to_string();
                post(move |a| a.on_ddc_read(&e, c, x));
            });
            let _ = tx.send(ddc::Cmd::Read);
            self.monitors.push(Mon { edid, name, tx, level: -1, hw_max: 100 });
        }
    }

    pub(crate) fn reread_monitors(&mut self) {
        for m in &self.monitors {
            let _ = m.tx.send(ddc::Cmd::Read);
        }
    }

}
