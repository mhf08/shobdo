//! Connects Windows' text system (TSF) to [`Session`].
//!
//! One word is one TSF composition. It ends when the user finishes it, and also
//! whenever the caret, the focus or the app moves away from it. After that no
//! key can change it, which is what keeps words from mixing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use session::{Effect, Key, Session};
use settings::{picks, Choices};
use windows::core::{implement, ComObject, IUnknown, IUnknownImpl, Interface, Ref, Result, BOOL, BSTR, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::keys::{self, Modifiers};
use crate::list_window::ListWindow;
use crate::mode_button::ModeButton;
use crate::old_box::{is_old, OldBox};
use crate::{guard, GUID_ENGLISH, GUID_TYPING};

/// The composition of the word being typed.
#[derive(Clone)]
struct Word {
    id: u32,
    context: ITfContext,
    composition: ITfComposition,
    edit_sink: u32,
    layout_sink: Option<u32>,
    like_notepad: bool,
}

#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfTextEditSink,
    ITfTextLayoutSink,
    ITfCompartmentEventSink,
    ITfDisplayAttributeProvider
)]
#[derive(Default)]
pub struct Service {
    manager: RefCell<Option<ITfThreadMgr>>,
    client: Cell<u32>,
    sinks: RefCell<Vec<u32>>,
    /// Loaded at the first key, so apps nobody types Bangla in stay small.
    session: RefCell<Option<Session>>,
    word: RefCell<Option<Word>>,
    words_started: Cell<u32>,
    list: RefCell<Option<Rc<ListWindow>>>,
    underline: Cell<u32>,
    /// Read again at the start of each word.
    choices: Cell<Choices>,
    /// The user's own words as last read, to see whether they changed.
    own_words: RefCell<Vec<u8>>,
    /// The file with picked suggestions as last read. `None`: they are not used.
    picks: Cell<Option<picks::Stamp>>,
    /// Says whether Shobdo types English now, the same for all apps.
    mode: RefCell<Option<ITfCompartment>>,
    mode_sink: Cell<Option<u32>>,
    /// The F12 that is held down now turned letters into Bangla, so the app must not get it.
    took_f12: Cell<bool>,
    button: RefCell<Option<ComObject<ModeButton>>>,
    /// Tests send keys straight to us: Windows accepts a key sink only from an
    /// installed keyboard.
    keys_sent_directly: bool,
}

impl Service {
    pub fn for_tests() -> Self {
        Service { keys_sent_directly: true, ..Default::default() }
    }
}

type Edit = Box<dyn FnOnce(u32) -> Result<()>>;

#[implement(ITfEditSession)]
struct EditSession(Cell<Option<Edit>>);

impl ITfEditSession_Impl for EditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        match self.0.take() {
            Some(edit) => guard(|| edit(ec)).unwrap_or_else(|| Err(E_FAIL.into())),
            None => Ok(()),
        }
    }
}

// ---- Words ----------------------------------------------------------------

impl Service_Impl {
    fn current(&self) -> Option<Word> {
        self.word.borrow().clone()
    }

    fn with_session<T>(&self, f: impl FnOnce(&mut Session) -> T) -> T {
        f(self.session.borrow_mut().get_or_insert_with(Session::default))
    }

    fn forget_letters(&self) {
        if let Some(session) = self.session.borrow_mut().as_mut() {
            session.end();
        }
        self.save_learned();
    }

    /// Keeps a suggestion the user has just picked.
    fn save_learned(&self) {
        let learned = self.session.borrow_mut().as_mut().and_then(Session::take_learned);
        if let Some((typed, word)) = learned {
            // Without it only the order of the suggestions stays as it was.
            let _ = picks::add(&self.key(), &typed, &word);
        }
    }

    fn key(&self) -> String {
        if self.keys_sent_directly { settings::test_key() } else { settings::KEY.to_owned() }
    }

    /// Everything the user may have changed since the last word.
    fn read_choices(&self) {
        let key = self.key();
        let choices = Choices::load(&key);
        self.choices.set(choices);
        self.with_session(|s| s.set_choices(choices.exact_first, choices.number_keys));
        let own = settings::words::read(&key);
        if own != *self.own_words.borrow() {
            let words: Vec<_> = settings::words::parse(&own).into_iter().map(|w| (w.typed, w.bangla)).collect();
            self.with_session(|s| s.set_own_words(&words));
            self.own_words.replace(own);
        }
        let now = choices.remember.then(|| picks::stamp(&key));
        if now != self.picks.replace(now) {
            let known = if choices.remember { picks::load(&key) } else { Vec::new() };
            self.with_session(|s| s.set_picks(known));
        }
    }

