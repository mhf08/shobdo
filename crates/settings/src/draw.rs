//! Drawing helpers. GDI writes the text, GDI+ draws the smooth round shapes.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn argb(c: COLORREF, alpha: u32) -> u32 {
    alpha << 24 | (c.0 & 0xFF) << 16 | c.0 & 0xFF00 | c.0 >> 16 & 0xFF
}

unsafe fn shape(dc: HDC, area: RECT, radius: f32, inset: f32, paint: impl FnOnce(*mut GpGraphics, *mut GpPath)) {
    let mut graphics = std::ptr::null_mut();
    let mut path = std::ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut graphics) != Status(0) {
        return;
    }
    GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
    GdipCreatePath(FillModeAlternate, &mut path);
    let (left, top, right, bottom) = (area.left as f32 + inset, area.top as f32 + inset, area.right as f32 - inset, area.bottom as f32 - inset);
    let d = ((radius - inset) * 2.0).min(right - left).min(bottom - top).max(1.0);
    for (x, y, angle) in [(left, top, 180.0), (right - d, top, 270.0), (right - d, bottom - d, 0.0), (left, bottom - d, 90.0)] {
        GdipAddPathArc(path, x, y, d, d, angle, 90.0);
    }
    GdipClosePathFigure(path);
    paint(graphics, path);
    GdipDeletePath(path);
    GdipDeleteGraphics(graphics);
}

unsafe fn fill_round(dc: HDC, area: RECT, radius: f32, color: u32) {
    shape(dc, area, radius, 0.0, |graphics, path| {
        let mut brush = std::ptr::null_mut();
        GdipCreateSolidFill(color, &mut brush);
        GdipFillPath(graphics, brush as *mut GpBrush, path);
        GdipDeleteBrush(brush as *mut GpBrush);
    });
}

pub unsafe fn round(dc: HDC, area: RECT, radius: i32, color: COLORREF) {
    fill_round(dc, area, radius as f32, argb(color, 255));
}

pub unsafe fn outline(dc: HDC, area: RECT, radius: i32, color: COLORREF, width: i32) {
    shape(dc, area, radius as f32, width as f32 / 2.0, |graphics, path| {
        let mut pen = std::ptr::null_mut();
        GdipCreatePen1(argb(color, 255), width as f32, UnitPixel, &mut pen);
        GdipDrawPath(graphics, pen, path);
        GdipDeletePen(pen);
    });
}

/// A faint shadow, `size` pixels wide, to be covered by the shape itself.
pub unsafe fn shadow(dc: HDC, area: RECT, radius: i32, size: i32) {
    let step = (size / 6).max(1);
    for grow in (1..=size).step_by(step as usize) {
        let down = size / 3;
        let r = RECT { left: area.left - grow, top: area.top - grow + down, right: area.right + grow, bottom: area.bottom + grow + down };
        fill_round(dc, r, (radius + grow) as f32, argb(COLORREF(0x002A3A0B), 2));
    }
}

pub unsafe fn fill(dc: HDC, area: RECT, color: COLORREF) {
    SetDCBrushColor(dc, color);
    FillRect(dc, &area, HBRUSH(GetStockObject(DC_BRUSH).0));
}

unsafe fn text_out(dc: HDC, text: &str, font: HFONT, color: COLORREF, area: &mut RECT, how: DRAW_TEXT_FORMAT) -> i32 {
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, color);
    let height = DrawTextW(dc, &mut wide(text), area, how | DT_NOPREFIX);
    SelectObject(dc, old);
    height
}

/// One line, in the middle of the height of `area`.
pub unsafe fn write(dc: HDC, text: &str, font: HFONT, color: COLORREF, mut area: RECT, how: DRAW_TEXT_FORMAT) {
    text_out(dc, text, font, color, &mut area, how | DT_SINGLELINE | DT_VCENTER | DT_NOCLIP);
}

/// As many lines as needed, from the top. Returns the height.
pub unsafe fn wrap(dc: HDC, text: &str, font: HFONT, color: COLORREF, mut area: RECT) -> i32 {
    area.bottom = area.top + 4000;
    text_out(dc, text, font, color, &mut area, DT_WORDBREAK | DT_NOCLIP)
}

pub unsafe fn wrapped_height(dc: HDC, text: &str, font: HFONT, width: i32) -> i32 {
    let mut area = RECT { right: width, ..Default::default() };
    text_out(dc, text, font, COLORREF(0), &mut area, DT_WORDBREAK | DT_CALCRECT)
}

pub unsafe fn width(dc: HDC, text: &str, font: HFONT) -> i32 {
    let old = SelectObject(dc, font.into());
    let mut size = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &wide(text), &mut size);
    SelectObject(dc, old);
    size.cx
}

#[derive(Clone, Copy)]
pub enum Font {
    Text,
    Strong,
    Small,
    Nav,
    NavOn,
    TabOn,
    Title,
    Brand,
    Name,
    Bangla,
    /// Running text with Bangla words in it.
    Read,
    Letter,
    Code,
    Step,
    ListWord,
    ListEnglish,
    ListNumber,
    LargeWord,
    LargeEnglish,
    LargeNumber,
}

const UI: PCWSTR = w!("Segoe UI");
const BANGLA: PCWSTR = w!("Nirmala UI");
/// In the order of `Font`: size at 96 dpi, weight, name.
const FONTS: [(i32, FONT_WEIGHT, PCWSTR); 20] = [
    (14, FW_NORMAL, UI), (14, FW_SEMIBOLD, UI), (13, FW_NORMAL, UI), (15, FW_NORMAL, UI), (15, FW_SEMIBOLD, UI), (14, FW_SEMIBOLD, UI),
    (24, FW_SEMIBOLD, UI), (24, FW_SEMIBOLD, BANGLA), (34, FW_SEMIBOLD, BANGLA), (18, FW_NORMAL, BANGLA), (14, FW_NORMAL, BANGLA),
    (22, FW_NORMAL, BANGLA), (13, FW_NORMAL, w!("Consolas")), (15, FW_SEMIBOLD, UI),
    (18, FW_NORMAL, BANGLA), (14, FW_NORMAL, UI), (12, FW_NORMAL, UI), (22, FW_NORMAL, BANGLA), (17, FW_NORMAL, UI), (15, FW_NORMAL, UI),
];

#[derive(Default)]
pub struct Fonts(Vec<HFONT>);

impl Fonts {
    pub fn new(dpi: i32) -> Fonts {
        let make = |&(size, weight, name): &(i32, FONT_WEIGHT, PCWSTR)| unsafe {
            CreateFontW(-size * dpi / 96, 0, 0, 0, weight.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, name)
        };
        Fonts(FONTS.iter().map(make).collect())
    }
    pub fn get(&self, font: Font) -> HFONT {
        self.0.get(font as usize).copied().unwrap_or_default()
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in &self.0 {
            unsafe { let _ = DeleteObject((*font).into()); }
        }
    }
}
