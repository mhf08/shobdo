//! Shobdo stays out of password boxes. The box here labels itself the way browsers do.
//! Also turning selected letters into Bangla in documents like these.

mod common;

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::Rc;

use common::{pump, TextBox};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[implement(ITfInputScope)]
struct Label(InputScope);

impl ITfInputScope_Impl for Label_Impl {
    fn GetInputScopes(&self, scopes: *mut *mut InputScope, count: *mut u32) -> Result<()> {
        unsafe {
            let memory = CoTaskMemAlloc(size_of::<InputScope>()) as *mut InputScope;
            memory.write(self.0);
            *scopes = memory;
            *count = 1;
        }
        Ok(())
    }
    fn GetPhrase(&self, _: *mut *mut BSTR, _: *mut u32) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn GetRegularExpression(&self) -> Result<BSTR> { Err(E_NOTIMPL.into()) }
    fn GetSRGS(&self) -> Result<BSTR> { Err(E_NOTIMPL.into()) }
    fn GetXML(&self) -> Result<BSTR> { Err(E_NOTIMPL.into()) }
}

#[derive(Default)]
struct Page {
    label: InputScope,
    /// What Windows says about the document.
    kind: Cell<u32>,
    text: RefCell<Vec<u16>>,
    caret: Cell<(i32, i32)>,
    sink: RefCell<Option<ITextStoreACPSink>>,
    /// Refuses to be read or changed at once, as a busy app does.
    busy: Cell<bool>,
    waiting: RefCell<Vec<u32>>,
}

impl Page {
    fn grant(&self, lock: u32) -> HRESULT {
        let sink = self.sink.borrow().clone().unwrap();
        unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(lock)) }.map_or_else(|e| e.code(), |_| S_OK)
    }
    /// The busy app has time again.
    fn catch_up(&self) {
        self.busy.set(false);
        for lock in self.waiting.take() {
            let _ = self.grant(lock);
        }
    }
    fn text(&self) -> String {
        String::from_utf16_lossy(&self.text.borrow())
    }
}

#[implement(ITextStoreACP)]
struct Store(Rc<Page>, HWND);

