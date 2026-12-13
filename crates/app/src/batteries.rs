//! Tracked Devices: reads battery levels every 15 seconds while a device charges or a level
//! moves (so charging shows within seconds), every 2 minutes once everything holds still,
//! and at once when a device is plugged in and when the flyout or card opens.
//! Bluetooth devices come from the level Windows itself reports (bluetooth.rs), so any
//! Bluetooth headset, mouse or keyboard with a battery shows up.
//! Synapse and SteelSeries GG keep running; when a read fails the level shows as "—".

use crate::hid::{self, Dev, Info};
use litetray_core::battery::*;
use litetray_core::custom_battery::{self, Custom};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

pub struct Tracked {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    ids: &'static [(u16, u16)],
}

/// What a device is: picks its icon and the low-battery notice's words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Mouse,
    Headset,
    Keyboard,
    Controller,
    Other,
}

impl Kind {
    /// From a Bluetooth device's name, the only hint Windows gives cheaply.
    pub fn guess(name: &str) -> Kind {
        let n = name.to_lowercase();
        let has = |w: &[&str]| w.iter().any(|x| n.contains(x));
        if has(&["controller", "gamepad", "xbox", "dualsense", "dualshock", "joy-con"]) {
            Kind::Controller
        } else if has(&["mouse", "mx master", "mx anywhere", "trackball", "deathadder", "viper", "basilisk", "naga", "orochi", "cobra", "mamba", "lancehead", "atheris", "pro click", "superlight", "g502", "g703", "g903", "g305", "g304"]) {
            Kind::Mouse
        } else if has(&["keyboard", "keys", "blackwidow", "huntsman", "ornata", "deathstalker", "cynosa", "g915", "g715", "g613"]) {
            Kind::Keyboard
        } else if has(&["head", "bud", "pod", "ear", "airpods", "wh-", "wf-", "jbl", "beats", "sound", "audio", "arctis", "nova", "-ep", "tws", "barracuda", "blackshark", "kraken", "hammerhead", "cloud", "void", "virtuoso", "hs80", "hs70"]) {
            Kind::Headset
        } else {
            Kind::Other
        }
    }

    /// "Charge your …" in the low-battery notice.
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Mouse => "mouse",
            Kind::Headset => "headset",
            Kind::Keyboard => "keyboard",
            Kind::Controller => "controller",
            Kind::Other => "device",
        }
    }
}

pub const DEVICES: &[Tracked] = &[
    Tracked { key: "viper", name: "Viper V3 Pro", kind: Kind::Mouse, ids: &[(0x1532, 0x00C1), (0x1532, 0x00C0)] },
    Tracked { key: "nova7", name: "Arctis Nova 7", kind: Kind::Headset, ids: &[(0x1038, 0x22A1), (0x1038, 0x2202)] },
    Tracked { key: "dongle", name: "GAMING DONGLE headset", kind: Kind::Headset, ids: &[(0x0124, 0x0C21)] },
];

#[derive(Clone, Debug, PartialEq)]
pub enum Level {
    Battery(Reading),
    /// Present, but no battery level can be read (the dongle headset).
    Connected,
    /// Present but the read failed, or not present.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Status {
    /// A built-in device's key, or "bt:" and the Bluetooth container id.
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub level: Level,
}

impl Status {
    /// The device answered: a level, or present without one (the dongle headset).
    pub fn is_on(&self) -> bool {
        !matches!(self.level, Level::Unknown)
    }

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
    let dev = Dev::open_for_features(&iface.path)?;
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
            // The headset switch goes by this reply: log it to see what "off" looks like.
            crate::paths::log(&format!("nova7 {:04x} reply {:02x?}", iface.pid, &r[..r.len().min(8)]));
            // Newer dongles (22A1 and the rest of the family since 2026) report a percentage;
            // older ones (2202) a 0..4 level.
            let percent = NOVA7_FAMILY.iter().any(|&(pid, pct)| pid == iface.pid && pct);
            return if percent { nova7_22a1_battery(r) } else { nova7_battery(r) };
        }
    }
    None
}

