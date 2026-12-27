//! What a key does to the word in an app. No Mac code: tests use a pretend app.
//!
//! macOS makes one controller for each text box. They share one [`Typing`], because the dictionary
//! takes memory and there is only one person typing. The word belongs to the box it was started in.

use std::cell::RefCell;

use session::{Effect, Key, Session};

/// The text box, as the app shows it to us.
pub trait Field {
    /// Show this as the word being typed. Empty: remove it.
    fn show(&self, word: &str);
    /// Put this in for good, in place of the word being typed.
    fn put(&self, word: &str);
    /// The selected text, if it has at most this many letters and the app shares it.
    fn selected(&self, most: usize) -> Option<String>;
}

#[derive(Default)]
pub struct Typing {
    session: Session,
    /// The box the word is in.
    owner: usize,
}

impl Typing {
    pub fn session(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Is a word being typed in this box?
    pub fn is_typing(&self, owner: usize) -> bool {
        self.owner == owner && self.session.is_active()
    }

    /// Letters of a word in another box must never get into this one.
    fn enter(&mut self, owner: usize) {
        if self.owner != owner {
            self.session.end();
            self.owner = owner;
        }
    }
}

/// Returns whether the key is ours. If not, the app gets it, after the word is finished.
///
/// The app may call back while it is being told something, so nothing is borrowed then.
pub fn press(typing: &RefCell<Typing>, owner: usize, key: Key, field: &dyn Field) -> bool {
    let (before, ours, effect) = {
        let mut t = typing.borrow_mut();
        t.enter(owner);
        let before = t.session.text().to_owned();
        (before, t.session.takes(key), t.session.press(key))
    };
    tell(effect, before, field);
    ours
}

fn tell(effect: Effect, before: String, field: &dyn Field) {
    match effect {
        Effect::None => {}
        Effect::Show(word) => field.show(&word),
        Effect::Commit(word) => field.put(&word.unwrap_or(before)),
        Effect::CommitThenShow(word) => {
            field.put(&before);
            field.show(&word);
        }
        Effect::Erase => field.show(""),
    }
}

/// A click on a suggestion. A late one, for a word that is over, does nothing.
pub fn pick(typing: &RefCell<Typing>, owner: usize, index: usize, field: &dyn Field) {
    let effect = {
        let mut t = typing.borrow_mut();
        if t.owner != owner {
            return;
        }
        t.session.pick(index)
    };
    tell(effect, String::new(), field);
}

/// Turns selected English letters into Bangla. Returns whether there were any.
pub fn turn(typing: &RefCell<Typing>, owner: usize, field: &dyn Field) -> bool {
    finish(typing, owner, field);
    let Some(text) = field.selected(session::MOST_TO_CONVERT) else { return false };
    let bangla = typing.borrow_mut().session.convert(&text);
    if let Some(bangla) = &bangla {
        field.put(bangla); // apps put it in place of the selection
    }
    bangla.is_some()
}

/// A click, another app, another keyboard: the word stays as it is.
pub fn finish(typing: &RefCell<Typing>, owner: usize, field: &dyn Field) {
    let word = {
        let mut t = typing.borrow_mut();
        if t.owner != owner || !t.session.is_active() {
            return;
        }
        let word = t.session.text().to_owned();
        t.session.end();
        word
    };
    field.put(&word);
}

/// After a fault of ours: start clean, and leave the app alone.
pub fn forget(typing: &RefCell<Typing>) {
    if let Ok(mut t) = typing.try_borrow_mut() {
        t.session.end();
    }
}
