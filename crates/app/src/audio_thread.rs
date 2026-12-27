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
use windows::core::{implement, Interface, Ref, Result};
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

    // Watch new sessions on every active output. Keep the managers alive.
    let watcher: Option<IAudioSessionNotification> = tx.map(|tx| Watcher(tx).into());
    let mut managers: Vec<IAudioSessionManager2> = Vec::new();
    if let Some(watcher) = &watcher {
        unsafe {
        if let Ok(col) = audio.enumerator().EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
            for i in 0..col.GetCount().unwrap_or(0) {
                let Ok(d) = col.Item(i) else { continue };
                let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                // Notifications are only delivered after the list has been enumerated once.
                if let Ok(e) = m.GetSessionEnumerator() {
                    let _ = e.GetCount();
                }
                if m.RegisterSessionNotification(watcher).is_ok() {
                    managers.push(m);
                }
            }
        }
        }
    }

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
            }
            Cmd::Quit => break,
        }
    }
    for m in &managers {
        unsafe {
            let _ = m.UnregisterSessionNotification(watcher.as_ref());
        }
    }
}
