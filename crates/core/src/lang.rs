//! The language of the interface: English, or Arabic from one gettext file that the windows
//! (`@tr` in the .slint files, bundled by build.rs) and the texts made in Rust (`tr`, `fill`) share.
//!
//! An Arabic text that starts with a Latin word ("LiteTray ...") carries a right-to-left mark in
//! the file, or it would be laid out as an English sentence.

use std::borrow::Cow;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const ARABIC_PO: &str = include_str!("../lang/ar/LC_MESSAGES/litetray.po");
/// The right-to-left mark.
pub const RLM: char = '\u{200F}';

static ARABIC: AtomicBool = AtomicBool::new(false);

/// Turns the interface Arabic, or back to English.
pub fn set_arabic(on: bool) {
    ARABIC.store(on, Ordering::Relaxed);
}

pub fn arabic() -> bool {
    ARABIC.load(Ordering::Relaxed)
}

/// `text` in the language of the interface; one without a translation stays English.
pub fn tr(text: &'static str) -> &'static str {
    if arabic() { to_arabic(text).unwrap_or(text) } else { text }
}

/// `tr`, with its `{}` (in order) or `{0}`, `{1}` replaced by `args`.
pub fn fill(text: &'static str, args: &[&dyn Display]) -> String {
    put(tr(text), args)
}

pub fn to_arabic(text: &str) -> Option<&'static str> {
    // Sorted, and mostly pointing into the file itself: this stays in memory all day.
    static ALL: OnceLock<Vec<(Text, Text)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut all = parse(ARABIC_PO);
        all.sort();
        all.shrink_to_fit();
        all
    });
    all.binary_search_by(|e| (*e.0).cmp(text)).ok().map(|i| &*all[i].1)
}

fn put(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut n = 0;
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        let Some((which, after)) = after.split_once('}') else {
            out.push('{');
            rest = after;
            continue;
        };
        let i = which.parse().unwrap_or(n);
        n += 1;
        if let Some(a) = args.get(i) {
            out += &a.to_string();
        }
        rest = after;
    }
    out + rest
}

type Text = Cow<'static, str>;

/// The (msgid, msgstr) pairs of a .po file, without its header and untranslated entries.
fn parse(po: &'static str) -> Vec<(Text, Text)> {
    let mut all: Vec<(Text, Text)> = Vec::new();
    let mut in_id = false;
    for line in po.lines().map(str::trim) {
        let text = if let Some(t) = line.strip_prefix("msgid ") {
            all.push(Default::default());
            in_id = true;
            t
        } else if let Some(t) = line.strip_prefix("msgstr ") {
            in_id = false;
            t
        } else if line.starts_with('"') {
            line
        } else {
            continue;
        };
        let text = text.trim().trim_start_matches('"').strip_suffix('"').unwrap_or("");
        let text = if text.contains('\\') { Cow::Owned(text.replace("\\n", "\n").replace("\\\"", "\"")) } else { Cow::Borrowed(text) };
        if let Some(e) = all.last_mut() {
            *if in_id { &mut e.0 } else { &mut e.1 } += text;
        }
    }
    all.retain(|e| !e.0.is_empty() && !e.1.is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn puts_the_parts_where_the_text_wants_them() {
        assert_eq!(put("{} is at {}%.", &[&"Mouse", &8]), "Mouse is at 8%.");
        assert_eq!(put("{1}% in {0}", &[&"Mouse", &8]), "8% in Mouse");
        assert_eq!(put("a { b", &[]), "a { b");
        // A name with a bracket in it is left alone.
        assert_eq!(put("{} on", &[&"{0}"]), "{0} on");
    }

    #[test]
    fn reads_a_po_file() {
        let po = "msgid \"\"\nmsgstr \"\"\n\"Language: ar\\n\"\n\n# note\nmsgid \"A \\\"b\\\"\"\nmsgstr \"\"\n\"one \"\n\"two\"\n\nmsgid \"empty\"\nmsgstr \"\"\n";
        assert_eq!(parse(po), [("A \"b\"".into(), "one two".into())]);
    }

    fn holes(t: &str) -> usize {
        t.matches('{').count()
    }

    #[test]
    fn the_arabic_file_is_sound() {
        let all = parse(ARABIC_PO);
        assert!(all.len() > 200);
        let mut seen = std::collections::HashSet::new();
        for (en, ar) in &all {
            assert!(seen.insert(en), "twice in the file: {en}");
            assert_eq!(holes(en), holes(ar), "other placeholders: {en}");
            let first = ar.chars().find(|c| c.is_alphabetic());
            if first.is_some_and(|c| c.is_ascii()) && ar.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)) {
                assert!(ar.starts_with(RLM), "starts in Latin without a right-to-left mark: {ar}");
            }
        }
    }

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs" || x == "slint") {
                out.push(p);
            }
        }
    }

    /// The literal that starts at `text`, if one does.
    fn literal(text: &str) -> Option<String> {
        let t = text.trim_start().strip_prefix('"')?;
        let (mut out, mut esc) = (String::new(), false);
        for c in t.chars() {
            match c {
                _ if esc => {
                    out.push(if c == 'n' { '\n' } else { c });
                    esc = false;
                }
                '\\' => esc = true,
                '"' => return Some(out),
                _ => out.push(c),
            }
        }
        None
    }

    /// Nothing on screen is left in English, and nothing in the file is left over.
    #[test]
    fn every_text_has_its_arabic() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for d in ["core/src", "app/src", "app/ui"] {
            sources(&root.join(d), &mut files);
        }
        let mut used = std::collections::HashSet::new();
        for f in files.iter().filter(|f| !f.ends_with("lang.rs")) {
            let text = std::fs::read_to_string(f).unwrap();
            for call in ["@tr(", "tr(", "fill("] {
                for (i, _) in text.match_indices(call) {
                    let before = text[..i].chars().next_back().unwrap_or(' ');
                    if before.is_alphanumeric() || before == '_' || (call == "tr(" && before == '@') {
                        continue;
                    }
                    if let Some(t) = literal(&text[i + call.len()..]) {
                        assert!(to_arabic(&t).is_some(), "no Arabic for {t:?} ({})", f.display());
                        used.insert(t);
                    }
                }
            }
        }
        let left: Vec<_> = parse(ARABIC_PO).into_iter().map(|e| e.0).filter(|t| !used.contains(&**t)).collect();
        assert!(left.is_empty(), "in the file but used nowhere: {left:?}");
    }
}
