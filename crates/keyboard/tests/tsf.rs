//! Runs the real keyboard against the real Windows text system (msctf.dll),
//! with a plain in-memory document instead of an app. Nothing is installed.

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use windows::core::{implement, Interface, Result, IUnknown};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;

type Edit = Box<dyn FnOnce(u32)>;

#[implement(ITfEditSession)]
struct Session(RefCell<Option<Edit>>);
impl ITfEditSession_Impl for Session_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        if let Some(f) = self.0.take() {
            f(ec);
        }
        Ok(())
    }
}

/// A document with our keyboard attached, and an "app" that can edit it too.
struct Desk {
    manager: ITfThreadMgr,
    service: ITfTextInputProcessorEx,
    keys: ITfKeyEventSink,
    app: u32,
    document: ITfDocumentMgr,
    context: ITfContext,
}

const OUR_KEYBOARD: windows::core::GUID = bangla_tsf::CLSID_KEYBOARD;

impl Desk {
    fn new() -> Desk {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
            let app = manager.Activate().unwrap();
            let keyboard = manager.cast::<ITfClientId>().unwrap().GetClientId(&OUR_KEYBOARD).unwrap();
            let service = bangla_tsf::new_text_service_for_tests();
            service.ActivateEx(&manager, keyboard, 0).unwrap();
            let (document, context) = Self::document(&manager, app);
            manager.SetFocus(&document).unwrap();
            SetKeyboardState(&[0; 256]).unwrap();
            Desk { keys: service.cast().unwrap(), manager, service, app, document, context }
        }
    }

    fn document(manager: &ITfThreadMgr, app: u32) -> (ITfDocumentMgr, ITfContext) {
        unsafe {
            let document = manager.CreateDocumentMgr().unwrap();
            let (mut context, mut cookie) = (None, 0);
            document.CreateContext(app, 0, None::<&IUnknown>, &mut context, &mut cookie).unwrap();
            let context = context.unwrap();
            document.Push(&context).unwrap();
            (document, context)
        }
    }

    /// Like Windows: ask first, then send. Returns true if the keyboard used it.
    fn vk(&self, vk: VIRTUAL_KEY) -> bool {
        self.vk_in(&self.context, vk)
    }

    fn vk_in(&self, context: &ITfContext, vk: VIRTUAL_KEY) -> bool {
        unsafe {
            self.keys.OnTestKeyDown(context, WPARAM(vk.0 as usize), LPARAM(0)).unwrap().as_bool()
                && self.keys.OnKeyDown(context, WPARAM(vk.0 as usize), LPARAM(0)).unwrap().as_bool()
        }
    }

    fn with(&self, down: VIRTUAL_KEY, vk: VIRTUAL_KEY) -> bool {
        let mut state = [0u8; 256];
        state[down.0 as usize] = 0x80;
        unsafe { SetKeyboardState(&state).unwrap() };
        let used = self.vk(vk);
        unsafe { SetKeyboardState(&[0; 256]).unwrap() };
        used
    }

    /// Lowercase letters as typed, capitals with Shift, digits on the top row.
    fn type_(&self, text: &str) {
        for c in text.chars() {
            let vk = VIRTUAL_KEY(c.to_ascii_uppercase() as u16);
            let used = if c.is_ascii_uppercase() { self.with(VK_SHIFT, vk) } else { self.vk(vk) };
            assert!(used, "key {c} was not used");
        }
    }

    fn edit(&self, context: &ITfContext, f: impl FnOnce(u32) + 'static) {
        let session: ITfEditSession = Session(RefCell::new(Some(Box::new(f)))).into();
        unsafe {
            context.RequestEditSession(self.app, &session, TF_ES_SYNC | TF_ES_READWRITE).unwrap().ok().unwrap();
        }
    }

    /// Space as an app does it: the keyboard passes it on, the app inserts it.
    fn space(&self) {
        assert!(!self.vk(VK_SPACE), "space must reach the app");
        self.app_types(" ");
    }

    fn app_types(&self, text: &str) {
        let context = self.context.clone();
        let text: Vec<u16> = text.encode_utf16().collect();
        self.edit(&self.context, move |ec| unsafe {
            let insert: ITfInsertAtSelection = context.cast().unwrap();
            let range = insert.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text).unwrap();
            range.Collapse(ec, TF_ANCHOR_END).unwrap();
            select(&context, ec, range);
        });
    }

    /// What a mouse click does inside a document: it only moves the caret.
    fn click(&self, at: i32) {
        let context = self.context.clone();
        self.edit(&self.context, move |ec| unsafe {
            let range = context.GetStart(ec).unwrap();
            let mut moved = 0;
            range.ShiftEnd(ec, at, &mut moved, std::ptr::null()).unwrap();
            assert_eq!(moved, at);
            range.Collapse(ec, TF_ANCHOR_END).unwrap();
            select(&context, ec, range);
        });
    }

    fn text(&self) -> String {
        self.text_of(&self.context)
    }

    fn text_of(&self, context: &ITfContext) -> String {
        let out = std::rc::Rc::new(RefCell::new(String::new()));
        let (o, c) = (out.clone(), context.clone());
        self.edit(context, move |ec| unsafe {
            let range = c.GetStart(ec).unwrap();
            range.ShiftEndToRange(ec, &c.GetEnd(ec).unwrap(), TF_ANCHOR_END).unwrap();
            let (mut buffer, mut len) = ([0u16; 4096], 0);
            range.GetText(ec, 0, &mut buffer, &mut len).unwrap();
            *o.borrow_mut() = String::from_utf16_lossy(&buffer[..len as usize]);
        });
        let text = out.borrow().clone();
        text
    }

    /// Lets Windows deliver what it has queued, as every app does between keys.
    fn pump(&self) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    fn composing(&self) -> bool {
        self.pump();
        unsafe {
            let compositions: ITfContextComposition = self.context.cast().unwrap();
            let list = compositions.EnumCompositions().unwrap();
            let (mut one, mut n) = ([None], 0);
            let _ = list.Next(&mut one, &mut n);
            n == 1
        }
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        unsafe {
            let _ = self.service.Deactivate();
            let _ = self.document.Pop(TF_POPF_ALL);
            let _ = self.manager.Deactivate();
        }
    }
}

