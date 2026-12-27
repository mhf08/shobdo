//! Turns typed English letters into Bangla candidates. No Windows code.
//!
//! The exact spelling comes from Avro's own rules (`avro.rs`). Other candidates
//! come from riti, whose panics are caught here: they must never reach an app.

mod avro;
mod english;
mod own;
mod picks;

use std::panic::{catch_unwind, AssertUnwindSafe};

use riti::{config::Config, context::RitiContext, keycodes::*};

/// The exact spelling is always among this many first candidates.
pub const FIRST_PAGE: usize = 4;

/// riti never frees its per-word cache, so it is reloaded after this many lookups.
const LOOKUPS_BEFORE_RELOAD: usize = 20_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Candidates {
    /// Bangla words, best first. Index 0 is the default. Emoji come last.
    pub words: Vec<String>,
    /// What was typed, in English letters. `None` when it is already in `words`.
    pub english: Option<String>,
}

pub struct Engine {
    /// The exact spelling always leads, as in Avro. Otherwise the best guess does.
    pub exact_first: bool,
    english: english::English,
    own: own::Own,
    picks: picks::Picks,
    riti: Option<RitiContext>,
    lookups: usize,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Engine { exact_first: false, english: english::English::load(), own: own::Own::default(), picks: picks::Picks::default(), riti: load_riti(), lookups: 0 }
    }

    /// The user's own words: (letters to type, Bangla). Empty letters mean "find it by its sound".
    pub fn set_own_words(&mut self, words: &[(String, String)]) {
        self.own = own::Own::new(words);
    }

    /// What the user chose before: (letters typed, Bangla), oldest first.
    pub fn set_picks(&mut self, picks: Vec<(String, String)>) {
        self.picks = picks::Picks::new(picks);
    }

    /// The user chose `shown` for `typed`. Returns what to remember, without marks around the word,
    /// or `None` if there is nothing new. English and emoji are for one time only.
    pub fn learn(&mut self, typed: &str, shown: &str) -> Option<(String, String)> {
        let (before, core, after) = split(typed);
        let word = shown.strip_prefix(self.exact(before).as_str())?.strip_suffix(self.exact(after).as_str())?;
        let bangla = word.chars().any(|c| ('\u{0985}'..='\u{09B9}').contains(&c));
        (bangla && self.picks.add(core, word)).then(|| (core.to_owned(), word.to_owned()))
    }

    /// The letter-by-letter Avro spelling of `typed`.
    pub fn exact(&self, typed: &str) -> String {
        avro::convert(typed)
    }

    pub fn candidates(&mut self, typed: &str) -> Candidates {
        if typed.is_empty() {
            return Candidates::default();
        }
        let exact = self.exact(typed);
        let (mut words, emoji): (Vec<String>, Vec<String>) =
            self.dictionary(typed).into_iter().partition(|w| !is_emoji(w));

        // Capitals mean "exactly this spelling". Otherwise the best guess leads,
        // and the exact spelling stays on the first page.
        // Numbers and punctuation have nothing to guess, unless they form an emoticon.
        let capitals = typed.bytes().any(|b| b.is_ascii_uppercase());
        let (before, core, after) = split(typed);
        // One digit alone also has an emoji and a word (5 is পাঁচ), but it is a number.
        let number = core.bytes().all(|b| b.is_ascii_digit());
        let no_letters = number || !typed.bytes().any(|b| b.is_ascii_alphabetic()) && emoji.is_empty();
        let (before, after) = (self.exact(before), self.exact(after));
        let dress = |word: String| format!("{before}{word}{after}");
        if let Some(found) = self.english.find(core) {
            raise(&mut words, dress(found.word), if found.sure { 0 } else { 1 });
        }
        if self.exact_first || capitals || no_letters {
            raise(&mut words, exact.clone(), 0);
        }
        if let Some(word) = self.english.abbreviation(core) {
            raise(&mut words, dress(word), self.exact_first as usize);
        }
        // The user asked for these letters to mean this word, so it leads even before the exact spelling.
        if let Some(found) = self.own.find(core) {
            for word in found.words.into_iter().rev() {
                raise(&mut words, dress(word), if found.sure { 0 } else { 1 });
            }
        }
        if let Some(word) = self.picks.find(core) {
            raise(&mut words, dress(word.to_owned()), self.exact_first as usize);
        }
        // Last, so that nothing above can push it out of sight.
        raise(&mut words, exact, FIRST_PAGE - 1);
        words.extend(emoji);

        // "`" is an Avro control mark, not something the user wants to see.
        let english = typed.replace('`', "");
        let english = (!english.is_empty() && !words.contains(&english)).then_some(english);
        Candidates { words, english }
    }

    fn dictionary(&mut self, typed: &str) -> Vec<String> {
        self.lookups += 1;
        if self.lookups > LOOKUPS_BEFORE_RELOAD {
            self.lookups = 0;
            self.riti = load_riti();
        }
        let Some(riti) = &self.riti else { return Vec::new() };
        let found = catch_unwind(AssertUnwindSafe(|| {
            riti.finish_input_session();
            let mut last = None;
            // riti builds suffixed words from the shorter prefixes it has just
            // seen, so it must be given every letter in turn.
            for c in typed.chars() {
                last = Some(riti.get_suggestion_for_key(key_code(c)?, 0, 0));
            }
            riti.finish_input_session();
            let list = last?;
            if list.is_lonely() {
                return None;
            }
            Some(list.get_suggestions().iter().map(|w| compose(w)).collect::<Vec<_>>())
        }));
        let mut words = match found {
            Ok(words) => words.unwrap_or_default(),
            Err(_) => {
                self.riti = load_riti();
                Vec::new()
            }
        };
        let mut seen = std::collections::HashSet::new();
        words.retain(|w| !w.is_empty() && seen.insert(w.clone()));
        words
    }
}

