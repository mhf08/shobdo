//! Words the user added: names, places, short forms for long phrases.

use std::collections::HashMap;

use crate::{avro, english};

#[derive(Default)]
pub struct Own {
    /// What the user types for it, exactly.
    typed: HashMap<String, Vec<String>>,
    /// Words added without letters to type, by their rough sound.
    sound: HashMap<String, Vec<String>>,
}

pub struct Found {
    pub words: Vec<String>,
    /// These letters mean this word and nothing else, so it comes first.
    pub sure: bool,
}

impl Own {
    /// Pairs of (letters to type, Bangla). The letters may be empty.
    pub fn new(entries: &[(String, String)]) -> Self {
        let mut own = Own::default();
        for (typed, bangla) in entries {
            let (map, key) = if typed.is_empty() { (&mut own.sound, sound(bangla)) } else { (&mut own.typed, typed.clone()) };
            if !key.is_empty() {
                map.entry(key).or_default().push(bangla.clone());
            }
        }
        own
    }

    pub fn find(&self, typed: &str) -> Option<Found> {
        if self.typed.is_empty() && self.sound.is_empty() {
            return None;
        }
        self.whole(typed).or_else(|| {
            // নাফিস + er = নাফিসের. Not for phrases.
            english::ENDINGS.iter().find_map(|(letters, ending)| {
                let stem = typed.strip_suffix(letters).filter(|stem| stem.len() >= 2)?;
                let words: Vec<String> = self.whole(stem)?.words.iter().filter(|w| !w.contains(' ')).map(|w| english::join(w, ending)).collect();
                (!words.is_empty()).then_some(Found { words, sure: false })
            })
        })
    }

    fn whole(&self, typed: &str) -> Option<Found> {
        if let Some(words) = self.typed.get(typed) {
            return Some(Found { words: words.clone(), sure: true });
        }
        let exact = avro::convert(typed);
        let words = self.sound.get(&sound(&exact))?.clone();
        let sure = words.contains(&exact);
        Some(Found { words, sure })
    }
}

/// Letters people do not tell apart when they type fast become one; the
/// unwritten "o" and joined letters do not count. রহমান and রোহ্মান are the same.
fn sound(word: &str) -> String {
    word.chars()
        .filter_map(|c| {
            Some(match c {
                'অ' | 'ও' | 'ো' | '্' | '\u{200C}' | '\u{200D}' | 'ঁ' | ' ' => return None,
                'শ' | 'ষ' => 'স',
                'ণ' => 'ন',
                '\u{09DC}' | '\u{09DD}' => 'র',
                'য' | 'ঝ' => 'জ',
                'ট' | 'ৎ' => 'ত',
                'ঠ' => 'থ',
                'ড' => 'দ',
                'ঢ' => 'ধ',
                'ঙ' => 'ং',
                'ই' | 'ঈ' | 'ী' => 'ি',
                'উ' | 'ঊ' | 'ূ' => 'ু',
                'আ' => 'া',
                'এ' => 'ে',
                other => other,
            })
        })
        .collect()
}
