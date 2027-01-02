//! Layout fix: text typed with the wrong keyboard layout, converted key by key.
//! The key maps come from the layouts installed in Windows (ToUnicodeEx), so this
//! module only sees data: which text each (key, shift) produces in each layout.

/// What each key produces in one layout: (virtual key, shift, text). Text may be two
/// characters, e.g. the Arabic `b` key gives "لا".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    pub keys: Vec<(u16, bool, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// English-layout text that should have been Arabic.
    ToArabic,
    /// Arabic-layout text that should have been English.
    ToEnglish,
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Smart direction: whichever script has more letters is the one typed by mistake.
/// None when the text has no letters at all.
pub fn detect(text: &str) -> Option<Direction> {
    let arabic = text.chars().filter(|&c| is_arabic(c) && c.is_alphabetic()).count();
    let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    match (latin, arabic) {
        (0, 0) => None,
        (l, a) if a > l => Some(Direction::ToEnglish),
        _ => Some(Direction::ToArabic),
    }
}

/// A letter, not a mark or a symbol. Arabic harakat (fatha, kasra, …) count as alphabetic in
/// Unicode, so they are left out by hand: on their own they look like stray symbols.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !matches!(c as u32, 0x0300..=0x036F | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640)
}

/// Text typed on a Latin layout with Caps Lock on: most letters are capitals, and Shift gave
/// the few small ones. Two capitals at least, so "OK" or a single "A" alone stays as typed.
fn caps_lock_typed(chars: &[char]) -> bool {
    let upper = chars.iter().filter(|c| c.is_ascii_uppercase()).count();
    let lower = chars.iter().filter(|c| c.is_ascii_lowercase()).count();
    upper >= 2 && upper > lower
}

