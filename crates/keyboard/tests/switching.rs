//! One key switches between Bangla and English, and turns selected English letters into Bangla.
//! One test only: the switch is the same for the whole program.

mod common;

use common::{pump, Picture, TextBox};
use settings::{Choices, SwitchKey};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn list_is_shown() -> bool {
    common::list().is_some_and(|l| unsafe { IsWindowVisible(l) }.as_bool())
}

unsafe fn hold(key: VIRTUAL_KEY, down: bool) {
    let mut keys = [0u8; 256];
    keys[key.0 as usize] = if down { 0x80 } else { 0 };
    SetKeyboardState(&keys).unwrap();
}

#[test]
fn one_key_switches_and_turns_letters_into_bangla() {
    unsafe {
        let desk = TextBox::new();
        let button = desk.mode_button();
        let says = |what: &str| assert!(button.GetText().unwrap().to_string().ends_with(what));
        let write = |text: &str| {
            desk.clear();
            SetWindowTextW(desk.edit, &HSTRING::from(text)).unwrap();
            pump();
        };
        says("Bangla");
        let key = settings::test_key();
        let f12 = Choices { switch_key: SwitchKey::F12, ..Default::default() };
        f12.save(&key).unwrap();

        // In the middle of a word: the word is finished, and nothing is lost.
        for vk in [VK_A, VK_M, VK_I] {
            assert!(desk.press(vk));
        }
        assert!(desk.press(VK_F12));
        assert_eq!(desk.text(), "আমি");
        says("English");
        assert!(list_is_shown(), "it says so next to the caret");
        if let Ok(folder) = std::env::var("LOOK_PICTURE") {
            std::thread::sleep(std::time::Duration::from_millis(200)); // until it is on the screen
            pump();
            Picture::of(common::list().unwrap()).save(&format!("{folder}/says-english.bmp"));
        }
        for vk in [VK_A, VK_5, VK_BACK, VK_TAB] {
            assert!(!desk.press(vk), "the app gets every key");
        }
        assert_eq!(desk.text(), "আমি");
        // Holding the key down is one press.
        let held = LPARAM(1 << 30);
        assert!(desk.key_down(VK_F12, held));
        says("English");
        assert!(desk.press(VK_F12));
        says("Bangla");
        desk.press(VK_A);
        assert_eq!(desk.text(), "আমিআ");
        desk.press(VK_RETURN);

        // The message goes away by itself.
        desk.press(VK_F12);
        desk.press(VK_F12);
        let start = std::time::Instant::now();
        while list_is_shown() && start.elapsed().as_secs() < 5 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!list_is_shown());

        // Selected letters, also with the space after them. Works from English too, and ends in Bangla.
        let (typed, bangla) = ("ami banglay likhi ok", "আমি বাংলায় লিখি ok".replace("য\u{09BC}", "\u{09DF}"));
        write(typed);
        assert!(desk.press(VK_F12));
        says("English");
        desk.select(0, 18);
        assert!(desk.press(VK_F12));
        assert_eq!(desk.text(), bangla);
        says("Bangla");
        write("ami likhi");
        desk.select(0, -1);
        assert!(desk.press(VK_F12));
        assert_eq!(desk.text(), "আমি লিখি", "no line is added or lost");
        says("Bangla");
        // Nothing to turn: it only switches.
        desk.select(0, -1);
        assert!(desk.press(VK_F12));
        assert_eq!(desk.text(), "আমি লিখি");
        says("English");

        // The sign next to the clock switches, too, and shows two different letters.
        let english = ink(&button);
        button.OnClick(TF_LBI_CLK_LEFT, POINT::default(), &RECT::default()).unwrap();
        says("Bangla");
        assert_ne!(english, ink(&button));

        // Without a choice it is Ctrl and Space. There can also be no key.
        RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)).ok().unwrap();
        assert!(!desk.press(VK_F12) && !desk.press(VK_SPACE));
        hold(VK_CONTROL, true);
        assert!(desk.press(VK_SPACE));
        says("English");
        assert!(desk.press(VK_SPACE));
        says("Bangla");
        Choices { switch_key: SwitchKey::Off, ..Default::default() }.save(&key).unwrap();
        assert!(!desk.press(VK_SPACE));
        hold(VK_CONTROL, false);
        assert!(!desk.press(VK_F12));
        says("Bangla");
        f12.save(&key).unwrap();

        // A password is never read or changed.
        const EM_SETPASSWORDCHAR: u32 = 0x00CC;
        write("ami likhi");
        SendMessageW(desk.edit, EM_SETPASSWORDCHAR, Some(WPARAM('*' as usize)), Some(LPARAM(0)));
        desk.select(0, -1);
        assert!(!desk.press(VK_F12));
        assert_eq!(desk.text(), "ami likhi");
        says("Bangla");
        drop(desk);

        // Undo works in the box of Notepad and Office. The older one cannot undo any word typed over others.
        const NEWER: &str = r"C:\Program Files\Microsoft Office\root\vfs\ProgramFilesCommonX64\Microsoft Shared\OFFICE16\RICHED20.DLL";
        if std::path::Path::new(NEWER).exists() {
            const EM_UNDO: u32 = 0x00C7;
            let desk = TextBox::of_kind(NEWER, "RICHEDIT60W");
            "ami likhi".encode_utf16().for_each(|c| desk.plain_character(c));
            desk.select(0, -1);
            assert!(desk.press(VK_F12));
            assert_eq!(desk.text(), "আমি লিখি");
            SendMessageW(desk.edit, EM_UNDO, None, None);
            pump();
            assert_eq!(desk.text(), "ami likhi", "one undo brings the letters back");
        }
        RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)).ok().unwrap();
    }
}

/// How solid each pixel of the sign is.
unsafe fn ink(button: &ITfLangBarItemButton) -> Vec<u8> {
    let icon = button.GetIcon().unwrap();
    let mut parts = ICONINFO::default();
    GetIconInfo(icon, &mut parts).unwrap();
    let mut about = BITMAP::default();
    GetObjectW(parts.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut about as *mut _ as *mut _));
    let size = about.bmWidth;
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() },
        ..Default::default()
    };
    let mut pixels = vec![0u32; (size * size) as usize];
    let dc = CreateCompatibleDC(None);
    GetDIBits(dc, parts.hbmColor, 0, size as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    let _ = DeleteObject(parts.hbmColor.into());
    let _ = DeleteObject(parts.hbmMask.into());
    DestroyIcon(icon).unwrap();
    let ink: Vec<u8> = pixels.iter().map(|p| (p >> 24) as u8).collect();
    for line in ink.chunks(size as usize) {
        println!("{}", line.iter().map(|a| [' ', '.', 'o', '#'][*a as usize / 64]).collect::<String>());
    }
    let solid = ink.iter().filter(|a| **a > 127).count() as i32;
    assert!((size * size / 20..size * size / 2).contains(&solid), "{solid} of {size}x{size}");
    ink
}