unsafe fn select(context: &ITfContext, ec: u32, range: ITfRange) {
    let mut selection = TF_SELECTION {
        range: ManuallyDrop::new(Some(range)),
        style: TF_SELECTIONSTYLE { ase: TF_AE_NONE, fInterimChar: false.into() },
    };
    context.SetSelection(ec, &[std::ptr::read(&selection)]).unwrap();
    ManuallyDrop::drop(&mut selection.range);
}

#[test]
fn types_a_sentence() {
    let d = Desk::new();
    d.type_("ami");
    assert_eq!(d.text(), "আমি");
    assert!(d.composing());
    d.space();
    assert!(!d.composing());
    d.type_("baRi");
    d.space();
    d.type_("jabo");
    assert!(!d.vk(VK_RETURN));
    assert_eq!(d.text(), "আমি বা\u{09DC}ি জাব");
}

/// The Avro bug: click elsewhere in the same window, then keep typing.
#[test]
fn a_click_ends_the_word() {
    let d = Desk::new();
    d.type_("ami");
    d.space();
    d.type_("ami");
    assert_eq!(d.text(), "আমি আমি");
    d.click(0);
    assert!(!d.composing(), "the click must end the word at once");
    d.type_("tumi");
    assert_eq!(d.text(), "তুমিআমি আমি");
}

/// The same, with the next key arriving before Windows told anyone.
#[test]
fn a_click_then_a_very_fast_key() {
    let d = Desk::new();
    d.type_("ami");
    d.click(0);
    d.type_("tumi");
    assert_eq!(d.text(), "তুমিআমি");
    assert!(d.composing());
    d.space();
    assert_eq!(d.text(), "তুমি আমি");
    assert!(!d.composing());
}

#[test]
fn a_click_inside_the_word_ends_it_too() {
    let d = Desk::new();
    d.type_("ami");
    d.click(1);
    assert!(!d.composing());
    d.type_("k");
    assert_eq!(d.text(), "আকমি");
}

