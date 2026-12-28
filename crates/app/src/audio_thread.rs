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
    /// Read devices, defaults, volumes and sessions (for the UI windows).
    Refresh,
    /// Read devices, defaults and master only — skips session enumeration (for the resident).
    RefreshOutputs,
    /// Switch to a setup (or, at startup, re-apply it only if the state differs).
    Apply { setup: SoundSetup, notify: bool },
    SetMaster(f32),
    SetMasterMute(bool),
    ToggleMasterMute { notify: bool },
    SetApp(u32, f32),
    SetAppMute(u32, bool),
    /// Unmute an output (by id) that sound is being sent to.
    Unmute(String),
    /// From the session notification: a process opened an audio session.
    NewSession(u32),
    /// From Windows: an audio device came, went or was turned on or off.
    DevicesChanged,
    /// From Windows: default render output changed externally.
    DefaultDeviceChanged,
    /// Tell when Sonar's own sound starts, stops or moves (`Event::SonarStirred`).
    WatchSonar(bool),
    /// From one of Sonar's own streams.
    SonarStream,
    /// A process started to record from a microphone.
    NewRecording(u32),
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub outputs: Vec<Device>,
    pub default_output: String,
    pub comms_output: String,
    pub master: f32,
    pub master_muted: bool,
    pub sessions: Vec<AppSession>,
}

