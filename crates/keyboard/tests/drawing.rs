//! Bangla must be readable while it is typed, not only when the word is finished.
//! Set BOX_PICTURE to a folder to save what was drawn.

mod common;

use common::{Picture, TextBox};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Notepad's text box cannot be loaded by other programs. Office ships the same one.
const LIKE_NOTEPAD: &str = r"C:\Program Files\Microsoft Office\root\vfs\ProgramFilesCommonX64\Microsoft Shared\OFFICE16\RICHED20.DLL";

fn looks_the_same_when_finished(library: &str, class: &str) {
    let desk = TextBox::of_kind(library, class);
    let empty = Picture::of(desk.edit);
    // Boxes, a joined letter and a sign drawn before its letter: all can go wrong.
    "shokti".bytes().for_each(|b| assert!(desk.press(VIRTUAL_KEY(b.to_ascii_uppercase() as u16))));
    let typing = Picture::of(desk.edit);
    // An arrow key finishes the word. The box itself does not get the key here.
    assert!(!desk.press(VK_LEFT));
    let finished = Picture::of(desk.edit);
    if let Ok(folder) = std::env::var("BOX_PICTURE") {
        typing.save(&format!("{folder}/{class}-typing.bmp"));
        finished.save(&format!("{folder}/{class}-finished.bmp"));
    }
    assert_eq!(desk.text(), "শক্তি");
    assert!(typing.different_columns(&empty).len() > 10, "{class}: nothing was drawn");
    // The blinking caret may differ. Letters may not.
    let changed = typing.different_columns(&finished);
    assert!(changed.len() <= 3, "{class}: the word changed its look when finished, at columns {changed:?}");
}

#[test]
fn readable_while_typing() {
    looks_the_same_when_finished("Msftedit.dll", "RICHEDIT50W");
}

#[test]
fn readable_while_typing_in_a_box_like_notepads() {
    if !std::path::Path::new(LIKE_NOTEPAD).exists() {
        println!("SKIPPED: needs Office");
        return;
    }
    looks_the_same_when_finished(LIKE_NOTEPAD, "RichEditD2DPT");
}