    /// Runs `f` with a lock on the document: now if possible, else soon.
    fn edit(&self, context: &ITfContext, access: TF_CONTEXT_EDIT_CONTEXT_FLAGS, f: impl FnOnce(&Service_Impl, u32) -> Result<()> + 'static) -> Result<()> {
        let me: ComObject<Service> = self.to_object();
        let request: ITfEditSession = EditSession(Cell::new(Some(Box::new(move |ec| f(&me, ec))))).into();
        let client = self.client.get();
        unsafe {
            match context.RequestEditSession(client, &request, TF_ES_SYNC | access) {
                Ok(result) if result != TF_E_SYNCHRONOUS => result.ok(),
                // The closure has not run yet, so the same request can be queued.
                _ => context.RequestEditSession(client, &request, TF_ES_ASYNCDONTCARE | access)?.ok(),
            }
        }
    }

    fn wants(&self, context: &ITfContext, key: Key) -> bool {
        let takes = match self.session.borrow().as_ref() {
            Some(session) => session.takes(key),
            None => matches!(key, Key::Text(_) | Key::Digit(_)),
        };
        takes && (self.current().is_some() || !self.types_english() && self.may_type_in(context))
    }

    /// Returns whether the key was used. `plain` is what it types without a Bangla keyboard.
    fn press(&self, context: &ITfContext, key: Key, plain: &'static str) -> bool {
        let used = Rc::new(Cell::new(true));
        let (result, document) = (used.clone(), context.clone());
        let done = self.edit(context, TF_ES_READWRITE, move |me, ec| {
            result.set(me.press_locked(&document, ec, key, plain)?);
            Ok(())
        });
        if done.is_err() {
            self.finish();
            return false;
        }
        used.get()
    }

