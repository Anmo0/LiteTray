//! Is a line of chat in the wrong keyboard layout? Said only when it is clear: what the text would
//! be on the other layout has to be much likelier, as English or Arabic chat, than what it is now.
//! Every word is weighed by its letters and, where it is a known one, by how common it is
//! (`data/chat`, made by `make.py` there). Only the text given is looked at; nothing is kept.

use crate::layout_fix::{convert, detect, Direction, KeyMap};

/// How much likelier the other form has to be: e^3, 20 times. Lower fixes a little more and spoils
/// much more (docs/TESTING.md has the numbers). Costs are -ln(probability) * 16.
const CLEAR: i32 = 3 * 16;
/// Longer than any chat line: left alone.
const LONGEST: usize = 600;

struct Lang {
    letters: &'static str,
    /// The cost of a letter after two others.
    tri: &'static [u8],
    /// Lines of "word cost".
    words: &'static str,
    arabic: bool,
}

static ENGLISH: Lang = Lang { letters: "abcdefghijklmnopqrstuvwxyz'", tri: include_bytes!("../data/chat/en.tri"), words: include_str!("../data/chat/en.words"), arabic: false };
static ARABIC: Lang = Lang { letters: "ءابةتثجحخدذرزسشصضطظعغفقكلمنهويىئؤ", tri: include_bytes!("../data/chat/ar.tri"), words: include_str!("../data/chat/ar.words"), arabic: true };

/// Keys that are letters on the Arabic layout and signs on the English one.
fn is_sign_key(c: char) -> bool {
    ";,./'[]`\\{}<>|".contains(c)
}

fn is_arabic_letter(c: char) -> bool {
    matches!(c, '\u{0620}'..='\u{064A}' | '\u{0671}'..='\u{06D3}') && c != '\u{0640}'
}

/// "hahahaha" as "haha" and "yeeees" as "yees": however long it goes on, it is one word.
fn squeeze(w: &[char]) -> Vec<char> {
    let mut out = w.to_vec();
    for len in [1, 2] {
        let mut i = 0;
        while i + 3 * len <= out.len() {
            if out[i..i + len] == out[i + len..i + 2 * len] && out[i..i + len] == out[i + 2 * len..i + 3 * len] {
                out.drain(i..i + len);
            } else {
                i += 1;
            }
        }
    }
    out
}

impl Lang {
    fn word(&self, w: &[char]) -> i32 {
        let signs = self.letters.chars().count() + 2;
        let at = |c: char| self.letters.chars().position(|l| l == c).map_or(signs - 1, |i| i + 1);
        let (mut a, mut b, mut cost) = (0, 0, 11); // -ln(0.5) * 16: the letters' share
        for c in w.iter().map(|&c| at(c)).chain([0]) {
            cost += self.tri[(a * signs + b) * signs + c] as i32;
            (a, b) = (b, c);
        }
        let key: String = w.iter().collect::<String>() + " ";
        let line = self.words.split('\n').find_map(|l| l.strip_prefix(key.as_str()));
        line.and_then(|n| n.parse().ok()).map_or(cost, |n: i32| n.min(cost))
    }

    /// The cost of what stands between two spaces.
    fn token(&self, t: &str) -> i32 {
        let clean: Vec<char> = if self.arabic {
            let same = |c| if matches!(c, 'أ' | 'إ' | 'آ' | 'ٱ') { 'ا' } else { c };
            t.chars().filter(|c| !matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}')).map(same).collect()
        } else {
            t.chars().map(|c| if c == '\u{2019}' { '\'' } else { c.to_ascii_lowercase() }).collect()
        };
        let around = |c: &char| c.is_ascii_digit() || if self.arabic { "،؟؛.!,:\"()…?'*-~_^".contains(*c) } else { ".,!?:;\"()…*-~'[]_^/`<>{}\\|".contains(*c) };
        let Some(first) = clean.iter().position(|c| !around(c)) else { return 12 * 16 };
        let last = clean.iter().rposition(|c| !around(c)).unwrap_or(first);
        let mut cost = self.word(&squeeze(&clean[first..=last]));
        if !self.arabic {
            // A sign before a word, or a rare one after it, is most likely an Arabic letter's key.
            cost += clean[..first].iter().filter(|c| is_sign_key(**c)).count() as i32 * 7 * 16;
            for c in clean[last + 1..].iter().take(4) {
                cost += match c {
                    '!' | '?' | '0'..='9' | ':' | '(' | ')' => 0,
                    ',' | '.' => 11,
                    _ => 7 * 16,
                };
            }
        }
        cost
    }
}

/// ":D", ";p", "xD", "D:": letters of no language.
fn is_face(t: &str) -> bool {
    let eyes = |c| matches!(c, ':' | ';' | '=');
    let mouth = |c: &char| "DPpOoxX3)(/|".contains(*c);
    let c: Vec<char> = t.chars().collect();
    match c.as_slice() {
        [e, '\'' | '-', m @ ..] | [e, m @ ..] if (eyes(*e) || matches!(e, 'x' | 'X')) && !m.is_empty() && m.iter().all(mouth) => true,
        [m @ .., e] => eyes(*e) && !m.is_empty() && m.iter().all(|c| matches!(c, 'D' | '(' | ')')),
        _ => false,
    }
}

const LAM_ALEF: &str = "لا";

