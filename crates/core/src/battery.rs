//! Battery protocols for the Tracked Devices (pure parsing) and the low-battery alert rule.
//! Sources: OpenRazer (Razer report layout), HeadsetControl (SteelSeries Arctis Nova 7),
//! the DualShock 4 report layout documented by the Linux hid-sony driver.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub percent: u8,
    pub charging: bool,
}

// ---------- Razer (90-byte feature report) ----------

pub const RAZER_REPORT_LEN: usize = 90;

/// A Razer request: status 0, transaction id, data size, command class/id, args, CRC.
/// CRC is the XOR of bytes 2..=87.
pub fn razer_request(transaction_id: u8, class: u8, id: u8, data_size: u8) -> [u8; RAZER_REPORT_LEN] {
    let mut r = [0u8; RAZER_REPORT_LEN];
    r[1] = transaction_id;
    r[5] = data_size;
    r[6] = class;
    r[7] = id;
    r[88] = r[2..88].iter().fold(0, |a, b| a ^ b);
    r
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

pub const LOW_PERCENT: u8 = 15;
/// Re-arm the alert only after the level climbs back above this (no flapping at 15%).
pub const REARM_PERCENT: u8 = 20;

/// Whether to alert now. `armed` is updated: disarmed after an alert, re-armed on charge.
pub fn low_battery_alert(armed: &mut bool, r: Reading) -> bool {
    if r.percent > REARM_PERCENT {
        *armed = true;
    }
    if r.charging || !*armed || r.percent >= LOW_PERCENT {
        return false;
    }
    *armed = false;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn alert_once_below_15_and_rearm_above_20() {
        let mut armed = true;
        let r = |p, c| Reading { percent: p, charging: c };
        assert!(!low_battery_alert(&mut armed, r(40, false)));
        assert!(low_battery_alert(&mut armed, r(14, false)));
        assert!(!low_battery_alert(&mut armed, r(12, false)), "only once");
        assert!(!low_battery_alert(&mut armed, r(18, false)), "not re-armed yet");
        assert!(!low_battery_alert(&mut armed, r(14, false)));
        assert!(!low_battery_alert(&mut armed, r(25, true)));
        assert!(low_battery_alert(&mut armed, r(10, false)), "re-armed after climbing past 20");
        let mut armed = true;
        assert!(!low_battery_alert(&mut armed, r(5, true)), "no alert while charging");
    }
}