    fn press_locked(&self, context: &ITfContext, ec: u32, key: Key, plain: &'static str) -> Result<bool> {
        // Last line of defence: never add a letter to a word the caret has left.
        if let Some(word) = self.current() {
            let active = self.with_session(|s| s.is_active());
            if !active || word.context != *context || !caret_at_end(&word, ec).unwrap_or(true) {
                self.forget_letters();
                if word.context == *context {
                    self.end_word(ec);
                } else {
                    self.finish();
                }
            }
        } else {
            self.forget_letters();
        }
        if !self.with_session(|s| s.is_active()) {
            // `may_type_in` could not ask if the app was busy. The app no longer gets this key, so type it plainly.
            let kinds = kinds_of_text(context, ec);
            if !plain.is_empty() && is_password(&kinds) {
                let text: Vec<u16> = plain.encode_utf16().collect();
                let place = unsafe { context.cast::<ITfInsertAtSelection>()?.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)? };
                self.put_caret_after(context, ec, &place)?;
                return Ok(true);
            }
            self.read_choices();
            // Browsers mark their private windows. Nothing from there may be kept.
            let learning = self.choices.get().remember && !kinds.contains(&IS_PRIVATE);
            self.with_session(|s| s.set_learning(learning));
        }
        let effect = self.with_session(|s| s.press(key));
        self.save_learned();
        if effect == Effect::None {
            return Ok(false);
        }
        self.apply(context, ec, effect)?;
        Ok(true)
    }

    fn apply(&self, context: &ITfContext, ec: u32, effect: Effect) -> Result<()> {
        let result = match effect {
            Effect::None => Ok(()),
            Effect::Show(text) => self.show(context, ec, &text),
            Effect::Commit(None) => {
                self.end_word(ec);
                Ok(())
            }
            Effect::Commit(Some(text)) => {
                let shown = self.show(context, ec, &text);
                self.end_word(ec);
                shown
            }
            Effect::CommitThenShow(text) => {
                self.end_word(ec);
                self.show(context, ec, &text)
            }
            Effect::Erase => {
                let shown = self.show(context, ec, "");
                self.end_word(ec);
                shown
            }
        };
        if result.is_err() {
            self.forget_letters();
            self.end_word(ec);
        }
        self.update_list(ec);
        result
    }

    /// Puts `text` in the document as the current word.
    fn show(&self, context: &ITfContext, ec: u32, text: &str) -> Result<()> {
        let word = match self.current() {
            Some(word) => word,
            None => self.start_word(context, ec)?,
        };
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let range = word.composition.GetRange()?;
            if word.like_notepad {
                // Without this it draws new letters one by one: ক্‌ষ for ক্ষ.
                range.SetText(ec, 0, &[])?;
            }
            range.SetText(ec, 0, &text)?;
            if !text.is_empty() && self.underline.get() != 0 && !word.like_notepad {
                let property = context.GetProperty(&GUID_PROP_ATTRIBUTE)?;
                // Only the underline is lost if the app refuses this.
                let _ = property.SetValue(ec, &range, &VARIANT::from(self.underline.get() as i32));
            }
            self.put_caret_after(context, ec, &range)
        }
    }

    fn put_caret_after(&self, context: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
        unsafe {
            let caret = range.Clone()?;
            caret.Collapse(ec, TF_ANCHOR_END)?;
            select(context, ec, &caret)
        }
    }

    fn start_word(&self, context: &ITfContext, ec: u32) -> Result<Word> {
        unsafe {
            let insert: ITfInsertAtSelection = context.cast()?;
            let range = insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;
            let compositions: ITfContextComposition = context.cast()?;
            let sink: ITfCompositionSink = self.to_interface();
            let composition = compositions.StartComposition(ec, &range, &sink)?;

            let source: ITfSource = context.cast()?;
            let me: IUnknown = self.to_interface();
            let edit_sink = match source.AdviseSink(&ITfTextEditSink::IID, &me) {
                Ok(cookie) => cookie,
                Err(e) => {
                    let _ = composition.EndComposition(ec);
                    return Err(e);
                }
            };
            let layout_sink = source.AdviseSink(&ITfTextLayoutSink::IID, &me).ok();
            let id = self.words_started.get().wrapping_add(1);
            self.words_started.set(id);
            let like_notepad = is_like_notepads_box(context);
            let word = Word { id, context: context.clone(), composition, edit_sink, layout_sink, like_notepad };
            self.word.replace(Some(word.clone()));
            Ok(word)
        }
    }

    /// Makes the current word ordinary text. Never moves the caret: the user
    /// may already have put it somewhere else.
    fn end_word(&self, ec: u32) {
        let Some(word) = self.word.take() else { return };
        self.hide_list();
        clear_underline(&word, ec);
        unsafe {
            let _ = word.composition.EndComposition(ec);
        }
        stop_watching(&word);
    }

    /// Ends the word from outside an edit session.
    fn finish(&self) {
        self.forget_letters();
        self.hide_list();
        let Some(word) = self.current() else { return };
        let _ = self.edit(&word.context.clone(), TF_ES_READWRITE, move |me, ec| {
            if me.current().is_some_and(|now| now.id == word.id) {
                me.end_word(ec);
            }
            Ok(())
        });
    }

    fn pick(&self, index: usize) {
        let Some(word) = self.current() else { return };
        let _ = self.edit(&word.context.clone(), TF_ES_READWRITE, move |me, ec| {
            if me.current().is_some_and(|now| now.id == word.id) {
                let effect = me.with_session(|s| s.pick(index));
                me.save_learned();
                me.apply(&word.context, ec, effect)?;
            }
            Ok(())
        });
    }
}

fn stop_watching(word: &Word) {
    if let Ok(source) = word.context.cast::<ITfSource>() {
        unsafe {
            let _ = source.UnadviseSink(word.edit_sink);
            if let Some(cookie) = word.layout_sink {
                let _ = source.UnadviseSink(cookie);
            }
        }
    }
}

/// Notepad's text box, which Office also ships, draws an unfinished Bangla word
/// badly: an underlined one becomes empty boxes, and one that grows is not
/// joined up. `tests/drawing.rs` shows both.
fn is_like_notepads_box(context: &ITfContext) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    unsafe {
        let window = context.GetActiveView().and_then(|view| view.GetWnd()).unwrap_or_else(|_| GetFocus());
        class_of(window).starts_with("richeditd2d")
    }
}

pub(crate) fn class_of(window: HWND) -> String {
    let mut class = [0u16; 64];
    let len = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..len]).to_ascii_lowercase()
}

fn clear_underline(word: &Word, ec: u32) {
    unsafe {
        if let (Ok(range), Ok(property)) = (word.composition.GetRange(), word.context.GetProperty(&GUID_PROP_ATTRIBUTE)) {
            let _ = property.Clear(ec, &range);
        }
    }
}

