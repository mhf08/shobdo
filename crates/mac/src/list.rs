//! The suggestion list: a small window that never takes the focus. It looks like the one on Windows
//! (`crates/keyboard/src/list_window.rs`): the chosen word hangs from its own matra, in colour.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use mac::place::{beside, screen_of, Area};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use session::Row;
use settings::{Choices, Colors, Theme, DARK, LIGHT};

// Sizes in points.
const ROW: f64 = 28.0;
const BASELINE: f64 = 20.0; // of the word, from the top of its row
const EDGE: f64 = 5.0;
const CORNER: f64 = 9.0;
const NUMBER_X: f64 = 14.0;
const WORD_X: f64 = 33.0;
/// Right of the words: room for the red dot.
const DOT: f64 = 27.0;
const WORD_SIZE: f64 = 18.0;
const FOOTER: f64 = 16.0;

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontGetGlyphsForCharacters(font: *const c_void, letters: *const u16, glyphs: *mut u16, count: isize) -> bool;
    fn CTFontGetBoundingRectsForGlyphs(font: *const c_void, direction: u32, glyphs: *const u16, each: *mut NSRect, count: isize) -> NSRect;
}

pub struct Font {
    font: Retained<NSFont>,
}

impl Font {
    fn width(&self, text: &str) -> f64 {
        unsafe { NSString::from_str(text).sizeWithAttributes(Some(&self.with(None))) }.width.ceil()
    }

    fn with(&self, color: Option<&NSColor>) -> Retained<NSDictionary<NSString, AnyObject>> {
        unsafe {
            match color {
                Some(color) => NSDictionary::from_slices(&[NSFontAttributeName, NSForegroundColorAttributeName], &[self.font.as_ref() as &AnyObject, color.as_ref()]),
                None => NSDictionary::from_slices(&[NSFontAttributeName], &[self.font.as_ref() as &AnyObject]),
            }
        }
    }
}

pub struct Fonts {
    scale: f64,
    word: Font,
    english: Font,
    number: Font,
    chosen_number: Font,
    /// From the baseline up to the top of the matra.
    matra: f64,
}

impl Fonts {
    fn new(scale: f64) -> Fonts {
        let plain = |size: f64| Font { font: NSFont::systemFontOfSize(size * scale) };
        let bangla = NSFont::fontWithName_size(&NSString::from_str("KohinoorBangla-Regular"), WORD_SIZE * scale);
        let word = bangla.map_or_else(|| plain(WORD_SIZE), |font| Font { font });
        // The letter ব ends at its matra.
        let (letter, mut glyph) = ('ব' as u16, 0u16);
        let font = Retained::as_ptr(&word.font).cast::<c_void>(); // an NSFont is a CTFont, too
        let top = unsafe {
            CTFontGetGlyphsForCharacters(font, &letter, &mut glyph, 1).then(|| {
                let shape = CTFontGetBoundingRectsForGlyphs(font, 0, &glyph, std::ptr::null_mut(), 1);
                shape.origin.y + shape.size.height
            })
        };
        let matra = top.filter(|t| *t > 0.0).unwrap_or(WORD_SIZE * scale * 0.7);
        let chosen_number = Font { font: NSFont::boldSystemFontOfSize(12.0 * scale) };
        Fonts { scale, word, english: plain(14.0), number: plain(12.0), chosen_number, matra }
    }

    fn of(&self, row: &Row) -> &Font {
        if row.text.is_ascii() { &self.english } else { &self.word }
    }
}

pub struct State {
    rows: RefCell<Vec<Row>>,
    pages: Cell<(usize, usize)>,
    fonts: RefCell<Rc<Fonts>>,
    colors: Cell<Colors>,
    on_pick: Rc<dyn Fn(usize)>,
}

define_class!(
    // SAFETY: NSView is made to be subclassed, and there is no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShobdoList"]
    #[ivars = State]
    pub struct Rows;

    impl Rows {
        /// Count from the top, as on Windows.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        /// Our program is never the active one. The first click must count all the same.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _: &NSEvent) {
            mac::tell!("mouse down on the list");
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            crate::guard(|| self.click(self.convertPoint_fromView(event.locationInWindow(), None)));
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            crate::guard(|| self.draw());
        }
    }
);

