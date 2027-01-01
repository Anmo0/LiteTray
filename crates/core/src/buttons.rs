//! The user's own buttons in the menu: each opens a program, a folder or a website. Kept in
//! settings.ini as one `[button]` section each, in their order. Opening them is `app::open`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Program,
    Folder,
    Site,
}

pub const KINDS: [Kind; 3] = [Kind::Program, Kind::Folder, Kind::Site];
const KIND_NAMES: [&str; 3] = ["program", "folder", "site"];

/// As many as the menu has room for.
pub const MOST: usize = 12;
/// Windows' own name for a program in the Start menu starts with this; the rest is its id.
pub const START_MENU: &str = r"shell:AppsFolder\";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Button {
    pub kind: Kind,
    pub name: String,
    /// A path, a program of the Start menu, or a web address.
    pub target: String,
    pub hidden: bool,
}

impl Button {
    /// Its number in the window, the same wherever it stands in the list.
    pub fn id(&self) -> i32 {
        // FNV-1a.
        (self.target.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) & 0x7FFF_FFFF) as i32
    }

    /// Something that may be opened: nothing else gets to Windows, whatever the file says.
    pub fn is_sound(&self) -> bool {
        if self.name.trim().is_empty() || self.target.chars().any(char::is_control) {
            return false;
        }
        match self.kind {
            Kind::Site => site(&self.target).as_deref() == Some(self.target.as_str()),
            Kind::Folder => is_absolute(&self.target),
            Kind::Program => is_absolute(&self.target) || self.target.strip_prefix(START_MENU).is_some_and(|id| !id.is_empty()),
        }
    }

    pub fn to_text(&self) -> String {
        format!("\n[button]\nname = {}\nkind = {}\nopen = {}\nhidden = {}\n", self.name, KIND_NAMES[self.kind as usize], self.target, self.hidden)
    }

    pub fn read(&mut self, key: &str, v: &str) {
        match key {
            "name" => self.name = clean_name(v),
            "kind" => self.kind = KIND_NAMES.iter().position(|n| *n == v).map_or(Kind::Program, |i| KINDS[i]),
            "open" => self.target = v.to_string(),
            "hidden" => self.hidden = v == "true",
            _ => {}
        }
    }
}

/// One line, and not endless.
pub fn clean_name(name: &str) -> String {
    name.chars().map(|c| if c.is_control() { ' ' } else { c }).take(40).collect::<String>().trim().to_string()
}

/// Adds one unless there is no room, it isn't sound, or its target has a button already.
pub fn add(all: &mut Vec<Button>, b: Button) -> bool {
    let new = b.is_sound() && all.len() < MOST && !all.iter().any(|x| x.target.eq_ignore_ascii_case(&b.target) || x.id() == b.id());
    if new {
        all.push(b);
    }
    new
}

/// Moves the one with this id that many places on, or back.
pub fn step(all: &mut [Button], id: i32, by: i32) {
    let Some(at) = all.iter().position(|b| b.id() == id) else { return };
    let to = (at as i32 + by).clamp(0, all.len() as i32 - 1) as usize;
    if to > at {
        all[at..=to].rotate_left(1);
    } else {
        all[to..=at].rotate_right(1);
    }
}

/// `C:\...` or `\\server\...`.
fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || (path.starts_with(r"\\") && b.len() > 3 && b[2] != b'\\' && b[2] != b'?' && b[2] != b'.')
}

/// The address of a website as typed or pasted, made whole: `youtube.com` is https://youtube.com.
/// None: it isn't one. Only http and https are, whatever other programs listen to.
pub fn site(typed: &str) -> Option<String> {
    let t = typed.trim();
    if t.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '`')) {
        return None;
    }
    let (scheme, rest) = match t.split_once("://") {
        Some((s, r)) => (Some(s.to_ascii_lowercase()), r),
        None => (None, t),
    };
    let host = host_of(rest)?;
    let name = host.split(':').next().unwrap_or(host);
    // A router or something on this PC has no certificate as a rule.
    let near = name == "localhost" || name.split('.').all(|p| p.parse::<u8>().is_ok());
    let scheme = match scheme.as_deref() {
        Some("http") => "http",
        Some("https") => "https",
        Some(_) => return None,
        None if near => "http",
        None => "https",
    };
    Some(format!("{scheme}://{rest}"))
}

/// The `name:port` at the start, if it is one.
fn host_of(rest: &str) -> Option<&str> {
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let (name, port) = host.split_once(':').unwrap_or((host, "1"));
    let sound = !name.is_empty() && name.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')) && (name.contains('.') || name.eq_ignore_ascii_case("localhost"));
    (sound && port.parse::<u16>().is_ok_and(|p| p > 0)).then_some(host)
}