/// Razer devices with no battery (wired keyboards, mats) are asked again only this often.
const RAZER_RETRY: Duration = Duration::from_secs(600);

fn razer_no_battery() -> &'static std::sync::Mutex<Vec<(u16, std::time::Instant)>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Vec<(u16, std::time::Instant)>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// Every other Razer mouse, keyboard or dongle: they share the 90-byte feature report protocol.
fn read_razer(all: &[Info]) -> Vec<Status> {
    let mut pids: Vec<u16> = all.iter().filter(|i| i.vid == RAZER && i.feature_len == RAZER_REPORT_LEN + 1 && !is_built_in(i)).map(|i| i.pid).collect();
    pids.sort_unstable();
    pids.dedup();
    let mut out = Vec::new();
    for pid in pids {
        if razer_no_battery().lock().unwrap().iter().any(|(p, at)| *p == pid && at.elapsed() < RAZER_RETRY) {
            continue;
        }
        let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == RAZER && i.pid == pid).collect();
        match razer(&ifaces) {
            Some(r) => {
                let name = ifaces.iter().find_map(|i| hid::product(&i.path)).unwrap_or_else(|| "Razer device".into());
                out.push(Status { key: format!("razer:{pid:04x}"), kind: Kind::guess(&name), name, level: Level::Battery(r) });
            }
            None => {
                let mut no = razer_no_battery().lock().unwrap();
                no.retain(|(p, _)| *p != pid);
                no.push((pid, std::time::Instant::now()));
            }
        }
    }
    out
}

/// Asks a headset from `HEADSETS` for its battery. None when it's off or doesn't answer.
fn headset(p: &HeadsetProto, ifaces: &[&Info]) -> Option<Reading> {
    let fits = |i: &&&Info| i.output_len >= p.request.len();
    let iface = match p.usage {
        Some((page, usage)) => ifaces.iter().filter(fits).find(|i| i.usage_page == page && i.usage == usage),
        None => ifaces.iter().filter(fits).find(|i| i.usage_page >= 0xFF00),
    }?;
    let dev = Dev::open(&iface.path)?;
    // Sends a request, then reads up to four reports for the one `take` recognizes
    // (status reports can arrive on these interfaces at any time).
    fn ask<T>(dev: &Dev, iface: &Info, req: &[u8], take: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
        if !dev.write(req, iface.output_len) {
            return None;
        }
        for _ in 0..4 {
            let raw = dev.read(iface.input_len.max(8), Duration::from_millis(400))?;
            // Windows puts the report ID first, 0 for unnumbered reports.
            let r = if raw.first() == Some(&0) { &raw[1..] } else { &raw[..] };
            if let Some(v) = take(r) {
                return Some(v);
            }
        }
        None
    }
    let mut reading = ask(&dev, iface, p.request, |r| headset_battery(p.decode, r))?;
    if let Some(cq) = p.charging_request {
        if let Some(c) = ask(&dev, iface, cq, |r| headset_charging(p.decode, r)) {
            reading.charging = c;
        }
    }
    Some(reading)
}

