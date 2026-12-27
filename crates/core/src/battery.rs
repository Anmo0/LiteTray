//! Battery protocols for the Tracked Devices (pure parsing) and the low-battery alert rule.
//! Sources (protocol facts only; GPL code is not copied): OpenRazer (Razer report layout),
//! Solaar (Logitech HID++ 2.0), HeadsetControl (SteelSeries, HyperX and Corsair headsets),
//! the DualShock 4 report layout documented by the Linux hid-sony driver.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reading {
    pub percent: u8,
    pub charging: bool,
}

// ---------- Razer (90-byte feature report) ----------

pub const RAZER_REPORT_LEN: usize = 90;

/// A Razer request: status 0, transaction id, data size, command class/id, args, CRC.
/// CRC is the XOR of bytes 2..=87.
pub fn razer_request(transaction_id: u8, class: u8, id: u8, data_size: u8) -> [u8; RAZER_REPORT_LEN] {
    razer_request_with(transaction_id, class, id, data_size, &[])
}

/// The same with arguments (at most 80 bytes).
fn razer_request_with(transaction_id: u8, class: u8, id: u8, data_size: u8, args: &[u8]) -> [u8; RAZER_REPORT_LEN] {
    let mut r = [0u8; RAZER_REPORT_LEN];
    r[1] = transaction_id;
    r[5] = data_size;
    r[6] = class;
    r[7] = id;
    r[8..8 + args.len()].copy_from_slice(args);
    r[88] = r[2..88].iter().fold(0, |a, b| a ^ b);
    r
}

/// The DPI LiteTray sets: the range of the Viper V3 Pro's sensor. A mouse that stops earlier
/// refuses or caps it, and the value read back afterwards is the one shown.
pub const DPI_MIN: u16 = 100;
pub const DPI_MAX: u16 = 35_000;

/// "Get DPI" (0x04, 0x85): what the mouse uses now.
pub fn razer_dpi_request(transaction_id: u8) -> [u8; RAZER_REPORT_LEN] {
    razer_request_with(transaction_id, 0x04, 0x85, 0x07, &[0])
}

/// The horizontal DPI from its reply.
pub fn razer_dpi(reply: &[u8]) -> Option<u16> {
    razer_ok(reply, 0x04, 0x85).then(|| u16::from_be_bytes([reply[9], reply[10]])).filter(|d| *d > 0)
}

/// "Set DPI" (0x04, 0x05), both directions alike, kept in the mouse's own memory.
pub fn razer_set_dpi_request(transaction_id: u8, dpi: u16) -> [u8; RAZER_REPORT_LEN] {
    let [h, l] = dpi.to_be_bytes();
    razer_request_with(transaction_id, 0x04, 0x05, 0x07, &[1, h, l, h, l, 0, 0])
}

pub fn razer_dpi_was_set(reply: &[u8]) -> bool {
    razer_ok(reply, 0x04, 0x05)
}

pub fn razer_stages_were_set(reply: &[u8]) -> bool {
    razer_ok(reply, 0x04, 0x06)
}

/// Whether this is the mouse's word on `request`, a refusal included. Not one, and worth asking
/// again: nothing yet (0), busy (1), out of reach (4), or the reply to another program's request
/// (Synapse asks the same mouse, and there is one reply for all).
pub fn razer_answers(request: &[u8], reply: &[u8]) -> bool {
    reply.len() >= RAZER_REPORT_LEN && !matches!(reply[0], 0x00 | 0x01 | 0x04) && reply[6..8] == request[6..8]
}

/// "Get DPI stages" (0x04, 0x86): the steps the mouse's own DPI button goes through, as stored.
pub fn razer_stages_request(transaction_id: u8) -> [u8; RAZER_REPORT_LEN] {
    razer_request_with(transaction_id, 0x04, 0x86, 0x26, &[1])
}

/// "Set DPI stages" (0x04, 0x06) from the stages' reply: the same steps with the active one at
/// `dpi`, or the mouse would go back to that step's old value. None when the reply names no
/// active step (then the steps are left alone).
pub fn razer_stages_with(transaction_id: u8, reply: &[u8], dpi: u16) -> Option<[u8; RAZER_REPORT_LEN]> {
    if !razer_ok(reply, 0x04, 0x86) {
        return None;
    }
    // Store, active step, count, then 7 bytes a step: its number, x, y, two spare.
    let mut args = reply[8..8 + 0x26].to_vec();
    // The active step counts from 1. Its place is what counts: OpenRazer numbers steps from 0.
    let (active, count) = (args[1] as usize, args[2] as usize);
    if !(1..=5).contains(&count) || !(1..=count).contains(&active) {
        return None;
    }
    let at = 3 + (active - 1) * 7;
    let [h, l] = dpi.to_be_bytes();
    args[0] = 1;
    args[at + 1..at + 5].copy_from_slice(&[h, l, h, l]);
    Some(razer_request_with(transaction_id, 0x04, 0x06, 0x26, &args))
}

/// The polling rates of a mouse with the fast command, and of the older ones.
pub const RATES: [u16; 6] = [125, 500, 1000, 2000, 4000, 8000];
pub const OLD_RATES: [u16; 3] = [125, 500, 1000];

/// "Get polling rate": the fast command (0x00, 0xC0) of mice that go past 1000 Hz, or the older
/// one (0x00, 0x85).
pub fn razer_rate_request(transaction_id: u8, fast: bool) -> [u8; RAZER_REPORT_LEN] {
    razer_request_with(transaction_id, 0x00, if fast { 0xC0 } else { 0x85 }, 0x01, &[0])
}

/// Times a second, from its reply: the mouse says how many 8000ths (fast) or 1000ths it waits.
pub fn razer_rate(reply: &[u8], fast: bool) -> Option<u16> {
    let (id, at, of) = if fast { (0xC0, 9, 8000) } else { (0x85, 8, 1000) };
    razer_ok(reply, 0x00, id).then(|| of / (reply[at].max(1) as u16)).filter(|_| reply[at] > 0)
}

