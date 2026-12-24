//! OBS Studio through its built-in WebSocket server (obs-websocket v5), on its own thread.
//! When a Sound Setup is applied, OBS switches to that setup's scene, and each audio input the
//! rule names is checked and, if it captures the wrong device, pointed at the right one.
//!
//! The port and password come from OBS's own `obs-websocket/config.json` at connect time; the
//! password is used only for the login handshake and never stored or logged.

use litetray_core::lang::tr;
use serde_json::{json, Value};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use tungstenite::{Message, WebSocket};

pub enum Cmd {
    /// Switch to `scene`; each (input name, device id) is made to capture that device.
    Apply { scene: String, audio: Vec<(String, String)> },
    Quit,
}

#[derive(Debug)]
pub enum Outcome {
    /// Scene set; `fixed` lists inputs whose device had to be corrected.
    Done { scene: String, fixed: Vec<String> },
    /// OBS isn't running: nothing to do.
    NotRunning,
    Failed(String),
}

pub fn spawn(on: impl Fn(Outcome) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("obs".into())
        .spawn(move || {
            while let Ok(cmd) = rx.recv() {
                // Only the latest switch matters.
                let mut last = Some(cmd);
                for c in rx.try_iter() {
                    last = Some(c);
                }
                match last {
                    Some(Cmd::Apply { scene, audio }) => on(apply(&scene, &audio)),
                    _ => break,
                }
            }
        })
        .expect("obs thread");
    tx
}

fn obs_running() -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
            if n.eq_ignore_ascii_case("obs64.exe") {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
        found
    }
}

/// (enabled, port, auth required, password) from OBS's WebSocket config.
fn config() -> Option<(bool, u16, bool, String)> {
    let path = std::path::Path::new(&std::env::var("APPDATA").ok()?).join(r"obs-studio\plugin_config\obs-websocket\config.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Some((
        v["server_enabled"].as_bool().unwrap_or(false),
        v["server_port"].as_u64().unwrap_or(4455) as u16,
        v["auth_required"].as_bool().unwrap_or(true),
        v["server_password"].as_str().unwrap_or("").to_string(),
    ))
}

/// obs-websocket v5 login: base64(sha256(base64(sha256(password + salt)) + challenge)).
fn auth_string(password: &str, salt: &str, challenge: &str) -> String {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let b64 = base64::engine::general_purpose::STANDARD;
    let secret = b64.encode(Sha256::digest(format!("{password}{salt}").as_bytes()));
    b64.encode(Sha256::digest(format!("{secret}{challenge}").as_bytes()))
}

struct Conn {
    ws: WebSocket<TcpStream>,
    next: u32,
}

impl Conn {
    fn read_json(&mut self) -> Result<Value, String> {
        loop {
            match self.ws.read().map_err(|e| format!("read: {e}"))? {
                Message::Text(t) => return serde_json::from_str(&t).map_err(|e| format!("json: {e}")),
                Message::Ping(_) | Message::Pong(_) => continue,
                Message::Close(_) => return Err(tr("OBS closed the connection").into()),
                _ => continue,
            }
        }
    }

    /// Sends a request and waits for its response; Err if OBS reports a failure.
    fn request(&mut self, kind: &str, data: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next.to_string();
        let msg = json!({ "op": 6, "d": { "requestType": kind, "requestId": id, "requestData": data } });
        self.ws.send(Message::Text(msg.to_string())).map_err(|e| format!("send: {e}"))?;
        loop {
            let v = self.read_json()?;
            if v["op"] == 7 && v["d"]["requestId"] == id.as_str() {
                let status = &v["d"]["requestStatus"];
                if status["result"].as_bool() == Some(true) {
                    return Ok(v["d"]["responseData"].clone());
                }
                return Err(format!("{kind}: {}", status["comment"].as_str().unwrap_or("failed")));
            }
        }
    }
}

