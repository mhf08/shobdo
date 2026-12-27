//! The user's choices, own words and picks, given to the session at the start of each word.

use session::Session;
use settings::{picks, words, Choices};

/// What a new list of own words says. Nothing in it is a word.
pub const WORDS_HELP: &str = "\
# My words. One on each line: English letters, a space, then Bangla.
# For example, without the # sign:
#   dhk ঢাকা মেডিকেল
# Now dhk types ঢাকা মেডিকেল. Without English letters, a word is found by its sound:
#   রাজশাহী
# Save with Command + S. It works from the next word on.

";

pub struct Kept {
    /// Where they are saved. Tests have a place of their own.
    key: String,
    choices: Choices,
    /// The own words as last read, to see whether they changed.
    words: Vec<u8>,
    /// The picks as last read. `None`: they are not used.
    picks: Option<picks::Stamp>,
}

impl Kept {
    pub fn new(key: &str) -> Kept {
        Kept { key: key.to_owned(), choices: Choices::default(), words: Vec::new(), picks: None }
    }

    pub fn choices(&self) -> Choices {
        self.choices
    }

    /// Call between words. `private`: nothing typed now may be remembered.
    pub fn read(&mut self, session: &mut Session, private: bool) {
        let choices = Choices::load(&self.key);
        self.choices = choices;
        session.set_choices(choices.exact_first, choices.number_keys);
        session.set_learning(choices.remember && !private);
        let words = words::read(&self.key);
        if words != self.words {
            let own: Vec<_> = words::from_handwriting(&String::from_utf8_lossy(&words)).into_iter().map(|w| (w.typed, w.bangla)).collect();
            session.set_own_words(&own);
            self.words = words;
        }
        let now = choices.remember.then(|| picks::stamp(&self.key));
        if now != self.picks {
            session.set_picks(if choices.remember { picks::load(&self.key) } else { Vec::new() });
            self.picks = now;
        }
    }

    /// Saves a new pick, if there is one. Without it only the order of the suggestions stays as it was.
    pub fn save_learned(&self, session: &mut Session) {
        if let Some((typed, word)) = session.take_learned() {
            let _ = picks::add(&self.key, &typed, &word);
        }
    }
}

/// The apps that open web pages have private windows, and macOS does not tell a keyboard which
/// window is one. So nothing typed in any of them is remembered. The same if the app has no name.
pub fn is_browser(app: Option<&str>, browsers: &[String]) -> bool {
    app.map_or(true, |app| {
        browsers.iter().any(|b| {
            let (app, b) = (app.to_ascii_lowercase(), b.to_ascii_lowercase());
            // A page kept as an app is named after its browser: com.google.Chrome.app.xyz.
            app == b || app.strip_prefix(&b).is_some_and(|rest| rest.starts_with('.'))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_list_has_no_words() {
        assert!(words::from_handwriting(WORDS_HELP).is_empty());
        assert_eq!(words::from_handwriting(&WORDS_HELP.replace("#   ", "")).len(), 2, "its examples must work");
    }

    #[test]
    fn browsers_are_known() {
        let browsers = ["com.apple.Safari".to_owned(), "com.google.Chrome".to_owned()];
        for app in [None, Some("com.apple.Safari"), Some("com.google.chrome"), Some("com.google.Chrome.app.abc")] {
            assert!(is_browser(app, &browsers), "{app:?}");
        }
        for app in ["com.apple.Notes", "com.apple.SafariTools"] {
            assert!(!is_browser(Some(app), &browsers), "{app}");
        }
    }
}