impl ITextStoreACP_Impl for Store_Impl {
    fn AdviseSink(&self, _: *const GUID, sink: Ref<IUnknown>, _: u32) -> Result<()> {
        self.0.sink.replace(Some(sink.ok()?.cast()?));
        Ok(())
    }
    fn UnadviseSink(&self, _: Ref<IUnknown>) -> Result<()> {
        self.0.sink.replace(None);
        Ok(())
    }
    fn RequestLock(&self, flags: u32) -> Result<HRESULT> {
        const AT_ONCE: u32 = 1; // TS_LF_SYNC
        let lock = flags & !AT_ONCE;
        if !self.0.busy.get() {
            return Ok(self.0.grant(lock));
        }
        if flags & AT_ONCE != 0 {
            return Ok(TS_E_SYNCHRONOUS);
        }
        self.0.waiting.borrow_mut().push(lock);
        Ok(TS_S_ASYNC)
    }
    fn GetStatus(&self) -> Result<TS_STATUS> { Ok(TS_STATUS { dwDynamicFlags: 0, dwStaticFlags: self.0.kind.get() }) }
    fn QueryInsert(&self, start: i32, end: i32, _: u32, from: *mut i32, to: *mut i32) -> Result<()> {
        unsafe { (*from, *to) = (start, end) };
        Ok(())
    }
    fn GetSelection(&self, _: u32, _: u32, selection: *mut TS_SELECTION_ACP, count: *mut u32) -> Result<()> {
        let (start, end) = self.0.caret.get();
        unsafe {
            *selection = TS_SELECTION_ACP { acpStart: start, acpEnd: end, ..Default::default() };
            *count = 1;
        }
        Ok(())
    }
    fn SetSelection(&self, _: u32, selection: *const TS_SELECTION_ACP) -> Result<()> {
        self.0.caret.set(unsafe { ((*selection).acpStart, (*selection).acpEnd) });
        Ok(())
    }
    fn GetText(&self, start: i32, end: i32, out: PWSTR, room: u32, given: *mut u32, runs: *mut TS_RUNINFO, run_room: u32, run_count: *mut u32, next: *mut i32) -> Result<()> {
        let text = self.0.text.borrow();
        let end = if end < 0 { text.len() } else { end as usize };
        let mut count = end - start as usize;
        unsafe {
            if room > 0 {
                count = count.min(room as usize);
                std::ptr::copy_nonoverlapping(text.as_ptr().add(start as usize), out.0, count);
            }
            *given = if room > 0 { count as u32 } else { 0 };
            *run_count = (run_room > 0 && count > 0) as u32;
            if *run_count > 0 {
                *runs = TS_RUNINFO { uCount: count as u32, ..Default::default() };
            }
            *next = start + count as i32;
        }
        Ok(())
    }
    fn SetText(&self, _: u32, start: i32, end: i32, text: &PCWSTR, count: u32) -> Result<TS_TEXTCHANGE> {
        let new = if count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(text.0, count as usize) } };
        self.0.text.borrow_mut().splice(start as usize..end as usize, new.iter().copied());
        Ok(TS_TEXTCHANGE { acpStart: start, acpOldEnd: end, acpNewEnd: start + count as i32 })
    }
    fn InsertTextAtSelection(&self, flags: u32, text: &PCWSTR, count: u32, from: *mut i32, to: *mut i32, change: *mut TS_TEXTCHANGE) -> Result<()> {
        const ONLY_ASK: u32 = 2; // TS_IAS_QUERYONLY
        let (start, end) = self.0.caret.get();
        unsafe {
            if flags & ONLY_ASK != 0 {
                (*from, *to) = (start, end);
                return Ok(());
            }
            let done = self.SetText(0, start, end, text, count)?;
            self.0.caret.set((start, done.acpNewEnd));
            if !from.is_null() && !to.is_null() {
                (*from, *to) = (start, done.acpNewEnd);
            }
            *change = done;
        }
        Ok(())
    }
    fn RetrieveRequestedAttrs(&self, room: u32, values: *mut TS_ATTRVAL, count: *mut u32) -> Result<()> {
        unsafe {
            *count = room.min(1);
            if room > 0 {
                let label: IUnknown = Label(self.0.label).into();
                let value = ManuallyDrop::new(TS_ATTRVAL { idAttr: GUID_PROP_INPUTSCOPE, dwOverlapId: 0, varValue: VARIANT::from(label) });
                std::ptr::copy_nonoverlapping(&*value, values, 1);
            }
        }
        Ok(())
    }
    fn FindNextAttrTransition(&self, _: i32, _: i32, _: u32, _: *const GUID, _: u32, next: *mut i32, found: *mut BOOL, offset: *mut i32) -> Result<()> {
        unsafe { (*next, *found, *offset) = (0, false.into(), 0) };
        Ok(())
    }
    fn RequestSupportedAttrs(&self, _: u32, _: u32, _: *const GUID) -> Result<()> { Ok(()) }
    fn RequestAttrsAtPosition(&self, _: i32, _: u32, _: *const GUID, _: u32) -> Result<()> { Ok(()) }
    fn RequestAttrsTransitioningAtPosition(&self, _: i32, _: u32, _: *const GUID, _: u32) -> Result<()> { Ok(()) }
    fn GetEndACP(&self) -> Result<i32> { Ok(self.0.text.borrow().len() as i32) }
    fn GetActiveView(&self) -> Result<u32> { Ok(1) }
    fn GetWnd(&self, _: u32) -> Result<HWND> { Ok(self.1) }
    fn GetScreenExt(&self, _: u32) -> Result<RECT> { Ok(RECT { left: 0, top: 0, right: 500, bottom: 200 }) }
    fn GetTextExt(&self, _: u32, _: i32, _: i32, place: *mut RECT, clipped: *mut BOOL) -> Result<()> {
        unsafe { (*place, *clipped) = (RECT { left: 100, top: 100, right: 150, bottom: 120 }, false.into()) };
        Ok(())
    }
    fn GetACPFromPoint(&self, _: u32, _: *const POINT, _: u32) -> Result<i32> { Err(E_NOTIMPL.into()) }
    fn GetFormattedText(&self, _: i32, _: i32) -> Result<IDataObject> { Err(E_NOTIMPL.into()) }
    fn GetEmbedded(&self, _: i32, _: *const GUID, _: *const GUID) -> Result<IUnknown> { Err(E_NOTIMPL.into()) }
    fn QueryInsertEmbedded(&self, _: *const GUID, _: *const FORMATETC) -> Result<BOOL> { Ok(false.into()) }
    fn InsertEmbedded(&self, _: u32, _: i32, _: i32, _: Ref<IDataObject>) -> Result<TS_TEXTCHANGE> { Err(E_NOTIMPL.into()) }
    fn InsertEmbeddedAtSelection(&self, _: u32, _: Ref<IDataObject>, _: *mut i32, _: *mut i32, _: *mut TS_TEXTCHANGE) -> Result<()> { Err(E_NOTIMPL.into()) }
}

/// The document must outlive the test: Windows crashes if it is dropped while in use.
fn page(desk: &TextBox, label: InputScope) -> (Rc<Page>, ITfContext, ManuallyDrop<ITfDocumentMgr>) {
    let page = Rc::new(Page { label, ..Default::default() });
    let store: ITextStoreACP = Store(page.clone(), desk.edit).into();
    let (document, context) = desk.document_of(&store);
    (page, context, ManuallyDrop::new(document))
}

#[test]
fn stays_out_of_every_kind_of_password_box() {
    let desk = TextBox::new();
    let (ordinary, context, _document) = page(&desk, IS_DEFAULT);
    assert!(desk.press_in(&context, VK_K));
    assert_eq!(ordinary.text(), "ক");
    assert!(!desk.press_in(&context, VK_RETURN));
    for label in [IS_PASSWORD, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET] {
        let (secret, context, _document) = page(&desk, label);
        assert!(!desk.press_in(&context, VK_K), "label {}", label.0);
        assert_eq!(secret.text(), "");
    }
}

