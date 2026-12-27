//! Opens the real window with test choices and presses its buttons.
//! Set LOOK_PICTURE to a folder to save pictures of it.

#![cfg(windows)]

#[path = "../../keyboard/tests/common/picture.rs"]
mod picture;
#[allow(dead_code)]
#[path = "../src/window.rs"]
mod window;

use picture::Picture;
use settings::words::{self, OwnWord};
use settings::*;
use window::*;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

fn pump() {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = DwmFlush();
    }
}

unsafe fn look(window: HWND, name: &str) -> Picture {
    pump();
    let picture = Picture::of(window);
    if let Ok(folder) = std::env::var("LOOK_PICTURE") {
        picture.save(&format!("{folder}/window-{name}.bmp"));
    }
    picture
}

unsafe fn click(window: HWND, id: i32) {
    SendMessageW(GetDlgItem(Some(window), id).unwrap(), BM_CLICK, None, None);
}

unsafe fn show(window: HWND) {
    let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    pump();
}

unsafe fn forget(key: &str) {
    RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)).ok().unwrap();
}

fn has(picture: &Picture, color: COLORREF) -> bool {
    picture.pixels.chunks(4).any(|p| COLORREF(p[2] as u32 | (p[1] as u32) << 8 | (p[0] as u32) << 16) == color)
}

#[test]
fn every_choice_is_saved_and_the_window_follows_the_colours() {
    unsafe {
        let key = format!("{} choices", test_key());
        let start = Choices { large_list: true, theme: Theme::Light, ..Default::default() };
        start.save(&key).unwrap();
        let window = open(&key, Page::Settings).unwrap();
        show(window);
        let click = |id| {
            click(window, id);
            Choices::load(&key)
        };
        let light = look(window, "settings-light-large");
        assert!(has(&light, LIGHT.page) && !has(&light, DARK.page));
        assert_eq!(click(EXACT_SPELLING), Choices { exact_first: true, ..start });
        assert_eq!(click(NUMBER_KEYS), Choices { exact_first: true, number_keys: false, ..start });
        assert_eq!(click(COMPACT), Choices { exact_first: true, number_keys: false, large_list: false, ..start });
        assert!(!light.different_columns(&look(window, "settings-light-exact")).is_empty(), "the list in the picture must follow");
        assert_eq!(click(BEST_GUESS), Choices { number_keys: false, large_list: false, ..start });
        assert_eq!(click(NUMBER_KEYS), Choices { large_list: false, ..start });
        look(window, "settings-light");
        let calm = Choices { large_list: false, ..start };
        assert_eq!(click(KEY_CTRL_SPACE), Choices { ctrl_space: false, ..calm });
        assert_eq!(click(KEY_CTRL_SPACE), calm);
        assert_eq!(click(KEY_TURN), Choices { turn: false, ..calm });
        assert_eq!(click(KEY_TURN), calm);
        assert_eq!(click(REMEMBER), Choices { remember: false, ..calm });
        assert_eq!(click(REMEMBER), calm);

        // At once, without reopening.
        assert_eq!(click(THEME_DARK).theme, Theme::Dark);
        let dark = look(window, "settings-dark");
        assert!(has(&dark, DARK.page) && !has(&dark, LIGHT.page));
        assert_eq!(click(THEME_LIGHT).theme, Theme::Light);
        assert!(has(&look(window, "again"), LIGHT.page));
        assert_eq!(click(THEME_WINDOWS).theme, Theme::Windows);
        DestroyWindow(window).unwrap();
        forget(&key);
    }
}