fn connect() -> Result<Conn, String> {
    let (enabled, port, auth, password) = config().ok_or(tr("OBS WebSocket settings not found"))?;
    if !enabled {
        return Err(tr("OBS WebSocket server is off (OBS: Tools > WebSocket Server Settings)").into());
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("connect: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));
    let (ws, _) = tungstenite::client::client(format!("ws://127.0.0.1:{port}"), stream).map_err(|e| format!("handshake: {e}"))?;
    let mut c = Conn { ws, next: 0 };
    let hello = c.read_json()?;
    let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
    if let Some(a) = hello["d"]["authentication"].as_object() {
        if !auth || password.is_empty() {
            return Err(tr("OBS asks for a password but none is set in its config").into());
        }
        let (salt, challenge) = (a["salt"].as_str().unwrap_or(""), a["challenge"].as_str().unwrap_or(""));
        identify["authentication"] = json!(auth_string(&password, salt, challenge));
    }
    c.ws.send(Message::Text(json!({ "op": 1, "d": identify }).to_string())).map_err(|e| format!("send: {e}"))?;
    let ok = c.read_json()?;
    if ok["op"] != 2 {
        return Err(tr("OBS refused the login").into());
    }
    Ok(c)
}

/// Switches scene and corrects input devices now, on the calling thread (the worker and probes).
pub fn apply(scene: &str, audio: &[(String, String)]) -> Outcome {
    if !obs_running() {
        return Outcome::NotRunning;
    }
    let mut c = match connect() {
        Ok(c) => c,
        Err(e) => return Outcome::Failed(e),
    };
    let mut fixed = Vec::new();
    for (input, device) in audio {
        let cur = match c.request("GetInputSettings", json!({ "inputName": input })) {
            Ok(v) => v["inputSettings"]["device_id"].as_str().unwrap_or("").to_string(),
            Err(e) => return Outcome::Failed(e),
        };
        if &cur != device {
            if let Err(e) = c.request("SetInputSettings", json!({ "inputName": input, "inputSettings": { "device_id": device }, "overlay": true })) {
                return Outcome::Failed(e);
            }
            fixed.push(input.clone());
        }
    }
    if let Err(e) = c.request("SetCurrentProgramScene", json!({ "sceneName": scene })) {
        return Outcome::Failed(e);
    }
    let _ = c.ws.close(None);
    Outcome::Done { scene: scene.to_string(), fixed }
}

/// Read-only look at OBS for probes: current scene, recording/streaming, and the device of
/// each named input. Changes nothing.
pub fn status(inputs: &[&str]) -> Result<String, String> {
    if !obs_running() {
        return Err(tr("OBS isn't running").into());
    }
    let mut c = connect()?;
    let ver = c.request("GetVersion", json!({}))?;
    let scene = c.request("GetCurrentProgramScene", json!({}))?;
    let rec = c.request("GetRecordStatus", json!({}))?;
    let stream = c.request("GetStreamStatus", json!({}))?;
    let mut out = format!(
        "OBS {} (websocket {}), scene: {}, recording: {}, streaming: {}",
        ver["obsVersion"].as_str().unwrap_or("?"),
        ver["obsWebSocketVersion"].as_str().unwrap_or("?"),
        scene["currentProgramSceneName"].as_str().unwrap_or("?"),
        rec["outputActive"],
        stream["outputActive"]
    );
    for i in inputs {
        let d = c.request("GetInputSettings", json!({ "inputName": i })).map(|v| v["inputSettings"]["device_id"].as_str().unwrap_or("").to_string());
        out += &format!("\n  {i}: {}", d.unwrap_or_else(|e| format!("error: {e}")));
    }
    let _ = c.ws.close(None);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The protocol's documented example (obs-websocket 5.x docs, "Creating an authentication string").
    #[test]
    fn auth_matches_the_protocol_example() {
        // password "supersecretpassword", salt and challenge from the protocol docs.
        let s = auth_string("supersecretpassword", "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=");
        assert_eq!(s, "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
    }
}