/// "لا" comes from B, and from G and H: whichever makes the likelier word ("right", not "ribt").
fn b_or_gh(text: &str, from: &KeyMap, to: &KeyMap) -> String {
    let apart = KeyMap { keys: from.keys.iter().filter(|k| k.2 != LAM_ALEF).cloned().collect() };
    text.split_inclusive(char::is_whitespace)
        .map(|t| {
            let (b, gh) = (convert(t, from, to), convert(t, &apart, to));
            if ENGLISH.token(gh.trim_end()) < ENGLISH.token(b.trim_end()) { gh } else { b }
        })
        .collect()
}

/// `text` as it was meant and the way it takes, when it is clearly typed in the wrong layout. None
/// when it is fine, and when it isn't clear.
pub fn fix_if_clear(text: &str, en: &KeyMap, ar: &KeyMap) -> Option<(String, Direction)> {
    if text.len() > LONGEST {
        return None;
    }
    let dir = detect(text)?;
    let (from, to, now, then) = match dir {
        Direction::ToArabic => (en, ar, &ENGLISH, &ARABIC),
        Direction::ToEnglish => (ar, en, &ARABIC, &ENGLISH),
    };
    let letter = |c: char| if now.arabic { is_arabic_letter(c) } else { c.is_ascii_alphabetic() };
    if text.chars().filter(|&c| letter(c) || (!now.arabic && is_sign_key(c))).count() < 2 {
        return None; // one letter says nothing
    }
    let mut out = convert(text, from, to);
    if dir == Direction::ToEnglish && text.contains(LAM_ALEF) {
        out = b_or_gh(text, from, to);
    }
    if out == text || out.split_whitespace().count() != text.split_whitespace().count() {
        return None;
    }
    let gain: i32 = text
        .split_whitespace()
        .zip(out.split_whitespace())
        .filter(|(t, _)| t.chars().any(letter) && !is_face(t))
        .map(|(t, o)| now.token(t) - then.token(o))
        .sum();
    (gain > CLEAR).then_some((out, dir))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// US and Arabic (101), as Windows reports them.
    pub(crate) fn maps() -> (KeyMap, KeyMap) {
        let vk = [0xC0, 0x51, 0x57, 0x45, 0x52, 0x54, 0x59, 0x55, 0x49, 0x4F, 0x50, 0xDB, 0xDD, 0x41, 0x53, 0x44, 0x46, 0x47, 0x48, 0x4A, 0x4B, 0x4C, 0xBA, 0xDE, 0x5A, 0x58, 0x43, 0x56, 0x42, 0x4E, 0x4D, 0xBC, 0xBE, 0xBF];
        let plain = ("`qwertyuiop[]asdfghjkl;'zxcvbnm,./", "ذ ض ص ث ق ف غ ع ه خ ح ج د ش س ي ب ل ا ت ن م ك ط ئ ء ؤ ر لا ى ة و ز ظ");
        let shift = ("~QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>?", "ّ َ ً ُ ٌ لإ إ ‘ ÷ × ؛ < > ِ ٍ ] [ لأ أ ـ ، / : \" ~ ْ } { لآ آ ’ , . ؟");
        let (mut en, mut ar) = (Vec::new(), Vec::new());
        for (up, (e, a)) in [(false, plain), (true, shift)] {
            for ((v, e), a) in vk.iter().zip(e.chars()).zip(a.split(' ')) {
                en.push((*v, up, e.to_string()));
                ar.push((*v, up, a.to_string()));
            }
        }
        for m in [&mut en, &mut ar] {
            m.push((0x20, false, " ".into()));
            m.extend((0x30..=0x39).map(|v| (v, false, char::from(v as u8).to_string())));
        }
        // The two brackets change places on the Arabic layout.
        for (v, (e, a)) in (0x30..=0x39).zip(")!@#$%^&*(".chars().zip("(!@#$%^&*)".chars())) {
            en.push((v, true, e.to_string()));
            ar.push((v, true, a.to_string()));
        }
        (KeyMap { keys: en }, KeyMap { keys: ar })
    }

    fn fixed(t: &str) -> Option<String> {
        let (en, ar) = maps();
        fix_if_clear(t, &en, &ar).map(|f| f.0)
    }

    #[test]
    fn clear_ones_are_fixed() {
        for (typed, meant) in [
            ("hgsghl ugd;l", "السلام عليكم"),
            (",a hg,qu", "وش الوضع"),
            (";t, afhf", "كفو شباب"),
            ("اثممخ لعغس", "hello guys"),
            ("لل", "gg"),
            ("ىثثي اثشم", "need heal"),
            ("شىغ اثشمثق ؟", "any healer ?"),
            ("قهلافس فاث لاثسف بهلافثق :(", "rights the best fighter :)"),
            ("مخم", "lol"),
        ] {
            assert_eq!(fixed(typed).as_deref(), Some(meant), "{typed}");
        }
    }

    #[test]
    fn right_and_unclear_ones_stay() {
        for t in [
            "gg", "GG WP", "ez", "need heal pls", "hahahaha", ":D", "xD", "w8", "4v4", "b", "", "123", "???", "1 tp", "focus hela",
            "السلام عليكم", "كفو", "ههههههه", "يلا شباب ادخلو", "وين الهيلر", "صح", "لا", "gg السلام", "thor انتبه", "و",
        ] {
            assert_eq!(fixed(t), None, "{t}");
        }
        assert_eq!(fixed(&"hgsghl ".repeat(200)), None, "no chat line");
    }

    #[test]
    fn it_goes_on_but_is_one_word() {
        let s = |w: &str| squeeze(&w.chars().collect::<Vec<_>>()).into_iter().collect::<String>();
        assert_eq!([s("hahahahaha"), s("yeeeees"), s("ههههه"), s("hello")], ["haha", "yees", "هه", "hello"]);
    }
}
