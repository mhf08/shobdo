//! The Shobdo window: settings, the user's own words, the guide, and a welcome.
//!
//! Every control is a real Windows control, so the keyboard and screen readers work as usual; only
//! the drawing is ours. A choice is saved at once: there is no OK button.
//! Pictures of every page: `docs/images`.

use std::cell::{Cell, RefCell};

use std::result::Result::Ok; // GDI+ has an "Ok" too

use windows::core::{w, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput, Status};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::RichEdit::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::Ime::{ImmAssociateContextEx, HIMC};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

use settings::words::{self, OwnWord};
use settings::{picks, Choices, Colors, SwitchKey, Theme};

#[path = "draw.rs"]
mod draw;
#[path = "guide.rs"]
mod guide;
#[path = "system.rs"]
mod system;

use draw::{fill, outline, round, shadow, width, wrap, wrapped_height, write, Font, Fonts};
use guide::{Card, Look};

pub const CLASS: PCWSTR = w!("ShobdoSettings");
const TITLE: PCWSTR = w!("Shobdo");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

// Sizes in pixels at 96 dpi.
const WIDTH: i32 = 740;
const HEIGHT: i32 = 610;
const RAIL: i32 = 24;
/// Cards, and what is inside them.
const CARD_X: i32 = 172;
const CARD_WIDTH: i32 = 548;
const X: i32 = 192;
const RIGHT: i32 = 700;
const GUIDE_TOP: i32 = 86;
const ITEM: i32 = 44;
const TILES: i32 = 11;

#[derive(Clone, Copy)]
struct Area(i32, i32, i32, i32); // x, y, width, height

impl Area {
    const fn grow(self, by: i32) -> Area {
        Area(self.0 - by, self.1 - by, self.2 + 2 * by, self.3 + 2 * by)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Settings,
    Words,
    Guide,
    About,
    Welcome,
}

pub const TRY_BOX: i32 = 100;
pub const BEST_GUESS: i32 = 101;
pub const EXACT_SPELLING: i32 = 102;
pub const NUMBER_KEYS: i32 = 103;
pub const COMPACT: i32 = 104;
pub const LARGE: i32 = 105;
pub const THEME_WINDOWS: i32 = 106;
pub const THEME_LIGHT: i32 = 107;
pub const THEME_DARK: i32 = 108;
pub const KEY_F12: i32 = 109;
pub const KEY_CTRL_SPACE: i32 = 110;
pub const KEY_OFF: i32 = 111;
pub const REMEMBER: i32 = 127;
const FORGET: i32 = 128;
pub const BANGLA_BOX: i32 = 120;
pub const TYPED_BOX: i32 = 121;
pub const ADD: i32 = 122;
pub const WORD_LIST: i32 = 123;
pub const UNDO: i32 = 124;
pub const LOAD: i32 = 125;
pub const SAVE: i32 = 126;
pub const FIRST_TAB: i32 = 140;
const READER: i32 = 150;
const LICENCES: i32 = 151;
const FEEDBACK: i32 = 154;
pub const START: i32 = 152;
const ADD_KEYBOARD: i32 = 153;
/// One for each `Page` before `Welcome`, in the same order.
pub const FIRST_NAV: i32 = 160;
const LAST_NAV: i32 = 163;

const AVRO_TIMER: usize = 1;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Pages and guide tabs. `true` for the first of a group.
    Nav(bool),
    Tab(bool),
    /// One of several. The first of each group is marked `true`.
    Option(bool),
    Switch,
    /// `true`: the main button of the page.
    Button(bool),
    Link,
    /// Painted text that screen readers can also read, and that names the box after it.
    Label,
    BanglaBox,
    LetterBox,
    List,
    Reader,
}

struct Control {
    id: i32,
    page: Option<Page>,
    kind: Kind,
    /// What screen readers say.
    name: PCWSTR,
    shown: &'static str,
    area: Area,
}

const fn control(id: i32, page: Page, kind: Kind, name: PCWSTR, shown: &'static str, area: Area) -> Control {
    Control { id, page: Some(page), kind, name, shown, area }
}

const fn nav(id: i32, name: PCWSTR, shown: &'static str) -> Control {
    let row = id - FIRST_NAV;
    Control { id, page: None, kind: Kind::Nav(row == 0), name, shown, area: Area(RAIL - 8, 66 + 42 * row, 140, 40) }
}

const fn tab(id: i32, name: PCWSTR, shown: &'static str, x: i32, width: i32) -> Control {
    control(id, Page::Guide, Kind::Tab(id == FIRST_TAB), name, shown, Area(x, 44, width, 34))
}

const TRY: Area = Area(X + 14, 74, 255, 30);
const BANGLA: Area = Area(X + 14, 92, 268, 30);
const TYPED: Area = Area(498 + 14, 95, 102, 24);

use Page::*;
/// In the order of the Tab key.
const CONTROLS: [Control; 46] = [
    nav(FIRST_NAV, w!("Settings"), "Settings"),
    nav(FIRST_NAV + 1, w!("My words"), "My words"),
    nav(FIRST_NAV + 2, w!("Guide"), "Guide"),
    nav(LAST_NAV, w!("About"), "About"),
    Control { id: ADD_KEYBOARD, page: None, kind: Kind::Link, name: w!("Add Shobdo to your keyboard list"), shown: "Add it", area: Area(RAIL, 570, 60, 22) },
    control(0, Settings, Kind::Label, w!("Try it here. The list beside it follows your choices."), "", Area(X + 4, 122, 270, 40)),
    control(TRY_BOX, Settings, Kind::BanglaBox, w!(""), "", TRY),
    control(BEST_GUESS, Settings, Kind::Option(true), w!("Space puts in the best guess"), "Best guess", Area(485, 284, 96, 30)),
    control(EXACT_SPELLING, Settings, Kind::Option(false), w!("Space puts in the exact spelling"), "Exact spelling", Area(581, 284, 116, 30)),
    control(NUMBER_KEYS, Settings, Kind::Switch, w!("Keys 1 to 5 choose a suggestion"), "", Area(RIGHT - 48, 330, 48, 30)),
    control(KEY_F12, Settings, Kind::Option(true), w!("F12 switches between Bangla and English"), "F12", Area(485, 376, 54, 30)),
    control(KEY_CTRL_SPACE, Settings, Kind::Option(false), w!("Control and Space switch between Bangla and English"), "Ctrl + Space", Area(539, 376, 102, 30)),
    control(KEY_OFF, Settings, Kind::Option(false), w!("No key switches between Bangla and English"), "None", Area(641, 376, 56, 30)),
    control(COMPACT, Settings, Kind::Option(true), w!("Compact list"), "Compact", Area(543, 486, 88, 30)),
    control(LARGE, Settings, Kind::Option(false), w!("Large list"), "Large", Area(631, 486, 66, 30)),
    control(THEME_WINDOWS, Settings, Kind::Option(true), w!("Colours same as Windows"), "Same as Windows", Area(431, 532, 142, 30)),
    control(THEME_LIGHT, Settings, Kind::Option(false), w!("Light colours"), "Light", Area(573, 532, 62, 30)),
    control(THEME_DARK, Settings, Kind::Option(false), w!("Dark colours"), "Dark", Area(635, 532, 62, 30)),
    control(0, Words, Kind::Label, w!("Bangla word or phrase"), "", Area(X, 60, 290, 20)),
    control(BANGLA_BOX, Words, Kind::BanglaBox, w!(""), "", BANGLA),
    control(0, Words, Kind::Label, w!("You type"), "", Area(498, 60, 130, 20)),
    control(TYPED_BOX, Words, Kind::LetterBox, w!(""), "", TYPED),
    control(ADD, Words, Kind::Button(true), w!("Add"), "Add", Area(638, 89, 62, 36)),
    control(0, Words, Kind::Label, w!("My words. Enter changes a word, Delete removes it."), "", Area(0, 0, 0, 0)),
    control(WORD_LIST, Words, Kind::List, w!(""), "", Area(CARD_X + 8, 200, CARD_WIDTH - 16, 292)),
    control(UNDO, Words, Kind::Link, w!("Undo"), "Undo", Area(410, 510, 60, 32)),
    control(LOAD, Words, Kind::Button(false), w!("Load from file"), "Load from file", Area(480, 508, 124, 36)),
    control(SAVE, Words, Kind::Button(false), w!("Save to file"), "Save to file", Area(612, 508, 108, 36)),
    control(REMEMBER, Words, Kind::Switch, w!("Remember the suggestions I pick"), "", Area(RIGHT - 48, 561, 48, 30)),
    control(FORGET, Words, Kind::Link, w!("Forget all picks"), "Forget all", Area(560, 561, 80, 30)),
    tab(FIRST_TAB, w!("Start"), "Start", 168, 50),
    tab(FIRST_TAB + 1, w!("Keys"), "Keys", 226, 46),
    tab(FIRST_TAB + 2, w!("Words"), "Words", 280, 56),
    tab(FIRST_TAB + 3, w!("Letters"), "Letters", 344, 60),
    tab(FIRST_TAB + 4, w!("Signs"), "Signs", 412, 52),
    tab(FIRST_TAB + 5, w!("Help"), "Help", 472, 48),
    control(READER, Guide, Kind::Reader, w!(""), "", Area(CARD_X - 10, GUIDE_TOP - 4, CARD_WIDTH + 20, HEIGHT - GUIDE_TOP + 4)),
    control(0, About, Kind::Reader, w!("Shobdo works without the internet. It sends nothing. Your own words, the suggestions you pick and your settings stay on this PC. Thanks to Avro Keyboard and to riti from OpenBangla."), "", Area(CARD_X - 10, 50, CARD_WIDTH + 20, 310)),
    control(LICENCES, About, Kind::Link, w!("Licences"), "Licences", Area(X - 4, 380, 66, 26)),
    control(FEEDBACK, About, Kind::Link, w!("Send feedback. Opens a web page in your browser."), "Send feedback", Area(X - 4, 454, 110, 26)),
    control(0, Welcome, Kind::Reader, w!("1. Close Avro. Both keyboards would react to every key. 2. Press Win and Space until you see Shobdo. 3. Type shundor, then press Space."), "", Area(CARD_X - 10, 44, CARD_WIDTH + 20, 162)),
    control(0, Welcome, Kind::Label, w!("Tab moves down the list. Number 5 keeps the English."), "", Area(X + 46, 252, 400, 20)),
    control(TRY_BOX + 1000, Welcome, Kind::BanglaBox, w!(""), "", Area(X + 46 + 14, 294, 250, 30)),
    control(START, Welcome, Kind::Button(true), w!("Start writing"), "Start writing", Area(604, 554, 116, 36)),
    control(0, Settings, Kind::Label, w!("Turn off to type digits right after a word"), "", Area(X, 347, 300, 20)),
    control(0, Settings, Kind::Label, w!("Also turns selected English letters into Bangla"), "", Area(X, 393, 290, 20)),
];
pub const WELCOME_BOX: i32 = TRY_BOX + 1000;