#[test]
fn a_busy_password_box_gets_plain_letters() {
    let desk = TextBox::new();
    let type_ = |context: &ITfContext| [VK_K, VK_A, VK_5].iter().for_each(|k| { desk.press_in(context, *k); });
    let (secret, context, _document) = page(&desk, IS_PASSWORD);
    secret.busy.set(true);
    type_(&context);
    secret.catch_up();
    pump();
    assert_eq!(secret.text(), "ka5");
    let shown = common::list().is_some_and(|list| unsafe { IsWindowVisible(list) }.as_bool());
    assert!(!shown, "no list for a password");

    // An ordinary box that was busy still gets Bangla.
    let (ordinary, context, _document) = page(&desk, IS_DEFAULT);
    ordinary.busy.set(true);
    desk.press_in(&context, VK_K);
    ordinary.catch_up();
    pump();
    assert_eq!(ordinary.text(), "ক");
}

#[test]
fn stays_out_of_a_classic_password_box() {
    const EM_SETPASSWORDCHAR: u32 = 0x00CC;
    let desk = TextBox::new();
    unsafe { SendMessageW(desk.edit, EM_SETPASSWORDCHAR, Some(WPARAM('*' as usize)), Some(LPARAM(0))) };
    assert!(!desk.press(VK_K));
}

#[test]
fn picks_in_private_windows_are_not_kept() {
    use settings::picks;
    let key = settings::test_key();
    std::fs::create_dir_all(std::env::temp_dir().join(key.replace('\\', " "))).unwrap();
    let desk = TextBox::new();
    let pick = |context: &ITfContext| [VK_B, VK_A, VK_R, VK_I, VK_2].iter().for_each(|k| assert!(desk.press_in(context, *k)));
    let (private, context, _document) = page(&desk, IS_PRIVATE);
    pick(&context);
    assert!(!private.text().is_empty());
    assert!(picks::load(&key).is_empty());

    let (ordinary, context, _document) = page(&desk, IS_DEFAULT);
    pick(&context);
    assert_eq!(picks::load(&key), [("bari".to_owned(), ordinary.text())]);
    picks::remove(&key);
}

#[test]
fn turning_leaves_passwords_alone() {
    let desk = TextBox::new();
    for (label, after) in [(IS_DEFAULT, "আমি"), (IS_PASSWORD, "ami")] {
        let (page, context, _document) = page(&desk, label);
        page.text.replace("ami".encode_utf16().collect());
        page.caret.set((0, 3));
        assert_eq!(desk.turn_in(&context), label == IS_DEFAULT);
        assert_eq!(page.text(), after);
    }
}

/// For the boxes of older programs Windows shows a keyboard an empty document, marked as passing.
/// It only does so for an installed keyboard, so this is such a document over a real box.
#[test]
fn turning_works_in_the_boxes_of_older_programs() {
    const EM_SETSEL: u32 = 0x00B1;
    const EM_SETREADONLY: u32 = 0x00CF;
    let desk = TextBox::new();
    for class in ["EDIT", "RICHEDIT50W"] {
        let (empty, context, _document) = page(&desk, IS_DEFAULT);
        empty.kind.set(TF_SS_TRANSITORY);
        let old = common::older_box(class);
        let send = |message, w: usize, l: isize| unsafe { SendMessageW(old, message, Some(WPARAM(w)), Some(LPARAM(l))) };
        unsafe { SetWindowTextW(old, &HSTRING::from("hi ami\r\nlikhi ")).unwrap() };
        send(EM_SETSEL, 0, 0);
        assert!(!desk.turn_in(&context), "{class}: nothing is selected");
        send(EM_SETSEL, 3, -1);
        assert!(desk.turn_in(&context), "{class}");
        assert_eq!(common::text_of(old), "hi আমি\r\nলিখি ", "{class}");
        send(EM_SETREADONLY, 1, 0);
        send(EM_SETSEL, 3, -1);
        assert!(!desk.turn_in(&context), "{class}: read-only text");
        assert_eq!(empty.text(), "");
        unsafe { DestroyWindow(old).unwrap() };
    }
}

/// Chrome marks its documents in the same way, but they are not empty and it has no Windows box.
#[test]
fn turning_works_in_chrome() {
    let desk = TextBox::new();
    let (page, context, _document) = page(&desk, IS_DEFAULT);
    page.kind.set(TF_SS_TRANSITORY | TS_SS_NOHIDDENTEXT);
    page.text.replace("ami ".encode_utf16().collect());
    let window = common::older_box("STATIC");
    page.caret.set((4, 4));
    assert!(!desk.turn_in(&context), "nothing is selected");
    page.caret.set((0, 4));
    assert!(desk.turn_in(&context));
    assert_eq!(page.text(), "আমি ");
    assert_eq!(page.caret.get(), (4, 4), "typing goes on after the space");
    unsafe { DestroyWindow(window).unwrap() };
}
