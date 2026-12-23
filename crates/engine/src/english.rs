//! English words written in Bangla letters: "very" is ভেরি.
//!
//! riti reads letters by their Avro sound, so it finds নাইস for "nais" but not
//! for "nice". These words are looked up by their English spelling instead.
//! Abbreviations are spelled by the names of their letters: "IPE" is আইপিই.

use std::borrow::Cow;
use std::collections::HashMap;

const LIST: &str = include_str!("english.txt");

/// Bangla endings people add to English words, longest first.
pub(crate) const ENDINGS: [(&str, &str); 10] = [
    ("gulo", "গুলো"),
    ("der", "দের"),
    ("er", "ের"),
    ("te", "তে"),
    ("ke", "কে"),
    ("ta", "টা"),
    ("ti", "টি"),
    ("ra", "রা"),
    ("r", "ের"),
    ("e", "ে"),
];

#[rustfmt::skip]
const LETTERS: [&str; 26] = [
    "এ", "বি", "সি", "ডি", "ই", "এফ", "জি", "এইচ", "আই", "জে", "কে", "এল", "এম",
    "এন", "ও", "পি", "কিউ", "আর", "এস", "টি", "ইউ", "ভি", "ডব্লিউ", "এক্স", "ওয়াই", "জেড",
];

/// Capitals that Avro reads as one Bangla letter or conjunct: OI is ঐ.
pub(crate) const AVRO_CAPITALS: [&str; 10] = ["OI", "OU", "NG", "NN", "NT", "ND", "DD", "TT", "GG", "GN"];
const LONGEST_ABBREVIATION: usize = 6;

pub struct Found {
    pub word: String,
    /// False if the letters are as likely to mean a Bangla word.
    pub sure: bool,
}

pub struct English(HashMap<&'static str, (Cow<'static, str>, bool)>);

impl English {
    pub fn load() -> Self {
        let lines = LIST.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
        English(
            lines
                .filter_map(|line| {
                    let sure = !line.starts_with('?');
                    let line = line.trim_start_matches('?');
                    Some(match line.strip_prefix('=') {
                        Some(letters) => (letters, (spelled(letters).into(), sure)),
                        None => line.split_once(' ').map(|(english, bangla)| (english, (bangla.into(), sure)))?,
                    })
                })
                .collect(),
        )
    }

    pub fn find(&self, typed: &str) -> Option<Found> {
        let typed = typed.to_ascii_lowercase();
        if let Some((word, sure)) = self.0.get(typed.as_str()) {
            return Some(Found { word: word.to_string(), sure: *sure });
        }
        ENDINGS.iter().find_map(|(letters, ending)| {
            let stem = typed.strip_suffix(letters).filter(|stem| stem.len() >= 3)?;
            let (word, _) = self.0.get(stem)?;
            Some(Found { word: join(word, ending), sure: false })
        })
    }

    /// An abbreviation typed in capitals, alone or with a Bangla ending: IPE, IPEr.
    pub fn abbreviation(&self, typed: &str) -> Option<String> {
        let capitals = typed.bytes().take_while(u8::is_ascii_uppercase).count();
        let (stem, rest) = typed.split_at(capitals);
        let ending = match rest {
            "" if capitals >= 2 => None,
            _ if capitals >= 3 => Some(ENDINGS.iter().find(|(letters, _)| *letters == rest)?.1),
            _ => return None,
        };
        if AVRO_CAPITALS.contains(&stem) {
            return None;
        }
        let word = match self.0.get(stem.to_ascii_lowercase().as_str()) {
            Some((word, _)) => word.clone().into_owned(),
            None if capitals <= LONGEST_ABBREVIATION => spelled(stem),
            None => return None,
        };
        Some(ending.map_or(word.clone(), |ending| join(&word, ending)))
    }
}

fn spelled(letters: &str) -> String {
    letters.bytes().map(|b| LETTERS[(b.to_ascii_lowercase() - b'a') as usize]).collect()
}

/// মিটিং + ে = মিটিংয়ে, পার্টি + ের = পার্টির, অফিস + ের = অফিসের.
pub(crate) fn join(word: &str, ending: &str) -> String {
    let after_vowel = word.ends_with(|c| matches!(c, 'অ'..='ঔ' | 'া'..='ৌ'));
    match ending {
        "ের" if after_vowel => format!("{word}র"),
        "ে" if after_vowel => format!("{word}\u{09DF}ে"),
        "ের" | "ে" if word.ends_with('ং') => format!("{word}\u{09DF}{ending}"),
        _ => format!("{word}{ending}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn avros_capitals_are_all_known() {
        let table = crate::avro::CLUSTERS.iter().map(|(letters, _)| *letters);
        let mut capitals: Vec<_> = table.filter(|l| l.len() > 1 && l.bytes().all(|b| b.is_ascii_uppercase())).chain(["OI", "OU"]).collect();
        let mut known = super::AVRO_CAPITALS.to_vec();
        capitals.sort();
        known.sort();
        assert_eq!(capitals, known);
    }
}
