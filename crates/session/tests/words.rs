//! Word boundaries: the behaviour that Avro gets wrong.
use session::{Effect, Key, Session, ENGLISH_KEY};

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.,:`?!";

fn key(c: char) -> Key {
    if let Some(d) = c.to_digit(10) {
        return Key::Digit(d as u8);
    }
    let i = LETTERS.find(c).unwrap();
    Key::Text(&LETTERS[i..i + 1])
}

/// A pretend text box: applies effects the way the Windows layer must.
struct Box_ {
    s: Session,
    done: String,
    word: String,
}

impl Box_ {
    fn new() -> Self {
        Box_ { s: Session::default(), done: String::new(), word: String::new() }
    }
    fn apply(&mut self, e: Effect) {
        match e {
            Effect::None => {}
            Effect::Show(t) => self.word = t,
            Effect::Commit(t) => {
                if let Some(t) = t {
                    self.word = t;
                }
                self.finish();
            }
            Effect::CommitThenShow(t) => {
                self.finish();
                self.word = t;
            }
            Effect::Erase => self.word.clear(),
        }
    }
    fn finish(&mut self) {
        let w = std::mem::take(&mut self.word);
        self.done.push_str(&w);
    }
    /// Presses a key; returns whether the app also receives it.
    fn press(&mut self, k: Key) -> bool {
        let takes = self.s.takes(k);
        let e = self.s.press(k);
        self.apply(e);
        !takes
    }
    fn keys(&mut self, text: &str) -> &mut Self {
        for c in text.chars() {
            if c == ' ' {
                assert!(self.press(Key::Finish));
                self.done.push(' ');
            } else {
                assert!(!self.press(key(c)));
            }
        }
        self
    }
    /// A click, a focus change, or the app ending the word by itself.
    fn moved_away(&mut self) {
        self.s.end();
        self.finish();
    }
    fn all(&self) -> String {
        format!("{}{}", self.done, self.word)
    }
}

#[test]
fn a_sentence() {
    let mut b = Box_::new();
    b.keys("ami bangla boli. ");
    assert_eq!(b.all(), "আমি বাংলা বলি। ");
}

/// The Avro bug: type, click elsewhere without a space, type again.
#[test]
fn moving_away_ends_the_word() {
    let mut b = Box_::new();
    b.keys("ami");
    b.moved_away();
    assert!(!b.s.is_active());
    b.done.push('|');
    b.keys("tumi");
    assert_eq!(b.all(), "আমি|তুমি");
    assert_eq!(b.s.typed(), "tumi");
}

#[test]
fn shortcuts_end_the_word_and_reach_the_app() {
    let mut b = Box_::new();
    b.keys("ami");
    assert!(b.press(Key::Finish));
    assert!(!b.s.is_active());
    b.keys("tumi");
    assert_eq!(b.s.typed(), "tumi");
}

#[test]
fn backspace_removes_one_typed_letter() {
    let mut b = Box_::new();
    b.keys("amii");
    b.press(Key::Backspace);
    assert_eq!(b.all(), "আমি");
    for _ in 0..3 {
        assert!(!b.press(Key::Backspace));
    }
    assert_eq!(b.all(), "");
    assert!(b.press(Key::Backspace), "with no word, the app gets Backspace");
}

#[test]
fn ctrl_backspace_erases_only_the_word() {
    let mut b = Box_::new();
    b.keys("ami tumi");
    b.press(Key::EraseWord);
    assert_eq!(b.all(), "আমি ");
}

#[test]
fn number_keys_pick() {
    let mut b = Box_::new();
    b.keys("bari");
    let row = b.s.rows().into_iter().find(|r| r.text == "বাড়ি").unwrap();
    b.press(Key::Digit(row.number as u8));
    assert_eq!(b.done, "বাড়ি");
    assert!(!b.s.is_active());
}

#[test]
fn numbers_can_still_be_typed() {
    let mut b = Box_::new();
    b.keys("12 2026");
    assert_eq!(b.all(), "১২ ২০২৬");
    let mut b = Box_::new();
    b.keys("ami");
    b.press(Key::Text("1")); // number pad
    assert_eq!(b.all(), "আমি১");
}

#[test]
fn english_is_always_under_the_same_number() {
    for word in ["meeting", "ami", "shoro", "zzz"] {
        let mut b = Box_::new();
        b.keys(word);
        assert_eq!(b.s.rows().last().unwrap().number, ENGLISH_KEY, "{word}");
        b.press(Key::Digit(ENGLISH_KEY as u8));
        assert_eq!(b.done, word);
    }
}

#[test]
fn tab_goes_through_the_whole_list_and_back() {
    let mut b = Box_::new();
    b.keys("shoro");
    let first = b.word.clone();
    let mut seen = vec![first.clone()];
    loop {
        assert!(!b.press(Key::Next));
        assert_eq!(b.s.rows().iter().filter(|r| r.selected).count(), 1);
        if b.word == first {
            break;
        }
        seen.push(b.word.clone());
        assert!(seen.len() < 200);
    }
    assert!(seen.len() > 4 && seen.contains(&"shoro".to_owned()));
    b.press(Key::Previous);
    assert_eq!(b.word, "shoro");
}

#[test]
fn punctuation_keeps_a_choice_but_a_letter_does_not() {
    let mut b = Box_::new();
    b.keys("bari");
    while b.word != "বাড়ি" {
        b.press(Key::Next);
    }
    b.keys(".");
    assert_eq!(b.word, "বাড়ি।");
    let mut b = Box_::new();
    b.keys("meeting");
    b.press(Key::Previous); // English is last
    b.keys("?");
    assert_eq!(b.word, "meeting?");
    b.keys("s");
    assert_ne!(b.word, "meeting?s");
}

#[test]
fn escape_keeps_the_word_as_shown() {
    let mut b = Box_::new();
    b.keys("ami");
    assert!(!b.press(Key::Escape));
    assert_eq!((b.done.as_str(), b.s.is_active()), ("আমি", false));
    assert!(b.press(Key::Escape));
}

#[test]
fn ignored_keys_do_not_end_the_word() {
    let mut b = Box_::new();
    b.keys("ba");
    assert!(b.press(Key::Ignore));
    b.keys("Ri");
    assert_eq!(b.all(), "বাড়ি");
}

#[test]
fn very_long_input_is_split_without_losing_text() {
    let mut b = Box_::new();
    b.keys(&"ka".repeat(100));
    assert!(b.s.typed().len() <= 60);
    assert_eq!(b.all().chars().filter(|c| *c == 'ক').count(), 100);
}

/// `takes` is asked before `press`; if they disagree, keys get lost or doubled.
#[test]
fn random_keys_never_break_the_rules() {
    let all = [Key::Text("a"), Key::Text("k"), Key::Text("."), Key::Digit(1), Key::Digit(5), Key::Digit(9), Key::Backspace,
        Key::EraseWord, Key::Next, Key::Previous, Key::Escape, Key::Finish, Key::Ignore];
    let mut b = Box_::new();
    let mut r = 12345u32;
    for _ in 0..20_000 {
        r = r.wrapping_mul(1664525).wrapping_add(1013904223);
        let k = all[(r >> 16) as usize % all.len()];
        let before = b.all();
        let app_gets_it = b.press(k);
        if app_gets_it {
            assert_eq!(b.all(), before, "{k:?} changed text but was passed on");
            assert!(!b.s.is_active() || k == Key::Ignore, "{k:?} left a word open");
        }
        assert_eq!(b.s.is_active(), !b.word.is_empty(), "{k:?}");
        b.done.clear();
    }
}

#[test]
fn space_can_put_in_the_exact_spelling() {
    let mut b = Box_::new();
    b.keys("shundor very ");
    assert_eq!(b.done, "সুন্দর ভেরি ");
    let mut b = Box_::new();
    b.s.set_choices(true, true);
    b.keys("shundor very ");
    assert_eq!(b.done, "শুন্দর ভের\u{200D}্য "); // as Avro spells it
    b.keys("shundor");
    assert!(b.s.rows().iter().any(|r| r.text == "সুন্দর"), "the guess stays in the list");
}

#[test]
fn without_number_keys_digits_are_typed() {
    let mut b = Box_::new();
    b.s.set_choices(false, false);
    b.keys("ami1");
    assert_eq!(b.word, "আমি১");
    b.keys("2 25 ");
    assert_eq!(b.done, "আমি১২ ২৫ ");
    b.keys("bari");
    assert!(b.s.rows().iter().all(|r| r.number == 0));
}