fn read_headsets(all: &[Info]) -> Vec<Status> {
    let mut out = Vec::new();
    for p in HEADSETS {
        let mut pids: Vec<u16> = all.iter().filter(|i| i.vid == p.vid && p.pids.contains(&i.pid)).map(|i| i.pid).collect();
        pids.dedup();
        for pid in pids {
            let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == p.vid && i.pid == pid && !hid::is_bluetooth(&i.path)).collect();
            if let Some(r) = headset(p, &ifaces) {
                let name = ifaces.iter().find_map(|i| hid::product(&i.path)).unwrap_or_else(|| "Wireless headset".into());
                out.push(Status { key: format!("hs:{:04x}:{pid:04x}", p.vid), name, kind: Kind::Headset, level: Level::Battery(r) });
            }
        }
    }
    // The rest of the Arctis Nova 7 family (7X, 7P, Gen 2, special editions).
    let mut pids: Vec<u16> = all.iter().filter(|i| i.vid == STEELSERIES && NOVA7_FAMILY.iter().any(|f| f.0 == i.pid) && !is_built_in(i)).map(|i| i.pid).collect();
    pids.dedup();
    for pid in pids {
        let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == STEELSERIES && i.pid == pid).collect();
        if let Some(r) = nova7(&ifaces) {
            let name = ifaces.iter().find_map(|i| hid::product(&i.path)).unwrap_or_else(|| "Arctis Nova 7".into());
            out.push(Status { key: format!("hs:1038:{pid:04x}"), name, kind: Kind::Headset, level: Level::Battery(r) });
        }
    }
    out
}

const RAZER: u16 = 0x1532;
const STEELSERIES: u16 = 0x1038;

fn is_built_in(i: &Info) -> bool {
    DEVICES.iter().any(|t| t.ids.contains(&(i.vid, i.pid)))
}

/// What a battery round reads from: the HID interfaces and Bluetooth enumerators present.
/// Listing them is the costly part of a round, so the battery thread keeps them and lists again
/// only when devices change or the flyout opens (and every `RELIST` as a safety net).
pub struct Present {
    hid: Vec<Info>,
    bt: Vec<String>,
    custom: Vec<Custom>,
}

impl Present {
    pub fn list() -> Self {
        Present { hid: hid::list(), bt: crate::bluetooth::enumerators(), custom: custom_devices().0 }
    }
}

/// batteries.ini: its entries and its problems, and whether the file is there at all.
pub fn custom_devices() -> (Vec<Custom>, Vec<String>, bool) {
    match std::fs::read_to_string(crate::paths::batteries_file()) {
        Ok(text) => {
            let (d, e) = custom_battery::parse(&text);
            (d, e, true)
        }
        Err(_) => (Vec::new(), Vec::new(), false),
    }
}

/// The Batteries page's line about batteries.ini (empty when there's no file).
pub fn custom_summary() -> String {
    let (d, e, found) = custom_devices();
    custom_battery::summary(found, d.len(), &e)
}

/// One batteries.ini entry: its request on the collection it names, the reply decoded as it says.
fn custom(c: &Custom, ifaces: &[&Info]) -> Option<Reading> {
    let iface = match c.interface {
        Some((page, usage)) => ifaces.iter().find(|i| i.usage_page == page && i.usage == usage),
        None => ifaces.iter().find(|i| i.usage_page >= 0xFF00 && if c.feature { i.feature_len > 0 } else { i.output_len > 0 }),
    }?;
    let strip = |raw: &[u8]| -> Vec<u8> { if raw.first() == Some(&0) { raw[1..].to_vec() } else { raw.to_vec() } };
    if c.feature {
        let dev = Dev::open_for_features(&iface.path)?;
        let mut req = c.request.clone();
        req.resize(req.len().max(iface.feature_len), 0);
        if !dev.set_feature(&req) {
            return None;
        }
        let mut buf = vec![0u8; iface.feature_len.max(c.request.len())];
        buf[0] = c.request[0];
        if !dev.get_feature(&mut buf) {
            return None;
        }
        return c.decode(&strip(&buf));
    }
    let dev = Dev::open(&iface.path)?;
    if !dev.write(&c.request, iface.output_len) {
        return None;
    }
    // Other reports can arrive on the same collection, so look at a few.
    for _ in 0..4 {
        let raw = dev.read(iface.input_len.max(8), Duration::from_millis(400))?;
        if let Some(r) = c.decode(&strip(&raw)) {
            return Some(r);
        }
    }
    None
}