/// Windows' own notices, handed over directly: whether Windows sends them depends on which
/// program is in front. (It also closes the word itself, before the first of them.)
#[test]
fn every_focus_notice_ends_the_word() {
    let d = Desk::new();
    let (other, _context) = Desk::document(&d.manager, d.app);
    unsafe {
        d.type_("ami");
        assert!(d.composing());
        d.service.cast::<ITfThreadMgrEventSink>().unwrap().OnSetFocus(&other, &d.document).unwrap();
        assert!(!d.composing(), "another text box");
        d.type_("tumi");
        assert!(d.composing());
        d.service.cast::<ITfThreadFocusSink>().unwrap().OnKillThreadFocus().unwrap();
        assert!(!d.composing(), "another window");
        assert_eq!(d.text(), "আমিতুমি");
        let _ = other.Pop(TF_POPF_ALL);
    }
}

/// Two text boxes in one app, as in a web form: only the window focus moves.
/// Must hold even if another program takes the focus in the middle.
#[test]
fn a_real_focus_change_does_not_mix_words() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let d = Desk::new();
    let (other, other_context) = Desk::document(&d.manager, d.app);
    unsafe {
        let window = || CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
        let (first, second) = (window(), window());
        let _ = d.manager.AssociateFocus(first, &d.document); // "no previous document" counts as an error
        let _ = d.manager.AssociateFocus(second, &other); // "no previous document" counts as an error
        let _ = SetFocus(Some(first));
        d.type_("ami");
        let _ = SetFocus(Some(second));
        for vk in [VK_T, VK_U, VK_M, VK_I] {
            assert!(d.vk_in(&other_context, vk));
        }
        assert_eq!(d.text(), "আমি");
        assert_eq!(d.text_of(&other_context), "তুমি");
        let _ = SetFocus(Some(first));
        d.type_("tumi");
        assert_eq!(d.text(), "আমিতুমি");
        let _ = DestroyWindow(first);
        let _ = DestroyWindow(second);
        let _ = other.Pop(TF_POPF_ALL);
    }
}

/// Even if Windows never reports the focus change, letters must not mix.
#[test]
fn an_unreported_focus_change_does_not_mix_words() {
    let d = Desk::new();
    let (other, other_context) = Desk::document(&d.manager, d.app);
    d.type_("ami");
    for vk in [VK_T, VK_U, VK_M, VK_I] {
        assert!(d.vk_in(&other_context, vk));
    }
    assert_eq!(d.text(), "আমি");
    assert_eq!(d.text_of(&other_context), "তুমি");
    assert!(!d.composing());
    unsafe {
        let _ = other.Pop(TF_POPF_ALL);
    }
}

#[test]
fn losing_the_window_ends_the_word() {
    let d = Desk::new();
    d.type_("ami");
    unsafe { d.keys.OnSetFocus(false).unwrap() };
    assert!(!d.composing());
    unsafe { d.keys.OnSetFocus(true).unwrap() };
    d.type_("tumi");
    assert_eq!(d.text(), "আমিতুমি");
}

/// A tab or window closes in the middle of a word.
#[test]
fn closing_the_document_is_safe() {
    let d = Desk::new();
    for pumped in [true, false] {
        for _ in 0..50 {
            let (document, context) = Desk::document(&d.manager, d.app);
            unsafe { d.manager.SetFocus(&document).unwrap() };
            for vk in [VK_A, VK_M, VK_I] {
                assert!(d.vk_in(&context, vk));
            }
            if pumped {
                d.pump();
            }
            unsafe { document.Pop(TF_POPF_ALL).unwrap() };
            drop(context);
            drop(document);
            if pumped {
                d.pump();
            }
        }
    }
    unsafe { d.manager.SetFocus(&d.document).unwrap() };
    d.type_("tumi");
    d.pump();
    assert_eq!(d.text(), "তুমি");
}

/// Avro keeps the old word after these.
#[test]
fn shortcuts_end_the_word_and_reach_the_app() {
    let d = Desk::new();
    for vk in [VK_V, VK_TAB, VK_A] {
        d.type_("ami");
        assert!(!d.with(VK_CONTROL, vk));
        assert!(!d.composing());
    }
    assert_eq!(d.text(), "আমিআমিআমি");
}