struct Window {
    key: String,
    page: Cell<Page>,
    tab: Cell<usize>,
    choices: Cell<Choices>,
    colors: Cell<Colors>,
    dpi: Cell<i32>,
    fonts: RefCell<Fonts>,
    logo: Cell<HICON>,
    large_logo: Cell<HICON>,
    listed: Cell<bool>,
    avro: Cell<bool>,
    /// How many picked suggestions are remembered.
    picked: Cell<usize>,
    words: RefCell<Vec<OwnWord>>,
    /// The word being changed.
    changing: Cell<Option<usize>>,
    removed: RefCell<Option<(usize, OwnWord)>>,
    /// Under the boxes of My words. `true` if something is wrong.
    hint: RefCell<(String, bool)>,
    /// At the bottom of My words, in place of the number of words.
    news: RefCell<Option<String>>,
}

/// Shows the window until the user closes it. A second start brings the first one to the front.
pub fn run(key: &str) -> Result<()> {
    unsafe {
        if let Ok(open) = FindWindowW(CLASS, None) {
            let _ = ShowWindow(open, SW_RESTORE);
            let _ = SetForegroundWindow(open);
            return Ok(());
        }
        let page = if settings::welcomed(key) { Settings } else { Welcome };
        let window = open(key, page)?;
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetFocus(Some(GetDlgItem(Some(window), if page == Welcome { WELCOME_BOX } else { TRY_BOX })?));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }
}

/// Makes the window without showing it.
pub fn open(key: &str, page: Page) -> Result<HWND> {
    unsafe {
        let mut token = 0;
        let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != Status(0) {
            return Err(E_FAIL.into());
        }
        LoadLibraryW(w!("Msftedit.dll"))?;
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            hIcon: icon(GetSystemMetrics(SM_CXICON)),
            hIconSm: icon(GetSystemMetrics(SM_CXSMICON)),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
        let choices = Choices::load(key);
        let me = Box::new(Window {
            key: key.to_owned(),
            page: Cell::new(page),
            tab: Cell::new(0),
            choices: Cell::new(choices),
            colors: Cell::new(Colors::of(choices.theme)),
            dpi: Cell::new(96),
            fonts: RefCell::default(),
            logo: Cell::default(),
            large_logo: Cell::default(),
            listed: Cell::new(system::in_keyboard_list()),
            avro: Cell::new(system::avro_is_running()),
            picked: Cell::new(0),
            words: RefCell::new(words::parse(&words::read(key))),
            changing: Cell::new(None),
            removed: RefCell::default(),
            hint: RefCell::default(),
            news: RefCell::default(),
        });
        let hwnd = CreateWindowExW(WS_EX_CONTROLPARENT, CLASS, TITLE, STYLE, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, None, None, Some(module), None)?;
        me.dpi.set(GetDpiForWindow(hwnd) as i32);
        me.add_controls(hwnd, module)?;
        let me = Box::into_raw(me);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, me as isize);
        let me = &*me;
        me.show_choices(hwnd);
        me.fill_list(hwnd, None);
        me.say(hwnd, None);
        me.lay_out(hwnd);
        me.go_to(hwnd, page);

        // In the middle of the screen it opens on.
        let mut size = me.outer_size();
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
        let work = info.rcWork;
        OffsetRect(&mut size, -size.left, -size.top).ok()?;
        let (x, y) = ((work.left + work.right - size.right) / 2, (work.top + work.bottom - size.bottom) / 2);
        SetWindowPos(hwnd, None, x, y.max(work.top), size.right, size.bottom, SWP_NOZORDER | SWP_NOACTIVATE)?;
        Ok(hwnd)
    }
}

unsafe fn icon(size: i32) -> HICON {
    let module = GetModuleHandleW(None).unwrap_or_default();
    LoadIconWithScaleDown(Some(module.into()), PCWSTR(1 as *const u16), size, size).unwrap_or_default()
}

unsafe fn text_of(window: HWND) -> String {
    let mut text = vec![0u16; GetWindowTextLengthW(window) as usize + 1];
    let len = GetWindowTextW(window, &mut text) as usize;
    String::from_utf16_lossy(&text[..len])
}

unsafe fn is_checked(button: HWND) -> bool {
    SendMessageW(button, BM_GETCHECK, None, None).0 == BST_CHECKED.0 as isize
}

fn find(id: i32) -> Option<&'static Control> {
    CONTROLS.iter().find(|c| c.id == id && id != 0)
}

/// Controls without a number of their own get one from their place in the list.
fn number(index: usize) -> i32 {
    if CONTROLS[index].id == 0 { 500 + index as i32 } else { CONTROLS[index].id }
}

impl Window {
    fn px(&self, at_96_dpi: i32) -> i32 {
        at_96_dpi * self.dpi.get() / 96
    }

    fn rect(&self, a: Area) -> RECT {
        RECT { left: self.px(a.0), top: self.px(a.1), right: self.px(a.0 + a.2), bottom: self.px(a.1 + a.3) }
    }

    fn outer_size(&self) -> RECT {
        let mut size = self.rect(Area(0, 0, WIDTH, HEIGHT));
        unsafe { let _ = AdjustWindowRectExForDpi(&mut size, STYLE, false, WS_EX_CONTROLPARENT, self.dpi.get() as u32); }
        size
    }

    fn font(&self, font: Font) -> HFONT {
        self.fonts.borrow().get(font)
    }

    /// Green for things drawn on a card. High contrast has its own colour for that.
    fn accent(&self) -> COLORREF {
        let c = self.colors.get();
        if self.high_contrast() { c.word } else { c.line }
    }

    fn high_contrast(&self) -> bool {
        let c = self.colors.get();
        c.line == c.chosen_word
    }

    // ---- Controls ----------------------------------------------------------

