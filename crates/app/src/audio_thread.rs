//! The audio thread: owns every Core Audio object on a COM MTA thread (R3).
//! The UI sends commands; results come back through a callback that the UI marshals
//! onto its own thread. Session-created notifications drive Pin Release follow-up
//! (release new apps while released; re-pin pending apps after), so idle cost is zero.
#![allow(non_snake_case)]

use litetray_core::lang::{fill, tr};
use crate::audio::{AppSession, Audio, Device};
use crate::pin_release::PinRelease;
use litetray_core::setup::{plan_switch, Action, AudioState, DefaultRole, SoundSetup};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{implement, Interface, Ref, Result, BOOL, GUID, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

pub enum Cmd {
    /// Read devices, defaults, volumes and sessions.
    Refresh,
    /// Switch to a setup (or, at startup, re-apply it only if the state differs).
    Apply { setup: SoundSetup, notify: bool },
    SetMaster(f32),
    SetApp(u32, f32),
    /// Unmute an output (by id) that sound is being sent to.
    Unmute(String),
    /// From the session notification: a process opened an audio session.
    NewSession(u32),
    /// From Windows: an audio device came, went or was turned on or off.
    DevicesChanged,
    /// Tell when Sonar's own sound starts, stops or moves (`Event::SonarStirred`).
    WatchSonar(bool),
    /// From one of Sonar's own streams.
    SonarStream,
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub outputs: Vec<Device>,
    pub default_output: String,
    pub comms_output: String,
    pub master: f32,
    pub sessions: Vec<AppSession>,
}

pub enum Event {
    Snapshot(Snapshot),
    /// A setup was applied. `released` is whether a Pin Release is now active.
    Applied { name: String, released: bool, notify: bool, error: Option<String> },
    /// Sonar's own sound started, stopped or went to another device, or the devices changed.
    SonarStirred,
    /// AudioPolicyConfig isn't usable on this Windows build (ADR 0002).
    PinsUnsupported(String),
}

#[implement(IAudioSessionNotification)]
struct Watcher(Sender<Cmd>);

impl IAudioSessionNotification_Impl for Watcher_Impl {
    fn OnSessionCreated(&self, s: Ref<IAudioSessionControl>) -> Result<()> {
        if let Some(s) = s.as_ref() {
            if let Ok(c2) = s.cast::<IAudioSessionControl2>() {
                if let Ok(pid) = unsafe { c2.GetProcessId() } {
                    let _ = self.0.send(Cmd::NewSession(pid));
                }
            }
        }
        Ok(())
    }
}

/// Audio devices coming and going.
#[implement(IMMNotificationClient)]
struct Devices(Sender<Cmd>);

impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::DevicesChanged);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// One of Sonar's own streams starting, stopping or ending.
#[implement(IAudioSessionEvents)]
struct Stream(Sender<Cmd>);

impl IAudioSessionEvents_Impl for Stream_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        let _ = self.0.send(Cmd::SonarStream);
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        let _ = self.0.send(Cmd::SonarStream);
        Ok(())
    }
}

/// What Windows tells the thread about: new sessions on every output that is on, and, while Sonar's
/// devices are kept, Sonar's own streams. Everything is let go of when it is dropped.
struct Watching {
    tx: Sender<Cmd>,
    new_sessions: IAudioSessionNotification,
    devices: Option<(IMMDeviceEnumerator, IMMNotificationClient)>,
    managers: Vec<IAudioSessionManager2>,
    streams: Vec<(IAudioSessionControl, IAudioSessionEvents)>,
    sonar: bool,
}

impl Watching {
    fn new(audio: &Audio, tx: Sender<Cmd>) -> Self {
        let client: IMMNotificationClient = Devices(tx.clone()).into();
        let devices = unsafe { audio.enumerator().RegisterEndpointNotificationCallback(&client) }.is_ok().then(|| (audio.enumerator().clone(), client));
        let mut w = Self { new_sessions: Watcher(tx.clone()).into(), tx, devices, managers: Vec::new(), streams: Vec::new(), sonar: false };
        w.outputs(audio);
        w
    }

    /// The outputs that are on now.
    fn outputs(&mut self, audio: &Audio) {
        self.drop_outputs();
        unsafe {
            let Ok(all) = audio.enumerator().EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return };
            for i in 0..all.GetCount().unwrap_or(0) {
                let Ok(d) = all.Item(i) else { continue };
                let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                // Notifications are only delivered after the list has been enumerated once.
                if let Ok(e) = m.GetSessionEnumerator() {
                    let _ = e.GetCount();
                }
                if m.RegisterSessionNotification(&self.new_sessions).is_ok() {
                    self.managers.push(m);
                }
            }
        }
        self.find_streams();
    }

    /// Sonar's own streams on those outputs. Its mic side has none here; GG's window coming to the
    /// front and devices coming and going announce that one.
    fn find_streams(&mut self) {
        self.drop_streams();
        if !self.sonar {
            return;
        }
        for m in &self.managers {
            unsafe {
                let Ok(all) = m.GetSessionEnumerator() else { continue };
                for i in 0..all.GetCount().unwrap_or(0) {
                    let Ok(s) = all.GetSession(i) else { continue };
                    let pid = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0);
                    if is_sonar(pid) {
                        let events: IAudioSessionEvents = Stream(self.tx.clone()).into();
                        if s.RegisterAudioSessionNotification(&events).is_ok() {
                            self.streams.push((s, events));
                        }
                    }
                }
            }
        }
    }

    fn drop_streams(&mut self) {
        for (s, e) in self.streams.drain(..) {
            let _ = unsafe { s.UnregisterAudioSessionNotification(&e) };
        }
    }

    fn drop_outputs(&mut self) {
        self.drop_streams();
        for m in self.managers.drain(..) {
            let _ = unsafe { m.UnregisterSessionNotification(&self.new_sessions) };
        }
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.drop_outputs();
        if let Some((all, client)) = self.devices.take() {
            let _ = unsafe { all.UnregisterEndpointNotificationCallback(&client) };
        }
    }
}

