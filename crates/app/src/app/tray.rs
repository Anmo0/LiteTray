//! The tray icon, hotkeys, notices, the right-click menu, Keep Awake, Apollo, the keeper and updates.

use crate::*;

impl App {
    pub(crate) fn refresh_tray(&mut self) {
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd) }.max(96);
        let size = icon::tray_size(dpi);
        // The logo from the exe's resources (2 = with the Keep Awake dot); drawn glyph as fallback.
        let ic = unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let id = if self.keep_awake { 2usize } else { 1 };
            windows::Win32::UI::Controls::LoadIconWithScaleDown(Some(hinst), PCWSTR(id as *const u16), size, size).ok()
        }
        .or_else(|| icon::make(size, icon::Glyph::Symbol('\u{E767}'), 0xFFFFFF, self.keep_awake.then_some(KEEP_AWAKE_DOT)));
        // A muted microphone shows as a red crossed-out mic, so it's never forgotten on.
        let ic = if self.mic_muted { icon::make(size, icon::Glyph::Symbol(MIC_OFF), MIC_OFF_RED, self.keep_awake.then_some(KEEP_AWAKE_DOT)).or(ic) } else { ic };
        let setup = self.current.and_then(|i| self.settings.setups.get(i)).map(|s| s.name.as_str()).unwrap_or("—");
        let tip = format!("LiteTray · {setup}{}{}", if self.mic_muted { " · Mic muted" } else { "" }, if self.keep_awake { " · Keep Awake on" } else { "" });
        self.tray.set(ic, &tip);
    }

    /// The notice goes on the notice monitor (the ZOWIE), found by EDID; primary otherwise.
    pub(crate) fn notice(&self, text: &str) {
        self.show_notice(&Notice::new(glyph::INFO, notice::BLUE, text), osd::SHORT_MS);
    }

    /// Something didn't work or needs a hand.
    pub(crate) fn warn(&self, text: &str) {
        self.show_notice(&Notice::new(glyph::WARNING, notice::AMBER, text), osd::SHORT_MS);
    }

    /// The sound went somewhere.
    pub(crate) fn sound_notice(&self, text: &str, sub: Option<&str>) {
        // The watched headset gets its own picture.
        let headset = !self.settings.headset_name.is_empty() && text.contains(self.settings.headset_name.as_str());
        let n = Notice::new(if headset { device_glyph(batteries::Kind::Headset) } else { glyph::SPEAKER }, notice::BLUE, text);
        self.show_notice(&if let Some(s) = sub { n.detail(s) } else { n }, osd::SHORT_MS);
    }

    /// Battery and update messages: a Windows notification, or an on-screen notice
    /// when that is chosen in Settings.
    pub(crate) fn alert(&self, n: Notice, title: &str, text: &str, icon: impl FnOnce() -> Option<HICON>) {
        if self.settings.notice_all && self.osd.is_some() {
            self.show_notice(&n, osd::LONG_MS);
        } else {
            self.tray.notify_with(title, text, icon());
        }
    }

    pub(crate) fn show_notice(&self, n: &Notice, ms: u32) {
        let Some(osd) = &self.osd else { return };
        let (work, dpi) = self.notice_place();
        osd.show(n, self.settings.notice_style, work, dpi, ms);
    }

    /// The work area and scale of the notice monitor.
    pub(crate) fn notice_place(&self) -> (RECT, u32) {
        let target = ddc::displays().into_iter().find(|(_, gdi, _)| ddc::edid_of_gdi(gdi).as_deref() == Some(self.settings.notice_monitor.as_str()));
        let h = match target {
            Some((h, _, _)) => h,
            None => unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) },
        };
        let (_, work, dpi) = monitor_info(h);
        (work, dpi)
    }


    pub(crate) fn register_hotkeys(&mut self) {
        unsafe {
            for id in [HK_CYCLE, HK_BRIGHT_UP, HK_BRIGHT_DOWN, HK_MIC] {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.hotkey_status.clear();
        let reg = |id: i32, spec: &str| -> Result<(), String> {
            let (m, vk) = parse_hotkey(spec).ok_or_else(|| format!("Can't read hotkey \"{spec}\"."))?;
            unsafe { RegisterHotKey(Some(self.hwnd), id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, vk) }
                .map_err(|_| format!("{spec} is already used by another app."))
        };
        if let Err(e) = reg(HK_CYCLE, &self.settings.cycle_hotkey.clone()) {
            self.hotkey_status = e;
        }
        let _ = reg(HK_BRIGHT_UP, "Ctrl+Alt+Up");
        let _ = reg(HK_BRIGHT_DOWN, "Ctrl+Alt+Down");
        self.mic_status.clear();
        if self.settings.mic_mute {
            if let Err(e) = reg(HK_MIC, &self.settings.mic_hotkey.clone()) {
                self.mic_status = e;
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
                        let n = if muted { Notice::new(glyph::MIC_OFF, notice::RED, "Microphone muted") } else { Notice::new(glyph::MIC, notice::GREEN, "Microphone on") };
                        a.show_notice(&n, osd::SHORT_MS);
                    }
                    Err(e) => a.warn(&e),
                }
                a.refresh_tray();
            });
        });
    }

    /// Reads whether the microphone is muted (it may have been muted elsewhere), for the tray icon.
    pub(crate) fn read_mic(&mut self) {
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

    /// Layout fix hotkeys; released while a full-screen game is in front.
    pub(crate) fn register_fix_hotkeys(&mut self) {
        for id in HK_FIX {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        self.fix_status.clear();
        if !self.settings.layout_fix || self.fix_suspended {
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
            self.fix_status = format!("In use by another app (radd?): {}", taken.join(", "));
            paths::log(&format!("layout fix: {}", self.fix_status));
            // Otherwise the shortcut just does nothing and the owner can't tell why.
            if !self.fix_taken_told && self.osd.is_some() {
                self.fix_taken_told = true;
                self.warn(&format!("{} is used by another app (radd?). Close it and LiteTray's layout fix takes over.", taken.join(", ")));
            }
        }
    }

    pub(crate) fn on_foreground_change(&mut self) {
        let full = layout_fix::foreground_is_fullscreen();
        if full != self.fix_suspended {
            self.fix_suspended = full;
            paths::log(&format!("layout fix hotkeys {}", if full { "released (full-screen app)" } else { "back" }));
            self.register_fix_hotkeys();
            // The Pomodoro counts by the second only while its counter can be seen.
            if self.pomodoro.is_running() {
                self.tick_pomodoro();
            }
        } else if !self.fix_status.is_empty() && !full {
            // A shortcut was taken (radd running): claim it once the other app lets go.
            self.register_fix_hotkeys();
        }
    }


    pub(crate) fn set_keep_awake(&mut self, on: bool) {
        paths::log(&format!("keep awake {on}"));
        self.keep_awake = on;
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
        paths::log(&format!("apollo {on}"));
        self.apollo_busy = true;
        self.apollo_on = on;
        self.notice(if on { "Starting Apollo\u{2026}" } else { "Stopping Apollo\u{2026}" });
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
                    (true, true) => "Apollo is on",
                    (false, false) => "Apollo is off",
                    (true, false) => "Apollo didn't start",
                    (false, true) => "Apollo is still running",
                };
                self.notice(text);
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
                        a.notice("Apollo: use the switch in the panel to start and stop it");
                    }
                    Err(e) => {
                        paths::log(&format!("apollo setup: {e}"));
                        a.settings.apollo = false;
                        save_settings(&a.settings);
                        a.warn(&format!("Apollo not set up: {e}"));
                    }
                }
                a.update_flyout();
                a.update_settings_window();
            });
        });
    }

    pub(crate) fn exit(&mut self) {
        let _ = self.audio.send(audio_thread::Cmd::Quit);
        let _ = self.battery_tx.send(batteries::Cmd::Quit);
        let _ = self.sonar_tx.send(sonar::Cmd::Quit);
        let _ = self.obs_tx.send(obs::Cmd::Quit);
        let _ = self.keeper_tx.send(keeper::Cmd::Quit);
        let _ = self.updater_tx.send(updater::Cmd::Quit);
        sys::keep_awake(false);
        self.tray.remove();
        let _ = slint::quit_event_loop();
    }

    pub(crate) fn on_keeper(&mut self, e: keeper::Event) {
        paths::log(&format!("keeper: {e:?}"));
        match e {
            keeper::Event::TtbGaveUp => {
                self.ttb_stuck = true;
                self.warn("TranslucentTB keeps closing. Tray menu: Restart Explorer");
            }
            keeper::Event::WallpaperSaved => self.notice("Wallpaper kept for when Wallpaper Engine is off"),
            // After a crash its helper often stays stuck in Explorer (tested 2026-12-01: the new
            // TranslucentTB ran but the taskbar stayed solid until Explorer restarted).
            keeper::Event::TtbRestarted => {
                self.ttb_stuck = true;
                self.notice("TranslucentTB restarted. Taskbar not clear? Tray menu: Restart Explorer");
            }
        }
    }


    /// Asks GitHub when the last check is 3 days old (or never ran), if checks are on.
    pub(crate) fn maybe_check_updates(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if self.settings.check_updates && litetray_core::update::check_due(now, self.settings.last_update_check) {
            let _ = self.updater_tx.send(updater::Cmd::Check { beta: self.settings.beta_updates });
        }
    }

    pub(crate) fn install_update(&mut self) {
        if let Some(r) = self.update.clone() {
            let _ = self.updater_tx.send(updater::Cmd::Install(r));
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
                self.update_status = format!("LiteTray {} is available (you have {}).", r.version, env!("LT_VERSION"));
                if self.update_told.as_deref() != Some(r.version.as_str()) {
                    self.update_told = Some(r.version.clone());
                    let text = format!("Version {} is ready. Right-click the tray icon and choose Update.", r.version);
                    let n = Notice::new(glyph::UPDATE, notice::BLUE, &format!("LiteTray {} is ready: right-click the tray icon to update", r.version)).detail("Right-click the tray icon to update");
                    self.alert(n, "LiteTray update", &text, || None);
                }
                self.update = Some(r);
                if self.update_now {
                    self.install_update();
                }
            }
            updater::Event::UpToDate => {
                self.update = None;
                self.update_status = format!("You have the latest version ({}).", env!("LT_VERSION"));
            }
            updater::Event::CheckFailed(e) => self.update_status = format!("Couldn't check for updates: {e}"),
            updater::Event::Downloading(v) => {
                self.update_status = format!("Downloading {v}\u{2026}");
                self.show_notice(&Notice::new(glyph::UPDATE, notice::BLUE, &format!("Updating to {v}\u{2026}")), osd::SHORT_MS);
            }
            updater::Event::Restarting(_) => {
                self.exit();
                return;
            }
            updater::Event::InstallFailed(e) => {
                self.update_status = format!("Update failed: {e}");
                self.warn("Update failed");
            }
        }
        self.update_settings_window();
    }


    pub(crate) fn context_menu(&mut self) {        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(m, MF_STRING, MENU_SETTINGS, w!("Settings"));
            let flags = if sys::starts_with_windows() { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(m, flags, MENU_STARTUP, w!("Start with Windows"));
            if self.settings.mic_mute {
                let flags = if self.mic_muted { MF_STRING | MF_CHECKED } else { MF_STRING };
                let label = windows::core::HSTRING::from(format!("Mute microphone\t{}", self.settings.mic_hotkey));
                let _ = AppendMenuW(m, flags, MENU_MIC, &label);
            }
            if self.settings.pomodoro {
                let label = windows::core::HSTRING::from(self.pomodoro_menu_label());
                let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO, &label);
                if self.pomodoro.phase().is_some() {
                    let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO_STOP, w!("Stop Pomodoro"));
                }
                let _ = AppendMenuW(m, MF_STRING, MENU_POMODORO_PANEL, w!("Pomodoro controls"));
            }
            if let Some(r) = &self.update {
                let label = windows::core::HSTRING::from(format!("Update to {}", r.version));
                let _ = AppendMenuW(m, MF_STRING, MENU_UPDATE, &label);
            }
            if self.ttb_stuck {
                let _ = AppendMenuW(m, MF_STRING, MENU_RESTART_EXPLORER, w!("Restart Explorer (clear the taskbar again)"));
            }
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(m, MF_STRING, MENU_EXIT, w!("Exit"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(m);
            match cmd.0 as usize {
                MENU_SETTINGS => self.open_settings(),
                MENU_STARTUP => {
                    let _ = sys::set_start_with_windows(!sys::starts_with_windows());
                }
                MENU_EXIT => self.exit(),
                MENU_UPDATE => self.install_update(),
                MENU_MIC => self.toggle_mic(),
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