fn selection(context: &ITfContext, ec: u32) -> Result<ITfRange> {
    let mut selection = [TF_SELECTION::default()];
    let mut count = 0;
    unsafe {
        context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut selection, &mut count)?;
        std::mem::ManuallyDrop::take(&mut selection[0].range).ok_or_else(|| E_FAIL.into())
    }
}

fn select(context: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let mut selection = TF_SELECTION {
        range: std::mem::ManuallyDrop::new(Some(range.clone())),
        style: TF_SELECTIONSTYLE { ase: TF_AE_NONE, fInterimChar: false.into() },
    };
    unsafe {
        let moved = context.SetSelection(ec, std::slice::from_ref(&selection));
        std::mem::ManuallyDrop::drop(&mut selection.range);
        moved
    }
}

fn caret_at_end(word: &Word, ec: u32) -> Result<bool> {
    let caret = selection(&word.context, ec)?;
    unsafe {
        let range = word.composition.GetRange()?;
        Ok(range.CompareEnd(ec, &caret, TF_ANCHOR_START)? == 0 && range.CompareEnd(ec, &caret, TF_ANCHOR_END)? == 0)
    }
}

// ---- Where not to type ----------------------------------------------------

impl Service_Impl {
    fn may_type_in(&self, context: &ITfContext) -> bool {
        unsafe {
            if context.GetStatus().is_ok_and(|s| s.dwDynamicFlags & TF_SD_READONLY != 0) {
                return false;
            }
            for flag in [GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_COMPARTMENT_EMPTYCONTEXT] {
                let value = context.cast::<ITfCompartmentMgr>().and_then(|m| m.GetCompartment(&flag)).and_then(|c| c.GetValue());
                if value.is_ok_and(|v| i32::try_from(&v).is_ok_and(|v| v != 0)) {
                    return false;
                }
            }
        }
        if focus_is_password_box() {
            return false;
        }
        let password = Rc::new(Cell::new(false));
        let (found, document) = (password.clone(), context.clone());
        let _ = self.edit(context, TF_ES_READ, move |_, ec| {
            found.set(is_password(&kinds_of_text(&document, ec)));
            Ok(())
        });
        !password.get()
    }
}

fn focus_is_password_box() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    unsafe {
        let focus = GetFocus();
        class_of(focus).contains("edit") && GetWindowLongW(focus, GWL_STYLE) & ES_PASSWORD != 0
    }
}

/// What the app says the text at the caret is for. Empty if it does not say.
fn kinds_of_text(context: &ITfContext, ec: u32) -> Vec<InputScope> {
    let ask = || unsafe {
        let value = context.GetAppProperty(&GUID_PROP_INPUTSCOPE)?.GetValue(ec, &selection(context, ec)?)?;
        let scope: ITfInputScope = IUnknown::try_from(&value)?.cast()?;
        let (mut scopes, mut count) = (std::ptr::null_mut(), 0);
        scope.GetInputScopes(&mut scopes, &mut count)?;
        if scopes.is_null() {
            return Ok(Vec::new());
        }
        let kinds = std::slice::from_raw_parts(scopes, count as usize).to_vec();
        CoTaskMemFree(Some(scopes as *const _));
        Ok(kinds)
    };
    let kinds: Result<Vec<InputScope>> = ask();
    kinds.unwrap_or_default()
}

fn is_password(kinds: &[InputScope]) -> bool {
    kinds.iter().any(|k| [IS_PASSWORD, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET].contains(k))
}

// ---- Bangla or English ----------------------------------------------------

/// In what Windows says about a key: it was down before.
const HELD_DOWN: isize = 1 << 30;

#[derive(Clone, Copy, PartialEq)]
enum Shortcut {
    Switch,
    Turn,
}

impl Service_Impl {
    fn types_english(&self) -> bool {
        let mode = self.mode.borrow().clone();
        mode.and_then(|m| unsafe { m.GetValue() }.ok()).is_some_and(|v| i32::try_from(&v).is_ok_and(|v| v != 0))
    }

    fn set_english(&self, english: bool) {
        let mode = self.mode.borrow().clone();
        if let Some(mode) = mode {
            unsafe { let _ = mode.SetValue(self.client.get(), &VARIANT::from(english as i32)); }
        }
    }

