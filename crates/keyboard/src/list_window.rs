//! The suggestion list: a small window that never takes the focus.
//!
//! The chosen word hangs from its own matra (the line on top of Bangla letters), drawn in colour.
//! Picture: `docs/images/list.png`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use session::Row;
use settings::{Choices, Colors, LIGHT};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{guard, module};

/// How long a message such as "English" stays, in milliseconds.
const MESSAGE: u32 = 900;

const CLASS: PCWSTR = w!("ShobdoList");

// Sizes in pixels at 96 dpi.
const ROW: i32 = 28;
const BASELINE: i32 = 21; // of the word, from the top of its row
/// Around the rows. The chosen one is a round shape inside it.
const EDGE: i32 = 5;
const CORNER: i32 = 9;
const NUMBER_X: i32 = 14;
const WORD_X: i32 = 33;
const WORD_SIZE: i32 = 18;
/// Where the matra starts in Nirmala UI: thousandths of the font size above the baseline.
const MATRA_TOP: i32 = 729;

/// Making a font is slow, so all are kept until the scale changes.
#[derive(Clone, Copy, Default)]
struct Fonts {
    dpi: u32,
    word: Font,
    english: Font,
    number: Font,
    chosen_number: Font,
}

#[derive(Clone, Copy, Default)]
struct Font {
    handle: HFONT,
    ascent: i32,
}

impl Font {
    unsafe fn new(dc: HDC, size: i32, weight: FONT_WEIGHT, name: PCWSTR) -> Font {
        let handle = CreateFontW(-size, 0, 0, 0, weight.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY, 0, name);
        let old = SelectObject(dc, handle.into());
        let mut about = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut about);
        SelectObject(dc, old);
        Font { handle, ascent: about.tmAscent }
    }
}

impl Fonts {
    fn delete(&self) {
        for font in [self.word, self.english, self.number, self.chosen_number] {
            unsafe { let _ = DeleteObject(font.handle.into()); }
        }
    }
    /// English is smaller and quieter, so that it stands apart from the Bangla rows.
    fn of(&self, row: &Row) -> Font {
        if row.text.is_ascii() { self.english } else { self.word }
    }
}

pub struct ListWindow {
    hwnd: HWND,
    // Boxed: the window keeps a pointer to it.
    state: Box<State>,
}

struct State {
    rows: RefCell<Vec<Row>>,
    pages: Cell<(usize, usize)>,
    dpi: Cell<u32>,
    fonts: Cell<Fonts>,
    colors: Cell<Colors>,
    /// False before Windows 11, which cannot round the corners or colour the edge.
    rounded: Cell<bool>,
    /// Where the window is while visible.
    window: Cell<RECT>,
    /// The word's position while the list is visible.
    shown_at: Cell<Option<RECT>>,
    on_pick: Rc<dyn Fn(usize)>,
}

impl State {
    fn px(&self, at_96_dpi: i32) -> i32 {
        at_96_dpi * self.dpi.get() as i32 / 96
    }
    fn fonts(&self) -> Fonts {
        let old = self.fonts.get();
        if old.dpi == self.dpi.get() {
            return old;
        }
        old.delete();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let new = Fonts {
                dpi: self.dpi.get(),
                word: Font::new(dc, self.px(WORD_SIZE), FW_NORMAL, w!("Nirmala UI")),
                english: Font::new(dc, self.px(14), FW_NORMAL, w!("Segoe UI")),
                number: Font::new(dc, self.px(12), FW_NORMAL, w!("Segoe UI")),
                chosen_number: Font::new(dc, self.px(12), FW_SEMIBOLD, w!("Segoe UI")),
            };
            let _ = DeleteDC(dc);
            self.fonts.set(new);
            new
        }
    }
    fn set_colors(&self, hwnd: HWND, colors: Colors) {
        if self.colors.replace(colors) == colors && self.rounded.get() {
            return;
        }
        unsafe {
            let set = |what, value: u32| DwmSetWindowAttribute(hwnd, what, &value as *const u32 as *const _, 4);
            self.rounded.set(set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32).is_ok() && set(DWMWA_BORDER_COLOR, colors.edge.0).is_ok());
        }
    }
}

