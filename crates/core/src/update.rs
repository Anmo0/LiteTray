//! Update check logic: is a newer release out, where are its exe and checksum, and is a check due.

/// How often LiteTray asks GitHub for a newer release (owner, 2026-12-03: every 3 days).
pub const CHECK_EVERY_S: u64 = 3 * 24 * 60 * 60;

/// (major, minor, patch) from "v1.2.3", "1.2.3" or "1.2" (missing parts are 0).
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map(str::parse).transpose().ok()?.unwrap_or(0);
    let patch = parts.next().map(str::parse).transpose().ok()?.unwrap_or(0);
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// True when `remote` is a higher version than `current`.
pub fn is_newer(remote: &str, current: &str) -> bool {
    matches!((parse_version(remote), parse_version(current)), (Some(r), Some(c)) if r > c)
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Release {
    /// Without the leading "v".
    pub version: String,
    pub exe_url: String,
    pub sha_url: String,
    pub page_url: String,
}

/// The latest release from GitHub's `/releases/latest` reply, if it carries both the exe and
/// its `.sha256` file (a release without a checksum is never offered).
pub fn parse_latest(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    release(&v, false)
}

/// For test versions: the highest-versioned release in GitHub's `/releases` list, pre-releases
/// included (the owner publishes a test version as a pre-release; unticking "pre-release" later
/// makes it the latest for everyone). Drafts and releases without exe and checksum are skipped.
pub fn parse_newest(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.as_array()?
        .iter()
        .filter_map(|r| release(r, true))
        .filter_map(|r| parse_version(&r.version).map(|n| (n, r)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| r)
}

fn release(v: &serde_json::Value, prerelease_ok: bool) -> Option<Release> {
    if v["draft"].as_bool() == Some(true) || (!prerelease_ok && v["prerelease"].as_bool() == Some(true)) {
        return None;
    }
    let tag = v["tag_name"].as_str()?;
    let asset = |name: &str| {
        v["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(name))?["browser_download_url"].as_str().map(String::from)
    };
    Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        exe_url: asset("litetray.exe")?,
        sha_url: asset("litetray.exe.sha256")?,
        page_url: v["html_url"].as_str().unwrap_or("").to_string(),
    })
}

/// The hash from a `sha256sum`-style line ("<64 hex>  litetray.exe"), lower-case.
pub fn parse_sha256_file(text: &str) -> Option<String> {
    let h = text.split_whitespace().next()?.to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

/// A check is due when the last one is at least CHECK_EVERY_S old (or the clock went back).
pub fn check_due(now_s: u64, last_s: u64) -> bool {
    last_s == 0 || now_s < last_s || now_s - last_s >= CHECK_EVERY_S
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.10"), Some((1, 10, 0)));
        assert_eq!(parse_version("2.0.0-beta.1"), Some((2, 0, 0)));
        assert_eq!(parse_version("x"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert!(is_newer("v1.10.0", "1.9.9"), "10 > 9, not text order");
        assert!(is_newer("1.2.0", "1.1.0"));
        assert!(!is_newer("1.1.0", "1.1.0"));
        assert!(!is_newer("1.0.9", "1.1.0"));
        assert!(!is_newer("junk", "1.1.0"));
    }

    const LATEST: &str = r#"{
        "tag_name": "v1.2.0", "draft": false, "prerelease": false,
        "html_url": "https://github.com/Anmo0/LiteTray/releases/tag/v1.2.0",
        "assets": [
            {"name": "litetray.exe", "browser_download_url": "https://github.com/Anmo0/LiteTray/releases/download/v1.2.0/litetray.exe"},
            {"name": "litetray.exe.sha256", "browser_download_url": "https://github.com/Anmo0/LiteTray/releases/download/v1.2.0/litetray.exe.sha256"}
        ]
    }"#;

    #[test]
    fn latest_release_needs_exe_and_checksum() {
        let r = parse_latest(LATEST).unwrap();
        assert_eq!(r.version, "1.2.0");
        assert!(r.exe_url.ends_with("/litetray.exe"));
        assert!(r.sha_url.ends_with("/litetray.exe.sha256"));
        assert!(r.page_url.ends_with("/v1.2.0"));
        let no_sha = LATEST.replace("litetray.exe.sha256\"", "notes.txt\"");
        assert_eq!(parse_latest(&no_sha), None, "never offer a release without a checksum");
        assert_eq!(parse_latest(&LATEST.replace("\"prerelease\": false", "\"prerelease\": true")), None);
        assert_eq!(parse_latest("not json"), None);
    }

    #[test]
    fn test_versions_take_the_highest_release_pre_releases_included() {
        let pre = LATEST.replace("v1.2.0", "v1.3.0").replace("\"prerelease\": false", "\"prerelease\": true");
        let draft = LATEST.replace("v1.2.0", "v9.0.0").replace("\"draft\": false", "\"draft\": true");
        let no_sha = LATEST.replace("v1.2.0", "v2.0.0").replace("litetray.exe.sha256\"", "notes.txt\"");
        let list = format!("[{LATEST}, {pre}, {draft}, {no_sha}]");
        assert_eq!(parse_newest(&list).map(|r| r.version).as_deref(), Some("1.3.0"), "drafts and releases without a checksum are skipped");
        assert_eq!(parse_latest(&pre), None, "everyone else never sees a pre-release");
        assert_eq!(parse_newest(&format!("[{LATEST}]")).map(|r| r.version).as_deref(), Some("1.2.0"));
        assert_eq!(parse_newest("[]"), None);
        assert_eq!(parse_newest("{}"), None);
    }

    #[test]
    fn checksum_file_parses_first_token() {
        let h = "80b6f9d9b2a0d4c33f4e0e8a1b0c3d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c";
        assert_eq!(parse_sha256_file(&format!("{}  litetray.exe\r\n", h.to_uppercase())).as_deref(), Some(h));
        assert_eq!(parse_sha256_file("abc  litetray.exe"), None);
        assert_eq!(parse_sha256_file(""), None);
    }

    #[test]
    fn checks_every_three_days() {
        let day = 24 * 60 * 60;
        assert!(check_due(1_000_000, 0), "never checked");
        assert!(!check_due(1_000_000 + 2 * day, 1_000_000));
        assert!(check_due(1_000_000 + 3 * day, 1_000_000));
        assert!(check_due(500, 1_000_000), "clock went back");
    }
}
