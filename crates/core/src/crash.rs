//! Crash log: what goes into %APPDATA%\LiteTray\crash.txt when LiteTray stops on a panic or an
//! unhandled Windows exception. The release build aborts on panic and is stripped, so without
//! this a crash leaves no trace at all. Kept small: the newest entries win.

/// The log never grows past this; older entries are dropped first.
pub const MAX_BYTES: usize = 32 * 1024;

/// "2026-12-12 02:30:05 UTC" from Unix seconds.
pub fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// One entry: when, which version and thread, and what happened.
pub fn entry(secs: u64, version: &str, thread: &str, what: &str) -> String {
    format!("{} - LiteTray {version}, thread \"{thread}\"\n{}\n\n", utc(secs), what.trim_end())
}

/// `log` with `entry` appended, dropping the oldest whole entries while it is over `max` bytes.
pub fn append_capped(log: &str, entry: &str, max: usize) -> String {
    let mut out = format!("{log}{entry}");
    while out.len() > max {
        // Entries end with a blank line; cut through the first one.
        match out.find("\n\n") {
            Some(i) if i + 2 < out.len() => {
                out.drain(..i + 2);
            }
            // A single entry longer than the cap: keep its end.
            _ => {
                let mut cut = out.len() - max;
                while !out.is_char_boundary(cut) {
                    cut += 1;
                }
                out.drain(..cut);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_dates() {
        assert_eq!(utc(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc(951_782_400), "2000-02-29 00:00:00 UTC");
        assert_eq!(utc(1_797_042_605), "2026-12-12 02:30:05 UTC");
    }

    #[test]
    fn entries_read_plainly() {
        let e = entry(0, "1.4.2", "batteries", "panicked at src/hid.rs:10:5:\nindex out of bounds\n");
        assert_eq!(e, "1970-01-01 00:00:00 UTC - LiteTray 1.4.2, thread \"batteries\"\npanicked at src/hid.rs:10:5:\nindex out of bounds\n\n");
    }

    #[test]
    fn log_keeps_the_newest_entries_under_the_cap() {
        let a = entry(0, "1", "main", "first");
        let b = entry(1, "1", "main", "second");
        let c = entry(2, "1", "main", "third");
        let log = append_capped(&append_capped("", &a, 1000), &b, 1000);
        assert_eq!(log, format!("{a}{b}"));
        let capped = append_capped(&log, &c, b.len() + c.len());
        assert_eq!(capped, format!("{b}{c}"), "the oldest entry goes first");
        let huge = "x".repeat(100);
        assert_eq!(append_capped("", &huge, 10).len(), 10);
    }
}
