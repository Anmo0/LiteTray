//! The tray icon, hotkeys, notices, the right-click menu, Keep Awake, Apollo, the keeper and updates.

use crate::*;
use litetray_core::custom;

fn available(r: &litetray_core::update::Release) -> String {
    fill("LiteTray {0} is available (you have {1}).", &[&r.version, &env!("LT_VERSION")])
}

/// The line in Settings while LiteTray measures itself.
pub(crate) fn measuring() -> String {
    fill("Measuring for {} minutes. Use your PC as usual; the results open by themselves.", &[&usage::MINUTES])
}

impl App {
    pub(crate) fn refresh_tray(&mut self) {
        if in_windows() {
            return;
        }
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd) }.max(96);
        let size = icon::tray_size(dpi);
        let setup = self.current.and_then(|i| self.settings.setups.get(i)).map(|s| s.name.as_str()).unwrap_or("—");
        let tip = format!("LiteTray · {setup}{}{}", if self.mic_muted { tr(" · Mic muted") } else { "" }, if self.keep_awake { tr(" · Keep Awake on") } else { "" });
        let key = (size, self.keep_awake, self.mic_muted);
        let added = self.tray.is_added();
        if added && self.tray_icon_key == Some(key) && self.tray.tip() == tip {
            return;
        }
        let ic = if added && self.tray_icon_key == Some(key) {
            None
        } else {
            let make_logo = || {
                // The logo from the exe's resources (2 = with the Keep Awake dot); drawn glyph as fallback.
                unsafe {
                    let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
                    let id = if self.keep_awake { 2usize } else { 1 };
                    // As drawn for this size, at any of Windows' usual scales; the other call would load more
                    // than it draws.
                    if icon::LOGO_SIZES.contains(&size) {
                        LoadImageW(Some(hinst), PCWSTR(id as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR).ok().map(|h| HICON(h.0))
                    } else {
                        windows::Win32::UI::Controls::LoadIconWithScaleDown(Some(hinst), PCWSTR(id as *const u16), size, size).ok()
                    }
                }
                .or_else(|| icon::make(size, icon::Glyph::Symbol('\u{E767}'), 0xFFFFFF, self.keep_awake.then_some(KEEP_AWAKE_DOT)))
            };
            // A muted microphone shows as a red crossed-out mic, so it's never forgotten on.
            // Build it first and create the standard logo lazily so no owned HICON is ever leaked.
            if self.mic_muted {
                icon::make(size, icon::Glyph::Symbol(MIC_OFF), MIC_OFF_RED, self.keep_awake.then_some(KEEP_AWAKE_DOT)).or_else(make_logo)
            } else {
                make_logo()
            }
        };
        let made_icon = ic.is_some();
        self.tray.set(ic, &tip);
        if self.tray.is_added() && (made_icon || self.tray_icon_key == Some(key)) {
            self.tray_icon_key = Some(key);
        } else if !self.tray.is_added() {
            self.tray_icon_key = None;
        }
    }

    /// The notice goes on the notice monitor (the ZOWIE), found by EDID; primary otherwise.
    pub(crate) fn notice(&self, about: About, text: &str) {
        self.say(about, &Notice::new(glyph::INFO, notice::BLUE, text));
    }

    /// Something didn't work or needs a hand.
    pub(crate) fn warn(&self, text: &str) {
        self.say(About::Problem, &Notice::new(glyph::WARNING, notice::AMBER, text));
    }

    /// The sound went somewhere.
    pub(crate) fn sound_notice(&self, text: &str, sub: Option<&str>) {
        // The watched headset gets its own picture.
        let headset = !self.settings.headset_name.is_empty() && text.contains(self.settings.headset_name.as_str());
        let n = Notice::new(if headset { device_glyph(batteries::Kind::Headset) } else { glyph::SPEAKER }, notice::BLUE, text);
        self.say(About::Sound, &if let Some(s) = sub { n.detail(s) } else { n });
    }

    /// Battery and update messages: a Windows notification, or an on-screen notice
    /// when that is chosen in Settings.
    pub(crate) fn alert(&self, about: About, n: Notice, title: &str, text: &str, icon: impl FnOnce() -> Option<HICON>) {
        if self.settings.notice_all && self.osd.is_some() {
            self.say(about, &n);
        } else if self.tells(about) {
            self.tray.notify_with(title, text, icon());
        }
    }

    pub(crate) fn show_notice(&self, n: &Notice, ms: u32) {
        if in_windows() {
            return self.tell(Act::Notice(n.clone(), ms));
        }
        if let Some(osd) = &self.osd {
            osd.show(n, self.notice_place(), ms);
        }
    }

    /// Where notices show, and in which look.
    pub(crate) fn notice_place(&self) -> osd::Spot {
        let target = ddc::displays().into_iter().find(|(_, gdi, _)| ddc::edid_of_gdi(gdi).as_deref() == Some(self.settings.notice_monitor.as_str()));
        let h = match target {
            Some((h, _, _)) => h,
            None => unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) },
        };
        let (_, work, dpi) = monitor_info(h);
        osd::Spot { style: self.settings.notice_style, place: self.settings.custom.messages.place, work, dpi }
    }


    pub(crate) fn register_hotkeys(&mut self) {
        if in_windows() {
            return self.tell(Act::Hotkeys);
        }
        unsafe {
            for id in [HK_CYCLE, HK_BRIGHT_UP, HK_BRIGHT_DOWN, HK_MIC, HK_MUTE] {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.hotkey_status.clear();
        let reg = |id: i32, spec: &str| -> Result<(), String> {
            let (m, vk) = parse_hotkey(spec).ok_or_else(|| fill("Can't read hotkey \"{}\".", &[&spec]))?;
            unsafe { RegisterHotKey(Some(self.hwnd), id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, vk) }
                .map_err(|_| fill("{} is already used by another app.", &[&spec]))
        };
        if let Err(e) = reg(HK_CYCLE, &self.settings.cycle_hotkey.clone()) {
            self.hotkey_status = e;
        }
        self.bright_status.clear();
        if self.settings.bright_keys {
            let keys = [(HK_BRIGHT_UP, &self.settings.bright_up), (HK_BRIGHT_DOWN, &self.settings.bright_down)];
            self.bright_status = keys.iter().filter_map(|(id, spec)| reg(*id, spec).err()).collect::<Vec<_>>().join(" ");
        }
        self.mic_status.clear();
        if self.settings.mic_mute {
            if let Err(e) = reg(HK_MIC, &self.settings.mic_hotkey.clone()) {
                self.mic_status = e;
            }
        }
        self.sound_mute_status.clear();
        if self.settings.sound_mute {
            if let Err(e) = reg(HK_MUTE, &self.settings.sound_mute_hotkey.clone()) {
                self.sound_mute_status = e;
            }
        }
        self.register_fix_hotkeys();
    }

    /// The mic hotkey: mutes or unmutes the default microphones (on a worker thread, COM).
    pub(crate) fn toggle_mic(&mut self) {
        std::thread::spawn(|| {
            let r = mic::toggle();
            post(move |a| {
                paths::log(&format!("mic {r:?}"));
                match r {
                    Ok(muted) => {
                        a.mic_muted = muted;
                        let n = if muted { Notice::new(glyph::MIC_OFF, notice::RED, tr("Microphone muted")) } else { Notice::new(glyph::MIC, notice::GREEN, tr("Microphone on")) };
                        a.say(About::Mute, &n);
                    }
                    Err(e) => a.warn(&e),
                }
                a.refresh_tray();
            });
        });
    }

    /// Reads whether the microphone is muted (it may have been muted elsewhere), for the tray icon.
    pub(crate) fn read_mic(&mut self) {
        if in_windows() {
            return self.tell(Act::ReadMic);
        }
        if !self.settings.mic_mute {
            if self.mic_muted {
                self.mic_muted = false;
                self.refresh_tray();
            }
            return;
        }
        std::thread::spawn(|| {
            let m = mic::muted();
            post(move |a| {
                if a.mic_muted != m {
                    a.mic_muted = m;
                    a.refresh_tray();
                }
            });
        });
    }

    /// Layout fix hotkeys; released while a full-screen game is in front, unless Settings says
    /// they work there too.
    pub(crate) fn register_fix_hotkeys(&mut self) {
        if in_windows() {
            return self.tell(Act::Hotkeys);
        }
        for id in HK_FIX {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.fix_status.clear();
        if !self.settings.layout_fix || (self.fix_suspended && !self.settings.fix_in_games) {
            return;
        }
        let mut taken = Vec::new();
        for (id, spec) in HK_FIX.iter().zip(self.settings.fix_hotkeys.clone()) {
            let ok = parse_hotkey(&spec).map(|(m, vk)| unsafe { RegisterHotKey(Some(self.hwnd), *id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, vk) }.is_ok()).unwrap_or(false);
            if !ok {
                taken.push(spec);
            }
        }
        if !taken.is_empty() {
            self.fix_status = fill("In use by another app (radd?): {}", &[&taken.join(", ")]);
            paths::log(&format!("layout fix: {}", self.fix_status));
            // Otherwise the shortcut just does nothing and the owner can't tell why.
            if !self.fix_taken_told && self.osd.is_some() {
                self.fix_taken_told = true;
                self.warn(&fill("{} is used by another app (radd?). Close it and LiteTray's layout fix takes over.", &[&taken.join(", ")]));
            }
        }
    }

    pub(crate) fn sync_foreground_hook(&mut self) {
        if in_windows() {
            return;
        }
        let need = self.settings.layout_fix || self.sonar_kept || self.pomodoro.is_running();
        if need && self.fg_hook.is_none() {
            let h = unsafe {
                windows::Win32::UI::Accessibility::SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(on_foreground),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if !h.is_invalid() {
                self.fg_hook = Some(h);
            }
            self.on_foreground_change();
        } else if !need {
            if let Some(h) = self.fg_hook.take() {
                unsafe {
                    let _ = windows::Win32::UI::Accessibility::UnhookWinEvent(h);
                }
            }
            self.fix_suspended = false;
            self.gg_in_front = false;
        }
    }

    pub(crate) fn on_foreground_change(&mut self) {
        // Sonar's Device Manager was opened, or left.
        if self.sonar_kept && sonar::gg_in_front() != self.gg_in_front {
            self.gg_in_front = !self.gg_in_front;
            self.sonar_stirs();
        }
        if !self.settings.layout_fix && !self.pomodoro.is_running() {
            self.fix_suspended = false;
            return;
        }
        let full = layout_fix::foreground_is_fullscreen();
        if full != self.fix_suspended {
            self.fix_suspended = full;
            if !self.settings.fix_in_games {
                paths::log(&format!("layout fix hotkeys {}", if full { "released (full-screen app)" } else { "back" }));
                self.register_fix_hotkeys();
            }
            // The Pomodoro counts by the second only while its counter can be seen.
            if self.pomodoro.is_running() {
                self.tick_pomodoro();
            }
        } else if self.settings.layout_fix && !self.fix_status.is_empty() && (!full || self.settings.fix_in_games) {
            // A shortcut was taken (radd running): claim it once the other app lets go.
            self.register_fix_hotkeys();
        }
    }


    pub(crate) fn set_keep_awake(&mut self, on: bool) {
        paths::log(&format!("keep awake {on}"));
        self.keep_awake = on;
        if in_windows() {
            return self.tell(Act::KeepAwake(on));
        }
        sys::keep_awake(on);
        self.refresh_tray();
        self.update_flyout();
    }

    /// The panel's Apollo switch: start or stop its service off the UI thread.
    pub(crate) fn set_apollo(&mut self, on: bool) {
        if self.apollo_busy {
            self.update_flyout();
            return;
        }
        if in_windows() {
            return self.tell(Act::Apollo(on));
        }
        paths::log(&format!("apollo {on}"));
        self.apollo_busy = true;
        self.apollo_on = on;
        self.notice(About::Apps, if on { tr("Starting Apollo…") } else { tr("Stopping Apollo…") });
        std::thread::spawn(move || {
            let r = apollo::set_running(on);
            post(move |a| a.on_apollo(on, r));
        });
    }

    pub(crate) fn on_apollo(&mut self, wanted: bool, r: Result<bool, String>) {
        self.apollo_busy = false;
        match r {
            Ok(running) => {
                self.apollo_on = running;
                let text = match (wanted, running) {
                    (true, true) => tr("Apollo is on"),
                    (false, false) => tr("Apollo is off"),
                    (true, false) => tr("Apollo didn't start"),
                    (false, true) => tr("Apollo is still running"),
                };
                self.notice(About::Apps, text);
            }
            Err(e) => {
                paths::log(&format!("apollo: {e}"));
                self.apollo_on = apollo::running();
                self.warn(&format!("Apollo: {e}"));
            }
        }
        self.update_flyout();
    }

    /// The one-time elevated step (UAC) that lets the switch control Apollo's service.
    pub(crate) fn apollo_setup(&mut self) {
        self.apollo_busy = true;
        std::thread::spawn(|| {
            let r = apollo::setup();
            post(move |a| {
                a.apollo_busy = false;
                match r {
                    Ok(()) => {
                        a.apollo_on = apollo::running();
                        a.notice(About::Apps, tr("Apollo: use the switch in the panel to start and stop it"));
                    }
                    Err(e) => {
                        paths::log(&format!("apollo setup: {e}"));
                        a.settings.apollo = false;
                        save_settings(&a.settings);
                        a.warn(&fill("Apollo not set up: {}", &[&e]));
                    }
                }
                a.update_flyout();
                a.update_settings_window();
            });
        });
    }

    pub(crate) fn ensure_keeper(&mut self) {
        if in_windows() {
            return;
        }
        let want = self.settings.keep_translucenttb || self.settings.keep_wallpaper;
        if want {
            if let Some(tx) = &self.keeper_tx {
                let _ = tx.send(keeper::Cmd::Set { ttb: self.settings.keep_translucenttb, wallpaper: self.settings.keep_wallpaper });
            } else {
                self.keeper_tx = Some(keeper::spawn(self.settings.keep_translucenttb, self.settings.keep_wallpaper, self.app_born, |e| post(move |a| a.on_keeper(e))));
            }
        } else if let Some(tx) = self.keeper_tx.take() {
            let _ = tx.send(keeper::Cmd::Quit);
        }
    }

    pub(crate) fn ensure_sonar(&mut self) {
        if in_windows() {
            return;
        }
        if self.settings.sonar {
            if self.sonar_tx.is_none() {
                self.sonar_tx = Some(sonar::spawn(|s| post(move |a| a.on_sonar(s))));
            }
        } else if let Some(tx) = self.sonar_tx.take() {
            let _ = tx.send(sonar::Cmd::Quit);
        }
    }

    pub(crate) fn exit(&mut self) {
        if let Some(h) = self.fg_hook.take() {
            unsafe {
                let _ = windows::Win32::UI::Accessibility::UnhookWinEvent(h);
            }
        }
        let _ = self.audio.send(audio_thread::Cmd::Quit);
        let _ = self.battery_tx.send(batteries::Cmd::Quit);
        if let Some(tx) = self.sonar_tx.take() {
            let _ = tx.send(sonar::Cmd::Quit);
        }
        if let Some(tx) = self.keeper_tx.take() {
            let _ = tx.send(keeper::Cmd::Quit);
        }
        sys::keep_awake(false);
        self.tray.remove();
        pump::quit();
    }

    pub(crate) fn on_keeper(&mut self, e: keeper::Event) {
        paths::log(&format!("keeper: {e:?}"));
        match e {
            keeper::Event::TtbGaveUp => {
                self.ttb_stuck = true;
                self.warn(tr("TranslucentTB keeps closing. Tray menu: Restart Explorer"));
            }
            keeper::Event::WallpaperSaved => self.notice(About::Apps, tr("Wallpaper kept for when Wallpaper Engine is off")),
            // After a crash its helper often stays stuck in Explorer (tested 2026-12-01: the new
            // TranslucentTB ran but the taskbar stayed solid until Explorer restarted).
            keeper::Event::TtbRestarted => {
                self.ttb_stuck = true;
                self.notice(About::Apps, tr("TranslucentTB restarted. Taskbar not clear? Tray menu: Restart Explorer"));
            }
        }
    }


    /// Asks GitHub when the last check is 3 days old (or never ran), if checks are on.
    pub(crate) fn maybe_check_updates(&mut self) {
        if in_windows() {
            return self.tell(Act::UpdateIfDue);
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if self.settings.check_updates && litetray_core::update::check_due(now, self.settings.last_update_check) {
            self.updater_tx.send(updater::Cmd::Check { beta: self.settings.beta_updates });
        }
    }

    /// Asks GitHub now.
    pub(crate) fn check_updates(&mut self) {
        if in_windows() {
            return self.tell(Act::UpdateCheck);
        }
        self.updater_tx.send(updater::Cmd::Check { beta: self.settings.beta_updates });
    }

    /// Samples LiteTray's own CPU, memory and handles for ten minutes, then opens usage.txt.
    pub(crate) fn measure_usage(&mut self) {
        if in_windows() {
            return self.tell(Act::Measure);
        }
        let started = usage::start(|text| {
            let path = paths::dir().join("usage.txt");
            let saved = paths::write_atomic(&path, &text).is_ok();
            if saved {
                let p: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).chain(Some(0)).collect();
                open_uri(PCWSTR(p.as_ptr()));
            }
            post(move |a| {
                a.usage_status = if saved { tr("Saved to usage.txt in LiteTray's settings folder.").into() } else { tr("Couldn't save usage.txt.").into() };
                a.update_settings_window();
            });
        });
        if started {
            self.usage_status = measuring();
            self.update_settings_window();
        }
    }

    pub(crate) fn install_update(&mut self) {
        if in_windows() {
            return self.tell(Act::UpdateInstall);
        }
        if let Some(r) = self.update.clone() {
            self.updater_tx.send(updater::Cmd::Install(r));
        }
    }

    pub(crate) fn on_updater(&mut self, e: updater::Event) {
        paths::log(&format!("updater {e:?}"));
        match e {
            updater::Event::Checked { at } => {
                self.settings.last_update_check = at;
                save_settings(&self.settings);
            }
            updater::Event::Available(r) => {
                self.update_status = available(&r);
                if self.update_told.as_deref() != Some(r.version.as_str()) {
                    self.update_told = Some(r.version.clone());
                    let text = fill("Version {} is ready. Right-click the tray icon and choose Update.", &[&r.version]);
                    let n = Notice::new(glyph::UPDATE, notice::BLUE, &fill("LiteTray {} is ready", &[&r.version])).detail(tr("Right-click the tray icon to update"));
                    self.alert(About::Update, n, tr("LiteTray update"), &text, || None);
                }
                self.update = Some(r);
                if self.update_now {
                    self.install_update();
                }
            }
            updater::Event::UpToDate => {
                self.update = None;
                self.update_status = fill("You have the latest version ({}).", &[&env!("LT_VERSION")]);
            }
            updater::Event::CheckFailed(e) => self.update_status = fill("Couldn't check for updates: {}", &[&e]),
            updater::Event::Downloading(v) => {
                self.update_status = fill("Downloading {}…", &[&v]);
                // Nothing to act on, so it needn't stay as long as the one before it.
                if self.tells(About::Update) {
                    let ms = self.settings.custom.messages.ms(About::Update).min(2500);
                    self.show_notice(&Notice::new(glyph::UPDATE, notice::BLUE, &fill("Updating to {}…", &[&v])), ms);
                }
            }
            updater::Event::Restarting(_) => {
                self.exit();
                return;
            }
            updater::Event::InstallFailed(e) => {
                self.update_status = fill("Update failed: {}", &[&e]);
                self.warn(tr("Update failed"));
            }
        }
        self.update_settings_window();
    }


    /// The interface in another language, everywhere at once.
    pub(crate) fn set_language(&mut self, arabic: bool) {
        self.settings.arabic = arabic;
        // Who reads the app in Arabic wants the prayer times and the Pomodoro so too. Back in
        // English they stay as they are: many keep those in Arabic.
        if arabic {
            self.settings.prayer_lang = "ar".into();
        }
        save_settings(&self.settings);
        speak(arabic);
        // Lines written in the language before.
        self.status.clear();
        self.ai_prompt_status.clear();
        self.city_search_status.clear();
        self.found.clear();
        self.update_status = self.update.as_ref().map(available).unwrap_or_default();
        self.usage_status = if usage::running() { measuring() } else { String::new() };
        self.register_hotkeys();
        self.refresh_tray();
        self.prayer_item = None;
        self.tick_prayer();
        self.tick_pomodoro();
        self.update_flyout();
        self.update_settings_window();
        self.ask_glass();
    }

    pub(crate) fn context_menu(&mut self) {
        let wide = |t: &str| windows::core::HSTRING::from(t);
        let startup = self.read_starts_with_windows(true);
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(m, MF_STRING, MENU_SETTINGS, &wide(tr("Settings")));
            let shown = |i: usize| self.settings.custom.tray.is_shown(i);
            if shown(custom::TRAY_STARTUP) {
                let flags = if startup { MF_STRING | MF_CHECKED } else { MF_STRING };
                let _ = AppendMenuW(m, flags, MENU_STARTUP, &wide(tr("Start with Windows")));
            }
            if self.settings.sound_mute && shown(custom::TRAY_SOUND) {
                let flags = if self.master_muted() { MF_STRING | MF_CHECKED } else { MF_STRING };
                let label = windows::core::HSTRING::from(format!("{}\t{}", tr("Mute sound"), self.settings.sound_mute_hotkey));
                let _ = AppendMenuW(m, flags, MENU_MUTE, &label);
            }
            if self.settings.mic_mute && shown(custom::TRAY_MIC) {
                let flags = if self.mic_muted { MF_STRING | MF_CHECKED } else { MF_STRING };
                let label = windows::core::HSTRING::from(format!("{}\t{}", tr("Mute microphone"), self.settings.mic_hotkey));
                let _ = AppendMenuW(m, flags, MENU_MIC, &label);
            }
            if self.settings.pomodoro && shown(custom::TRAY_POMODORO) {
                let label = windows::core::HSTRING::from(self.pomodoro_menu_label());
                let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO, &label);
                if self.pomodoro.phase().is_some() {
                    let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO_STOP, &wide(tr("Stop Pomodoro")));
                }
                let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO_PANEL, &wide(tr("Pomodoro controls")));
            }
            if let Some(r) = &self.update {
                let label = windows::core::HSTRING::from(fill("Update to {}", &[&r.version]));
                let _ = AppendMenuW(m, MF_STRING, MENU_UPDATE, &label);
            }
            if self.ttb_stuck {
                let _ = AppendMenuW(m, MF_STRING, MENU_RESTART_EXPLORER, &wide(tr("Restart Explorer (clear the taskbar again)")));
            }
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(m, MF_STRING, MENU_EXIT, &wide(tr("Exit")));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | if lang::arabic() { TPM_LAYOUTRTL } else { TPM_LEFTALIGN }, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(m);
            match cmd.0 as usize {
                MENU_SETTINGS => self.open_settings(),
                MENU_STARTUP => {
                    let target = !startup;
                    if sys::set_start_with_windows(target).is_ok() {
                        self.startup_cache.set(Some(target));
                        self.update_settings_window();
                    }
                }
                MENU_EXIT => self.exit(),
                MENU_UPDATE => self.install_update(),
                MENU_MIC => self.toggle_mic(),
                MENU_MUTE => self.toggle_master_mute(true),
                MENU_POMODORO => self.pomodoro_do(Do::Click),
                MENU_POMODORO_STOP => self.pomodoro_do(Do::Stop),
                MENU_POMODORO_PANEL => self.toggle_pomodoro_panel(None),
                MENU_RESTART_EXPLORER => {
                    self.ttb_stuck = false;
                    sys::restart_explorer();
                }
                _ => {}
            }
        }
    }
}