/// A process of SteelSeries' (Sonar's engine).
fn is_sonar(pid: u32) -> bool {
    pid != 0 && crate::audio::process_name(pid).is_some_and(|n| n.to_ascii_lowercase().starts_with("steelseries"))
}

/// Starts the thread. `released` is the saved Pin Release flag; `emit` gets every event. `only_look`:
/// it reads and sets volumes when told to and leaves App Pins alone (beside the windows).
pub fn spawn(released: bool, only_look: bool, emit: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let tx2 = tx.clone();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || run(rx, (!only_look).then_some(tx2), released, emit))
        .expect("audio thread");
    tx
}

fn run(rx: Receiver<Cmd>, tx: Option<Sender<Cmd>>, mut released: bool, emit: impl Fn(Event)) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let Ok(audio) = Audio::new() else { return };
    let mut pins = match tx.as_ref().map(|_| PinRelease::new()) {
        Some(Ok(p)) => Some(p),
        Some(Err(e)) => {
            emit(Event::PinsUnsupported(e.message()));
            None
        }
        None => None,
    };

    let mut watching = tx.map(|tx| Watching::new(&audio, tx));

    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Refresh => {
                let snap = Snapshot {
                    outputs: audio.outputs().unwrap_or_default(),
                    default_output: audio.default_output(eConsole).unwrap_or_default(),
                    comms_output: audio.default_output(eCommunications).unwrap_or_default(),
                    master: audio.master().map(|m| m.0).unwrap_or(0.0),
                    sessions: audio.sessions().unwrap_or_default(),
                };
                emit(Event::Snapshot(snap));
            }
            Cmd::Apply { setup, notify } => {
                let state = AudioState {
                    default_output: audio.default_output(eConsole).unwrap_or_default(),
                    comms_output: audio.default_output(eCommunications).unwrap_or_default(),
                };
                let outputs = audio.outputs().unwrap_or_default();
                let mut error = None;
                for action in plan_switch(&setup, &state, released) {
                    let r: std::result::Result<(), String> = match &action {
                        Action::ReleasePins => match pins.as_mut() {
                            Some(p) => p.release_all().map(|_| ()).map_err(|e| fill("Couldn't save App Pins: {}", &[&e])),
                            None => Err(tr("App Pins can't be changed on this Windows build.").into()),
                        },
                        Action::SetDefault { role, device_id } => {
                            if !outputs.iter().any(|d| &d.id == device_id) {
                                Err(fill("Output not found: {}", &[if *role == DefaultRole::Output { &setup.default_output.name } else { &setup.comms_output.name }]))
                            } else {
                                let roles: &[ERole] = match role {
                                    DefaultRole::Output => &[eConsole, eMultimedia],
                                    DefaultRole::Communications => &[eCommunications],
                                };
                                let r = audio.set_default_output(device_id, roles).map_err(|e| e.message());
                                // Switching to a device means wanting to hear it.
                                let _ = audio.unmute(device_id);
                                r
                            }
                        }
                        Action::RestorePins => match pins.as_mut() {
                            Some(p) => p.restore_all().map(|_| ()).map_err(|e| fill("Couldn't restore App Pins: {}", &[&e])),
                            None => Ok(()),
                        },
                    };
                    match (r, &action) {
                        (Ok(()), Action::ReleasePins) => released = true,
                        (Ok(()), Action::RestorePins) => released = false,
                        (Ok(()), _) => {}
                        // A failed save must stop the switch: never release unsaved pins.
                        (Err(e), Action::ReleasePins) => {
                            error = Some(e);
                            break;
                        }
                        (Err(e), _) => error = error.or(Some(e)),
                    }
                }
                emit(Event::Applied { name: setup.name.clone(), released, notify, error });
            }
            Cmd::SetMaster(v) => {
                let _ = audio.set_master(v);
            }
            Cmd::Unmute(id) => {
                let _ = audio.unmute(&id);
            }
            Cmd::SetApp(pid, v) => {
                let _ = audio.set_app_volume(pid, v);
            }
            Cmd::NewSession(pid) => {
                if let Some(p) = pins.as_mut() {
                    let _ = if released { p.release_pid(pid) } else { p.restore_pid(pid) };
                }
                if let Some(w) = watching.as_mut().filter(|w| w.sonar && is_sonar(pid)) {
                    w.find_streams();
                    emit(Event::SonarStirred);
                }
            }
            Cmd::DevicesChanged => {
                if let Some(w) = watching.as_mut() {
                    w.outputs(&audio);
                    if w.sonar {
                        emit(Event::SonarStirred);
                    }
                }
            }
            Cmd::WatchSonar(on) => {
                if let Some(w) = watching.as_mut().filter(|w| w.sonar != on) {
                    w.sonar = on;
                    w.find_streams();
                }
            }
            Cmd::SonarStream => emit(Event::SonarStirred),
            Cmd::Quit => break,
        }
    }
}
