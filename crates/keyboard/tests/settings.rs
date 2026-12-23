//! The keyboard follows the user's choices and own words from the next word on, without a restart.

mod common;

use common::TextBox;
use settings::words::{self, OwnWord};
use settings::{Choices, Theme};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};

#[test]
fn a_new_choice_counts_from_the_next_word() {
    let desk = TextBox::new();
    let type_ = |keys: &str| keys.bytes().for_each(|b| assert!(desk.press(VIRTUAL_KEY(b.to_ascii_uppercase() as u16))));
    let list_height = || unsafe {
        let mut place = RECT::default();
        GetWindowRect(FindWindowW(w!("ShobdoList"), None).unwrap(), &mut place).unwrap();
        place.bottom - place.top
    };
    type_("shundor");
    let compact = list_height();
    desk.space();
    assert_eq!(desk.text(), "সুন্দর ");

    type_("shun");
    let choices = Choices { exact_first: true, number_keys: false, large_list: true, theme: Theme::Dark };
    choices.save(&settings::test_key()).unwrap();
    type_("dor");
    assert_eq!(desk.text(), "সুন্দর সুন্দর", "a word already begun does not change");
    desk.space();

    desk.clear();
    type_("shundor");
    assert!(list_height() > compact * 6 / 5);
    type_("2");
    assert_eq!(desk.text(), "শুন্দর২");

    // An own word added, then removed, while this text box stays open.
    Choices::default().save(&settings::test_key()).unwrap();
    words::save(&settings::test_key(), &[OwnWord::new("nfs", "নাফিস").unwrap()]).unwrap();
    desk.clear();
    type_("nfs");
    assert_eq!(desk.text(), "নাফিস");
    words::save(&settings::test_key(), &[]).unwrap();
    desk.space();
    desk.clear();
    type_("nfs");
    assert_ne!(desk.text(), "নাফিস");
    desk.space();
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(settings::test_key())).ok().unwrap() };
}
