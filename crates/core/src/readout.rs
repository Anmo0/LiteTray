//! An Arabic countdown ("الفجر 7س 44د") cut into the pieces it is drawn from, so the taskbar can
//! place each one: words, numbers and unit letters read from the right with air between them, and
//! a number that counts down never pushes its neighbours around.

/// A piece that is drawn in one go, and the space before it (to its right), as a share of the
/// text size.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub gap: f32,
}

/// Between two words, and between a number and its unit letter.
const WORD: f32 = 0.34;
const UNIT: f32 = 0.14;

fn arabic(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c)
}

/// The pieces from right to left, or None for a text without Arabic.
pub fn arabic_pieces(text: &str) -> Option<Vec<Piece>> {
    if !text.chars().any(arabic) {
        return None;
    }
    let mut out: Vec<Piece> = Vec::new();
    let mut space = false;
    for c in text.chars() {
        if c == ' ' {
            space = true;
            continue;
        }
        match out.last_mut() {
            Some(p) if !space && p.text.chars().next_back().is_some_and(arabic) == arabic(c) => p.text.push(c),
            last => {
                let gap = match last {
                    None => 0.0,
                    Some(_) if space => WORD,
                    Some(_) => UNIT,
                };
                out.push(Piece { text: c.to_string(), gap });
            }
        }
        space = false;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(t: &str) -> Vec<(String, f32)> {
        arabic_pieces(t).unwrap().into_iter().map(|p| (p.text, p.gap)).collect()
    }

    #[test]
    fn a_countdown_reads_from_the_right() {
        let want = [("الفجر", 0.0), ("7", WORD), ("س", UNIT), ("44", WORD), ("د", UNIT)];
        assert_eq!(cut("الفجر 7س 44د"), want.map(|(t, g)| (t.to_string(), g)));
        assert_eq!(cut("25د"), [("25".to_string(), 0.0), ("د".to_string(), UNIT)]);
    }

    #[test]
    fn less_than_a_minute_stays_with_its_number() {
        assert_eq!(cut("الإقامة <1د")[1], ("<1".to_string(), WORD));
    }

    #[test]
    fn english_is_left_alone() {
        assert_eq!(arabic_pieces("Fajr 7h 44m"), None);
        assert_eq!(arabic_pieces("54%"), None);
    }

    #[test]
    fn the_bundled_font_has_every_letter_the_countdowns_use() {
        // The character map of crates/app/fonts/litetray_arabic.ttf (format 4 or 12, Windows).
        let font = include_bytes!("../../app/fonts/litetray_arabic.ttf");
        let u16_at = |o: usize| u16::from_be_bytes([font[o], font[o + 1]]) as usize;
        let u32_at = |o: usize| u32::from_be_bytes([font[o], font[o + 1], font[o + 2], font[o + 3]]) as usize;
        let cmap = (0..u16_at(4)).map(|i| 12 + i * 16).find(|&t| &font[t..t + 4] == b"cmap").map(|t| u32_at(t + 8)).unwrap();
        let sub = (0..u16_at(cmap + 2)).map(|i| cmap + u32_at(cmap + 8 + i * 8)).find(|&s| u16_at(s) == 4).unwrap();
        let n = u16_at(sub + 6) / 2;
        let has = |c: char| (0..n).any(|i| (u16_at(sub + 16 + n * 2 + i * 2)..=u16_at(sub + 14 + i * 2)).contains(&(c as usize)));
        let mut texts: Vec<String> = (0..6).map(|i| crate::prayer::Lang::Ar.name(i).to_string()).collect();
        texts.push("الإقامة <0123456789:سد".into());
        for c in texts.concat().chars().filter(|c| *c != ' ') {
            assert!(has(c), "{c:?} is missing");
        }
    }
}
