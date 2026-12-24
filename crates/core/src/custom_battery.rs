//! batteries.ini: extra battery devices the user (or their AI) describes, so LiteTray can read a
//! USB device it doesn't know yet. Each entry says which HID interface to ask, what request to
//! send and where the level sits in the reply. Pure parsing and decoding; hid.rs does the I/O.

use crate::battery::Reading;

/// The file's name in LiteTray's settings folder (%APPDATA%\LiteTray).
pub const FILE_NAME: &str = "batteries.ini";

/// At most this many entries are read, so a runaway file can't slow the battery thread.
pub const MAX_DEVICES: usize = 16;
/// Longest request accepted (a full-speed HID report is 64 bytes plus the report ID).
pub const MAX_REQUEST: usize = 65;

/// The format, for the file's own header and the AI prompt. Keep in step with `parse`.
pub const FORMAT: &str = "\
; One [section] per device. The section name is what LiteTray shows.
; Numbers are hex unless noted; byte lists are hex bytes separated by spaces.
; Lines starting with ; or # are comments.
;
; [Device name]
; vid = 1038                 vendor ID (hex, required)
; pid = 12AD                 product ID (hex, required)
; kind = headset             mouse, keyboard, headset, controller or other (optional)
; interface = FF43:0202      usage page:usage of the HID collection to talk to (optional;
;                            default: the first vendor-defined collection, page FF00 or above)
; send = output              output (written as an output report, reply read as an input
;                            report) or feature (set feature report, then get feature report)
; request = 06 18            bytes to send; the first byte is the report ID (00 if the device
;                            has no numbered reports), as in hidapi's hid_write
; reply_starts = 06 18       optional: only a reply starting with these bytes is the answer
; percent_at = 2             position of the level byte in the reply (decimal, from 0)
; percent_min = 0            optional: raw value that means 0 % (hex, default 00)
; percent_max = 64           optional: raw value that means 100 % (hex, default 64 = 100)
; charging_at = 3            optional: position of the charging byte (decimal)
; charging_values = 01       optional: values there that mean charging (default 01)
; off_at = 1                 optional: position of a byte that says the device is off (decimal)
; off_values = 01            optional: values there that mean off or asleep
;
; Reply positions count like hidapi's hid_read on Windows: with numbered reports byte 0 is the
; report ID; when the first byte is 00 (no numbered reports) it is dropped first.
; LiteTray reads this file when the battery flyout opens and when a device is plugged in.";

#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    /// As written: mouse, keyboard, headset, controller or other.
    pub kind: String,
    pub interface: Option<(u16, u16)>,
    pub feature: bool,
    pub request: Vec<u8>,
    pub reply_starts: Vec<u8>,
    pub percent_at: usize,
    pub percent_min: u8,
    pub percent_max: u8,
    pub charging_at: Option<usize>,
    pub charging_values: Vec<u8>,
    pub off_at: Option<usize>,
    pub off_values: Vec<u8>,
}

impl Custom {
    fn new(name: String) -> Self {
        Custom {
            name,
            vid: 0,
            pid: 0,
            kind: "other".into(),
            interface: None,
            feature: false,
            request: Vec::new(),
            reply_starts: Vec::new(),
            percent_at: usize::MAX,
            percent_min: 0,
            percent_max: 100,
            charging_at: None,
            charging_values: vec![1],
            off_at: None,
            off_values: Vec::new(),
        }
    }

    /// Reads a reply (a leading 00 report ID already dropped). None = not the answer, the device
    /// is off, or the level is out of the range the entry gives.
    pub fn decode(&self, r: &[u8]) -> Option<Reading> {
        if !r.starts_with(&self.reply_starts) {
            return None;
        }
        if let Some(at) = self.off_at {
            if self.off_values.contains(r.get(at)?) {
                return None;
            }
        }
        let raw = *r.get(self.percent_at)?;
        if raw < self.percent_min || raw > self.percent_max {
            return None;
        }
        let percent = ((raw - self.percent_min) as u32 * 100 / (self.percent_max - self.percent_min) as u32) as u8;
        let charging = match self.charging_at {
            Some(at) => r.get(at).is_some_and(|b| self.charging_values.contains(b)),
            None => false,
        };
        Some(Reading { percent, charging })
    }

    fn check(&self) -> Result<(), String> {
        if self.vid == 0 || self.pid == 0 {
            return Err("needs vid and pid".into());
        }
        if self.request.is_empty() {
            return Err("needs request".into());
        }
        if self.percent_at == usize::MAX {
            return Err("needs percent_at".into());
        }
        if self.percent_max <= self.percent_min {
            return Err("percent_max must be above percent_min".into());
        }
        Ok(())
    }
}

