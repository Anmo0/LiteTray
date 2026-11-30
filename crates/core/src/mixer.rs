//! App mixer rows from Windows audio sessions on every output.
//!
//! With Sonar each app plays on its own Sonar channel (the browser on Media, Discord on Chat),
//! often from a different process than the one holding an idle session on the default output.
//! So one row per app name, gathered from all outputs.

/// One audio session as Windows reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct RawSession {
    pub pid: u32,
    /// Exe name without extension, or "System sounds".
    pub name: String,
    pub active: bool,
    pub volume: f32,
    pub muted: bool,
}

/// A mixer row: an app and the volume it plays at.
#[derive(Clone, Debug, PartialEq)]
pub struct AppRow {
    /// A pid of the app (the one playing, if any); identifies the row.
    pub pid: u32,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}

/// Audio plumbing that must never get a slider: Sonar's own streams to the headset and the
/// audio engine. Turning those down would change everything Sonar plays.
pub fn is_internal(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "audiodg" || n.starts_with("steelseries") || n == "[system process]"
}

/// Rows sorted by name, one per app; volume and pid come from a playing session when there is one.
pub fn rows(raw: &[RawSession]) -> Vec<AppRow> {
    let mut out: Vec<(AppRow, bool)> = Vec::new();
    for s in raw.iter().filter(|s| !is_internal(&s.name)) {
        match out.iter_mut().find(|(r, _)| r.name.eq_ignore_ascii_case(&s.name)) {
            Some((r, active)) => {
                if s.active && !*active {
                    *r = AppRow { pid: s.pid, name: r.name.clone(), volume: s.volume, muted: s.muted };
                    *active = true;
                }
            }
            None => out.push((AppRow { pid: s.pid, name: s.name.clone(), volume: s.volume, muted: s.muted }, s.active)),
        }
    }
    let mut v: Vec<AppRow> = out.into_iter().map(|(r, _)| r).collect();
    v.sort_by_key(|r| r.name.to_lowercase());
    v
}

/// Pids whose sessions a row's slider sets: every session of the same app name.
pub fn pids_for(raw: &[RawSession], pid: u32) -> Vec<u32> {
    let Some(name) = raw.iter().find(|s| s.pid == pid).map(|s| s.name.clone()) else { return vec![pid] };
    let mut v: Vec<u32> = raw.iter().filter(|s| s.name.eq_ignore_ascii_case(&name)).map(|s| s.pid).collect();
    v.dedup();
    v
}

/// Discord gets two rows: its call (the process that loads Discord's voice engine) and its app
/// sounds (mute/deafen, notifications). Other apps keep their name.
pub fn app_name(exe: &str, has_voice_engine: bool) -> String {
    if exe.to_ascii_lowercase().starts_with("discord") {
        format!("{exe} {}", if has_voice_engine { "call" } else { "sounds" })
    } else {
        exe.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pid: u32, name: &str, active: bool, volume: f32) -> RawSession {
        RawSession { pid, name: name.into(), active, volume, muted: false }
    }

    /// What the owner's PC showed on 2026-12-01 with Sonar (trimmed).
    fn sonar() -> Vec<RawSession> {
        vec![
            s(41016, "brave", false, 1.0),   // Sonar Gaming (default): idle
            s(25948, "Discord", false, 1.0), // Sonar Gaming: idle
            s(0, "System sounds", false, 1.0),
            s(41016, "brave", true, 0.4),    // Sonar Media: playing
            s(52504, "Discord", false, 0.8), // Sonar Chat, another process
            s(51824, "audiodg", true, 1.0),  // Sonar -> Arctis
            s(38884, "SteelSeriesGGClient", false, 1.0),
            s(10816, "SteelSeriesSonar", true, 1.0),
        ]
    }

    #[test]
    fn discord_splits_into_call_and_sounds() {
        assert_eq!(app_name("Discord", true), "Discord call");
        assert_eq!(app_name("Discord", false), "Discord sounds");
        assert_eq!(app_name("DiscordPTB", true), "DiscordPTB call");
        assert_eq!(app_name("brave", true), "brave");
        let raw = [s(25948, "Discord sounds", false, 1.0), s(52504, "Discord call", true, 0.6)];
        assert_eq!(pids_for(&raw, 52504), [52504], "the call slider leaves the sounds alone");
        assert_eq!(rows(&raw).len(), 2);
    }

    #[test]
    fn one_row_per_app_without_sonar_internals() {
        let names: Vec<String> = rows(&sonar()).into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["brave", "Discord", "System sounds"]);
    }

    #[test]
    fn row_shows_the_playing_sessions_volume() {
        let r = rows(&sonar());
        assert_eq!(r[0].volume, 0.4, "brave plays on Sonar Media at 0.4");
        assert_eq!(r[1].volume, 1.0, "nothing playing: first session's volume");
    }

    #[test]
    fn slider_reaches_every_process_of_the_app() {
        assert_eq!(pids_for(&sonar(), 25948), [25948, 52504]);
        assert_eq!(pids_for(&sonar(), 41016), [41016]);
        assert_eq!(pids_for(&sonar(), 999), [999], "unknown pid: just itself");
    }
}
