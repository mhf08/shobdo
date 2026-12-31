//! What the guide says, on Windows and on a Mac. The tests type every example into the real engine.

pub enum Card {
    /// Heading, width of the first column, rows of (first column, explanation).
    Rows(&'static str, i32, Look, &'static [(&'static str, &'static str)]),
    /// Heading, then (letter, what to type).
    Letters(&'static str, &'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// 1, 2, 3 in circles.
    Steps,
    /// Keys to press, separated by a space.
    Keys,
    /// Letters to type, separated by a space.
    Typed,
    /// A question or problem in bold.
    Plain,
}
use Look::*;

type Rows = &'static [(&'static str, &'static str)];
const MAC: bool = cfg!(target_os = "macos");

const FIRST_STEPS: Rows = if MAC {
    &[
        ("1", "Click the keyboard sign at the top of the screen and choose Shobdo. The Globe key does it, too."),
        ("2", "Type a word by its sound. A list opens below it, and its first word is already in your text."),
        ("3", "Press Space to keep that word and go on."),
        ("4", "Go back to English in the same way as in step 1."),
    ]
} else {
    &[
        ("1", "Close Avro if it is running. Otherwise both keyboards react to every key."),
        ("2", "Press Win and Space until Shobdo is chosen. Press them again to go back to English."),
        ("3", "Type a word by its sound. A list opens below it, and its first word is already in your text."),
        ("4", "Press Space to keep that word and go on."),
    ]
};

const WHILE_TYPING: Rows = if MAC {
    &[
        ("Space Return", "Keep the word and go on"),
        ("Tab ↓", "Next suggestion, then further pages"),
        ("Shift+Tab ↑", "Previous suggestion"),
        ("1 2 3 4", "Put that suggestion in at once"),
        ("5", "Keep the word in English"),
        ("Delete", "Remove the last letter you typed"),
        ("Option+Delete", "Remove the whole word"),
        ("Esc", "Close the list and keep the word"),
    ]
} else {
    &[
        ("Space Enter", "Keep the word and go on"),
        ("Tab ↓", "Next suggestion, then further pages"),
        ("Shift+Tab ↑", "Previous suggestion"),
        ("1 2 3 4", "Put that suggestion in at once"),
        ("5", "Keep the word in English"),
        ("Backspace", "Remove the last letter you typed"),
        ("Ctrl+Backspace", "Remove the whole word"),
        ("Esc", "Close the list and keep the word"),
    ]
};
const ANY_TIME: Rows = if MAC {
    &[
        ("Globe", "Switch between Bangla and English"),
        ("Control ⇧ Space", "Turn the English letters you have selected into Bangla. ⇧ is the Shift key."),
    ]
} else {
    &[
        ("Ctrl Space", "Switch between Bangla and English"),
        ("Ctrl Shift Space", "Turn the English letters you have selected into Bangla"),
    ]
};
const PICKS: &str = if MAC {
    "Pick another suggestion and it comes first the next time. Picks in web browsers are not remembered, because a window there may be private."
} else {
    "Pick another suggestion and it comes first the next time."
};
const IF_WRONG: Rows = if MAC {
    &[
        ("English letters", "Choose Shobdo again at the top of the screen. If that does not help, reopen the app. In password boxes, English is correct."),
        ("Shobdo is not there", "Open System Settings, Keyboard. Next to Input Sources press Edit, then +, and add Shobdo. If you cannot find it, log out of your Mac and in again."),
        ("No list", "Some words have only one suggestion. The list also stays away in password boxes."),
        ("Not the right word", "Look further down the list with Tab and pick it. The next time it comes first."),
    ]
} else {
    &[
        ("English letters", "Press Ctrl and Space. If that does not help, press Win and Space and choose Shobdo. If that does not help, reopen the app. In password boxes, English is correct."),
        ("Doubled letters", "Close Avro. Two keyboards are reacting to the same keys."),
        ("No list", "Some words have only one suggestion. The list also stays away in password boxes."),
        ("Not the right word", "Look further down the list with Tab and pick it. The next time it comes first."),
        ("Some older apps", "Shobdo works in 64-bit apps. In a 32-bit app, use English or another keyboard."),
    ]
};

pub const TABS: [(&str, &[Card]); 6] = [
    ("Start", &[
        Card::Rows("First steps", 32, Steps, FIRST_STEPS),
        Card::Rows("Try it", 170, Typed, &[("ami banglay likhi", "আমি বাংলায় লিখি")]),
        Card::Rows("Good to know", 170, Plain, &[
            ("Moving on", "A click somewhere else, an arrow key or another window also finishes the word. Its letters never get into the next one."),
            ("Open apps", "Close and reopen apps that were open while you installed Shobdo."),
        ]),
    ]),
    ("Keys", &[
        Card::Rows("While you type a word", 170, Keys, WHILE_TYPING),
        Card::Rows("Any time", 170, Keys, ANY_TIME),
        Card::Rows("Mouse", 170, Plain, &[("Click a suggestion", "Put it in")]),
    ]),
    ("Words", &[
        Card::Rows("Getting the word you want", 170, Typed, &[
            ("shundor", "সুন্দর. In small letters, Shobdo guesses the word you mean."),
            ("baRi", "বাড়ি. With a capital letter you get exactly what you spelled."),
            ("meeting", "মিটিং. English words come in Bangla letters."),
            ("nice", "নিচে, then নাইস. If the letters are also a Bangla word, that one is first."),
            ("SSC", "এসএসসি. Capitals are spelled letter by letter."),
            ("BUETe", "বুয়েটে. Bangla endings work too."),
            ("smile", "Some words and faces also offer an emoji."),
        ]),
        Card::Rows("Your own words", 170, Plain, &[
            ("Your picks", PICKS),
            ("My words", "Add names, places and short forms. A few letters can stand for a whole address."),
        ]),
    ]),
    ("Letters", &[
        Card::Letters("Vowels", &[
            ("অ", "o"), ("আ", "a"), ("ই", "i"), ("ঈ", "I"), ("উ", "u"), ("ঊ", "U"), ("ঋ", "rri"), ("এ", "e"), ("ঐ", "OI"), ("ও", "O"), ("ঔ", "OU"),
        ]),
        Card::Letters("Consonants", &[
            ("ক", "k"), ("খ", "kh"), ("গ", "g"), ("ঘ", "gh"), ("ঙ", "Ng"), ("চ", "c"), ("ছ", "ch"), ("জ", "j"), ("ঝ", "jh"), ("ঞ", "NG"),
            ("ট", "T"), ("ঠ", "Th"), ("ড", "D"), ("ঢ", "Dh"), ("ণ", "N"), ("ত", "t"), ("থ", "th"), ("দ", "d"), ("ধ", "dh"), ("ন", "n"),
            ("প", "p"), ("ফ", "f"), ("ব", "b"), ("ভ", "v"), ("ম", "m"), ("য", "z"), ("র", "r"), ("ল", "l"), ("শ", "sh"), ("ষ", "Sh"),
            ("স", "s"), ("হ", "h"), ("\u{09DC}", "R"), ("\u{09DD}", "Rh"), ("\u{09DF}", "Y"), ("ৎ", "t``"), ("ং", "ng"), ("ঃ", ":"), ("ঁ", "^"),
        ]),
    ]),
    ("Signs", &[
        Card::Rows("Joined letters and vowel signs", 170, Typed, &[
            ("ki kI kO", "কি কী কো"),
            ("shokti", "শক্তি. Letters typed one after another join."),
            ("prothom", "প্রথম, with র-ফলা"),
            ("rrk", "র্ক, with রেফ: type rr before the letter"),
            ("kZ", "ক্য, with য-ফলা: type Z after the letter"),
            ("kSh", "ক্ষ"),
        ]),
        Card::Rows("Numbers and marks", 170, Typed, &[
            ("123", "১২৩. After a word press Space first, because 1 to 5 choose suggestions."),
            (". .`", "। . The dot, and the English full stop"),
            ("$", "৳"),
            ("ca^d", "চাঁদ"),
        ]),
    ]),
    ("Help", &[
        Card::Rows("If something is wrong", 170, Plain, IF_WRONG),
    ]),
];

/// The page as plain text, for screen readers.
pub fn read_aloud(cards: &[Card]) -> String {
    let mut text = String::new();
    for card in cards {
        let (heading, rows) = match card {
            Card::Rows(heading, _, _, rows) => (heading, rows),
            Card::Letters(heading, letters) => (heading, letters),
        };
        text += heading;
        text += ".\r\n";
        for (a, b) in *rows {
            text += &format!("{a}: {b}\r\n");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Bangla at the start of an explanation is what the letters must give.
    #[test]
    fn every_example_is_true() {
        let mut engine = engine::Engine::new();
        let mut checked = 0;
        for card in TABS.iter().flat_map(|(_, cards)| *cards) {
            match card {
                Card::Letters(_, letters) => {
                    for (letter, typed) in *letters {
                        assert_eq!(engine.exact(typed), *letter, "{typed}");
                        checked += 1;
                    }
                }
                Card::Rows(_, _, Typed, rows) => {
                    for (typed, says) in *rows {
                        if says.starts_with("Some words") {
                            let words = engine.candidates(typed).words;
                            assert!(words.iter().any(|w| !w.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c))), "{typed}: {words:?}");
                        } else {
                            let got: Vec<String> = typed.split(' ').map(|t| engine.candidates(t).words[0].clone()).collect();
                            assert!(says.starts_with(&got.join(" ")), "{typed} gives {got:?}, the guide says {says}");
                        }
                        checked += 1;
                    }
                }
                _ => {}
            }
        }
        assert!(checked > 60);
        assert_eq!(engine.candidates("nice").words[1], "নাইস");
    }
}