    /// The shortcut this key is, if the user wants it.
    fn shortcut(&self, vk: u16, m: Modifiers) -> Option<Shortcut> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_F12, VK_SPACE};
        if m.shift || m.alt || m.win {
            return None;
        }
        match VIRTUAL_KEY(vk) {
            VK_SPACE if m.ctrl => Choices::load(&self.key()).ctrl_space.then_some(Shortcut::Switch),
            VK_F12 if !m.ctrl => Choices::load(&self.key()).f12.then_some(Shortcut::Turn),
            _ => None,
        }
    }

    /// F12 is only ours while something is selected. Apps have uses of their own for it.
    fn takes_shortcut(&self, context: &ITfContext, shortcut: Shortcut) -> bool {
        self.may_type_in(context) && (shortcut == Shortcut::Switch || self.has_selection(context))
    }

    /// Switches between Bangla and English.
    fn switch(&self, context: &ITfContext) {
        self.finish();
        self.set_english(!self.types_english());
        self.say_mode(context);
    }

    fn has_selection(&self, context: &ITfContext) -> bool {
        if is_old(context) {
            return OldBox::in_focus().is_some_and(|b| b.has_selection());
        }
        let found = Rc::new(Cell::new(false));
        let (result, document) = (found.clone(), context.clone());
        let _ = self.edit(context, TF_ES_READ, move |_, ec| {
            result.set(!unsafe { selection(&document, ec)?.IsEmpty(ec)? }.as_bool());
            Ok(())
        });
        found.get()
    }

    /// Turns selected English letters into Bangla, and goes on in Bangla.
    fn turn(&self, context: &ITfContext) {
        self.finish();
        self.read_choices();
        if is_old(context) {
            let Some(old) = OldBox::in_focus() else { return };
            let bangla = old.selected(session::MOST_TO_CONVERT).and_then(|text| self.with_session(|s| s.convert(&text)));
            if let Some(bangla) = bangla {
                old.replace(&bangla);
                self.set_english(false);
                self.say_mode(context);
            }
            return;
        }
        let document = context.clone();
        let _ = self.edit(context, TF_ES_READWRITE, move |me, ec| {
            if me.turn_selection(&document, ec)? {
                me.set_english(false);
                me.say_mode_at(&document, ec);
            }
            Ok(())
        });
    }

    fn turn_selection(&self, context: &ITfContext, ec: u32) -> Result<bool> {
        let range = selection(context, ec)?;
        unsafe {
            if range.IsEmpty(ec)?.as_bool() || is_password(&kinds_of_text(context, ec)) {
                return Ok(false);
            }
            let read = |range: &ITfRange| -> Result<String> {
                let (mut text, mut length) = (vec![0u16; session::MOST_TO_CONVERT + 1], 0);
                range.GetText(ec, 0, &mut text, &mut length)?;
                Ok(String::from_utf16_lossy(&text[..length as usize]))
            };
            // The space or line end after the last word is often selected, too. It stays in the document.
            let text = read(&range)?;
            let words = text.trim_end();
            let Some(bangla) = self.with_session(|s| s.convert(words)) else { return Ok(false) };
            // From the start, because some boxes cannot move an end that is behind the last line.
            let mut moved = 0;
            range.Collapse(ec, TF_ANCHOR_START)?;
            range.ShiftEnd(ec, words.encode_utf16().count() as i32, &mut moved, std::ptr::null())?;
            if read(&range)? != words {
                return Ok(false); // it would replace something else
            }
            select(context, ec, &range)?;
            // Put in like a typed word, because apps can undo that.
            let shown = self.show(context, ec, &bangla);
            self.end_word(ec);
            shown?;
            Ok(true)
        }
    }

    fn say_mode(&self, context: &ITfContext) {
        let document = context.clone();
        let _ = self.edit(context, TF_ES_READ, move |me, ec| {
            me.say_mode_at(&document, ec);
            Ok(())
        });
    }

    /// The new language, next to the caret for a moment.
    fn say_mode_at(&self, context: &ITfContext, ec: u32) {
        let place = selection(context, ec).ok().and_then(|range| place_of(context, &range, ec));
        if let (Some(place), Some(list)) = (place, self.list_window()) {
            list.say(if self.types_english() { "English" } else { "বাংলা" }, place, Choices::load(&self.key()));
        }
    }
}

impl ITfCompartmentEventSink_Impl for Service_Impl {
    /// Another app, or this one, switched.
    fn OnChange(&self, _: *const GUID) -> Result<()> {
        guard(|| {
            let button = self.button.borrow().clone();
            if let Some(button) = button {
                button.refresh();
            }
        });
        Ok(())
    }
}

// ---- Suggestion list ------------------------------------------------------

impl Service_Impl {
    fn hide_list(&self) {
        let list = self.list.borrow().clone();
        if let Some(list) = list {
            list.hide();
        }
    }

