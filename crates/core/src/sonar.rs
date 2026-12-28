//! SteelSeries Sonar's local web API (classic mode), the parts LiteTray uses to switch Sonar's
//! output: the device list and the per-channel output ("classic redirections"). The JSON shapes
//! are fixed and small, so they are read with plain string scanning (no JSON dependency).
//!
//! Routes (found in Sonar's SoundStage.Api.dll, checked on the owner's PC 2026-11-30):
//! `GET /audioDevices?onlyConnected=true`, `GET /classicRedirections`,
//! `PUT /classicRedirections/<channel>/deviceId/<device id>` (POST/PATCH answer 405).

/// The render channels LiteTray moves together. The mic channel is never touched.
pub const OUTPUT_CHANNELS: [&str; 4] = ["game", "chat", "media", "aux"];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// Value of a string field inside one JSON object, with `\"` and `\\` unescaped.
fn field(obj: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\":");
    let start = obj.find(&k)? + k.len();
    let rest = obj[start..].trim_start();
    if let Some(body) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut esc = false;
        for c in body.chars() {
            match (esc, c) {
                (true, c) => {
                    out.push(c);
                    esc = false;
                }
                (false, '\\') => esc = true,
                (false, '"') => return Some(out),
                (false, c) => out.push(c),
            }
        }
        None
    } else {
        // true / false / numbers
        Some(rest.chars().take_while(|c| !matches!(c, ',' | '}' | ']')).collect::<String>().trim().to_string())
    }
}

