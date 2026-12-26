//! These keys in, this text out, with a pretend app.

use std::cell::RefCell;

use mac::keys::{read, Modifiers};
use mac::typing::{finish, press, Field, Typing};
use session::Key;

#[derive(Default)]
struct App {
    text: RefCell<String>,
    word: RefCell<String>,
}

impl Field for App {
    fn show(&self, word: &str) {
        *self.word.borrow_mut() = word.to_owned();
    }
    fn put(&self, word: &str) {
        self.word.borrow_mut().clear();
        self.text.borrow_mut().push_str(word);
    }
}

impl App {
    fn id(&self) -> usize {
        self as *const _ as usize
    }
    /// Letters, and `<` for Backspace, `_` for Option+Backspace, `;` for Escape.
    fn keys(&self, typing: &RefCell<Typing>, keys: &str) {
        for c in keys.chars() {
            let key = match c {
                '<' => Key::Backspace,
                '_' => Key::EraseWord,
                ';' => Key::Escape,
                ' ' => read(49, Modifiers::default()),
                _ => (0..50).map(|code| read(code, Modifiers { shift: c.is_uppercase(), ..Default::default() }))
                    .find(|k| matches!(k, Key::Text(t) if *t == c.to_string())).unwrap(),
            };
            if !press(typing, self.id(), key, self) {
                match c {
                    '<' => { self.text.borrow_mut().pop(); }
                    ' ' => self.text.borrow_mut().push(' '),
                    _ => {}
                }
            }
        }
    }
    /// The text, with the unfinished word in brackets.
    fn now(&self) -> String {
        let word = self.word.borrow();
        if word.is_empty() { self.text.borrow().clone() } else { format!("{}[{word}]", self.text.borrow()) }
    }
}

fn typing() -> RefCell<Typing> {
    let mut t = Typing::default();
    t.session().set_choices(true, false);
    RefCell::new(t)
}

#[test]
fn words_and_spaces() {
    let (t, app) = (typing(), App::default());
    app.keys(&t, "ami");
    assert_eq!(app.now(), "[আমি]");
    app.keys(&t, " banglay likhi ");
    assert_eq!(app.now(), "আমি বাংলায় লিখি ");
}

#[test]
fn erasing() {
    let (t, app) = (typing(), App::default());
    app.keys(&t, "ami<");
    assert_eq!(app.now(), "[আম]");
    app.keys(&t, "<<");
    assert_eq!(app.now(), "");
    app.keys(&t, "ami tumi_");
    assert_eq!(app.now(), "আমি ");
    app.keys(&t, "<");
    assert_eq!(app.now(), "আমি", "with no word, Backspace is the app's");
    app.keys(&t, "tumi;");
    assert_eq!(app.now(), "আমিতুমি");
}

#[test]
fn a_click_ends_the_word() {
    let (t, app) = (typing(), App::default());
    app.keys(&t, "ami");
    finish(&t, app.id(), &app);
    finish(&t, app.id(), &app);
    app.keys(&t, "tumi");
    assert_eq!(app.now(), "আমি[তুমি]");
}

#[test]
fn words_never_mix() {
    let (t, one, two) = (typing(), App::default(), App::default());
    // The usual way: the first box is told that it is over.
    one.keys(&t, "ami");
    finish(&t, one.id(), &one);
    two.keys(&t, "tumi ");
    assert_eq!((one.now().as_str(), two.now().as_str()), ("আমি", "তুমি "));
    // An app that tells us nothing.
    one.keys(&t, "ami");
    two.keys(&t, "tumi");
    assert_eq!(two.now(), "তুমি [তুমি]");
    // Late news about the first box must not touch the word in the second.
    finish(&t, one.id(), &one);
    two.keys(&t, " ");
    assert_eq!(two.now(), "তুমি তুমি ");
}