/// "Set polling rate". The fast command goes out twice, for both of the mouse's rates (OpenRazer
/// does the same). Empty for a rate that command doesn't have.
pub fn razer_set_rate_requests(transaction_id: u8, fast: bool, hz: u16) -> Vec<[u8; RAZER_REPORT_LEN]> {
    match fast {
        true if RATES.contains(&hz) => (0..2).map(|which| razer_request_with(transaction_id, 0x00, 0x40, 0x02, &[which, (8000 / hz) as u8])).collect(),
        false if OLD_RATES.contains(&hz) => vec![razer_request_with(transaction_id, 0x00, 0x05, 0x01, &[(1000 / hz) as u8])],
        _ => Vec::new(),
    }
}

/// One press of the card's - or + : to the next multiple of 50, within the range.
pub fn dpi_step(dpi: u16, up: bool) -> u16 {
    let next = if up { (dpi / 50 + 1).saturating_mul(50) } else { (dpi.max(1) - 1) / 50 * 50 };
    next.clamp(DPI_MIN, DPI_MAX)
}

/// What was typed as a DPI, in Latin or Arabic digits. None for anything that isn't a number in
/// the range: a slip of the finger must not send the pointer flying at the highest DPI.
pub fn dpi_typed(text: &str) -> Option<u16> {
    let digit = |c: char| match c {
        '\u{660}'..='\u{669}' => char::from_digit(c as u32 - 0x660, 10),
        c => c.is_ascii_digit().then_some(c),
    };
    let n: String = text.trim().chars().map(digit).collect::<Option<_>>()?;
    let n: u32 = n.parse().ok()?;
    (DPI_MIN as u32..=DPI_MAX as u32).contains(&n).then_some(n as u16)
}

fn razer_ok(reply: &[u8], class: u8, id: u8) -> bool {
    reply.len() >= RAZER_REPORT_LEN && reply[0] == 0x02 && reply[6] == class && reply[7] == id
}

/// Battery from a "get battery level" (0x07, 0x80) reply: arg[1] is 0..=255.
/// None if the reply isn't a successful answer to that command.
pub fn razer_battery(reply: &[u8]) -> Option<u8> {
    razer_ok(reply, 0x07, 0x80).then(|| ((reply[9] as u32 * 100 + 127) / 255) as u8)
}

/// Charging flag from a "get charging status" (0x07, 0x84) reply.
pub fn razer_charging(reply: &[u8]) -> Option<bool> {
    razer_ok(reply, 0x07, 0x84).then(|| reply[9] != 0)
}

// ---------- SteelSeries Arctis Nova 7 ----------

/// Status request written to the headset's vendor interface.
pub const NOVA7_REQUEST: [u8; 2] = [0x00, 0xB0];

/// Reply: byte 2 = level 0..=4, byte 3 = 0 offline, 1 charging, 3 online.
pub fn nova7_battery(reply: &[u8]) -> Option<Reading> {
    let (&level, &state) = (reply.get(2)?, reply.get(3)?);
    if state == 0 || level > 4 {
        return None;
    }
    Some(Reading { percent: level * 25, charging: state == 1 })
}

/// Arctis Nova 7 with dongle 1038:22A1 (newer firmware), seen on the owner's PC:
/// reply (report ID stripped) `b0 02 3a 00 64 64 ...`. Byte 1 = state (0 offline,
/// 1 charging, 2 on battery), byte 2 = percent 0..=100.
pub fn nova7_22a1_battery(reply: &[u8]) -> Option<Reading> {
    let (&tag, &state, &pct) = (reply.first()?, reply.get(1)?, reply.get(2)?);
    if tag != 0xB0 || state == 0 || pct > 100 {
        return None;
    }
    Some(Reading { percent: pct, charging: state == 1 })
}

// ---------- Logitech HID++ 2.0 (mice, keyboards, Logitech G headsets) ----------
// Facts from the HID++ 2.0 documentation as implemented by Solaar: a long report is
// 0x11, device index, feature index, (function << 4 | software id), 16 parameter bytes.
// Feature index 0 is the root feature; its function 0 maps a feature ID to an index.

pub const HIDPP_LONG: u8 = 0x11;
pub const HIDPP_LONG_LEN: usize = 20;
/// Our software ID, so replies to us are told apart from G HUB (0x0D), Solaar (0x0B),
/// OpenRGB (0x07), LGSTrayEx (0x0A) and the firmware's own (0x0F).
pub const HIDPP_SW_ID: u8 = 0x09;
/// Device index for a device connected directly (cable or Bluetooth), not through a receiver.
pub const HIDPP_DIRECT: u8 = 0xFF;

pub const FEAT_DEVICE_NAME: u16 = 0x0005;
pub const FEAT_BATTERY_STATUS: u16 = 0x1000;
pub const FEAT_BATTERY_VOLTAGE: u16 = 0x1001;
pub const FEAT_UNIFIED_BATTERY: u16 = 0x1004;
pub const FEAT_ADC_MEASUREMENT: u16 = 0x1F20;

/// The battery features, best first.
pub const LOGI_BATTERY_FEATURES: [u16; 4] = [FEAT_UNIFIED_BATTERY, FEAT_BATTERY_STATUS, FEAT_BATTERY_VOLTAGE, FEAT_ADC_MEASUREMENT];

pub fn hidpp_request(device: u8, feature_index: u8, function: u8, params: &[u8]) -> [u8; HIDPP_LONG_LEN] {
    let mut r = [0u8; HIDPP_LONG_LEN];
    r[0] = HIDPP_LONG;
    r[1] = device;
    r[2] = feature_index;
    r[3] = (function << 4) | HIDPP_SW_ID;
    let n = params.len().min(16);
    r[4..4 + n].copy_from_slice(&params[..n]);
    r
}