/// Without number keys there are no numbers to leave room for.
fn word_x(rows: &[Row]) -> i32 {
    if rows.iter().any(|r| r.number > 0) { WORD_X } else { NUMBER_X }
}

unsafe fn width_of(dc: HDC, font: Font, text: &str) -> i32 {
    let old = SelectObject(dc, font.handle.into());
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &text, &mut size);
    SelectObject(dc, old);
    size.cx
}

impl ListWindow {
    pub fn new(on_pick: impl Fn(usize) + 'static) -> Result<Self> {
        let state = Box::new(State {
            rows: RefCell::default(),
            pages: Cell::new((1, 1)),
            dpi: Cell::new(96),
            fonts: Cell::default(),
            colors: Cell::new(LIGHT),
            rounded: Cell::new(false),
            window: Cell::default(),
            shown_at: Cell::new(None),
            on_pick: Rc::new(on_pick),
        });
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: module().into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&class); // fails harmlessly when already registered
            let hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1,
                None, None, Some(module().into()), None)?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*state as *const State as isize);
            Ok(ListWindow { hwnd, state })
        }
    }

    /// Shows the list just below `word` (screen coordinates), or above it when
    /// there is no room.
    pub fn show(&self, rows: Vec<Row>, pages: (usize, usize), word: RECT, choices: Choices) {
        let s = &self.state;
        unsafe { let _ = KillTimer(Some(self.hwnd), 1); }
        // Apps report layout changes after every key. Draw only if something changed.
        if s.shown_at.get() == Some(word) && s.pages.get() == pages && *s.rows.borrow() == rows {
            return;
        }
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: word.left, y: word.bottom }, MONITOR_DEFAULTTONEAREST);
            let (mut x_dpi, mut y_dpi) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x_dpi, &mut y_dpi);
            // An app that is not DPI-aware gets its windows scaled by Windows.
            s.dpi.set(if GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext()) == DPI_AWARENESS_UNAWARE { 96 } else { y_dpi });
            if choices.large_list {
                s.dpi.set(s.dpi.get() * 5 / 4);
            }
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);

            let dc = GetDC(Some(self.hwnd));
            let fonts = s.fonts();
            let widest = rows.iter().map(|r| width_of(dc, fonts.of(r), &r.text)).max().unwrap_or(0);
            ReleaseDC(Some(self.hwnd), dc);

            let footer = if pages.1 > 1 { s.px(16) } else { 0 };
            let mut width = (widest + s.px(word_x(&rows) + 27)).clamp(s.px(if rows.len() > 1 { 134 } else { 60 }), s.px(520));
            if s.shown_at.get().is_some_and(|old| old.left == word.left && old.top == word.top) {
                // Only grow while one word is typed: no flicker, and resizing is slow.
                width = width.max(s.window.get().right - s.window.get().left);
            }
            let height = s.px(ROW) * rows.len() as i32 + footer + 2 * s.px(EDGE);
            let work = info.rcWork;
            let gap = s.px(4);
            let x = word.left.min(work.right - width).max(work.left);
            let below = word.bottom + gap;
            let y = if below + height > work.bottom { word.top - gap - height } else { below }.max(work.top);

            if s.shown_at.get().is_none() {
                s.set_colors(self.hwnd, Colors::of(choices.theme)); // once per word is enough
            }
            s.rows.replace(rows);
            s.pages.set(pages);
            let was_visible = s.shown_at.replace(Some(word)).is_some();
            let window = RECT { left: x, top: y, right: x + width, bottom: y + height };
            if !was_visible || s.window.replace(window) != window {
                s.window.set(window);
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Shows one line for a moment.
    pub fn say(&self, text: &str, place: RECT, choices: Choices) {
        self.hide();
        self.show(vec![Row { number: 0, index: usize::MAX, text: text.to_owned(), selected: true }], (1, 1), place, choices);
        unsafe { SetTimer(Some(self.hwnd), 1, MESSAGE, None); }
    }

    pub fn hide(&self) {
        hide(self.hwnd, &self.state);
    }
}