#[test]
fn the_app_can_end_the_word() {
    let d = Desk::new();
    d.type_("ami");
    unsafe {
        let owner: ITfContextOwnerCompositionServices = d.context.cast().unwrap();
        owner.TerminateComposition(None::<&ITfCompositionView>).unwrap();
    }
    assert!(!d.composing());
    d.type_("tumi");
    assert_eq!(d.text(), "আমিতুমি");
}

#[test]
fn backspace_edits_the_letters_then_belongs_to_the_app() {
    let d = Desk::new();
    d.type_("ami");
    d.vk(VK_BACK);
    assert_eq!(d.text(), "আম");
    d.vk(VK_BACK);
    d.vk(VK_BACK);
    assert_eq!(d.text(), "");
    assert!(!d.composing());
    assert!(!d.vk(VK_BACK), "nothing to erase: the app's key");
}

#[test]
fn erases_only_its_own_word() {
    let d = Desk::new();
    d.type_("ami");
    d.space();
    d.type_("tumi");
    assert!(d.with(VK_CONTROL, VK_BACK));
    assert_eq!(d.text(), "আমি ");
}

#[test]
fn typing_replaces_selected_text() {
    let d = Desk::new();
    d.app_types("old");
    let c = d.context.clone();
    d.edit(&d.context, move |ec| unsafe {
        let all = c.GetStart(ec).unwrap();
        all.ShiftEndToRange(ec, &c.GetEnd(ec).unwrap(), TF_ANCHOR_END).unwrap();
        select(&c, ec, all);
    });
    d.type_("ami");
    assert_eq!(d.text(), "আমি");
}

#[test]
fn picks_from_the_list() {
    let d = Desk::new();
    d.type_("ami5");
    assert_eq!(d.text(), "ami");
    assert!(!d.composing());
    d.space();
    d.type_("ami");
    let first = d.text();
    assert!(d.vk(VK_TAB));
    assert_ne!(d.text(), first);
    assert!(d.with(VK_SHIFT, VK_TAB));
    assert_eq!(d.text(), first);
    assert!(d.vk(VK_ESCAPE));
    assert!(!d.composing());
    assert!(!d.vk(VK_TAB), "no word: Tab belongs to the app");
}

#[test]
fn stays_out_of_disabled_fields() {
    let d = Desk::new();
    unsafe {
        let flag = d.context.cast::<ITfCompartmentMgr>().unwrap().GetCompartment(&GUID_COMPARTMENT_KEYBOARD_DISABLED).unwrap();
        flag.SetValue(d.app, &1i32.into()).unwrap();
        assert!(!d.vk(VK_A));
        flag.SetValue(d.app, &0i32.into()).unwrap();
        assert!(d.vk(VK_A));
    }
}

#[test]
fn shift_alone_changes_nothing() {
    let d = Desk::new();
    d.type_("am");
    assert!(!d.vk(VK_SHIFT));
    assert!(!d.vk(VK_VOLUME_UP));
    assert!(d.composing());
    d.type_("i");
    assert_eq!(d.text(), "আমি");
}

/// Random keys and clicks: every letter must land where the caret is, and text
/// that is already finished must never change.
#[test]
fn finished_text_never_changes() {
    let d = Desk::new();
    let mut seed = 12345u32;
    let mut random = |n: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) % n
    };
    let words = ["ami", "tumi", "bangla", "kemon", "valo", "ache", "shundor"];
    let mut end = 0;
    for _ in 0..150 {
        let before: Vec<char> = d.text().chars().collect();
        let at = random(before.len() as u32 + 1) as usize;
        if at == end {
            // The caret would not move, so the word would rightly go on.
            d.vk(VK_LEFT);
        }
        d.click(at as i32);
        d.type_(words[random(words.len() as u32) as usize]);
        let after: Vec<char> = d.text().chars().collect();
        assert_eq!(after[..at], before[..at]);
        assert!(after.ends_with(&before[at..]));
        assert!(after.len() > before.len());
        end = at + after.len() - before.len();
        if random(2) == 0 {
            d.pump();
        }
    }
}