fn read_custom(present: &Present) -> Vec<Status> {
    present
        .custom
        .iter()
        .filter_map(|c| {
            let ifaces: Vec<&Info> = present.hid.iter().filter(|i| i.vid == c.vid && i.pid == c.pid).collect();
            if ifaces.is_empty() {
                return None;
            }
            let kind = match c.kind.as_str() {
                "mouse" => Kind::Mouse,
                "keyboard" => Kind::Keyboard,
                "headset" => Kind::Headset,
                "controller" => Kind::Controller,
                _ => Kind::Other,
            };
            // Unknown (a dash) while the device is plugged in but doesn't answer, like the built-in ones.
            let level = custom(c, &ifaces).map(Level::Battery).unwrap_or(Level::Unknown);
            Some(Status { key: format!("ini:{:04x}:{:04x}:{}", c.vid, c.pid, c.name), name: c.name.clone(), kind, level })
        })
        .collect()
}

/// Lists the devices again this often even with no device change heard.
const RELIST: Duration = Duration::from_secs(600);
/// After a device change, list once more this soon: a new interface can show up a moment after
/// Windows announces the change.
const RELIST_AGAIN_SECS: u64 = 3;

/// Every battery, listing the devices first (for one-off reads such as the device report).
pub fn read_all() -> Vec<Status> {
    read_present(&Present::list())
}

/// The built-in devices (Unknown when absent, so a failed read can hold the last level), then
/// every other device found: Razer, Logitech, wireless headsets and Bluetooth.
pub fn read_present(present: &Present) -> Vec<Status> {
    let all = &present.hid;
    let mut out = read_built_in(all);
    out.extend(read_custom(present));
    out.extend(read_razer(all));
    out.extend(crate::logitech::read(all));
    out.extend(read_headsets(all));
    out.extend(read_xinput());
    for d in crate::bluetooth::read(&present.bt) {
        let kind = Kind::guess(&d.name);
        out.push(Status { key: format!("bt:{}", d.id), name: d.name, kind, level: Level::Battery(Reading { percent: d.percent, charging: false }) });
    }
    // One entry per device: a mouse on its cable and its dongle at once shows up twice.
    let mut seen: Vec<String> = Vec::new();
    out.retain(|s| {
        if matches!(s.level, Level::Unknown) {
            return true;
        }
        let n = s.name.to_lowercase();
        let first = !seen.contains(&n);
        seen.push(n);
        first
    });
    out
}

/// Xbox controllers (on the Xbox Wireless Adapter, a cable or Bluetooth) through XInput,
/// which gives the battery in four steps only: empty, low, medium, full.
fn read_xinput() -> Vec<Status> {
    use windows::Win32::UI::Input::XboxController::*;
    let mut out = Vec::new();
    for i in 0..4u32 {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        if unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) } != 0 {
            continue;
        }
        // Not connected, or on its cable (no battery level to show).
        if b.BatteryType == BATTERY_TYPE_DISCONNECTED || b.BatteryType == BATTERY_TYPE_WIRED {
            continue;
        }
        let percent = match b.BatteryLevel {
            BATTERY_LEVEL_EMPTY => 5,
            BATTERY_LEVEL_LOW => 30,
            BATTERY_LEVEL_MEDIUM => 65,
            _ => 100,
        };
        let name = if i == 0 { "Xbox Controller".to_string() } else { format!("Xbox Controller {}", i + 1) };
        out.push(Status { key: format!("xinput:{i}"), name, kind: Kind::Controller, level: Level::Battery(Reading { percent, charging: false }) });
    }
    out
}

