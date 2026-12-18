//! The settings window: filling it and the integrations page.

use crate::*;

impl App {
    /// (id, display name) for the device pickers: active outputs, plus any missing device a
    /// setup still uses (setups are never deleted because a device is missing).
    pub(crate) fn device_list(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self.snap.outputs.iter().map(|d| (d.id.clone(), d.name.clone())).collect();
        for s in &self.settings.setups {
            for d in [&s.default_output, &s.comms_output] {
                if !v.iter().any(|(id, _)| id == &d.id) {
                    v.push((d.id.clone(), format!("{} (missing)", d.name)));
                }
            }
        }
        v
    }

    pub(crate) fn update_settings_window(&self) {
        let Some(w) = &self.settings_win else { return };
        let devs = self.device_list();
        let idx = |id: &str| devs.iter().position(|(d, _)| d == id).map(|i| i as i32).unwrap_or(-1);
        w.set_devices(ModelRc::new(VecModel::from(devs.iter().map(|(_, n)| SharedString::from(n.as_str())).collect::<Vec<_>>())));
        let setups: Vec<SetupEdit> = self
            .settings
            .setups
            .iter()
            .map(|s| SetupEdit { name: s.name.as_str().into(), default_index: idx(&s.default_output.id), comms_index: idx(&s.comms_output.id), release: s.pins == PinPolicy::Release })
            .collect();
        // A setup with its own calls output or Pin Release keeps "More options" showing.
        w.set_sound_more_needed(setups.iter().any(|s| s.comms_index != s.default_index || s.release));
        w.set_setups(ModelRc::new(VecModel::from(setups)));
        w.set_hotkey(self.settings.cycle_hotkey.as_str().into());
        w.set_hotkey_status(self.hotkey_status.as_str().into());
        w.set_mic_mute(self.settings.mic_mute);
        w.set_mic_hotkey(self.settings.mic_hotkey.as_str().into());
        w.set_mic_status(self.mic_status.as_str().into());
        let cals: Vec<CalibrationEdit> = self
            .monitors
            .iter()
            .map(|m| {
                let c = self.settings.calibration(&m.edid);
                CalibrationEdit { name: m.name.as_str().into(), min: c.min as i32, max: c.max as i32 }
            })
            .collect();
        w.set_calibrations(ModelRc::new(VecModel::from(cals)));
        w.set_monitor_names(ModelRc::new(VecModel::from(self.monitors.iter().map(|m| SharedString::from(m.name.as_str())).collect::<Vec<_>>())));
        w.set_notice_monitor(self.monitors.iter().position(|m| m.edid == self.settings.notice_monitor).map(|i| i as i32).unwrap_or(-1));
        w.set_start_with_windows(sys::starts_with_windows());
        w.set_layout_fix(self.settings.layout_fix);
        w.set_prayer(self.settings.prayer);
        w.set_low_battery(self.settings.low_battery as i32);
        w.set_battery_style(self.settings.battery_style as i32);
        w.set_pomodoro(self.settings.pomodoro);
        w.set_pomodoro_focus(self.settings.pomodoro_focus as i32);
        w.set_pomodoro_break(self.settings.pomodoro_break as i32);
        w.set_counter_size(litetray_core::settings::COUNTER_SIZES.iter().position(|s| *s == self.settings.counter_size).unwrap_or(1) as i32);
        w.set_prayer_style(self.settings.prayer_style as i32);
        w.set_prayer_lang(if litetray_core::prayer::Lang::from_code(&self.settings.prayer_lang) == litetray_core::prayer::Lang::En { 1 } else { 0 });
        let (labels, current) = self.city_menu();
        w.set_prayer_cities(ModelRc::new(VecModel::from(labels.into_iter().map(SharedString::from).collect::<Vec<_>>())));
        w.set_prayer_city(current as i32);
        w.set_city_results(ModelRc::new(VecModel::from(self.found_labels().into_iter().map(SharedString::from).collect::<Vec<_>>())));
        w.set_city_search_status(self.city_search_status.as_str().into());
        w.set_fix_status(if self.fix_status.is_empty() { format!("Smart {} · Arabic {} · English {} · Undo {}", self.settings.fix_hotkeys[0], self.settings.fix_hotkeys[1], self.settings.fix_hotkeys[2], self.settings.fix_hotkeys[3]).into() } else { self.fix_status.as_str().into() });
        let picks: Vec<BatteryPick> = self
            .present_batteries()
            .iter()
            .map(|s| BatteryPick { name: s.name.as_str().into(), in_tray: !self.settings.tray_hidden.contains(&s.key) })
            .collect();
        w.set_batteries(ModelRc::new(VecModel::from(picks)));
        let choices = self.headset_choices();
        let names: Vec<SharedString> = self.settings.setups.iter().map(|s| SharedString::from(s.name.as_str())).collect();
        let setup_idx = |n: &str| self.settings.setups.iter().position(|s| s.name == n).map(|i| i as i32).unwrap_or(-1);
        w.set_headset_switch(self.settings.headset_switch);
        w.set_sonar_keep_available(self.settings.sonar);
        w.set_sonar_keep(self.settings.sonar_keep);
        w.set_sonar_keep_status(
            if !self.settings.sonar_keep {
                "Sonar sometimes reorders its Device Manager or lets excluded devices back in. LiteTray puts your arrangement back, keeps your mic, and follows the headset turning on and off.".to_string()
            } else if self.settings.sonar_saved.is_empty() {
                "Press Save to remember Sonar's devices as they are now.".to_string()
            } else {
                format!("Saved: {}", self.settings.sonar_saved.summary())
            }
            .into(),
        );
        w.set_sonar_on(self.sonar_has_headset());
        w.set_headset_devices(ModelRc::new(VecModel::from(choices.iter().map(|c| SharedString::from(c.1.as_str())).collect::<Vec<_>>())));
        w.set_headset_device(choices.iter().position(|c| c.0 == self.settings.headset_key).map(|i| i as i32).unwrap_or(-1));
        w.set_setup_names(ModelRc::new(VecModel::from(names)));
        w.set_headset_on_setup(setup_idx(&self.settings.headset_on));
        w.set_headset_off_setup(setup_idx(&self.settings.headset_off));
        w.set_headset_status(
            if !self.settings.headset_switch {
                ""
            } else if self.settings.headset_key.is_empty() {
                "Turn the headset on, then pick it here."
            } else if self.sonar_has_headset() {
                // Sonar's output follows the headset; no setups are applied then.
                "Sonar's output moves to the headset when it turns on, and to your speakers or monitor when it turns off."
            } else if self.settings.setups.len() < 2 {
                "Add a sound setup for the headset and one for the speakers below first."
            } else if setup_idx(&self.settings.headset_on) < 0 || setup_idx(&self.settings.headset_off) < 0 {
                "Pick a setup for when it turns on and one for when it turns off."
            } else {
                ""
            }
            .into(),
        );
        let ai_line: Vec<String> = [self.ai_prompt_status.clone(), batteries::custom_summary()].into_iter().filter(|s| !s.is_empty()).collect();
        w.set_ai_prompt_status(ai_line.join(" ").into());
        w.set_integrations(ModelRc::new(VecModel::from(self.integration_rows())));
        w.set_check_updates(self.settings.check_updates);
        w.set_beta_updates(self.settings.beta_updates);
        w.set_update_status(self.update_status.as_str().into());
        w.set_usage_status(self.usage_status.as_str().into());
        w.set_update_version(self.update.as_ref().map(|r| r.version.as_str()).unwrap_or("").into());
    }

