//! Logitech batteries over HID++ 2.0: Unifying, Bolt and Lightspeed receivers (up to six
//! devices each), wired devices, and Logitech G headsets. The protocol is the one G HUB,
//! Logi Options+ and Solaar speak; only read requests are sent.
//!
//! Finding a device's battery feature and name costs a few round trips, so it's done once per
//! receiver slot and kept; an empty slot is tried again after a minute.

use crate::batteries::{Kind, Level, Status};
use crate::hid::{self, Dev, Info};
use litetray_core::battery::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const LOGITECH: u16 = 0x046D;
/// How long to wait for an answer. Receivers answer within a few tens of milliseconds.
const ANSWER: Duration = Duration::from_millis(400);
const RETRY_EMPTY: Duration = Duration::from_secs(60);

#[derive(Clone)]
enum Slot {
    Device { name: String, kind: Kind, feature: u16, index: u8 },
    /// Nothing answered (empty slot, device off, or no battery feature).
    Empty(Instant),
}

fn slots() -> &'static Mutex<HashMap<(String, u8), Slot>> {
    static S: OnceLock<Mutex<HashMap<(String, u8), Slot>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A HID++ long-report collection with its short-report sibling, where a receiver sends
/// "no such device" errors.
struct Link {
    long: Dev,
    short: Option<Dev>,
}

impl Link {
    /// Sends one request and waits for its answer. None on an error or no answer.
    fn call(&self, device: u8, feature_index: u8, function: u8, params: &[u8]) -> Option<Vec<u8>> {
        if !self.long.write(&hidpp_request(device, feature_index, function, params), HIDPP_LONG_LEN) {
            return None;
        }
        let until = Instant::now() + ANSWER;
        while Instant::now() < until {
            if let Some(r) = self.long.read(64, Duration::from_millis(40)) {
                match hidpp_match(&r, device, feature_index, function) {
                    HidppReply::Answer(p) => return Some(p.to_vec()),
                    HidppReply::Error => return None,
                    HidppReply::Other => {}
                }
            }
            if let Some(s) = &self.short {
                if let Some(r) = s.read(64, Duration::from_millis(5)) {
                    if hidpp_match(&r, device, feature_index, function) == HidppReply::Error {
                        return None;
                    }
                }
            }
        }
        None
    }

    /// The index of a feature on the device, if it has it.
    fn feature(&self, device: u8, id: u16) -> Option<u8> {
        let p = self.call(device, 0x00, 0, &id.to_be_bytes())?;
        p.first().copied().filter(|&i| i != 0)
    }

    fn probe(&self, device: u8) -> Option<Slot> {
        let (feature, index) = LOGI_BATTERY_FEATURES.iter().find_map(|&f| self.feature(device, f).map(|i| (f, i)))?;
        let (mut name, mut kind) = (String::new(), Kind::Other);
        if let Some(n) = self.feature(device, FEAT_DEVICE_NAME) {
            let len = self.call(device, n, 0, &[]).and_then(|p| p.first().copied()).unwrap_or(0) as usize;
            let mut bytes = Vec::new();
            while bytes.len() < len {
                let Some(p) = self.call(device, n, 1, &[bytes.len() as u8]) else { break };
                let take = (len - bytes.len()).min(p.len());
                if take == 0 {
                    break;
                }
                bytes.extend_from_slice(&p[..take]);
            }
            name = String::from_utf8_lossy(&bytes).trim_matches(char::from(0)).trim().to_string();
            kind = match self.call(device, n, 2, &[]).and_then(|p| p.first().copied()) {
                Some(0) | Some(2) => Kind::Keyboard,
                Some(3) | Some(4) | Some(5) => Kind::Mouse,
                Some(8) => Kind::Headset,
                _ => Kind::guess(&name),
            };
        }
        if name.is_empty() {
            name = "Logitech device".into();
        }
        Some(Slot::Device { name, kind, feature, index })
    }
}

/// The part of a device path shared by its collections (`...&mi_02&col01#...` vs `&col02`).
fn interface_of(path: &str) -> String {
    let p = path.to_ascii_lowercase();
    p.split("&col").next().unwrap_or(&p).to_string()
}

fn is_receiver(pid: u16) -> bool {
    pid & 0xFF00 == 0xC500
}

pub fn read(all: &[Info]) -> Vec<Status> {
    let mut out = Vec::new();
    let longs = all.iter().filter(|i| {
        i.vid == LOGITECH
            && ((i.usage_page == 0xFF00 && i.usage == 0x0002) || (i.usage_page == 0xFF43 && i.usage == 0x0202))
            && i.output_len >= HIDPP_LONG_LEN
            && !hid::is_bluetooth(&i.path)
    });
    for info in longs {
        let Some(long) = Dev::open(&info.path) else { continue };
        let short = all
            .iter()
            .find(|s| s.vid == LOGITECH && s.usage_page == 0xFF00 && s.usage == 0x0001 && interface_of(&s.path) == interface_of(&info.path))
            .and_then(|s| Dev::open(&s.path));
        let link = Link { long, short };
        let devices: Vec<u8> = if is_receiver(info.pid) { (1..=6).collect() } else { vec![HIDPP_DIRECT] };
        for device in devices {
            let key = (info.path.clone(), device);
            let known = slots().lock().unwrap().get(&key).cloned();
            let slot = match known {
                Some(Slot::Empty(at)) if at.elapsed() < RETRY_EMPTY => continue,
                Some(s @ Slot::Device { .. }) => s,
                _ => match link.probe(device) {
                    Some(s) => s,
                    None => {
                        slots().lock().unwrap().insert(key, Slot::Empty(Instant::now()));
                        continue;
                    }
                },
            };
            let Slot::Device { name, kind, feature, index } = &slot else { continue };
            let reading = link.call(device, *index, logi_battery_function(*feature), &[]).and_then(|p| logi_battery(*feature, &p));
            match reading {
                Some(r) => {
                    out.push(Status { key: format!("logi:{name}"), name: name.clone(), kind: *kind, level: Level::Battery(r) });
                    slots().lock().unwrap().insert(key, slot);
                }
                // Off, or another device now paired to this slot: find out again next time.
                None => {
                    slots().lock().unwrap().insert(key, Slot::Empty(Instant::now() - RETRY_EMPTY));
                }
            }
        }
    }
    out
}
