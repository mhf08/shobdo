//! The user's own words, kept next to the choices.
//!
//! All words are one registry value. Windows replaces a value as a whole, so an app that reads
//! while the settings window writes gets the old list or the new one, never half of one.

use windows::core::{Result, HSTRING};
use windows::Win32::System::Registry::*;

const VALUE: &str = "Words";
pub const MOST_WORDS: usize = 5_000;
const LONGEST_TYPED: usize = 30;
const LONGEST_BANGLA: usize = 200;
/// In bytes. More than the most and longest words can take.
pub const LARGEST: usize = 5 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnWord {
    /// English letters to type for it. Empty: found by its sound.
    pub typed: String,
    pub bangla: String,
}

impl OwnWord {
    /// Tidies what the user wrote. `None` if it cannot be a word.
    pub fn new(typed: &str, bangla: &str) -> Option<OwnWord> {
        let typed = typed.trim();
        // The single-character forms of ড় ঢ় য়, as everywhere in the keyboard.
        let bangla = bangla.trim().replace("ড\u{09BC}", "\u{09DC}").replace("ঢ\u{09BC}", "\u{09DD}").replace("য\u{09BC}", "\u{09DF}");
        let fine = typed.len() <= LONGEST_TYPED
            && typed.bytes().all(|b| b.is_ascii_alphabetic())
            && !bangla.is_empty()
            && bangla.chars().count() <= LONGEST_BANGLA
            && !bangla.chars().any(|c| c.is_control() || is_hidden(c))
            // Without letters to type, only its Bangla sound can find it.
            && (!typed.is_empty() || bangla.chars().any(|c| ('\u{0985}'..='\u{09B9}').contains(&c)));
        fine.then(|| OwnWord { typed: typed.to_owned(), bangla })
    }
}

/// Marks that turn text around or break the line without being seen. A list from a stranger could use
/// them to show one thing and type another. The joiners U+200C and U+200D are ordinary Bangla.
pub(crate) fn is_hidden(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// One word on each line: letters, tab, Bangla. Also the format of a saved file.
pub fn to_text(words: &[OwnWord]) -> String {
    words.iter().map(|w| format!("{}\t{}\n", w.typed, w.bangla)).collect()
}

/// Skips lines that make no sense, so damage costs only the damaged words.
pub fn from_text(text: &str) -> Vec<OwnWord> {
    let mut words = Vec::new();
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let word = line.split_once('\t').and_then(|(typed, bangla)| OwnWord::new(typed, bangla));
        if let Some(word) = word.filter(|w| words.len() < MOST_WORDS && !words.contains(w)) {
            words.push(word);
        }
    }
    words
}

/// The saved bytes. Compare them with the last ones to see whether anything changed.
pub fn read(key: &str) -> Vec<u8> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(VALUE));
    let mut size = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_BINARY, None, None, Some(&mut size)).is_err() || size as usize > LARGEST {
            return Vec::new();
        }
        let mut bytes = vec![0u8; size as usize];
        // Fails if the list grew in between. The next word reads it again.
        match RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_BINARY, None, Some(bytes.as_mut_ptr() as *mut _), Some(&mut size)).is_ok() {
            true => bytes.truncate(size as usize),
            false => bytes.clear(),
        }
        bytes
    }
}

pub fn parse(bytes: &[u8]) -> Vec<OwnWord> {
    from_text(&String::from_utf8_lossy(bytes))
}

pub fn save(key: &str, words: &[OwnWord]) -> Result<()> {
    let bytes = to_text(words).into_bytes();
    unsafe {
        let (key, name) = (HSTRING::from(key), HSTRING::from(VALUE));
        RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_BINARY.0, Some(bytes.as_ptr() as *const _), bytes.len() as u32).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_survive_saving_and_damage() {
        let key = format!("{} words", crate::test_key());
        assert!(parse(&read(&key)).is_empty());
        let words = vec![OwnWord::new("nfs", "নাফিস").unwrap(), OwnWord::new("", " বায\u{09BC}েজিদ ").unwrap(), OwnWord::new("adr", "১২ মিরপুর রোড, ঢাকা").unwrap()];
        assert_eq!(words[1].bangla, "বা\u{09DF}েজিদ");
        save(&key, &words).unwrap();
        assert_eq!(parse(&read(&key)), words);

        let mut damaged = b"\xFF\xFE no tab\nnfs\t\xE0\n12\tx\n".to_vec();
        damaged.extend(to_text(&words[2..]).bytes());
        assert!(parse(&damaged).contains(&words[2]));
        save(&key, &[]).unwrap();
        assert!(parse(&read(&key)).is_empty());
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)).ok().unwrap() };
    }

    #[test]
    fn words_that_cannot_work_are_refused() {
        for (typed, bangla) in [("a b", "ক"), ("a1", "ক"), ("ab", ""), ("ab", "ক\nখ"), ("", "hello"), ("", "।"), ("ab", "ক\u{202E}খ"), ("ab", "ক\u{2028}খ")] {
            assert_eq!(OwnWord::new(typed, bangla), None, "{typed} {bangla}");
        }
        assert!(OwnWord::new("", "র\u{200D}\u{09CD}যাব").is_some(), "the joiners are needed");
    }
}
