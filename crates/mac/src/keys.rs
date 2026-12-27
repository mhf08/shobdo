//! Mac key codes to [`Key`]. Same rules as on Windows (`crates/keyboard/src/keys.rs`): the US layout
//! whatever keyboard is connected, and Caps Lock affects letters only.

use session::Key;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub option: bool,
    pub command: bool,
    pub caps: bool,
}

impl Modifiers {
    /// From the number macOS gives with each key (`NSEventModifierFlags`).
    pub fn from_flags(flags: usize) -> Self {
        let on = |bit: u32| flags & (1 << bit) != 0;
        Modifiers { caps: on(16), shift: on(17), control: on(18), option: on(19), command: on(20) }
    }
}

const ASCII: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

fn text(c: u8) -> Key {
    let i = (c - b' ') as usize;
    Key::Text(&ASCII[i..=i])
}

/// Control, Shift and Space: turn the selection into Bangla.
pub fn is_turn(code: u16, m: Modifiers) -> bool {
    code == 49 && m.control && m.shift && !m.option && !m.command
}

/// The letter on this key, small.
fn letter(code: u16) -> Option<u8> {
    const LETTERS: [(u16, u8); 26] = [
        (0, b'a'), (1, b's'), (2, b'd'), (3, b'f'), (4, b'h'), (5, b'g'), (6, b'z'), (7, b'x'), (8, b'c'), (9, b'v'),
        (11, b'b'), (12, b'q'), (13, b'w'), (14, b'e'), (15, b'r'), (16, b'y'), (17, b't'), (31, b'o'), (32, b'u'),
        (34, b'i'), (35, b'p'), (37, b'l'), (38, b'j'), (40, b'k'), (45, b'n'), (46, b'm'),
    ];
    LETTERS.iter().find(|(c, _)| *c == code).map(|(_, l)| *l)
}

pub fn read(code: u16, m: Modifiers) -> Key {
    match code {
        // Command, Shift, Caps Lock, Option, Control, fn; volume and mute.
        54..=63 | 72..=74 => return Key::Ignore,
        // What Ctrl+Backspace does on Windows.
        51 if m.option && !m.control && !m.command => return Key::EraseWord,
        _ => {}
    }
    if m.control || m.option || m.command {
        return Key::Finish;
    }
    if let Some(l) = letter(code) {
        return text(if m.shift != m.caps { l.to_ascii_uppercase() } else { l });
    }
    let digit = |d: u8, shifted: u8| if m.shift { text(shifted) } else { Key::Digit(d) };
    let pair = |plain: u8, shifted: u8| text(if m.shift { shifted } else { plain });
    match code {
        18 => digit(1, b'!'),
        19 => digit(2, b'@'),
        20 => digit(3, b'#'),
        21 => digit(4, b'$'),
        23 => digit(5, b'%'),
        22 => digit(6, b'^'),
        26 => digit(7, b'&'),
        28 => digit(8, b'*'),
        25 => digit(9, b'('),
        29 => digit(0, b')'),
        24 => pair(b'=', b'+'),
        27 => pair(b'-', b'_'),
        30 => pair(b']', b'}'),
        33 => pair(b'[', b'{'),
        39 => pair(b'\'', b'"'),
        41 => pair(b';', b':'),
        42 if m.shift => Key::Text(".`"), // Avro: "|" types a plain dot
        42 => text(b'\\'),
        43 => pair(b',', b'<'),
        44 => pair(b'/', b'?'),
        47 => pair(b'.', b'>'),
        50 => pair(b'`', b'~'),
        // The number pad.
        65 => Key::Text(".`"),
        67 => text(b'*'),
        69 => text(b'+'),
        75 => text(b'/'),
        78 => text(b'-'),
        81 => text(b'='),
        82..=89 => text(b'0' + (code - 82) as u8),
        91 | 92 => text(b'8' + (code - 91) as u8),
        51 => Key::Backspace,
        53 => Key::Escape,
        48 if m.shift => Key::Previous,
        48 => Key::Next,
        // Shift+arrow selects text in the app.
        125 if !m.shift => Key::Next,
        126 if !m.shift => Key::Previous,
        _ => Key::Finish,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NONE: Modifiers = Modifiers { shift: false, control: false, option: false, command: false, caps: false };
    const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
    const CAPS: Modifiers = Modifiers { caps: true, ..NONE };

    #[test]
    fn every_letter_and_digit_has_one_key() {
        let of = |m| (0..128).map(|c| read(c, m)).collect::<Vec<_>>();
        for l in 'a'..='z' {
            assert_eq!(of(NONE).iter().filter(|k| matches!(k, Key::Text(t) if *t == l.to_string())).count(), 1, "{l}");
        }
        for d in 0..=9 {
            assert_eq!(of(NONE).iter().filter(|k| **k == Key::Digit(d)).count(), 1, "{d}");
            assert_eq!(of(NONE).iter().filter(|k| matches!(k, Key::Text(t) if *t == d.to_string())).count(), 1, "number pad {d}");
        }
        for sign in "!@#$%^&*()_+{}\":<>?~".chars() {
            assert!(of(SHIFT).iter().any(|k| matches!(k, Key::Text(t) if *t == sign.to_string())), "{sign}");
        }
    }

    #[test]
    fn letters_and_caps_lock() {
        assert_eq!(read(0, NONE), Key::Text("a"));
        assert_eq!(read(6, SHIFT), Key::Text("Z"));
        assert_eq!(read(15, CAPS), Key::Text("R"));
        assert_eq!(read(15, Modifiers { shift: true, ..CAPS }), Key::Text("r"));
        assert_eq!(read(41, CAPS), Key::Text(";"));
    }

    #[test]
    fn shortcuts_finish_the_word() {
        for m in [Modifiers { command: true, ..NONE }, Modifiers { control: true, ..NONE }, Modifiers { option: true, ..NONE }] {
            for code in [9, 48, 123, 36] {
                assert_eq!(read(code, m), Key::Finish);
            }
        }
        assert_eq!(read(51, Modifiers { option: true, ..NONE }), Key::EraseWord);
        assert_eq!(read(56, SHIFT), Key::Ignore);
        let both = Modifiers { control: true, ..SHIFT };
        assert!(is_turn(49, both) && read(49, both) == Key::Finish);
        assert!(!is_turn(49, SHIFT) && !is_turn(49, Modifiers { command: true, ..both }) && !is_turn(0, both));
    }

    #[test]
    fn flags_as_macos_gives_them() {
        assert_eq!(Modifiers::from_flags(0x10000), CAPS);
        assert_eq!(Modifiers::from_flags(0x20102), SHIFT); // with the bits for "left Shift"
        assert!(Modifiers::from_flags(0x100000).command && Modifiers::from_flags(0x80000).option && Modifiers::from_flags(0x40000).control);
    }

    #[test]
    fn every_key_has_an_answer() {
        for code in (0..=0xFF).chain([u16::MAX]) {
            for bits in 0..32 {
                read(code, Modifiers::from_flags(bits << 16));
            }
        }
    }
}
