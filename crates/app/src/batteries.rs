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
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
        use litetray_core::lang::tr;
        match self {
            Kind::Mouse => tr("mouse"),
            Kind::Headset => tr("headset"),
            Kind::Keyboard => tr("keyboard"),
            Kind::Controller => tr("controller"),
            Kind::Other => tr("device"),
        }
    }
}

pub const DEVICES: &[Tracked] = &[
    Tracked { key: "viper", name: "Viper V3 Pro", kind: Kind::Mouse, ids: &[(0x1532, 0x00C1), (0x1532, 0x00C0)] },
    Tracked { key: "nova7", name: "Arctis Nova 7", kind: Kind::Headset, ids: &[(0x1038, 0x22A1), (0x1038, 0x2202)] },
];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Level {
    Battery(Reading),
    /// Present, but no battery level can be read.
    Connected,
    /// Present but the read failed, or not present.
    Unknown,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Status {
    /// A built-in device's key, or "bt:" and the Bluetooth container id.
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub level: Level,
}

impl Status {
    /// The device answered: a level, or present without one.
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

/// One Razer request and its reply. A wireless mouse passes it on over the air and answers
/// "busy" (1) until it has, so the reply is asked for again a few times.
fn razer_ask(dev: &Dev, request: &[u8; RAZER_REPORT_LEN]) -> Option<Vec<u8>> {
    let mut req = vec![0u8; RAZER_REPORT_LEN + 1];
    req[1..].copy_from_slice(request);
    if !dev.set_feature(&req) {
        return None;
    }
    let mut rep = vec![0u8; RAZER_REPORT_LEN + 1];
    for _ in 0..4 {
        std::thread::sleep(Duration::from_millis(60));
        rep.fill(0);
        if !dev.get_feature(&mut rep) {
            return None;
        }
        if rep[1] != 0x01 {
            break;
        }
    }
    Some(rep[1..].to_vec())
}

/// Newer Razer mice use transaction ID 0x1F; older ones 0x3F or 0xFF.
const RAZER_TXIDS: [u8; 3] = [0x1F, 0x3F, 0xFF];

fn razer(ifaces: &[&Info]) -> Option<Reading> {
    let iface = ifaces.iter().find(|i| i.feature_len == RAZER_REPORT_LEN + 1)?;
    let dev = Dev::open_for_features(&iface.path)?;
    for txid in RAZER_TXIDS {
        if let Some(p) = razer_ask(&dev, &razer_request(txid, 0x07, 0x80, 0x02)).as_deref().and_then(razer_battery) {
            let charging = razer_ask(&dev, &razer_request(txid, 0x07, 0x84, 0x02)).as_deref().and_then(razer_charging).unwrap_or(false);
            return Some(Reading { percent: p, charging });
        }
    }
    None
}

/// What the battery card shows and changes of a Razer mouse.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mouse {
    /// Which mouse this is (from its path): a change goes to that one or to none.
    pub id: u64,
    pub dpi: u16,
    /// Times a second; 0 when it doesn't say.
    pub rate: u16,
    /// It takes the rates past 1000 Hz.
    pub fast: bool,
}

/// What to change in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Change {
    pub dpi: Option<u16>,
    pub rate: Option<u16>,
}