    fn update_list(&self, ec: u32) {
        let (rows, page) = self.with_session(|s| (s.rows(), s.page()));
        let place = self.current().filter(|_| rows.len() > 1).and_then(|word| {
            let range = unsafe { word.composition.GetRange() }.ok()?;
            place_of(&word.context, &range, ec)
        });
        let Some(place) = place else { return self.hide_list() };
        if let Some(list) = self.list_window() {
            list.show(rows, page, place, self.choices.get());
        }
    }

    fn list_window(&self) -> Option<Rc<ListWindow>> {
        let existing = self.list.borrow().clone();
        existing.or_else(|| {
            let me: ComObject<Service> = self.to_object();
            let list = Rc::new(ListWindow::new(move |index| me.pick(index)).ok()?);
            self.list.replace(Some(list.clone()));
            Some(list)
        })
    }
}

/// Screen position of a word or the caret.
fn place_of(context: &ITfContext, range: &ITfRange, ec: u32) -> Option<RECT> {
    unsafe {
        let mut place = RECT::default();
        let mut clipped = BOOL::default();
        let asked: Result<()> = (|| {
            context.GetActiveView()?.GetTextExt(ec, range, &mut place, &mut clipped)
        })();
        if asked.is_ok() && place.bottom > place.top {
            return Some(place);
        }
        // Some apps cannot tell. Use the system caret if there is one.
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(windows::Win32::System::Threading::GetCurrentThreadId(), &mut info).ok()?;
        if info.hwndCaret.is_invalid() || info.rcCaret.bottom <= info.rcCaret.top {
            return None;
        }
        let r = info.rcCaret;
        let (mut top, mut bottom) = (POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom });
        let _ = ClientToScreen(info.hwndCaret, &mut top);
        let _ = ClientToScreen(info.hwndCaret, &mut bottom);
        Some(RECT { left: top.x, top: top.y, right: bottom.x, bottom: bottom.y })
    }
}

// ---- Calls from Windows ---------------------------------------------------

impl ITfTextInputProcessor_Impl for Service_Impl {
    fn Activate(&self, manager: Ref<'_, ITfThreadMgr>, client: u32) -> Result<()> {
        self.ActivateEx(manager, client, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard(|| {
            self.finish();
            let Some(manager) = self.manager.take() else { return };
            unsafe {
                if let Ok(keys) = manager.cast::<ITfKeystrokeMgr>() {
                    let _ = keys.UnadviseKeyEventSink(self.client.get());
                }
                if let Ok(source) = manager.cast::<ITfSource>() {
                    for cookie in self.sinks.take() {
                        let _ = source.UnadviseSink(cookie);
                    }
                }
            }
            unsafe {
                if let Some(button) = self.button.take() {
                    if let Ok(bar) = manager.cast::<ITfLangBarItemMgr>() {
                        let _ = bar.RemoveItem(&button.to_interface::<ITfLangBarItemButton>());
                    }
                    button.close();
                }
                if let (Some(mode), Some(cookie)) = (self.mode.take(), self.mode_sink.take()) {
                    let _ = mode.cast::<ITfSource>().and_then(|s| s.UnadviseSink(cookie));
                }
            }
            // The list holds a reference to us; dropping it breaks the cycle.
            drop(self.list.take());
            drop(self.session.take());
            self.own_words.take();
            self.picks.take();
        });
        Ok(())
    }
}

impl Service_Impl {
    /// Without this only the switch between Bangla and English is lost.
    fn watch_mode(&self, manager: &ITfThreadMgr) {
        let mut name = GUID_ENGLISH;
        if self.keys_sent_directly {
            name = GUID::from_u128(name.to_u128() ^ settings::test_id() as u128); // never the user's own switch
        }
        let me: IUnknown = self.to_interface();
        unsafe {
            let Ok(mode) = manager.GetGlobalCompartment().and_then(|all| all.GetCompartment(&name)) else { return };
            self.mode_sink.set(mode.cast::<ITfSource>().and_then(|s| s.AdviseSink(&ITfCompartmentEventSink::IID, &me)).ok());
            self.mode.replace(Some(mode));
            let (asked, switched): (ComObject<Service>, ComObject<Service>) = (self.to_object(), self.to_object());
            let button = ComObject::new(ModeButton::new(move || asked.types_english(), move || {
                switched.finish();
                switched.set_english(!switched.types_english());
            }));
            if manager.cast::<ITfLangBarItemMgr>().and_then(|bar| bar.AddItem(&button.to_interface::<ITfLangBarItemButton>())).is_ok() {
                self.button.replace(Some(button));
            } else {
                button.close();
            }
        }
    }
}

impl ITfTextInputProcessorEx_Impl for Service_Impl {
    fn ActivateEx(&self, manager: Ref<'_, ITfThreadMgr>, client: u32, _flags: u32) -> Result<()> {
        let started = guard(|| unsafe {
            let manager = manager.ok()?;
            self.manager.replace(Some(manager.clone()));
            self.client.set(client);
            // Fails in the few apps without COM; there only the underline is lost.
            let categories: Result<ITfCategoryMgr> = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER);
            if let Ok(id) = categories.and_then(|c| c.RegisterGUID(&GUID_TYPING)) {
                self.underline.set(id);
            }
            let source: ITfSource = manager.cast()?;
            let me: IUnknown = self.to_interface();
            for sink in [ITfThreadMgrEventSink::IID, ITfThreadFocusSink::IID] {
                let cookie = source.AdviseSink(&sink, &me)?;
                self.sinks.borrow_mut().push(cookie);
            }
            self.watch_mode(&manager);
            if self.keys_sent_directly {
                return Ok(());
            }
            let keys: ITfKeyEventSink = self.to_interface();
            manager.cast::<ITfKeystrokeMgr>()?.AdviseKeyEventSink(client, &keys, true)
        })
        .unwrap_or_else(|| Err(E_FAIL.into()));
        if started.is_err() {
            let _ = self.Deactivate();
        }
        started
    }
}

