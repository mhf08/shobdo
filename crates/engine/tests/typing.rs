//! Keys in, text out.
use engine::{Engine, FIRST_PAGE};
use std::time::Instant;

fn best(typed: &str) -> String {
    Engine::new().candidates(typed).words[0].clone()
}

#[test]
fn common_words() {
    let mut e = Engine::new();
    for (typed, want) in [
        ("ami", "আমি"), ("tumi", "তুমি"), ("bangla", "বাংলা"), ("bangladesh", "বাংলাদেশ"),
        ("amader", "আমাদের"), ("jonno", "জন্য"), ("kintu", "কিন্তু"), ("manush", "মানুষ"),
        ("shundor", "সুন্দর"), ("porjonto", "পর্যন্ত"), ("dhonnobad", "ধন্যবাদ"),
        ("bishwobiddaloy", "বিশ্ববিদ্যালয়"),
    ] {
        assert_eq!(e.candidates(typed).words[0], want, "{typed}");
    }
}

/// Spellings with one right answer under Avro's rules. These may never change.
#[test]
fn avro_spelling_rules() {
    let e = Engine::new();
    let mut wrong = vec![];
    for (typed, want) in [
        ("baRi", "বাড়ি"), ("kOthay", "কোথায়"), ("bhalO", "ভালো"), ("cha", "ছা"), ("ca", "চা"),
        ("Dhaka", "ঢাকা"), ("Taka", "টাকা"), ("thik", "থিক"), ("Thik", "ঠিক"), ("rri", "ঋ"),
        ("krri", "কৃ"), ("kSh", "ক্ষ"), ("jNG", "জ্ঞ"), ("aNka", "আণকা"), ("Ng", "ঙ"), ("NG", "ঞ"),
        ("rrk", "র্ক"), ("k,,k", "ক্‌ক"), ("ka^", "কাঁ"), ("du:kho", "দুঃখ"), ("t``", "ৎ"),
        ("kya", "ক্যা"), ("bwa", "ব্বা"), ("oi", "অই"), ("OI", "ঐ"), ("OU", "ঔ"), ("0123456789", "০১২৩৪৫৬৭৮৯"),
        (".", "।"), (".`", "."), ("$", "৳"),
    ] {
        let got = e.exact(typed);
        if got != want {
            wrong.push(format!("{typed}: got {got}, want {want}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn capitals_give_the_exact_spelling() {
    assert_eq!(best("baRi"), "বাড়ি");
    let mut e = Engine::new();
    for typed in ["baRi", "Ami", "kOthay", "Dhaka", "shOb"] {
        let exact = e.exact(typed);
        assert_eq!(e.candidates(typed).words[0], exact, "{typed}");
    }
}

#[test]
fn exact_spelling_is_always_on_the_first_page() {
    let mut e = Engine::new();
    for typed in ["bari", "boro", "valo", "choto", "shoro", "shob", "jonno", "kotha", "zzz", "meeting"] {
        let exact = e.exact(typed);
        let words = e.candidates(typed).words;
        assert!(words.iter().take(FIRST_PAGE).any(|w| *w == exact), "{typed}: {words:?}");
    }
}

#[test]
fn english_is_offered() {
    let mut e = Engine::new();
    assert_eq!(e.candidates("meeting").english.as_deref(), Some("meeting"));
    assert_eq!(e.candidates("ami.").english.as_deref(), Some("ami."));
}

#[test]
fn punctuation_and_digits() {
    assert_eq!(best("ami."), "আমি।");
    assert_eq!(best("12"), "১২");
    assert_eq!(best("."), "।");
    assert_eq!(best(".`"), ".");
    assert_eq!(best("(ami)"), "(আমি)");
}

#[test]
fn emoji_is_never_the_default() {
    assert_eq!(best(":)"), ":)"); // as in Avro
    let words = Engine::new().candidates(":)").words;
    assert!(words.iter().any(|w| w == "😃"), "{words:?}");
}

#[test]
fn output_uses_single_character_forms() {
    let mut e = Engine::new();
    for typed in ["bari", "baRi", "hoy", "niye", "gaRh", "bishoy"] {
        for w in e.candidates(typed).words {
            assert!(!w.contains('\u{09BC}'), "{typed} -> {w}");
        }
    }
}

/// Every printable ASCII pair, plus long and odd input, must return without panicking.
#[test]
fn survives_any_input() {
    let mut e = Engine::new();
    let all: Vec<char> = (0x21u8..0x7F).map(char::from).collect();
    for a in &all {
        for b in &all {
            let c = e.candidates(&format!("{a}{b}"));
            assert!(!c.words.is_empty() && !c.words[0].is_empty() || c.english.is_none(), "{a}{b}");
        }
    }
    for odd in ["", "é", "আমি", "a b", "\u{0}", &"k".repeat(300)] {
        e.candidates(odd);
    }
    assert_eq!(e.candidates("ami").words[0], "আমি");
}

#[test]
fn same_answer_every_time() {
    let mut e = Engine::new();
    let first = e.candidates("amader");
    for other in ["am", "x", "korte", "amaderke"] {
        e.candidates(other);
    }
    assert_eq!(e.candidates("amader"), first);
}

/// Limit from docs/design.md: 99% of keypresses under 5 ms.
#[test]
fn fast_enough() {
    let mut e = Engine::new();
    let mut times = vec![];
    for word in ["bishwobiddaloy", "dhonnobad", "shomossa", "amader", "porjonto", "shorkari", "protiSThan", "antorjatik"] {
        for end in 1..=word.len() {
            let t = Instant::now();
            e.candidates(&word[..end]);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    let p99 = times[(times.len() - 1) * 99 / 100];
    assert!(p99 < 5.0, "p99 {p99} ms");
}

/// Results produced by Avro's own rule code (see tools/avro_oracle.py).
#[test]
fn matches_avro_exactly() {
    let e = Engine::new();
    let golden = include_str!("avro_golden.tsv");
    let mut checked = 0;
    for line in golden.lines() {
        let (typed, want) = line.split_once('\t').unwrap();
        assert_eq!(e.exact(typed), want, "{typed}");
        checked += 1;
    }
    assert!(checked > 10_000);
}

#[test]
fn a_digit_alone_is_a_number() {
    let mut engine = engine::Engine::new();
    for (digit, bangla) in "0123456789".chars().zip("০১২৩৪৫৬৭৮৯".chars()) {
        assert_eq!(engine.candidates(&digit.to_string()).words[0], bangla.to_string());
        assert_eq!(engine.candidates(&format!("{digit}.")).words[0], format!("{bangla}।"));
    }
}
