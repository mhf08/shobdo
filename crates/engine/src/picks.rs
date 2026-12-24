//! Suggestions the user chose instead of the first one. They come first the next time.

use std::collections::HashMap;

#[derive(Default)]
pub struct Picks(HashMap<String, String>);

impl Picks {
    /// Pairs of (letters typed, Bangla), oldest first: the newest choice for the same letters counts.
    pub fn new(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        Picks(pairs.into_iter().collect())
    }

    pub fn find(&self, typed: &str) -> Option<&str> {
        self.0.get(typed).map(String::as_str)
    }

    /// Returns false if this was known already.
    pub fn add(&mut self, typed: &str, word: &str) -> bool {
        self.0.insert(typed.to_owned(), word.to_owned()).as_deref() != Some(word)
    }
}
