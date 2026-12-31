//! The Shobdo window for Mac: settings, the user's own words, the guide, and a welcome.
//!
//! The same look and texts as on Windows (`crates/settings/src/window.rs`). Every control is a real
//! one, so the keyboard and VoiceOver work as usual; only the drawing is ours. A choice is saved at
//! once: there is no OK button.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use mac::my_words::{Field, MyWords, HINT};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSData, NSIndexSet, NSInteger, NSNotification, NSObjectProtocol, NSRect, NSSize, NSString, NSURL};
use session::Row;
use settings::{picks, Choices, Colors, Theme};

use crate::list::{color, colors, rect, Rows};
use crate::sources;

mod draw;
#[path = "../../../settings/src/guide.rs"]
pub mod guide;

use draw::{outline, picture, raised, round, width, wrap, wrapped_height, write, Area, Font, Side};
use guide::{Card, Look};

const WIDTH: f64 = 740.0;
pub const HEIGHT: f64 = 630.0;
const RAIL: f64 = 24.0;
/// Cards, and what is inside them.
const CARD_X: f64 = 172.0;
const CARD_WIDTH: f64 = 548.0;
const X: f64 = 192.0;
const RIGHT: f64 = 700.0;
const GUIDE_TOP: f64 = 86.0;
const ITEM: f64 = 44.0;
const TILES: usize = 11;
/// Where "Change" and "Remove" start, from the right edge of a row.
const CHANGE_AT: f64 = 140.0;
const REMOVE_AT: f64 = 76.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Settings,
    Words,
    Guide,
    About,
    Welcome,
}
use Page::*;

const TRY_BOX: isize = 100;
const BEST_GUESS: isize = 101;
const EXACT_SPELLING: isize = 102;
const NUMBER_KEYS: isize = 103;
const COMPACT: isize = 104;
const LARGE: isize = 105;
const THEME_MAC: isize = 106;
const THEME_LIGHT: isize = 107;
const THEME_DARK: isize = 108;
const KEY_TURN: isize = 109;
const REMEMBER: isize = 127;
const FORGET: isize = 128;
const BANGLA_BOX: isize = 120;
const TYPED_BOX: isize = 121;
const ADD: isize = 122;
const UNDO: isize = 124;
const LOAD: isize = 125;
const SAVE: isize = 126;
const FIRST_TAB: isize = 140;
const LICENCES: isize = 151;
const START: isize = 152;
const ADD_KEYBOARD: isize = 153;
const FEEDBACK: isize = 154;
const WELCOME_ADD: isize = 155;
const WELCOME_BOX: isize = 156;
const FIRST_NAV: isize = 160;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Nav,
    Tab,
    /// One of several.
    Option,
    Switch,
    /// `true`: the main button of the page.
    Button(bool),
    Link,
}

/// Id, page (`None`: all of them), kind, what VoiceOver says, what is shown, place.
type Control = (isize, Option<Page>, Kind, &'static str, &'static str, Area);

/// In the order of the Tab key.
const BUTTONS: [Control; 30] = [
    (FIRST_NAV, None, Kind::Nav, "Settings", "Settings", Area(16.0, 66.0, 140.0, 40.0)),
    (FIRST_NAV + 1, None, Kind::Nav, "My words", "My words", Area(16.0, 108.0, 140.0, 40.0)),
    (FIRST_NAV + 2, None, Kind::Nav, "Guide", "Guide", Area(16.0, 150.0, 140.0, 40.0)),
    (FIRST_NAV + 3, None, Kind::Nav, "About", "About", Area(16.0, 192.0, 140.0, 40.0)),
    (ADD_KEYBOARD, None, Kind::Link, "Add Shobdo to your keyboards", "Add it", Area(RAIL, 590.0, 60.0, 22.0)),
    (BEST_GUESS, Some(Settings), Kind::Option, "Space puts in the best guess", "Best guess", Area(485.0, 284.0, 96.0, 30.0)),
    (EXACT_SPELLING, Some(Settings), Kind::Option, "Space puts in the exact spelling", "Exact spelling", Area(581.0, 284.0, 116.0, 30.0)),
    (NUMBER_KEYS, Some(Settings), Kind::Switch, "Keys 1 to 5 choose a suggestion", "", Area(RIGHT - 48.0, 330.0, 48.0, 30.0)),
    (KEY_TURN, Some(Settings), Kind::Switch, "Control, Shift and Space turn selected English letters into Bangla", "", Area(RIGHT - 48.0, 376.0, 48.0, 30.0)),
    (COMPACT, Some(Settings), Kind::Option, "Compact list", "Compact", Area(543.0, 486.0, 88.0, 30.0)),
    (LARGE, Some(Settings), Kind::Option, "Large list", "Large", Area(631.0, 486.0, 66.0, 30.0)),
    (THEME_MAC, Some(Settings), Kind::Option, "Colours same as your Mac", "Same as Mac", Area(457.0, 532.0, 116.0, 30.0)),
    (THEME_LIGHT, Some(Settings), Kind::Option, "Light colours", "Light", Area(573.0, 532.0, 62.0, 30.0)),
    (THEME_DARK, Some(Settings), Kind::Option, "Dark colours", "Dark", Area(635.0, 532.0, 62.0, 30.0)),
    (ADD, Some(Words), Kind::Button(true), "Add", "Add", Area(638.0, 89.0, 62.0, 36.0)),
    (UNDO, Some(Words), Kind::Link, "Undo", "Undo", Area(424.0, 492.0, 46.0, 32.0)),
    (LOAD, Some(Words), Kind::Button(false), "Load from file", "Load from file", Area(480.0, 490.0, 124.0, 36.0)),
    (SAVE, Some(Words), Kind::Button(false), "Save to file", "Save to file", Area(612.0, 490.0, 108.0, 36.0)),
    (FORGET, Some(Words), Kind::Link, "Forget all picks", "Forget all", Area(570.0, 553.0, 74.0, 30.0)),
    (REMEMBER, Some(Words), Kind::Switch, "Remember the suggestions I pick", "", Area(RIGHT - 48.0, 553.0, 48.0, 30.0)),
    (FIRST_TAB, Some(Guide), Kind::Tab, "Start", "Start", Area(168.0, 44.0, 50.0, 34.0)),
    (FIRST_TAB + 1, Some(Guide), Kind::Tab, "Keys", "Keys", Area(226.0, 44.0, 46.0, 34.0)),
    (FIRST_TAB + 2, Some(Guide), Kind::Tab, "Words", "Words", Area(280.0, 44.0, 56.0, 34.0)),
    (FIRST_TAB + 3, Some(Guide), Kind::Tab, "Letters", "Letters", Area(344.0, 44.0, 60.0, 34.0)),
    (FIRST_TAB + 4, Some(Guide), Kind::Tab, "Signs", "Signs", Area(412.0, 44.0, 52.0, 34.0)),
    (FIRST_TAB + 5, Some(Guide), Kind::Tab, "Help", "Help", Area(472.0, 44.0, 48.0, 34.0)),
    (LICENCES, Some(About), Kind::Link, "Licences", "Licences", Area(X, 380.0, 66.0, 26.0)),
    (FEEDBACK, Some(About), Kind::Link, "Send feedback. Opens a web page in your browser.", "Send feedback", Area(X, 454.0, 110.0, 26.0)),
    (WELCOME_ADD, Some(Welcome), Kind::Button(true), "Add Shobdo to your keyboards", "Add it", Area(626.0, 67.0, 74.0, 36.0)),
    (START, Some(Welcome), Kind::Button(true), "Start writing", "Start writing", Area(604.0, 540.0, 116.0, 36.0)),
];