pub enum Event {
    Snapshot(Snapshot),
    /// A setup was applied. `released` is whether a Pin Release is now active.
    Applied { name: String, released: bool, notify: bool, error: Option<String> },
    /// Default render output mute was toggled.
    MasterMuted { muted: bool, volume: f32, notify: bool },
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

/// The same on the microphones: only Sonar's own recording matters there (its mic moved).
#[implement(IAudioSessionNotification)]
struct Recorders(Sender<Cmd>);

impl IAudioSessionNotification_Impl for Recorders_Impl {
    fn OnSessionCreated(&self, s: Ref<IAudioSessionControl>) -> Result<()> {
        if let Some(pid) = s.as_ref().and_then(|s| s.cast::<IAudioSessionControl2>().ok()).and_then(|c| unsafe { c.GetProcessId() }.ok()) {
            let _ = self.0.send(Cmd::NewRecording(pid));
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
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender {
            let _ = self.0.send(Cmd::DefaultDeviceChanged);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Lightweight endpoint-change callback for `--windows` (`only_look = true`): invalidates cached
/// master/session handles without instantiating `PinRelease` or session-created hooks.
struct EndpointWatch(Option<(IMMDeviceEnumerator, IMMNotificationClient)>);

impl EndpointWatch {
    fn new(audio: &Audio, tx: Sender<Cmd>) -> Self {
        let client: IMMNotificationClient = Devices(tx).into();
        let reg = unsafe { audio.enumerator().RegisterEndpointNotificationCallback(&client) }.is_ok().then(|| (audio.enumerator().clone(), client));
        Self(reg)
    }
}

impl Drop for EndpointWatch {
    fn drop(&mut self) {
        if let Some((all, client)) = self.0.take() {
            let _ = unsafe { all.UnregisterEndpointNotificationCallback(&client) };
        }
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
    /// The microphones that are on, while Sonar is watched.
    mics: Vec<IAudioSessionManager2>,
    recorders: IAudioSessionNotification,
    streams: Vec<(IAudioSessionControl, IAudioSessionEvents)>,
    sonar: bool,
}

impl Watching {
    fn new(audio: &Audio, tx: Sender<Cmd>) -> Self {
        let client: IMMNotificationClient = Devices(tx.clone()).into();
        let devices = unsafe { audio.enumerator().RegisterEndpointNotificationCallback(&client) }.is_ok().then(|| (audio.enumerator().clone(), client));
        let mut w = Self { new_sessions: Watcher(tx.clone()).into(), recorders: Recorders(tx.clone()).into(), tx, devices, managers: Vec::new(), mics: Vec::new(), streams: Vec::new(), sonar: false };
        w.outputs(audio);
        w
    }

    /// The outputs (and microphones) that are on now.
    fn outputs(&mut self, audio: &Audio) {
        self.drop_outputs();
        self.managers = managers(audio, eRender, &self.new_sessions);
        self.find_streams(audio);
    }

    /// Sonar's own streams on those outputs, and on the microphones.
    fn find_streams(&mut self, audio: &Audio) {
        self.drop_streams();
        if !self.sonar {
            return self.drop_mics();
        }
        if self.mics.is_empty() {
            self.mics = managers(audio, eCapture, &self.recorders);
        }
        for m in self.managers.iter().chain(&self.mics) {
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

    fn drop_mics(&mut self) {
        for m in self.mics.drain(..) {
            let _ = unsafe { m.UnregisterSessionNotification(&self.recorders) };
        }
    }

    fn drop_streams(&mut self) {
        for (s, e) in self.streams.drain(..) {
            let _ = unsafe { s.UnregisterAudioSessionNotification(&e) };
        }
    }

    fn drop_outputs(&mut self) {
        self.drop_streams();
        self.drop_mics();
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

/// The devices of this kind that are on, each telling `who` of new sessions.
fn managers(audio: &Audio, flow: EDataFlow, who: &IAudioSessionNotification) -> Vec<IAudioSessionManager2> {
    let mut out = Vec::new();
    unsafe {
        let Ok(all) = audio.enumerator().EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return out };
        for i in 0..all.GetCount().unwrap_or(0) {
            let Ok(d) = all.Item(i) else { continue };
            let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            // Notifications are only delivered after the list has been enumerated once.
            if let Ok(e) = m.GetSessionEnumerator() {
                let _ = e.GetCount();
            }
            if m.RegisterSessionNotification(who).is_ok() {
                out.push(m);
            }
        }
    }
    out
}

/// A process of SteelSeries' (Sonar's engine).
fn is_sonar(pid: u32) -> bool {
    // The list of every process only for one that won't say its name itself.
    pid != 0 && crate::audio::exe_path(pid).or_else(|| crate::audio::process_name(pid)).is_some_and(|n| crate::sonar::of_steelseries(&n))
}

/// Starts the thread. `released` is the saved Pin Release flag; `emit` gets every event. `only_look`:
/// it reads and sets volumes when told to and leaves App Pins alone (beside the windows).
pub fn spawn(released: bool, only_look: bool, emit: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let tx2 = tx.clone();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || run(rx, tx2, released, only_look, emit))
        .expect("audio thread");
    tx
}

fn read_snapshot(audio: &mut Audio, with_sessions: bool) -> Snapshot {
    let (master, master_muted) = audio.master().unwrap_or((0.0, false));
    Snapshot {
        outputs: audio.outputs().unwrap_or_default(),
        default_output: audio.default_output(eConsole).unwrap_or_default(),
        comms_output: audio.default_output(eCommunications).unwrap_or_default(),
        master,
        master_muted,
        sessions: if with_sessions { audio.sessions().unwrap_or_default() } else { Vec::new() },
    }
}

/// Coalesces consecutive queued `SetMaster` / `SetApp(pid, _)` slider drags (latest value per
/// target wins) while strictly preserving ordering across mute/apply/refresh/device/quit barriers.
fn coalesce_batch(first: Cmd, rx: &Receiver<Cmd>) -> Vec<Cmd> {
    let mut batch = Vec::new();
    let mut pending_master: Option<f32> = None;
    let mut pending_apps: Vec<(u32, f32)> = Vec::new();
    let flush = |out: &mut Vec<Cmd>, master: &mut Option<f32>, apps: &mut Vec<(u32, f32)>| {
        if let Some(v) = master.take() {
            out.push(Cmd::SetMaster(v));
        }
        for (pid, v) in apps.drain(..) {
            out.push(Cmd::SetApp(pid, v));
        }
    };
    let mut saw_default_change = false;
    let mut saw_devices_change = false;
    for cmd in std::iter::once(first).chain(rx.try_iter()) {
        match cmd {
            Cmd::SetMaster(v) => pending_master = Some(v),
            Cmd::SetApp(pid, v) => {
                if let Some(slot) = pending_apps.iter_mut().find(|(p, _)| *p == pid) {
                    slot.1 = v;
                } else {
                    pending_apps.push((pid, v));
                }
            }
            Cmd::DefaultDeviceChanged => {
                saw_default_change = true;
            }
            Cmd::DevicesChanged => {
                saw_devices_change = true;
            }
            other => {
                flush(&mut batch, &mut pending_master, &mut pending_apps);
                if saw_devices_change {
                    saw_devices_change = false;
                    batch.push(Cmd::DevicesChanged);
                }
                if saw_default_change {
                    saw_default_change = false;
                    batch.push(Cmd::DefaultDeviceChanged);
                }
                batch.push(other);
            }
        }
    }
    flush(&mut batch, &mut pending_master, &mut pending_apps);
    if saw_devices_change {
        batch.push(Cmd::DevicesChanged);
    }
    if saw_default_change {
        batch.push(Cmd::DefaultDeviceChanged);
    }
    batch
}

fn run(rx: Receiver<Cmd>, tx: Sender<Cmd>, mut released: bool, only_look: bool, emit: impl Fn(Event)) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let Ok(mut audio) = Audio::new() else { return };
    let mut pins = if only_look {
        None
    } else {
        match PinRelease::new() {
            Ok(p) => Some(p),
            Err(e) => {
                emit(Event::PinsUnsupported(e.message()));
                None
            }
        }
    };

    // Only the resident process creates `Watching` (Pin Release + Sonar stream notifications).
    // `--windows` (`only_look`) registers only a lightweight `IMMNotificationClient` so cached
    // endpoints/sessions invalidate immediately on external default-device or device-state changes.
    let mut watching = (!only_look).then(|| Watching::new(&audio, tx.clone()));
    let _endpoint_watch = only_look.then(|| EndpointWatch::new(&audio, tx));

    while let Ok(first) = rx.recv() {
        for cmd in coalesce_batch(first, &rx) {
            match cmd {
                Cmd::Refresh => {
                    audio.invalidate_cache();
                    emit(Event::Snapshot(read_snapshot(&mut audio, true)));
                }
                Cmd::RefreshOutputs => {
                    audio.invalidate_cache();
                    emit(Event::Snapshot(read_snapshot(&mut audio, false)));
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
                    audio.invalidate_cache();
                    emit(Event::Applied { name: setup.name.clone(), released, notify, error });
                }
                Cmd::SetMaster(v) => {
                    let _ = audio.set_master(v);
                }
                Cmd::SetMasterMute(muted) => {
                    let _ = audio.set_master_mute(muted);
                }
                Cmd::ToggleMasterMute { notify } => {
                    if let Ok((volume, muted)) = audio.toggle_master_mute() {
                        emit(Event::MasterMuted { muted, volume, notify });
                    }
                }
                Cmd::Unmute(id) => {
                    let _ = audio.unmute(&id);
                }
                Cmd::SetApp(pid, v) => {
                    let _ = audio.set_app_volume(pid, v);
                }
                Cmd::SetAppMute(pid, muted) => {
                    let _ = audio.set_app_mute(pid, muted);
                }
                Cmd::NewSession(pid) => {
                    audio.invalidate_sessions();
                    if let Some(p) = pins.as_mut() {
                        let _ = if released { p.release_pid(pid) } else { p.restore_pid(pid) };
                    }
                    if let Some(w) = watching.as_mut().filter(|w| w.sonar && is_sonar(pid)) {
                        w.find_streams(&audio);
                        emit(Event::SonarStirred);
                    }
                }
                Cmd::NewRecording(pid) => {
                    if let Some(w) = watching.as_mut().filter(|w| w.sonar && is_sonar(pid)) {
                        w.find_streams(&audio);
                        emit(Event::SonarStirred);
                    }
                }
                Cmd::DevicesChanged => {
                    audio.invalidate_cache();
                    if let Some(w) = watching.as_mut() {
                        w.outputs(&audio);
                        if w.sonar {
                            emit(Event::SonarStirred);
                        }
                    }
                }
                Cmd::DefaultDeviceChanged => {
                    audio.invalidate_cache();
                    emit(Event::Snapshot(read_snapshot(&mut audio, only_look)));
                }
                Cmd::WatchSonar(on) => {
                    if let Some(w) = watching.as_mut().filter(|w| w.sonar != on) {
                        w.sonar = on;
                        w.find_streams(&audio);
                    }
                }
                Cmd::SonarStream => emit(Event::SonarStirred),
                Cmd::Quit => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_drags_coalesce_while_preserving_barriers() {
        let (tx, rx) = channel();
        tx.send(Cmd::SetMaster(0.2)).unwrap();
        tx.send(Cmd::SetMaster(0.5)).unwrap();
        tx.send(Cmd::SetApp(10, 0.3)).unwrap();
        tx.send(Cmd::SetApp(20, 0.8)).unwrap();
        tx.send(Cmd::SetApp(10, 0.6)).unwrap();
        tx.send(Cmd::SetAppMute(10, true)).unwrap();
        tx.send(Cmd::SetApp(10, 0.7)).unwrap();
        tx.send(Cmd::DefaultDeviceChanged).unwrap();
        tx.send(Cmd::DefaultDeviceChanged).unwrap();
        let first = rx.recv().unwrap();
        let out = coalesce_batch(first, &rx);
        assert_eq!(out.len(), 6);
        assert!(matches!(out[0], Cmd::SetMaster(v) if (v - 0.5).abs() < 1e-6));
        assert!(matches!(out[1], Cmd::SetApp(10, v) if (v - 0.6).abs() < 1e-6));
        assert!(matches!(out[2], Cmd::SetApp(20, v) if (v - 0.8).abs() < 1e-6));
        assert!(matches!(out[3], Cmd::SetAppMute(10, true)));
        assert!(matches!(out[4], Cmd::SetApp(10, v) if (v - 0.7).abs() < 1e-6));
        assert!(matches!(out[5], Cmd::DefaultDeviceChanged));
    }
}