    pub(crate) fn open_settings(&mut self) {
        paths::log("open_settings");
        if self.settings_win.is_none() {
            let Ok(w) = SettingsWindow::new() else { return };
            wire_settings(&w);
            self.settings_win = Some(w);
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        self.update_settings_window();
        if let Some(w) = &self.settings_win {
            let _ = w.show();
        }
    }

    pub(crate) fn device_ref(&self, index: i32) -> Option<DeviceRef> {
        let devs = self.device_list();
        let (id, name) = devs.get(usize::try_from(index).ok()?)?.clone();
        Some(DeviceRef { id, name: name.trim_end_matches(" (missing)").to_string() })
    }


    /// (name, what it does, installed here, turned on), in the Settings order.
    pub(crate) fn integration_rows(&self) -> Vec<IntegrationRow> {
        use sys::installed;
        let s = &self.settings;
        [
            ("SteelSeries Sonar", "Pick Sonar's output in the panel; the volume slider sets Sonar's master.", installed::sonar(), s.sonar),
            ("Voicemeeter", "Started in the background when a Sound Setup outputs to it.", installed::voicemeeter(), s.voicemeeter),
            ("OBS Studio", "Switches scene and audio inputs with the Sound Setup ([obs] rules in settings.ini).", installed::obs(), s.obs_sync),
            ("TranslucentTB", "Started again if it stops; offers an Explorer restart when its taskbar effect gets stuck.", installed::translucenttb(), s.keep_translucenttb),
            ("Wallpaper Engine", "Its picture stays as your Windows wallpaper when you turn it off.", installed::wallpaper_engine(), s.keep_wallpaper),
            ("Apollo", "A switch in the panel starts and stops game streaming; Apollo no longer starts with Windows (asks for admin once).", apollo::installed(), s.apollo),
        ]
        .into_iter()
        .map(|(name, detail, found, enabled)| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled })
        .collect()
    }

    pub(crate) fn set_integration(&mut self, i: usize, on: bool) {
        match i {
            0 => {
                self.settings.sonar = on;
                if on {
                    let _ = self.sonar_tx.send(sonar::Cmd::Refresh);
                    self.add_integration_setup(0);
                } else {
                    self.sonar = None;
                }
                self.sync_sonar_keep();
            }
            1 => {
                self.settings.voicemeeter = on;
                if on {
                    self.add_integration_setup(1);
                }
            }
            2 => self.settings.obs_sync = on,
            3 => self.settings.keep_translucenttb = on,
            4 => self.settings.keep_wallpaper = on,
            5 => {
                self.settings.apollo = on;
                if on && !apollo::ready() {
                    self.apollo_setup();
                }
            }
            _ => return,
        }
        if i >= 3 {
            let _ = self.keeper_tx.send(keeper::Cmd::Set { ttb: self.settings.keep_translucenttb, wallpaper: self.settings.keep_wallpaper });
        }
        save_settings(&self.settings);
        self.update_flyout();
        self.update_settings_window();
    }
}
