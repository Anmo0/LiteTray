//! Sound Setups: applying and cycling them, audio events, volume levels, Sonar and OBS.

use crate::*;

impl App {
    pub(crate) fn apply(&mut self, i: usize, notify: bool) {
        if in_windows() {
            return self.tell(Act::Apply(i, notify));
        }
        if let Some(s) = self.settings.setups.get(i) {
            // The Voicemeeter setup needs the Voicemeeter app running (owner, 2026-11-30).
            if self.settings.voicemeeter && (s.default_output.name.contains("Voicemeeter") || s.comms_output.name.contains("Voicemeeter")) {
                sys::ensure_voicemeeter();
            }
            let _ = self.audio.send(audio_thread::Cmd::Apply { setup: s.clone(), notify });
        }
    }

    pub(crate) fn cycle(&mut self) {
        let cur = self.current.or_else(|| matching_setup(&self.settings.setups, &self.state()));
        if let Some(i) = next_in_cycle(self.settings.setups.len(), cur) {
            self.apply(i, true);
        } else {
            self.warn(tr("No Sound Setups yet"));
        }
    }

    pub(crate) fn state(&self) -> litetray_core::setup::AudioState {
        litetray_core::setup::AudioState { default_output: self.snap.default_output.clone(), comms_output: self.snap.comms_output.clone() }
    }

    pub(crate) fn on_audio(&mut self, ev: Event) {
        paths::log("on_audio");
        match ev {
            Event::Snapshot(s) => {
                self.snap = s;
                self.order_apps();
                if let Some(i) = matching_setup(&self.settings.setups, &self.state()) {
                    self.current = Some(i);
                }
                if !in_windows() {
                    self.ensure_default_setups();
                }
                self.update_flyout();
                self.update_settings_window();
                self.refresh_tray();
            }
            Event::Applied { name, released, notify, error } => {
                self.released = released;
                self.applied += 1;
                self.current = self.settings.setups.iter().position(|s| s.name == name);
                self.settings.last_setup = Some(name.clone());
                self.settings.pins_released = released;
                save_settings(&self.settings);
                self.status = error.clone().unwrap_or_default();
                if notify {
                    match &error {
                        Some(e) => self.warn(&format!("{name}: {e}")),
                        None => self.sound_notice(&name, Some(tr("Sound setup"))),
                    }
                }
                if error.is_none() {
                    self.sync_obs(&name);
                }
                let _ = self.audio.send(audio_thread::Cmd::Refresh);
            }
            Event::SonarStirred => self.sonar_stirs(),
            Event::PinsUnsupported(msg) => {
                self.status = fill("App Pins can't be saved on this Windows build ({}). Sound Setups still switch outputs.", &[&msg]);
                self.update_flyout();
            }
        }
    }