#[test]
fn own_words_can_be_added_changed_removed_and_brought_back() {
    unsafe {
        let key = format!("{} words", test_key());
        Choices { theme: Theme::Dark, ..Default::default() }.save(&key).unwrap();
        let window = open(&key, Page::Words).unwrap();
        show(window);
        let set = |id, text: &str| SetDlgItemTextW(window, id, &HSTRING::from(text)).unwrap();
        let saved = || words::parse(&words::read(&key));
        let word = |typed: &str, bangla: &str| OwnWord::new(typed, bangla).unwrap();
        let list = GetDlgItem(Some(window), WORD_LIST).unwrap();
        let count = || SendMessageW(list, LB_GETCOUNT, None, None).0;
        look(window, "words-dark-empty");
        assert!(!IsWindowVisible(list).as_bool());

        for (typed, bangla) in [("biddo", "বিশ্ববিদ্যালয়"), ("", "ময়মনসিংহ"), ("jd", "জন্মদিনের অনেক শুভেচ্ছা"), ("", "রাজশাহী")] {
            set(BANGLA_BOX, bangla);
            set(TYPED_BOX, typed);
            click(window, ADD);
        }
        assert_eq!((saved().len(), count()), (4, 4));
        assert_eq!(saved()[0], word("", "রাজশাহী"), "the newest is on top");

        // Nothing wrong gets in, and nothing twice.
        for (typed, bangla) in [("a b", "ক"), ("", ""), ("", "hello"), ("", "রাজশাহী")] {
            set(BANGLA_BOX, bangla);
            set(TYPED_BOX, typed);
            click(window, ADD);
            assert_eq!(saved().len(), 4, "{typed} {bangla}");
        }
        look(window, "words-dark-problem");
        SendMessageW(window, WM_COMMAND, Some(WPARAM(2)), None); // Esc closes; only posted, so not yet done
        let mut close = MSG::default();
        assert!(PeekMessageW(&mut close, Some(window), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool());

        // Click on "Change" of the second row: the first click only chooses the row.
        let mut row = RECT::default();
        SendMessageW(list, LB_GETITEMRECT, Some(WPARAM(1)), Some(LPARAM(&mut row as *mut _ as isize)));
        let press = |from_right: i32| {
            let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(window) as i32;
            let at = LPARAM((((row.top + row.bottom) / 2) as isize) << 16 | (row.right - from_right * dpi / 96) as isize);
            SendMessageW(list, WM_LBUTTONDOWN, None, Some(at));
            SendMessageW(list, WM_LBUTTONUP, None, Some(at));
            pump();
        };
        press(40);
        assert_eq!(saved().len(), 4, "the first click must not remove");
        look(window, "words-dark");
        press(110);
        set(TYPED_BOX, "jd");
        set(BANGLA_BOX, "শুভ জন্মদিন");
        click(window, ADD);
        assert_eq!((saved().len(), saved()[1].clone()), (4, word("jd", "শুভ জন্মদিন")));

        press(40);
        assert_eq!((saved().len(), count()), (3, 3));
        look(window, "words-dark-removed");
        click(window, UNDO);
        assert_eq!((saved().len(), saved()[1].clone()), (4, word("jd", "শুভ জন্মদিন")));
        DestroyWindow(window).unwrap();
        forget(&key);
    }
}

#[test]
fn every_page_is_drawn() {
    unsafe {
        let key = format!("{} pages", test_key());
        for (theme, name) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            Choices { theme, ..Default::default() }.save(&key).unwrap();
            assert!(!welcomed(&key));
            let window = open(&key, Page::Welcome).unwrap();
            show(window);
            let welcome = look(window, &format!("welcome-{name}"));
            for (i, page) in ["settings", "words", "guide", "about"].iter().enumerate() {
                click(window, FIRST_NAV + i as i32);
                let picture = look(window, &format!("page-{page}-{name}"));
                assert!(!welcome.different_columns(&picture).is_empty(), "{page}");
            }
            click(window, FIRST_NAV + 2);
            for tab in 0..6 {
                click(window, FIRST_TAB + tab);
                look(window, &format!("guide-{tab}-{name}"));
            }
            // A move to a screen at 150%, with text in the box and the keyboard on a button.
            click(window, FIRST_NAV);
            SetDlgItemTextW(window, TRY_BOX, &HSTRING::from("আমার বাংলা")).unwrap();
            let place = RECT { left: 60, top: 10, right: 60 + 1126, bottom: 10 + 1028 };
            SendMessageW(window, WM_DPICHANGED, Some(WPARAM(144 << 16 | 144)), Some(LPARAM(&place as *const _ as isize)));
            let _ = SetFocus(Some(GetDlgItem(Some(window), NUMBER_KEYS).unwrap()));
            SendMessageW(window, WM_CHANGEUISTATE, Some(WPARAM((UISF_HIDEFOCUS as usize) << 16 | UIS_CLEAR as usize)), None);
            look(window, &format!("settings-{name}-150"));
            DestroyWindow(window).unwrap();
            pump();
        }
        let window = open(&key, Page::Welcome).unwrap();
        click(window, START);
        assert!(welcomed(&key));
        DestroyWindow(window).unwrap();
        forget(&key);
    }
}