pub fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub fn color(c: settings::COLORREF) -> Retained<NSColor> {
    let part = |shift: u32| (c.0 >> shift & 0xFF) as f64 / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(0), part(8), part(16), 1.0)
}

/// Without number keys there are no numbers to leave room for.
fn word_x(rows: &[Row]) -> f64 {
    if rows.iter().any(|r| r.number > 0) { WORD_X } else { NUMBER_X }
}

impl Rows {
    pub fn new(main: MainThreadMarker, on_pick: impl Fn(usize) + 'static) -> Retained<Rows> {
        let state = State {
            rows: RefCell::default(),
            pages: Cell::new((1, 1)),
            fonts: RefCell::new(Rc::new(Fonts::new(1.0))),
            colors: Cell::new(LIGHT),
            on_pick: Rc::new(on_pick),
        };
        unsafe { msg_send![super(Rows::alloc(main).set_ivars(state)), initWithFrame: rect(0.0, 0.0, 1.0, 1.0)] }
    }

    /// Takes new rows and says how large they are.
    pub fn set(&self, rows: Vec<Row>, pages: (usize, usize), large: bool) -> NSSize {
        let s = self.ivars();
        let scale = if large { 1.25 } else { 1.0 };
        if s.fonts.borrow().scale != scale {
            s.fonts.replace(Rc::new(Fonts::new(scale)));
        }
        let fonts = s.fonts.borrow().clone();
        let widest = rows.iter().map(|r| fonts.of(r).width(&r.text)).fold(0.0, f64::max);
        let width = (widest + (word_x(&rows) + DOT) * scale).clamp(134.0 * scale, 520.0 * scale);
        let height = (ROW * rows.len() as f64 + 2.0 * EDGE + if pages.1 > 1 { FOOTER } else { 0.0 }) * scale;
        s.rows.replace(rows);
        s.pages.set(pages);
        self.setNeedsDisplay(true);
        NSSize::new(width.ceil(), height)
    }

    pub fn set_colors(&self, colors: Colors) {
        self.ivars().colors.set(colors);
        self.setNeedsDisplay(true);
    }

    fn click(&self, at: NSPoint) {
        let s = self.ivars();
        let scale = s.fonts.borrow().scale;
        let (y, inside) = (at.y - EDGE * scale, at.x >= 0.0 && at.x <= self.bounds().size.width);
        let index = (inside && y >= 0.0).then(|| s.rows.borrow().get((y / (ROW * scale)) as usize).map(|r| r.index)).flatten();
        mac::tell!("mouse up on the list at {at:?}, suggestion {index:?}");
        if let Some(index) = index {
            let pick = s.on_pick.clone();
            pick(index);
        }
    }

    fn draw(&self) {
        let s = self.ivars();
        let (rows, fonts, c) = (s.rows.borrow(), s.fonts.borrow().clone(), s.colors.get());
        let (all, px) = (self.bounds().size, |points: f64| points * fonts.scale);
        let fill = |area: NSRect, corner: f64, with: settings::COLORREF| {
            color(with).setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, corner, corner).fill();
        };
        // Without other wishes, macOS puts the baseline at the given point.
        let write = |text: &str, font: &Font, with: settings::COLORREF, x: f64, baseline: f64| unsafe {
            NSString::from_str(text).drawWithRect_options_attributes_context(rect(x, baseline, 0.0, 0.0), NSStringDrawingOptions::empty(), Some(&font.with(Some(&color(with)))), None);
        };

