//! Tracked Devices: reads battery levels every 5 minutes and when the flyout opens.
//! Synapse and SteelSeries GG keep running; when a read fails the level shows as "—".

use crate::hid::{self, Dev, Info};
use litetray_core::battery::*;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

pub struct Tracked {
    pub key: &'static str,
    pub name: &'static str,
    ids: &'static [(u16, u16)],
}

pub const DEVICES: &[Tracked] = &[
    Tracked { key: "viper", name: "Viper V3 Pro", ids: &[(0x1532, 0x00C1), (0x1532, 0x00C0)] },
    Tracked { key: "nova7", name: "Arctis Nova 7", ids: &[(0x1038, 0x22A1), (0x1038, 0x2202)] },
    Tracked { key: "ds4", name: "DualShock 4", ids: &[(0x054C, 0x09CC), (0x054C, 0x05C4)] },
    Tracked { key: "monsgeek", name: "MonsGeek keyboard", ids: &[(0x3151, 0x5029)] },
    Tracked { key: "dongle", name: "GAMING DONGLE headset", ids: &[(0x0124, 0x0C21)] },
];

#[derive(Clone, Debug, PartialEq)]
pub enum Level {
    Battery(Reading),
    /// Present, but no battery level can be read (the dongle headset; MonsGeek for now).
    Connected,
    /// Present but the read failed, or not present.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Status {
    pub key: &'static str,
    pub name: &'static str,
    pub level: Level,
}

impl Status {
    pub fn text(&self) -> String {
        match &self.level {
            Level::Battery(r) => format!("{}%{}", r.percent, if r.charging { " ⚡" } else { "" }),
            Level::Connected => "connected".into(),
            Level::Unknown => "—".into(),
        }
    }
}

fn razer(ifaces: &[&Info]) -> Option<Reading> {
    let iface = ifaces.iter().find(|i| i.feature_len == RAZER_REPORT_LEN + 1)?;
    let dev = Dev::open(&iface.path)?;
    let ask = |txid: u8, id: u8| -> Option<Vec<u8>> {
        let mut req = vec![0u8; RAZER_REPORT_LEN + 1];
        req[1..].copy_from_slice(&razer_request(txid, 0x07, id, 0x02));
        if !dev.set_feature(&req) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(60));
        let mut rep = vec![0u8; RAZER_REPORT_LEN + 1];
        dev.get_feature(&mut rep).then(|| rep[1..].to_vec())
    };
    // Newer Razer mice use transaction ID 0x1F; older ones 0x3F or 0xFF.
    for txid in [0x1F, 0x3F, 0xFF] {
        if let Some(p) = ask(txid, 0x80).as_deref().and_then(razer_battery) {
            let charging = ask(txid, 0x84).as_deref().and_then(razer_charging).unwrap_or(false);
            return Some(Reading { percent: p, charging });
        }
    }
    None
}

fn nova7(ifaces: &[&Info]) -> Option<Reading> {
    let iface = ifaces.iter().find(|i| i.usage_page == 0xFFC0 && i.output_len >= 2).or_else(|| ifaces.iter().find(|i| i.usage_page >= 0xFF00 && i.output_len >= 2))?;
    let dev = Dev::open(&iface.path)?;
    let mut req = vec![0u8; iface.output_len];
    req[..2].copy_from_slice(&NOVA7_REQUEST);
    if !dev.set_output(&req) {
        return None;
    }
    for _ in 0..4 {
        let raw = dev.read(iface.input_len.max(8), Duration::from_millis(400))?;
        // Windows prefixes the report ID (0 for unnumbered reports); hidapi strips it.
        let r = if raw.first() == Some(&0) { &raw[1..] } else { &raw[..] };
        if r.first() == Some(&0xB0) {
            return nova7_battery(r);
        }
    }
    None
}

fn ds4(ifaces: &[&Info]) -> Option<Reading> {
    let iface = ifaces.iter().find(|i| i.usage_page == 0x01 && i.usage == 0x05)?;
    let dev = Dev::open(&iface.path)?;
    for attempt in 0..3 {
        let r = dev.read(iface.input_len.max(64), Duration::from_millis(300))?;
        if let Some(b) = ds4_battery(&r) {
            return Some(b);
        }
        if attempt == 0 {
            // Bluetooth starts in the basic report; reading feature 0x02 switches to full reports.
            let mut f = vec![0u8; iface.feature_len.max(37)];
            f[0] = 0x02;
            let _ = dev.get_feature(&mut f);
        }
    }
    None
}

pub fn read_all() -> Vec<Status> {
    let all = hid::list();
    DEVICES
        .iter()
        .map(|t| {
            let ifaces: Vec<&Info> = all.iter().filter(|i| t.ids.contains(&(i.vid, i.pid))).collect();
            let level = if ifaces.is_empty() {
                Level::Unknown
            } else {
                let r = match t.key {
                    "viper" => razer(&ifaces),
                    "nova7" => nova7(&ifaces),
                    "ds4" => ds4(&ifaces),
                    _ => None,
                };
                match (r, t.key) {
                    (Some(r), _) => Level::Battery(r),
                    (None, "dongle" | "monsgeek") => Level::Connected,
                    (None, _) => Level::Unknown,
                }
            };
            Status { key: t.key, name: t.name, level }
        })
        .collect()
}

pub enum Cmd {
    ReadNow,
    Quit,
}

/// Reads every 5 minutes and on `ReadNow`; `emit` gets each round's results.
pub fn spawn(emit: impl Fn(Vec<Status>) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("batteries".into())
        .spawn(move || loop {
            emit(read_all());
            match rx.recv_timeout(Duration::from_secs(300)) {
                Ok(Cmd::ReadNow) | Err(RecvTimeoutError::Timeout) => {
                    // Several flyout opens in a row only cause one read.
                    while let Ok(c) = rx.try_recv() {
                        if matches!(c, Cmd::Quit) {
                            return;
                        }
                    }
                }
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => return,
            }
        })
        .expect("battery thread");
    tx
}
