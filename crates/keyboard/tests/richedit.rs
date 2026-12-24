//! Types into a real RichEdit control (the kind of text box Notepad uses),
//! with a real mouse message for the click. Nothing is installed.
//! Set LIST_PICTURE to a .bmp path to save a picture of the suggestion list.

mod common;

use common::{pump, Picture, TextBox};
use std::cell::Cell;
use std::rc::Rc;
use windows::core::{implement, Interface, Ref, Result};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const EM_POSFROMCHAR: u32 = 0x00D6;

#[test]
fn types_and_clicks_in_a_real_text_box() {
    unsafe {
        let desk = TextBox::new();
        let edit = desk.edit;
        let type_ = |word: &str| word.bytes().for_each(|b| assert!(desk.press(VIRTUAL_KEY(b.to_ascii_uppercase() as u16))));

        type_("ami");
        assert_eq!(desk.text(), "আমি");
        desk.space();
        type_("bari");
        let first = desk.text();
        assert_eq!(first, "আমি বারি");
        let list = common::list().expect("no suggestion list");
        assert!(IsWindowVisible(list).as_bool());
        let (mut place, mut home) = (RECT::default(), RECT::default());
        GetWindowRect(list, &mut place).unwrap();
        GetWindowRect(edit, &mut home).unwrap();
        println!("text box {home:?}\nlist {place:?}");
        assert!(place.left > home.left && place.left < home.left + 200 && place.top > home.top && place.top < home.top + 100);
        assert_eq!(GetFocus(), edit, "the list must not take the focus");
        if let Ok(path) = std::env::var("LIST_PICTURE") {
            Picture::of(list).save(&path);
        }

        // The Avro bug, with a real mouse message at the start of the text.
        let at = SendMessageW(edit, EM_POSFROMCHAR, Some(WPARAM(0)), Some(LPARAM(0))).0;
        let place = LPARAM(at + 1 + (4 << 16));
        SendMessageW(edit, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(place));
        SendMessageW(edit, WM_LBUTTONUP, Some(WPARAM(0)), Some(place));
        pump();
        assert!(!IsWindowVisible(list).as_bool(), "the click must close the list");
        type_("tumi");
        assert_eq!(desk.text(), format!("তুমি{first}"));

        // Pick the second suggestion with the mouse.
        assert!(IsWindowVisible(list).as_bool());
        let mut size = RECT::default();
        GetClientRect(list, &mut size).unwrap();
        let place = LPARAM(20 + (((size.bottom * 2 / 5) as isize) << 16));
        SendMessageW(list, WM_LBUTTONUP, Some(WPARAM(0)), Some(place));
        pump();
        assert!(!IsWindowVisible(list).as_bool());
        assert_ne!(desk.text(), format!("তুমি{first}"));
        assert!(desk.text().ends_with(&first));
        println!("after the mouse pick: {}", desk.text());
    }
}

/// An app that switches the keyboard off as soon as its text changes.
#[implement(ITfTextEditSink)]
struct Impatient {
    armed: Rc<Cell<bool>>,
    switch_off: Box<dyn Fn()>,
}

impl ITfTextEditSink_Impl for Impatient_Impl {
    fn OnEndEdit(&self, _: Ref<ITfContext>, _: u32, _: Ref<ITfEditRecord>) -> Result<()> {
        if self.armed.replace(false) {
            (self.switch_off)();
        }
        Ok(())
    }
}

#[test]
fn switching_off_during_a_mouse_pick_is_safe() {
    unsafe {
        let desk = TextBox::new();
        for vk in [VK_B, VK_A, VK_R, VK_I] {
            desk.press(vk);
        }
        let list = common::list().expect("no suggestion list");
        let armed = Rc::new(Cell::new(false));
        let app: ITfTextEditSink = Impatient { armed: armed.clone(), switch_off: Box::new(desk.switch_off()) }.into();
        desk.context().cast::<ITfSource>().unwrap().AdviseSink(&ITfTextEditSink::IID, &app).unwrap();
        armed.set(true);
        SendMessageW(list, WM_LBUTTONUP, Some(WPARAM(0)), Some(LPARAM(20 + (40 << 16))));
        assert!(!armed.get() && !IsWindow(Some(list)).as_bool(), "the list must have gone during the click");
        pump();
        assert!(!desk.text().is_empty());
    }
}