/// Id, page, name, Bangla letters, place of the text. The box around it is larger.
const BOXES: [(isize, Page, &str, bool, Area); 4] = [
    (TRY_BOX, Settings, "Try it here. The list beside it follows your choices.", true, Area(X + 14.0, 75.0, 255.0, 28.0)),
    (BANGLA_BOX, Words, "Bangla word or phrase", true, Area(X + 14.0, 93.0, 268.0, 28.0)),
    (TYPED_BOX, Words, "You type", false, Area(498.0 + 14.0, 96.0, 102.0, 20.0)),
    (WELCOME_BOX, Welcome, "Type shundor, then press Space", true, Area(X + 46.0 + 14.0, 295.0, 250.0, 28.0)),
];

pub struct Ui {
    main: MainThreadMarker,
    key: String,
    pub window: Retained<NSWindow>,
    pub canvas: Retained<Canvas>,
    page: Cell<Page>,
    tab: Cell<usize>,
    choices: Cell<Choices>,
    colors: Cell<Colors>,
    listed: Cell<bool>,
    asked: Cell<bool>,
    /// How many picked suggestions are remembered.
    picked: Cell<usize>,
    my: RefCell<MyWords>,
    logo: Option<Retained<NSImage>>,
    buttons: OnceCell<Vec<Retained<Button>>>,
    boxes: OnceCell<Vec<Retained<Box>>>,
    words: OnceCell<(Retained<NSScrollView>, Retained<Table>)>,
    list: OnceCell<Retained<Rows>>,
    /// AppKit does not keep it.
    target: OnceCell<Retained<Target>>,
}

thread_local! {
    static UI: OnceCell<Rc<Ui>> = const { OnceCell::new() };
}

/// For everything macOS calls. Nothing happens before the window is complete.
fn with_ui<T: Default>(f: impl FnOnce(&Ui) -> T) -> T {
    let ui = UI.with(|u| u.get().cloned());
    ui.map(|u| f(&u)).unwrap_or_default()
}

define_class!(
    // SAFETY: NSView is made to be subclassed, and there is no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoPage"]
    pub struct Canvas;

    impl Canvas {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            with_ui(|ui| ui.paint());
        }

        /// The Mac became light or dark.
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            with_ui(|ui| ui.dress());
        }

        /// A click beside the boxes ends the word in them.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _: &NSEvent) {
            if let Some(window) = self.window() {
                window.makeFirstResponder(None);
            }
        }
    }
);

define_class!(
    // SAFETY: NSButton is made to be subclassed, and there is no Drop.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoButton"]
    #[ivars = Control]
    struct Button;

    impl Button {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            with_ui(|ui| ui.paint_button(self));
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn ring_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_ring(&self) {
            let corner = (self.bounds().size.height / 2.0).min(18.0);
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(self.bounds(), corner, corner).fill();
        }
    }
);

define_class!(
    // SAFETY: NSTextField is made to be subclassed, and there is no Drop.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoBox"]
    struct Box;

    impl Box {
        #[unsafe(method(becomeFirstResponder))]
        fn becomes_first(&self) -> bool {
            let yes: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            with_ui(|ui| ui.canvas.setNeedsDisplay(true));
            yes
        }

        #[unsafe(method(textDidEndEditing:))]
        fn ended(&self, news: &NSNotification) {
            let _: () = unsafe { msg_send![super(self), textDidEndEditing: news] };
            with_ui(|ui| ui.canvas.setNeedsDisplay(true));
        }
    }
);

define_class!(
    // SAFETY: NSTableView is made to be subclassed, and there is no Drop.
    #[unsafe(super(NSTableView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoWords"]
    struct Table;

    impl Table {
        #[unsafe(method(drawRow:clipRect:))]
        fn draw_row(&self, row: NSInteger, _: NSRect) {
            let r = self.rectOfRow(row);
            with_ui(|ui| ui.paint_word(row as usize, Area(r.origin.x, r.origin.y, r.size.width, r.size.height), self.selectedRow() == row));
        }

        /// Drawn with the row.
        #[unsafe(method(highlightSelectionInClipRect:))]
        fn highlight(&self, _: NSRect) {}

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            match event.keyCode() {
                51 | 117 => with_ui(|ui| ui.remove_word()),
                36 | 76 => with_ui(|ui| ui.change_word()),
                _ => unsafe { msg_send![super(self), keyDown: event] },
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            let (row, from_right) = (self.rowAtPoint(at), self.bounds().size.width - at.x);
            // Only in the row chosen before: the first click on a row must never remove it.
            if row >= 0 && row == self.selectedRow() && from_right < CHANGE_AT {
                return with_ui(|ui| if from_right > REMOVE_AT + 4.0 { ui.change_word() } else { ui.remove_word() });
            }
            unsafe { msg_send![super(self), mouseDown: event] }
        }
    }
);

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and there is no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoTarget"]
    struct Target;

    impl Target {
        #[unsafe(method(pressed:))]
        fn pressed(&self, sender: &NSControl) {
            with_ui(|ui| ui.command(sender.tag()));
        }

        #[unsafe(method(changeWord:))]
        fn change(&self, _: Option<&AnyObject>) {
            with_ui(|ui| ui.change_word());
        }
    }

    unsafe impl NSObjectProtocol for Target {}

    unsafe impl NSApplicationDelegate for Target {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn ends(&self, _: &NSApplication) -> bool {
            true
        }
    }

    unsafe impl NSWindowDelegate for Target {
        /// Back from System Settings or another app.
        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            with_ui(|ui| ui.look_again());
        }
    }

    unsafe impl NSControlTextEditingDelegate for Target {
        /// Esc in a box.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn key_in_box(&self, _: &NSControl, _: &NSTextView, what: Sel) -> bool {
            what == sel!(cancelOperation:) && with_ui(|ui| ui.stop_changing())
        }
    }

    unsafe impl NSTextFieldDelegate for Target {}

    unsafe impl NSTableViewDelegate for Target {}

    unsafe impl NSTableViewDataSource for Target {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn count(&self, _: &NSTableView) -> NSInteger {
            with_ui(|ui| ui.my.borrow().list.len() as NSInteger)
        }

        /// For VoiceOver. The drawing is in `paint_word`.
        #[unsafe(method_id(tableView:objectValueForTableColumn:row:))]
        fn value(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<AnyObject>> {
            let text = with_ui(|ui| ui.my.borrow().list.get(row as usize).map(|w| {
                format!("{}, {}", w.bangla, if w.typed.is_empty() { "found by its sound" } else { &w.typed })
            }));
            text.map(|text| Retained::into_super(Retained::into_super(NSString::from_str(&text))))
        }
    }
);

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