        fill(rect(0.0, 0.0, all.width, all.height), px(CORNER + EDGE), c.edge);
        fill(rect(1.0, 1.0, all.width - 2.0, all.height - 2.0), px(CORNER + EDGE) - 1.0, c.back);
        let left = px(word_x(&rows));
        let mut top = px(EDGE);
        for row in rows.iter() {
            let (font, baseline) = (fonts.of(row), (top + px(BASELINE)).round());
            let (mut number, mut soft, mut word) = (&fonts.number, c.soft, if row.text.is_ascii() { c.soft } else { c.word });
            if row.selected {
                fill(rect(px(EDGE), top, all.width - 2.0 * px(EDGE), px(ROW)), px(CORNER), c.chosen_back);
                (number, soft, word) = (&fonts.chosen_number, c.line, c.chosen_word);
            }
            if row.number > 0 {
                write(&row.number.to_string(), number, soft, px(NUMBER_X), baseline);
            }
            write(&row.text, font, word, left, baseline);
            if row.selected {
                let dot = px(4.0);
                fill(rect(all.width - px(17.0), top + (px(ROW) - dot) / 2.0, dot, dot), dot / 2.0, c.dot);
                // Bangla has a matra to colour. Anything else (English, emoji) is underlined.
                let bangla = row.text.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c));
                let y = if bangla { baseline - fonts.matra } else { baseline + px(3.0) };
                // Half a point more, on whole pixels: no edge of the matra may show around it.
                let y = (y * 2.0).floor() / 2.0;
                fill(rect(left - 0.5, y, font.width(&row.text) + 0.5, px(2.0)), 0.0, c.line);
            }
            top += px(ROW);
        }
        let (page, pages) = s.pages.get();
        if pages > 1 {
            let text = format!("{page}/{pages}");
            write(&text, &fonts.number, c.soft, all.width - px(NUMBER_X) - fonts.number.width(&text), all.height - px(8.0));
        }
    }
}

pub struct List {
    window: Retained<NSPanel>,
    rows: Retained<Rows>,
    /// The word's place while the list is visible.
    shown_at: Cell<Option<Area>>,
}

impl List {
    pub fn new(main: MainThreadMarker, on_pick: impl Fn(usize) + 'static) -> List {
        let rows = Rows::new(main, on_pick);
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let window = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(main), rect(0.0, 0.0, 1.0, 1.0), style, NSBackingStoreType::Buffered, true);
        unsafe { window.setReleasedWhenClosed(false) };
        window.setHidesOnDeactivate(false);
        window.setLevel(NSPopUpMenuWindowLevel);
        // Also over an app that fills the screen.
        window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Transient);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setContentView(Some(&rows));
        List { window, rows, shown_at: Cell::new(None) }
    }

    /// Shows the list beside `word`, or hides it if that is on no screen.
    pub fn show(&self, rows: Vec<Row>, pages: (usize, usize), word: Area, choices: Choices) {
        let s = self.rows.ivars();
        let screens = NSScreen::screens(self.window.mtm()).iter().map(|screen| {
            let v = screen.visibleFrame();
            Area { x: v.origin.x, y: v.origin.y, width: v.size.width, height: v.size.height }
        }).collect::<Vec<_>>();
        let Some(screen) = screen_of(word, &screens) else { return self.hide() };
        if self.shown_at.get() == Some(word) && s.pages.get() == pages && *s.rows.borrow() == rows {
            return;
        }
        if self.shown_at.get().is_none() {
            self.rows.set_colors(colors(self.window.mtm(), choices.theme)); // once per word is enough
        }
        let mut size = self.rows.set(rows, pages, choices.large_list);
        if self.shown_at.get().is_some_and(|old| (old.x, old.y) == (word.x, word.y)) {
            size.width = size.width.max(self.window.frame().size.width); // only grow while one word is typed
        }
        let place = beside(word, size.width, size.height, screen);
        self.shown_at.set(Some(word));
        self.window.setFrame_display(rect(place.x, place.y, place.width, place.height), true);
        self.window.invalidateShadow();
        self.window.orderFrontRegardless();
        mac::tell!("window at {:?}, visible {}, number {}", self.window.frame(), self.window.isVisible(), self.window.windowNumber());
    }

    pub fn hide(&self) {
        if self.shown_at.replace(None).is_some() {
            self.window.orderOut(None);
        }
    }

    /// For pictures of the list.
    #[allow(dead_code)]
    pub fn view(&self) -> &NSView {
        &self.rows
    }
}

/// Light or dark as the Mac is, unless chosen. More contrast when the user asked macOS for it.
pub fn colors(main: MainThreadMarker, theme: Theme) -> Colors {
    let dark = match theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::Windows => NSApplication::sharedApplication(main).effectiveAppearance().name().to_string().contains("Dark"),
    };
    let mut colors = if dark { DARK } else { LIGHT };
    if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast() {
        (colors.soft, colors.edge) = (colors.word, colors.word);
    }
    colors
}
