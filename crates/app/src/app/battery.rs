//! Device batteries: tray icons, the taskbar card.

use crate::*;

impl App {
    pub(crate) fn on_batteries(&mut self, mut v: Vec<batteries::Status>) {
        paths::log(&format!("on_batteries {v:?}"));
        // The odd read fails: hold the last good level for 3 minutes (a failed read makes the
        // battery thread read again in 15 s, so a good one comes well within that).
        for s in v.iter_mut() {
            match s.level {
                batteries::Level::Battery(_) => {
                    self.battery_last.retain(|(_, l)| l.key != s.key);
                    self.battery_last.push((Instant::now(), s.clone()));
                }
                _ => {
                    if let Some((at, l)) = self.battery_last.iter().find(|(_, l)| l.key == s.key) {
                        if at.elapsed() < Duration::from_secs(180) {
                            s.level = l.level.clone();
                        }
                    }
                }
            }
        }
        // A detected device whose read failed isn't in the list at all: keep it too. Not Bluetooth
        // ones: Windows' own connected flag says when they're gone.
        let held = Duration::from_secs(180);
        for (at, l) in &self.battery_last {
            if at.elapsed() < held && !l.key.starts_with("bt:") && !v.iter().any(|s| s.key == l.key) {
                v.push(l.clone());
            }
        }
        self.battery_last.retain(|(at, _)| at.elapsed() < held);
        let mut alerts = Vec::new();
        for s in &v {
            if let batteries::Level::Battery(r) = s.level {
                let slot = match self.low_armed.iter_mut().find(|(k, _)| *k == s.key) {
                    Some(slot) => slot,
                    None => {
                        self.low_armed.push((s.key.clone(), true));
                        self.low_armed.last_mut().unwrap()
                    }
                };
                if litetray_core::battery::low_battery_alert(&mut slot.1, r, self.settings.low_battery) {
                    // "Charge your mouse" with the device's own glyph, not a warning sign.
                    let kind = s.kind.noun();
                    let tint = battery_tint(r.percent as u32, false, self.settings.low_battery);
                    let (title, text) = (fill("Charge your {}", &[&kind]), fill("{0} is at {1}%.", &[&s.name, &r.percent]));
                    let n = Notice::new(device_glyph(s.kind), notice::RED, &format!("{title}: {text}")).detail(&s.name).value(&format!("{}%", r.percent), Some(r.percent));
                    alerts.push((n, title, text, s.kind, tint));
                }
            }
        }
        for (n, title, text, kind, tint) in alerts {
            self.alert(n, &title, &text, || icon::make(64, icon::Glyph::Symbol(device_glyph(kind)), 0xFFFFFF, Some(tint)));
        }
        // Reads come every 15 s to 2 minutes: only redraw when something changed (and never reset Settings
        // while it's being edited).
        let same = self.batteries.len() == v.len() && self.batteries.iter().zip(&v).all(|(a, b)| a.key == b.key && a.level == b.level);
        if same {
            return;
        }
        self.batteries = v;
        self.refresh_battery_icons();
        self.update_flyout();
        self.update_settings_window();
    }