impl ITfKeyEventSink_Impl for Service_Impl {
    fn OnSetFocus(&self, foreground: BOOL) -> Result<()> {
        if !foreground.as_bool() {
            guard(|| self.finish());
        }
        Ok(())
    }

    fn OnTestKeyDown(&self, context: Ref<'_, ITfContext>, key: WPARAM, about: LPARAM) -> Result<BOOL> {
        let used = guard(|| {
            let Some(context) = context.as_ref() else { return false };
            let (vk, modifiers) = (key.0 as u16, Modifiers::now());
            let held = about.0 & HELD_DOWN != 0;
            if let Some(shortcut) = self.shortcut(vk, modifiers) {
                if !held {
                    self.took_f12.set(false); // a new press
                }
                if self.takes_shortcut(context, shortcut) || shortcut == Shortcut::Turn && held && self.took_f12.get() {
                    return true;
                }
            }
            let key = keys::read(vk, modifiers);
            let wants = self.wants(context, key);
            if !wants && key != Key::Ignore {
                // The app gets this key, after the word is safely finished.
                self.finish();
            }
            wants
        });
        Ok(used.unwrap_or(false).into())
    }

    fn OnKeyDown(&self, context: Ref<'_, ITfContext>, key: WPARAM, about: LPARAM) -> Result<BOOL> {
        let used = guard(|| {
            let Some(context) = context.as_ref() else { return false };
            let (vk, modifiers) = (key.0 as u16, Modifiers::now());
            let held = about.0 & HELD_DOWN != 0;
            if let Some(shortcut) = self.shortcut(vk, modifiers) {
                // Holding the key down is one press.
                if held && (shortcut == Shortcut::Switch || self.took_f12.get()) {
                    return shortcut == Shortcut::Turn || self.may_type_in(context);
                }
                let ours = self.takes_shortcut(context, shortcut);
                match shortcut {
                    Shortcut::Switch if ours => self.switch(context),
                    Shortcut::Turn => {
                        self.took_f12.set(ours);
                        if ours {
                            self.turn(context);
                        }
                    }
                    _ => {}
                }
                if ours {
                    return true;
                }
            }
            let key = keys::read(vk, modifiers);
            if self.wants(context, key) {
                return self.press(context, key, keys::plain(vk, modifiers));
            }
            if key != Key::Ignore {
                self.finish();
            }
            false
        });
        Ok(used.unwrap_or(false).into())
    }

