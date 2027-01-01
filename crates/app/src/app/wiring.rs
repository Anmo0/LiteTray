//! Connects the flyout and settings window callbacks to the app.

use crate::*;

pub(crate) fn wire_flyout(f: &Flyout) {
    f.on_setup_clicked(|i| with_app(move |a| a.apply(i as usize, true)));
    f.on_sonar_output_clicked(|i| with_app(move |a| a.set_sonar_output(i as usize)));
    // Each move also updates the slider rows, so the number beside a slider follows it while
    // it is dragged (it used to stay put until the flyout reopened).
    f.on_master_moved(|v| with_app(move |a| a.master_moved(v)));
    f.on_master_mute_toggled(|| with_app(|a| a.master_mute_toggled()));
    f.on_app_moved(|pid, v| with_app(move |a| a.app_moved(pid, v)));
    f.on_app_mute_toggled(|pid| with_app(move |a| a.app_mute_toggled(pid)));
    f.on_monitor_moved(|i, level| with_app(move |a| {
        a.set_level(i as usize, level);
        a.update_sliders();
    }));
    f.on_link_toggled(|on| with_app(move |a| a.link_monitors(on)));
    f.on_keep_awake_toggled(|on| with_app(move |a| a.set_keep_awake(on)));
    f.on_apollo_toggled(|on| with_app(move |a| a.set_apollo(on)));
    f.on_settings(|page| with_app(move |a| a.settings_from_menu(page)));
    f.on_list(|on| with_app(move |a| {
        a.flyout.set_listing(on);
        a.shape_menu();
    }));
    f.on_leave(|| with_app(|a| a.hide_menu()));
    f.on_shaped(|| with_app(|a| a.shape_menu()));
}

pub(crate) fn wire_card(c: &BatteryCard) {
    use batteries::Change;
    use litetray_core::battery::{dpi_step, dpi_typed};
    let dpi = |d: u16| Change { dpi: Some(d), ..Default::default() };
    c.on_dpi_step(move |up| with_app(move |a| {
        if let Some(m) = a.mouse {
            a.change_mouse(dpi(dpi_step(m.dpi, up)));
        }
    }));
    c.on_dpi_picked(move |d| with_app(move |a| a.change_mouse(dpi(d as u16))));
    // Not a DPI: the field goes back to the DPI in use by itself.
    c.on_dpi_typed(move |t| {
        if let Some(d) = dpi_typed(&t) {
            with_app(move |a| a.change_mouse(dpi(d)));
        }
    });
    c.on_shaped(|| with_app(|a| {
        if a.card.is_open() {
            a.paint_card();
        }
    }));
    c.on_rate_picked(|r| with_app(move |a| a.change_mouse(Change { rate: Some(r as u16), ..Default::default() })));
}

