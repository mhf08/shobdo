//! Text boxes of older programs. Windows shows a keyboard an empty document for them, so the
//! selected text can only be read and replaced through the box itself.

use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{ITfContext, TF_SS_TRANSITORY};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::service::class_of;

const EM_GETSEL: u32 = 0x00B0;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_GETSELTEXT: u32 = 0x0400 + 62;
const EM_GETOPTIONS: u32 = 0x0400 + 78;

pub struct OldBox {
    window: HWND,
    rich: bool,
}

impl OldBox {
    /// The box the user types in, if it is such a box and its text can be changed.
    pub fn of(context: &ITfContext) -> Option<OldBox> {
        unsafe {
            // Chrome marks its documents in the same way, but has no Windows box.
            if context.GetStatus().ok()?.dwStaticFlags & TF_SS_TRANSITORY == 0 {
                return None;
            }
            let window = GetFocus();
            let class = class_of(window);
            let rich = class.contains("richedit");
            // A box that is not Unicode would turn Bangla into question marks.
            if !(rich || class.contains("edit")) || !IsWindowUnicode(window).as_bool() {
                return None;
            }
            let options = if rich { SendMessageW(window, EM_GETOPTIONS, None, None).0 as i32 } else { GetWindowLongW(window, GWL_STYLE) };
            (options & ES_READONLY == 0).then_some(OldBox { window, rich })
        }
    }

    fn places(&self) -> (usize, usize) {
        let (mut start, mut end) = (0u32, 0u32);
        unsafe { SendMessageW(self.window, EM_GETSEL, Some(WPARAM(&mut start as *mut _ as usize)), Some(LPARAM(&mut end as *mut _ as isize))) };
        (start as usize, end as usize)
    }

    pub fn has_selection(&self) -> bool {
        let (start, end) = self.places();
        start < end
    }

    /// The selected text, unless there is none or it is longer than `most`.
    pub fn selected(&self, most: usize) -> Option<String> {
        let (start, end) = self.places();
        if start >= end || end - start > most {
            return None;
        }
        let text = unsafe {
            if self.rich {
                let mut text = vec![0u16; end - start + 2];
                let length = SendMessageW(self.window, EM_GETSELTEXT, None, Some(LPARAM(text.as_mut_ptr() as isize))).0 as usize;
                text.truncate(length);
                text
            } else {
                let mut text = vec![0u16; end + 1];
                let length = SendMessageW(self.window, WM_GETTEXT, Some(WPARAM(text.len())), Some(LPARAM(text.as_mut_ptr() as isize))).0 as usize;
                text.truncate(length);
                text.get(start..end)?.to_vec()
            }
        };
        String::from_utf16(&text).ok()
    }

    /// Like typing over it. These boxes cannot undo that, whoever does it.
    pub fn replace(&self, text: &str) {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(self.window, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize))) };
    }
}
