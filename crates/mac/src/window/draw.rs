//! Text and shapes in the look of Shobdo. Places are counted from the top left, in points.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::*;
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use settings::COLORREF;

use crate::list::{color, rect};

#[derive(Clone, Copy)]
pub struct Area(pub f64, pub f64, pub f64, pub f64); // x, y, width, height

impl Area {
    pub fn rect(self) -> NSRect {
        rect(self.0, self.1, self.2, self.3)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Text,
    Strong,
    Small,
    Nav,
    NavOn,
    Title,
    Brand,
    Name,
    Bangla,
    Letter,
    Code,
    Step,
}

impl Font {
    pub fn get(self) -> Retained<NSFont> {
        let bangla = |name: &str, size| NSFont::fontWithName_size(&NSString::from_str(name), size).unwrap_or_else(|| NSFont::systemFontOfSize(size));
        let strong = |size| unsafe { NSFont::systemFontOfSize_weight(size, NSFontWeightSemibold) };
        match self {
            Font::Text => NSFont::systemFontOfSize(13.5),
            Font::Strong => strong(13.5),
            Font::Small => NSFont::systemFontOfSize(12.0),
            Font::Nav => NSFont::systemFontOfSize(14.5),
            Font::NavOn => strong(14.5),
            Font::Title => strong(22.0),
            Font::Brand => bangla("KohinoorBangla-Semibold", 23.0),
            Font::Name => bangla("KohinoorBangla-Semibold", 34.0),
            Font::Bangla => bangla("KohinoorBangla-Regular", 17.0),
            Font::Letter => bangla("KohinoorBangla-Regular", 21.0),
            Font::Code => unsafe { NSFont::monospacedSystemFontOfSize_weight(12.5, NSFontWeightRegular) },
            Font::Step => strong(14.5),
        }
    }
}

/// A Bangla word in a line may be a little higher than the line itself.
const LINES: NSStringDrawingOptions = NSStringDrawingOptions::UsesLineFragmentOrigin;

fn with(font: Font, ink: COLORREF, wrap: bool) -> Retained<NSDictionary<NSString, AnyObject>> {
    let lines = NSMutableParagraphStyle::new();
    lines.setLineBreakMode(if wrap { NSLineBreakMode::ByWordWrapping } else { NSLineBreakMode::ByTruncatingTail });
    let (font, ink) = (font.get(), color(ink));
    unsafe {
        NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName, NSParagraphStyleAttributeName],
            &[font.as_ref() as &AnyObject, ink.as_ref(), lines.as_ref()],
        )
    }
}

fn size(text: &str, font: Font, width: f64) -> NSSize {
    let wrap = width < 9_000.0;
    let r = unsafe { NSString::from_str(text).boundingRectWithSize_options_attributes_context(NSSize::new(width, 9_999.0), LINES, Some(&with(font, COLORREF(0), wrap)), None) };
    NSSize::new(r.size.width.ceil(), r.size.height.ceil())
}

pub fn width(text: &str, font: Font) -> f64 {
    size(text, font, 9_999.0).width
}

pub fn wrapped_height(text: &str, font: Font, width: f64) -> f64 {
    size(text, font, width).height
}

/// One line, in the middle of the height of `area`.
pub fn write(text: &str, font: Font, ink: COLORREF, area: Area, side: Side) {
    let s = size(text, font, 9_999.0);
    let wide = s.width.min(area.2);
    let x = match side {
        Side::Left => area.0,
        Side::Center => area.0 + (area.2 - wide) / 2.0,
        Side::Right => area.0 + area.2 - wide,
    };
    let place = rect(x, (area.1 + (area.3 - s.height) / 2.0).round(), wide + 1.0, s.height);
    unsafe { NSString::from_str(text).drawWithRect_options_attributes_context(place, LINES | NSStringDrawingOptions::TruncatesLastVisibleLine, Some(&with(font, ink, false)), None) };
}

/// Several lines, from the top of `area`.
pub fn wrap(text: &str, font: Font, ink: COLORREF, x: f64, y: f64, width: f64) {
    let height = wrapped_height(text, font, width);
    unsafe { NSString::from_str(text).drawWithRect_options_attributes_context(rect(x, y, width, height), LINES, Some(&with(font, ink, true)), None) };
}

fn shape(area: Area, corner: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area.rect(), corner, corner)
}

pub fn round(area: Area, corner: f64, ink: COLORREF) {
    color(ink).setFill();
    shape(area, corner).fill();
}

pub fn outline(area: Area, corner: f64, ink: COLORREF, thick: f64) {
    color(ink).setStroke();
    let half = thick / 2.0;
    let path = shape(Area(area.0 + half, area.1 + half, area.2 - thick, area.3 - thick), corner - half);
    path.setLineWidth(thick);
    path.stroke();
}

/// The same with a soft shadow under it.
pub fn raised(area: Area, corner: f64, ink: COLORREF, soft: f64) {
    NSGraphicsContext::saveGraphicsState_class();
    let shadow = NSShadow::init(NSShadow::alloc());
    shadow.setShadowColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(0.0, 0.2, 0.14, 0.12)));
    shadow.setShadowBlurRadius(soft);
    shadow.setShadowOffset(NSSize::new(0.0, -soft / 5.0));
    shadow.set();
    round(area, corner, ink);
    NSGraphicsContext::restoreGraphicsState_class();
}

pub fn picture(image: &NSImage, area: Area) {
    let all = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
    unsafe { image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(area.rect(), all, NSCompositingOperation::SourceOver, 1.0, true, None) };
}
