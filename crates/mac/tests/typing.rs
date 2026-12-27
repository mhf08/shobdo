//! These keys in, this text out, with a pretend app.

use std::cell::RefCell;

use mac::keys::{read, Modifiers};
use mac::choices::Kept;
use mac::typing::{finish, pick, press, turn, Field, Typing};
use session::Key;

#[derive(Default)]
struct App {
    text: RefCell<String>,
    word: RefCell<String>,
    selected: Option<String>,
}

impl Field for App {
    fn show(&self, word: &str) {
        *self.word.borrow_mut() = word.to_owned();
    }
    fn put(&self, word: &str) {
        self.word.borrow_mut().clear();
        self.text.borrow_mut().push_str(word);
    }
    fn selected(&self, most: usize) -> Option<String> {
        self.selected.clone().filter(|s| s.chars().count() <= most)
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

#[test]
fn a_click_on_a_suggestion() {
    let (t, app, other) = (RefCell::new(Typing::default()), App::default(), App::default());
    app.keys(&t, "bari");
    let row = t.borrow_mut().session().rows()[1].clone();
    pick(&t, other.id(), row.index, &other);
    assert_eq!(other.now(), "", "not the word of this box");
    pick(&t, app.id(), row.index, &app);
    assert_eq!(app.now(), row.text);
    pick(&t, app.id(), row.index, &app);
    assert_eq!(app.now(), row.text, "a second click comes too late");
}

#[test]
fn a_selection_becomes_bangla() {
    let t = typing();
    let app = App { selected: Some("ami tumi".into()), ..Default::default() };
    app.keys(&t, "ki");
    assert!(turn(&t, app.id(), &app));
    assert_eq!(app.now(), "কিআমি তুমি", "the word before it is finished first");
    for selected in [None, Some("আমি".to_owned()), Some("a".repeat(session::MOST_TO_CONVERT + 1))] {
        let app = App { selected, ..Default::default() };
        assert!(!turn(&t, app.id(), &app));
        assert_eq!(app.now(), "");
    }
}

#[test]
fn choices_words_and_picks_work_at_the_next_word() {
    let key = format!("{} mac", settings::test_key());
    let (t, app) = (RefCell::new(Typing::default()), App::default());
    let mut kept = Kept::new(&key);
    let mut read = |private| kept.read(t.borrow_mut().session(), private);

    read(false);
    settings::words::save(&key, &[settings::words::OwnWord::new("dhk", "ঢাকা মেডিকেল").unwrap()]).unwrap();
    read(false);
    app.keys(&t, "dhk ");
    assert_eq!(app.now(), "ঢাকা মেডিকেল ");

    let pick_second = |app: &App| {
        app.keys(&t, "bari");
        let second = t.borrow_mut().session().rows()[1].clone();
        pick(&t, app.id(), second.index, app);
        second.text
    };
    read(true);
    pick_second(&app);
    assert_eq!(t.borrow_mut().session().take_learned(), None, "nothing from a private window");
    read(false);
    let second = pick_second(&app);
    assert_eq!(t.borrow_mut().session().take_learned(), Some(("bari".to_owned(), second)));

    settings::Choices { exact_first: true, number_keys: false, ..Default::default() }.save(&key).unwrap();
    read(false);
    let app = App::default();
    app.keys(&t, "bari");
    assert_eq!(app.now(), "[বারি]");
    assert!(t.borrow_mut().session().rows().iter().all(|r| r.number == 0));
    settings::remove_test(&key);
}