/// Top-level objects of a JSON array (no nested objects expected inside them).
fn objects(json: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    let mut in_str = false;
    let mut esc = false;
    for (i, c) in json.char_indices() {
        if in_str {
            match c {
                _ if esc => esc = false,
                '\\' => esc = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(&json[start..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

/// Real outputs Sonar can send to: render devices that aren't Sonar's own virtual devices.
/// Voicemeeter's virtual cable and S/PDIF digital outputs (usually nothing plugged in) are left
/// out, so the choice is the headset, the monitor speaker or the dongle.
pub fn parse_outputs(json: &str) -> Vec<Device> {
    objects(json)
        .into_iter()
        .filter(|o| field(o, "dataFlow").as_deref() == Some("render"))
        .filter(|o| field(o, "isVad").as_deref() != Some("true"))
        .filter_map(|o| Some(Device { id: field(o, "id")?, name: field(o, "friendlyName")? }))
        .filter(|d| !d.name.contains("VB-Audio") && !d.name.contains("Digital Output"))
        .collect()
}

/// (channel, device id) for each classic channel.
pub fn parse_redirections(json: &str) -> Vec<(String, String)> {
    objects(json).into_iter().filter_map(|o| Some((field(o, "id")?, field(o, "deviceId")?))).collect()
}

/// The output Sonar's game channel goes to: what the flyout shows as selected.
pub fn current_output(redirections: &[(String, String)]) -> Option<&str> {
    redirections.iter().find(|(c, _)| c == "game").map(|(_, d)| d.as_str())
}

/// "Headphones (2- Arctis Nova 7)" → "Arctis Nova 7"; "VG27AQ3A (NVIDIA High Definition Audio)"
/// → "VG27AQ3A". Generic endpoint names keep the device part in brackets, others the part before.
pub fn short_name(name: &str) -> String {
    let (head, inner) = match name.find(" (") {
        Some(i) => (&name[..i], name[i + 2..].trim_end_matches(')')),
        None => return name.to_string(),
    };
    let generic = ["Headphones", "Headset", "Speakers", "Speaker", "Headset Earphone"].contains(&head);
    let s = if generic { inner } else { head };
    // Windows numbers duplicate names "2- Arctis Nova 7".
    match s.split_once("- ") {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => rest.to_string(),
        _ => s.to_string(),
    }
}

/// Path for a PUT that sends `channel` to `device` (braces percent-encoded).
pub fn redirect_path(channel: &str, device: &str) -> String {
    let enc: String = device.chars().map(|c| match c {
        '{' => "%7B".to_string(),
        '}' => "%7D".to_string(),
        c => c.to_string(),
    }).collect();
    format!("/classicRedirections/{channel}/deviceId/{enc}")
}

/// Sonar's own master volume (0.0-1.0) from `GET /volumeSettings/classic`. Sonar ignores the
/// Windows volume of its virtual devices, so this is the volume that actually changes the sound.
pub fn parse_master_volume(json: &str) -> Option<f32> {
    let i = json.find("\"masters\":")?;
    let j = json[i..].find("\"classic\":")? + i;
    field(&json[j..], "volume")?.parse().ok()
}

/// Sonar's classic master mute state from `GET /volumeSettings/classic`.
pub fn parse_master_muted(json: &str) -> Option<bool> {
    let i = json.find("\"masters\":")?;
    let j = json[i..].find("\"classic\":")? + i;
    field(&json[j..], "muted").map(|v| v == "true")
}

// ---- Keeping Sonar's Device Manager as the owner saved it ----
//
// Sonar keeps a priority list per channel, with an excluded part, and edits them by itself: a
// device that goes away drops to the bottom, and a device Windows renumbers ("2- Realtek")
// comes back as a new entry that isn't excluded. The owner arranges the lists in Sonar and
// presses Save in LiteTray (`Saved::from_lists`); `plan` then puts Sonar back when it drifts.
// A device that was never saved is left alone and only reported (owner, 2026-12-18: "flexible,
// a new headset or mic must not need an AI chat to change").
// Routes (SoundStage.Api.dll, tried on the owner's PC 2026-12-18):
//   GET /fallbackSettings/lists
//   PUT /fallbackSettings/excludeDevice/<role>/<id>, /fallbackSettings/includeDevice/<role>/<id>
//   PUT /fallbackSettings/setDevicePosition/<role>/<id>/<id of the device whose place it takes>
//   PUT /classicRedirections/<channel>/deviceId/<id> (the mic channel is "mic")

/// Sonar's list names for the output channels, and for the mic.
pub const OUTPUT_ROLES: [&str; 4] = ["chatRender", "game", "media", "aux"];
pub const MIC_ROLE: &str = "chatCapture";

/// One device in one of Sonar's lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub role: String,
    pub label: String,
    pub id: String,
    /// Windows has the device (plugged in).
    pub active: bool,
    pub excluded: bool,
    /// A SteelSeries wireless headset whose dongle is plugged in but the headset is off: Windows
    /// still lists it, so `active` stays true.
    pub wireless_off: bool,
}

impl Entry {
    /// Sonar can play through it (or record from it) right now.
    pub fn usable(&self) -> bool {
        self.active && !self.excluded && !self.wireless_off
    }
}

/// The text of the array that follows `"key":` (without the brackets).
fn array_after<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let k = format!("\"{key}\":[");
    let start = json.find(&k)? + k.len();
    let (mut depth, mut in_str, mut esc) = (1, false, false);
    for (i, c) in json[start..].char_indices() {
        if in_str {
            match c {
                _ if esc => esc = false,
                '\\' => esc = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&json[start..start + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Every device of every list, in each list's order. `GET /fallbackSettings/lists`.
pub fn parse_lists(json: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for role in OUTPUT_ROLES.iter().chain(&[MIC_ROLE]) {
        let Some(arr) = array_after(json, role) else { continue };
        for o in objects(arr) {
            let flag = |k: &str| field(o, k).as_deref() == Some("true");
            if let (Some(label), Some(id)) = (field(o, "label"), field(o, "id")) {
                out.push(Entry {
                    role: role.to_string(),
                    label,
                    id,
                    active: flag("isActive"),
                    excluded: flag("isExcluded"),
                    wireless_off: flag("isSteelseriesWirelessSupported") && !flag("isSteelseriesWirelessConnected"),
                });
            }
        }
    }
    out
}

/// A device's name without the number Windows adds to duplicates, in lower case:
/// "Headphones (2- Arctis Nova 7)" and "Headphones (Arctis Nova 7)" are the same device.
pub fn key(name: &str) -> String {
    let mut s = name.trim().to_lowercase();
    let mut i = 0;
    while let Some(p) = s[i..].find('(') {
        let at = i + p + 1;
        let digits = s[at..].chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && s[at + digits..].starts_with("- ") {
            s.replace_range(at..at + digits + 2, "");
        }
        i = at;
    }
    s
}

fn has(names: &[String], name: &str) -> bool {
    let k = key(name);
    names.iter().any(|n| key(n) == k)
}

/// The owner's arrangement, by device name: outputs and mics best first, and what is excluded.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    pub outputs: Vec<String>,
    pub outputs_excluded: Vec<String>,
    pub mics: Vec<String>,
    pub mics_excluded: Vec<String>,
}

impl Saved {
    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty() && self.mics.is_empty()
    }

    /// Sonar's lists as they are now (the chat list stands for every output channel), on top of
    /// the last save: connected devices in Sonar's order; a device saved before that is off now
    /// keeps its place after the device it followed; every excluded device stays excluded.
    pub fn from_lists(lists: &[Entry], old: &Saved) -> Saved {
        let (outputs, outputs_excluded) = pick(lists, "chatRender", &old.outputs);
        let (mics, mics_excluded) = pick(lists, MIC_ROLE, &old.mics);
        Saved { outputs, outputs_excluded, mics, mics_excluded }
    }

    /// Short summary for Settings: "Arctis Nova 7 → VG27AQ3A · mic HyperX Quadcast".
    pub fn summary(&self) -> String {
        let outs: Vec<String> = self.outputs.iter().map(|n| short_name(n)).collect();
        let mics: Vec<String> = self.mics.iter().map(|n| inner_name(n)).collect();
        let mut s = outs.join(" \u{2192} ");
        if !mics.is_empty() {
            if !s.is_empty() {
                s += " \u{b7} ";
            }
            s += &crate::lang::fill("mic {}", &[&mics.join(" \u{2192} ")]);
        }
        s
    }
}

fn pick(lists: &[Entry], role: &str, old: &[String]) -> (Vec<String>, Vec<String>) {
    let entries: Vec<&Entry> = lists.iter().filter(|e| e.role == role).collect();
    let mut order: Vec<String> = Vec::new();
    for e in entries.iter().filter(|e| e.active && !e.excluded) {
        if !has(&order, &e.label) {
            order.push(e.label.clone());
        }
    }
    let mut excluded: Vec<String> = Vec::new();
    for e in entries.iter().filter(|e| e.excluded) {
        if !has(&order, &e.label) && !has(&excluded, &e.label) {
            excluded.push(e.label.clone());
        }
    }
    // Saved devices that aren't connected now keep their place.
    let mut lead = 0;
    for (i, name) in old.iter().enumerate() {
        if has(&order, name) || has(&excluded, name) {
            continue;
        }
        match old[..i].iter().rev().find_map(|p| order.iter().position(|n| key(n) == key(p))) {
            Some(at) => order.insert(at + 1, name.clone()),
            None => {
                order.insert(lead, name.clone());
                lead += 1;
            }
        }
    }
    (order, excluded)
}

/// "Microphone (HyperX Quadcast)" → "HyperX Quadcast": the part in brackets, else the name.
pub fn inner_name(name: &str) -> String {
    match (name.find(" ("), name.ends_with(')')) {
        (Some(i), true) => short_name(&format!("Headset ({}", &name[i + 2..])),
        _ => name.to_string(),
    }
}

/// One thing to put back in Sonar.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Exclude { role: String, id: String, name: String },
    Include { role: String, id: String, name: String },
    /// Move `id` up into the place of `before`.
    Move { role: String, id: String, before: String, name: String },
    /// Every output channel to this device.
    Output { id: String, name: String },
    /// The mic channel to this device.
    Mic { id: String, name: String },
}

/// Sonar as it is now.
pub struct Now<'a> {
    pub lists: &'a [Entry],
    /// The devices the output channels (game) and the mic channel use now.
    pub output: Option<&'a str>,
    pub mic: Option<&'a str>,
    /// The best saved output, or mic, couldn't be used at the last check and can now (the
    /// headset turned on, the mic was plugged back in).
    pub output_came_back: bool,
    pub mic_came_back: bool,
}

/// The first saved device Sonar can use now, in a list.
pub fn best<'a>(names: &[String], lists: &'a [Entry], role: &str) -> Option<&'a Entry> {
    names.iter().find_map(|n| lists.iter().find(|e| e.role == role && e.usable() && key(&e.label) == key(n)))
}

/// What to put back, comparing Sonar with the saved arrangement:
/// - in every list, a connected device saved as excluded is excluded again, a connected saved
///   device that got excluded is let back in, and the connected saved devices go back to the
///   top in the saved order;
/// - the outputs move to the best saved output when the device they use can't play (unplugged,
///   excluded, a headset turned off) and when the best one has just come back (the headset
///   turned on). Any other output picked by hand, a new headset too, is left alone (owner,
///   2026-12-18: "I can still plug in another headset");
/// - the mic moves to the best saved mic unless it already uses a saved one that works (owner:
///   "the mic always on the HyperX").
///
/// Devices that were never saved are otherwise left where they are.
pub fn plan(s: &Saved, now: &Now) -> Vec<Act> {
    let mut acts = Vec::new();
    if s.is_empty() {
        return acts;
    }
    for role in OUTPUT_ROLES {
        fix_list(role, &s.outputs, &s.outputs_excluded, now.lists, &mut acts);
    }
    fix_list(MIC_ROLE, &s.mics, &s.mics_excluded, now.lists, &mut acts);

    let choose = |names: &[String], role: &str, current: Option<&str>, came_back: bool, saved_only: bool| -> Option<(String, String)> {
        let b = best(names, now.lists, role)?;
        let cur = current.and_then(|id| now.lists.iter().find(|e| e.role == role && e.id == id));
        let fine = cur.is_some_and(|c| c.usable() && (!saved_only || has(names, &c.label)));
        ((!fine || came_back) && current != Some(b.id.as_str())).then(|| (b.id.clone(), b.label.clone()))
    };
    if let Some((id, name)) = choose(&s.outputs, "game", now.output, now.output_came_back, false) {
        acts.push(Act::Output { id, name });
    }
    if let Some((id, name)) = choose(&s.mics, MIC_ROLE, now.mic, now.mic_came_back, true) {
        acts.push(Act::Mic { id, name });
    }
    acts
}

fn fix_list(role: &str, order: &[String], excluded: &[String], lists: &[Entry], acts: &mut Vec<Act>) {
    let entries: Vec<&Entry> = lists.iter().filter(|e| e.role == role).collect();
    // Only connected devices: Sonar's lists also keep every device it ever saw.
    for e in entries.iter().filter(|e| e.active) {
        if !e.excluded && has(excluded, &e.label) && !has(order, &e.label) {
            acts.push(Act::Exclude { role: role.into(), id: e.id.clone(), name: e.label.clone() });
        } else if e.excluded && has(order, &e.label) {
            acts.push(Act::Include { role: role.into(), id: e.id.clone(), name: e.label.clone() });
        }
    }
    // The connected, not excluded, saved devices at the top in the saved order. Each move only
    // goes up, into the place of the device that is there now.
    let want: Vec<&Entry> = order
        .iter()
        .filter_map(|n| entries.iter().find(|e| e.active && !e.excluded && key(&e.label) == key(n)).copied())
        .collect();
    let mut ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    for (k, w) in want.iter().enumerate() {
        if ids.get(k) == Some(&w.id.as_str()) {
            continue;
        }
        let Some(from) = ids.iter().position(|i| *i == w.id) else { continue };
        acts.push(Act::Move { role: role.into(), id: w.id.clone(), before: ids[k].to_string(), name: w.label.clone() });
        let id = ids.remove(from);
        ids.insert(k, id);
    }
}

/// Connected devices in Sonar's lists that were never saved, one name each: reported, not touched.
pub fn unknown_devices(s: &Saved, lists: &[Entry]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in lists.iter().filter(|e| e.active) {
        let saved = if e.role == MIC_ROLE { has(&s.mics, &e.label) || has(&s.mics_excluded, &e.label) } else { has(&s.outputs, &e.label) || has(&s.outputs_excluded, &e.label) };
        if !saved && !has(&out, &e.label) {
            out.push(e.label.clone());
        }
    }
    out
}

fn encode(id: &str) -> String {
    id.chars()
        .map(|c| match c {
            '{' => "%7B".to_string(),
            '}' => "%7D".to_string(),
            c => c.to_string(),
        })
        .collect()
}

/// The `PUT` path that carries out one act (Output: one per output channel).
pub fn act_paths(a: &Act) -> Vec<String> {
    match a {
        Act::Exclude { role, id, .. } => vec![format!("/fallbackSettings/excludeDevice/{role}/{}", encode(id))],
        Act::Include { role, id, .. } => vec![format!("/fallbackSettings/includeDevice/{role}/{}", encode(id))],
        Act::Move { role, id, before, .. } => vec![format!("/fallbackSettings/setDevicePosition/{role}/{}/{}", encode(id), encode(before))],
        Act::Output { id, .. } => OUTPUT_CHANNELS.iter().map(|ch| redirect_path(ch, id)).collect(),
        Act::Mic { id, .. } => vec![redirect_path("mic", id)],
    }
}

/// `PUT` path that sets Sonar's master volume (clamped to 0.0-1.0).
pub fn master_volume_path(v: f32) -> String {
    format!("/volumeSettings/classic/Master/Volume/{:.3}", v.clamp(0.0, 1.0))
}

/// `PUT` path that mutes or unmutes Sonar's classic master.
pub fn master_mute_path(muted: bool) -> String {
    format!("/volumeSettings/classic/Master/Mute/{muted}")
}

/// Whether a message of Sonar's own (`/sock`: `{"event":"SONAR_EVENT_...","data":...}`) can mean
/// that an output or mic moved, or that a device can or can't be used now. The kinds that come with
/// volumes, apps starting to play and presets don't; one that isn't known counts.
pub fn tells_of_a_move(message: &str) -> bool {
    let event = message.split_once("\"event\"").and_then(|(_, r)| r.split('"').nth(1)).unwrap_or("");
    !["VOLUME", "CHATMIX", "AUDIO_SESSION", "ROUTING", "CONFIG", "QUICKSET", "PLAYER", "RECORDING", "FEATURE"].iter().any(|w| event.contains(w))
}

/// Sonar's web server address from GG's `/subApps` reply ("http://127.0.0.1:53744").
pub fn sonar_address(sub_apps: &str) -> Option<String> {
    let i = sub_apps.find("\"sonar\":")?;
    let addr = field(&sub_apps[i..], "webServerAddress")?;
    (!addr.is_empty()).then_some(addr)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICES: &str = r#"[{"friendlyName":"SteelSeries Sonar - Gaming (SteelSeries Sonar Virtual Audio Device)","id":"{0.0.0.00000000}.{29732a4e-56b5-43af-9c4b-57b4fa436ec6}","dataFlow":"render","role":"game","channels":8,"defaultRole":"multimedia","fwUpdateRequired":false,"state":"active","isVad":true},{"friendlyName":"Realtek Digital Output (2- Realtek(R) Audio)","id":"{0.0.0.00000000}.{2e9ae1e3-c151-48a5-a032-caa916b33cd0}","dataFlow":"render","role":"none","channels":2,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false},{"friendlyName":"Headphones (GAMING DONGLE)","id":"{0.0.0.00000000}.{7928d573-8f93-41fd-bb37-47e82f066201}","dataFlow":"render","role":"none","channels":2,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false},{"friendlyName":"VG27AQ3A (NVIDIA High Definition Audio)","id":"{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}","dataFlow":"render","role":"none","channels":2,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false},{"friendlyName":"Speakers (VB-Audio Voicemeeter VAIO)","id":"{0.0.0.00000000}.{88b25cde-2ac2-4ee8-ad89-ef64b88ee34d}","dataFlow":"render","role":"none","channels":2,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false},{"friendlyName":"Headphones (2- Arctis Nova 7)","id":"{0.0.0.00000000}.{ab2d9013-d334-43f3-94d0-96623e810ab1}","dataFlow":"render","role":"none","channels":2,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false},{"friendlyName":"Microphone (GAMING DONGLE)","id":"{0.0.1.00000000}.{79c82523-e736-4aca-af1b-456148567e39}","dataFlow":"capture","role":"none","channels":1,"defaultRole":"console","fwUpdateRequired":false,"state":"active","isVad":false}]"#;

    const REDIRECTIONS: &str = r#"[{"id":"aux","deviceId":"{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}","isRunning":true},{"id":"chat","deviceId":"{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}","isRunning":true},{"id":"game","deviceId":"{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}","isRunning":true},{"id":"media","deviceId":"{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}","isRunning":true},{"id":"mic","deviceId":"{0.0.1.00000000}.{e2de3060-3a75-4319-8c78-037d78c776e6}","isRunning":true}]"#;

    #[test]
    fn sonars_messages_about_moves_are_told_from_the_rest() {
        for m in [r#"{"event":"SONAR_EVENT_REDIRECTION_STATUS_UPDATE","data":null}"#, r#"{"event": "SONAR_EVENT_FALLBACK_UPDATED", "data":{"game":[]}}"#, r#"{"event":"SONAR_EVENT_DEVICE_STATUS_UPDATE","data":{"id":"x"}}"#, r#"{"event":"SONAR_EVENT_SOMETHING_NEW"}"#, "?"] {
            assert!(tells_of_a_move(m), "{m}");
        }
        for m in [r#"{"event":"SONAR_EVENT_VOLUME_DATA","data":{}}"#, r#"{"event":"EVENT_SONAR_CHATMIX_DATA"}"#, r#"{"event":"SONAR_EVENT_AUDIO_SESSION_OPENED_DATA"}"#, r#"{"event":"SONAR_EVENT_ROUTING_DATA"}"#] {
            assert!(!tells_of_a_move(m), "{m}");
        }
    }

    #[test]
    fn outputs_are_the_real_render_devices_only() {
        let names: Vec<String> = parse_outputs(DEVICES).into_iter().map(|d| short_name(&d.name)).collect();
        assert_eq!(names, vec!["GAMING DONGLE", "VG27AQ3A", "Arctis Nova 7"]);
    }

    #[test]
    fn output_ids_are_kept_exactly() {
        let d = parse_outputs(DEVICES);
        assert_eq!(d[1].id, "{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}");
    }

    #[test]
    fn current_output_is_the_game_channel() {
        let r = parse_redirections(REDIRECTIONS);
        assert_eq!(r.len(), 5);
        assert_eq!(current_output(&r), Some("{0.0.0.00000000}.{879a2516-bd6a-4023-98fa-3adf289eb43c}"));
    }

    #[test]
    fn mic_is_not_an_output_channel() {
        assert!(!OUTPUT_CHANNELS.contains(&"mic"));
    }

    #[test]
    fn short_names() {
        assert_eq!(short_name("Headphones (2- Arctis Nova 7)"), "Arctis Nova 7");
        assert_eq!(short_name("Headphones (GAMING DONGLE)"), "GAMING DONGLE");
        assert_eq!(short_name("VG27AQ3A (NVIDIA High Definition Audio)"), "VG27AQ3A");
        assert_eq!(short_name("Plain"), "Plain");
    }

    #[test]
    fn redirect_path_encodes_braces() {
        assert_eq!(
            redirect_path("game", "{0.0.0.00000000}.{ab2d9013-d334-43f3-94d0-96623e810ab1}"),
            "/classicRedirections/game/deviceId/%7B0.0.0.00000000%7D.%7Bab2d9013-d334-43f3-94d0-96623e810ab1%7D"
        );
    }

    #[test]
    fn sonar_address_from_sub_apps() {
        let j = r#"{"subApps":{"engine":{"name":"engine","metadata":{"encryptedWebServerAddress":"127.0.0.1:53598","webServerAddress":""}},"sonar":{"name":"sonar","isEnabled":true,"metadata":{"encryptedWebServerAddress":"","webServerAddress":"http://127.0.0.1:53744","offlineFrontendAddress":""}}}}"#;
        assert_eq!(sonar_address(j).as_deref(), Some("http://127.0.0.1:53744"));
        assert_eq!(sonar_address(r#"{"subApps":{}}"#), None);
    }

    #[test]
    fn master_volume_reads_the_classic_master() {
        let j = r#"{"masters":{"stream":{},"classic":{"volume":0.35,"muted":false}},"devices":{"game":{"stream":{},"classic":{"volume":1.0,"muted":false}}}}"#;
        assert_eq!(parse_master_volume(j), Some(0.35));
        assert_eq!(parse_master_muted(j), Some(false));
        let jm = r#"{"masters":{"stream":{},"classic":{"volume":0.5,"muted":true}}}"#;
        assert_eq!(parse_master_muted(jm), Some(true));
        assert_eq!(parse_master_volume("{}"), None);
        assert_eq!(parse_master_muted("{}"), None);
    }

    #[test]
    fn master_volume_path_is_clamped() {
        assert_eq!(master_volume_path(0.5), "/volumeSettings/classic/Master/Volume/0.500");
        assert_eq!(master_volume_path(1.7), "/volumeSettings/classic/Master/Volume/1.000");
        assert_eq!(master_volume_path(-1.0), "/volumeSettings/classic/Master/Volume/0.000");
        assert_eq!(master_mute_path(true), "/volumeSettings/classic/Master/Mute/true");
        assert_eq!(master_mute_path(false), "/volumeSettings/classic/Master/Mute/false");
    }

    fn e(role: &str, label: &str, id: &str, active: bool, excluded: bool) -> Entry {
        Entry { role: role.into(), label: label.into(), id: id.into(), active, excluded, wireless_off: false }
    }

    const NOVA: &str = "Headphones (2- Arctis Nova 7)";
    const MON: &str = "VG27AQ3A (NVIDIA High Definition Audio)";
    const STEAM: &str = "Speakers (Steam Streaming Speakers)";
    const DONGLE: &str = "Headphones (GAMING DONGLE)";
    const HX: &str = "Microphone (HyperX Quadcast)";
    const DMIC: &str = "Microphone (GAMING DONGLE)";

    // The owner's Sonar as arranged on 2026-12-18 (shortened): every output list alike.
    fn sonar() -> Vec<Entry> {
        let mut l = Vec::new();
        for r in OUTPUT_ROLES {
            l.push(e(r, NOVA, "o-nova", true, false));
            l.push(e(r, MON, "o-mon", true, false));
            l.push(e(r, STEAM, "o-steam", true, false));
            l.push(e(r, "Headphones (MX-EP115)", "o-old", false, false));
            l.push(e(r, DONGLE, "o-dongle", true, true));
        }
        l.push(e(MIC_ROLE, HX, "i-hx", true, false));
        l.push(e(MIC_ROLE, DMIC, "i-dongle", true, true));
        l
    }

    fn saved() -> Saved {
        Saved::from_lists(&sonar(), &Saved::default())
    }

    fn now<'a>(lists: &'a [Entry], output: &'a str, mic: &'a str) -> Now<'a> {
        Now { lists, output: Some(output), mic: Some(mic), output_came_back: false, mic_came_back: false }
    }

    const LISTS: &str = r#"{"chatRender":[{"isPrevious":false,"isNext":false,"label":"Headphones (2- Arctis Nova 7)","isActive":true,"isSteelseriesWirelessSupported":true,"isSteelseriesWirelessConnected":false,"id":"{0.0.0.00000000}.{067c}","isExcluded":false},{"label":"VG27AQ3A (NVIDIA High Definition Audio)","isActive":true,"id":"{0.0.0.00000000}.{879a}","isExcluded":false},{"label":"Headphones (GAMING DONGLE)","isActive":true,"id":"{0.0.0.00000000}.{5813}","isExcluded":true}],"game":[],"media":[],"aux":[],"chatCapture":[{"label":"Microphone (HyperX Quadcast)","isActive":true,"id":"{0.0.1.00000000}.{d8a7}","isExcluded":false}]}"#;

    #[test]
    fn lists_are_read_with_their_flags() {
        let l = parse_lists(LISTS);
        assert_eq!(l.len(), 4);
        assert_eq!((l[0].role.as_str(), l[0].label.as_str(), l[0].active, l[0].excluded), ("chatRender", NOVA, true, false));
        assert!(l[0].wireless_off && !l[0].usable(), "dongle in, headset off");
        assert!(l[1].usable() && !l[1].wireless_off);
        assert!(l[2].excluded && !l[2].usable());
        assert_eq!((l[3].role.as_str(), l[3].id.as_str()), (MIC_ROLE, "{0.0.1.00000000}.{d8a7}"));
        assert!(parse_lists("{}").is_empty());
    }

    #[test]
    fn keys_ignore_the_number_windows_adds() {
        assert_eq!(key("Headphones (2- Arctis Nova 7)"), key("Headphones (Arctis Nova 7)"));
        assert_eq!(key("Realtek Digital Output (2- Realtek(R) Audio)"), key("Realtek Digital Output (Realtek(R) Audio)"));
        assert_ne!(key("Headphones (Arctis Nova 7)"), key("Headset (Arctis Nova 7 Hands-Free)"));
    }

    #[test]
    fn saving_takes_sonars_order_and_exclusions() {
        let s = saved();
        assert_eq!(s.outputs, vec![NOVA, MON, STEAM], "connected devices only, in Sonar's order");
        assert_eq!(s.outputs_excluded, vec![DONGLE]);
        assert_eq!(s.mics, vec![HX]);
        assert_eq!(s.mics_excluded, vec![DMIC]);
        assert_eq!(s.summary(), "Arctis Nova 7 \u{2192} VG27AQ3A \u{2192} Steam Streaming Speakers \u{b7} mic HyperX Quadcast");
    }

    #[test]
    fn saving_again_keeps_devices_that_are_off_in_their_place() {
        // The headset's dongle is unplugged and the owner adds a new mic, then saves again.
        let mut l: Vec<Entry> = sonar().into_iter().filter(|x| x.id != "o-nova").collect();
        l.push(e(MIC_ROLE, "Microphone (Yeti)", "i-yeti", true, false));
        let s = Saved::from_lists(&l, &saved());
        assert_eq!(s.outputs, vec![NOVA, MON, STEAM], "the headset stays first");
        assert_eq!(s.mics, vec![HX, "Microphone (Yeti)"]);
        // Two saved devices off at once keep their order.
        let l: Vec<Entry> = sonar().into_iter().filter(|x| x.id != "o-nova" && x.id != "o-mon").collect();
        assert_eq!(Saved::from_lists(&l, &saved()).outputs, vec![NOVA, MON, STEAM]);
        // A device excluded since the last save leaves the order.
        let l: Vec<Entry> = sonar().into_iter().map(|mut x| { if x.id == "o-steam" { x.excluded = true; } x }).collect();
        let s = Saved::from_lists(&l, &saved());
        assert_eq!(s.outputs, vec![NOVA, MON]);
        assert!(has(&s.outputs_excluded, STEAM));
    }

    #[test]
    fn nothing_to_do_when_sonar_matches_the_save() {
        let l = sonar();
        assert!(plan(&saved(), &now(&l, "o-nova", "i-hx")).is_empty());
        assert!(plan(&Saved::default(), &now(&l, "o-dongle", "i-dongle")).is_empty(), "nothing saved yet");
    }

    #[test]
    fn a_device_that_came_back_unexcluded_is_excluded_again() {
        // Windows renumbered the dongle: a new id, not excluded, in every output list.
        let mut l = sonar();
        for r in OUTPUT_ROLES {
            l.push(e(r, "Headphones (2- GAMING DONGLE)", "o-dongle2", true, false));
        }
        let p = plan(&saved(), &now(&l, "o-nova", "i-hx"));
        let excluded: Vec<&str> = p.iter().filter_map(|a| match a { Act::Exclude { role, id, .. } if id == "o-dongle2" => Some(role.as_str()), _ => None }).collect();
        assert_eq!(excluded, OUTPUT_ROLES.to_vec());
        assert!(!p.iter().any(|a| matches!(a, Act::Output { .. })), "the sound stays on the headset");
    }

    #[test]
    fn a_saved_device_that_got_excluded_is_let_back_in() {
        let l: Vec<Entry> = sonar().into_iter().map(|mut x| { if x.id == "i-hx" { x.excluded = true; } x }).collect();
        let p = plan(&saved(), &now(&l, "o-nova", "i-dongle"));
        assert!(p.contains(&Act::Include { role: MIC_ROLE.into(), id: "i-hx".into(), name: HX.into() }));
    }

    #[test]
    fn the_order_goes_back_with_moves_up_only() {
        // Sonar dropped the headset (it went away for a moment) to below the old MX-EP115 entry.
        let mut l = sonar();
        let mut game: Vec<Entry> = l.iter().filter(|x| x.role == "game").cloned().collect();
        l.retain(|x| x.role != "game");
        let nova = game.remove(0);
        game.insert(3, nova); // mon, steam, old, nova, dongle
        l.extend(game);
        let p = plan(&saved(), &now(&l, "o-nova", "i-hx"));
        assert_eq!(p, vec![Act::Move { role: "game".into(), id: "o-nova".into(), before: "o-mon".into(), name: NOVA.into() }]);
    }

    #[test]
    fn the_mic_goes_back_to_the_saved_one() {
        let l = sonar();
        let p = plan(&saved(), &now(&l, "o-nova", "i-dongle"));
        assert_eq!(p, vec![Act::Mic { id: "i-hx".into(), name: HX.into() }]);
        // The saved mic is unplugged: the mic is left alone.
        let l: Vec<Entry> = sonar().into_iter().filter(|x| x.id != "i-hx").collect();
        assert!(plan(&saved(), &now(&l, "o-nova", "i-dongle")).is_empty());
    }

    #[test]
    fn the_headset_turned_off_sends_the_sound_to_the_monitor_and_back() {
        let off: Vec<Entry> = sonar().into_iter().map(|mut x| { if x.id == "o-nova" { x.wireless_off = true; } x }).collect();
        assert_eq!(plan(&saved(), &now(&off, "o-nova", "i-hx")), vec![Act::Output { id: "o-mon".into(), name: MON.into() }]);
        // On again: back to the headset only because it came back.
        let l = sonar();
        assert!(plan(&saved(), &now(&l, "o-mon", "i-hx")).is_empty(), "the monitor picked by hand stays");
        let mut n = now(&l, "o-mon", "i-hx");
        n.output_came_back = true;
        assert_eq!(plan(&saved(), &n), vec![Act::Output { id: "o-nova".into(), name: NOVA.into() }]);
    }

    #[test]
    fn a_new_headset_picked_by_hand_is_left_alone() {
        let mut l = sonar();
        for r in OUTPUT_ROLES {
            l.push(e(r, "Headphones (AirPods Pro)", "o-pods", true, false));
        }
        assert!(plan(&saved(), &now(&l, "o-pods", "i-hx")).is_empty(), "never moved, never excluded");
        // Unplugged: back to the best saved output.
        let gone: Vec<Entry> = l.iter().cloned().map(|mut x| { if x.id == "o-pods" { x.active = false; } x }).collect();
        assert_eq!(plan(&saved(), &now(&gone, "o-pods", "i-hx")), vec![Act::Output { id: "o-nova".into(), name: NOVA.into() }]);
        // The Nova 7 turns on: it wins again.
        let mut n = now(&l, "o-pods", "i-hx");
        n.output_came_back = true;
        assert_eq!(plan(&saved(), &n), vec![Act::Output { id: "o-nova".into(), name: NOVA.into() }]);
        assert_eq!(unknown_devices(&saved(), &l), vec!["Headphones (AirPods Pro)"]);
        assert!(unknown_devices(&saved(), &sonar()).is_empty());
    }

    #[test]
    fn names_for_notices() {
        assert_eq!(inner_name(HX), "HyperX Quadcast");
        assert_eq!(inner_name("Microphone (2- Arctis Nova 7)"), "Arctis Nova 7");
        assert_eq!(inner_name("Headset Microphone (Wireless Controller)"), "Wireless Controller");
        assert_eq!(inner_name("Plain"), "Plain");
    }

    #[test]
    fn act_paths_encode_ids() {
        let m = Act::Move { role: "game".into(), id: "{a}".into(), before: "{b}".into(), name: String::new() };
        assert_eq!(act_paths(&m), vec!["/fallbackSettings/setDevicePosition/game/%7Ba%7D/%7Bb%7D"]);
        assert_eq!(act_paths(&Act::Mic { id: "{m}".into(), name: String::new() }), vec!["/classicRedirections/mic/deviceId/%7Bm%7D"]);
        assert_eq!(act_paths(&Act::Output { id: "{o}".into(), name: String::new() }).len(), 4);
        assert_eq!(act_paths(&Act::Exclude { role: "aux".into(), id: "{x}".into(), name: String::new() }), vec!["/fallbackSettings/excludeDevice/aux/%7Bx%7D"]);
    }

    #[test]
    fn escaped_quotes_in_names() {
        let j = r#"[{"friendlyName":"Speakers (My \"Big\" Amp)","id":"x","dataFlow":"render","isVad":false}]"#;
        assert_eq!(parse_outputs(j)[0].name, "Speakers (My \"Big\" Amp)");
    }
}