    fn OnTestKeyUp(&self, _: Ref<'_, ITfContext>, _: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnKeyUp(&self, _: Ref<'_, ITfContext>, _: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnPreservedKey(&self, _: Ref<'_, ITfContext>, _: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfTextEditSink_Impl for Service_Impl {
    /// Runs after every change of text or selection, ours included. This is
    /// where a mouse click inside the same window is noticed.
    fn OnEndEdit(&self, context: Ref<'_, ITfContext>, ec: u32, _: Ref<'_, ITfEditRecord>) -> Result<()> {
        guard(|| {
            let (Some(context), Some(word)) = (context.as_ref(), self.current()) else { return };
            if word.context == *context && !caret_at_end(&word, ec).unwrap_or(true) {
                self.finish();
            }
        });
        Ok(())
    }
}

impl ITfCompositionSink_Impl for Service_Impl {
    /// The app ended the word itself.
    fn OnCompositionTerminated(&self, ec: u32, composition: Ref<'_, ITfComposition>) -> Result<()> {
        guard(|| {
            let Some(word) = self.current() else { return };
            if composition.as_ref().is_some_and(|c| *c == word.composition) {
                self.word.take();
                self.forget_letters();
                self.hide_list();
                clear_underline(&word, ec);
                stop_watching(&word);
            }
        });
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for Service_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<'_, ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _: Ref<'_, ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(&self, now: Ref<'_, ITfDocumentMgr>, _: Ref<'_, ITfDocumentMgr>) -> Result<()> {
        guard(|| {
            let Some(word) = self.current() else { return };
            let own = unsafe { word.context.GetDocumentMgr() }.ok();
            if own.is_none() || own.as_ref() != now.as_ref() {
                self.finish();
            }
        });
        Ok(())
    }

    fn OnPushContext(&self, _: Ref<'_, ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, context: Ref<'_, ITfContext>) -> Result<()> {
        guard(|| {
            if self.current().is_some_and(|word| context.as_ref() == Some(&word.context)) {
                self.finish();
            }
        });
        Ok(())
    }
}

impl ITfThreadFocusSink_Impl for Service_Impl {
    fn OnSetThreadFocus(&self) -> Result<()> {
        Ok(())
    }

    fn OnKillThreadFocus(&self) -> Result<()> {
        guard(|| self.finish());
        Ok(())
    }
}

impl ITfTextLayoutSink_Impl for Service_Impl {
    /// The window scrolled or moved, or the app has now placed the word.
    fn OnLayoutChange(&self, context: Ref<'_, ITfContext>, _: TfLayoutCode, _: Ref<'_, ITfContextView>) -> Result<()> {
        guard(|| {
            let (Some(context), Some(word)) = (context.as_ref(), self.current()) else { return };
            if word.context == *context {
                let _ = self.edit(context, TF_ES_READ, |me, ec| {
                    me.update_list(ec);
                    Ok(())
                });
            }
        });
        Ok(())
    }
}

// ---- The underline --------------------------------------------------------

impl ITfDisplayAttributeProvider_Impl for Service_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(Underlines::default().into())
    }

    fn GetDisplayAttributeInfo(&self, id: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        match unsafe { id.as_ref() } {
            Some(&GUID_TYPING) => Ok(Underline.into()),
            _ => Err(E_INVALIDARG.into()),
        }
    }
}

#[implement(ITfDisplayAttributeInfo)]
struct Underline;

impl ITfDisplayAttributeInfo_Impl for Underline_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID_TYPING)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("Bangla word being typed"))
    }

    fn GetAttributeInfo(&self, out: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        let style = TF_DISPLAYATTRIBUTE { lsStyle: TF_LS_SOLID, bAttr: TF_ATTR_INPUT, ..Default::default() };
        unsafe { out.as_mut().map(|out| *out = style).ok_or_else(|| E_POINTER.into()) }
    }

    fn SetAttributeInfo(&self, _: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

/// A list of one.
#[implement(IEnumTfDisplayAttributeInfo)]
#[derive(Default)]
struct Underlines {
    done: Cell<bool>,
}

impl IEnumTfDisplayAttributeInfo_Impl for Underlines_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(Underlines { done: Cell::new(self.done.get()) }.into())
    }

    fn Next(&self, count: u32, out: *mut Option<ITfDisplayAttributeInfo>, fetched: *mut u32) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        let give = count > 0 && !self.done.replace(self.done.get() || count > 0);
        unsafe {
            if give {
                out.write(Some(Underline.into()));
            }
            if let Some(fetched) = fetched.as_mut() {
                *fetched = give as u32;
            }
        }
        // S_FALSE means "fewer than asked".
        if give && count == 1 { Ok(()) } else { Err(windows::core::Error::from_hresult(S_FALSE)) }
    }

    fn Reset(&self) -> Result<()> {
        self.done.set(false);
        Ok(())
    }

    fn Skip(&self, count: u32) -> Result<()> {
        self.done.set(self.done.get() || count > 0);
        Ok(())
    }
}