impl Change {
    /// This one, then `next`.
    fn then(self, next: Change) -> Change {
        Change { dpi: next.dpi.or(self.dpi), rate: next.rate.or(self.rate) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MouseSeen {
    /// No Razer mouse here.
    Gone,
    /// Here, but it doesn't answer (asleep or out of reach).
    Silent,
    Is(Mouse),
    /// A change it didn't take, and what it uses now if it says.
    Refused(Option<Mouse>),
}

/// The mouse collections (page 1, usage 2) that take Razer's reports. Some Razer keyboards have
/// one too, for their settings.
fn razer_mice(all: &[Info]) -> impl Iterator<Item = &Info> {
    all.iter()
        .filter(|i| i.vid == RAZER && i.feature_len == RAZER_REPORT_LEN + 1 && (i.usage_page, i.usage) == (1, 2))
        .filter(|i| hid::product(&i.path).is_none_or(|n| Kind::guess(&n) != Kind::Keyboard))
}

/// A Razer request, up to five times: over the air one can go unanswered, and another program's
/// can come in between.
fn razer_try(dev: &Dev, request: &[u8; RAZER_REPORT_LEN]) -> Option<Vec<u8>> {
    (0..5).find_map(|_| razer_ask(dev, request).filter(|r| razer_answers(request, r)))
}

fn mouse_id(path: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}

fn razer_read(dev: &Dev, id: u64, txid: u8, dpi: u16) -> Mouse {
    let rate = |fast| razer_try(dev, &razer_rate_request(txid, fast)).and_then(|r| razer_rate(&r, fast));
    let (rate, fast) = match rate(true) {
        Some(hz) => (hz, true),
        None => (rate(false).unwrap_or(0), false),
    };
    Mouse { id, dpi, rate, fast }
}

/// The mouse at this path, the transaction ID it takes and its settings, if it answers.
fn razer_mouse(path: &str) -> Option<(Dev, u8, Mouse)> {
    let dev = Dev::open_for_features(path)?;
    let (txid, dpi) = RAZER_TXIDS.iter().find_map(|&t| Some((t, razer_dpi(&razer_ask(&dev, &razer_dpi_request(t))?)?)))?;
    let m = razer_read(&dev, mouse_id(path), txid, dpi);
    Some((dev, txid, m))
}

/// The first Razer mouse that answers (one on its cable leaves its dongle plugged in beside it,
/// and only one of the two does), the one from last time first. `which` keeps its path.
pub fn read_mouse(present: &Present, which: &mut Option<String>) -> MouseSeen {
    let mut paths: Vec<&str> = razer_mice(&present.hid).map(|i| i.path.as_str()).collect();
    paths.sort_by_key(|p| which.as_deref() != Some(*p));
    if let Some((path, m)) = paths.iter().find_map(|p| Some((p.to_string(), razer_mouse(p)?.2))) {
        *which = Some(path);
        return MouseSeen::Is(m);
    }
    // Silent only while the known one is still plugged in: another Razer device doesn't count.
    if which.as_deref().map_or(!paths.is_empty(), |w| paths.contains(&w)) {
        return MouseSeen::Silent;
    }
    *which = None;
    MouseSeen::Gone
}

/// Changes the settings in the mouse's own memory and reads them back, so they hold on any PC and
/// with no Razer app. Only in the mouse with this `id`: never in another one because it fell asleep.
pub fn change_mouse(which: Option<&str>, id: u64, change: Change) -> MouseSeen {
    let Some((dev, txid, before)) = which.filter(|p| mouse_id(p) == id).and_then(razer_mouse) else { return MouseSeen::Refused(None) };
    let dpi = change.dpi.is_none_or(|to| razer_change_dpi(&dev, txid, before.dpi, to));
    let rate = change.rate.is_none_or(|to| {
        let all = razer_set_rate_requests(txid, before.fast, to);
        !all.is_empty() && all.iter().all(|r| razer_try(&dev, r).is_some())
    });
    let Some(now) = razer_try(&dev, &razer_dpi_request(txid)).and_then(|r| razer_dpi(&r)).map(|d| razer_read(&dev, id, txid, d)) else { return MouseSeen::Refused(None) };
    if dpi && rate && change.rate.is_none_or(|to| now.rate == to) {
        MouseSeen::Is(now)
    } else {
        MouseSeen::Refused(Some(now))
    }
}

fn razer_change_dpi(dev: &Dev, txid: u8, before: u16, dpi: u16) -> bool {
    // The step its DPI button is on first: setting the steps can put that step's DPI in use. All
    // or nothing: with the old step left, the mouse would go back to it later.
    let Some(steps) = razer_try(dev, &razer_stages_request(txid)) else { return false };
    if let Some(steps) = razer_stages_with(txid, &steps, dpi) {
        if !razer_try(dev, &steps).is_some_and(|r| razer_stages_were_set(&r)) {
            return false;
        }
    }
    let took = razer_try(dev, &razer_set_dpi_request(txid, dpi)).is_some_and(|r| razer_dpi_was_set(&r));
    // A mouse whose sensor stops earlier caps the value: that one is in use, so it's fine.
    razer_try(dev, &razer_dpi_request(txid)).and_then(|r| razer_dpi(&r)).is_some_and(|now| now == dpi || (took && (now != before || dpi > before)))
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
    bt_valid: bool,
    bt_listed: Option<std::time::Instant>,
    custom: Vec<Custom>,
    custom_meta: Option<(Option<std::time::SystemTime>, u64)>,
}

/// How long Bluetooth enumerators are reused between full PnP scans when no device change fires.
const BT_ENUM_TTL: Duration = Duration::from_secs(600);
/// How often XInput is probed when no controller is currently seen and no gamepad HID is present.
const XINPUT_DISCOVERY: Duration = Duration::from_secs(300);

fn custom_file_meta() -> Option<(Option<std::time::SystemTime>, u64)> {
    let m = std::fs::metadata(crate::paths::batteries_file()).ok()?;
    Some((m.modified().ok(), m.len()))
}

fn has_gamepad_hid(hid: &[Info]) -> bool {
    hid.iter().any(|i| (i.usage_page == 1 && (i.usage == 4 || i.usage == 5)) || i.path.to_ascii_uppercase().contains("IG_"))
}

impl Present {
    pub fn list() -> Self {
        let bt = crate::bluetooth::enumerators_checked();
        let bt_valid = bt.is_some();
        let (custom, _, _) = custom_devices();
        Present {
            hid: hid::list(),
            bt_valid,
            bt: bt.unwrap_or_default(),
            bt_listed: bt_valid.then(std::time::Instant::now),
            custom,
            custom_meta: custom_file_meta(),
        }
    }

    /// Refreshes HID descriptors and `batteries.ini` (only when modified), refreshing Bluetooth
    /// enumerators only when `refresh_bt` is requested or the cached list expired/failed.
    pub fn refresh(&mut self, refresh_bt: bool) {
        self.hid = hid::list();
        let bt_stale = !self.bt_valid || self.bt_listed.is_none_or(|t| t.elapsed() >= BT_ENUM_TTL);
        if refresh_bt || bt_stale {
            if let Some(bt) = crate::bluetooth::enumerators_checked() {
                self.bt = bt;
                self.bt_valid = true;
                self.bt_listed = Some(std::time::Instant::now());
            }
        }
        let meta = custom_file_meta();
        if meta != self.custom_meta {
            self.custom = custom_devices().0;
            self.custom_meta = meta;
        }
    }

    /// Refreshes only HID descriptors (used during mouse cable/dongle settling so Bluetooth
    /// devices and INI config aren't needlessly rescanned while still keeping full readings).
    pub fn refresh_hid(&mut self) {
        self.hid = hid::list();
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
/// How many rounds the card's mouse is looked for after a device change.
const SETTLE_ROUNDS: u32 = 10;

/// Every battery, listing the devices first (for one-off reads such as the device report).
pub fn read_all() -> Vec<Status> {
    read_present_with(&Present::list(), true)
}

/// The built-in devices (Unknown when absent, so a failed read can hold the last level), then
/// every other device found: Razer, Logitech, wireless headsets and Bluetooth.
pub fn read_present(present: &Present) -> Vec<Status> {
    read_present_with(present, true)
}

fn read_present_with(present: &Present, probe_xinput: bool) -> Vec<Status> {
    let all = &present.hid;
    let mut out = read_built_in(all);
    out.extend(read_custom(present));
    out.extend(read_razer(all));
    out.extend(crate::logitech::read(all));
    out.extend(read_headsets(all));
    if probe_xinput {
        out.extend(read_xinput());
    }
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
        env!("LT_VERSION"),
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
                r.map(Level::Battery).unwrap_or(Level::Unknown)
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
    /// Whether the card has the Razer mouse's settings: it is asked for them only then.
    MouseOnCard(bool),
    /// A change of the Razer mouse with this id, and the change's number (it comes back with the
    /// result).
    ChangeMouse(Change, u64, u32),
    /// A device was plugged in or out: list the devices again, then read.
    DevicesChanged,
    Quit,
}

/// Reads on `ReadNow` and `DevicesChanged`, and on its own every 15 s while anything charges or
/// changes, every 2 minutes once it all holds still (`Pace`); `emit` gets each round's results,
/// and `seen` whether the watched headset answered (key, on), after each round and each check.
/// `mouse` gets the Razer mouse's settings whenever the devices are listed (so when the card
/// opens) and after a change, with the number of the last change made; nothing until
/// `MouseOnCard`.
pub fn spawn(emit: impl Fn(Vec<Status>) + Send + 'static, seen: impl Fn(String, bool) + Send + 'static, mouse: impl Fn(MouseSeen, u32) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("batteries".into())
        .spawn(move || {
            let mut pace = Pace::default();
            let mut present = Present::list();
            let mut listed = std::time::Instant::now();
            let (mut relist, mut relist_bt, mut relist_again) = (false, false, false);
            let (mut xinput_seen, mut xinput_due) = (false, false);
            let mut xinput_checked: Option<std::time::Instant> = None;
            let mut watch: Option<String> = None;
            // Whether the card shows the mouse, which one (its path), and the last change made.
            let (mut on_card, mut which, mut changed) = (false, None::<String>, 0);
            // Rounds left to look for the mouse once a second: between its cable and its dongle it
            // is gone for a moment, and it answers over the air only some seconds later.
            let mut settle = 0u32;
            // Whether it answered last time; until it does it is asked again with every round.
            let mut found = false;
            // It was unplugged while settling; said at the end if no mouse turned up.
            let mut lost = false;
            loop {
                let full_list = relist || listed.elapsed() > RELIST;
                let list = full_list || settle > 0;
                if full_list {
                    present.refresh(relist_bt);
                    listed = std::time::Instant::now();
                } else if settle > 0 {
                    present.refresh_hid();
                }
                if on_card && (list || !found) {
                    let now = read_mouse(&present, &mut which);
                    found = matches!(now, MouseSeen::Is(_));
                    lost = !found && (lost || now == MouseSeen::Gone);
                    settle = if found { 0 } else { settle.saturating_sub(1) };
                    // On the way from one to the other the card keeps what it has.
                    if settle == 0 {
                        mouse(if lost { MouseSeen::Gone } else { now }, changed);
                        lost = false;
                    }
                }
                let probe_xinput = xinput_seen
                    || xinput_due
                    || has_gamepad_hid(&present.hid)
                    || xinput_checked.is_some_and(|t| t.elapsed() >= XINPUT_DISCOVERY);
                if probe_xinput {
                    xinput_checked = Some(std::time::Instant::now());
                    xinput_due = false;
                }
                let round = read_present_with(&present, probe_xinput);
                if probe_xinput {
                    xinput_seen = round.iter().any(|s| s.key.starts_with("xinput:"));
                }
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
                relist_bt = false;
                if relist_again {
                    relist_again = false;
                    relist = true;
                    relist_bt = true;
                    wait = wait.min(RELIST_AGAIN_SECS);
                }
                if settle > 0 {
                    wait = wait.min(1);
                }
                // Wait for the next round; meanwhile ask the watched headset alone every tick.
                // When it turns on or off, read everything at once so the flyout shows it too.
                let tick = Duration::from_millis(litetray_core::headset_switch::WATCH_TICK_MS);
                let deadline = std::time::Instant::now() + Duration::from_secs(wait);
                let mut check = std::time::Instant::now() + tick;
                let mut cmds: Vec<Cmd> = Vec::new();
                loop {
                    let left = deadline.saturating_duration_since(std::time::Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    match rx.recv_timeout(if quick { left.min(check.saturating_duration_since(std::time::Instant::now())) } else { left }) {
                        Ok(Cmd::ChangeMouse(mut to, mut id, mut n)) => {
                            // Quick presses add up to one change; no battery round for it.
                            for c in rx.try_iter() {
                                match c {
                                    Cmd::ChangeMouse(t, i, m) => (to, id, n) = (if i == id { to.then(t) } else { t }, i, m),
                                    c => cmds.push(c),
                                }
                            }
                            if !cmds.is_empty() {
                                // The devices may have changed: list them first (below).
                                cmds.push(Cmd::ChangeMouse(to, id, n));
                                break;
                            }
                            changed = n;
                            mouse(change_mouse(which.as_deref(), id, to), n);
                            continue;
                        }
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
                    let on = read_one(&present, k);
                    check = std::time::Instant::now() + tick;
                    if let Some(on) = on {
                        seen(k.clone(), on);
                        if last != Some(on) {
                            break;
                        }
                        last = Some(on);
                    }
                }
                // Several flyout opens in a row only cause one read.
                cmds.extend(rx.try_iter());
                let mut to_set: Option<(Change, u64, u32)> = None;
                for c in cmds {
                    match c {
                        Cmd::Quit => return,
                        Cmd::ChangeMouse(to, id, n) => {
                            let to = to_set.filter(|t| t.1 == id).map_or(to, |t| t.0.then(to));
                            to_set = Some((to, id, n));
                        }
                        Cmd::MouseOnCard(on) => {
                            on_card = on;
                            if on {
                                found = false;
                            }
                            settle = 0;
                        }
                        Cmd::Watch(k) => watch = k,
                        Cmd::DevicesChanged => {
                            relist = true;
                            relist_bt = true;
                            relist_again = true;
                            xinput_due = true;
                            settle = if on_card { SETTLE_ROUNDS } else { 0 };
                        }
                        // The flyout or card opened: refresh HID/INI and probe XInput (reusing
                        // cached Bluetooth enumerators unless stale/failed).
                        Cmd::ReadNow => {
                            relist = true;
                            xinput_due = true;
                        }
                    }
                }
                if let Some((to, id, n)) = to_set {
                    if relist {
                        relist = false;
                        present.refresh(relist_bt);
                        relist_bt = false;
                        listed = std::time::Instant::now();
                        let now = read_mouse(&present, &mut which);
                        found = matches!(now, MouseSeen::Is(_));
                        if found {
                            lost = false;
                            settle = 0;
                        } else {
                            lost |= now == MouseSeen::Gone;
                        }
                        if settle == 0 || found {
                            mouse(now, changed);
                        }
                    }
                    changed = n;
                    mouse(change_mouse(which.as_deref(), id, to), n);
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