/// Every HID device on this PC (receivers and dongles included), one line each, for a
/// "my device isn't found" report: the ids say which protocol it would need.
pub fn device_report() -> String {
    let mut seen: Vec<(u16, u16)> = Vec::new();
    let mut lines = Vec::new();
    for i in hid::list() {
        if seen.contains(&(i.vid, i.pid)) {
            continue;
        }
        seen.push((i.vid, i.pid));
        let name = hid::product(&i.path).unwrap_or_default();
        let via = if hid::is_bluetooth(&i.path) { "Bluetooth" } else { "USB" };
        lines.push(format!("{:04X}:{:04X}  {via:<9}  {name}", i.vid, i.pid));
    }
    lines.sort();
    let found: Vec<String> = read_all().iter().map(|s| format!("{} = {:?}", s.name, s.level)).collect();
    format!(
        "LiteTray {} device list\r\n\r\nRead now:\r\n{}\r\n\r\nAll HID devices (vendor:product, connection, name):\r\n{}\r\n",
        env!("CARGO_PKG_VERSION"),
        if found.is_empty() { "(none)".to_string() } else { found.join("\r\n") },
        lines.join("\r\n")
    )
}

fn read_built_in(all: &[Info]) -> Vec<Status> {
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
                    _ => None,
                };
                match (r, t.key) {
                    (Some(r), _) => Level::Battery(r),
                    (None, "dongle") => Level::Connected,
                    (None, _) => Level::Unknown,
                }
            };
            Status { key: t.key.into(), name: t.name.into(), kind: t.kind, level }
        })
        .collect()
}

/// True for devices `read_one` can ask on their own (the headset switch's 2-second check).
fn has_quick_read(key: &str) -> bool {
    DEVICES.iter().any(|t| t.key == key) || ["hs:", "razer:", "ini:"].iter().any(|p| key.starts_with(p))
}

/// Whether the device with this key answers right now, asking it alone. None when it has no
/// quick read; those go by the full rounds.
pub fn read_one(present: &Present, key: &str) -> Option<bool> {
    let all = &present.hid;
    if let Some(t) = DEVICES.iter().find(|t| t.key == key) {
        let ifaces: Vec<&Info> = all.iter().filter(|i| t.ids.contains(&(i.vid, i.pid))).collect();
        return Some(
            !ifaces.is_empty()
                && match t.key {
                    "viper" => razer(&ifaces).is_some(),
                    "nova7" => nova7(&ifaces).is_some(),
                    "dongle" => true,
                    _ => false,
                },
        );
    }
    if let Some(rest) = key.strip_prefix("hs:") {
        let (v, p) = rest.split_once(':')?;
        let (vid, pid) = (u16::from_str_radix(v, 16).ok()?, u16::from_str_radix(p, 16).ok()?);
        if vid == STEELSERIES && NOVA7_FAMILY.iter().any(|f| f.0 == pid) {
            let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == vid && i.pid == pid).collect();
            return Some(!ifaces.is_empty() && nova7(&ifaces).is_some());
        }
        let proto = HEADSETS.iter().find(|h| h.vid == vid && h.pids.contains(&pid))?;
        let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == vid && i.pid == pid && !hid::is_bluetooth(&i.path)).collect();
        return Some(!ifaces.is_empty() && headset(proto, &ifaces).is_some());
    }
    if let Some(p) = key.strip_prefix("razer:") {
        let pid = u16::from_str_radix(p, 16).ok()?;
        let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == RAZER && i.pid == pid).collect();
        return Some(!ifaces.is_empty() && razer(&ifaces).is_some());
    }
    if key.starts_with("ini:") {
        let c = present.custom.iter().find(|c| format!("ini:{:04x}:{:04x}:{}", c.vid, c.pid, c.name) == key)?;
        let ifaces: Vec<&Info> = all.iter().filter(|i| i.vid == c.vid && i.pid == c.pid).collect();
        return Some(!ifaces.is_empty() && custom(c, &ifaces).is_some());
    }
    None
}

pub enum Cmd {
    ReadNow,
    /// Watch this battery key for the headset switch: ask it alone every
    /// `headset_switch::WATCH_TICK_MS` (or, with no quick read, do a full round every
    /// `WATCH_SECS` while it's off) and report it to `seen`. None = stop.
    Watch(Option<String>),
    /// A device was plugged in or out: list the devices again, then read.
    DevicesChanged,
    Quit,
}