    /// The headset switch: one check of the watched device (from a battery round or the
    /// battery thread's 2-second check), and the setup it calls for.
    pub(crate) fn headset_seen(&mut self, key: &str, seen: bool) {
        use litetray_core::headset_switch::Switch;
        // A check of a device picked before a settings change still in flight: not this one.
        if !self.settings.headset_switch || self.settings.headset_key != key {
            return;
        }
        let was_on = self.headset_watch.is_on();
        let step = self.headset_watch.step(seen);
        if seen != was_on {
            paths::log(&format!("headset {key} seen={seen}"));
        }
        let Some(sw) = step else { return };
        let name = match sw {
            Switch::On => self.settings.headset_on.clone(),
            Switch::Off => self.settings.headset_off.clone(),
        };
        paths::log(&format!("headset switch {sw:?} -> {name}"));
        // With Sonar, Windows plays to Sonar's virtual devices and Sonar picks the real one:
        // move Sonar's output too, or the sound never reaches the headset (owner, 2026-12-13:
        // the switch did nothing with the Arctis Nova 7 and Sonar).
        // Only Sonar's output when Sonar lists the headset: a setup would point Windows past
        // Sonar to a real device (the settings page hides the setup pickers then). A headset
        // Sonar doesn't list, or Sonar not answering, still gets the setups.
        if self.settings.sonar {
            let sonar_has_it = self.sonar_has_headset();
            let _ = self.sonar_tx.send(sonar::Cmd::Headset(sw == Switch::On, self.settings.headset_name.clone()));
            if sonar_has_it {
                return;
            }
        }
        if let Some(i) = self.settings.setups.iter().position(|s| s.name == name) {
            // What Windows plays to now first: `current` is only the last setup applied and goes
            // stale when the output is changed elsewhere, which skipped the switch.
            let cur = matching_setup(&self.settings.setups, &self.state()).or(self.current);
            if cur != Some(i) {
                self.apply(i, true);
            }
        }
    }

    /// Whether Sonar lists an output named like the watched headset: the headset switch then
    /// moves Sonar's output only. False while Sonar's outputs are unknown.
    pub(crate) fn sonar_has_headset(&self) -> bool {
        self.settings.sonar
            && self.sonar.as_ref().is_some_and(|s| {
                let names: Vec<&str> = s.outputs.iter().map(|d| d.name.as_str()).collect();
                litetray_core::headset_switch::best_match(&self.settings.headset_name, &names).is_some()
            })
    }

    /// Tells the battery thread which device the headset switch watches (after a settings change
    /// and at start), and forgets its state so the next round only learns.
    pub(crate) fn watch_headset(&mut self) {
        self.headset_watch.reset();
        // Learn Sonar's outputs now, so the first switch knows whether Sonar has the headset.
        if self.settings.sonar && self.settings.headset_switch {
            let _ = self.sonar_tx.send(sonar::Cmd::Refresh);
        }
        let key = (self.settings.headset_switch && !self.settings.headset_key.is_empty()).then(|| self.settings.headset_key.clone());
        let _ = self.battery_tx.send(batteries::Cmd::Watch(key));
    }

    /// Devices the headset switch can watch: (key, name, kind). Audio devices here now (a mouse or
    /// keyboard can't be a headset), then the picked one if it's off right now. A device picked
    /// before this filter stays listed, so an old pick isn't lost silently.
    pub(crate) fn headset_choices(&self) -> Vec<(String, String, batteries::Kind)> {
        let k = &self.settings.headset_key;
        let mut out: Vec<(String, String, batteries::Kind)> = self
            .present_batteries()
            .iter()
            .filter(|s| s.kind == batteries::Kind::Headset || s.key == *k)
            .map(|s| (s.key.clone(), s.name.clone(), s.kind))
            .collect();
        if !k.is_empty() && !out.iter().any(|c| c.0 == *k) {
            out.push((k.clone(), fill("{} (off now)", &[&self.settings.headset_name]), batteries::Kind::Headset));
        }
        out
    }

    /// The plain name of a device the headset switch can watch (its label may say more).
    pub(crate) fn battery_name(&self, key: &str) -> Option<String> {
        let known = self.batteries.iter().find(|s| s.key == key).map(|s| s.name.clone());
        known.or_else(|| (self.settings.headset_key == key).then(|| self.settings.headset_name.clone()))
    }

    /// The devices this PC has, as listed in Settings (and by index in its toggle callback):
    /// nobody sees a list of someone else's hardware.
    pub(crate) fn present_batteries(&self) -> Vec<&batteries::Status> {
        self.batteries.iter().filter(|s| !matches!(s.level, batteries::Level::Unknown)).collect()
    }

