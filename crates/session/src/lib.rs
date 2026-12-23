//! Decides when a word starts, changes and ends. No Windows code.
//!
//! The rule that must not be broken: letters are held only while the word is
//! still being composed. Whatever ends the composition must call [`Session::end`].

pub use engine::{Candidates, Engine, FIRST_PAGE};

/// Longer input is split, so one word can never slow typing down.
const MAX_LETTERS: usize = 60;
/// The number key that always means "keep the English letters".
pub const ENGLISH_KEY: usize = FIRST_PAGE + 1;

/// A key press, already freed from Windows details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Letters, punctuation and number-pad digits: always added to the word.
    Text(&'static str),
    /// Top-row digit. Picks a candidate when a word is being typed.
    Digit(u8),
    Backspace,
    /// Ctrl+Backspace: erase the whole word.
    EraseWord,
    /// Tab or Down.
    Next,
    /// Shift+Tab or Up.
    Previous,
    Escape,
    /// Space, Enter, arrows, shortcuts: finish the word, then let the app have the key.
    Finish,
    /// Shift alone, volume keys and so on: nothing to do with the word.
    Ignore,
}

/// What the Windows layer must do to the composition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Show this text as the word being typed, starting a composition if needed.
    Show(String),
    /// Make the word final. If there is text, put it in first.
    Commit(Option<String>),
    /// Make the current word final, then start a new one with this text.
    CommitThenShow(String),
    /// Remove the word being typed.
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Number key that picks this row. 0 when number keys are off.
    pub number: usize,
    /// Position to give to [`Session::pick`].
    pub index: usize,
    pub text: String,
    pub selected: bool,
}

pub struct Session {
    engine: Engine,
    typed: String,
    list: Candidates,
    /// Position in `list.words`, or `list.words.len()` for the English letters.
    selected: usize,
    page: usize,
    /// The user moved through the list for this word.
    chosen: bool,
    number_keys: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Engine::new())
    }
}

impl Session {
    pub fn new(engine: Engine) -> Self {
        Session { engine, typed: String::new(), list: Candidates::default(), selected: 0, page: 0, chosen: false, number_keys: true }
    }

    /// The user's choices. Call between words.
    pub fn set_choices(&mut self, exact_first: bool, number_keys: bool) {
        self.engine.exact_first = exact_first;
        self.number_keys = number_keys;
    }

    /// The user's own words. Call between words.
    pub fn set_own_words(&mut self, words: &[(String, String)]) {
        self.engine.set_own_words(words);
    }

    pub fn is_active(&self) -> bool {
        !self.typed.is_empty()
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// The word as it should look now.
    pub fn text(&self) -> &str {
        self.at(self.selected).unwrap_or("")
    }

    /// Will [`Session::press`] keep this key from the app? Changes nothing.
    pub fn takes(&self, key: Key) -> bool {
        match key {
            Key::Text(_) | Key::Digit(_) => true,
            Key::Backspace | Key::EraseWord | Key::Escape => self.is_active(),
            Key::Next | Key::Previous => self.is_active() && self.count() > 1,
            Key::Finish | Key::Ignore => false,
        }
    }

    pub fn press(&mut self, key: Key) -> Effect {
        match key {
            Key::Text(text) => self.add(text),
            Key::Digit(d) => match self.row_for(d) {
                Some(index) => self.pick(index),
                None => self.add(DIGITS[(d % 10) as usize]),
            },
            Key::Ignore => Effect::None,
            _ if !self.is_active() => Effect::None,
            Key::Backspace => {
                self.typed.pop();
                if self.typed.is_empty() {
                    self.end();
                    return Effect::Erase;
                }
                self.look_up();
                Effect::Show(self.text().to_owned())
            }
            Key::EraseWord => {
                self.end();
                Effect::Erase
            }
            Key::Next | Key::Previous if self.count() > 1 => {
                let n = self.count();
                let step = if key == Key::Next { 1 } else { n - 1 };
                self.select((self.selected + step) % n);
                self.chosen = true;
                Effect::Show(self.text().to_owned())
            }
            Key::Next | Key::Previous | Key::Escape | Key::Finish => {
                self.end();
                Effect::Commit(None)
            }
        }
    }

    /// Choose a candidate by its [`Row::index`] and finish the word.
    pub fn pick(&mut self, index: usize) -> Effect {
        match self.at(index).map(str::to_owned) {
            Some(text) if self.is_active() => {
                self.end();
                Effect::Commit(Some(text))
            }
            _ => Effect::None,
        }
    }

    /// Forget the word. Call this whenever the composition has ended for any
    /// reason: a click, a focus change, or the app itself.
    pub fn end(&mut self) {
        self.typed.clear();
        self.list = Candidates::default();
        self.selected = 0;
        self.page = 0;
        self.chosen = false;
    }

    /// The candidates to show now. English is always last, under the same number.
    pub fn rows(&self) -> Vec<Row> {
        let words = self.list.words.iter().enumerate().skip(self.page * FIRST_PAGE).take(FIRST_PAGE);
        let mut rows: Vec<Row> = words
            .enumerate()
            .map(|(row, (index, text))| Row { number: self.number(row + 1), index, text: text.clone(), selected: index == self.selected })
            .collect();
        if let Some(text) = &self.list.english {
            let index = self.list.words.len();
            rows.push(Row { number: self.number(ENGLISH_KEY), index, text: text.clone(), selected: index == self.selected });
        }
        rows
    }

    fn number(&self, key: usize) -> usize {
        if self.number_keys { key } else { 0 }
    }

    /// Current page and number of pages, both counted from 1.
    pub fn page(&self) -> (usize, usize) {
        (self.page + 1, self.list.words.len().div_ceil(FIRST_PAGE).max(1))
    }

    fn add(&mut self, text: &str) -> Effect {
        let full = self.typed.len() + text.len() > MAX_LETTERS;
        if full {
            self.end();
        }
        let keep = (self.chosen && !text.bytes().any(|b| b.is_ascii_alphanumeric()))
            .then(|| (self.selected, self.list.words.len(), self.text().to_owned()));
        self.typed.push_str(text);
        self.look_up();
        // "word" then "." must not undo the choice the user made for "word".
        if let Some((selected, count, before)) = keep {
            let same = if selected == count { self.list.words.len() } else { selected };
            if self.at(same).is_some_and(|now| now.starts_with(&before)) {
                self.select(same);
                self.chosen = true;
            }
        }
        let text = self.text().to_owned();
        if full { Effect::CommitThenShow(text) } else { Effect::Show(text) }
    }

    fn look_up(&mut self) {
        self.list = self.engine.candidates(&self.typed);
        self.chosen = false;
        self.page = 0;
        self.selected = 0;
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        if index < self.list.words.len() {
            self.page = index / FIRST_PAGE;
        }
    }

    fn count(&self) -> usize {
        self.list.words.len() + self.list.english.is_some() as usize
    }

    fn at(&self, index: usize) -> Option<&str> {
        if index == self.list.words.len() {
            return self.list.english.as_deref();
        }
        self.list.words.get(index).map(String::as_str)
    }

    /// Digits pick only while a word with letters is being typed, so that
    /// numbers such as 12 can still be written.
    fn row_for(&self, digit: u8) -> Option<usize> {
        if !self.number_keys || !self.typed.bytes().any(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        self.rows().into_iter().find(|r| r.number == digit as usize).map(|r| r.index)
    }
}

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
