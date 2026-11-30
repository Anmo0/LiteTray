//! App Pin snapshot for Pin Release (ADR 0002): save pins, release them, restore them
//! by process, and keep pins of apps that aren't running as pending until they start.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PinRole {
    Console,
    Multimedia,
    Communications,
}

impl PinRole {
    pub const ALL: [PinRole; 3] = [PinRole::Console, PinRole::Multimedia, PinRole::Communications];
    fn tag(self) -> &'static str {
        match self {
            PinRole::Console => "console",
            PinRole::Multimedia => "multimedia",
            PinRole::Communications => "comms",
        }
    }
    fn from_tag(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.tag() == s)
    }
}

/// One App Pin: an exe (full path) pinned to a device (wrapped MMDEVAPI ID) for one role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinEntry {
    pub exe: String,
    pub role: PinRole,
    pub device: String,
}

/// A running process seen with an App Pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningPin {
    pub pid: u32,
    pub exe: String,
    pub role: PinRole,
    pub device: String,
}

/// A running process (for restore).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub pid: u32,
    pub exe: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinSnapshot {
    pub entries: Vec<PinEntry>,
}

fn same_exe(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl PinSnapshot {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records the pins about to be released and returns the (pid, role) pairs to release.
    /// The first device recorded for an (exe, role) wins, so a re-pin seen later during a
    /// release never overwrites the original choice.
    pub fn record_release(&mut self, running: &[RunningPin]) -> Vec<(u32, PinRole)> {
        let mut out = Vec::new();
        for p in running {
            if !self.entries.iter().any(|e| e.role == p.role && same_exe(&e.exe, &p.exe)) {
                self.entries.push(PinEntry { exe: p.exe.clone(), role: p.role, device: p.device.clone() });
            }
            out.push((p.pid, p.role));
        }
        out
    }

    /// Puts pins back on running processes through `apply(pid, role, device) -> ok`.
    /// An entry leaves the snapshot only once it was applied to at least one process:
    /// Windows refuses pins on processes without an audio session, so the rest stay
    /// pending until their exe opens a session. Returns how many pins were applied.
    pub fn restore_with(&mut self, running: &[Running], mut apply: impl FnMut(u32, PinRole, &str) -> bool) -> usize {
        let mut applied = 0;
        self.entries.retain(|e| {
            let mut ok = false;
            for r in running.iter().filter(|r| same_exe(&r.exe, &e.exe)) {
                if apply(r.pid, e.role, &e.device) {
                    ok = true;
                    applied += 1;
                }
            }
            !ok
        });
        applied
    }

    /// One line per entry: `role<TAB>device<TAB>exe`.
    pub fn to_text(&self) -> String {
        self.entries.iter().map(|e| format!("{}\t{}\t{}\n", e.role.tag(), e.device, e.exe)).collect()
    }

    /// Parses `to_text` output; malformed lines are skipped.
    pub fn from_text(text: &str) -> Self {
        let entries = text
            .lines()
            .filter_map(|l| {
                let mut it = l.splitn(3, '\t');
                let role = PinRole::from_tag(it.next()?)?;
                let device = it.next().filter(|d| !d.is_empty())?.to_string();
                let exe = it.next().filter(|x| !x.is_empty())?.to_string();
                Some(PinEntry { exe, role, device })
            })
            .collect();
        Self { entries }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MEDIA: &str = r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{5ee2ad20}#{e6327cad}";
    const CHAT: &str = r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{a1798f92}#{e6327cad}";
    const BRAVE: &str = r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe";
    const TG: &str = r"C:\Users\x\AppData\Roaming\Telegram Desktop\Telegram.exe";

    fn rp(pid: u32, exe: &str, role: PinRole, device: &str) -> RunningPin {
        RunningPin { pid, exe: exe.into(), role, device: device.into() }
    }

    #[test]
    fn release_records_each_exe_role_once_and_releases_every_process() {
        let mut s = PinSnapshot::default();
        let out = s.record_release(&[
            rp(10, BRAVE, PinRole::Console, MEDIA),
            rp(11, BRAVE, PinRole::Console, MEDIA),
            rp(10, BRAVE, PinRole::Multimedia, MEDIA),
        ]);
        assert_eq!(out, vec![(10, PinRole::Console), (11, PinRole::Console), (10, PinRole::Multimedia)]);
        assert_eq!(s.entries.len(), 2);
    }

    #[test]
    fn later_repin_does_not_overwrite_original_device() {
        let mut s = PinSnapshot::default();
        s.record_release(&[rp(10, TG, PinRole::Console, MEDIA)]);
        let out = s.record_release(&[rp(20, &TG.to_uppercase(), PinRole::Console, CHAT)]);
        assert_eq!(out, vec![(20, PinRole::Console)]);
        assert_eq!(s.entries, vec![PinEntry { exe: TG.into(), role: PinRole::Console, device: MEDIA.into() }]);
    }

    #[test]
    fn restore_applies_to_all_running_processes_and_keeps_the_rest_pending() {
        let mut s = PinSnapshot::default();
        s.record_release(&[rp(10, BRAVE, PinRole::Console, MEDIA), rp(30, TG, PinRole::Console, CHAT)]);
        let running = [Running { pid: 40, exe: BRAVE.into() }, Running { pid: 41, exe: BRAVE.into() }];
        let mut calls = vec![];
        let n = s.restore_with(&running, |pid, role, dev| {
            calls.push((pid, role, dev.to_string()));
            true
        });
        assert_eq!(n, 2);
        assert_eq!(calls, vec![(40, PinRole::Console, MEDIA.into()), (41, PinRole::Console, MEDIA.into())]);
        assert_eq!(s.entries.len(), 1, "Telegram stays pending");
        let n = s.restore_with(&[Running { pid: 50, exe: TG.into() }], |_, _, _| true);
        assert_eq!(n, 1);
        assert!(s.is_empty());
    }

    #[test]
    fn failed_restore_keeps_the_entry_pending() {
        let mut s = PinSnapshot::default();
        s.record_release(&[rp(10, TG, PinRole::Console, CHAT), rp(10, TG, PinRole::Multimedia, CHAT)]);
        // Process 60 has no audio session (refused); 61 accepts only the console role.
        let running = [Running { pid: 60, exe: TG.into() }, Running { pid: 61, exe: TG.into() }];
        let n = s.restore_with(&running, |pid, role, _| pid == 61 && role == PinRole::Console);
        assert_eq!(n, 1);
        assert_eq!(s.entries, vec![PinEntry { exe: TG.into(), role: PinRole::Multimedia, device: CHAT.into() }]);
    }

    #[test]
    fn text_round_trip_keeps_paths_with_spaces() {
        let mut s = PinSnapshot::default();
        s.record_release(&[rp(1, TG, PinRole::Communications, CHAT), rp(2, BRAVE, PinRole::Multimedia, MEDIA)]);
        let back = PinSnapshot::from_text(&s.to_text());
        assert_eq!(back, s);
    }

    #[test]
    fn from_text_skips_bad_lines() {
        let s = PinSnapshot::from_text("garbage\nweird\tx\ty\n\nconsole\tdev\tC:\\a.exe\n");
        assert_eq!(s.entries, vec![PinEntry { exe: r"C:\a.exe".into(), role: PinRole::Console, device: "dev".into() }]);
    }
}
