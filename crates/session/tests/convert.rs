//! Selected English letters become Bangla.

use session::{Session, MOST_TO_CONVERT};

#[test]
fn text_becomes_bangla_and_its_shape_stays() {
    let mut s = Session::default();
    for (text, expected) in [
        ("ami banglay likhi", Some("আমি বাংলায় লিখি")),
        ("Ami banglay\r  likhi.\t5 ", Some("আমি বাংলায়\r  লিখি।\t৫ ")),
        ("ami a@b.com https://x.org/ami likhi", Some("আমি a@b.com https://x.org/ami লিখি")),
        ("আমি likhi", Some("আমি লিখি")),
        ("আমি", None),
        ("12 + 5", None),
        ("a@b.com", None),
        ("  ", None),
        ("", None),
        ("ami \u{FFFC}", None),
    ] {
        assert_eq!(s.convert(text).as_deref(), expected.map(|t| t.replace("য\u{09BC}", "\u{09DF}")).as_deref(), "{text}");
    }
    assert_eq!(s.convert(&"a".repeat(MOST_TO_CONVERT + 1)), None);
    assert!(!s.is_active());
}

#[test]
fn it_uses_what_the_user_chose_before() {
    let mut s = Session::default();
    s.set_picks(vec![("shundor".into(), "সুন্দরী".into())]);
    assert_eq!(s.convert("Shundor!").as_deref(), Some("সুন্দরী!"));
}