    /// When there are no setups yet: the Sonar and Voicemeeter setups if those integrations are
    /// on and their devices exist; otherwise one setup per output, so the hotkey switches
    /// between your speakers and headphones out of the box.
    pub(crate) fn ensure_default_setups(&mut self) {
        if !self.settings.setups.is_empty() || self.snap.outputs.is_empty() {
            return;
        }
        self.add_integration_setup(0);
        self.add_integration_setup(1);
        if self.settings.setups.is_empty() {
            let plain: Vec<_> = self.snap.outputs.iter().filter(|d| !is_virtual_output(&d.name)).take(4).cloned().collect();
            if plain.len() >= 2 {
                let short = |n: &str| n.split(" (").next().unwrap_or(n).to_string();
                for d in &plain {
                    // "Headphones (2- Arctis Nova 7)": the short name, or the part in brackets
                    // when another output has the same short name.
                    let mut name = short(&d.name);
                    if plain.iter().filter(|o| short(&o.name) == name).count() > 1 {
                        if let Some(inner) = d.name.split_once(" (").map(|(_, r)| r.trim_end_matches(')')) {
                            name = inner.split_once("- ").filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|(_, r)| r).unwrap_or(inner).to_string();
                        }
                    }
                    let dev = DeviceRef { id: d.id.clone(), name: d.name.clone() };
                    self.settings.setups.push(SoundSetup { name, default_output: dev.clone(), comms_output: dev, pins: PinPolicy::Keep });
                }
            }
        }
        if !self.settings.setups.is_empty() {
            save_settings(&self.settings);
        }
    }

    /// Adds the Sonar (0) or Voicemeeter (1) setup when that integration is on, its devices
    /// exist and no setup by that name is there yet.
    pub(crate) fn add_integration_setup(&mut self, which: usize) {
        let find = |needle: &str| self.snap.outputs.iter().find(|d| d.name.contains(needle)).map(|d| DeviceRef { id: d.id.clone(), name: d.name.clone() });
        let setup = match which {
            0 if self.settings.sonar => match (find("Sonar - Gaming"), find("Sonar - Chat")) {
                (Some(g), Some(c)) => Some(SoundSetup { name: "Sonar".into(), default_output: g, comms_output: c, pins: PinPolicy::Keep }),
                _ => None,
            },
            1 if self.settings.voicemeeter => find("Voicemeeter VAIO").map(|v| SoundSetup { name: "Voicemeeter".into(), default_output: v.clone(), comms_output: v, pins: PinPolicy::Release }),
            _ => None,
        };
        if let Some(s) = setup {
            if !self.settings.setups.iter().any(|x| x.name == s.name) {
                self.settings.setups.push(s);
            }
        }
    }

    pub(crate) fn setup_from_current(&self) -> Option<SoundSetup> {
        let name_of = |id: &str| self.snap.outputs.iter().find(|d| d.id == id).map(|d| d.name.clone()).unwrap_or_default();
        if self.snap.default_output.is_empty() {
            return None;
        }
        let mut n = self.settings.setups.len() + 1;
        while self.settings.setups.iter().any(|s| s.name == fill("Setup {}", &[&n])) {
            n += 1;
        }
        Some(SoundSetup {
            name: fill("Setup {}", &[&n]),
            default_output: DeviceRef { id: self.snap.default_output.clone(), name: name_of(&self.snap.default_output) },
            comms_output: DeviceRef { id: self.snap.comms_output.clone(), name: name_of(&self.snap.comms_output) },
            pins: PinPolicy::Keep,
        })
    }


    /// The master slider moved, in the panel or in Settings. 0 to 1.
    pub(crate) fn master_moved(&mut self, v: f32) {
        if self.master_is_sonar() {
            // Sonar ignores its devices' Windows volume: set Sonar's own master instead.
            if let Some(s) = self.sonar.as_mut() {
                s.master = Some(v);
            }
            self.tell(Act::SonarMaster(v));
        } else {
            self.snap.master = v;
            let _ = self.audio.send(audio_thread::Cmd::SetMaster(v));
        }
        self.update_sliders();
    }

    pub(crate) fn sonar_master(&mut self, v: f32) {
        if let Some(s) = self.sonar.as_mut() {
            s.master = Some(v);
        }
        self.master_dragged_until = Instant::now() + Duration::from_millis(800);
        let _ = self.sonar_tx.send(sonar::Cmd::SetMaster(v));
    }

    pub(crate) fn app_moved(&mut self, pid: i32, v: f32) {
        let mut unmute = false;
        if let Some(s) = self.snap.sessions.iter_mut().find(|s| s.pid == pid as u32) {
            s.volume = v;
            if s.muted && v > 0.0 {
                s.muted = false;
                unmute = true;
            }
        }
        let _ = self.audio.send(audio_thread::Cmd::SetApp(pid as u32, v));
        if unmute {
            let _ = self.audio.send(audio_thread::Cmd::SetAppMute(pid as u32, false));
        }
        self.update_sliders();
    }

    pub(crate) fn app_mute_toggled(&mut self, pid: i32) {
        let Some(s) = self.snap.sessions.iter_mut().find(|s| s.pid == pid as u32) else { return };
        s.muted = !s.muted;
        let muted = s.muted;
        let _ = self.audio.send(audio_thread::Cmd::SetAppMute(pid as u32, muted));
        self.update_sliders();
    }

    /// One slider for all monitors, or each its own.
    pub(crate) fn link_monitors(&mut self, on: bool) {
        if in_windows() {
            return self.tell(Act::Link(on));
        }
        self.settings.brightness_link = on;
        save_settings(&self.settings);
        if on && !self.monitors.is_empty() {
            let base = self.monitors.iter().map(|m| m.level).find(|&l| l >= 0).unwrap_or(50);
            self.set_level(0, base);
        }
        self.update_flyout();
    }

    pub(crate) fn set_level(&mut self, i: usize, level: i32) {
        let level = level.clamp(0, 100);
        if in_windows() {
            self.tell(Act::Level(i, level));
        }
        let targets: Vec<usize> = if self.settings.brightness_link { (0..self.monitors.len()).collect() } else { vec![i] };
        for t in targets {
            let Some(cal) = self.monitors.get(t).map(|m| self.settings.calibration(&m.edid)) else { continue };
            let Some(m) = self.monitors.get_mut(t) else { continue };
            m.level = level;
            if let Some(tx) = &m.tx {
                tx.send(ddc::Cmd::Set(cal.to_monitor(level as u32, m.hw_max)));
            }
        }
    }

    /// Rows are updated in place: replacing a model rebuilds its rows, and a slider being
    /// dragged would be destroyed mid-drag (Link made every drag step do that).
    /// The default output is one of Sonar's virtual devices and Sonar answers: the master
    /// slider then drives Sonar's own master volume.
    pub(crate) fn master_is_sonar(&self) -> bool {
        let default_name = self.snap.outputs.iter().find(|d| d.id == self.snap.default_output).map(|d| d.name.as_str()).unwrap_or("");
        self.settings.sonar && default_name.contains("SteelSeries Sonar") && self.sonar.as_ref().is_some_and(|s| s.master.is_some())
    }

    /// OBS follows the Sound Setup: its scene, and each named audio input on the right device
    /// (owner, 2026-11-30: Voicemeeter = scene "2p", Sonar = scene "Record").
    pub(crate) fn sync_obs(&mut self, setup: &str) {
        if !self.settings.obs_sync {
            return;
        }
        let Some(rule) = self.settings.obs_rule(setup).cloned() else { return };
        let mut audio = Vec::new();
        for (input, device) in &rule.audio {
            match self.snap.outputs.iter().find(|d| d.name.contains(device.as_str())) {
                Some(d) => audio.push((input.clone(), d.id.clone())),
                None => paths::log(&format!("obs: no output matches \"{device}\" for {input}")),
            }
        }
        self.obs_tx.send(obs::Cmd::Apply { scene: rule.scene, audio });
    }

    pub(crate) fn on_obs(&mut self, o: obs::Outcome) {
        paths::log(&format!("obs {o:?}"));
        match o {
            obs::Outcome::Done { scene, fixed } if fixed.is_empty() => self.notice(&format!("OBS \u{2192} {scene}")),
            obs::Outcome::Done { scene, fixed } => self.notice(&fill("OBS → {0} (fixed {1})", &[&scene, &fixed.join(", ")])),
            obs::Outcome::NotRunning => {}
            obs::Outcome::Failed(e) => self.warn(&format!("OBS: {e}")),
        }
    }

    /// Tells the Sonar thread what to keep (nothing when the feature is off or nothing is saved).
    pub(crate) fn sync_sonar_keep(&mut self) {
        if in_windows() {
            return self.tell(Act::SonarKeep);
        }
        let s = &self.settings;
        let keep = (s.sonar && s.sonar_keep && !s.sonar_saved.is_empty()).then(|| s.sonar_saved.clone());
        let _ = self.audio.send(audio_thread::Cmd::WatchSonar(keep.is_some()));
        self.sonar_kept = keep.is_some();
        let _ = self.sonar_tx.send(sonar::Cmd::Keep(keep));
    }

    /// Something Sonar may move on: it is looked at at once.
    pub(crate) fn sonar_stirs(&self) {
        if self.sonar_kept {
            let _ = self.sonar_tx.send(sonar::Cmd::Stir);
        }
    }

    /// Reads Sonar's Device Manager into the save (the reply comes back in `on_sonar`).
    pub(crate) fn save_sonar_arrangement(&mut self) {
        if in_windows() {
            return self.tell(Act::SonarSave);
        }
        self.sonar_save_pending = true;
        let _ = self.sonar_tx.send(sonar::Cmd::Save(self.settings.sonar_saved.clone()));
    }

    pub(crate) fn on_sonar(&mut self, s: Option<sonar::State>) {
        paths::log(&format!("sonar {s:?}"));
        if let Some(st) = s.as_ref() {
            for n in &st.notices {
                self.sound_notice(n, None);
            }
        }
        // The reply to Save: its devices, or Sonar couldn't be read.
        match s.as_ref().map(|st| st.saved.clone()) {
            Some(Some(saved)) if !saved.is_empty() => {
                self.sonar_save_pending = false;
                self.settings.sonar_saved = saved;
                save_settings(&self.settings);
                self.notice(tr("Sonar devices saved"));
                self.sync_sonar_keep();
                self.update_settings_window();
            }
            Some(Some(_)) | None if self.sonar_save_pending => {
                self.sonar_save_pending = false;
                self.warn(tr("Sonar not reachable"));
            }
            _ => {}
        }
        let mut s = if self.settings.sonar { s } else { None };
        // The headset switch moved Sonar's output.
        if let Some(name) = s.as_mut().and_then(|s| s.moved.take()) {
            self.sound_notice(&format!("Sonar \u{2192} {}", litetray_core::sonar::short_name(&name)), Some(tr("Sonar output")));
        }
        // While the master slider is being dragged, keep its value rather than an older reading.
        if Instant::now() < self.master_dragged_until {
            if let (Some(new), Some(old)) = (s.as_mut(), self.sonar.as_ref()) {
                new.master = old.master;
            }
        }
        let had_headset = self.sonar_has_headset();
        self.sonar = s;
        self.update_flyout();
        // The headset switch's part of Settings depends on whether Sonar lists the headset.
        if self.sonar_has_headset() != had_headset {
            self.update_settings_window();
        }
    }

    /// Sends all of Sonar's output channels to one device (the mic stays where it is).
    pub(crate) fn set_sonar_output(&mut self, i: usize) {
        if in_windows() {
            return self.tell(Act::SonarOutput(i));
        }
        let Some(s) = self.sonar.as_mut() else { return };
        let Some(d) = s.outputs.get(i).cloned() else { return };
        s.current = Some(d.id.clone());
        // Sonar plays through this device: make sure Windows doesn't have it muted.
        let _ = self.audio.send(audio_thread::Cmd::Unmute(d.id.clone()));
        let _ = self.sonar_tx.send(sonar::Cmd::Set(d.id));
        self.sound_notice(&format!("Sonar \u{2192} {}", litetray_core::sonar::short_name(&d.name)), Some(tr("Sonar output")));
        self.update_flyout();
    }
}