/// `https://host` of a website: where its icon is asked for.
pub fn site_root(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    Some(format!("{scheme}://{}", host_of(rest)?))
}

/// What to call a website: "Youtube" for www.youtube.com, the whole name for mail.google.com.
pub fn site_name(url: &str) -> String {
    let host = url.split_once("://").and_then(|(_, r)| host_of(r)).unwrap_or(url);
    let host = host.split(':').next().unwrap_or(host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    let parts: Vec<&str> = host.split('.').collect();
    let country = parts.len() == 3 && parts[2].len() == 2 && matches!(parts[1], "com" | "co" | "gov" | "edu" | "org" | "net" | "ac");
    if parts.len() == 2 || country {
        let mut c = parts[0].chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    } else {
        host.to_string()
    }
}

/// What to call a file or a folder: its name without the ending, `D:` for a whole drive.
pub fn path_name(path: &str, folder: bool) -> String {
    let p = path.trim_end_matches('\\');
    let last = p.rsplit('\\').next().unwrap_or(p);
    let name = match last.rsplit_once('.') {
        Some((stem, _)) if !folder && !stem.is_empty() => stem,
        _ => last,
    };
    clean_name(name)
}

/// Where a page says its icon is: the best of its `<link rel="icon" href="...">`, as it is written
/// there. Only what comes with pixels; an SVG can't be drawn here.
pub fn icon_in(html: &str) -> Option<String> {
    // ASCII only, so every place in it is the same place in `html`.
    let low = html.to_ascii_lowercase();
    let mut best: Option<(u32, String)> = None;
    let mut from = 0;
    while let Some(i) = low[from..].find("<link") {
        let start = from + i;
        let Some(len) = low[start..].find('>') else { break };
        let tag = &html[start..start + len];
        from = start + len;
        let rel = attribute(tag, "rel").unwrap_or_default().to_ascii_lowercase();
        let apple = rel.starts_with("apple-touch-icon");
        if !apple && !rel.split_whitespace().any(|w| w == "icon") {
            continue;
        }
        let Some(href) = attribute(tag, "href").map(|h| h.replace("&amp;", "&")).filter(|h| !h.is_empty() && !h.starts_with("data:")) else { continue };
        let path = href.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
        if path.ends_with(".svg") || attribute(tag, "type").is_some_and(|t| t.contains("svg")) {
            continue;
        }
        let size = attribute(tag, "sizes").and_then(|s| s.to_ascii_lowercase().split(['x', ' ']).next().and_then(|n| n.parse::<u32>().ok())).unwrap_or(if apple { 180 } else { 16 });
        // Large enough for any scaling is enough; a small one only when there is nothing else.
        let worth = if size >= 64 { 1000 - size.min(900) } else { size };
        if best.as_ref().is_none_or(|b| worth > b.0) {
            best = Some((worth, href));
        }
    }
    best.map(|b| b.1)
}

/// The value of an attribute in a tag.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = low[from..].find(name) {
        let at = from + i;
        from = at + name.len();
        if !low[..at].ends_with(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'') {
            continue;
        }
        let Some(v) = tag[from..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        return Some(match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?.trim().to_string(),
            _ => v.split(|c: char| c.is_ascii_whitespace() || c == '>').next()?.to_string(),
        });
    }
    None
}

