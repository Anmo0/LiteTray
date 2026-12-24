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
    /// Sound comes from it right now.
    pub playing: bool,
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
                    *r = AppRow { pid: s.pid, name: r.name.clone(), volume: s.volume, muted: s.muted, playing: true };
                    *active = true;
                }
            }
            None => out.push((AppRow { pid: s.pid, name: s.name.clone(), volume: s.volume, muted: s.muted, playing: s.active }, s.active)),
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

/// The menu's order: what plays now, then what has a volume of its own, then the rest, each by
/// name as they come. Apps already in `before` keep their place there (nothing jumps while the
/// menu is open); new ones follow.
pub fn order(rows: &[AppRow], before: &[String]) -> Vec<String> {
    let mut v: Vec<&AppRow> = rows.iter().collect();
    v.sort_by_key(|r| (before.iter().position(|n| *n == r.name).unwrap_or(usize::MAX), !r.playing, r.volume > 0.995));
    v.into_iter().map(|r| r.name.clone()).collect()
}

/// What an app is called on screen. `described` is the name its exe gives itself (what Task
/// Manager shows), often better than the file's: "obs64" is "OBS Studio".
pub fn label(exe: &str, described: &str) -> String {
    use crate::lang::{fill, tr};
    let known = match exe.to_ascii_lowercase().as_str() {
        "msedgewebview2" => tr("Web page in an app"),
        "steamwebhelper" => tr("Steam web pages"),
        "obs-browser-page" => tr("OBS browser source"),
        "obs64" | "obs32" => "OBS Studio",
        "discord_media" => tr("Discord media"),
        "explorer" => tr("File Explorer"),
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    // LiteTray's own names: "System sounds", "Discord call".
    if exe.contains(' ') {
        return match (exe, exe.split_once(' ')) {
            ("System sounds", _) => tr("System sounds").into(),
            (_, Some((app, "call"))) => fill("{} call", &[&app]),
            (_, Some((app, "sounds"))) => fill("{} sounds", &[&app]),
            _ => exe.into(),
        };
    }
    let d = described.split(['\u{ae}', '\u{2122}']).collect::<String>();
    let d = d.trim();
    let low = d.to_lowercase();
    let says_something = !d.is_empty() && d.chars().count() <= 28 && !low.ends_with(".exe") && !["application", "app", "electron", "launcher", "client", "java(tm) platform se binary"].contains(&low.as_str());
    let name = if says_something { d } else { exe.trim_end_matches(".Root") };
    // "brave" reads as a word, "Brave" as a name.
    if name.chars().any(char::is_uppercase) {
        return name.into();
    }
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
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
    fn labels_read_as_names() {
        assert_eq!(label("brave", "Brave Browser"), "Brave Browser");
        assert_eq!(label("brave", ""), "Brave");
        assert_eq!(label("ego", "ego"), "Ego");
        assert_eq!(label("Muse.Root", ""), "Muse");
        assert_eq!(label("steamwebhelper", "Steam Client WebHelper"), "Steam web pages");
        assert_eq!(label("obs64", "OBS Studio"), "OBS Studio");
        assert_eq!(label("System sounds", "Volume Mixer"), "System sounds");
        assert_eq!(label("Discord call", "Discord"), "Discord call");
        assert_eq!(label("game", "Application"), "Game");
        assert_eq!(label("tool", "A very long description of what this tool does"), "Tool");
    }

    #[test]
    fn the_menu_starts_with_what_plays_and_keeps_its_order() {
        let raw = [s(1, "ant", false, 1.0), s(2, "bee", false, 0.5), s(3, "cat", true, 1.0), s(4, "dog", true, 1.0)];
        let first = order(&rows(&raw), &[]);
        assert_eq!(first, ["cat", "dog", "bee", "ant"]);
        // The cat stops, the ant starts, a new app comes: nothing moves, the new one is last.
        let raw = [s(1, "ant", true, 1.0), s(2, "bee", false, 1.0), s(3, "cat", false, 1.0), s(4, "dog", true, 1.0), s(5, "ape", true, 1.0)];
        assert_eq!(order(&rows(&raw), &first), ["cat", "dog", "bee", "ant", "ape"]);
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
