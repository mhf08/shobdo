//! Words the user added.

use engine::{Engine, FIRST_PAGE};

fn engine(words: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::new();
    engine.set_own_words(&words.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
    engine
}

#[test]
fn its_own_letters_bring_it_first() {
    let mut e = engine(&[("nfs", "নাফিস"), ("adr", "১২ মিরপুর রোড, ঢাকা"), ("Ami", "আমিনুল"), ("IPE", "আইপিই বিভাগ")]);
    for exact_first in [false, true] {
        e.exact_first = exact_first;
        for (typed, word) in [("nfs", "নাফিস"), ("adr", "১২ মিরপুর রোড, ঢাকা"), ("Ami", "আমিনুল"), ("IPE", "আইপিই বিভাগ"), ("(nfs.", "(নাফিস।")] {
            let words = e.candidates(typed).words;
            assert_eq!(words[0], word, "{typed}");
            assert!(words.iter().take(FIRST_PAGE).any(|w| *w == e.exact(typed)), "{typed}: the exact spelling stays in sight");
        }
        assert_eq!(e.candidates("ami").words[0], "আমি");
    }
}

#[test]
fn without_letters_it_is_found_by_sound() {
    let mut e = engine(&[("", "নাফিস"), ("", "রহমান"), ("", "তন্ময়"), ("", "টুলি")]);
    for (typed, word) in [("nafis", "নাফিস"), ("naphis", "নাফিস"), ("rohoman", "রহমান"), ("rohman", "রহমান"), ("tonmoy", "তন্ময়"), ("Tuli", "টুলি")] {
        let words = e.candidates(typed).words;
        assert!(words.iter().take(2).any(|w| w == word), "{typed}: {words:?}");
    }
    // The everyday word keeps its place.
    let words = e.candidates("tuli").words;
    assert_eq!((words[0].as_str(), words[1].as_str()), ("তুলি", "টুলি"));
}

#[test]
fn bangla_endings_and_removal() {
    let mut e = engine(&[("nfs", "নাফিস"), ("", "রুমা"), ("adr", "মিরপুর রোড")]);
    for (typed, word) in [("nfser", "নাফিসের"), ("nfske", "নাফিসকে"), ("rumar", "রুমার")] {
        let words = e.candidates(typed).words;
        assert!(words.iter().take(2).any(|w| w == word), "{typed}: {words:?}");
    }
    assert!(!e.candidates("adre").words.iter().any(|w| w.contains("মিরপুর")));
    e.set_own_words(&[]);
    assert!(!e.candidates("nfs").words.contains(&"নাফিস".to_owned()));
}

/// Avro joins with two commas, and `:` is a letter. Neither may be cut off.
#[test]
fn marks_around_a_word() {
    let mut e = Engine::new();
    for (typed, word) in [("very.", "ভেরি।"), ("very,", "ভেরি,"), ("very?", "ভেরি?"), ("(very)", "(ভেরি)"), ("IPE.", "আইপিই।"), ("\"IPE\"", "\"আইপিই\"")] {
        assert_eq!(e.candidates(typed).words[0], word, "{typed}");
    }
    for typed in ["k,,", ":)", "...", "12.", "?", "("] {
        assert!(e.candidates(typed).words.contains(&e.exact(typed)), "{typed}");
    }
}