    /// Rows for the battery card and the flyout.
    pub(crate) fn battery_rows(&self) -> Vec<BatteryRow> {
        // Only devices that are here: a new user doesn't see a list of someone else's hardware.
        self.batteries
            .iter()
            .filter(|s| !matches!(s.level, batteries::Level::Unknown))
            .map(|s| {
                let (percent, battery, status, tint) = match &s.level {
                    batteries::Level::Battery(r) => (
                        format!("{}%", r.percent),
                        taskbar::battery_glyph(r.percent as u32, r.charging).to_string(),
                        if r.charging { tr("Charging") } else { tr("On battery") },
                        battery_tint(r.percent as u32, r.charging, self.settings.low_battery),
                    ),
                    batteries::Level::Connected => (String::new(), String::new(), tr("Connected"), 0xFFFFFF),
                    batteries::Level::Unknown => ("\u{2014}".to_string(), String::new(), tr("Not found"), 0xFFFFFF),
                };
                // For the card's other looks: the level to draw, or -1 for no reading.
                let (level, charging) = match &s.level {
                    batteries::Level::Battery(r) => (r.percent as i32, r.charging),
                    _ => (-1, false),
                };
                BatteryRow {
                    device: device_glyph(s.kind).to_string().into(),
                    name: s.name.as_str().into(),
                    percent: percent.into(),
                    battery: battery.into(),
                    status: status.into(),
                    tint: slint::Color::from_rgb_u8((tint >> 16) as u8, (tint >> 8) as u8, tint as u8),
                    level,
                    charging,
                    low: level >= 0 && !charging && level < self.settings.low_battery as i32,
                }
            })
            .collect()
    }

    /// The taskbar strip shows every device with a battery reading, except those hidden in Settings.
    pub(crate) fn refresh_battery_icons(&mut self) {
        let items: Vec<taskbar::Item> = self
            .batteries
            .iter()
            .filter(|s| !self.settings.tray_hidden.contains(&s.key))
            .filter_map(|s| match &s.level {
                batteries::Level::Battery(r) => Some(taskbar::Item {
                    device: device_glyph(s.kind),
                    battery: Some(taskbar::battery_glyph(r.percent as u32, r.charging)),
                    text: format!("{}%", r.percent),
                    tint: battery_tint(r.percent as u32, r.charging, self.settings.low_battery),
                    group: taskbar::GROUP_BATTERIES,
                    text_px: taskbar::TEXT_PX,
                    arabic: false,
                }),
                _ => None,
            })
            .collect();
        let mut items = items;
        items.extend(self.prayer_item.clone());
        items.extend(self.pomodoro_item.clone());
        self.strip.set(items);
    }

    /// Opens the battery card above the strip that was clicked (primary or ZOWIE taskbar).
    pub(crate) fn toggle_card(&mut self, strip: HWND) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(strip, &mut r) }.is_ok() {
            self.card_anchor = Some(r);
        }
        if self.card.window().is_visible() {
            let _ = self.card.hide();
            return;
        }
        if self.card_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        let _ = self.battery_tx.send(batteries::Cmd::ReadNow);
        self.update_flyout();
        self.card.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.card.show();
        if self.card_hwnd.is_none() {
            if let Ok(h) = self.card.window().window_handle().window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    let hwnd = HWND(w.hwnd.get() as _);
                    unsafe {
                        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
                        let _ = SetWindowSubclass(hwnd, Some(popup_subclass), 2, POPUP_CARD);
                        let round: i32 = 2; // DWMWCP_ROUND
                        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd, windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _, 4);
                    }
                    self.card_hwnd = Some(hwnd);
                }
            }
        }
        post(|a| a.place_card());
    }


    /// Above the battery strip, left edges aligned (the strip sits at the taskbar's far left),
    /// inside the work area of that taskbar's monitor.
    pub(crate) fn place_card(&mut self) {
        let size = self.card.window().size();
        let anchor = self.card_anchor.or_else(|| self.tray.rect()).unwrap_or_default();
        let work = popup_work(&anchor);
        let gap = 12;
        let (w, h) = (size.width as i32, size.height as i32);
        let x = anchor.left.clamp(work.left + gap, (work.right - w - gap).max(work.left));
        let y = (work.bottom - h - gap).max(work.top);
        self.card.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.card_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