/// Reads on `ReadNow` and `DevicesChanged`, and on its own every 15 s while anything charges or
/// changes, every 2 minutes once it all holds still (`Pace`); `emit` gets each round's results,
/// and `seen` whether the watched headset answered (key, on), after each round and each check.
pub fn spawn(emit: impl Fn(Vec<Status>) + Send + 'static, seen: impl Fn(String, bool) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("batteries".into())
        .spawn(move || {
            let mut pace = Pace::default();
            let mut present = Present::list();
            let mut listed = std::time::Instant::now();
            let (mut relist, mut relist_again) = (false, false);
            let mut watch: Option<String> = None;
            loop {
                if relist || listed.elapsed() > RELIST {
                    present = Present::list();
                    listed = std::time::Instant::now();
                }
                let round = read_present(&present);
                let charging = round.iter().any(|s| matches!(s.level, Level::Battery(r) if r.charging));
                let mut wait = pace.next_wait_secs(round.iter().map(|s| (s.key.clone(), s.level.clone())).collect::<Vec<_>>(), charging);
                let watched = watch.as_ref().map(|k| (k.clone(), round.iter().any(|s| s.key == *k && s.is_on())));
                let quick = watch.as_deref().is_some_and(has_quick_read);
                if let Some((_, on)) = &watched {
                    if !quick && !on {
                        wait = wait.min(litetray_core::headset_switch::WATCH_SECS);
                    }
                }
                emit(round);
                let mut last = watched.as_ref().map(|w| w.1);
                if let Some((k, on)) = watched {
                    seen(k, on);
                }
                relist = false;
                if relist_again {
                    relist_again = false;
                    relist = true;
                    wait = wait.min(RELIST_AGAIN_SECS);
                }
                // Wait for the next round; meanwhile ask the watched headset alone every tick.
                // When it turns on or off, read everything at once so the flyout shows it too.
                let tick = Duration::from_millis(litetray_core::headset_switch::WATCH_TICK_MS);
                let deadline = std::time::Instant::now() + Duration::from_secs(wait);
                let mut cmds: Vec<Cmd> = Vec::new();
                loop {
                    let left = deadline.saturating_duration_since(std::time::Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(if quick { left.min(tick) } else { left }) {
                        Ok(c) => {
                            cmds.push(c);
                            break;
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    let Some(k) = watch.as_ref().filter(|_| quick) else { continue };
                    if std::time::Instant::now() >= deadline {
                        break;
                    }
                    if let Some(on) = read_one(&present, k) {
                        seen(k.clone(), on);
                        if last != Some(on) {
                            break;
                        }
                        last = Some(on);
                    }
                }
                // Several flyout opens in a row only cause one read.
                cmds.extend(rx.try_iter());
                for c in cmds {
                    match c {
                        Cmd::Quit => return,
                        Cmd::Watch(k) => watch = k,
                        Cmd::DevicesChanged => {
                            relist = true;
                            relist_again = true;
                        }
                        // The flyout or card opened: worth a fresh list, so a device plugged in
                        // while no change was heard still shows up.
                        Cmd::ReadNow => relist = true,
                    }
                }
            }
        })
        .expect("battery thread");
    tx
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn bluetooth_names_pick_an_icon() {
        assert_eq!(Kind::guess("MX Master 3S"), Kind::Mouse);
        assert_eq!(Kind::guess("Logitech Bluetooth Mouse M557"), Kind::Mouse);
        assert_eq!(Kind::guess("Galaxy Buds2 Pro"), Kind::Headset);
        assert_eq!(Kind::guess("WH-1000XM5"), Kind::Headset);
        assert_eq!(Kind::guess("MX-EP115"), Kind::Headset);
        assert_eq!(Kind::guess("MX Keys Mini"), Kind::Keyboard);
        assert_eq!(Kind::guess("Xbox Wireless Controller"), Kind::Controller);
    }
}
