//! SteelSeries Sonar's local web API (classic mode), the parts LiteTray uses to switch Sonar's
//! output: the device list and the per-channel output ("classic redirections"). The JSON shapes
//! are fixed and small, so they are read with plain string scanning (no JSON dependency).
//!
//! Routes (found in Sonar's SoundStage.Api.dll, checked on the owner's PC 2026-11-30):
//! `GET /audioDevices?onlyConnected=true`, `GET /classicRedirections`,
//! `PUT /classicRedirections/<channel>/deviceId/<device id>` (POST/PATCH answer 405).

/// The render channels LiteTray moves together. The mic channel is never touched.
pub const OUTPUT_CHANNELS: [&str; 4] = ["game", "chat", "media", "aux"];

#[derive(Clone, Debug, PartialEq)]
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

/// `PUT` path that sets Sonar's master volume (clamped to 0.0-1.0).
pub fn master_volume_path(v: f32) -> String {
    format!("/volumeSettings/classic/Master/Volume/{:.3}", v.clamp(0.0, 1.0))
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
        assert_eq!(parse_master_volume("{}"), None);
    }

    #[test]
    fn master_volume_path_is_clamped() {
        assert_eq!(master_volume_path(0.5), "/volumeSettings/classic/Master/Volume/0.500");
        assert_eq!(master_volume_path(1.7), "/volumeSettings/classic/Master/Volume/1.000");
        assert_eq!(master_volume_path(-1.0), "/volumeSettings/classic/Master/Volume/0.000");
    }

    #[test]
    fn escaped_quotes_in_names() {
        let j = r#"[{"friendlyName":"Speakers (My \"Big\" Amp)","id":"x","dataFlow":"render","isVad":false}]"#;
        assert_eq!(parse_outputs(j)[0].name, "Speakers (My \"Big\" Amp)");
    }
}
