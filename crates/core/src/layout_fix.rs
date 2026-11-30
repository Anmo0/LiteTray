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

/// Converts `text` from the `from` layout to the `to` layout. Longest match first, so a
/// two-character key output ("لا") is taken as one key. Characters that the `from`
/// layout can't type (other script, newlines, emoji) are kept as they are.
pub fn convert(text: &str, from: &KeyMap, to: &KeyMap) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'outer: while i < chars.len() {
        for len in [2usize, 1] {
            if i + len > chars.len() {
                continue;
            }
            let piece: String = chars[i..i + len].iter().collect();
            if let Some((vk, shift, _)) = from.keys.iter().find(|(_, _, t)| *t == piece) {
                if let Some((_, _, t)) = to.keys.iter().find(|(v, s, _)| v == vk && s == shift) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(convert("hgsghl\nok 😀", &us(), &ar()), "السلام\nخk 😀");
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
}
