//! Windows key codes to [`Key`]. Follows Avro (`clsE2BCharBased.pas`): the US
//! layout whatever keyboard is installed, and Caps Lock affects letters only.

use session::Key;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const ASCII: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

#[derive(Clone, Copy, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub win: bool,
    pub caps: bool,
}

impl Modifiers {
    pub fn now() -> Self {
        let state = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) };
        Modifiers {
            shift: state(VK_SHIFT) < 0,
            ctrl: state(VK_CONTROL) < 0,
            alt: state(VK_MENU) < 0,
            win: state(VK_LWIN) < 0 || state(VK_RWIN) < 0,
            caps: state(VK_CAPITAL) & 1 != 0,
        }
    }
}

fn ascii(c: u8) -> &'static str {
    let i = (c - b' ') as usize;
    &ASCII[i..=i]
}

fn text(c: u8) -> Key {
    Key::Text(ascii(c))
}

/// What the key types without a Bangla keyboard. Empty if it is not a character.
pub fn plain(vk: u16, m: Modifiers) -> &'static str {
    match read(vk, m) {
        // The two keys to which Avro gives a meaning of its own.
        Key::Text(".`") if vk == VK_OEM_5.0 => "|",
        Key::Text(".`") => ".",
        Key::Text(text) => text,
        Key::Digit(d) => ascii(b'0' + d),
        _ => "",
    }
}

pub fn read(vk: u16, m: Modifiers) -> Key {
    let key = VIRTUAL_KEY(vk);
    match key {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU
        | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL => return Key::Ignore,
        VK_BACK if m.ctrl && !m.alt && !m.win => return Key::EraseWord,
        _ => {}
    }
    // Volume, media and browser buttons; codes that are not real keys.
    if matches!(vk, 0 | 0x07 | 0xA6..=0xB7 | 0xFC | 0xFF) {
        return Key::Ignore;
    }
    if m.ctrl || m.alt || m.win {
        return Key::Finish;
    }
    let pair = |plain: u8, shifted: u8| text(if m.shift { shifted } else { plain });
    match key {
        _ if (0x41..=0x5A).contains(&vk) => text(if m.shift != m.caps { vk as u8 } else { vk as u8 + 32 }),
        _ if (0x30..=0x39).contains(&vk) && m.shift => text(b")!@#$%^&*("[(vk - 0x30) as usize]),
        _ if (0x30..=0x39).contains(&vk) => Key::Digit((vk - 0x30) as u8),
        _ if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&vk) => text(b'0' + (vk - VK_NUMPAD0.0) as u8),
        VK_DECIMAL => Key::Text(".`"),
        VK_DIVIDE => text(b'/'),
        VK_MULTIPLY => text(b'*'),
        VK_SUBTRACT => text(b'-'),
        VK_ADD => text(b'+'),
        VK_OEM_1 => pair(b';', b':'),
        VK_OEM_2 => pair(b'/', b'?'),
        VK_OEM_3 => pair(b'`', b'~'),
        VK_OEM_4 => pair(b'[', b'{'),
        VK_OEM_5 if m.shift => Key::Text(".`"), // Avro: "|" types a plain dot
        VK_OEM_5 => text(b'\\'),
        VK_OEM_6 => pair(b']', b'}'),
        VK_OEM_7 => pair(b'\'', b'"'),
        VK_OEM_COMMA => pair(b',', b'<'),
        VK_OEM_MINUS => pair(b'-', b'_'),
        VK_OEM_PERIOD => pair(b'.', b'>'),
        VK_OEM_PLUS => pair(b'=', b'+'),
        VK_BACK => Key::Backspace,
        VK_TAB if m.shift => Key::Previous,
        VK_TAB => Key::Next,
        // Shift+arrow selects text in the app.
        VK_DOWN if !m.shift => Key::Next,
        VK_UP if !m.shift => Key::Previous,
        VK_ESCAPE => Key::Escape,
        _ => Key::Finish,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false, win: false, caps: false };
    const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };
    const CAPS: Modifiers = Modifiers { caps: true, ..NONE };

    #[test]
    fn plain_characters_for_passwords() {
        for (vk, m, expected) in [(0x41, NONE, "a"), (0x41, SHIFT, "A"), (0x35, NONE, "5"), (0x35, SHIFT, "%"), (VK_OEM_5.0, SHIFT, "|"), (VK_OEM_5.0, NONE, "\\"), (VK_DECIMAL.0, NONE, "."), (VK_RETURN.0, NONE, "")] {
            assert_eq!(plain(vk, m), expected);
        }
    }
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

    #[test]
    fn letters_and_caps_lock() {
        assert_eq!(read(0x41, NONE), Key::Text("a"));
        assert_eq!(read(0x5A, SHIFT), Key::Text("Z"));
        assert_eq!(read(0x52, CAPS), Key::Text("R"));
        assert_eq!(read(0x52, Modifiers { shift: true, ..CAPS }), Key::Text("r"));
        assert_eq!(read(VK_OEM_1.0, CAPS), Key::Text(";"));
    }

    #[test]
    fn digits_and_symbols() {
        assert_eq!(read(0x31, NONE), Key::Digit(1));
        assert_eq!(read(0x34, SHIFT), Key::Text("$"));
        assert_eq!(read(VK_NUMPAD7.0, NONE), Key::Text("7"));
        assert_eq!(read(VK_OEM_5.0, SHIFT), Key::Text(".`"));
        assert_eq!(read(VK_OEM_3.0, SHIFT), Key::Text("~"));
        assert_eq!(read(VK_OEM_7.0, SHIFT), Key::Text("\""));
    }

    #[test]
    fn shortcuts_finish_the_word() {
        for vk in [0x56, VK_TAB.0, VK_LEFT.0, VK_RETURN.0, VK_F5.0] {
            assert_eq!(read(vk, CTRL), Key::Finish);
        }
        assert_eq!(read(VK_TAB.0, Modifiers { alt: true, ..NONE }), Key::Finish);
        assert_eq!(read(VK_BACK.0, CTRL), Key::EraseWord);
        assert_eq!(read(VK_CONTROL.0, CTRL), Key::Ignore);
        assert_eq!(read(VK_SHIFT.0, SHIFT), Key::Ignore);
    }

    #[test]
    fn every_key_has_an_answer() {
        for vk in 0..=0xFF {
            for bits in 0..32 {
                let on = |b: u8| bits & (1 << b) != 0;
                read(vk, Modifiers { shift: on(0), ctrl: on(1), alt: on(2), win: on(3), caps: on(4) });
            }
        }
    }
}