/// Puts `word` at `place`, unless it is already there or higher.
fn raise(words: &mut Vec<String>, word: String, place: usize) {
    if words.iter().position(|w| *w == word).map_or(true, |i| i > place) {
        words.retain(|w| *w != word);
        words.insert(place.min(words.len()), word);
    }
}

/// Splits `(very.` into `(`, `very` and `.`. Marks that can change a letter stay in the word:
/// `:` is ঃ, `^` is ঁ, and two commas join letters.
fn split(typed: &str) -> (&str, &str, &str) {
    let rest = typed.trim_start_matches(['(', '"', '\'', '[']);
    let core = rest.trim_end_matches(['.', ',', '?', '!', ';', ')', '"', '\'', ']']);
    let after = &rest[core.len()..];
    if core.is_empty() || after.contains(",,") {
        return ("", typed, "");
    }
    (&typed[..typed.len() - rest.len()], core, after)
}

fn load_riti() -> Option<RitiContext> {
    catch_unwind(|| {
        let mut config = Config::default();
        // riti reads (and would trust) learning files in its user folder. Point
        // it at a folder that ordinary programs cannot write to.
        let system = if cfg!(target_os = "macos") { "/System".to_owned() } else { std::env::var("SystemRoot").ok()? };
        if !config.set_user_dir(&system) || !config.set_layout_file_path("avro_phonetic") {
            return None;
        }
        config.set_phonetic_suggestion(true);
        config.set_suggestion_include_english(false);
        config.set_smart_quote(false);
        Some(RitiContext::new_with_config(&config))
    })
    .ok()
    .flatten()
}

/// Use the single-character forms of ড় ঢ় য়, as Avro does.
fn compose(s: &str) -> String {
    s.replace("\u{09A1}\u{09BC}", "\u{09DC}")
        .replace("\u{09A2}\u{09BC}", "\u{09DD}")
        .replace("\u{09AF}\u{09BC}", "\u{09DF}")
}

fn is_emoji(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c as u32, 0x2190..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0xFE0F | 0x1F000..=0x1FAFF)
    })
}

fn key_code(c: char) -> Option<u16> {
    Some(match c {
        'a'..='z' => VC_A + (c as u16 - 'a' as u16),
        'A'..='Z' => VC_A_SHIFT + (c as u16 - 'A' as u16),
        '1'..='9' => VC_1 + (c as u16 - '1' as u16),
        '0' => VC_0,
        '`' => VC_GRAVE,
        '~' => VC_TILDE,
        '!' => VC_EXCLAIM,
        '@' => VC_AT,
        '#' => VC_HASH,
        '$' => VC_DOLLAR,
        '%' => VC_PERCENT,
        '^' => VC_CIRCUM,
        '&' => VC_AMPERSAND,
        '*' => VC_ASTERISK,
        '(' => VC_PAREN_LEFT,
        ')' => VC_PAREN_RIGHT,
        '-' => VC_MINUS,
        '_' => VC_UNDERSCORE,
        '=' => VC_EQUALS,
        '+' => VC_PLUS,
        '[' => VC_BRACKET_LEFT,
        ']' => VC_BRACKET_RIGHT,
        '{' => VC_BRACE_LEFT,
        '}' => VC_BRACE_RIGHT,
        '\\' => VC_BACK_SLASH,
        '|' => VC_BAR,
        ';' => VC_SEMICOLON,
        ':' => VC_COLON,
        '\'' => VC_APOSTROPHE,
        '"' => VC_QUOTE,
        ',' => VC_COMMA,
        '<' => VC_LESS,
        '.' => VC_PERIOD,
        '>' => VC_GREATER,
        '/' => VC_SLASH,
        '?' => VC_QUESTION,
        _ => return None,
    })
}
