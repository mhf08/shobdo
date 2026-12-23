//! English words typed in English spelling, offered in Bangla letters.

use engine::{Engine, FIRST_PAGE};

fn list(typed: &str) -> Vec<String> {
    Engine::new().candidates(typed).words
}

#[test]
fn reported_words_come_first() {
    for (typed, bangla) in [("very", "ভেরি"), ("sorry", "সরি"), ("actually", "অ্যাকচুয়ালি"), ("good", "গুড"), ("phone", "ফোন")] {
        assert_eq!(list(typed)[0], bangla, "{typed}");
    }
}

/// "nice" is also how many people type নিচে.
#[test]
fn a_word_with_two_meanings_offers_both() {
    for (typed, bangla, english) in [("nice", "নিচে", "নাইস"), ("take", "তাকে", "টেক")] {
        let words = list(typed);
        assert_eq!((words[0].as_str(), words[1].as_str()), (bangla, english), "{typed}");
    }
}

#[test]
fn bangla_endings() {
    for (typed, bangla) in [
        ("meetinge", "মিটিংয়ে"),
        ("officer", "অফিসের"),
        ("partyr", "পার্টির"),
        ("friendder", "ফ্রেন্ডদের"),
        ("laptopta", "ল্যাপটপটা"),
    ] {
        assert!(list(typed).iter().take(FIRST_PAGE).any(|w| w == bangla), "{typed}: {:?}", list(typed));
    }
}

/// Bangla words typed in small letters must not turn into English ones.
#[test]
fn everyday_bangla_is_untouched() {
    for (typed, bangla) in [("ami", "আমি"), ("tumi", "তুমি"), ("ar", "আর"), ("to", "ত"), ("age", "আগে"), ("are", "আরে"), ("hole", "হলে"), ("bole", "বলে"), ("kore", "করে")] {
        assert_eq!(list(typed)[0], bangla, "{typed}");
    }
}

#[test]
fn capitals_still_mean_exact_spelling() {
    let words = list("Nice");
    assert_eq!(words[0], Engine::new().exact("Nice"));
}

#[test]
fn the_list_is_well_formed() {
    let mut seen = std::collections::HashSet::new();
    for line in include_str!("../src/english.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let entry = line.trim_start_matches('?');
        let (english, bangla) = match entry.strip_prefix('=') {
            Some(letters) => (letters, ""),
            None => entry.split_once(' ').unwrap_or_else(|| panic!("{line}")),
        };
        assert!(english.bytes().all(|b| b.is_ascii_lowercase()), "{line}");
        assert!(bangla.chars().all(|c| ('\u{0980}'..='\u{09FF}').contains(&c) || c == '\u{200D}'), "{line}");
        assert!(!bangla.contains('\u{09BC}'), "{line}: use the single letters ড় ঢ় য়");
        assert!(seen.insert(english), "{english} is there twice");
    }
}

#[test]
fn abbreviations_are_spelled_by_letter_names() {
    for (typed, bangla) in [
        ("IPE", "আইপিই"), ("CSE", "সিএসই"), ("HSC", "এইচএসসি"), ("CGPA", "সিজিপিএ"), ("PDF", "পিডিএফ"), ("WXYZ", "ডব্লিউএক্সওয়াইজেড"),
        ("ipe", "আইপিই"), ("cse", "সিএসই"), ("sms", "এসএমএস"),
        ("BUET", "বুয়েট"), ("buet", "বুয়েট"), ("TV", "টিভি"), ("OK", "ওকে"),
        ("IPEr", "আইপিইর"), ("BUETe", "বুয়েটে"), ("HSCte", "এইচএসসিতে"), ("PDFer", "পিডিএফের"),
    ] {
        let words = list(typed);
        assert_eq!(words[0], bangla, "{typed}: {words:?}");
    }
    let words = list("IPE");
    assert_eq!(words[1], Engine::new().exact("IPE"), "the exact spelling stays second");
}

#[test]
fn avros_own_capitals_and_mixed_spelling_stay_exact() {
    let mut e = Engine::new();
    for typed in ["OI", "OU", "NG", "NN", "NT", "ND", "DD", "TT", "GG", "GN", "baRi", "OIkko", "bhalO", "A", "I", "NGa", "TTa"] {
        assert_eq!(e.candidates(typed).words[0], e.exact(typed), "{typed}");
    }
    e.exact_first = true;
    let words = e.candidates("IPE").words;
    assert_eq!((words[0].clone(), words[1].as_str()), (e.exact("IPE"), "আইপিই"));
}

/// id = ঈদ, it = ইট: small letters that also mean a Bangla word keep it first.
#[test]
fn short_forms_do_not_hide_bangla_words() {
    for (typed, spelled) in [("id", "আইডি"), ("it", "আইটি"), ("ai", "এআই")] {
        let words = list(typed);
        assert!(words[0] != spelled && words[1] == spelled, "{typed}: {words:?}");
    }
}