/// Makes the window without showing it.
pub fn open(main: MainThreadMarker, key: &str, page: Page) -> Rc<Ui> {
    let app = NSApplication::sharedApplication(main);
    app.setMainMenu(Some(&menus(main)));
    let choices = Choices::load(key);
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
    let all = rect(0.0, 0.0, WIDTH, HEIGHT);
    let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), all, style, NSBackingStoreType::Buffered, false) };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&ns("Shobdo"));
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setTitlebarAppearsTransparent(true);
    let canvas: Retained<Canvas> = unsafe { msg_send![Canvas::alloc(main), initWithFrame: all] };
    canvas.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
    window.setContentView(Some(&canvas));
    let ui = Rc::new(Ui {
        main,
        key: key.to_owned(),
        window,
        canvas,
        page: Cell::new(page),
        tab: Cell::new(0),
        choices: Cell::new(choices),
        colors: Cell::new(colors(main, choices.theme)),
        listed: Cell::new(sources::is_enabled()),
        asked: Cell::new(false),
        picked: Cell::new(picks::load(key).len()),
        my: RefCell::new(MyWords::load(key)),
        logo: NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(include_bytes!("../../../../assets/shobdo.ico"))),
        buttons: OnceCell::new(),
        boxes: OnceCell::new(),
        words: OnceCell::new(),
        list: OnceCell::new(),
        target: OnceCell::new(),
    });
    ui.make_controls();
    let first = UI.with(|u| u.set(ui.clone()).is_ok());
    assert!(first, "one window is enough");
    ui.dress();
    ui.fill_list(None); // the table counted its rows before there were any
    ui.go_to(page);
    ui.window.center();
    ui
}

/// Shows the window until the user closes it.
pub fn run(key: &str) {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let ui = open(main, key, if settings::welcomed(key) { Settings } else { Welcome });
    if let Some(target) = ui.target.get() {
        app.setDelegate(Some(ProtocolObject::from_ref(&**target)));
    }
    ui.window.makeKeyAndOrderFront(None);
    #[allow(deprecated)] // the newer way only asks, and macOS may say no
    app.activateIgnoringOtherApps(true);
    app.run();
}

/// Without these, Command + C, V and Q would do nothing.
fn menus(main: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(main);
    let add = |title: &str, items: &[(&str, Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &ns(title));
        for (name, action, key) in items {
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &ns(name), Some(*action), &ns(key)) };
            menu.addItem(&item);
        }
        let item = NSMenuItem::new(main);
        item.setSubmenu(Some(&menu));
        bar.addItem(&item);
    };
    add("Shobdo", &[("Hide Shobdo", sel!(hide:), "h"), ("Quit Shobdo", sel!(terminate:), "q")]);
    add("Edit", &[
        ("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a"),
    ]);
    add("Window", &[("Close", sel!(performClose:), "w"), ("Minimize", sel!(performMiniaturize:), "m")]);
    bar
}

impl Ui {
    // ---- Controls ----------------------------------------------------------