/// Converts `text` from the `from` layout to the `to` layout. Longest match first, so a
/// two-character key output ("لا") is taken as one key. Characters that the `from`
/// layout can't type (other script, newlines, emoji) are kept as they are.
///
/// Capital letters need care, because on the Arabic layout Shift gives harakat and symbols
/// (Shift+A = kasra, Shift+D = "]", Shift+I = "÷"). A capital is often not the owner's Shift:
/// - Caps Lock on while typing: most letters are capitals. Caps Lock doesn't change the
///   Arabic letters, so the case is flipped back first and each key is taken unshifted.
/// - A capital at the start of a word (apps like Word capitalize the first letter of a
///   sentence): if Shift on that key gives no letter in `to`, the key's plain output is used.
pub fn convert(text: &str, from: &KeyMap, to: &KeyMap) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let latin_from = from.keys.iter().any(|(_, s, t)| !s && t == "a");
    if latin_from && caps_lock_typed(&chars) {
        for c in chars.iter_mut() {
            if c.is_ascii_alphabetic() {
                *c = if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() };
            }
        }
    }
    let lookup = |vk: u16, shift: bool| to.keys.iter().find(|(v, s, _)| *v == vk && *s == shift).map(|(_, _, t)| t.as_str());
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'outer: while i < chars.len() {
        for len in [2usize, 1] {
            if i + len > chars.len() {
                continue;
            }
            let piece: String = chars[i..i + len].iter().collect();
            if let Some(&(vk, shift, _)) = from.keys.iter().find(|(_, _, t)| *t == piece) {
                if let Some(t) = lookup(vk, shift) {
                    let c = chars[i];
                    let word_start = i == 0 || !chars[i - 1].is_ascii_alphabetic();
                    let next_small = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
                    let auto_capital = latin_from && len == 1 && shift && c.is_ascii_uppercase() && word_start && next_small;
                    let t = match lookup(vk, false) {
                        Some(plain) if auto_capital && !t.chars().any(is_letter) => plain,
                        _ => t,
                    };
                    out.push_str(t);
                    i += len;
                    continue 'outer;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Text as a text box gives it back: only its line ends may differ.
pub fn same_text(a: &str, b: &str) -> bool {
    a.replace('\r', "") == b.replace('\r', "")
}

/// `text` (up to the caret) with the `converted` at its end undone. None if that isn't what it ends with.
pub fn put_back_at_end(text: &str, converted: &str, original: &str) -> Option<String> {
    let (text, converted) = (text.replace('\r', ""), converted.replace('\r', ""));
    text.strip_suffix(converted.as_str()).filter(|_| !converted.is_empty()).map(|before| format!("{before}{original}"))
}

/// `text` with the `converted` in it undone. None if it isn't there, or there more than once: which
/// one to undo would be a guess.
pub fn put_back_once(text: &str, converted: &str, original: &str) -> Option<String> {
    let (text, converted) = (text.replace('\r', ""), converted.replace('\r', ""));
    let at = text.find(&converted).filter(|at| !converted.is_empty() && text.rfind(&converted) == Some(*at))?;
    Some(format!("{}{original}{}", &text[..at], &text[at + converted.len()..]))
}

/// Text fixed on the clipboard only, for the owner to paste: both of its forms, and which is there now.
pub struct ByHand {
    original: String,
    converted: String,
    dir: Direction,
    back: bool,
}

impl ByHand {
    pub fn new(original: String, converted: String, dir: Direction) -> ByHand {
        ByHand { original, converted, dir, back: false }
    }

    /// The text LiteTray put on the clipboard last.
    pub fn is_shown(&self, clipboard: &str) -> bool {
        same_text(clipboard, if self.back { &self.original } else { &self.converted })
    }

    pub fn is_fixed(&self) -> bool {
        !self.back
    }

    /// The other form, and the way it takes the text.
    pub fn other(&self) -> (&str, Direction) {
        match (self.back, self.dir) {
            (true, d) => (&self.converted, d),
            (false, Direction::ToArabic) => (&self.original, Direction::ToEnglish),
            (false, Direction::ToEnglish) => (&self.original, Direction::ToArabic),
        }
    }

    /// The other form is on the clipboard now.
    pub fn turn(&mut self) {
        self.back = !self.back;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_hand_goes_back_and_forth() {
        let mut h = ByHand::new("hgsghl".into(), "السلام".into(), Direction::ToArabic);
        assert!(h.is_fixed() && h.is_shown("السلام") && !h.is_shown("hgsghl") && !h.is_shown("something copied since"));
        assert_eq!(h.other(), ("hgsghl", Direction::ToEnglish));
        h.turn();
        // Back as it was. The fixed text isn't taken for what is on the clipboard any more.
        assert!(!h.is_fixed() && h.is_shown("hgsghl") && !h.is_shown("السلام"));
        assert_eq!(h.other(), ("السلام", Direction::ToArabic));
    }

    // Small fixtures for the keys the tests use, as ToUnicodeEx reports them on this PC.
    fn us() -> KeyMap {
        let k = |vk: u16, s: bool, t: &str| (vk, s, t.to_string());
        KeyMap {
            keys: vec![
                k(0x48, false, "h"), k(0x48, true, "H"), k(0x47, false, "g"), k(0x47, true, "G"),
                k(0x53, false, "s"), k(0x4C, false, "l"), k(0x55, false, "u"), k(0x44, false, "d"),
                k(0xBA, false, ";"), k(0x42, false, "b"), k(0x42, true, "B"), k(0x46, false, "f"),
                k(0x20, false, " "), k(0xBC, false, ","), k(0xBF, true, "?"), k(0x31, false, "1"),
                k(0x45, false, "e"), k(0x4F, false, "o"),
                k(0x41, false, "a"), k(0x41, true, "A"), k(0x44, true, "D"), k(0x55, true, "U"),
                k(0x49, false, "i"), k(0x49, true, "I"), k(0x4B, false, "k"), k(0x4B, true, "K"),
                k(0x53, true, "S"), k(0x4C, true, "L"),
                k(0xC0, false, "`"), k(0x4E, false, "n"), k(0x4E, true, "N"), k(0x45, true, "E"),
            ],
        }
    }
    fn ar() -> KeyMap {
        let k = |vk: u16, s: bool, t: &str| (vk, s, t.to_string());
        KeyMap {
            keys: vec![
                k(0x48, false, "ا"), k(0x48, true, "أ"), k(0x47, false, "ل"), k(0x47, true, "لأ"),
                k(0x53, false, "س"), k(0x4C, false, "م"), k(0x55, false, "ع"), k(0x44, false, "ي"),
                k(0xBA, false, "ك"), k(0x42, false, "لا"), k(0x42, true, "لآ"), k(0x46, false, "ب"),
                k(0x20, false, " "), k(0xBC, false, "و"), k(0xBF, true, "؟"), k(0x31, false, "1"),
                k(0x45, false, "ث"), k(0x4F, false, "خ"),
                // Arabic (101) Shift layer: harakat and symbols, not letters.
                k(0x41, false, "ش"), k(0x41, true, "\u{0650}"), k(0x44, true, "]"), k(0x55, true, "‘"),
                k(0x49, false, "ه"), k(0x49, true, "÷"), k(0x4B, false, "ن"), k(0x4B, true, "،"),
                k(0x53, true, "\u{064D}"), k(0x4C, true, "/"),
                k(0xC0, false, "ذ"), k(0x4E, false, "ى"), k(0x4E, true, "آ"), k(0x45, true, "\u{064F}"),
            ],
        }
    }

    #[test]
    fn english_keys_to_arabic() {
        assert_eq!(convert("hgsghl ugd;l", &us(), &ar()), "السلام عليكم");
    }

    #[test]
    fn arabic_keys_back_to_english() {
        // "hello" typed on the Arabic layout. (A word holding "لا" is ambiguous: see the next test.)
        assert_eq!(convert("اثممخ", &ar(), &us()), "hello");
        assert_eq!(convert("عيك", &ar(), &us()), "ud;");
    }

    #[test]
    fn shift_layer_and_punctuation() {
        assert_eq!(convert("He,?", &us(), &ar()), "أثو؟");
        assert_eq!(convert("أثو؟", &ar(), &us()), "He,?");
    }

    #[test]
    fn two_character_keys_are_one_key() {
        assert_eq!(convert("bhfs", &us(), &ar()), "لاابس");
        assert_eq!(convert("لأ لآ", &ar(), &us()), "G B");
        // "لا" is both the b key and g+h; the single key wins (b is far more common in English).
        assert_eq!(convert("لا", &ar(), &us()), "b");
    }

    #[test]
    fn characters_the_layout_cannot_type_are_kept() {
        assert_eq!(convert("hgsghl\noz 😀", &us(), &ar()), "السلام\nخz 😀");
        assert_eq!(convert("hgsghl اثممخ", &us(), &ar()), "السلام اثممخ");
        assert_eq!(convert("", &us(), &ar()), "");
    }

    #[test]
    fn detect_by_majority_script() {
        assert_eq!(detect("hgsghl ugd;l"), Some(Direction::ToArabic));
        assert_eq!(detect("اثممخ صخقمي"), Some(Direction::ToEnglish));
        assert_eq!(detect("hgsghl اثممخ"), Some(Direction::ToArabic), "6 Latin letters vs 5 Arabic");
        assert_eq!(detect("اثممخ hi"), Some(Direction::ToEnglish));
        assert_eq!(detect("123 ,.?"), None);
        assert_eq!(detect(""), None);
    }

    #[test]
    fn capital_at_word_start_is_not_shift() {
        // Word and others capitalize the first letter; Shift+U (‘) and Shift+A (kasra) are no letters.
        assert_eq!(convert("Ugd;l", &us(), &ar()), "عليكم");
        assert_eq!(convert("hgsghl Ugd;l", &us(), &ar()), "السلام عليكم");
        assert_eq!(convert("Ahg", &us(), &ar()), "شال");
        // Shift that gives a letter stays: H is أ.
        assert_eq!(convert("He", &us(), &ar()), "أث");
        // After a letter, or alone, a capital is the owner's Shift: the Arabic comma, "]".
        assert_eq!(convert("ugd;lK hgsghl", &us(), &ar()), "عليكم، السلام");
        assert_eq!(convert("D", &us(), &ar()), "]");
    }

    #[test]
    fn caps_lock_text_is_taken_unshifted() {
        assert_eq!(convert("HGSGHL UGD;L", &us(), &ar()), "السلام عليكم");
        // Caps Lock on, Shift held for one key: the small letter was the shifted one (H = أ).
        assert_eq!(convert("hGSGHL", &us(), &ar()), "ألسلام");
        // The owner's real case: typed with Caps Lock, it used to come out "و÷ذأ /ُألأ ‘لأآ كلأأ/ك".
        assert_eq!(convert(",I`H LEHG UGN ;GHHL;", &us(), &ar()), "وهذا مثال على كلاامك");
        // One capital alone is not Caps Lock.
        assert_eq!(convert("He,?", &us(), &ar()), "أثو؟");
    }

    #[test]
    fn arabic_to_english_keeps_shift() {
        assert_eq!(convert("\u{0650}]÷", &ar(), &us()), "ADI");
    }

    #[test]
    fn undo_replaces_only_the_converted_text() {
        assert_eq!(put_back_at_end("gg السلام", "السلام", "hgsghl").as_deref(), Some("gg hgsghl"));
        assert_eq!(put_back_at_end("السلام السلام", "السلام", "hgsghl").as_deref(), Some("السلام hgsghl"));
        assert_eq!(put_back_at_end("السلام gg", "السلام", "hgsghl"), None);
        assert_eq!(put_back_once("gg السلام wp", "السلام", "hgsghl").as_deref(), Some("gg hgsghl wp"));
        // Twice in it, also overlapping, or not at all: nothing is replaced.
        assert_eq!(put_back_once("السلام السلام", "السلام", "hgsghl"), None);
        assert_eq!(put_back_once("ههه", "هه", "ii"), None);
        assert_eq!(put_back_once("gg", "السلام", "hgsghl"), None);
        assert_eq!((put_back_once("gg", "", "x"), put_back_at_end("gg", "", "x")), (None, None));
        // A text box may give line ends back its own way.
        assert!(same_text("a\r\nb", "a\nb") && !same_text("ab", "a"));
        assert_eq!(put_back_at_end("x\r\nأ\r\nب", "أ\nب", "H\nf").as_deref(), Some("x\nH\nf"));
    }
}