#[derive(Debug, PartialEq)]
pub enum HidppReply<'a> {
    /// The answer to our request: its parameter bytes.
    Answer(&'a [u8]),
    /// The device refused it (unknown feature, device off, slot empty).
    Error,
    /// Something else (a notification, another program's reply): keep reading.
    Other,
}

/// Matches a report (report ID first) against the request it may answer.
pub fn hidpp_match(reply: &[u8], device: u8, feature_index: u8, function: u8) -> HidppReply<'_> {
    if reply.len() < 5 || !(reply[0] == 0x10 || reply[0] == 0x11) {
        return HidppReply::Other;
    }
    // A Bluetooth device may answer a 0xFF request as device 0x00.
    if reply[1] != device && reply[1] != device ^ 0xFF {
        return HidppReply::Other;
    }
    let call = (function << 4) | HIDPP_SW_ID;
    // HID++ 2.0 error (0xFF) and HID++ 1.0 error (0x8F, short report) echo the request.
    if (reply[2] == 0xFF || reply[2] == 0x8F) && reply[3] == feature_index && reply[4] == call {
        return HidppReply::Error;
    }
    if reply[2] == feature_index && reply[3] == call {
        return HidppReply::Answer(&reply[4..]);
    }
    HidppReply::Other
}

/// Percent from a Li-ion cell voltage (the curve Solaar uses for HID++ voltage reports).
pub fn logi_voltage_percent(mv: u16) -> u8 {
    const CURVE: [(u16, u8); 13] =
        [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3579, 2), (3500, 0)];
    if mv >= CURVE[0].0 {
        return 100;
    }
    for w in CURVE.windows(2) {
        let ((vh, ph), (vl, pl)) = (w[0], w[1]);
        if mv >= vl {
            let p = pl as u32 + (ph - pl) as u32 * (mv - vl) as u32 / (vh - vl) as u32;
            return p as u8;
        }
    }
    0
}

/// The battery reading from the answer to `feature`'s read function (see `logi_battery_function`).
/// None when the device has no level to give (a headset switched off, an unknown status).
pub fn logi_battery(feature: u16, p: &[u8]) -> Option<Reading> {
    match feature {
        // Unified battery, GetStatus: percent (0 = unsupported), level flags, charging state.
        FEAT_UNIFIED_BATTERY => {
            let (&pct, &flags, &state) = (p.first()?, p.get(1)?, p.get(2)?);
            let percent = if pct > 0 && pct <= 100 {
                pct
            } else if flags & 8 != 0 {
                100
            } else if flags & 4 != 0 {
                50
            } else if flags & 2 != 0 {
                20
            } else if flags & 1 != 0 {
                5
            } else {
                return None;
            };
            // 0 discharging, 1 charging, 2 charging slowly, 3 full, 4 error.
            Some(Reading { percent, charging: matches!(state, 1..=3) })
        }
        // Battery status: level, next level, status (1 recharging, 2 almost full, 3 full, 4 slow).
        FEAT_BATTERY_STATUS => {
            let (&level, &status) = (p.first()?, p.get(2)?);
            (level > 0 && level <= 100).then_some(Reading { percent: level, charging: matches!(status, 1..=4) })
        }
        // Battery voltage: millivolts (big-endian), flags (bit 7 = on external power).
        FEAT_BATTERY_VOLTAGE => {
            let mv = u16::from_be_bytes([*p.first()?, *p.get(1)?]);
            let flags = *p.get(2)?;
            (mv > 0).then(|| Reading { percent: logi_voltage_percent(mv), charging: flags & 0x80 != 0 })
        }
        // ADC measurement (G headsets): millivolts, flags (bit 0 = valid, bit 1 = charging).
        FEAT_ADC_MEASUREMENT => {
            let mv = u16::from_be_bytes([*p.first()?, *p.get(1)?]);
            let flags = *p.get(2)?;
            (flags & 1 != 0 && mv > 0).then(|| Reading { percent: logi_voltage_percent(mv), charging: flags & 2 != 0 })
        }
        _ => None,
    }
}

/// Which function of a battery feature reads the level (unified battery: GetStatus = 1).
pub fn logi_battery_function(feature: u16) -> u8 {
    if feature == FEAT_UNIFIED_BATTERY {
        1
    } else {
        0
    }
}

// ---------- Wireless headsets (SteelSeries, HyperX, Corsair) ----------
// Facts from HeadsetControl's device notes (request bytes, reply layout). None of these were
// checked on hardware here except the Arctis Nova 7 above.

