//! A suggestion the user picks comes first the next time.

use session::{Effect, Key, Session};

fn learning() -> Session {
    let mut s = Session::default();
    s.set_learning(true);
    s
}

fn type_(s: &mut Session, letters: &'static str) {
    for i in 0..letters.len() {
        s.press(Key::Text(&letters[i..=i]));
    }
}

/// Picks row 2 for these letters and returns its word.
fn pick_second(s: &mut Session, letters: &'static str) -> String {
    type_(s, letters);
    let second = s.rows()[1].text.clone();
    assert_eq!(s.press(Key::Digit(2)), Effect::Commit(Some(second.clone())));
    second
}

#[test]
fn a_pick_leads_from_then_on() {
    let mut s = learning();
    let word = pick_second(&mut s, "shundor");
    assert_eq!(s.take_learned(), Some(("shundor".into(), word.clone())));
    assert_eq!(s.take_learned(), None, "saved only once");
    type_(&mut s, "shundor");
    assert_eq!(s.text(), word);
    type_(&mut s, ".");
    assert_eq!(s.text(), format!("{word}।"), "marks do not matter");
    s.end();
    assert_eq!(s.take_learned(), None, "it was first already");

    // A change of mind counts, and a new session is told what was saved.
    let other = pick_second(&mut s, "shundor");
    assert_ne!(other, word);
    let mut later = learning();
    later.set_picks(vec![("shundor".into(), word.clone()), ("shundor".into(), other.clone())]);
    type_(&mut later, "shundor");
    assert_eq!(later.text(), other);
}

#[test]
fn moving_through_the_list_counts_and_marks_are_left_out() {
    let mut s = learning();
    type_(&mut s, "(shundor.");
    s.press(Key::Next);
    let shown = s.text().to_owned();
    s.end(); // Space, or a click somewhere else
    let word = shown.trim_start_matches('(').trim_end_matches('।').to_owned();
    assert_eq!(s.take_learned(), Some(("shundor".into(), word)));
}

#[test]
fn what_is_not_a_choice_is_not_remembered() {
    let mut s = learning();
    type_(&mut s, "shundor");
    s.end();
    assert_eq!(s.take_learned(), None, "just typed");
    for undo in [Key::EraseWord, Key::Backspace] {
        type_(&mut s, "shundor");
        s.press(Key::Next);
        (0..7).for_each(|_| { s.press(undo); });
        assert_eq!(s.take_learned(), None, "taken back with {undo:?}");
    }
    type_(&mut s, "shundor");
    s.press(Key::Digit(5));
    type_(&mut s, "smile");
    let emoji = s.rows().into_iter().find(|r| r.text.chars().any(|c| c as u32 > 0x1F000));
    if let Some(row) = emoji {
        s.pick(row.index);
    }
    s.end();
    assert_eq!(s.take_learned(), None, "English and emoji are for one time");

    let mut off = Session::default();
    pick_second(&mut off, "shundor");
    assert_eq!(off.take_learned(), None);
}

#[test]
fn whoever_wants_the_exact_spelling_first_keeps_it_first() {
    let mut s = learning();
    s.set_choices(true, true);
    type_(&mut s, "shundor");
    let third = s.rows()[2].text.clone();
    s.press(Key::Digit(3));
    type_(&mut s, "shundor");
    let rows = s.rows();
    assert_eq!((rows[0].text.as_str(), &rows[1].text), ("শুন্দর", &third));
}