    unsafe fn add_controls(&self, hwnd: HWND, module: HINSTANCE) -> Result<()> {
        const BUTTON: PCWSTR = w!("BUTTON");
        const STATIC: PCWSTR = w!("STATIC");
        for (i, c) in CONTROLS.iter().enumerate() {
            let one = WS_GROUP.0 | WS_TABSTOP.0;
            let (class, style) = match c.kind {
                Kind::Nav(true) | Kind::Tab(true) | Kind::Option(true) => (BUTTON, one | BS_AUTORADIOBUTTON as u32),
                Kind::Nav(false) | Kind::Tab(false) | Kind::Option(false) => (BUTTON, BS_AUTORADIOBUTTON as u32),
                Kind::Switch => (BUTTON, one | BS_AUTOCHECKBOX as u32),
                Kind::Button(_) | Kind::Link => (BUTTON, one | BS_PUSHBUTTON as u32),
                Kind::Label => (STATIC, WS_GROUP.0 | SS_NOPREFIX.0),
                Kind::Reader => (STATIC, WS_GROUP.0 | SS_OWNERDRAW.0),
                Kind::BanglaBox => (MSFTEDIT_CLASS, one | ES_AUTOHSCROLL as u32),
                Kind::LetterBox => (w!("EDIT"), one | ES_AUTOHSCROLL as u32),
                Kind::List => (w!("LISTBOX"), one | WS_VSCROLL.0 | (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32),
            };
            let child = CreateWindowExW(Default::default(), class, c.name, WS_CHILD | WINDOW_STYLE(style), 0, 0, 0, 0, Some(hwnd), Some(HMENU(number(i) as isize as *mut _)), Some(module), None)?;
            match c.kind {
                Kind::BanglaBox => {
                    SendMessageW(child, EM_SETEDITSTYLE, Some(WPARAM(SES_USECTF as usize)), Some(LPARAM(SES_USECTF as isize)));
                    SendMessageW(child, EM_SETLIMITTEXT, Some(WPARAM(200)), None);
                }
                Kind::LetterBox => {
                    // These are the keys to press, so no keyboard may turn them into Bangla.
                    let _ = ImmAssociateContextEx(child, HIMC::default(), 0);
                    SendMessageW(child, EM_SETLIMITTEXT, Some(WPARAM(30)), None);
                }
                Kind::List => { let _ = SetWindowSubclass(child, Some(list_proc), 0, 0); }
                Kind::Label | Kind::Reader => {}
                _ => { let _ = SetWindowSubclass(child, Some(button_proc), 0, 0); }
            }
        }
        Ok(())
    }

    fn is_shown(&self, c: &Control) -> bool {
        (c.page.is_none() || c.page == Some(self.page.get()))
            && match c.id {
                ADD_KEYBOARD => !self.listed.get(),
                UNDO => self.removed.borrow().is_some(),
                FORGET => self.picked.get() > 0,
                WORD_LIST => !self.words.borrow().is_empty(),
                _ => true,
            }
    }

    unsafe fn show_controls(&self, hwnd: HWND) {
        for (i, c) in CONTROLS.iter().enumerate() {
            if let Ok(child) = GetDlgItem(Some(hwnd), number(i)) {
                let _ = ShowWindow(child, if self.is_shown(c) { SW_SHOWNA } else { SW_HIDE });
            }
        }
        let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
    }

    unsafe fn go_to(&self, hwnd: HWND, page: Page) {
        self.page.set(page);
        self.changing.set(None);
        self.removed.replace(None);
        self.news.replace(None);
        self.picked.set(picks::load(&self.key).into_iter().map(|(typed, _)| typed).collect::<std::collections::HashSet<_>>().len());
        for id in FIRST_NAV..=LAST_NAV {
            let on = id - FIRST_NAV == page as i32;
            let _ = CheckDlgButton(hwnd, id, if on { BST_CHECKED } else { BST_UNCHECKED });
        }
        if page == Welcome {
            SetTimer(Some(hwnd), AVRO_TIMER, 1000, None);
        } else {
            let _ = KillTimer(Some(hwnd), AVRO_TIMER);
        }
        self.say(hwnd, None);
        self.open_tab(hwnd, self.tab.get());
        self.show_controls(hwnd);
    }

    unsafe fn open_tab(&self, hwnd: HWND, tab: usize) {
        self.tab.set(tab);
        let _ = CheckRadioButton(hwnd, FIRST_TAB, FIRST_TAB + guide::TABS.len() as i32 - 1, FIRST_TAB + tab as i32);
        if let Ok(reader) = GetDlgItem(Some(hwnd), READER) {
            let _ = SetWindowTextW(reader, &HSTRING::from(guide::read_aloud(guide::TABS[tab].1)));
            let _ = InvalidateRect(Some(reader), None, false);
        }
    }

    /// Colours, also after the user or Windows changes them.
    unsafe fn dress(&self, hwnd: HWND) {
        let colors = Colors::of(self.choices.get().theme);
        self.colors.set(colors);
        let set = |what, value: u32| {
            let _ = DwmSetWindowAttribute(hwnd, what, &value as *const u32 as *const _, 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, colors.is_dark() as u32);
        set(DWMWA_CAPTION_COLOR, if self.high_contrast() { DWMWA_COLOR_DEFAULT } else { colors.page.0 });
        for id in [TRY_BOX, WELCOME_BOX, BANGLA_BOX] {
            self.dress_box(hwnd, id);
        }
        if let Ok(list) = GetDlgItem(Some(hwnd), WORD_LIST) {
            let _ = SetWindowTheme(list, if colors.is_dark() { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
        }
        let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
    }

    /// The box being typed in is as light as its card. Others are a little darker.
    unsafe fn dress_box(&self, hwnd: HWND, id: i32) {
        let c = self.colors.get();
        let Ok(edit) = GetDlgItem(Some(hwnd), id) else { return };
        let back = if GetFocus() == edit { c.back } else { c.page };
        SendMessageW(edit, EM_SETBKGNDCOLOR, Some(WPARAM(0)), Some(LPARAM(back.0 as isize)));
        let mut format = CHARFORMATW { cbSize: size_of::<CHARFORMATW>() as u32, dwMask: CFM_COLOR, crTextColor: c.word, ..Default::default() };
        SendMessageW(edit, EM_SETCHARFORMAT, Some(WPARAM(SCF_ALL as usize)), Some(LPARAM(&mut format as *mut _ as isize)));
    }

    /// Sizes and places, also after a move to a screen with another scale.
    unsafe fn lay_out(&self, hwnd: HWND) {
        self.fonts.replace(Fonts::new(self.dpi.get()));
        let _ = DestroyIcon(self.logo.replace(icon(self.px(38))));
        let _ = DestroyIcon(self.large_logo.replace(icon(self.px(92))));
        for (i, c) in CONTROLS.iter().enumerate() {
            let Ok(child) = GetDlgItem(Some(hwnd), number(i)) else { continue };
            let r = self.rect(c.area);
            let _ = SetWindowPos(child, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            let font = match c.kind {
                Kind::BanglaBox => Font::Bangla,
                Kind::LetterBox => Font::Nav,
                _ => Font::Small,
            };
            SendMessageW(child, WM_SETFONT, Some(WPARAM(self.font(font).0 as usize)), Some(LPARAM(1)));
            if c.kind == Kind::List {
                SendMessageW(child, LB_SETITEMHEIGHT, None, Some(LPARAM(self.px(ITEM) as isize)));
            }
        }
        self.dress(hwnd);
    }

    // ---- Settings ----------------------------------------------------------

    unsafe fn show_choices(&self, hwnd: HWND) {
        let c = self.choices.get();
        let on = [
            if c.exact_first { EXACT_SPELLING } else { BEST_GUESS },
            if c.number_keys { NUMBER_KEYS } else { 0 },
            if c.large_list { LARGE } else { COMPACT },
            match c.theme {
                Theme::Windows => THEME_WINDOWS,
                Theme::Light => THEME_LIGHT,
                Theme::Dark => THEME_DARK,
            },
            match c.switch_key {
                SwitchKey::F12 => KEY_F12,
                SwitchKey::CtrlSpace => KEY_CTRL_SPACE,
                SwitchKey::Off => KEY_OFF,
            },
            if c.remember { REMEMBER } else { 0 },
        ];
        for id in (BEST_GUESS..=KEY_OFF).chain([REMEMBER]) {
            let _ = CheckDlgButton(hwnd, id, if on.contains(&id) { BST_CHECKED } else { BST_UNCHECKED });
        }
    }

    unsafe fn save_choices(&self, hwnd: HWND) {
        let on = |id| IsDlgButtonChecked(hwnd, id) == BST_CHECKED.0;
        let choices = Choices {
            exact_first: on(EXACT_SPELLING),
            number_keys: on(NUMBER_KEYS),
            large_list: on(LARGE),
            theme: if on(THEME_LIGHT) { Theme::Light } else if on(THEME_DARK) { Theme::Dark } else { Theme::Windows },
            switch_key: if on(KEY_CTRL_SPACE) { SwitchKey::CtrlSpace } else if on(KEY_OFF) { SwitchKey::Off } else { SwitchKey::F12 },
            remember: on(REMEMBER),
        };
        if choices.save(&self.key).is_err() {
            MessageBoxW(Some(hwnd), w!("Windows did not let Shobdo save this choice."), TITLE, MB_ICONWARNING);
            self.show_choices(hwnd);
            return;
        }
        let recolor = self.choices.replace(choices).theme != choices.theme;
        if recolor {
            self.dress(hwnd);
        } else {
            let _ = InvalidateRect(Some(hwnd), Some(&self.rect(Area(CARD_X, 50, CARD_WIDTH, 176))), false);
        }
    }

    unsafe fn forget_picks(&self, hwnd: HWND) {
        let done = picks::forget(&self.key).is_ok();
        self.go_to(hwnd, Words);
        self.tell(hwnd, if done { "Shobdo forgot your picks.".into() } else { "Windows did not let Shobdo forget them.".into() });
        self.focus(hwnd, REMEMBER);
    }

    // ---- My words ----------------------------------------------------------

    unsafe fn fill_list(&self, hwnd: HWND, select: Option<usize>) {
        let Ok(list) = GetDlgItem(Some(hwnd), WORD_LIST) else { return };
        SendMessageW(list, WM_SETREDRAW, Some(WPARAM(0)), None);
        SendMessageW(list, LB_RESETCONTENT, None, None);
        for word in self.words.borrow().iter() {
            let how = if word.typed.is_empty() { "found by its sound" } else { &word.typed };
            let text = HSTRING::from(format!("{}, {how}", word.bangla));
            SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize)));
        }
        if let Some(i) = select {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(i)), None);
        }
        SendMessageW(list, WM_SETREDRAW, Some(WPARAM(1)), None);
        let _ = InvalidateRect(Some(list), None, true);
    }