pub(crate) fn wire_settings(win: &SettingsWindow) {
    let w = win.global::<Prefs>();
    w.on_add_from_current(|| with_app(|a| {
        if let Some(s) = a.setup_from_current() {
            a.settings.setups.push(s);
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_setup_changed(|i, e| with_app(move |a| {
        let i = i as usize;
        let (d, c) = (a.device_ref(e.default_index), a.device_ref(e.comms_index));
        let Some(s) = a.settings.setups.get_mut(i) else { return };
        let renamed = s.name != e.name.as_str();
        if !e.name.trim().is_empty() {
            s.name = e.name.trim().to_string();
        }
        if let Some(d) = d {
            s.default_output = d;
        }
        if let Some(c) = c {
            s.comms_output = c;
        }
        s.pins = if e.release { PinPolicy::Release } else { PinPolicy::Keep };
        save_settings(&a.settings);
        // Rebuilding the list while typing a name would steal the text box's focus.
        if !renamed {
            a.update_settings_window();
        }
        a.update_flyout();
    }));
    w.on_move_setup(|from, to| with_app(move |a| {
        let (f, t) = (from as usize, to as usize);
        if f < a.settings.setups.len() && t < a.settings.setups.len() {
            a.settings.setups.swap(f, t);
            a.current = a.current.map(|c| if c == f { t } else if c == t { f } else { c });
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_delete_setup(|i| with_app(move |a| {
        let i = i as usize;
        if i < a.settings.setups.len() {
            a.settings.setups.remove(i);
            a.current = None;
            save_settings(&a.settings);
            a.update_settings_window();
            a.update_flyout();
        }
    }));
    w.on_apply_hotkey(|t| with_app(move |a| {
        a.settings.cycle_hotkey = t.trim().to_string();
        a.register_hotkeys();
        save_settings(&a.settings);
        a.update_settings_window();
    }));
    w.on_mic_mute_toggled(|on| with_app(move |a| {
        a.settings.mic_mute = on;
        a.register_hotkeys();
        save_settings(&a.settings);
        a.read_mic();
        a.update_settings_window();
    }));
    w.on_sound_mute_toggled(|on| with_app(move |a| {
        a.settings.sound_mute = on;
        a.register_hotkeys();
        save_settings(&a.settings);
        a.update_settings_window();
    }));
    // The headset switch: on/off, the device, and the setups for on and off (indexes; -1 = none).
    w.on_headset_switch_changed(|on, dev, on_i, off_i| with_app(move |a| {
        let choices = a.headset_choices();
        let old_key = a.settings.headset_key.clone();
        a.settings.headset_switch = on;
        let pick = usize::try_from(dev)
            .ok()
            .and_then(|i| choices.get(i))
            .or_else(|| if old_key.is_empty() { choices.iter().find(|c| c.2 == batteries::Kind::Headset).or(choices.first()) } else { None });
        if let Some((k, n, _)) = pick {
            a.settings.headset_key = k.clone();
            a.settings.headset_name = a.battery_name(k).unwrap_or_else(|| n.clone());
        }
        let names: Vec<String> = a.settings.setups.iter().map(|s| s.name.clone()).collect();
        let new_device = a.settings.headset_key != old_key;
        if new_device || (a.settings.headset_on.is_empty() && a.settings.headset_off.is_empty()) {
            // A new headset: guess its setup from the outputs' names.
            let outs: Vec<&str> = a.settings.setups.iter().map(|s| s.default_output.name.as_str()).collect();
            let (g_on, g_off) = litetray_core::headset_switch::guess_setups(&a.settings.headset_name, &outs);
            a.settings.headset_on = g_on.map(|i| names[i].clone()).unwrap_or_default();
            a.settings.headset_off = g_off.map(|i| names[i].clone()).unwrap_or_default();
        } else {
            if let Some(n) = usize::try_from(on_i).ok().and_then(|i| names.get(i)) {
                a.settings.headset_on = n.clone();
            }
            if let Some(n) = usize::try_from(off_i).ok().and_then(|i| names.get(i)) {
                a.settings.headset_off = n.clone();
            }
        }
        save_settings(&a.settings);
        a.watch_headset();
        a.update_settings_window();
    }));
    // Keep Sonar's devices: on/off (the first time on also saves), and Save.
    w.on_sonar_keep_toggled(|on| with_app(move |a| {
        a.settings.sonar_keep = on;
        save_settings(&a.settings);
        if on && a.settings.sonar_saved.is_empty() {
            a.save_sonar_arrangement();
        }
        a.sync_sonar_keep();
        a.update_settings_window();
    }));
    w.on_sonar_keep_save(|| with_app(|a| a.save_sonar_arrangement()));
    w.on_apply_mic_hotkey(|t| with_app(move |a| {
        let t = t.trim().to_string();
        if !t.is_empty() {
            a.settings.mic_hotkey = t;
        }
        a.register_hotkeys();
        save_settings(&a.settings);
        a.update_settings_window();
    }));
    w.on_apply_sound_mute_hotkey(|t| with_app(move |a| {
        let t = t.trim().to_string();
        if !t.is_empty() {
            a.settings.sound_mute_hotkey = t;
        }
        a.register_hotkeys();
        save_settings(&a.settings);
        a.update_settings_window();
    }));
    w.on_calibration_changed(|i, min, max| with_app(move |a| {
        if let Some(m) = a.monitors.get(i as usize) {
            let edid = m.edid.clone();
            a.settings.set_calibration(&edid, Calibration { min: min.max(0) as u32, max: max.max(0) as u32 });
            save_settings(&a.settings);
            let lv = a.monitors[i as usize].level;
            if lv >= 0 {
                a.set_level(i as usize, lv);
            }
        }
    }));
    w.on_notice_monitor_changed(|i| with_app(move |a| {
        if let Some(m) = a.monitors.get(i as usize) {
            a.settings.notice_monitor = m.edid.clone();
            save_settings(&a.settings);
            a.show_notice(&Notice::new(glyph::INFO, notice::BLUE, tr("Notices show here")), osd::LOOK_MS);
        }
    }));
    // A new look shows itself at once.
    w.on_notice_style_changed(|i| with_app(move |a| {
        a.settings.notice_style = (i.max(0) as u32).min(notice::STYLES.len() as u32 - 1);
        save_settings(&a.settings);
        a.show_notice(&Notice::new(glyph::BRIGHTNESS, notice::AMBER, &fill("Brightness {}", &[&"60%"])).value("60%", Some(60)), a.settings.custom.messages.ms(About::Brightness));
        a.fill_customise();
    }));
    // The glass follows the slider and the colours as they are moved.
    w.on_glass_clear_moved(|v| with_app(move |a| {
        a.settings.glass = litetray_core::glass::Clear::new(v.round().clamp(0.0, 100.0) as u8);
        a.glass_picked();
    }));
    w.on_glass_colour_picked(|own, c| with_app(move |a| {
        a.settings.glass_colour = (!own).then_some(c.as_argb_encoded() & 0xFF_FFFF);
        a.glass_picked();
    }));
    w.on_open_transparency(|| open_uri(w!("ms-settings:personalization-colors")));
    w.on_notice_all_toggled(|on| with_app(move |a| {
        a.settings.notice_all = on;
        save_settings(&a.settings);
        a.fill_customise();
    }));
    w.on_setup_picked(|i| with_app(move |a| a.apply(i as usize, false)));
    w.on_volume_moved(|v| with_app(move |a| a.master_moved(v / 100.0)));
    w.on_volume_mute_toggled(|| with_app(|a| a.master_mute_toggled()));
    w.on_app_moved(|pid, v| with_app(move |a| a.app_moved(pid, v)));
    w.on_app_mute_toggled(|pid| with_app(move |a| a.app_mute_toggled(pid)));
    // -1: the monitor the board shows, the first that answers (all of them when linked).
    w.on_monitor_moved(|i, v| with_app(move |a| {
        let i = usize::try_from(i).ok().or_else(|| a.monitors.iter().position(|m| m.level >= 0));
        if let Some(i) = i.filter(|i| *i < a.monitors.len()) {
            a.set_level(i, v);
            a.update_sliders();
        }
    }));
    w.on_monitors_link_toggled(|on| with_app(move |a| a.link_monitors(on)));
    w.on_keep_awake_toggled(|on| with_app(move |a| a.set_keep_awake(on)));
    w.on_pomodoro_click(|| with_app(|a| a.pomodoro_do(Do::Click)));
    w.on_pomodoro_stop(|| with_app(|a| a.pomodoro_do(Do::Stop)));
    win.on_glass_changed(|| with_app(|a| a.ask_glass()));
    win.global::<Panes>().on_placed(|n, x, y, w, h| with_app(move |a| a.tile_placed(n.max(0) as usize, (x, y, w, h))));
    w.on_settings_style_changed(|i| with_app(move |a| {
        a.settings.settings_style = (i.max(0) as u32).min(litetray_core::settings::SETTINGS_STYLES.len() as u32 - 1);
        save_settings(&a.settings);
        a.dress_settings();
        a.update_settings_window();
    }));
    // Posted: the list it was picked from is replaced by the other language's.
    w.on_language_changed(|i| post(move |a| a.set_language(i == 1)));
    w.on_bar_pressed(super::settings_frame::press);
    w.on_start_with_windows_toggled(|on| with_app(move |a| {
        if sys::set_start_with_windows(on).is_ok() {
            a.startup_cache.set(Some(on));
        } else {
            a.startup_cache.set(None);
        }
    }));
    w.on_battery_placed(|i, place| with_app(move |a| {
        let Some(key) = a.present_batteries().get(i as usize).map(|s| s.key.clone()) else { return };
        a.settings.tray_hidden.retain(|k| *k != key);
        a.settings.battery_hidden.retain(|k| *k != key);
        match place {
            1 => a.settings.tray_hidden.push(key),
            2 => a.settings.battery_hidden.push(key),
            _ => {}
        }
        save_settings(&a.settings);
        a.refresh_battery_icons();
        a.fill_customise();
        a.update_flyout();
    }));
    // Reads every HID device (a second or so), so off the UI thread; opens the file when done.
    w.on_save_device_list(|| {
        std::thread::spawn(|| {
            let path = paths::dir().join("devices.txt");
            if paths::write_atomic(&path, &batteries::device_report()).is_ok() {
                let p: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain(Some(0)).collect();
                open_uri(PCWSTR(p.as_ptr()));
            }
        });
    });
    // Builds the prompt off the UI thread (the device list reads every HID device), then copies it.
    w.on_copy_ai_prompt(|| {
        with_app(|a| {
            a.ai_prompt_status = tr("Reading the devices on this PC…").into();
            a.update_settings_window();
        });
        std::thread::spawn(|| {
            let text = litetray_core::ai_prompt::build(env!("LT_VERSION"), &batteries::device_report());
            post(move |a| {
                a.ai_prompt_status = if layout_fix::copy_text(a.hwnd, &text) {
                    tr("Copied. Paste it into your AI, then open the battery flyout once it has written batteries.ini.").into()
                } else {
                    tr("Couldn't reach the clipboard. Try again.").into()
                };
                a.update_settings_window();
            });
        });
    });
    w.on_measure_usage(|| with_app(|a| a.measure_usage()));
    w.on_layout_fix_toggled(|on| with_app(move |a| {
        a.settings.layout_fix = on;
        save_settings(&a.settings);
        a.sync_foreground_hook();
        a.register_fix_hotkeys();
        a.update_settings_window();
    }));
    w.on_fix_in_games_toggled(|on| with_app(move |a| {
        a.settings.fix_in_games = on;
        save_settings(&a.settings);
        a.register_fix_hotkeys();
        a.update_settings_window();
    }));
    w.on_battery_style_changed(|i| with_app(move |a| {
        a.settings.battery_style = (i.max(0) as u32).min(litetray_core::settings::BATTERY_STYLES.len() as u32 - 1);
        save_settings(&a.settings);
        a.update_flyout();
    }));
    w.on_mouse_on_card_toggled(|on| with_app(move |a| {
        a.settings.mouse_on_card = on;
        save_settings(&a.settings);
        a.mouse_on_card();
    }));
    w.on_low_battery_changed(|v| with_app(move |a| {
        use litetray_core::battery::{LOW_MAX, LOW_MIN};
        a.settings.low_battery = (v.clamp(LOW_MIN as i32, LOW_MAX as i32)) as u8;
        save_settings(&a.settings);
        // A device below the new level gets its notice on the next read, unless it already
        // had one since its last charge.
        a.refresh_battery_icons();
        a.update_flyout();
    }));
    w.on_pomodoro_toggled(|on| with_app(move |a| {
        a.settings.pomodoro = on;
        // Its switch says "On the taskbar", so that is where it goes.
        if on {
            a.settings.custom.strip.show(taskbar::GROUP_POMODORO as usize, true);
        }
        save_settings(&a.settings);
        a.fill_customise();
        a.tick_pomodoro();
    }));
    w.on_pomodoro_minutes_changed(|focus, brk| with_app(move |a| a.pomodoro_lengths(focus, brk)));
    w.on_pomodoro_sound_toggled(|on| with_app(move |a| {
        a.settings.pomodoro_sound = on;
        save_settings(&a.settings);
        if on {
            sys::reminder_sound();
        }
    }));
    w.on_counter_size_changed(|i| with_app(move |a| {
        let sizes = litetray_core::settings::COUNTER_SIZES;
        a.settings.counter_size = sizes[(i.max(0) as usize).min(sizes.len() - 1)];
        save_settings(&a.settings);
        a.fill_customise();
        a.prayer_item = None;
        a.pomodoro_item = None;
        a.tick_prayer();
        a.tick_pomodoro();
        a.refresh_battery_icons();
    }));
    w.on_prayer_toggled(|on| with_app(move |a| {
        a.settings.prayer = on;
        if on {
            a.settings.custom.strip.show(taskbar::GROUP_PRAYER as usize, true);
        }
        save_settings(&a.settings);
        a.fill_customise();
        a.tick_prayer();
    }));
    w.on_prayer_lang_changed(|i| with_app(move |a| {
        a.settings.prayer_lang = if i == 1 { "en" } else { "ar" }.into();
        save_settings(&a.settings);
        a.prayer_item = None;
        a.tick_prayer();
    }));
    w.on_prayer_notice_toggled(|on| with_app(move |a| {
        a.settings.prayer_notice = on;
        save_settings(&a.settings);
        a.fill_customise();
    }));
    w.on_prayer_style_changed(|i| with_app(move |a| {
        a.settings.prayer_style = (i.max(0) as u32).min(litetray_core::settings::PRAYER_STYLES.len() as u32 - 1);
        save_settings(&a.settings);
        // An open card changes size with its style: redraw it and place it again.
        if a.prayer_card.is_open() {
            a.tick_prayer();
            post(|a| a.place_prayer());
        }
    }));
    w.on_prayer_city_changed(|i| with_app(move |a| {
        // The menu is the found city (when one is chosen) and then the Saudi list.
        let found = a.settings.prayer_city.contains('|');
        let i = i as usize;
        if found && i == 0 {
            return;
        }
        let list = litetray_core::prayer::cities_in_menu_order();
        if let Some(c) = list.get(if found { i - 1 } else { i }) {
            a.set_prayer_city(c.name.to_string());
        }
    }));
    w.on_city_search(|q| with_app(move |a| a.search_city(q.to_string())));
    w.on_city_pick(|i| with_app(move |a| {
        if let Some(f) = a.found.get(i as usize).cloned() {
            a.set_prayer_city(litetray_core::prayer::city_setting(&f.en, &f.ar, f.lat, f.lon, f.tz));
            a.found.clear();
            a.city_search_status.clear();
            a.update_settings_window();
        }
    }));
    w.on_open_tray_settings(|| open_uri(w!("ms-settings:taskbar")));
    w.on_integration_toggled(|i, on| with_app(move |a| a.set_integration(i as usize, on)));
    w.on_check_updates_toggled(|on| with_app(move |a| {
        a.settings.check_updates = on;
        save_settings(&a.settings);
        a.maybe_check_updates();
    }));
    w.on_beta_updates_toggled(|on| with_app(move |a| {
        a.settings.beta_updates = on;
        save_settings(&a.settings);
        // Switched on: look for a test version now rather than in up to 3 days.
        if on && a.settings.check_updates {
            a.check_updates();
        }
    }));
    w.on_check_now(|| with_app(|a| {
        a.update_status = tr("Checking…").into();
        a.update_settings_window();
        a.check_updates();
    }));
    w.on_install_update(|| with_app(|a| a.install_update()));
}