    fn make_controls(&self) {
        let main = self.main;
        let target: Retained<Target> = unsafe { msg_send![Target::alloc(main), init] };
        let mut boxes = Vec::new();
        for (id, _, name, bangla, area) in BOXES {
            let b: Retained<Box> = unsafe { msg_send![Box::alloc(main), initWithFrame: area.rect()] };
            b.setBordered(false);
            b.setDrawsBackground(false);
            b.setFocusRingType(NSFocusRingType::None); // the canvas draws the box
            b.setFont(Some(&if bangla { Font::Bangla } else { Font::Text }.get()));
            b.setAccessibilityLabel(Some(&ns(name)));
            b.setTag(id);
            if let Some(cell) = b.cell() {
                cell.setScrollable(true);
                cell.setWraps(false);
                cell.setSendsActionOnEndEditing(false);
            }
            unsafe {
                b.setTarget(Some(target.as_ref()));
                b.setAction(Some(sel!(pressed:)));
                b.setDelegate(Some(ProtocolObject::from_ref(&*target)));
            }
            boxes.push(b);
        }
        let mut buttons = Vec::new();
        for control in BUTTONS.iter() {
            let (id, _, kind, name, shown, area) = *control;
            let b: Retained<Button> = unsafe { msg_send![super(Button::alloc(main).set_ivars(*control)), initWithFrame: area.rect()] };
            b.setButtonType(match kind {
                Kind::Switch => NSButtonType::Switch,
                Kind::Nav | Kind::Tab | Kind::Option => NSButtonType::PushOnPushOff,
                Kind::Button(_) | Kind::Link => NSButtonType::MomentaryPushIn,
            });
            b.setTitle(&ns(shown));
            b.setBordered(false);
            b.setTag(id);
            b.setAccessibilityLabel(Some(&ns(name)));
            unsafe {
                match kind {
                    Kind::Nav | Kind::Tab | Kind::Option => b.setAccessibilityRole(Some(NSAccessibilityRadioButtonRole)),
                    Kind::Link => b.setAccessibilityRole(Some(NSAccessibilityLinkRole)),
                    _ => {}
                }
                b.setTarget(Some(target.as_ref()));
                b.setAction(Some(sel!(pressed:)));
            }
            buttons.push(b);
        }

        let place = Area(CARD_X + 8.0, 200.0, CARD_WIDTH - 16.0, 264.0);
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(main), place.rect());
        let table: Retained<Table> = unsafe { msg_send![Table::alloc(main), initWithFrame: rect(0.0, 0.0, place.2, place.3)] };
        let column = NSTableColumn::new(main);
        column.setWidth(place.2);
        table.addTableColumn(&column);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::Plain);
        table.setRowHeight(ITEM);
        table.setIntercellSpacing(NSSize::new(0.0, 0.0));
        table.setBackgroundColor(&NSColor::clearColor());
        table.setFocusRingType(NSFocusRingType::None);
        table.setAccessibilityLabel(Some(&ns("My words. Return changes a word, Delete removes it.")));
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(&*target)));
            table.setTarget(Some(target.as_ref()));
            table.setDoubleAction(Some(sel!(changeWord:)));
        }
        scroll.setDocumentView(Some(&table));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);

        // The Tab key follows the order in which they are added: first the pages, then the boxes.
        let (nav, rest) = buttons.split_at(5);
        nav.iter().for_each(|b| self.canvas.addSubview(b));
        boxes.iter().for_each(|b| self.canvas.addSubview(b));
        rest.iter().for_each(|b| self.canvas.addSubview(b));
        self.canvas.addSubview(&scroll);
        let list = Rows::new(main, |_| ());
        self.canvas.addSubview(&list);
        self.window.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        let _ = (self.buttons.set(buttons), self.boxes.set(boxes), self.words.set((scroll, table)), self.list.set(list), self.target.set(target));
    }

    fn field(&self, id: isize) -> Option<&Box> {
        self.boxes.get()?.iter().find(|b| b.tag() == id).map(|b| &**b)
    }

    /// Shows what belongs to the page, in its present state.
    fn show_controls(&self) {
        let (page, c, listed) = (self.page.get(), self.choices.get(), self.listed.get());
        let on = [
            FIRST_NAV + page as isize,
            FIRST_TAB + self.tab.get() as isize,
            if c.exact_first { EXACT_SPELLING } else { BEST_GUESS },
            if c.number_keys { NUMBER_KEYS } else { 0 },
            if c.turn { KEY_TURN } else { 0 },
            if c.large_list { LARGE } else { COMPACT },
            match c.theme {
                Theme::Windows => THEME_MAC,
                Theme::Light => THEME_LIGHT,
                Theme::Dark => THEME_DARK,
            },
            if c.remember { REMEMBER } else { 0 },
        ];
        for b in self.buttons.get().into_iter().flatten() {
            let (id, on_page, ..) = *b.ivars();
            let hidden = match id {
                ADD_KEYBOARD => listed || page == Welcome,
                WELCOME_ADD => page != Welcome || listed,
                UNDO => page != Words || !self.my.borrow().can_undo(),
                FORGET => page != Words || self.picked.get() == 0,
                _ => on_page.is_some_and(|p| p != page),
            };
            b.setHidden(hidden);
            b.setState(if on.contains(&id) { NSControlStateValueOn } else { NSControlStateValueOff });
            if id == ADD {
                let title = if self.my.borrow().changing.is_some() { "Save" } else { "Add" };
                b.setTitle(&ns(title));
                b.setAccessibilityLabel(Some(&ns(title)));
            }
            NSView::setNeedsDisplay(b, true);
        }
        for (b, (_, on_page, ..)) in self.boxes.get().into_iter().flatten().zip(BOXES) {
            b.setHidden(on_page != page);
        }
        if let Some((scroll, table)) = self.words.get() {
            scroll.setHidden(page != Words);
            NSView::setNeedsDisplay(table, true);
        }
        if let Some(list) = self.list.get() {
            let top = match page { Settings => Some(62.0), Welcome => Some(280.0), _ => None };
            list.setHidden(top.is_none());
            let mut words = ["সুন্দর", "শুন্দর", "সুন্দরী", "shundor"];
            if c.exact_first {
                words.swap(0, 1);
            }
            let rows = words.iter().enumerate().map(|(i, w)| Row {
                number: match (c.number_keys, i) { (false, _) => 0, (_, 3) => 5, _ => i + 1 },
                index: i, text: w.to_string(), selected: i == 0,
            }).collect();
            let size = list.set(rows, (1, 1), c.large_list);
            let width = size.width.max(if c.large_list { 205.0 } else { 164.0 });
            list.setFrame(rect(RIGHT - width, top.unwrap_or(0.0), width, size.height));
        }
        self.canvas.setAccessibilityLabel(Some(&ns(&self.read_aloud())));
        self.canvas.setNeedsDisplay(true);
    }

    pub fn go_to(&self, page: Page) {
        self.page.set(page);
        self.window.makeFirstResponder(None);
        self.show_controls();
        let first = match page { Settings => TRY_BOX, Words => BANGLA_BOX, Welcome => WELCOME_BOX, _ => 0 };
        self.focus(first);
    }

    pub fn open_tab(&self, tab: usize) {
        self.tab.set(tab);
        self.show_controls();
    }

    fn focus(&self, id: isize) {
        if let Some(b) = self.field(id) {
            self.window.makeFirstResponder(Some(b));
        }
    }

    /// The colours, also after a change of the whole Mac.
    fn dress(&self) {
        let theme = self.choices.get().theme;
        let name = match theme {
            Theme::Windows => None,
            Theme::Light => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }),
            Theme::Dark => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }),
        };
        let c = colors(self.main, theme);
        let changed = self.colors.replace(c) != c;
        // Setting it calls us again, so only when it is different.
        if self.window.appearance().map(|a| a.name()) != name.as_ref().map(|a| a.name()) {
            self.window.setAppearance(name.as_deref());
        }
        self.window.setBackgroundColor(Some(&color(c.page)));
        for b in self.boxes.get().into_iter().flatten() {
            b.setTextColor(Some(&color(c.word)));
        }
        if let Some(list) = self.list.get() {
            list.set_colors(c);
        }
        if changed {
            self.show_controls();
        }
    }

    /// Other programs may have changed something: System Settings, or the keyboard itself.
    fn look_again(&self) {
        self.listed.set(sources::is_enabled());
        self.picked.set(picks::load(&self.key).len());
        self.show_controls();
    }

    // ---- What a button does ------------------------------------------------

    fn command(&self, id: isize) {
        match id {
            BEST_GUESS | EXACT_SPELLING => self.choose(|c| c.exact_first = id == EXACT_SPELLING),
            NUMBER_KEYS => self.choose(|c| c.number_keys = !c.number_keys),
            KEY_TURN => self.choose(|c| c.turn = !c.turn),
            COMPACT | LARGE => self.choose(|c| c.large_list = id == LARGE),
            THEME_MAC => self.choose(|c| c.theme = Theme::Windows),
            THEME_LIGHT => self.choose(|c| c.theme = Theme::Light),
            THEME_DARK => self.choose(|c| c.theme = Theme::Dark),
            REMEMBER => self.choose(|c| c.remember = !c.remember),
            FORGET => self.forget_picks(),
            ADD | BANGLA_BOX | TYPED_BOX => self.add_word(),
            UNDO => {
                let place = self.my.borrow_mut().undo();
                self.fill_list(place);
            }
            LOAD => self.load_file(),
            SAVE => self.save_file(),
            LICENCES => {
                let file = objc2_foundation::NSBundle::mainBundle().pathForResource_ofType(Some(&ns("Licences")), Some(&ns("txt")));
                if let Some(file) = file {
                    NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&file));
                }
            }
            FEEDBACK => visit(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new/choose")),
            START => {
                settings::set_welcomed(&self.key);
                self.go_to(Settings);
            }
            ADD_KEYBOARD | WELCOME_ADD => {
                // macOS opens System Settings and asks "Allow Shobdo to enable Shobdo?". If that led nowhere, open the page where it can be done by hand.
                if self.asked.replace(true) || !sources::enable() {
                    visit("x-apple.systempreferences:com.apple.Keyboard-Settings.extension");
                }
                self.look_again();
            }
            _ if (FIRST_NAV..FIRST_NAV + 4).contains(&id) => self.go_to([Settings, Words, Guide, About][(id - FIRST_NAV) as usize]),
            _ if (FIRST_TAB..FIRST_TAB + guide::TABS.len() as isize).contains(&id) => self.open_tab((id - FIRST_TAB) as usize),
            _ => {}
        }
    }

    fn choose(&self, change: impl FnOnce(&mut Choices)) {
        let mut choices = self.choices.get();
        change(&mut choices);
        if choices.save(&self.key).is_ok() {
            self.choices.set(choices);
        } else {
            self.tell("Your Mac did not let Shobdo save this choice.", "");
        }
        self.dress();
        self.show_controls();
    }

    /// Presses the buttons of "My words" as a person does, and says what went wrong.
    #[allow(dead_code)] // for `examples/look.rs`
    pub fn try_words(&self) -> Result<(), String> {
        let press = |id| self.buttons.get().into_iter().flatten().filter(|b| b.tag() == id).for_each(|b| unsafe { b.performClick(None) });
        let rows = || self.words.get().map_or(0, |(_, table)| table.numberOfRows());
        let is = |what: &str, good: bool| if good { Ok(()) } else { Err(format!("{what}: {} rows, {:?}", rows(), self.my.borrow().news())) };
        press(FIRST_NAV + 1);
        let before = rows();
        is("the words are shown", self.page.get() == Words && before > 0 && before as usize == self.my.borrow().list.len())?;
        self.set_boxes("tst", "পরীক্ষা");
        press(ADD);
        is("add", rows() == before + 1 && self.selected().is_some())?;
        self.change_word();
        is("change", self.field(TYPED_BOX).is_some_and(|b| b.stringValue().to_string() == "tst"))?;
        self.set_boxes("tst", "পরীক্ষাগার");
        press(ADD);
        is("save", rows() == before + 1 && self.my.borrow().list.iter().any(|w| w.bangla == "পরীক্ষাগার"))?;
        self.remove_word();
        is("remove", rows() == before)?;
        press(UNDO);
        is("undo", rows() == before + 1)?;
        self.remove_word();
        is("remove again", rows() == before)?;
        let exact = self.choices.get().exact_first;
        press(FIRST_NAV);
        press(if exact { BEST_GUESS } else { EXACT_SPELLING });
        is("a choice is saved", Choices::load(&self.key).exact_first != exact)?;
        press(if exact { EXACT_SPELLING } else { BEST_GUESS });
        is("and changed back", Choices::load(&self.key).exact_first == exact)
    }

    #[allow(dead_code)] // for pictures
    pub fn look(&self, theme: Theme) {
        self.choose(|c| c.theme = theme);
    }

    fn tell(&self, what: &str, more: &str) {
        let alert = NSAlert::new(self.main);
        alert.setMessageText(&ns(what));
        alert.setInformativeText(&ns(more));
        alert.runModal();
    }

    fn forget_picks(&self) {
        let alert = NSAlert::new(self.main);
        alert.setMessageText(&ns("Forget every suggestion you picked?"));
        alert.setInformativeText(&ns("Your own words stay."));
        alert.addButtonWithTitle(&ns("Forget"));
        alert.addButtonWithTitle(&ns("Cancel"));
        if alert.runModal() == NSAlertFirstButtonReturn {
            let done = picks::forget(&self.key).is_ok();
            self.my.borrow_mut().tell(if done { "Shobdo forgot your picks." } else { "Your Mac did not let Shobdo forget them." });
            self.look_again();
        }
    }

    // ---- My words ----------------------------------------------------------

    fn fill_list(&self, select: Option<usize>) {
        if let Some((_, table)) = self.words.get() {
            table.reloadData();
            match select {
                Some(i) => {
                    table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(i), false);
                    table.scrollRowToVisible(i as NSInteger);
                }
                None => unsafe { table.deselectAll(None) },
            }
        }
        self.show_controls();
    }

    fn set_boxes(&self, typed: &str, bangla: &str) {
        for (id, text) in [(BANGLA_BOX, bangla), (TYPED_BOX, typed)] {
            if let Some(b) = self.field(id) {
                b.setStringValue(&ns(text));
            }
        }
    }

    fn add_word(&self) {
        // A word that is still being typed belongs to the text, too.
        self.window.makeFirstResponder(None);
        let read = |id| self.field(id).map(|b| b.stringValue().to_string()).unwrap_or_default();
        let added = self.my.borrow_mut().add(&read(TYPED_BOX), &read(BANGLA_BOX));
        match added {
            Ok(place) => {
                self.set_boxes("", "");
                self.fill_list(Some(place));
                self.focus(BANGLA_BOX);
            }
            Err(field) => {
                self.show_controls();
                self.focus(if field == Field::Bangla { BANGLA_BOX } else { TYPED_BOX });
            }
        }
    }

    fn selected(&self) -> Option<usize> {
        usize::try_from(self.words.get()?.1.selectedRow()).ok()
    }

    fn change_word(&self) {
        let word = self.selected().and_then(|i| self.my.borrow_mut().change(i));
        if let Some(word) = word {
            self.set_boxes(&word.typed, &word.bangla);
            self.show_controls();
            self.focus(BANGLA_BOX);
        }
    }

    fn remove_word(&self) {
        let Some(i) = self.selected() else { return };
        let left = {
            let mut my = self.my.borrow_mut();
            if my.changing.is_some() {
                self.set_boxes("", "");
            }
            my.remove(i);
            my.list.len()
        };
        self.fill_list((left > 0).then(|| i.min(left.saturating_sub(1))));
    }

    fn stop_changing(&self) -> bool {
        let changing = self.my.borrow().changing.is_some();
        if changing {
            self.my.borrow_mut().stop_changing();
            self.set_boxes("", "");
            self.show_controls();
        }
        changing
    }

    fn load_file(&self) {
        let ask = NSOpenPanel::openPanel(self.main);
        if ask.runModal() == NSModalResponseOK {
            if let Some(path) = ask.URL().and_then(|u| u.path()) {
                self.my.borrow_mut().load_file(path.to_string().as_ref());
                self.fill_list(None);
            }
        }
    }

    fn save_file(&self) {
        let ask = NSSavePanel::savePanel(self.main);
        ask.setNameFieldStringValue(&ns("Shobdo words.txt"));
        if ask.runModal() == NSModalResponseOK {
            if let Some(path) = ask.URL().and_then(|u| u.path()) {
                self.my.borrow_mut().save_file(path.to_string().as_ref());
                self.show_controls();
            }
        }
    }

    // ---- Drawing -----------------------------------------------------------

    fn high_contrast(&self) -> bool {
        let c = self.colors.get();
        c.soft == c.word
    }

    fn is_dark(&self) -> bool {
        self.colors.get().is_dark()
    }

    fn card(&self, x: f64, y: f64, width: f64, height: f64) {
        let (area, c) = (Area(x, y, width, height), self.colors.get());
        if self.is_dark() || self.high_contrast() {
            round(area, 18.0, c.back);
        } else {
            raised(area, 18.0, c.back, 14.0);
        }
        if self.high_contrast() {
            outline(area, 18.0, c.edge, 1.0);
        }
    }

    /// Something sunk into a card: a box, the back of a choice, a key.
    fn well(&self, area: Area, corner: f64) {
        let c = self.colors.get();
        round(area, corner, c.page);
        if self.high_contrast() {
            outline(area, corner, c.edge, 1.0);
        }
    }

    /// The text itself is a little smaller than its box.
    fn input(&self, id: isize) {
        let Some((_, _, _, _, Area(x, y, width, height))) = BOXES.iter().copied().find(|b| b.0 == id) else { return };
        let (area, c) = (Area(x - 14.0, y - (46.0 - height) / 2.0, width + 28.0, 46.0), self.colors.get());
        self.well(area, 14.0);
        if self.field(id).is_some_and(|b| b.currentEditor().is_some()) {
            round(area, 14.0, c.back);
            outline(area, 14.0, c.line, 2.0);
        }
    }

    fn paint(&self) {
        let c = self.colors.get();
        color(c.page).setFill();
        NSBezierPath::fillRect(rect(0.0, 0.0, WIDTH, HEIGHT));
        let text = |words: &str, font, ink, x: f64, y: f64, width: f64, height: f64| write(words, font, ink, Area(x, y, width, height), Side::Left);
        let title = |words: &str| text(words, Font::Title, c.word, CARD_X + 4.0, 4.0, 500.0, 34.0);

        if let Some(logo) = &self.logo {
            picture(logo, Area(RAIL, 3.0, 38.0, 38.0));
        }
        text("শব্দ", Font::Brand, c.word, RAIL + 50.0, 3.0, 90.0, 38.0);
        if self.page.get() != Welcome {
            let (state, y) = if self.listed.get() { ("Shobdo is one of your keyboards.", 580.0) } else { ("Shobdo is not one of your keyboards yet.", 556.0) };
            wrap(state, Font::Small, c.soft, RAIL, y, 124.0);
        }

        match self.page.get() {
            Settings => {
                title("Settings");
                self.card(CARD_X, 50.0, CARD_WIDTH, 176.0);
                self.input(TRY_BOX);
                wrap(BOXES[0].2, Font::Small, c.soft, X + 4.0, 122.0, 270.0);

                self.card(CARD_X, 238.0, CARD_WIDTH, 190.0);
                text("Typing", Font::Strong, c.word, X, 252.0, 200.0, 22.0);
                text("Space puts in", Font::Text, c.word, X, 281.0, 200.0, 36.0);
                text("Keys 1 to 5 choose a suggestion", Font::Text, c.word, X, 327.0, 300.0, 20.0);
                text("Turn off to type digits right after a word", Font::Small, c.soft, X, 347.0, 300.0, 20.0);
                text("Control + Shift + Space turns selected letters into Bangla", Font::Text, c.word, X, 373.0, 440.0, 20.0);
                text("For words you typed in English by mistake", Font::Small, c.soft, X, 393.0, 330.0, 20.0);

                self.card(CARD_X, 440.0, CARD_WIDTH, 144.0);
                text("Look", Font::Strong, c.word, X, 454.0, 200.0, 22.0);
                text("Suggestion list", Font::Text, c.word, X, 483.0, 200.0, 36.0);
                text("Colours", Font::Text, c.word, X, 529.0, 200.0, 36.0);
                for (x, y) in [(485.0, 284.0), (543.0, 486.0), (457.0, 532.0)] {
                    self.well(Area(x - 3.0, y - 3.0, RIGHT - x + 3.0, 36.0), 18.0);
                }
            }
            Words => {
                title("My words");
                self.card(CARD_X, 50.0, CARD_WIDTH, 130.0);
                text("Bangla word or phrase", Font::Small, c.soft, X, 60.0, 290.0, 20.0);
                text("You type", Font::Small, c.soft, 498.0, 60.0, 130.0, 20.0);
                self.input(BANGLA_BOX);
                self.input(TYPED_BOX);
                let my = self.my.borrow();
                match my.problem {
                    Some(problem) => text(problem, Font::Strong, c.word, X, 144.0, 508.0, 24.0),
                    None => text(HINT, Font::Small, c.soft, X, 144.0, 508.0, 24.0),
                }
                self.card(CARD_X, 192.0, CARD_WIDTH, 280.0);
                if my.list.is_empty() {
                    write("Names, places and short forms you add will appear here.", Font::Text, c.soft, Area(CARD_X, 192.0, CARD_WIDTH, 280.0), Side::Center);
                }
                text(&my.news(), Font::Text, c.soft, CARD_X + 4.0, 490.0, 240.0, 36.0);
                self.card(CARD_X, 540.0, CARD_WIDTH, 56.0);
                text("Remember the suggestions I pick", Font::Text, c.word, X, 549.0, 360.0, 20.0);
                text("Never the ones picked in web browsers", Font::Small, c.soft, X, 568.0, 360.0, 20.0);
            }
            Guide => {
                title("Guide");
                self.guide(guide::TABS[self.tab.get()].1, true);
            }
            About => {
                title("About");
                self.card(CARD_X, 50.0, CARD_WIDTH, 140.0);
                if let Some(logo) = &self.logo {
                    picture(logo, Area(X + 4.0, 74.0, 92.0, 92.0));
                }
                text("শব্দ", Font::Name, c.word, X + 116.0, 74.0, 300.0, 50.0);
                text("লেখো নিজের মতো", Font::Bangla, c.soft, X + 116.0, 126.0, 300.0, 30.0);
                self.card(CARD_X, 202.0, CARD_WIDTH, 72.0);
                wrap(PRIVACY, Font::Text, c.word, X, 218.0, 508.0);
                self.card(CARD_X, 286.0, CARD_WIDTH, 132.0);
                text("Thanks to", Font::Strong, c.word, X, 300.0, 300.0, 22.0);
                wrap(THANKS, Font::Text, c.word, X, 326.0, 508.0);
                self.card(CARD_X, 430.0, CARD_WIDTH, 66.0);
                text("Tell us about a problem, a missing word or an idea", Font::Text, c.word, X, 438.0, 500.0, 20.0);
                text("Opens in your browser. Shobdo itself sends nothing.", Font::Small, c.soft, X + 118.0, 457.0, 390.0, 20.0);
                let version = env!("CARGO_PKG_VERSION");
                text(&format!("Version {} for Mac", version.strip_suffix(".0").unwrap_or(version)), Font::Small, c.soft, CARD_X + 4.0, 506.0, 300.0, 32.0);
            }
            Welcome => {
                title("Write Bangla your own way");
                let step = |n: &str, y: f64, name: &str, more: &str| {
                    self.circle(n, X, y, 32.0);
                    text(name, Font::Strong, c.word, X + 46.0, y - 3.0, 330.0, 20.0);
                    text(more, Font::Small, c.soft, X + 46.0, y + 16.0, 330.0, 20.0);
                };
                self.card(CARD_X, 50.0, CARD_WIDTH, 70.0);
                step("1", 69.0, "Add Shobdo to your keyboards", "System Settings opens. Click Allow there.");
                if self.listed.get() {
                    write("Added", Font::Strong, c.line, Area(X, 50.0, RIGHT - X, 70.0), Side::Right);
                }
                self.card(CARD_X, 132.0, CARD_WIDTH, 70.0);
                step("2", 151.0, "Choose Shobdo at the top of the screen", "Or press the Globe key. Again for English.");
                let wide = width("Globe", Font::Small) + 18.0;
                self.keys(&["Globe"], RIGHT - wide, 153.0, false);
                self.card(CARD_X, 214.0, CARD_WIDTH, 224.0);
                step("3", 234.0, "Type “shundor”, then press Space", "Tab moves down the list. Number 5 keeps the English.");
                self.input(WELCOME_BOX);
            }
        }
    }

    fn circle(&self, number: &str, x: f64, y: f64, size: f64) {
        let c = self.colors.get();
        round(Area(x, y, size, size), size / 2.0, c.chosen_back);
        write(number, Font::Step, c.line, Area(x, y, size, size), Side::Center);
    }

    /// Small raised labels, one after another. Returns where the last one ends.
    fn keys(&self, keys: &[&str], x: f64, y: f64, typed: bool) -> f64 {
        let (mut left, c, font) = (x, self.colors.get(), if typed { Font::Code } else { Font::Small });
        for key in keys {
            let area = Area(left, y, width(key, font) + 18.0, 28.0);
            self.well(area, 9.0);
            write(key, font, if typed { c.line } else { c.word }, area, Side::Center);
            left += area.2 + 5.0;
        }
        left - 5.0
    }

    /// Draws the cards and returns where the last one ends. A test checks that every page fits.
    pub fn guide(&self, cards: &[Card], draw: bool) -> f64 {
        let c = self.colors.get();
        let mut y = GUIDE_TOP;
        for card in cards {
            match card {
                Card::Letters(heading, letters) => {
                    const TILE: f64 = 56.0;
                    let height = 42.0 + letters.len().div_ceil(TILES) as f64 * (TILE + 5.0) + 9.0;
                    if draw {
                        self.card(CARD_X, y, CARD_WIDTH, height);
                        write(heading, Font::Strong, c.word, Area(X, y + 12.0, 300.0, 22.0), Side::Left);
                        for (i, (letter, typed)) in letters.iter().enumerate() {
                            let (column, row) = ((i % TILES) as f64, (i / TILES) as f64);
                            let tile = Area(X + column * 47.0 - 3.0, y + 42.0 + row * (TILE + 5.0), 42.0, TILE);
                            self.well(tile, 12.0);
                            write(letter, Font::Letter, c.word, Area(tile.0, tile.1 + 2.0, tile.2, 32.0), Side::Center);
                            write(typed, Font::Code, c.line, Area(tile.0, tile.1 + 34.0, tile.2, 16.0), Side::Center);
                        }
                    }
                    y += height + 12.0;
                }
                Card::Rows(heading, first, look, rows) => {
                    let first = *first as f64;
                    let (left, wide) = (X + first + 14.0, RIGHT - X - first - 14.0);
                    let heights: Vec<f64> = rows.iter().map(|(_, says)| wrapped_height(says, Font::Text, wide).max(28.0)).collect();
                    let height = 40.0 + heights.iter().map(|h| h + 5.0).sum::<f64>() + 7.0;
                    if draw {
                        self.card(CARD_X, y, CARD_WIDTH, height);
                        write(heading, Font::Strong, c.word, Area(X, y + 12.0, 300.0, 22.0), Side::Left);
                        let mut row_y = y + 40.0;
                        for ((what, says), height) in rows.iter().zip(heights) {
                            let mut left = left;
                            match look {
                                Look::Steps => self.circle(what, X, row_y + (height - 26.0) / 2.0, 26.0),
                                Look::Plain => write(what, Font::Text, c.soft, Area(X, row_y, first, 28.0), Side::Left),
                                Look::Keys | Look::Typed => {
                                    let end = self.keys(&what.split(' ').collect::<Vec<_>>(), X, row_y, *look == Look::Typed);
                                    left = left.max(end + 14.0); // many keys need more room
                                }
                            }
                            let real = wrapped_height(says, Font::Text, wide);
                            wrap(says, Font::Text, c.word, left, row_y + (height - real) / 2.0, wide);
                            row_y += height + 5.0;
                        }
                    }
                    y += height + 12.0;
                }
            }
        }
        y - 12.0
    }

    fn paint_button(&self, b: &Button) {
        let (id, _, kind, _, shown, _) = *b.ivars();
        let (size, c, on, down) = (b.bounds().size, self.colors.get(), b.state() == NSControlStateValueOn, b.isHighlighted());
        let (all, pill) = (Area(0.0, 0.0, size.width, size.height), size.height / 2.0);
        match kind {
            Kind::Nav | Kind::Tab => {
                let font = match (kind == Kind::Tab, on) { (true, true) => Font::Strong, (true, false) => Font::Text, (false, true) => Font::NavOn, (false, false) => Font::Nav };
                write(shown, font, if on || down { c.word } else { c.soft }, Area(8.0, 0.0, size.width, size.height), Side::Left);
                if on {
                    // Its own matra, exactly as wide as the word.
                    round(Area(8.0, size.height / 2.0 - 15.0, width(shown, font), 3.0), 1.5, c.line);
                }
            }
            Kind::Option => {
                if on && (self.is_dark() || self.high_contrast()) {
                    round(all, pill, c.chosen_back);
                } else if on {
                    raised(Area(2.0, 1.0, size.width - 4.0, size.height - 3.0), pill - 1.0, c.back, 4.0);
                }
                write(shown, if on { Font::Strong } else { Font::Text }, if on || down { c.line } else { c.word }, all, Side::Center);
            }
            Kind::Switch => {
                let track = Area(size.width - 46.0, (size.height - 26.0) / 2.0, 44.0, 26.0);
                round(track, 13.0, if on { c.line } else { c.page });
                if !on {
                    outline(track, 13.0, c.soft, 1.0);
                }
                let x = if on { track.0 + 22.0 } else { track.0 + 4.0 };
                round(Area(x, track.1 + 4.0, 18.0, 18.0), 9.0, if on { c.back } else { c.soft });
            }
            Kind::Button(main) => {
                round(all, pill, if main { c.line } else { c.back });
                if self.high_contrast() || down && !main {
                    outline(all, pill, c.line, 1.0);
                }
                let title = if id == ADD { b.title().to_string() } else { shown.to_owned() };
                write(&title, if main { Font::Strong } else { Font::Text }, if main { c.back } else { c.word }, all, Side::Center);
            }
            Kind::Link => {
                write(shown, Font::Strong, c.line, all, Side::Left);
                if down {
                    round(Area(0.0, size.height / 2.0 + 9.0, width(shown, Font::Strong), 1.0), 0.0, c.line);
                }
            }
        }
    }

    fn paint_word(&self, row: usize, r: Area, chosen: bool) {
        let (c, my) = (self.colors.get(), self.my.borrow());
        let Some(word) = my.list.get(row) else { return };
        if chosen {
            round(r, 14.0, c.chosen_back);
        }
        let (ink, right) = (if chosen { c.chosen_word } else { c.word }, r.0 + r.2);
        let typed_at = right - 250.0;
        write(&word.bangla, Font::Bangla, ink, Area(r.0 + 14.0, r.1, typed_at - 10.0 - r.0 - 14.0, r.3), Side::Left);
        let (typed, ink) = if word.typed.is_empty() { ("by sound", c.soft) } else { (word.typed.as_str(), ink) };
        write(typed, Font::Text, ink, Area(typed_at, r.1, 100.0, r.3), Side::Left);
        if chosen {
            write("Change", Font::Strong, c.line, Area(right - CHANGE_AT, r.1, 60.0, r.3), Side::Left);
            write("Remove", Font::Strong, c.line, Area(right - REMOVE_AT, r.1, 70.0, r.3), Side::Left);
        }
    }

    /// The painted text of the page, for VoiceOver.
    fn read_aloud(&self) -> String {
        match self.page.get() {
            Settings => "Settings".into(),
            Words => {
                let my = self.my.borrow();
                format!("My words. {}. {}", my.problem.unwrap_or(HINT), my.news())
            }
            Guide => guide::read_aloud(guide::TABS[self.tab.get()].1),
            About => format!("{PRIVACY} Thanks to {THANKS}"),
            Welcome => "1. Add Shobdo to your keyboards. System Settings opens. Click Allow there. 2. Choose Shobdo at the top of the screen. 3. Type shundor, then press Space.".into(),
        }
    }
}

const PRIVACY: &str = "Shobdo works without the internet. It sends nothing. Your own words, the suggestions you pick and your settings stay on this Mac.";
const THANKS: &str = "Avro Keyboard, whose spelling rules Shobdo follows, and riti from OpenBangla, which finds many of the suggestions.";

/// macOS opens the page. Shobdo adds nothing about the user or the Mac to the address.
fn visit(address: &str) {
    if let Some(page) = NSURL::URLWithString(&ns(address)) {
        NSWorkspace::sharedWorkspace().openURL(&page);
    }
}

/// A picture of the window with twice as many pixels, as on the screens of most Macs.
#[allow(dead_code)]
pub fn png(view: &NSView) -> Vec<u8> {
    view.layoutSubtreeIfNeeded();
    let size = view.bounds().size;
    let picture = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), size.width as isize * 2, size.height as isize * 2, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
    }.expect("a picture");
    picture.setSize(size);
    view.cacheDisplayInRect_toBitmapImageRep(rect(0.0, 0.0, size.width, size.height), &picture);
    unsafe { picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new()) }.expect("a file").to_vec()
}