    /// Text under the boxes: what is wrong, or the usual hint.
    unsafe fn say(&self, hwnd: HWND, problem: Option<&str>) {
        let usual = "Leave “You type” empty to find the word by its sound.";
        self.hint.replace((problem.unwrap_or(usual).to_owned(), problem.is_some()));
        if let Ok(add) = GetDlgItem(Some(hwnd), ADD) {
            let _ = SetWindowTextW(add, if self.changing.get().is_some() { w!("Save") } else { w!("Add") });
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
    }

    /// Saves the new list and shows it. Keeps the old one if Windows refuses.
    unsafe fn keep(&self, hwnd: HWND, new: Vec<OwnWord>, select: Option<usize>) -> bool {
        if words::save(&self.key, &new).is_err() {
            MessageBoxW(Some(hwnd), w!("Windows did not let Shobdo save your words."), TITLE, MB_ICONWARNING);
            return false;
        }
        self.words.replace(new);
        self.fill_list(hwnd, select);
        true
    }

    unsafe fn set_boxes(&self, hwnd: HWND, typed: &str, bangla: &str) {
        for (id, text) in [(BANGLA_BOX, bangla), (TYPED_BOX, typed)] {
            let _ = SetDlgItemTextW(hwnd, id, &HSTRING::from(text));
        }
        self.dress_box(hwnd, BANGLA_BOX);
    }

    unsafe fn focus(&self, hwnd: HWND, id: i32) {
        if let Ok(child) = GetDlgItem(Some(hwnd), id) {
            let _ = SetFocus(Some(child));
        }
    }

    unsafe fn add_word(&self, hwnd: HWND) {
        let read = |id| GetDlgItem(Some(hwnd), id).map(|b| text_of(b)).unwrap_or_default();
        let (bangla, typed) = (read(BANGLA_BOX), read(TYPED_BOX));
        let Some(word) = OwnWord::new(&typed, &bangla) else {
            let wrong_letters = !typed.trim().bytes().all(|b| b.is_ascii_alphabetic());
            let (problem, id) = if bangla.trim().is_empty() {
                ("Write the word first.", BANGLA_BOX)
            } else if wrong_letters {
                ("“You type” can only have English letters, without spaces or digits.", TYPED_BOX)
            } else {
                ("This has no Bangla letters. Write what you will type for it, too.", TYPED_BOX)
            };
            self.say(hwnd, Some(problem));
            return self.focus(hwnd, id);
        };
        let mut new = self.words.borrow().clone();
        let place = match self.changing.get() {
            Some(i) if i < new.len() => { new.remove(i); i }
            _ => 0,
        };
        if new.contains(&word) {
            return self.say(hwnd, Some("This word is already in your list."));
        }
        if new.len() >= words::MOST_WORDS {
            return self.say(hwnd, Some("Your list is full. Remove a word first."));
        }
        new.insert(place, word);
        if self.keep(hwnd, new, Some(place)) {
            self.changing.set(None);
            self.removed.replace(None);
            self.news.replace(None);
            self.set_boxes(hwnd, "", "");
            self.say(hwnd, None);
            self.show_controls(hwnd);
            self.focus(hwnd, BANGLA_BOX);
        }
    }

    unsafe fn selected_word(&self, hwnd: HWND) -> Option<(usize, OwnWord)> {
        let i = usize::try_from(SendDlgItemMessageW(hwnd, WORD_LIST, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0).ok()?;
        self.words.borrow().get(i).map(|w| (i, w.clone()))
    }

    unsafe fn change_word(&self, hwnd: HWND) {
        let Some((i, word)) = self.selected_word(hwnd) else { return };
        self.changing.set(Some(i));
        self.set_boxes(hwnd, &word.typed, &word.bangla);
        self.say(hwnd, None);
        self.focus(hwnd, BANGLA_BOX);
    }

    unsafe fn remove_word(&self, hwnd: HWND) {
        let Some((i, word)) = self.selected_word(hwnd) else { return };
        let mut new = self.words.borrow().clone();
        new.remove(i);
        let next = (!new.is_empty()).then(|| i.min(new.len() - 1));
        if self.keep(hwnd, new, next) {
            if self.changing.replace(None).is_some() {
                self.set_boxes(hwnd, "", "");
            }
            self.news.replace(Some(format!("Removed {}", word.bangla)));
            self.removed.replace(Some((i, word)));
            self.say(hwnd, None);
            self.show_controls(hwnd);
            self.focus(hwnd, if next.is_some() { WORD_LIST } else { UNDO });
        }
    }

    unsafe fn undo(&self, hwnd: HWND) {
        let Some((i, word)) = self.removed.borrow().clone() else { return };
        let mut new = self.words.borrow().clone();
        let i = i.min(new.len());
        new.insert(i, word);
        if self.keep(hwnd, new, Some(i)) {
            self.removed.replace(None);
            self.news.replace(None);
            self.show_controls(hwnd);
            self.focus(hwnd, WORD_LIST);
        }
    }

    /// Asks for a file name.
    unsafe fn ask_file(&self, hwnd: HWND, saving: bool) -> Option<std::path::PathBuf> {
        let mut path = [0u16; 1024];
        if saving {
            for (to, from) in path.iter_mut().zip("Shobdo words.txt".encode_utf16()) {
                *to = from;
            }
        }
        let mut ask = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrFilter: w!("Text files\0*.txt\0All files\0*.*\0"),
            lpstrFile: PWSTR(path.as_mut_ptr()),
            nMaxFile: path.len() as u32,
            lpstrDefExt: w!("txt"),
            Flags: OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if saving { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
            ..Default::default()
        };
        let chosen = if saving { GetSaveFileNameW(&mut ask) } else { GetOpenFileNameW(&mut ask) };
        let end = path.iter().position(|c| *c == 0)?;
        chosen.as_bool().then(|| String::from_utf16_lossy(&path[..end]).into())
    }

    unsafe fn save_file(&self, hwnd: HWND, path: &std::path::Path) {
        let done = std::fs::write(path, words::to_text(&self.words.borrow()));
        self.tell(hwnd, if done.is_ok() { "Saved.".into() } else { "Windows could not write this file.".into() });
    }

    unsafe fn load_file(&self, hwnd: HWND, path: &std::path::Path) {
        let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= words::LARGEST as u64);
        let found = match std::fs::read(path) {
            Ok(bytes) if small => words::parse(&bytes),
            _ => return self.tell(hwnd, "This file cannot be read.".into()),
        };
        let mut new = self.words.borrow().clone();
        let before = new.len();
        for word in &found {
            if new.len() < words::MOST_WORDS && !new.contains(word) {
                new.push(word.clone());
            }
        }
        let added = new.len() - before;
        if found.is_empty() {
            self.tell(hwnd, "No words found in this file.".into());
        } else if added == 0 {
            self.tell(hwnd, "You already have these words.".into());
        } else if self.keep(hwnd, new, None) {
            self.tell(hwnd, format!("Added {added} {}.", if added == 1 { "word" } else { "words" }));
        }
    }

    unsafe fn tell(&self, hwnd: HWND, news: String) {
        self.removed.replace(None);
        self.news.replace(Some(news));
        self.show_controls(hwnd);
    }

    // ---- Drawing -----------------------------------------------------------

    unsafe fn text(&self, dc: HDC, text: &str, font: Font, color: COLORREF, area: Area, how: DRAW_TEXT_FORMAT) {
        write(dc, text, self.font(font), color, self.rect(area), how);
    }

    unsafe fn card(&self, dc: HDC, area: Area) {
        let (r, c, radius) = (self.rect(area), self.colors.get(), self.px(18));
        if self.high_contrast() {
            round(dc, r, radius, c.back);
            return outline(dc, r, radius, c.edge, self.px(1));
        }
        if !c.is_dark() {
            shadow(dc, r, radius, self.px(8));
        }
        round(dc, r, radius, c.back);
    }

    /// Something sunk into a card: a box, the back of a choice, a key.
    unsafe fn well(&self, dc: HDC, r: RECT, radius: i32) {
        let c = self.colors.get();
        round(dc, r, self.px(radius), c.page);
        if self.high_contrast() {
            outline(dc, r, self.px(radius), c.edge, self.px(1));
        }
    }

    unsafe fn input(&self, dc: HDC, hwnd: HWND, id: i32) {
        let Some(control) = find(id) else { return };
        let (Area(x, y, width, height), c) = (control.area, self.colors.get());
        // The text itself is a little smaller than its box.
        let r = self.rect(Area(x - 14, y - (46 - height) / 2, width + 28, 46));
        self.well(dc, r, 14);
        if GetDlgItem(Some(hwnd), id).is_ok_and(|edit| edit == GetFocus()) {
            round(dc, r, self.px(14), c.back);
            outline(dc, r, self.px(14), self.accent(), self.px(2));
        }
    }

    /// The suggestion list for "shundor", as the choices make it look.
    unsafe fn list(&self, dc: HDC, top: i32) {
        let (choices, c) = (self.choices.get(), self.colors.get());
        let (scale, fonts) = if choices.large_list { (5, [Font::LargeWord, Font::LargeEnglish, Font::LargeNumber]) } else { (4, [Font::ListWord, Font::ListEnglish, Font::ListNumber]) };
        let px = |n: i32| self.px(n) * scale / 4;
        let right = self.px(RIGHT);
        let area = RECT { left: right - px(164), top: self.px(top), right, bottom: self.px(top) + px(4 * 28 + 10) };
        round(dc, area, px(10), c.back);
        outline(dc, area, px(10), c.edge, self.px(1));
        let mut words = ["সুন্দর", "শুন্দর", "সুন্দরী", "shundor"];
        if choices.exact_first {
            words.swap(0, 1);
        }
        for (i, word) in words.iter().enumerate() {
            let row_top = area.top + px(5) + px(28) * i as i32;
            let row = RECT { left: area.left + px(5), top: row_top, right: area.right - px(5), bottom: row_top + px(28) };
            let (chosen, english) = (i == 0, i == 3);
            if chosen {
                round(dc, row, px(9), c.chosen_back);
            }
            let mut left = row.left + px(9);
            if choices.number_keys {
                write(dc, if english { "5" } else { ["1", "2", "3"][i] }, self.font(fonts[2]), if chosen { c.line } else { c.soft }, RECT { left, ..row }, DT_LEFT);
                left += px(19);
            }
            let color = if chosen { c.chosen_word } else if english { c.soft } else { c.word };
            let font = self.font(fonts[english as usize]);
            write(dc, word, font, color, RECT { left, ..row }, DT_LEFT);
            if chosen {
                fill(dc, RECT { left, top: row.top + px(6), right: left + width(dc, word, font), bottom: row.top + px(6) + px(2) }, c.line);
                let (x, y) = (row.right - px(14), row.top + px(12));
                round(dc, RECT { left: x, top: y, right: x + px(5), bottom: y + px(5) }, px(3), c.dot);
            }
        }
    }

    unsafe fn paint(&self, hwnd: HWND, dc: HDC) {
        let c = self.colors.get();
        fill(dc, self.rect(Area(0, 0, WIDTH, HEIGHT)), c.page);
        let text = |words: &str, font, color, area| self.text(dc, words, font, color, area, DT_LEFT);
        let title = |words: &str| text(words, Font::Title, c.word, Area(CARD_X + 4, 4, 500, 34));

        let _ = DrawIconEx(dc, self.px(RAIL), self.px(3), self.logo.get(), self.px(38), self.px(38), 0, None, DI_NORMAL);
        text("শব্দ", Font::Brand, c.word, Area(RAIL + 50, 3, 90, 38));
        let state = if self.listed.get() { "Shobdo is in your keyboard list." } else { "Shobdo is not in your keyboard list." };
        let y = if self.listed.get() { 556 } else { 534 };
        wrap(dc, state, self.font(Font::Small), c.soft, self.rect(Area(RAIL, y, 130, 40)));

        match self.page.get() {
            Settings => {
                title("Settings");
                self.card(dc, Area(CARD_X, 50, CARD_WIDTH, 176));
                self.input(dc, hwnd, TRY_BOX);
                self.list(dc, 62);

                self.card(dc, Area(CARD_X, 238, CARD_WIDTH, 190));
                text("Typing", Font::Strong, c.word, Area(X, 252, 200, 22));
                text("Space puts in", Font::Text, c.word, Area(X, 281, 200, 36));
                text("Keys 1 to 5 choose a suggestion", Font::Text, c.word, Area(X, 327, 300, 20));
                text("Switch Bangla and English", Font::Text, c.word, Area(X, 373, 280, 20));

                self.card(dc, Area(CARD_X, 440, CARD_WIDTH, 144));
                text("Look", Font::Strong, c.word, Area(X, 454, 200, 22));
                text("Suggestion list", Font::Text, c.word, Area(X, 483, 200, 36));
                text("Colours", Font::Text, c.word, Area(X, 529, 200, 36));
                for first in [BEST_GUESS, KEY_F12, COMPACT, THEME_WINDOWS] {
                    let Some(Area(x, y, _, height)) = find(first).map(|c| c.area) else { continue };
                    self.well(dc, self.rect(Area(x - 3, y - 3, RIGHT - x + 3, height + 6)), 18);
                }
            }
            Words => {
                title("My words");
                self.card(dc, Area(CARD_X, 50, CARD_WIDTH, 130));
                self.input(dc, hwnd, BANGLA_BOX);
                self.input(dc, hwnd, TYPED_BOX);
                let (hint, wrong) = self.hint.borrow().clone();
                text(&hint, if wrong { Font::Strong } else { Font::Small }, if wrong { c.word } else { c.soft }, Area(X, 142, 508, 24));
                self.card(dc, Area(CARD_X, 192, CARD_WIDTH, 308));
                let count = self.words.borrow().len();
                if count == 0 {
                    self.text(dc, "Names, places and short forms you add will appear here.", Font::Text, c.soft, Area(CARD_X, 192, CARD_WIDTH, 308), DT_CENTER);
                }
                let news = self.news.borrow().clone().unwrap_or_else(|| match count {
                    0 => "Your words stay on this PC".into(),
                    1 => "1 word, kept only on this PC".into(),
                    n => format!("{n} words, kept only on this PC"),
                });
                self.text(dc, &news, Font::Read, c.soft, Area(CARD_X + 4, 508, 230, 36), DT_LEFT | DT_END_ELLIPSIS);
                self.card(dc, Area(CARD_X, 552, CARD_WIDTH, 48));
                text("Remember the suggestions I pick", Font::Text, c.word, Area(X, 552, 360, 48));
            }
            Guide => {
                title("Guide");
                self.guide(dc, guide::TABS[self.tab.get()].1);
            }
            About => {
                title("About");
                self.card(dc, Area(CARD_X, 50, CARD_WIDTH, 140));
                let _ = DrawIconEx(dc, self.px(X + 4), self.px(74), self.large_logo.get(), self.px(92), self.px(92), 0, None, DI_NORMAL);
                text("শব্দ", Font::Name, c.word, Area(X + 116, 74, 300, 50));
                text("লেখো নিজের মতো", Font::Bangla, c.soft, Area(X + 116, 126, 300, 30));
                self.card(dc, Area(CARD_X, 202, CARD_WIDTH, 72));
                let body = |words, y| { wrap(dc, words, self.font(Font::Text), c.word, self.rect(Area(X, y, 508, 0))); };
                body("Shobdo works without the internet. It sends nothing. Your own words, the suggestions you pick and your settings stay on this PC.", 218);
                self.card(dc, Area(CARD_X, 286, CARD_WIDTH, 132));
                text("Thanks to", Font::Strong, c.word, Area(X, 300, 300, 22));
                body("Avro Keyboard, whose spelling rules Shobdo follows, and riti from OpenBangla, which finds many of the suggestions.", 326);
                self.card(dc, Area(CARD_X, 430, CARD_WIDTH, 66));
                text("Tell us about a problem, a missing word or an idea", Font::Text, c.word, Area(X, 438, 500, 20));
                text("Opens in your browser. Shobdo itself sends nothing.", Font::Small, c.soft, Area(X + 118, 457, 390, 20));
                let version = env!("CARGO_PKG_VERSION");
                text(&format!("Version {}", version.strip_suffix(".0").unwrap_or(version)), Font::Small, c.soft, Area(CARD_X + 4, 556, 300, 32));
            }
            Welcome => {
                title("Write Bangla your own way");
                let step = |n: &str, y: i32, name: &str| {
                    self.circle(dc, n, X, y, 32);
                    text(name, Font::Strong, c.word, Area(X + 46, y - 4, 330, 20));
                };
                self.card(dc, Area(CARD_X, 50, CARD_WIDTH, 70));
                step("1", 69, "Close Avro");
                text("Both keyboards would react to every key.", Font::Small, c.soft, Area(X + 46, 85, 330, 20));
                let (state, color) = if self.avro.get() { ("Avro is open", c.word) } else { ("Closed", self.accent()) };
                self.text(dc, state, Font::Strong, color, Area(X, 50, RIGHT - X, 70), DT_RIGHT);
                self.card(dc, Area(CARD_X, 132, CARD_WIDTH, 70));
                step("2", 151, "Choose Shobdo");
                text("Press again for English.", Font::Small, c.soft, Area(X + 46, 167, 330, 20));
                self.keys(dc, &["Win", "Space"], 598, 153, false);
                self.card(dc, Area(CARD_X, 214, CARD_WIDTH, 224));
                step("3", 234, "Type “shundor”, then press Space");
                self.input(dc, hwnd, WELCOME_BOX);
                self.list(dc, 280);
            }
        }
    }

    unsafe fn circle(&self, dc: HDC, number: &str, x: i32, y: i32, size: i32) {
        let c = self.colors.get();
        round(dc, self.rect(Area(x, y, size, size)), self.px(size) / 2, c.chosen_back);
        self.text(dc, number, Font::Step, c.line, Area(x, y, size, size), DT_CENTER);
    }

    /// Small raised labels, one after another.
    unsafe fn keys(&self, dc: HDC, keys: &[&str], x: i32, y: i32, typed: bool) {
        let mut left = self.px(x);
        let font = self.font(if typed { Font::Code } else { Font::Small });
        for key in keys {
            let r = RECT { left, top: self.px(y), right: left + width(dc, key, font) + self.px(18), bottom: self.px(y + 28) };
            self.well(dc, r, 9);
            write(dc, key, font, if typed { self.accent() } else { self.colors.get().word }, r, DT_CENTER);
            left = r.right + self.px(5);
        }
    }

    /// Draws the cards and returns where the last one ends.
    unsafe fn guide(&self, dc: HDC, cards: &[Card]) -> i32 {
        let c = self.colors.get();
        let to_96 = |n: i32| (n * 96 + self.dpi.get() - 1) / self.dpi.get();
        let mut y = GUIDE_TOP;
        for card in cards {
            match card {
                Card::Letters(heading, letters) => {
                    const TILE: i32 = 56;
                    let rows = (letters.len() as i32 + TILES - 1) / TILES;
                    let height = 42 + rows * (TILE + 5) + 9;
                    self.card(dc, Area(CARD_X, y, CARD_WIDTH, height));
                    self.text(dc, heading, Font::Strong, c.word, Area(X, y + 12, 300, 22), DT_LEFT);
                    for (i, (letter, typed)) in letters.iter().enumerate() {
                        let (column, row) = (i as i32 % TILES, i as i32 / TILES);
                        let tile = Area(X + column * 47 - 3, y + 42 + row * (TILE + 5), 42, TILE);
                        self.well(dc, self.rect(tile), 12);
                        self.text(dc, letter, Font::Letter, c.word, Area(tile.0, tile.1 + 2, tile.2, 32), DT_CENTER);
                        self.text(dc, typed, Font::Code, self.accent(), Area(tile.0, tile.1 + 34, tile.2, 16), DT_CENTER);
                    }
                    y += height + 12;
                }
                Card::Rows(heading, first, look, rows) => {
                    let (left, wide) = (X + first + 14, RIGHT - X - first - 14);
                    let heights: Vec<i32> = rows.iter().map(|(_, says)| to_96(wrapped_height(dc, says, self.font(Font::Read), self.px(wide))).max(28)).collect();
                    let gap = 5;
                    let height = 40 + heights.iter().map(|h| h + gap).sum::<i32>() + 7;
                    self.card(dc, Area(CARD_X, y, CARD_WIDTH, height));
                    self.text(dc, heading, Font::Strong, c.word, Area(X, y + 12, 300, 22), DT_LEFT);
                    let mut row_y = y + 40;
                    for ((what, says), height) in rows.iter().zip(heights) {
                        match look {
                            Look::Steps => self.circle(dc, what, X, row_y + (height - 26) / 2, 26),
                            Look::Plain => self.text(dc, what, Font::Text, c.soft, Area(X, row_y, *first, 28), DT_LEFT),
                            Look::Keys | Look::Typed => {
                                let keys: Vec<&str> = what.split(' ').collect();
                                self.keys(dc, &keys, X, row_y, *look == Look::Typed);
                            }
                        }
                        let real = to_96(wrapped_height(dc, says, self.font(Font::Read), self.px(wide)));
                        wrap(dc, says, self.font(Font::Read), c.word, self.rect(Area(left, row_y + (height - real) / 2, wide, 0)));
                        row_y += height + gap;
                    }
                    y += height + 12;
                }
            }
        }
        y - 12
    }

    /// Draws what lies behind a control, so that round shapes have clean corners.
    unsafe fn paint_behind(&self, hwnd: HWND, control: HWND, dc: HDC) {
        let mut corner = [POINT::default()];
        MapWindowPoints(Some(control), Some(hwnd), &mut corner);
        let mut old = POINT::default();
        let _ = OffsetViewportOrgEx(dc, -corner[0].x, -corner[0].y, Some(&mut old));
        self.paint(hwnd, dc);
        let _ = SetViewportOrgEx(dc, old.x, old.y, None);
    }

    unsafe fn paint_control(&self, hwnd: HWND, button: HWND, screen: HDC) {
        let Some(control) = find(GetDlgCtrlID(button)) else { return };
        let mut area = RECT::default();
        let _ = GetClientRect(button, &mut area);
        twice(screen, area, |dc| {
            self.paint_behind(hwnd, button, dc);
            self.paint_button(dc, area, button, control);
        });
    }

    unsafe fn paint_button(&self, dc: HDC, area: RECT, button: HWND, control: &Control) {
        let c = self.colors.get();
        let on = is_checked(button);
        let hot = SendMessageW(button, BM_GETSTATE, None, None).0 as u32 & BST_HOT != 0;
        let pill = (area.bottom - area.top) / 2;
        match control.kind {
            Kind::Nav(_) | Kind::Tab(_) => {
                let tab = matches!(control.kind, Kind::Tab(_));
                let font = self.font(match (tab, on) { (true, true) => Font::TabOn, (true, false) => Font::Text, (false, true) => Font::NavOn, (false, false) => Font::Nav });
                let left = area.left + self.px(8);
                write(dc, control.shown, font, if on || hot { c.word } else { c.soft }, RECT { left, ..area }, DT_LEFT);
                if on {
                    // Its own matra, exactly as wide as the word.
                    let top = (area.top + area.bottom) / 2 - self.px(15);
                    round(dc, RECT { left, top, right: left + width(dc, control.shown, font), bottom: top + self.px(3) }, self.px(2), self.accent());
                }
            }
            Kind::Option(_) => {
                if on {
                    let color = if self.high_contrast() || c.is_dark() { c.chosen_back } else { c.back };
                    if !c.is_dark() && !self.high_contrast() {
                        let small = RECT { left: area.left + self.px(2), top: area.top + self.px(2), right: area.right - self.px(2), bottom: area.bottom - self.px(2) };
                        shadow(dc, small, pill, self.px(3));
                    }
                    round(dc, area, pill, color);
                }
                let color = if on { c.line } else if hot { self.accent() } else { c.word };
                write(dc, control.shown, self.font(if on { Font::Strong } else { Font::Text }), color, area, DT_CENTER);
            }
            Kind::Switch => {
                let (width, height) = (self.px(44), self.px(26));
                let (left, top) = (area.right - self.px(2) - width, (area.top + area.bottom - height) / 2);
                let track = RECT { left, top, right: left + width, bottom: top + height };
                let size = self.px(18);
                let gap = (height - size) / 2;
                let x = if on { track.right - gap - size } else { track.left + gap };
                let knob = RECT { left: x, top: top + gap, right: x + size, bottom: top + gap + size };
                round(dc, track, height / 2, if on { self.accent() } else { c.page });
                if !on {
                    outline(dc, track, height / 2, c.soft, self.px(1));
                }
                round(dc, knob, size / 2, if on { c.back } else { c.soft });
            }
            Kind::Button(main) => {
                let label = text_of(button);
                round(dc, area, pill, if main { self.accent() } else { c.back });
                if self.high_contrast() || hot && !main {
                    outline(dc, area, pill, self.accent(), self.px(1));
                }
                write(dc, &label, self.font(if main { Font::Strong } else { Font::Text }), if main { c.back } else { c.word }, area, DT_CENTER);
            }
            Kind::Link => {
                let left = area.left + self.px(if matches!(control.id, LICENCES | FEEDBACK) { 4 } else { 0 });
                write(dc, control.shown, self.font(Font::Strong), self.accent(), RECT { left, ..area }, DT_LEFT);
                if hot {
                    let y = (area.top + area.bottom) / 2 + self.px(9);
                    fill(dc, RECT { left, top: y, right: left + width(dc, control.shown, self.font(Font::Strong)), bottom: y + self.px(1) }, self.accent());
                }
            }
            _ => {}
        }
        let hidden = SendMessageW(button, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS != 0;
        if GetFocus() == button && !hidden {
            let color = if control.kind == Kind::Button(true) && !self.high_contrast() { c.dot } else { c.word };
            outline(dc, area, pill.min(self.px(18)), color, self.px(2));
        }
    }

    unsafe fn paint_word(&self, draw: &DRAWITEMSTRUCT) {
        let c = self.colors.get();
        let words = self.words.borrow();
        twice(draw.hDC, draw.rcItem, |dc| {
            let r = draw.rcItem;
            fill(dc, r, c.back);
            let Some(word) = words.get(draw.itemID as usize) else { return };
            let chosen = draw.itemState.0 & ODS_SELECTED.0 != 0;
            let (color, quiet, link) = if chosen { (c.chosen_word, if self.high_contrast() { c.chosen_word } else { c.soft }, c.line) } else { (c.word, c.soft, c.line) };
            if chosen {
                round(dc, r, self.px(14), c.chosen_back);
            }
            let typed_at = r.right - self.px(250);
            write(dc, &word.bangla, self.font(Font::Bangla), color, RECT { left: r.left + self.px(14), right: typed_at - self.px(10), ..r }, DT_LEFT | DT_END_ELLIPSIS);
            let (typed, color) = if word.typed.is_empty() { ("by sound", quiet) } else { (word.typed.as_str(), color) };
            write(dc, typed, self.font(Font::Text), color, RECT { left: typed_at, right: r.right - self.px(150), ..r }, DT_LEFT | DT_END_ELLIPSIS);
            if chosen {
                write(dc, "Change", self.font(Font::Strong), link, RECT { left: r.right - self.px(CHANGE_AT), ..r }, DT_LEFT);
                write(dc, "Remove", self.font(Font::Strong), link, RECT { left: r.right - self.px(REMOVE_AT), ..r }, DT_LEFT);
            }
            let hidden = SendMessageW(draw.hwndItem, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS != 0;
            if draw.itemState.0 & ODS_FOCUS.0 != 0 && !hidden {
                outline(dc, r, self.px(14), color, self.px(2));
            }
        });
    }

    // ---- Messages ----------------------------------------------------------

    unsafe fn command(&self, hwnd: HWND, id: i32) {
        match id {
            // Enter
            1 => {
                let focus = GetFocus();
                let id = GetDlgCtrlID(focus);
                match find(id).map(|c| c.kind) {
                    Some(Kind::Button(_) | Kind::Link) => { SendMessageW(focus, BM_CLICK, None, None); }
                    _ if id == WORD_LIST => self.change_word(hwnd),
                    _ if id == BANGLA_BOX || id == TYPED_BOX => self.add_word(hwnd),
                    _ => {}
                }
            }
            // Esc
            2 if self.changing.get().is_some() => {
                self.changing.set(None);
                self.set_boxes(hwnd, "", "");
                self.say(hwnd, None);
            }
            2 => { let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
            BEST_GUESS..=KEY_OFF | REMEMBER => self.save_choices(hwnd),
            FORGET => {
                if MessageBoxW(Some(hwnd), w!("Forget every suggestion you picked? Your own words stay."), TITLE, MB_YESNO | MB_ICONQUESTION) == IDYES {
                    self.forget_picks(hwnd);
                }
            }
            FIRST_NAV..=LAST_NAV => self.go_to(hwnd, [Settings, Words, Guide, About][(id - FIRST_NAV) as usize]),
            ADD => self.add_word(hwnd),
            UNDO => self.undo(hwnd),
            LOAD => {
                if let Some(path) = self.ask_file(hwnd, false) {
                    self.load_file(hwnd, &path);
                }
            }
            SAVE => {
                if let Some(path) = self.ask_file(hwnd, true) {
                    self.save_file(hwnd, &path);
                }
            }
            LICENCES => open_licences(hwnd),
            FEEDBACK => open_feedback(hwnd),
            START => {
                settings::set_welcomed(&self.key);
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            ADD_KEYBOARD => {
                if !system::add_to_keyboard_list() {
                    MessageBoxW(Some(hwnd), w!("Windows did not add Shobdo. Install Shobdo again, then try once more."), TITLE, MB_ICONWARNING);
                }
                self.listed.set(system::in_keyboard_list());
                self.show_controls(hwnd);
            }
            _ if (FIRST_TAB..FIRST_TAB + guide::TABS.len() as i32).contains(&id) => {
                self.open_tab(hwnd, (id - FIRST_TAB) as usize);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            _ => {}
        }
    }

    unsafe fn message(&self, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                twice(dc, self.rect(Area(0, 0, WIDTH, HEIGHT)), |dc| self.paint(hwnd, dc));
                let _ = EndPaint(hwnd, &ps);
                Some(LRESULT(0))
            }
            WM_PRINTCLIENT => {
                self.paint(hwnd, HDC(wparam.0 as *mut _));
                Some(LRESULT(0))
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let (dc, c, child) = (HDC(wparam.0 as *mut _), self.colors.get(), HWND(lparam.0 as *mut _));
                let edit = message == WM_CTLCOLOREDIT;
                let back = if edit && GetFocus() != child { c.page } else { c.back };
                SetTextColor(dc, if edit { c.word } else { c.soft });
                SetBkColor(dc, back);
                SetDCBrushColor(dc, back);
                Some(LRESULT(GetStockObject(DC_BRUSH).0 as isize))
            }
            WM_DRAWITEM => {
                let draw = &*(lparam.0 as *const DRAWITEMSTRUCT);
                if draw.CtlID == WORD_LIST as u32 {
                    self.paint_word(draw);
                } else {
                    twice(draw.hDC, draw.rcItem, |dc| self.paint_behind(hwnd, draw.hwndItem, dc));
                }
                Some(LRESULT(1))
            }
            PAINT_BUTTON => {
                self.paint_control(hwnd, HWND(lparam.0 as *mut _), HDC(wparam.0 as *mut _));
                Some(LRESULT(0))
            }
            WM_COMMAND => {
                let (id, what) = (wparam.0 as i32 & 0xFFFF, (wparam.0 >> 16) as u32);
                let is_box = [TRY_BOX, WELCOME_BOX, BANGLA_BOX, TYPED_BOX].contains(&id);
                if is_box && (what == EN_SETFOCUS || what == EN_KILLFOCUS) {
                    if id != TYPED_BOX {
                        self.dress_box(hwnd, id);
                    } else if let Ok(edit) = GetDlgItem(Some(hwnd), id) {
                        let _ = InvalidateRect(Some(edit), None, true);
                    }
                    if let Some(c) = find(id) {
                        let _ = InvalidateRect(Some(hwnd), Some(&self.rect(c.area.grow(16))), false);
                    }
                } else if !is_box && id != WORD_LIST && what == BN_CLICKED {
                    self.command(hwnd, id);
                } else if id == WORD_LIST && what == LBN_DBLCLK {
                    self.change_word(hwnd);
                }
                Some(LRESULT(0))
            }
            CHANGE_WORD => { self.change_word(hwnd); Some(LRESULT(0)) }
            REMOVE_WORD => { self.remove_word(hwnd); Some(LRESULT(0)) }
            WM_TIMER if wparam.0 == AVRO_TIMER => {
                let now = system::avro_is_running();
                if self.avro.replace(now) != now {
                    let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
                }
                Some(LRESULT(0))
            }
            WM_DPICHANGED => {
                self.dpi.set((wparam.0 & 0xFFFF) as i32);
                let r = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                self.lay_out(hwnd);
                Some(LRESULT(0))
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
                self.dress(hwnd);
                None
            }
            _ => None,
        }
    }
}

// Sent by the list of words to its parent.
const CHANGE_WORD: u32 = WM_APP + 1;
const REMOVE_WORD: u32 = WM_APP + 2;
/// Sent by a button: draw me (`lparam`) here (`wparam`).
const PAINT_BUTTON: u32 = WM_APP + 3;
/// Where "Change" and "Remove" start, from the right edge of a row.
const CHANGE_AT: i32 = 136;
const REMOVE_AT: i32 = 74;

/// Draws in memory first, so that nothing flickers.
unsafe fn twice(screen: HDC, area: RECT, paint: impl FnOnce(HDC)) {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let dc = CreateCompatibleDC(Some(screen));
    let bitmap = CreateCompatibleBitmap(screen, width, height);
    let old = SelectObject(dc, bitmap.into());
    let _ = SetViewportOrgEx(dc, -area.left, -area.top, None);
    paint(dc);
    let _ = SetViewportOrgEx(dc, 0, 0, None);
    let _ = BitBlt(screen, area.left, area.top, width, height, Some(dc), 0, 0, SRCCOPY);
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
}

/// Buttons are drawn by the window. Windows' own drawing fades from the old picture to the new
/// one, which shows two texts on top of each other.
unsafe extern "system" fn button_proc(button: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    let draw = |dc: HDC| {
        if let Ok(parent) = GetParent(button) {
            SendMessageW(parent, PAINT_BUTTON, Some(WPARAM(dc.0 as usize)), Some(LPARAM(button.0 as isize)));
        }
    };
    match message {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            draw(BeginPaint(button, &mut ps));
            let _ = EndPaint(button, &ps);
            return LRESULT(0);
        }
        WM_PRINTCLIENT => {
            draw(HDC(wparam.0 as *mut _));
            return LRESULT(0);
        }
        _ => {}
    }
    let result = DefSubclassProc(button, message, wparam, lparam);
    if matches!(message, BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_UPDATEUISTATE | WM_SETTEXT) {
        let _ = InvalidateRect(Some(button), None, false);
    }
    result
}

/// The list of words, with "Change" and "Remove" in the chosen row.
unsafe extern "system" fn list_proc(list: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    let tell = |what| {
        if let Ok(parent) = GetParent(list) {
            let _ = PostMessageW(Some(parent), what, WPARAM(0), LPARAM(0));
        }
    };
    if message == WM_KEYDOWN && wparam.0 == VK_DELETE.0 as usize {
        tell(REMOVE_WORD);
        return LRESULT(0);
    }
    if message == WM_LBUTTONDOWN {
        let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
        let chosen = SendMessageW(list, LB_GETCURSEL, None, None).0;
        let mut row = RECT::default();
        SendMessageW(list, LB_GETITEMRECT, Some(WPARAM(chosen as usize)), Some(LPARAM(&mut row as *mut _ as isize)));
        let from_right = (row.right - x) * 96 / GetDpiForWindow(list) as i32;
        // Only in the row chosen before: the first click on a row must never remove it.
        if chosen >= 0 && (row.top..row.bottom).contains(&y) && (0..CHANGE_AT).contains(&from_right) {
            tell(if from_right > REMOVE_AT + 4 { CHANGE_WORD } else { REMOVE_WORD });
            return LRESULT(0);
        }
    }
    DefSubclassProc(list, message, wparam, lparam)
}

/// The browser opens the page. Shobdo adds nothing about the user or the PC to the address.
unsafe fn open_feedback(hwnd: HWND) {
    let page = &HSTRING::from(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new/choose"));
    if ShellExecuteW(Some(hwnd), w!("open"), page, None, None, SW_SHOWNORMAL).0 as usize <= 32 {
        MessageBoxW(Some(hwnd), page, w!("Shobdo: open this page to send feedback"), MB_ICONINFORMATION);
    }
}

/// The installer puts the licences next to this program.
unsafe fn open_licences(hwnd: HWND) {
    let mut path = [0u16; 1024];
    let len = GetModuleFileNameW(None, &mut path) as usize;
    let folder = path[..len].iter().rposition(|&c| c == b'\\' as u16).map_or(0, |i| i + 1);
    let file = HSTRING::from_wide(&[&path[..folder], &draw::wide("Licences.txt")].concat());
    if ShellExecuteW(Some(hwnd), w!("open"), &file, None, None, SW_SHOWNORMAL).0 as usize <= 32 {
        MessageBoxW(Some(hwnd), w!("The licences were not found. Installing Shobdo again brings them back."), TITLE, MB_ICONINFORMATION);
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let me = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Window;
    match message {
        WM_DESTROY => PostQuitMessage(0),
        WM_NCDESTROY if !me.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let me = Box::from_raw(me);
            let _ = DestroyIcon(me.logo.get());
            let _ = DestroyIcon(me.large_logo.get());
        }
        _ => {
            if let Some(result) = me.as_ref().and_then(|me| me.message(hwnd, message, wparam, lparam)) {
                return result;
            }
        }
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};

    /// Every guide page must fit without scrolling, at every scale.
    #[test]
    fn the_guide_fits() {
        unsafe {
            let key = format!("{} guide", settings::test_key());
            let window = open(&key, Page::Guide).unwrap();
            let me = &*(GetWindowLongPtrW(window, GWLP_USERDATA) as *const Window);
            let dc = CreateCompatibleDC(None);
            for dpi in [96, 120, 144, 192] {
                me.dpi.set(dpi);
                me.lay_out(window);
                let ends = guide::TABS.map(|(name, cards)| (name, me.guide(dc, cards)));
                assert!(ends.iter().all(|(_, end)| *end <= HEIGHT - 12), "{ends:?} at {dpi} dpi");
            }
            let _ = DeleteDC(dc);
            DestroyWindow(window).unwrap();
        }
    }

    #[test]
    fn picks_can_be_forgotten() {
        unsafe {
            let key = format!("{} forget", settings::test_key());
            std::fs::create_dir_all(std::env::temp_dir().join(key.replace('\\', " "))).unwrap();
            picks::add(&key, "bari", "বারি").unwrap();
            let window = open(&key, Page::Words).unwrap();
            let me = &*(GetWindowLongPtrW(window, GWLP_USERDATA) as *const Window);
            assert_eq!(me.picked.get(), 1);
            me.forget_picks(window);
            assert_eq!((me.picked.get(), picks::load(&key).len()), (0, 0));
            DestroyWindow(window).unwrap();
            picks::remove(&key);
        }
    }

    #[test]
    fn words_from_a_file_are_added_once() {
        unsafe {
            let key = format!("{} file", settings::test_key());
            let window = open(&key, Page::Words).unwrap();
            let me = &*(GetWindowLongPtrW(window, GWLP_USERDATA) as *const Window);
            let path = std::env::temp_dir().join(format!("shobdo words {}.txt", std::process::id()));
            std::fs::write(&path, "\u{FEFF}nfs\tনাফিস\r\n\tতন্ময়\r\nnot a word\r\n".replace("য\u{09BC}", "\u{09DF}")).unwrap();
            for (news, count) in [("Added 2 words.", 2), ("You already have these words.", 2)] {
                me.load_file(window, &path);
                assert_eq!(me.news.borrow().as_deref(), Some(news));
                assert_eq!(words::parse(&words::read(&key)).len(), count);
            }
            me.save_file(window, &path);
            assert_eq!(words::parse(&std::fs::read(&path).unwrap()), *me.words.borrow());
            std::fs::remove_file(&path).unwrap();
            me.load_file(window, &path);
            assert_eq!(me.news.borrow().as_deref(), Some("This file cannot be read."));
            DestroyWindow(window).unwrap();
            RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)).ok().unwrap();
        }
    }
}
