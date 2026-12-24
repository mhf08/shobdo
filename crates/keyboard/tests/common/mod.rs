//! A real RichEdit text box with the keyboard attached. Nothing is installed.
#![allow(dead_code)] // each test file uses a part of it

mod picture;
#[allow(unused_imports)] // as above
pub use picture::Picture;

use windows::core::{w, Interface, GUID, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const EM_SETEDITSTYLE: u32 = 0x0400 + 204;
const SES_USECTF: usize = 0x0001_0000;

pub fn pump() {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// The suggestion list of this test. Tests run side by side, and each has its own.
pub fn list() -> Option<HWND> {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    let mut last = None;
    loop {
        last = Some(unsafe { FindWindowExW(None, last, w!("ShobdoList"), None) }.ok()?);
        if unsafe { GetWindowThreadProcessId(last?, None) == GetCurrentThreadId() } {
            return last;
        }
    }
}

/// A box of a program that knows nothing of Windows' text services, with the focus.
pub fn older_box(class: &str) -> HWND {
    unsafe {
        let style = WS_POPUP | WINDOW_STYLE(ES_MULTILINE as u32);
        let edit = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, &HSTRING::from(class), w!(""), style, 100, 100, 500, 200, None, None, None, None).unwrap();
        let _ = ShowWindow(edit, SW_SHOWNOACTIVATE);
        let _ = SetFocus(Some(edit));
        edit
    }
}

pub fn text_of(window: HWND) -> String {
    let mut text = [0u16; 200];
    let length = unsafe { GetWindowTextW(window, &mut text) } as usize;
    String::from_utf16_lossy(&text[..length])
}

pub struct TextBox {
    pub edit: HWND,
    manager: ITfThreadMgr,
    service: ITfTextInputProcessorEx,
    keys: ITfKeyEventSink,
    app: u32,
}

impl TextBox {
    pub fn new() -> TextBox {
        Self::of_kind("Msftedit.dll", "RICHEDIT50W")
    }

    pub fn of_kind(library: &str, class: &str) -> TextBox {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
            // US keys, for this thread only: tests run side by side. The installed Shobdo may be the user's choice now, and
            // would answer in place of the one tested.
            let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).unwrap();
            let none = GUID::zeroed();
            let _ = profiles.ActivateProfile(TF_PROFILETYPE_KEYBOARDLAYOUT, 0x0409, &none, &none, HKL(0x0409_0409 as *mut _), TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
            let app = manager.Activate().unwrap();
            LoadLibraryExW(&HSTRING::from(library), None, LOAD_WITH_ALTERED_SEARCH_PATH).unwrap();
            let style = WS_POPUP | WINDOW_STYLE(ES_MULTILINE as u32);
            let edit = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, &HSTRING::from(class), w!(""), style, 100, 100, 500, 200, None, None, None, None).unwrap();
            SendMessageW(edit, EM_SETEDITSTYLE, Some(WPARAM(SES_USECTF)), Some(LPARAM(SES_USECTF as isize)));
            let _ = ShowWindow(edit, SW_SHOWNOACTIVATE);
            let _ = SetFocus(Some(edit));
            pump();
            assert_eq!(GetFocus(), edit);
            assert!(GetModuleHandleW(w!("bangla_tsf.dll")).is_err(), "the installed keyboard must stay out");
            let service = bangla_tsf::new_text_service_for_tests();
            let client = manager.cast::<ITfClientId>().unwrap().GetClientId(&bangla_tsf::CLSID_KEYBOARD).unwrap();
            service.ActivateEx(&manager, client, 0).unwrap();
            SetKeyboardState(&[0; 256]).unwrap();
            TextBox { edit, keys: service.cast().unwrap(), manager, service, app }
        }
    }

    /// Asks, sends and lets everything be drawn. Returns true if the keyboard used the key.
    pub fn press(&self, vk: VIRTUAL_KEY) -> bool {
        let context = unsafe { self.manager.GetFocus().expect("no TSF document").GetTop().unwrap() };
        self.press_in(&context, vk)
    }

    pub fn press_in(&self, context: &ITfContext, vk: VIRTUAL_KEY) -> bool {
        let (w, l) = (WPARAM(vk.0 as usize), LPARAM(0));
        let used = unsafe {
            self.keys.OnTestKeyDown(context, w, l).unwrap().as_bool() && self.keys.OnKeyDown(context, w, l).unwrap().as_bool()
        };
        pump();
        used
    }

    /// Control, Shift and Space: turns selected letters into Bangla.
    pub fn turn_in(&self, context: &ITfContext) -> bool {
        self.turn_held(|| self.press_in(context, VK_SPACE))
    }

    pub fn turn(&self) -> bool {
        self.turn_in(&self.context())
    }

    /// The same while the keys stay down.
    pub fn turn_repeated(&self) -> bool {
        self.turn_held(|| self.key_down(VK_SPACE, LPARAM(1 << 30)))
    }

    fn turn_held(&self, press: impl Fn() -> bool) -> bool {
        let mut keys = [0u8; 256];
        unsafe {
            (keys[VK_CONTROL.0 as usize], keys[VK_SHIFT.0 as usize]) = (0x80, 0x80);
            SetKeyboardState(&keys).unwrap();
            let used = press();
            SetKeyboardState(&[0; 256]).unwrap();
            used
        }
    }

    pub fn key_down(&self, vk: VIRTUAL_KEY, about: LPARAM) -> bool {
        let used = unsafe { self.keys.OnKeyDown(&self.context(), WPARAM(vk.0 as usize), about).unwrap().as_bool() };
        pump();
        used
    }

    /// Text kept by Windows itself, with no window. Keep the document: Windows
    /// crashes if it is dropped while in use.
    pub fn document_without_app(&self) -> (ITfDocumentMgr, ITfContext) {
        self.document(None)
    }

    /// The same with text kept by the test.
    pub fn document_of(&self, store: &ITextStoreACP) -> (ITfDocumentMgr, ITfContext) {
        self.document(Some(&store.cast().unwrap()))
    }

    fn document(&self, store: Option<&windows::core::IUnknown>) -> (ITfDocumentMgr, ITfContext) {
        unsafe {
            let document = self.manager.CreateDocumentMgr().unwrap();
            let (mut context, mut cookie) = (None, 0);
            document.CreateContext(self.app, 0, store, &mut context, &mut cookie).unwrap();
            let context = context.unwrap();
            document.Push(&context).unwrap();
            (document, context)
        }
    }

    /// The app stops using the keyboard.
    pub fn switch_off(&self) -> impl Fn() + 'static {
        let service = self.service.clone();
        move || { let _ = unsafe { service.Deactivate() }; }
    }

    /// The sign next to the clock, as Windows gets it.
    pub fn mode_button(&self) -> ITfLangBarItemButton {
        unsafe { self.manager.cast::<ITfLangBarItemMgr>().unwrap().GetItem(&GUID_LBI_INPUTMODE).unwrap().cast().unwrap() }
    }

    pub fn select(&self, start: usize, end: isize) {
        const EM_SETSEL: u32 = 0x00B1;
        unsafe { SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM(end))) };
        pump();
    }

    pub fn context(&self) -> ITfContext {
        unsafe { self.manager.GetFocus().expect("no TSF document").GetTop().unwrap() }
    }

    pub fn space(&self) {
        assert!(!self.press(VK_SPACE));
        self.plain_character(32);
    }

    /// Typing without any keyboard software.
    pub fn plain_character(&self, c: u16) {
        unsafe { SendMessageW(self.edit, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))) };
        pump();
    }

    pub fn clear(&self) {
        unsafe { SendMessageW(self.edit, WM_SETTEXT, None, Some(LPARAM(w!("").as_ptr() as isize))) };
        pump();
    }

    pub fn text(&self) -> String {
        unsafe {
            let mut buffer = [0u16; 4096];
            let n = SendMessageW(self.edit, WM_GETTEXT, Some(WPARAM(buffer.len())), Some(LPARAM(buffer.as_mut_ptr() as isize)));
            String::from_utf16_lossy(&buffer[..n.0 as usize])
        }
    }
}

impl Drop for TextBox {
    fn drop(&mut self) {
        unsafe {
            let _ = self.service.Deactivate();
            let _ = DestroyWindow(self.edit);
        }
    }
}