/// `href` as found on the page `page`, made a whole https address. None for anything else.
pub fn resolve(page: &str, href: &str) -> Option<String> {
    let root = site_root(page)?;
    let whole = if href.contains("://") {
        href.to_string()
    } else if let Some(rest) = href.strip_prefix("//") {
        format!("https://{rest}")
    } else if href.starts_with('/') {
        format!("{root}{href}")
    } else {
        let path = &page[root.len()..];
        let dir = &path[..path.split(['?', '#']).next().unwrap_or("").rfind('/').map_or(0, |i| i + 1)];
        format!("{root}{}{href}", if dir.is_empty() { "/" } else { dir })
    };
    site(&whole).filter(|u| u.starts_with("https://"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(kind: Kind, target: &str) -> Button {
        Button { kind, name: "x".into(), target: target.into(), hidden: false }
    }

    #[test]
    fn an_address_is_made_whole() {
        let s = |t| site(t);
        assert_eq!(s(" youtube.com ").as_deref(), Some("https://youtube.com"));
        assert_eq!(s("HTTP://example.com/a?b=c#d").as_deref(), Some("http://example.com/a?b=c#d"));
        assert_eq!(s("192.168.1.1").as_deref(), Some("http://192.168.1.1"));
        assert_eq!(s("localhost:8080/x").as_deref(), Some("http://localhost:8080/x"));
        assert_eq!(s("موقع.السعودية").as_deref(), Some("https://موقع.السعودية"));
        for bad in ["", "youtube", "a b.com", "javascript:alert(1)", "file:///C:/x", "file://host.com/x", "ms-settings:display", "https://", "https://user@evil.com", "x.com:99999", "x.com:0", "..", "https://a\".com", r"C:\Windows"] {
            assert_eq!(s(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_sound_targets_are_opened() {
        for ok in [b(Kind::Program, r"C:\Games\a.exe"), b(Kind::Program, r"shell:AppsFolder\Spotify"), b(Kind::Folder, r"D:\"), b(Kind::Folder, r"\\nas\films"), b(Kind::Site, "https://x.com")] {
            assert!(ok.is_sound(), "{ok:?}");
        }
        for bad in [b(Kind::Program, "calc.exe"), b(Kind::Program, "ms-settings:display"), b(Kind::Program, START_MENU), b(Kind::Folder, r"shell:AppsFolder\x"), b(Kind::Folder, r"\\?\C:\x"), b(Kind::Folder, r"\\.\pipe"), b(Kind::Site, "x.com"), b(Kind::Site, r"C:\a.exe"), b(Kind::Program, "https://x.com"), b(Kind::Program, "C:\\a\n.exe")] {
            assert!(!bad.is_sound(), "{bad:?}");
        }
    }

    #[test]
    fn names_are_found_by_themselves() {
        assert_eq!(site_name("https://www.youtube.com/feed"), "Youtube");
        assert_eq!(site_name("https://mail.google.com/mail"), "mail.google.com");
        assert_eq!(site_name("https://noon.com.sa"), "Noon");
        assert_eq!(site_name("http://192.168.1.1"), "192.168.1.1");
        assert_eq!(path_name(r"C:\Users\A\Desktop\Overwatch 2.lnk", false), "Overwatch 2");
        assert_eq!(path_name(r"D:\My.Films\", true), "My.Films");
        assert_eq!(path_name(r"D:\", true), "D:");
    }

    #[test]
    fn the_list_has_each_once_and_an_end() {
        let mut all = Vec::new();
        assert!(add(&mut all, b(Kind::Folder, r"C:\A")));
        assert!(!add(&mut all, b(Kind::Folder, r"c:\a")), "the same folder");
        assert!(!add(&mut all, b(Kind::Folder, "nonsense")));
        for i in 0..20 {
            add(&mut all, b(Kind::Folder, &format!(r"C:\{i}")));
        }
        assert_eq!(all.len(), MOST);
        let (first, second) = (all[0].id(), all[1].id());
        step(&mut all, first, 1);
        assert_eq!((all[0].id(), all[1].id()), (second, first));
        step(&mut all, first, -9);
        assert_eq!(all[0].id(), first);
        step(&mut all, first, 99);
        assert_eq!(all[MOST - 1].id(), first);
        step(&mut all, 1, 1);
    }

    #[test]
    fn finds_the_icon_a_page_names() {
        let page = r#"<html><head><LINK REL="stylesheet" href="a.css"><link rel='shortcut icon' href='/f.ico'>
            <link rel="icon" type="image/svg+xml" href="/i.svg"><link rel="icon" sizes="32x32" href=/32.png><link href="/96.png?v=1&amp;b=2" rel="icon" sizes="96x96">
            <link rel="apple-touch-icon" href="/big.png"></head>"#;
        assert_eq!(icon_in(page).as_deref(), Some("/96.png?v=1&b=2"));
        assert_eq!(icon_in("<link rel=\"icon\" href=\"data:,\"><link rel=\"mask-icon\" href=\"x\">"), None);
        assert_eq!(icon_in("<link rel=\"apple-touch-icon\" href=\"/big.png\"").as_deref(), None, "cut off");
        assert_eq!(icon_in("نص <link rel=icon href=x.png> نص").as_deref(), Some("x.png"));
    }

    #[test]
    fn an_icons_address_stays_on_https() {
        let r = |h| resolve("https://a.com/b/c?d/e", h);
        assert_eq!(r("/x.png").as_deref(), Some("https://a.com/x.png"));
        assert_eq!(r("x.png").as_deref(), Some("https://a.com/b/x.png"));
        assert_eq!(r("//cdn.a.com/x.png").as_deref(), Some("https://cdn.a.com/x.png"));
        assert_eq!(r("https://cdn.a.com/x.png").as_deref(), Some("https://cdn.a.com/x.png"));
        assert_eq!(r("http://a.com/x.png"), None);
        assert_eq!(r("file:///c:/x"), None);
        assert_eq!(resolve("https://a.com", "x.png").as_deref(), Some("https://a.com/x.png"));
    }
}
