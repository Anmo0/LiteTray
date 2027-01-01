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
                    v.push((d.id.clone(), fill("{} (missing)", &[&d.name])));
                }
            }
        }
        v
    }

    /// Cached "Start with Windows" state; refreshed on Settings/tray menu open and updated on toggle.
    pub(crate) fn read_starts_with_windows(&self, refresh: bool) -> bool {
        if !refresh {
            if let Some(v) = self.startup_cache.get() {
                return v;
            }
        }
        let v = sys::starts_with_windows();
        self.startup_cache.set(Some(v));
        v
    }

    /// Cached installation checks `[sonar, voicemeeter, obs, ttb, wallpaper, apollo]`.
    /// Only the boolean facts are cached; localized labels and enabled flags are built live.
    fn installed_facts(&self, refresh: bool) -> [bool; 6] {
        use sys::installed;
        if !refresh {
            if let Some(f) = *self.installed_cache.borrow() {
                return f;
            }
        }
        let f = [
            installed::sonar(),
            installed::voicemeeter(),
            installed::obs(),
            installed::translucenttb(),
            installed::wallpaper_engine(),
            apollo::installed(),
        ];
        *self.installed_cache.borrow_mut() = Some(f);
        f
    }

    pub(crate) fn update_settings_window(&self) {
        if !in_windows() {
            self.refill.set(self.refill.get() + 1);
            return self.show_below();
        }
        if !self.settings_win.as_ref().is_some_and(|w| w.window().is_visible()) {
            return;
        }
        self.fill_settings_window(false);
    }

    pub(crate) fn fill_settings_window(&self, refresh_probes: bool) {
        let Some(w) = &self.settings_win else { return };
        let p = w.global::<Prefs>();
        let devs = self.device_list();
        let idx = |id: &str| devs.iter().position(|(d, _)| d == id).map(|i| i as i32).unwrap_or(-1);
        p.set_devices(ModelRc::new(VecModel::from(devs.iter().map(|(_, n)| SharedString::from(n.as_str())).collect::<Vec<_>>())));
        let setups: Vec<SetupEdit> = self
            .settings
            .setups
            .iter()
            .map(|s| SetupEdit { name: s.name.as_str().into(), default_index: idx(&s.default_output.id), comms_index: idx(&s.comms_output.id), release: s.pins == PinPolicy::Release })
            .collect();
        // A setup with its own calls output or Pin Release keeps "More options" showing.
        p.set_sound_more_needed(setups.iter().any(|s| s.comms_index != s.default_index || s.release));
        p.set_setups(ModelRc::new(VecModel::from(setups)));
        p.set_hotkey(self.settings.cycle_hotkey.as_str().into());
        p.set_hotkey_status(self.hotkey_status.as_str().into());
        p.set_mic_mute(self.settings.mic_mute);
        p.set_mic_hotkey(self.settings.mic_hotkey.as_str().into());
        p.set_mic_status(self.mic_status.as_str().into());
        p.set_sound_mute(self.settings.sound_mute);
        p.set_sound_mute_hotkey(self.settings.sound_mute_hotkey.as_str().into());
        p.set_sound_mute_status(self.sound_mute_status.as_str().into());
        let cals: Vec<CalibrationEdit> = self
            .monitors
            .iter()
            .map(|m| {
                let c = self.settings.calibration(&m.edid);
                CalibrationEdit { name: m.name.as_str().into(), min: c.min as i32, max: c.max as i32 }
            })
            .collect();
        p.set_calibrations(ModelRc::new(VecModel::from(cals)));
        p.set_monitor_names(ModelRc::new(VecModel::from(self.monitors.iter().map(|m| SharedString::from(m.name.as_str())).collect::<Vec<_>>())));
        p.set_notice_monitor(self.monitors.iter().position(|m| m.edid == self.settings.notice_monitor).map(|i| i as i32).unwrap_or(-1));
        p.set_start_with_windows(self.read_starts_with_windows(refresh_probes));
        p.set_layout_fix(self.settings.layout_fix);
        p.set_fix_in_games(self.settings.fix_in_games);
        p.set_prayer(self.settings.prayer);
        p.set_low_battery(self.settings.low_battery as i32);
        p.set_battery_style(self.settings.battery_style as i32);
        p.set_mouse_on_card(self.settings.mouse_on_card);
        p.set_pomodoro(self.settings.pomodoro);
        p.set_pomodoro_focus(self.settings.pomodoro_focus as i32);
        p.set_pomodoro_break(self.settings.pomodoro_break as i32);
        p.set_pomodoro_sound(self.settings.pomodoro_sound);
        p.set_counter_size(litetray_core::settings::COUNTER_SIZES.iter().position(|s| *s == self.settings.counter_size).unwrap_or(1) as i32);
        p.set_prayer_style(self.settings.prayer_style as i32);
        p.set_prayer_notice(self.settings.prayer_notice);
        p.set_prayer_lang(if litetray_core::prayer::Lang::from_code(&self.settings.prayer_lang) == litetray_core::prayer::Lang::En { 1 } else { 0 });
        let (labels, current) = self.city_menu();
        p.set_prayer_cities(ModelRc::new(VecModel::from(labels.into_iter().map(SharedString::from).collect::<Vec<_>>())));
        p.set_prayer_city(current as i32);
        p.set_city_results(ModelRc::new(VecModel::from(self.found_labels().into_iter().map(SharedString::from).collect::<Vec<_>>())));
        p.set_city_search_status(self.city_search_status.as_str().into());
        p.set_fix_status(self.fix_status.as_str().into());
        let keys = |hotkey: &str| ModelRc::new(VecModel::from(hotkey.split('+').map(|k| SharedString::from(k.trim())).collect::<Vec<_>>()));
        let names = [tr("Fix the selected text"), tr("Always to Arabic"), tr("Always to English"), tr("Undo")];
        let shortcuts: Vec<Shortcut> = names.iter().zip(&self.settings.fix_hotkeys).map(|(n, h)| Shortcut { name: (*n).into(), keys: keys(h) }).collect();
        p.set_shortcuts(ModelRc::new(VecModel::from(shortcuts)));
        let picks: Vec<BatteryPick> = self
            .present_batteries()
            .iter()
            .map(|s| {
                let status = match &s.level {
                    batteries::Level::Battery(r) if r.charging => tr("Charging"),
                    batteries::Level::Battery(_) => tr("On battery"),
                    _ => tr("Connected"),
                };
                let place = if self.settings.battery_hidden.contains(&s.key) { 2 } else if self.settings.tray_hidden.contains(&s.key) { 1 } else { 0 };
                BatteryPick { name: s.name.as_str().into(), in_tray: place == 0, place, gauge: self.board_battery(s), status: status.into() }
            })
            .collect();
        p.set_batteries(ModelRc::new(VecModel::from(picks)));
        let choices = self.headset_choices();
        let names: Vec<SharedString> = self.settings.setups.iter().map(|s| SharedString::from(s.name.as_str())).collect();
        let setup_idx = |n: &str| self.settings.setups.iter().position(|s| s.name == n).map(|i| i as i32).unwrap_or(-1);
        p.set_headset_switch(self.settings.headset_switch);
        p.set_sonar_keep_available(self.settings.sonar);
        p.set_sonar_keep(self.settings.sonar_keep);
        p.set_sonar_keep_status(
            if !self.settings.sonar_keep {
                tr("Sonar sometimes reorders its Device Manager or lets excluded devices back in. LiteTray puts your arrangement back, keeps your mic, and follows the headset turning on and off.").to_string()
            } else if self.settings.sonar_saved.is_empty() {
                tr("Press Save to remember Sonar's devices as they are now.").to_string()
            } else {
                fill("Saved: {}", &[&self.settings.sonar_saved.summary()])
            }
            .into(),
        );
        p.set_sonar_on(self.sonar_has_headset());
        p.set_headset_devices(ModelRc::new(VecModel::from(choices.iter().map(|c| SharedString::from(c.1.as_str())).collect::<Vec<_>>())));
        p.set_headset_device(choices.iter().position(|c| c.0 == self.settings.headset_key).map(|i| i as i32).unwrap_or(-1));
        p.set_setup_names(ModelRc::new(VecModel::from(names)));
        p.set_headset_on_setup(setup_idx(&self.settings.headset_on));
        p.set_headset_off_setup(setup_idx(&self.settings.headset_off));
        p.set_headset_status(
            if !self.settings.headset_switch {
                ""
            } else if self.settings.headset_key.is_empty() {
                tr("Turn the headset on, then pick it here.")
            } else if self.sonar_has_headset() {
                // Sonar's output follows the headset; no setups are applied then.
                tr("Sonar's output moves to the headset when it turns on, and to your speakers or monitor when it turns off.")
            } else if self.settings.setups.len() < 2 {
                tr("Add a sound setup for the headset and one for the speakers below first.")
            } else if setup_idx(&self.settings.headset_on) < 0 || setup_idx(&self.settings.headset_off) < 0 {
                tr("Pick a setup for when it turns on and one for when it turns off.")
            } else {
                ""
            }
            .into(),
        );
        let ai_line: Vec<String> = [self.ai_prompt_status.clone(), batteries::custom_summary()].into_iter().filter(|s| !s.is_empty()).collect();
        p.set_ai_prompt_status(ai_line.join(" ").into());
        let rows = self.integration_rows_with(refresh_probes);
        p.set_integrations(ModelRc::new(VecModel::from(rows.clone())));
        p.set_check_updates(self.settings.check_updates);
        p.set_beta_updates(self.settings.beta_updates);
        p.set_update_status(self.update_status.as_str().into());
        p.set_usage_status(self.usage_status.as_str().into());
        p.set_language(self.settings.arabic as i32);
        p.set_notice_style(self.settings.notice_style as i32);
        p.set_notice_all(self.settings.notice_all);
        self.tell_glass();
        self.fill_customise();
        p.set_version(fill("Version {}", &[&env!("LT_VERSION")]).into());
        self.update_live_with(Some(&rows));
        p.set_update_version(self.update.as_ref().map(|r| r.version.as_str()).unwrap_or("").into());
    }

    pub(crate) fn open_settings(&mut self) {
        paths::log("open_settings");
        if self.hand_over(Open::Settings) {
            return;
        }
        if self.settings_win.is_none() {
            let Ok(w) = SettingsWindow::new() else { return };
            speak(lang::arabic());
            wire_settings(&w);
            wire_customise(&w);
            follow(&w);
            if let Some(page) = self.settings_left {
                w.global::<Prefs>().set_page(page);
            }
            self.settings_win = Some(w);
            self.dress_glass();
        }
        self.awake_seen.set(false);
        let was_open = self.settings_win.as_ref().is_some_and(|w| w.window().is_visible());
        self.dress_settings();
        if let Some(w) = self.settings_win.as_ref().filter(|_| !was_open) {
            // The board look opens on its board; the others on the page left last.
            let p = w.global::<Prefs>();
            let page = p.get_page();
            if self.settings.settings_style == 1 {
                p.set_page(-1);
            } else if page < 0 || ((1..=7).contains(&page) && !self.settings.custom.pages.is_shown(page as usize - 1)) {
                p.set_page(self.first_page());
            }
        }
        let _ = self.audio.send(audio_thread::Cmd::Refresh);
        self.tell(Act::Opened(Kind::Settings));
        // Always fill before showing (bypassing visibility gate) and refresh installation/startup probes.
        self.fill_settings_window(true);
        if let Some(w) = &self.settings_win {
            let _ = w.show();
        }
    }

    /// Settings was closed: the next time it opens on the same page.
    pub(crate) fn settings_closed(&mut self) {
        let Some(page) = self.settings_win.as_ref().map(|w| w.global::<Prefs>().get_page()) else { return };
        self.settings_left = Some(page);
        self.tell(Act::SettingsLeft(page));
        self.rest();
    }

    /// Puts the window in its look.
    pub(crate) fn dress_settings(&self) {
        let Some(w) = &self.settings_win else { return };
        let style = self.settings.settings_style;
        let p = w.global::<Prefs>();
        p.set_style(style as i32);
        if style != 1 && p.get_page() < 0 {
            p.set_page(0);
        }
        self.ask_glass();
    }

    pub(crate) fn board_battery(&self, s: &batteries::Status) -> BoardBattery {
        let (level, charging) = match &s.level {
            batteries::Level::Battery(r) => (r.percent as i32, r.charging),
            _ => (-1, false),
        };
        BoardBattery {
            device: device_glyph(s.kind).to_string().into(),
            name: s.name.as_str().into(),
            level,
            charging,
            low: level >= 0 && !charging && level < self.settings.low_battery as i32,
        }
    }

    /// What each page is doing now, for the sidebar, the board and the pages' own panels. Only
    /// while Settings is open; it rides on updates that happen anyway.
    pub(crate) fn update_live(&self) {
        self.update_live_with(None);
    }

    fn update_live_with(&self, precomputed_integrations: Option<&[IntegrationRow]>) {
        use litetray_core::pomodoro::{minutes, Last, Phase, State};
        use litetray_core::prayer as p;
        if !in_windows() {
            return self.show_below();
        }
        let Some(w) = self.settings_win.as_ref().filter(|w| w.window().is_visible() || w.global::<Prefs>().get_live().row_count() == 0) else { return };
        let out = w.global::<Prefs>();
        let s = &self.settings;
        let info = |text: &str, tone: i32, level: f32| LiveInfo { text: text.into(), tone, level };
        let plain = |text: &str| info(text, 0, -1.0);

        // Sound: where it really comes out (Sonar's own output when Sonar is the default).
        let sonar_out = self.sonar.as_ref().filter(|_| self.master_is_sonar()).and_then(|x| x.outputs.iter().find(|d| Some(&d.id) == x.current.as_ref())).map(|d| litetray_core::sonar::short_name(&d.name));
        let output = sonar_out.unwrap_or_else(|| {
            let n = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.as_str()).unwrap_or(tr("No output"));
            n.split(" (").next().unwrap_or(n).to_string()
        });
        out.set_output_now(output.as_str().into());
        out.set_output_detail(if s.cycle_hotkey.is_empty() || s.setups.len() < 2 { String::new() } else { fill("Next setup: {}", &[&s.cycle_hotkey]) }.into());
        let setups = s.setups.iter().take(4).enumerate().map(|(i, x)| BoardSetup { name: x.name.as_str().into(), output: x.default_output.name.as_str().into(), active: Some(i) == self.current }).collect();
        sync(out.get_board_setups(), setups, |m| out.set_board_setups(m));

        // Batteries: those with a reading first, and of them the ones on the taskbar.
        let mut here = self.shown_batteries();
        here.sort_by_key(|b| (!matches!(b.level, batteries::Level::Battery(_)), s.tray_hidden.contains(&b.key)));
        let board: Vec<BoardBattery> = here.iter().map(|b| self.board_battery(b)).collect();
        out.set_board_read(board.iter().filter(|b| b.level >= 0).count() as i32);
        // The one that runs out first; one on its charger only when all are.
        let battery = board.iter().filter(|b| b.level >= 0).min_by_key(|b| (b.charging, b.level)).map_or(plain(""), |b| info(&format!("{} {}%", b.name, b.level), if b.charging { 1 } else if b.low { 2 } else { 0 }, 0.0));
        sync(out.get_board_batteries(), board, |m| out.set_board_batteries(m));

        // Prayer times, in the language of this window.
        let ar = lang::arabic();
        let speech = if ar { p::Lang::Ar } else { p::Lang::En };
        let mut prayer = plain(tr("Off"));
        if s.prayer {
            if let Some(day) = &self.prayer_day {
                let city = p::city_from_setting(&s.prayer_city, sys::utc_offset_hours());
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let (_, _, _, now) = p::local(unix, city.tz);
                let n = p::next(now, &day.today, day.fajr_tomorrow, &s.iqama);
                let next = format!("{} {}", speech.name(n.prayer), p::clock_in(n.adhan / 60 % 1440, speech));
                out.set_prayer_left(if now < n.adhan { fill("in {}", &[&p::short_in(n.adhan - now, speech)]) } else { fill("Iqama in {}", &[&p::short_in(n.iqama - now, speech)]) }.into());
                out.set_prayer_next(next.as_str().into());
                out.set_prayer_place(if ar { city.ar.as_ref() } else { city.name.as_ref() }.into());
                // After Isha the next one is tomorrow's Fajr, so the line starts over.
                let tomorrow = n.adhan >= 86_400;
                let along = if tomorrow { 0.0 } else { p::along(now, &day.today) };
                out.set_prayer_now(along);
                let times = (0..6)
                    .map(|i| PrayerTime {
                        name: speech.name(i).into(),
                        time: p::clock_in(if tomorrow && i == 0 { day.fajr_tomorrow } else { day.today[i] }, speech).into(),
                        next: i == n.prayer,
                        past: !tomorrow && i != n.prayer && day.today[i] * 60 <= now,
                        minor: i == 1,
                    })
                    .collect();
                sync(out.get_prayer_times(), times, |m| out.set_prayer_times(m));
                prayer = info(&next, 0, along);
            }
        }

        // Pomodoro, by the minute like its readout on the taskbar.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let left = self.pomodoro.left_secs(now, s.pomodoro_focus).div_ceil(60);
        let left = if ar { minutes(left, true) } else { format!("{left} min") };
        let (state, tone, detail, line) = match self.pomodoro.state {
            State::Ready => match self.pomodoro.last {
                Last::Nothing => (0, 0, tr("Ready when you are").to_string(), tr("Ready").to_string()),
                Last::Finished => (0, 1, tr("Round finished").to_string(), tr("Round finished").to_string()),
                Last::Stopped => (0, 0, tr("Round stopped before the end").to_string(), tr("Stopped").to_string()),
            },
            State::Paused { phase, .. } => {
                let what = if phase == Phase::Focus { tr("Focus paused") } else { tr("Break paused") };
                (2, 0, what.to_string(), fill("{0}, {1} left", &[&what, &left]))
            }
            State::Running { phase: Phase::Focus, .. } => (1, 3, fill("Focus, then a break of {}", &[&minutes(s.pomodoro_break, ar)]), fill("{0}, {1} left", &[&tr("Focus"), &left])),
            State::Running { phase: Phase::Break, .. } => (1, 1, tr("Break").to_string(), fill("{0}, {1} left", &[&tr("Break"), &left])),
        };
        let done = self.pomodoro.progress(now);
        out.set_pomodoro_time(left.as_str().into());
        out.set_pomodoro_detail(detail.into());
        out.set_pomodoro_tone(tone);
        out.set_pomodoro_state(state);
        out.set_pomodoro_progress(done);
        let pomodoro = if !s.pomodoro { plain(tr("Off")) } else { info(&line, tone, if state == 0 { -1.0 } else { done }) };

        let first = self.monitors.iter().find(|m| m.level >= 0);
        out.set_monitors_linked(s.brightness_link);
        out.set_keep_awake(self.keep_awake);
        w.global::<Custom>().set_awake_shown(self.awake_shown());
        out.set_brightness_detail(match (self.monitors.len(), s.brightness_link, first) {
            (_, _, None) => String::new(),
            (n, true, _) if n > 1 => fill("{} monitors, together", &[&n]),
            (_, _, Some(m)) => m.name.clone(),
        }.into());

        let owned_apps;
        let apps: &[IntegrationRow] = match precomputed_integrations {
            Some(r) => r,
            None => {
                owned_apps = self.integration_rows();
                &owned_apps
            }
        };
        let names = |f: &dyn Fn(&IntegrationRow) -> bool| apps.iter().filter(|r| f(r)).map(|r| r.name.as_str()).collect::<Vec<_>>();
        let (on, off) = (names(&|r| r.found && r.enabled), names(&|r| !r.found));
        let title = if on.is_empty() { tr("None on").to_string() } else { fill("{} on", &[&on.len()]) };
        out.set_found((apps.len() - off.len()) as i32);
        out.set_connected(if on.is_empty() { tr("Turn on the apps LiteTray should work with.").to_string() } else { on.join(", ") }.into());
        out.set_not_found(off.join(", ").into());
        out.set_connected_title(title.as_str().into());

        let live = vec![
            match &self.update {
                Some(u) => info(&fill("Version {} is ready", &[&u.version]), 1, -1.0),
                None => plain(&fill("Version {}", &[&env!("LT_VERSION")])),
            },
            info(&output, 0, self.master()),
            first.map_or(plain(""), |m| info(&format!("{}%", m.level), 0, m.level as f32 / 100.0)),
            battery,
            prayer,
            pomodoro,
            plain(if s.layout_fix { &s.fix_hotkeys[0] } else { tr("Off") }),
            plain(&title),
            plain(if self.as_it_came() { tr("Original") } else { tr("Changed by you") }),
        ];
        sync(out.get_live(), live, |m| out.set_live(m));
        self.update_levels();
    }

    /// The volumes and brightness in Settings: cheap enough to run on every step of a drag.
    pub(crate) fn update_levels(&self) {
        let Some(w) = self.settings_win.as_ref().filter(|w| w.window().is_visible()) else { return };
        let out = w.global::<Prefs>();
        out.set_volume(self.master() * 100.0);
        out.set_volume_muted(self.master_muted());
        sync(out.get_apps(), self.app_rows(w.window().scale_factor()), |m| out.set_apps(m));
        sync(out.get_monitors(), self.monitor_rows(), |m| out.set_monitors(m));
        let level = self.monitors.iter().map(|m| m.level).find(|l| *l >= 0).unwrap_or(-1);
        out.set_brightness(level);
        let live = out.get_live();
        for (row, text, level) in [(1, None, self.master()), (2, Some(format!("{level}%")), level as f32 / 100.0)] {
            if let Some(mut r) = live.row_data(row).filter(|r| r.level >= 0.0 && r.level != level) {
                r.level = level;
                if let Some(t) = text {
                    r.text = t.into();
                }
                live.set_row_data(row, r);
            }
        }
    }

    pub(crate) fn device_ref(&self, index: i32) -> Option<DeviceRef> {
        let devs = self.device_list();
        let id = devs.get(usize::try_from(index).ok()?)?.0.clone();
        // The plain name: a missing device's label says more.
        let used = self.settings.setups.iter().flat_map(|s| [&s.default_output, &s.comms_output]).map(|d| (&d.id, &d.name));
        let name = self.snap.outputs.iter().map(|d| (&d.id, &d.name)).chain(used).find(|d| *d.0 == id)?.1.clone();
        Some(DeviceRef { id, name })
    }


    /// (name, what it does, installed here, turned on), in the Settings order.
    pub(crate) fn integration_rows(&self) -> Vec<IntegrationRow> {
        self.integration_rows_with(false)
    }

    fn integration_rows_with(&self, refresh: bool) -> Vec<IntegrationRow> {
        let f = self.installed_facts(refresh);
        let s = &self.settings;
        [
            ("SteelSeries Sonar", tr("Pick Sonar's output in the panel; the volume slider sets Sonar's master."), f[0], s.sonar),
            ("Voicemeeter", tr("Started in the background when a sound setup plays to it."), f[1], s.voicemeeter),
            ("OBS Studio", tr("Switches scene and audio inputs with the sound setup ([obs] rules in settings.ini)."), f[2], s.obs_sync),
            ("TranslucentTB", tr("Started again if it stops; offers an Explorer restart when its taskbar effect gets stuck."), f[3], s.keep_translucenttb),
            ("Wallpaper Engine", tr("Its picture stays as your Windows wallpaper when you turn it off."), f[4], s.keep_wallpaper),
            ("Apollo", tr("A switch in the panel starts and stops game streaming; Apollo no longer starts with Windows (asks for admin once)."), f[5], s.apollo),
        ]
        .into_iter()
        .map(|(name, detail, found, enabled)| IntegrationRow { name: name.into(), detail: detail.into(), found, enabled })
        .collect()
    }

    pub(crate) fn set_integration(&mut self, i: usize, on: bool) {
        if in_windows() {
            *self.installed_cache.borrow_mut() = None;
            return self.tell(Act::Integration(i, on));
        }
        *self.installed_cache.borrow_mut() = None;
        match i {
            0 => {
                self.settings.sonar = on;
                self.ensure_sonar();
                if on {
                    if let Some(tx) = &self.sonar_tx {
                        let _ = tx.send(sonar::Cmd::Refresh);
                    }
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
            self.ensure_keeper();
        }
        save_settings(&self.settings);
        self.update_flyout_no_live();
        self.update_settings_window();
    }
}
