//! Talks to SteelSeries Sonar's local web API on its own thread (WinHTTP, built into Windows):
//! lists Sonar's real outputs and switches all its output channels (game, chat, media, aux) to
//! one of them. The mic channel is never touched. Sonar's address changes every launch, so it
//! is found through GG: `coreProps.json` gives GG's local HTTPS address (self-signed, localhost
//! only), whose `/subApps` reply names Sonar's HTTP address.

use litetray_core::headset_switch::{self, Switch};
use litetray_core::sonar::{self, Device, OUTPUT_CHANNELS};
use std::sync::mpsc::{channel, Sender};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

pub enum Cmd {
    Refresh,
    /// Send every output channel to this device id.
    Set(String),
    /// Sonar's own master volume, 0.0-1.0 (the Windows volume of its devices does nothing).
    SetMaster(f32),
    /// The headset switch: this headset (its name) turned on (true) or off. Moves Sonar's output
    /// to the headset, and back to where it was (`headset_switch::sonar_target`).
    Headset(bool, String),
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub outputs: Vec<Device>,
    pub current: Option<String>,
    /// Sonar's master volume, 0.0-1.0.
    pub master: Option<f32>,
    /// The output the headset switch just moved Sonar to (its name), for the notice.
    pub moved: Option<String>,
}

/// Starts the worker. `on` gets the state after every refresh or switch; None = Sonar not reachable.
pub fn spawn(on: impl Fn(Option<State>) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("sonar".into())
        .spawn(move || {
            let mut addr: Option<(String, u16)> = None;
            // The output Sonar played through before the headset turned on (its id).
            let mut before: Option<String> = None;
            while let Ok(cmd) = rx.recv() {
                // Coalesce: only the newest switch matters; a refresh rides along.
                let mut set = None;
                let mut master = None;
                let mut headset = None;
                let mut quit = false;
                for c in std::iter::once(cmd).chain(rx.try_iter()) {
                    match c {
                        Cmd::Set(id) => {
                            set = Some(id);
                            headset = None;
                        }
                        Cmd::SetMaster(v) => master = Some(v),
                        Cmd::Headset(on, device) => {
                            headset = Some((on, device));
                            set = None;
                        }
                        Cmd::Refresh => {}
                        Cmd::Quit => quit = true,
                    }
                }
                if quit {
                    break;
                }
                let mut state = None;
                let mut moved = None;
                for attempt in 0..2 {
                    if addr.is_none() || attempt == 1 {
                        addr = discover();
                    }
                    let Some((host, port)) = addr.clone() else { break };
                    // The headset switch decides from Sonar's outputs as they are now.
                    if let Some((on, device)) = &headset {
                        let Some(now) = read_state(&host, port) else { continue };
                        let names: Vec<&str> = now.outputs.iter().map(|d| d.name.as_str()).collect();
                        let index = |id: &Option<String>| id.as_ref().and_then(|id| now.outputs.iter().position(|d| &d.id == id));
                        let sw = if *on { Switch::On } else { Switch::Off };
                        let target = headset_switch::sonar_target(sw, device, &names, index(&now.current), index(&before));
                        crate::paths::log(&format!("sonar headset {sw:?} {device}: {:?} -> {:?}", now.current, target.map(|t| &now.outputs[t].name)));
                        if let Some(t) = target {
                            set = Some(now.outputs[t].id.clone());
                            moved = Some(now.outputs[t].name.clone());
                        }
                        before = if *on && target.is_some() { now.current.clone() } else { None };
                        headset = None;
                    }
                    if let Some(id) = &set {
                        for ch in OUTPUT_CHANNELS {
                            let _ = request(false, &host, port, "PUT", &sonar::redirect_path(ch, id));
                        }
                    }
                    if let Some(v) = master {
                        let _ = request(false, &host, port, "PUT", &sonar::master_volume_path(v));
                    }
                    if let Some(s) = read_state(&host, port) {
                        state = Some(s);
                        break;
                    }
                }
                if let Some(s) = state.as_mut() {
                    s.moved = moved;
                }
                on(state);
            }
        })
        .expect("sonar thread");
    tx
}

fn read_state(host: &str, port: u16) -> Option<State> {
    let (code, devices) = request(false, host, port, "GET", "/audioDevices?onlyConnected=true")?;
    if code != 200 {
        return None;
    }
    let (code, redirections) = request(false, host, port, "GET", "/classicRedirections")?;
    if code != 200 {
        return None;
    }
    let r = sonar::parse_redirections(&redirections);
    let master = request(false, host, port, "GET", "/volumeSettings/classic").filter(|(c, _)| *c == 200).and_then(|(_, b)| sonar::parse_master_volume(&b));
    Some(State { outputs: sonar::parse_outputs(&devices), current: sonar::current_output(&r).map(str::to_string), master, moved: None })
}

/// Sonar's (host, port), via GG.
fn discover() -> Option<(String, u16)> {
    let props = std::fs::read_to_string(r"C:\ProgramData\SteelSeries\GG\coreProps.json").ok()?;
    let key = "\"ggEncryptedAddress\":";
    let i = props.find(key)? + key.len();
    let gg: String = props[i..].trim_start().trim_start_matches('"').chars().take_while(|c| *c != '"').collect();
    let (host, port) = split_host(&gg)?;
    let (code, body) = request(true, &host, port, "GET", "/subApps")?;
    if code != 200 {
        return None;
    }
    let url = sonar::sonar_address(&body)?;
    split_host(url.trim_start_matches("http://").trim_end_matches('/'))
}

fn split_host(s: &str) -> Option<(String, u16)> {
    let (h, p) = s.rsplit_once(':')?;
    Some((h.to_string(), p.parse().ok()?))
}

/// One HTTP request to a localhost service: (status, body). `https` skips certificate checks,
/// used only for GG's own self-signed localhost endpoint.
fn request(https: bool, host: &str, port: u16, verb: &str, path: &str) -> Option<(u32, String)> {
    unsafe {
        let session = WinHttpOpen(w!("LiteTray"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 2000, 2000, 3000, 3000);
        let out = (|| {
            let conn = WinHttpConnect(session, &HSTRING::from(host), port, 0);
            if conn.is_null() {
                return None;
            }
            let flags = if https { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let req = WinHttpOpenRequest(conn, &HSTRING::from(verb), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags);
            let result = (|| {
                if req.is_null() {
                    return None;
                }
                if https {
                    let ignore: u32 = 0x100 | 0x200 | 0x1000 | 0x2000; // unknown CA, wrong usage, CN, date
                    let _ = WinHttpSetOption(Some(req), WINHTTP_OPTION_SECURITY_FLAGS, Some(&ignore.to_le_bytes()));
                }
                WinHttpSendRequest(req, None, None, 0, 0, 0).ok()?;
                WinHttpReceiveResponse(req, std::ptr::null_mut()).ok()?;
                let mut code: u32 = 0;
                let mut size = 4u32;
                WinHttpQueryHeaders(req, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut size, std::ptr::null_mut()).ok()?;
                let mut body = Vec::new();
                let mut buf = [0u8; 8192];
                loop {
                    let mut n = 0u32;
                    if WinHttpReadData(req, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).is_err() || n == 0 {
                        break;
                    }
                    body.extend_from_slice(&buf[..n as usize]);
                }
                Some((code, String::from_utf8_lossy(&body).into_owned()))
            })();
            if !req.is_null() {
                let _ = WinHttpCloseHandle(req);
            }
            let _ = WinHttpCloseHandle(conn);
            result
        })();
        let _ = WinHttpCloseHandle(session);
        out
    }
}