fn hide(hwnd: HWND, state: &State) {
    state.shown_at.set(None);
    unsafe {
        let _ = KillTimer(Some(hwnd), 1);
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

impl Drop for ListWindow {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            self.state.fonts.get().delete();
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = guard(|| {
        let state = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State).as_ref()?;
        match message {
            WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_PAINT => {
                paint(hwnd, state);
                Some(LRESULT(0))
            }
            WM_TIMER => {
                hide(hwnd, state);
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let y = (lparam.0 >> 16) as i16 as i32 - state.px(EDGE);
                let row = usize::try_from(y / state.px(ROW)).ok().filter(|_| y >= 0);
                let index = row.and_then(|r| state.rows.borrow().get(r).map(|r| r.index));
                if let Some(index) = index {
                    // The app may switch the keyboard off meanwhile. That frees `state`, so keep what still runs.
                    let pick = state.on_pick.clone();
                    pick(index);
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    });
    handled.flatten().unwrap_or_else(|| DefWindowProcW(hwnd, message, wparam, lparam))
}

/// Gives a filled rectangle smooth round corners. GDI+ could do it, but would add its weight to
/// every app the keyboard is used in; this is a few dozen pixels.
unsafe fn round_corners(dc: HDC, area: RECT, radius: i32, inside: COLORREF, outside: COLORREF) {
    const PARTS: i32 = 4; // samples per pixel, in each direction
    let r = radius * PARTS * 2;
    for y in 0..radius {
        for x in 0..radius {
            let mut covered = 0;
            for i in 0..PARTS * PARTS {
                let (dx, dy) = (r - 2 * (x * PARTS + i % PARTS) - 1, r - 2 * (y * PARTS + i / PARTS) - 1);
                covered += (dx * dx + dy * dy <= r * r) as u32;
            }
            let all = (PARTS * PARTS) as u32;
            if covered == all {
                break; // the rest of this line is inside
            }
            let mix = |shift: u32| ((inside.0 >> shift & 0xFF) * covered + (outside.0 >> shift & 0xFF) * (all - covered)) / all << shift;
            let color = COLORREF(mix(0) | mix(8) | mix(16));
            for (px, py) in [(area.left + x, area.top + y), (area.right - 1 - x, area.top + y), (area.left + x, area.bottom - 1 - y), (area.right - 1 - x, area.bottom - 1 - y)] {
                let _ = SetPixelV(dc, px, py, color);
            }
        }
    }
}

unsafe fn paint(hwnd: HWND, s: &State) {
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut all = RECT::default();
    let _ = GetClientRect(hwnd, &mut all);
    let dc = CreateCompatibleDC(Some(screen));
    let bitmap = CreateCompatibleBitmap(screen, all.right, all.bottom);
    let old_bitmap = SelectObject(dc, bitmap.into());
    SetBkMode(dc, TRANSPARENT);
    let (fonts, colors) = (s.fonts(), s.colors.get());
    let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
    let fill = |area: RECT, color: COLORREF| {
        SetDCBrushColor(dc, color);
        FillRect(dc, &area, brush);
    };
    let write = |text: &str, font: Font, color: COLORREF, left: i32, right: i32, baseline: i32, how: DRAW_TEXT_FORMAT| {
        let old = SelectObject(dc, font.handle.into());
        SetTextColor(dc, color);
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut area = RECT { left, top: baseline - font.ascent, right, bottom: baseline + font.ascent };
        DrawTextW(dc, &mut text, &mut area, how | DT_SINGLELINE | DT_TOP | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(dc, old);
    };

    fill(all, colors.back);
    let (left, right) = (s.px(word_x(&s.rows.borrow())), all.right - s.px(27));
    let mut top = s.px(EDGE);
    for row in s.rows.borrow().iter() {
        let (font, baseline) = (fonts.of(row), top + s.px(BASELINE));
        let (mut number, mut color, mut word) = (fonts.number, colors.soft, if row.text.is_ascii() { colors.soft } else { colors.word });
        if row.selected {
            let area = RECT { left: s.px(EDGE), top, right: all.right - s.px(EDGE), bottom: top + s.px(ROW) };
            fill(area, colors.chosen_back);
            round_corners(dc, area, s.px(CORNER), colors.chosen_back, colors.back);
            (number, color, word) = (fonts.chosen_number, colors.line, colors.chosen_word);
        }
        if row.number > 0 {
            write(&row.number.to_string(), number, color, s.px(NUMBER_X), left, baseline - s.px(1), DT_LEFT);
        }
        write(&row.text, font, word, left, right, if row.text.is_ascii() { baseline - s.px(1) } else { baseline }, DT_LEFT);
        if row.selected {
            write("•", fonts.chosen_number, colors.dot, right, all.right - s.px(13), baseline - s.px(2), DT_RIGHT);
            // Bangla has a matra to colour. Anything else (English, emoji) is underlined.
            let bangla = row.text.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c));
            let y = if bangla { baseline - (s.px(WORD_SIZE) * MATRA_TOP + 500) / 1000 } else { baseline + s.px(3) };
            fill(RECT { left, top: y, right: right.min(left + width_of(dc, font, &row.text)), bottom: y + s.px(2) }, colors.line);
        }
        top += s.px(ROW);
    }
    let (page, pages) = s.pages.get();
    if pages > 1 {
        write(&format!("{page}/{pages}"), fonts.number, colors.soft, 0, all.right - s.px(NUMBER_X), all.bottom - s.px(7), DT_RIGHT);
    }
    if !s.rounded.get() {
        SetDCBrushColor(dc, colors.edge);
        FrameRect(dc, &all, brush);
    }

    let _ = BitBlt(screen, 0, 0, all.right, all.bottom, Some(dc), 0, 0, SRCCOPY);
    SelectObject(dc, old_bitmap);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    let _ = EndPaint(hwnd, &ps);
}

#[cfg(test)]
#[path = "../tests/common/picture.rs"]
mod picture;

#[cfg(test)]
mod tests {
    use super::{picture::Picture, *};
    use settings::DARK;

    /// Set LOOK_PICTURE to a folder to save the pictures.
    #[test]
    fn the_chosen_word_hangs_from_a_line_of_its_own_width() {
        let texts = ["বারি", "বারই", "বারী", "বাড়ি", "bari"];
        let list = ListWindow::new(|_| ()).unwrap();
        for (theme, colors) in [("light", LIGHT), ("dark", DARK)] {
            for (chosen, dpi) in [(3, 96), (4, 96), (3, 120), (3, 144), (3, 192)] {
                let rows = texts.iter().enumerate().map(|(i, t)| Row { number: i + 1, index: i, text: t.to_string(), selected: i == chosen }).collect();
                list.hide();
                list.show(rows, (1, 2), RECT { left: 200, top: 200, right: 260, bottom: 230 }, Choices::default());
                list.state.set_colors(list.hwnd, colors);
                list.state.dpi.set(dpi);
                unsafe {
                    let s = &list.state;
                    let _ = SetWindowPos(list.hwnd, None, 0, 0, s.px(134), s.px(166), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = InvalidateRect(Some(list.hwnd), None, false);
                    let _ = UpdateWindow(list.hwnd);
                    let _ = DwmFlush(); // until it is on the screen
                }
                let picture = Picture::of(list.hwnd);
                if let Ok(folder) = std::env::var("LOOK_PICTURE") {
                    picture.save(&format!("{folder}/list-{theme}-{}-{dpi}.bmp", chosen + 1));
                }
                let s = &list.state;
                let width = unsafe {
                    let dc = GetDC(None);
                    let font = if chosen == 4 { s.fonts().english } else { s.fonts().word };
                    let width = width_of(dc, font, texts[chosen]);
                    ReleaseDC(None, dc);
                    width
                };
                let row = s.px(EDGE) + chosen as i32 * s.px(ROW);
                let longest = (row..row + s.px(ROW)).map(|y| (s.px(WORD_X)..picture.width).filter(|&x| picture.color(x, y) == colors.line).count()).max();
                assert_eq!(longest, Some(width as usize), "{theme}, row {}, {dpi} dpi", chosen + 1);
                assert!(picture.color(s.px(EDGE), row + s.px(ROW) / 2) == colors.chosen_back);
                assert!(picture.color(s.px(EDGE), row) == colors.back, "the corners must be round");
            }
        }
    }
}
