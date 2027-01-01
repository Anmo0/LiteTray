//! Device batteries: tray icons, the taskbar card.

use crate::*;

/// The battery card's corners, as the menu's panes.
const CARD_RADIUS: f32 = 14.0;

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
            self.alert(About::Battery, n, &title, &text, || icon::make(64, icon::Glyph::Symbol(device_glyph(kind)), 0xFFFFFF, Some(tint)));
        }
        // Reads come every 15 s to 2 minutes: only redraw when something changed (and never reset Settings
        // while it's being edited).
        let same = self.batteries.len() == v.len() && self.batteries.iter().zip(&v).all(|(a, b)| a.key == b.key && a.level == b.level);
        if same {
            return;
        }
        self.batteries = v;
        self.refresh_battery_icons();
        self.update_flyout_no_live();
        self.update_settings_window();
    }

    /// The Razer mouse's settings, read or just changed (`change`: the last change it knows of).
    pub(crate) fn on_mouse(&mut self, seen: batteries::MouseSeen, change: u32) {
        use batteries::MouseSeen::*;
        paths::log(&format!("mouse {seen:?}"));
        // Turned off meanwhile.
        if !self.settings.mouse_on_card {
            return;
        }
        // True even when a newer change is on its way.
        match seen {
            Gone => self.mouse_read = None,
            Is(m) | Refused(Some(m)) => self.mouse_read = Some(m),
            Silent | Refused(None) => {}
        }
        // Asleep: it wakes up with the settings it had.
        if change != self.mouse_change || seen == Silent {
            return;
        }
        self.mouse = self.mouse_read;
        let note = match seen {
            Refused(None) => tr("The mouse didn't answer. Move it and try again."),
            Refused(_) => tr("The mouse didn't take it. Try again."),
            _ => "",
        };
        self.mouse_note = note.into();
        self.show_mouse();
    }

    /// A change from the card: shown at once, then made in the mouse.
    pub(crate) fn change_mouse(&mut self, change: batteries::Change) {
        let Some(m) = self.mouse.as_mut() else { return };
        self.mouse_note.clear();
        m.dpi = change.dpi.unwrap_or(m.dpi);
        m.rate = change.rate.unwrap_or(m.rate);
        let id = m.id;
        if in_windows() {
            self.show_mouse();
            return self.tell(Act::Mouse(change));
        }
        self.mouse_change = self.mouse_change.wrapping_add(1);
        let _ = self.battery_tx.send(batteries::Cmd::ChangeMouse(change, id, self.mouse_change));
        self.show_mouse();
    }

    /// Settings > Batteries: whether the card has the mouse's settings (after a change of it and
    /// at start). Off, the mouse is never asked for them.
    pub(crate) fn mouse_on_card(&mut self) {
        if in_windows() {
            return self.tell(Act::MouseOnCard);
        }
        let on = self.settings.mouse_on_card;
        let _ = self.battery_tx.send(batteries::Cmd::MouseOnCard(on));
        if !on {
            (self.mouse, self.mouse_read) = (None, None);
            self.show_mouse();
        }
    }

    pub(crate) fn show_mouse(&self) {
        use litetray_core::battery::{OLD_RATES, RATES};
        if !in_windows() {
            return self.show_below();
        }
        let Some(card) = self.card.made() else { return };
        card.set_mouse_note(self.mouse_note.as_str().into());
        let rates: &[u16] = match self.mouse {
            Some(m) if m.rate == 0 => &[],
            Some(m) if !m.fast => &OLD_RATES,
            _ => &RATES,
        };
        sync(card.get_rates(), rates.iter().map(|r| *r as i32).collect(), |m| card.set_rates(m));
        card.set_rate(self.mouse.map_or(0, |m| m.rate) as i32);
        card.set_dpi(self.mouse.map_or(0, |m| m.dpi) as i32);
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
            // Sonar may move on this too, and its list be put back.
            self.sonar_stirs();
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
            self.ensure_sonar();
            if let Some(tx) = &self.sonar_tx {
                let _ = tx.send(sonar::Cmd::Headset(sw == Switch::On, self.settings.headset_name.clone()));
            }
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
        if in_windows() {
            return self.tell(Act::WatchHeadset);
        }
        self.headset_watch.reset();
        // Learn Sonar's outputs now, so the first switch knows whether Sonar has the headset.
        if self.settings.sonar && self.settings.headset_switch {
            self.ensure_sonar();
            if let Some(tx) = &self.sonar_tx {
                let _ = tx.send(sonar::Cmd::Refresh);
            }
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
        self.shown_batteries()
            .into_iter()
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

    /// The taskbar strip shows every device with a battery reading, except those hidden in Settings,
    /// the next prayer and the Pomodoro, in the order picked there.
    pub(crate) fn refresh_battery_icons(&mut self) {
        let Some(strip) = &self.strip else { return };
        let items: Vec<taskbar::Item> = self
            .batteries
            .iter()
            .filter(|s| !self.settings.tray_hidden.contains(&s.key) && !self.settings.battery_hidden.contains(&s.key))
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
        let line = &self.settings.custom.strip;
        strip.set(
            line.shown()
                .flat_map(|group| match group as u8 {
                    taskbar::GROUP_PRAYER => self.prayer_item.iter().cloned().collect(),
                    taskbar::GROUP_POMODORO => self.pomodoro_item.iter().cloned().collect(),
                    _ => items.clone(),
                })
                .collect(),
        );
    }

    /// Opens the battery card above the strip that was clicked (primary or ZOWIE taskbar).
    pub(crate) fn toggle_card(&mut self, strip: HWND) {
        if self.hand_over(Open::Card(strip.0 as isize)) {
            return;
        }
        let mut r = RECT::default();
        if unsafe { GetWindowRect(strip, &mut r) }.is_ok() {
            self.card_anchor = Some(r);
        }
        if self.card.is_open() {
            self.hide_card();
            return;
        }
        if self.card_hidden_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        self.tell(Act::Opened(Kind::Card));
        self.mouse_note.clear();
        self.update_flyout();
        self.show_mouse();
        self.paint_card();
        self.card.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
        let _ = self.card.show();
        if self.card_hwnd.is_none() {
            self.card_hwnd = popup_setup(self.card.window(), POPUP_CARD);
            use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
            self.card.window().on_winit_window_event(|_, e| {
                if matches!(e, WindowEvent::ScaleFactorChanged { .. }) {
                    post(|a| {
                        if a.card.window().is_visible() {
                            a.paint_card();
                            a.lay_card();
                        }
                    });
                }
                EventResult::Propagate
            });
        }
        if let Some(h) = self.card_hwnd {
            super::menu_glass::stand_alone(h, !self.card_solid);
        }
        post(|a| a.place_card());
    }


    pub(crate) fn hide_card(&mut self) {
        self.card_hidden_at = Instant::now();
        self.card_glass.clear();
        let _ = self.card.hide();
        self.card.set_glass(Default::default());
        self.rest();
    }

    /// The card moved, changed its size or came to the front: its glass goes with it.
    pub(crate) fn lay_card(&mut self) {
        let Some(h) = self.card_hwnd.filter(|_| self.card.is_open() && !self.card_solid) else { return };
        let mut r = RECT::default();
        if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
            self.card_glass.lay(h, &[(0.0, 0.0, (r.right - r.left) as f32, (r.bottom - r.top) as f32, CARD_RADIUS * self.card.window().scale_factor())]);
        }
    }

    fn card_size(&self, scale: f32) -> (i32, i32) {
        ((340.0 * scale).round() as i32, (self.card.get_tall() * scale).round() as i32)
    }

    /// The card's glass: one pane as large as the card, a see-through picture over Windows' live
    /// blur, as in the menu. Painted before it opens and again when its shape changes.
    pub(crate) fn paint_card(&mut self) {
        self.card_solid = !self.card_glass.ready(1);
        let (scale, c) = (self.card.window().scale_factor(), &self.card);
        let (w, h) = self.card_size(scale);
        if w <= 0 || h <= 0 {
            return;
        }
        let pane = (0.0, 0.0, w as f32, h as f32, CARD_RADIUS * scale);
        let look = self.look(c.get_dark(), self.card_solid, scale);
        self.card_glass.look_through(look.clear.lens(look.dark));
        let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
        litetray_core::glass::floating_into(w, h, &[pane], look, buf.make_mut_bytes());
        c.set_glass(slint::Image::from_rgba8_premultiplied(buf));
    }

    /// Above the battery strip, snapped to its outer screen edge (left on English Windows, right
    /// on Arabic Windows), inside the work area of that taskbar's monitor. (When it grows later,
    /// `popup_subclass` keeps it above the taskbar.)
    pub(crate) fn place_card(&mut self) {
        let anchor = self.card_anchor.unwrap_or_else(|| self.resolve_tray_anchor(None));
        // The size it will have on that monitor, which may have another scale than the last one.
        let dpi = monitor_info(unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) }).2;
        let (w, h) = self.card_size(dpi.max(96) as f32 / 96.0);
        let work = popup_work(&anchor);
        let gap = 12;
        let x = litetray_core::placement::flyout_x(
            (anchor.left, anchor.top, anchor.right, anchor.bottom),
            w,
            (work.left, work.top, work.right, work.bottom),
            gap,
        );
        let y = (work.bottom - h - gap).max(work.top);
        self.card.window().set_position(slint::PhysicalPosition::new(x, y));
        if let Some(hwnd) = self.card_hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