fn hex16(v: &str) -> Option<u16> {
    u16::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

fn hex8(v: &str) -> Option<u8> {
    u8::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

fn bytes(v: &str) -> Option<Vec<u8>> {
    v.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(hex8).collect()
}

/// The entries that read cleanly, and one message per problem ("line 7: ...").
/// An entry with a problem is left out; the rest still work.
pub fn parse(text: &str) -> (Vec<Custom>, Vec<String>) {
    let mut out: Vec<Custom> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut cur: Option<(usize, Custom, bool)> = None; // (header line, entry, has an error)
    let finish = |cur: &mut Option<(usize, Custom, bool)>, out: &mut Vec<Custom>, errors: &mut Vec<String>| {
        if let Some((line, c, bad)) = cur.take() {
            if bad {
                return;
            }
            match c.check() {
                Ok(()) if out.len() < MAX_DEVICES => out.push(c),
                Ok(()) => errors.push(format!("line {line}: more than {MAX_DEVICES} devices, the rest are skipped")),
                Err(e) => errors.push(format!("line {line} [{}]: {e}", c.name)),
            }
        }
    };
    for (n, raw) in text.lines().enumerate() {
        let n = n + 1;
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            finish(&mut cur, &mut out, &mut errors);
            let name = name.trim();
            if name.is_empty() {
                errors.push(format!("line {n}: a device needs a name between [ ]"));
                cur = Some((n, Custom::new(String::new()), true));
            } else {
                cur = Some((n, Custom::new(name.chars().take(48).collect()), false));
            }
            continue;
        }
        let Some((_, c, bad)) = cur.as_mut() else {
            errors.push(format!("line {n}: settings must come after a [Device name] line"));
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            errors.push(format!("line {n}: expected key = value"));
            *bad = true;
            continue;
        };
        // A comment after the value.
        let value = value.split(" ;").next().unwrap_or("").split(" #").next().unwrap_or("").trim();
        let key = key.trim().to_ascii_lowercase();
        let ok = match key.as_str() {
            "vid" => hex16(value).map(|v| c.vid = v).is_some(),
            "pid" => hex16(value).map(|v| c.pid = v).is_some(),
            "kind" => {
                let k = value.to_ascii_lowercase();
                let known = ["mouse", "keyboard", "headset", "controller", "other"].contains(&k.as_str());
                if known {
                    c.kind = k;
                }
                known
            }
            "interface" => value.split_once(':').and_then(|(p, u)| Some((hex16(p.trim())?, hex16(u.trim())?))).map(|v| c.interface = Some(v)).is_some(),
            "send" => match value.to_ascii_lowercase().as_str() {
                "output" => {
                    c.feature = false;
                    true
                }
                "feature" => {
                    c.feature = true;
                    true
                }
                _ => false,
            },
            "request" => bytes(value).filter(|b| !b.is_empty() && b.len() <= MAX_REQUEST).map(|b| c.request = b).is_some(),
            "reply_starts" => bytes(value).filter(|b| b.len() <= MAX_REQUEST).map(|b| c.reply_starts = b).is_some(),
            "percent_at" => value.parse::<usize>().ok().filter(|v| *v < 256).map(|v| c.percent_at = v).is_some(),
            "percent_min" => hex8(value).map(|v| c.percent_min = v).is_some(),
            "percent_max" => hex8(value).map(|v| c.percent_max = v).is_some(),
            "charging_at" => value.parse::<usize>().ok().filter(|v| *v < 256).map(|v| c.charging_at = Some(v)).is_some(),
            "charging_values" => bytes(value).filter(|b| !b.is_empty()).map(|b| c.charging_values = b).is_some(),
            "off_at" => value.parse::<usize>().ok().filter(|v| *v < 256).map(|v| c.off_at = Some(v)).is_some(),
            "off_values" => bytes(value).filter(|b| !b.is_empty()).map(|b| c.off_values = b).is_some(),
            _ => {
                errors.push(format!("line {n}: unknown setting \"{key}\""));
                *bad = true;
                continue;
            }
        };
        if !ok {
            errors.push(format!("line {n}: can't read {key} = {value}"));
            *bad = true;
        }
    }
    finish(&mut cur, &mut out, &mut errors);
    (out, errors)
}

/// One line for the Batteries page about the file.
pub fn summary(found: bool, devices: usize, errors: &[String]) -> String {
    use crate::lang::fill;
    match (found, devices, errors.first()) {
        (false, _, _) => String::new(),
        (true, _, Some(e)) => format!("{FILE_NAME}: {e}"),
        (true, 0, None) => fill("{} has no devices yet.", &[&FILE_NAME]),
        (true, 1, None) => fill("{}: 1 device added.", &[&FILE_NAME]),
        (true, n, None) => fill("{0}: {1} devices added.", &[&FILE_NAME, &n]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\u{feff}; my devices
[Arctis 7]
vid = 1038
pid = 12AD
kind = headset
interface = FF43:0202
request = 06 18
reply_starts = 06 18
percent_at = 2

[Odd Mouse]
vid = 0x1234
pid = ABCD
send = feature
request = 05 00 00
percent_at = 3
percent_min = 0
percent_max = 0A   ; ten steps
charging_at = 4
charging_values = 01 02
off_at = 1
off_values = 00
";

    #[test]
    fn reads_both_entries() {
        let (d, e) = parse(SAMPLE);
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].name, "Arctis 7");
        assert_eq!((d[0].vid, d[0].pid), (0x1038, 0x12AD));
        assert_eq!(d[0].kind, "headset");
        assert_eq!(d[0].interface, Some((0xFF43, 0x0202)));
        assert!(!d[0].feature);
        assert_eq!(d[0].request, vec![0x06, 0x18]);
        assert_eq!(d[1].name, "Odd Mouse");
        assert_eq!(d[1].vid, 0x1234);
        assert!(d[1].feature);
        assert_eq!(d[1].percent_max, 10);
        assert_eq!(d[1].charging_values, vec![1, 2]);
    }

    #[test]
    fn decodes_level_charging_and_off() {
        let (d, _) = parse(SAMPLE);
        assert_eq!(d[0].decode(&[0x06, 0x18, 80]), Some(Reading { percent: 80, charging: false }));
        assert_eq!(d[0].decode(&[0x06, 0x19, 80]), None, "not the answer");
        assert_eq!(d[0].decode(&[0x06, 0x18, 101]), None, "out of range");
        assert_eq!(d[0].decode(&[0x06, 0x18]), None, "too short");
        let m = &d[1];
        assert_eq!(m.decode(&[0x05, 1, 0, 5, 2]), Some(Reading { percent: 50, charging: true }));
        assert_eq!(m.decode(&[0x05, 1, 0, 10, 0]), Some(Reading { percent: 100, charging: false }));
        assert_eq!(m.decode(&[0x05, 0, 0, 5, 0]), None, "off");
    }

    #[test]
    fn bad_entries_are_reported_and_skipped() {
        let text = "vid = 1\n[A]\nvid = 1038\npid = 1\nrequest = 00 B0\n[B]\nvid = zz\npid = 2\nrequest = 00\npercent_at = 1\n[C]\nvid = 1\npid = 2\nrequest = 00\npercent_at = 1\ncolour = red\n[]\n[D]\nvid=1\npid=2\nrequest=00 b0\npercent_at=2\n";
        let (d, e) = parse(text);
        assert_eq!(d.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["D"]);
        assert!(e[0].starts_with("line 1:"), "{e:?}");
        assert!(e.iter().any(|m| m.contains("[A]: needs percent_at")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("vid = zz")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("\"colour\"")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("needs a name")), "{e:?}");
    }

    #[test]
    fn caps_the_device_count() {
        let one = "[X]\nvid=1\npid=2\nrequest=00\npercent_at=1\n";
        let (d, e) = parse(&one.repeat(MAX_DEVICES + 2));
        assert_eq!(d.len(), MAX_DEVICES);
        assert_eq!(e.len(), 2);
    }

    #[test]
    fn the_format_example_parses() {
        // The commented example in FORMAT, uncommented, must be a valid entry.
        let example: String = FORMAT
            .lines()
            .map(|l| l.trim_start_matches(';').trim())
            .skip_while(|l| !l.starts_with("[Device name]"))
            .take_while(|l| !l.is_empty())
            .map(|l| match l.split_once("  ") {
                Some((setting, _)) if l.contains('=') => setting.trim().to_string(),
                _ => l.to_string(),
            })
            .filter(|l| l.starts_with('[') || l.contains('='))
            .collect::<Vec<_>>()
            .join("\n");
        let (d, e) = parse(&example);
        assert!(e.is_empty(), "{e:?}\n{example}");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].percent_max, 100);
        assert_eq!(d[0].off_values, vec![1]);
    }

    #[test]
    fn summary_lines() {
        assert_eq!(summary(false, 0, &[]), "");
        assert_eq!(summary(true, 0, &[]), "batteries.ini has no devices yet.");
        assert_eq!(summary(true, 2, &[]), "batteries.ini: 2 devices added.");
        assert_eq!(summary(true, 1, &["line 3: x".into()]), "batteries.ini: line 3: x");
    }
}