/// How to ask a headset for its battery and read the answer.
pub struct HeadsetProto {
    pub vid: u16,
    pub pids: &'static [u16],
    /// The vendor collection to talk to; None = the first vendor-defined one that takes output.
    pub usage: Option<(u16, u16)>,
    /// Written as an output report; byte 0 is the report ID.
    pub request: &'static [u8],
    /// Second request for the charging state, if the level reply doesn't carry it.
    pub charging_request: Option<&'static [u8]>,
    pub decode: Decode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decode {
    /// Level byte is already a percentage, no charging state.
    Percent { at: usize },
    /// Arctis 1 / 7X / 7P: byte 2 = 1 when the headset is off, byte 3 = percent.
    Arctis1,
    /// Arctis 9: byte 3 = level 0x64..=0x9A, byte 4 = 1 charging.
    Arctis9,
    /// Arctis 7+: byte 1 = 1 when off, byte 2 = level 0..=4, byte 3 = 1 charging.
    Arctis7Plus,
    /// Nova 5 / Nova 3P: byte 1 = 2 when off, byte 3 = percent, byte 4 = 1 charging.
    Nova5,
    /// Nova Pro Wireless: byte 6 = level 0..=8, byte 15 = 1 off, 2 charging.
    NovaPro,
    /// HyperX Cloud II Wireless: header 06 FF BB 02, byte 7 = percent; charging reply byte 4 = 1.
    CloudII,
    /// HyperX Cloud Alpha Wireless: header 21 BB 0B, byte 3 = percent; charging reply byte 3 = 1.
    CloudAlpha,
    /// Corsair Void family: byte 2 = percent (bit 7 = mic up), byte 4 = 0 off, 4/5 charging.
    CorsairVoid,
}

/// Decodes a level reply (report ID first, a leading 0 for unnumbered reports already removed).
/// None = not our answer, or the headset is off.
pub fn headset_battery(d: Decode, r: &[u8]) -> Option<Reading> {
    let at = |i: usize| r.get(i).copied();
    let scale = |v: u8, lo: u8, hi: u8| -> u8 { ((v.clamp(lo, hi) - lo) as u32 * 100 / (hi - lo) as u32) as u8 };
    let reading = match d {
        Decode::Percent { at: i } => Reading { percent: at(i)?, charging: false },
        Decode::Arctis1 => {
            if at(2)? == 0x01 {
                return None;
            }
            Reading { percent: at(3)?, charging: false }
        }
        Decode::Arctis9 => Reading { percent: scale(at(3)?, 0x64, 0x9A), charging: at(4)? == 1 },
        Decode::Arctis7Plus => {
            if at(1)? == 0x01 || at(2)? > 4 {
                return None;
            }
            Reading { percent: at(2)? * 25, charging: at(3)? == 1 }
        }
        Decode::Nova5 => {
            if at(1)? == 0x02 {
                return None;
            }
            Reading { percent: at(3)?, charging: at(4)? == 1 }
        }
        Decode::NovaPro => {
            let state = at(15)?;
            if state == 0x01 || at(6)? > 8 {
                return None;
            }
            Reading { percent: scale(at(6)?, 0, 8), charging: state == 0x02 }
        }
        Decode::CloudII => {
            if r.get(..4)? != [0x06, 0xFF, 0xBB, 0x02] {
                return None;
            }
            Reading { percent: at(7)?, charging: false }
        }
        Decode::CloudAlpha => {
            if r.get(..3)? != [0x21, 0xBB, 0x0B] {
                return None;
            }
            Reading { percent: at(3)?, charging: false }
        }
        Decode::CorsairVoid => {
            let state = at(4)?;
            if state == 0 || !matches!(state, 1 | 2 | 4 | 5) {
                return None;
            }
            Reading { percent: at(2)? & 0x7F, charging: state == 4 || state == 5 }
        }
    };
    (reading.percent <= 100).then_some(reading)
}

/// The charging flag from the answer to `charging_request`.
pub fn headset_charging(d: Decode, r: &[u8]) -> Option<bool> {
    match d {
        Decode::CloudII => (r.get(..4)? == [0x06, 0xFF, 0xBB, 0x03]).then(|| r.get(4) == Some(&1)),
        Decode::CloudAlpha => (r.get(..3)? == [0x21, 0xBB, 0x0C]).then(|| r.get(3) == Some(&1)),
        _ => None,
    }
}

const STEELSERIES: u16 = 0x1038;
const HYPERX_HP: u16 = 0x03F0;
const CORSAIR: u16 = 0x1B1C;

/// Headsets read by a request/reply on their vendor interface. The Arctis Nova 7 (on the
/// owner's PC) keeps its own code; Razer and Logitech use their own protocols above.
pub const HEADSETS: &[HeadsetProto] = &[
    // Arctis 7, 7 2019, Pro 2019, Pro GameDAC.
    HeadsetProto { vid: STEELSERIES, pids: &[0x1260, 0x12AD, 0x1252, 0x1280], usage: Some((0xFF43, 0x0202)), request: &[0x06, 0x18], charging_request: None, decode: Decode::Percent { at: 2 } },
    // Arctis 1, 1 Xbox, 7X, 7P.
    HeadsetProto { vid: STEELSERIES, pids: &[0x12B3, 0x12B6, 0x12D7, 0x12D5], usage: Some((0xFF43, 0x0202)), request: &[0x06, 0x12], charging_request: None, decode: Decode::Arctis1 },
    // Arctis 9.
    HeadsetProto { vid: STEELSERIES, pids: &[0x12C2, 0x12C4], usage: None, request: &[0x00, 0x20], charging_request: None, decode: Decode::Arctis9 },
    // Arctis 7+ (PC, PS5, Xbox, Destiny).
    HeadsetProto { vid: STEELSERIES, pids: &[0x220E, 0x2212, 0x2216, 0x2236], usage: Some((0xFFC0, 0x0001)), request: &[0x00, 0xB0], charging_request: None, decode: Decode::Arctis7Plus },
    // Arctis Nova 5 / 5X, Nova 3P / 3X Wireless.
    HeadsetProto { vid: STEELSERIES, pids: &[0x2232, 0x2253, 0x2269, 0x226D], usage: Some((0xFFC0, 0x0001)), request: &[0x00, 0xB0], charging_request: None, decode: Decode::Nova5 },
    // Arctis Nova Pro Wireless / X (base station).
    HeadsetProto { vid: STEELSERIES, pids: &[0x12E0, 0x12E5], usage: None, request: &[0x06, 0xB0], charging_request: None, decode: Decode::NovaPro },
    // HyperX Cloud II Wireless.
    HeadsetProto { vid: HYPERX_HP, pids: &[0x0696, 0x018B], usage: Some((0xFF90, 0x0303)), request: &[0x06, 0xFF, 0xBB, 0x02], charging_request: Some(&[0x06, 0xFF, 0xBB, 0x03]), decode: Decode::CloudII },
    // HyperX Cloud Alpha Wireless.
    HeadsetProto { vid: HYPERX_HP, pids: &[0x098D], usage: None, request: &[0x21, 0xBB, 0x0B], charging_request: Some(&[0x21, 0xBB, 0x0C]), decode: Decode::CloudAlpha },
    // Corsair Void (Pro, Elite, RGB), HS70 / HS75 / HS80 wireless and their relatives.
    HeadsetProto {
        vid: CORSAIR,
        pids: &[0x1B1C, 0x1B27, 0x0A14, 0x0A16, 0x0A17, 0x0A1D, 0x0A1A, 0x1B2A, 0x1B23, 0x1B29, 0x0A55, 0x0A51, 0x0A52, 0x0A38, 0x0A4F, 0x0A2B, 0x0A75, 0x0A56],
        usage: Some((0xFFC5, 0x0001)),
        request: &[0xC9, 0x64],
        charging_request: None,
        decode: Decode::CorsairVoid,
    },
];

/// The Arctis Nova 7 family: (product ID, reports a percentage rather than 0..=4).
pub const NOVA7_FAMILY: &[(u16, bool)] = &[
    (0x2202, false),
    (0x2206, false),
    (0x220A, false),
    (0x223A, false),
    (0x227A, false),
    (0x22A4, false),
    (0x22A1, true),
    (0x227E, true),
    (0x2258, true),
    (0x229E, true),
    (0x22AD, true),
    (0x22A9, true),
    (0x22A7, true),
];

// ---------- DualShock 4 ----------

/// Battery from an input report. USB: report 0x01, status byte at 30.
/// Bluetooth full report 0x11: status byte at 32. Low nibble = level, bit 4 = cable.
/// Levels are 0..=10 on battery, 0..=11 while charging (11 = full).
pub fn ds4_battery(report: &[u8]) -> Option<Reading> {
    let off = match (report.first()?, report.len()) {
        (0x01, n) if n >= 64 => 30,
        (0x11, n) if n >= 33 => 32,
        _ => return None,
    };
    let b = report[off];
    let (level, cable) = ((b & 0x0F) as u32, b & 0x10 != 0);
    let percent = if cable { (level * 100 / 11).min(100) } else { (level * 10).min(100) };
    Some(Reading { percent: percent as u8, charging: cable })
}

// ---------- low-battery alert ----------

/// The default low-battery level (owner, 2026-12-12: 10%, and the user can pick their own).
pub const LOW_PERCENT: u8 = 10;
/// The range Settings allows for the low-battery level.
pub const LOW_MIN: u8 = 5;
pub const LOW_MAX: u8 = 50;
/// Re-arm the alert only after the level climbs this far above the low level (no flapping).
pub const REARM_ABOVE: u8 = 5;

/// Whether to alert now, below `low` percent. `armed` is updated: disarmed after an alert,
/// re-armed once the level climbs back past `low + REARM_ABOVE` (a charge).
pub fn low_battery_alert(armed: &mut bool, r: Reading, low: u8) -> bool {
    let low = low.clamp(LOW_MIN, LOW_MAX);
    if r.percent > low + REARM_ABOVE {
        *armed = true;
    }
    if r.charging || !*armed || r.percent >= low {
        return false;
    }
    *armed = false;
    true
}

// ---------- how often to read ----------

/// Seconds between reads while something is charging or a level just changed.
pub const FAST_READ_SECS: u64 = 15;
/// Seconds between reads once every level has held still for a while. A cable plugged in is
/// still seen at once (it is a device change, which asks for a read straight away), as are
/// the flyout and the card opening.
pub const SLOW_READ_SECS: u64 = 120;
/// Unchanged rounds in a row (a minute at the fast pace) before slowing down.
pub const STABLE_ROUNDS: u32 = 4;

/// The battery thread's pace: every 15 s while a device charges or anything changes (a level,
/// a device coming or going, a read failing), every 2 minutes once all of it has held still
/// for a minute. A full round enumerates every HID device and talks to each one, so reading
/// at the slow pace when nothing moves does an eighth of the work.
#[derive(Debug, Default)]
pub struct Pace<T> {
    last: Option<T>,
    unchanged: u32,
}

impl<T: PartialEq> Pace<T> {
    /// Takes this round's results (anything that compares, such as each device's key and
    /// level) and whether any device is charging; gives the seconds to wait before the next.
    pub fn next_wait_secs(&mut self, round: T, charging: bool) -> u64 {
        if self.last.as_ref() == Some(&round) {
            self.unchanged = self.unchanged.saturating_add(1);
        } else {
            self.unchanged = 0;
        }
        self.last = Some(round);
        if charging || self.unchanged < STABLE_ROUNDS {
            FAST_READ_SECS
        } else {
            SLOW_READ_SECS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_slows_down_once_levels_hold_still() {
        let mut p = Pace::default();
        let waits: Vec<u64> = (0..7).map(|_| p.next_wait_secs(vec![("viper", 80u8)], false)).collect();
        // First round, then four unchanged rounds (a minute) at 15 s, then 2 minutes.
        assert_eq!(waits, vec![15, 15, 15, 15, 120, 120, 120]);
    }

    #[test]
    fn pace_speeds_up_on_any_change() {
        let mut p = Pace::default();
        for _ in 0..6 {
            p.next_wait_secs(vec![("viper", 80u8)], false);
        }
        // A level dropping, a device appearing and a read failing all count as a change.
        assert_eq!(p.next_wait_secs(vec![("viper", 79u8)], false), 15);
        for _ in 0..5 {
            p.next_wait_secs(vec![("viper", 79u8)], false);
        }
        assert_eq!(p.next_wait_secs(vec![("viper", 79u8), ("nova7", 50)], false), 15);
        assert_eq!(p.next_wait_secs(vec![("nova7", 50u8)], false), 15);
    }

    #[test]
    fn pace_stays_fast_while_charging() {
        let mut p = Pace::default();
        for _ in 0..20 {
            assert_eq!(p.next_wait_secs(vec![("viper", 100u8)], true), 15);
        }
        // Unplugged at a full battery: slow again after a still minute.
        let waits: Vec<u64> = (0..6).map(|_| p.next_wait_secs(vec![("viper", 100u8)], false)).collect();
        assert_eq!(waits, vec![120; 6], "already still for a minute");
    }

    fn razer_reply(class: u8, id: u8, arg0: u8, arg1: u8, status: u8) -> Vec<u8> {
        let mut r = razer_request(0x1F, class, id, 2).to_vec();
        r[0] = status;
        r[8] = arg0;
        r[9] = arg1;
        r
    }

    #[test]
    fn razer_request_layout_and_crc() {
        let r = razer_request(0x1F, 0x07, 0x80, 0x02);
        assert_eq!(r.len(), 90);
        assert_eq!(&r[..8], &[0x00, 0x1F, 0x00, 0x00, 0x00, 0x02, 0x07, 0x80]);
        let crc = r[2..88].iter().fold(0u8, |a, b| a ^ b);
        assert_eq!(r[88], crc);
        assert_eq!(r[88], 0x02 ^ 0x07 ^ 0x80);
        assert_eq!(r[89], 0);
    }

    #[test]
    fn razer_battery_scales_255_to_100() {
        assert_eq!(razer_battery(&razer_reply(0x07, 0x80, 0, 255, 0x02)), Some(100));
        assert_eq!(razer_battery(&razer_reply(0x07, 0x80, 0, 128, 0x02)), Some(50));
        assert_eq!(razer_battery(&razer_reply(0x07, 0x80, 0, 0, 0x02)), Some(0));
    }

    #[test]
    fn razer_rejects_wrong_command_failed_status_or_short_reply() {
        assert_eq!(razer_battery(&razer_reply(0x07, 0x84, 0, 200, 0x02)), None);
        assert_eq!(razer_battery(&razer_reply(0x07, 0x80, 0, 200, 0x03)), None, "status 3 = failure");
        assert_eq!(razer_battery(&razer_reply(0x07, 0x80, 0, 200, 0x04)), None, "status 4 = timeout (asleep)");
        assert_eq!(razer_battery(&[0u8; 10]), None);
    }

    fn dpi_reply(id: u8, size: u8, args: &[u8]) -> Vec<u8> {
        let mut r = razer_request_with(0x1F, 0x04, id, size, args).to_vec();
        r[0] = 0x02;
        r
    }

    #[test]
    fn razer_dpi_is_read_and_set() {
        // What the owner's Viper V3 Pro answered (2026-12-27).
        assert_eq!(razer_dpi(&dpi_reply(0x85, 7, &[0, 0x0C, 0x80, 0x0C, 0x80])), Some(3200));
        assert_eq!(razer_dpi(&dpi_reply(0x86, 7, &[0, 0x0C, 0x80, 0x0C, 0x80])), None, "another command's reply");
        assert_eq!(razer_dpi(&[2; 10]), None);
        let r = razer_set_dpi_request(0x1F, 850);
        assert_eq!(r[5..15], [7, 4, 5, 1, 0x03, 0x52, 0x03, 0x52, 0, 0]);
        assert_eq!(r[88], r[2..88].iter().fold(0, |a, b| a ^ b));
        assert!(razer_dpi_was_set(&dpi_reply(0x05, 7, &[])));
        let mut asleep = dpi_reply(0x05, 7, &[]);
        asleep[0] = 0x04;
        assert!(!razer_dpi_was_set(&asleep));
    }

    #[test]
    fn only_the_active_dpi_stage_moves() {
        let two = [1, 2, 2, 1, 0x01, 0x90, 0x01, 0x90, 0, 0, 2, 0x0C, 0x80, 0x0C, 0x80, 0, 0];
        let r = razer_stages_with(0x1F, &dpi_reply(0x86, 0x26, &two), 850).unwrap();
        assert_eq!(r[5..8], [0x26, 4, 6]);
        assert_eq!(r[8..25], [1, 2, 2, 1, 0x01, 0x90, 0x01, 0x90, 0, 0, 2, 0x03, 0x52, 0x03, 0x52, 0, 0]);
        let from_0 = [1, 1, 2, 0, 0x01, 0x90, 0x01, 0x90, 0, 0, 1, 0x0C, 0x80, 0x0C, 0x80, 0, 0];
        let r = razer_stages_with(0x1F, &dpi_reply(0x86, 0x26, &from_0), 850).unwrap();
        assert_eq!(r[8..25], [1, 1, 2, 0, 0x03, 0x52, 0x03, 0x52, 0, 0, 1, 0x0C, 0x80, 0x0C, 0x80, 0, 0], "steps numbered from 0");
        assert_eq!(razer_stages_with(0x1F, &dpi_reply(0x86, 0x26, &[1, 3, 1, 1, 0x0C, 0x80]), 850), None, "active step not listed");
        assert_eq!(razer_stages_with(0x1F, &dpi_reply(0x86, 0x26, &[1, 0, 1, 1, 0x0C, 0x80]), 850), None, "no active step");
        assert_eq!(razer_stages_with(0x1F, &dpi_reply(0x86, 0x26, &[1, 1, 9]), 850), None, "too many steps");
    }

    #[test]
    fn only_the_mouse_s_own_reply_is_an_answer() {
        let ask = razer_dpi_request(0x1F);
        let mut r = dpi_reply(0x85, 7, &[0, 0x0C, 0x80]);
        assert!(razer_answers(&ask, &r));
        r[0] = 0x05;
        assert!(razer_answers(&ask, &r), "refused is an answer");
        for status in [0x00, 0x01, 0x04] {
            r[0] = status;
            assert!(!razer_answers(&ask, &r));
        }
        assert!(!razer_answers(&ask, &razer_reply(0x07, 0x80, 0, 200, 0x02)), "a battery reply");
        assert!(!razer_answers(&ask, &[]));
    }

    #[test]
    fn razer_polling_rates() {
        let reply = |id: u8, args: &[u8]| {
            let mut r = razer_request_with(0x1F, 0x00, id, 1, args).to_vec();
            r[0] = 0x02;
            r
        };
        // The owner's Viper V3 Pro at 4000 Hz over its dongle (2026-12-27), where it refuses the
        // older command (5). On its cable it is the other way round, and stops at 1000 Hz.
        assert_eq!(razer_rate(&reply(0xC0, &[0, 0x02]), true), Some(4000));
        assert_eq!(razer_rate(&reply(0xC0, &[0, 0x40]), true), Some(125));
        assert_eq!(razer_rate(&reply(0xC0, &[0, 0]), true), None);
        assert_eq!(razer_rate(&reply(0x85, &[2]), false), Some(500));
        let mut refused = reply(0x85, &[1]);
        refused[0] = 0x05;
        assert_eq!(razer_rate(&refused, false), None);
        for hz in RATES {
            let r = razer_set_rate_requests(0x1F, true, hz);
            assert_eq!((r.len(), r[0][8], r[1][8]), (2, 0, 1));
            assert_eq!(r[0][5..8], [2, 0, 0x40]);
            assert_eq!(razer_rate(&reply(0xC0, &r[1][8..10]), true), Some(hz));
        }
        for hz in OLD_RATES {
            let r = razer_set_rate_requests(0x1F, false, hz);
            assert_eq!(razer_rate(&reply(0x85, &r[0][8..9]), false), Some(hz));
        }
        assert!(razer_set_rate_requests(0x1F, true, 3000).is_empty());
        assert!(razer_set_rate_requests(0x1F, false, 8000).is_empty());
    }

    #[test]
    fn dpi_steps_and_typing_stay_in_range() {
        assert_eq!((dpi_step(3200, true), dpi_step(3200, false)), (3250, 3150));
        assert_eq!((dpi_step(3210, true), dpi_step(3210, false)), (3250, 3200));
        assert_eq!((dpi_step(DPI_MAX, true), dpi_step(DPI_MIN, false), dpi_step(0, false)), (DPI_MAX, DPI_MIN, DPI_MIN));
        assert_eq!((dpi_typed(" 850 "), dpi_typed("٨٥٠")), (Some(850), Some(850)));
        assert_eq!((dpi_typed("100"), dpi_typed("35000")), (Some(DPI_MIN), Some(DPI_MAX)));
        assert_eq!((dpi_typed("99"), dpi_typed("35001"), dpi_typed("8001650")), (None, None, None));
        assert_eq!((dpi_typed(""), dpi_typed("fast"), dpi_typed("-800")), (None, None, None));
    }

    #[test]
    fn razer_charging_flag() {
        assert_eq!(razer_charging(&razer_reply(0x07, 0x84, 0, 1, 0x02)), Some(true));
        assert_eq!(razer_charging(&razer_reply(0x07, 0x84, 0, 0, 0x02)), Some(false));
        assert_eq!(razer_charging(&razer_reply(0x07, 0x80, 0, 1, 0x02)), None);
    }

    #[test]
    fn nova7_levels_and_states() {
        assert_eq!(nova7_battery(&[0, 0xB0, 4, 3, 0, 0, 0, 0]), Some(Reading { percent: 100, charging: false }));
        assert_eq!(nova7_battery(&[0, 0xB0, 2, 3, 0, 0, 0, 0]), Some(Reading { percent: 50, charging: false }));
        assert_eq!(nova7_battery(&[0, 0xB0, 1, 1, 0, 0, 0, 0]), Some(Reading { percent: 25, charging: true }));
        assert_eq!(nova7_battery(&[0, 0xB0, 3, 0, 0, 0, 0, 0]), None, "offline");
        assert_eq!(nova7_battery(&[0, 0xB0, 9, 3, 0, 0, 0, 0]), None, "out of range");
        assert_eq!(nova7_battery(&[0, 0xB0]), None);
    }

    #[test]
    fn nova7_22a1_percent_format_from_the_owners_headset() {
        let seen = [0xB0, 0x02, 0x3A, 0x00, 0x64, 0x64, 0x00, 0x00];
        assert_eq!(nova7_22a1_battery(&seen), Some(Reading { percent: 58, charging: false }));
        assert_eq!(nova7_22a1_battery(&[0xB0, 0x01, 0x50, 0]), Some(Reading { percent: 80, charging: true }));
        assert_eq!(nova7_22a1_battery(&[0xB0, 0x00, 0x50, 0]), None, "offline");
        assert_eq!(nova7_22a1_battery(&[0xB0, 0x02, 0xC8, 0]), None, "over 100");
        assert_eq!(nova7_22a1_battery(&[0xB1, 0x02, 0x50, 0]), None, "not a status reply");
        assert_eq!(nova7_22a1_battery(&[0xB0, 0x02]), None);
    }

    #[test]
    fn ds4_usb_and_bluetooth() {
        let mut usb = vec![0u8; 64];
        usb[0] = 0x01;
        usb[30] = 0x07; // level 7, on battery
        assert_eq!(ds4_battery(&usb), Some(Reading { percent: 70, charging: false }));
        usb[30] = 0x10 | 0x05; // cable, level 5 of 11
        assert_eq!(ds4_battery(&usb), Some(Reading { percent: 45, charging: true }));
        usb[30] = 0x10 | 0x0B;
        assert_eq!(ds4_battery(&usb), Some(Reading { percent: 100, charging: true }));

        let mut bt = vec![0u8; 78];
        bt[0] = 0x11;
        bt[32] = 0x0A;
        assert_eq!(ds4_battery(&bt), Some(Reading { percent: 100, charging: false }));
    }

    #[test]
    fn ds4_basic_bluetooth_report_has_no_battery() {
        let mut basic = vec![0u8; 10];
        basic[0] = 0x01;
        assert_eq!(ds4_battery(&basic), None);
        assert_eq!(ds4_battery(&[]), None);
    }

    #[test]
    fn alert_once_below_the_level_and_rearm_after_a_charge() {
        let r = |p, c| Reading { percent: p, charging: c };
        // The default, 10%: re-armed above 15%.
        let mut armed = true;
        assert!(!low_battery_alert(&mut armed, r(40, false), LOW_PERCENT));
        assert!(!low_battery_alert(&mut armed, r(12, false), LOW_PERCENT), "12% is above 10%");
        assert!(low_battery_alert(&mut armed, r(9, false), LOW_PERCENT));
        assert!(!low_battery_alert(&mut armed, r(7, false), LOW_PERCENT), "only once");
        assert!(!low_battery_alert(&mut armed, r(14, false), LOW_PERCENT), "not re-armed yet");
        assert!(!low_battery_alert(&mut armed, r(9, false), LOW_PERCENT));
        assert!(!low_battery_alert(&mut armed, r(25, true), LOW_PERCENT));
        assert!(low_battery_alert(&mut armed, r(8, false), LOW_PERCENT), "re-armed after climbing past 15");
        let mut armed = true;
        assert!(!low_battery_alert(&mut armed, r(5, true), LOW_PERCENT), "no alert while charging");
        // A level the user picked: 20%, re-armed above 25%.
        let mut armed = true;
        assert!(low_battery_alert(&mut armed, r(19, false), 20));
        assert!(!low_battery_alert(&mut armed, r(25, false), 20));
        assert!(!low_battery_alert(&mut armed, r(18, false), 20));
        assert!(!low_battery_alert(&mut armed, r(26, false), 20));
        assert!(low_battery_alert(&mut armed, r(19, false), 20));
        // Out of range is held to 5..=50.
        let mut armed = true;
        assert!(low_battery_alert(&mut armed, r(3, false), 0), "0 means 5");
        let mut armed2 = true;
        assert!(low_battery_alert(&mut armed2, r(49, false), 90), "90 means 50");
    }

    #[test]
    fn hidpp_request_and_reply_matching() {
        let q = hidpp_request(2, 0x00, 0, &[0x10, 0x04]);
        assert_eq!(&q[..6], &[0x11, 2, 0x00, 0x09, 0x10, 0x04]);
        let mut a = [0u8; 20];
        a[..7].copy_from_slice(&[0x11, 2, 0x00, 0x09, 0x08, 0x00, 0x02]);
        assert_eq!(hidpp_match(&a, 2, 0, 0), HidppReply::Answer(&a[4..]));
        // Another program's reply (G HUB uses software ID 0x0D) is not ours.
        a[3] = 0x0D;
        assert_eq!(hidpp_match(&a, 2, 0, 0), HidppReply::Other);
        // HID++ 2.0 error and the receiver's HID++ 1.0 error for an empty slot.
        assert_eq!(hidpp_match(&[0x11, 2, 0xFF, 0x00, 0x09, 0x05], 2, 0, 0), HidppReply::Error);
        assert_eq!(hidpp_match(&[0x10, 3, 0x8F, 0x00, 0x09, 0x09, 0x00], 3, 0, 0), HidppReply::Error);
        // A Bluetooth device answering a 0xFF request as device 0.
        assert!(matches!(hidpp_match(&[0x11, 0x00, 0x04, 0x19, 55, 0, 0], 0xFF, 4, 1), HidppReply::Answer(_)));
    }

    #[test]
    fn logitech_battery_features() {
        assert_eq!(logi_battery(FEAT_UNIFIED_BATTERY, &[62, 4, 0, 0]), Some(Reading { percent: 62, charging: false }));
        assert_eq!(logi_battery(FEAT_UNIFIED_BATTERY, &[0, 2, 1, 1]), Some(Reading { percent: 20, charging: true }), "level flags when no percentage");
        assert_eq!(logi_battery(FEAT_BATTERY_STATUS, &[90, 50, 0]), Some(Reading { percent: 90, charging: false }));
        assert_eq!(logi_battery(FEAT_BATTERY_STATUS, &[0, 0, 0]), None);
        assert_eq!(logi_battery(FEAT_BATTERY_VOLTAGE, &[0x0F, 0x1B, 0x80]), Some(Reading { percent: 61, charging: true }), "3867 mV");
        assert_eq!(logi_battery(FEAT_ADC_MEASUREMENT, &[0x0F, 0x1B, 0x00]), None, "headset off");
        assert_eq!(logi_voltage_percent(4300), 100);
        assert_eq!(logi_voltage_percent(3400), 0);
        assert_eq!(logi_voltage_percent(3811), 50);
    }

    #[test]
    fn headset_replies() {
        assert_eq!(headset_battery(Decode::Percent { at: 2 }, &[0x06, 0x18, 80]), Some(Reading { percent: 80, charging: false }));
        assert_eq!(headset_battery(Decode::Arctis1, &[0x06, 0x12, 0x01, 50]), None, "headset off");
        assert_eq!(headset_battery(Decode::Arctis9, &[0x00, 0x20, 0, 0x9A, 1]), Some(Reading { percent: 100, charging: true }));
        assert_eq!(headset_battery(Decode::Arctis7Plus, &[0xB0, 0x03, 2, 0]), Some(Reading { percent: 50, charging: false }));
        assert_eq!(headset_battery(Decode::Nova5, &[0xB0, 0x02, 0, 70, 0]), None, "headset off");
        let mut pro = [0u8; 16];
        pro[6] = 4;
        pro[15] = 0x08;
        assert_eq!(headset_battery(Decode::NovaPro, &pro), Some(Reading { percent: 50, charging: false }));
        assert_eq!(headset_battery(Decode::CloudII, &[0x06, 0xFF, 0xBB, 0x02, 0, 0, 0, 77]), Some(Reading { percent: 77, charging: false }));
        assert_eq!(headset_battery(Decode::CloudII, &[0x06, 0xFF, 0xBB, 0x07, 0, 0, 0, 77]), None, "another command's reply");
        assert_eq!(headset_charging(Decode::CloudII, &[0x06, 0xFF, 0xBB, 0x03, 1]), Some(true));
        assert_eq!(headset_battery(Decode::CorsairVoid, &[0x64, 0, 0x80 | 45, 0, 5]), Some(Reading { percent: 45, charging: true }), "mic-up bit cleared");
        assert_eq!(headset_battery(Decode::CorsairVoid, &[0x64, 0, 45, 0, 0]), None, "receiver without headset");
    }
}
