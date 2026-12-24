//! The small sign next to the clock: অ while Shobdo types Bangla, A while it types English.
//! A click on it switches.

use std::cell::RefCell;

use windows::core::{implement, w, IUnknown, Interface, Ref, Result, BOOL, BSTR, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{guard, CLSID_KEYBOARD};

type Ask = Box<dyn Fn() -> bool>;
type Switch = std::rc::Rc<dyn Fn()>;

#[implement(ITfLangBarItemButton, ITfSource)]
pub struct ModeButton {
    /// Emptied by `close`, because both hold the keyboard, which holds this.
    is_english: RefCell<Option<Ask>>,
    switch: RefCell<Option<Switch>>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
}

impl ModeButton {
    pub fn new(is_english: impl Fn() -> bool + 'static, switch: impl Fn() + 'static) -> Self {
        ModeButton { is_english: RefCell::new(Some(Box::new(is_english))), switch: RefCell::new(Some(std::rc::Rc::new(switch))), sink: RefCell::default() }
    }

    pub fn refresh(&self) {
        let sink = self.sink.borrow().clone();
        if let Some(sink) = sink {
            unsafe { let _ = sink.OnUpdate(TF_LBI_ICON | TF_LBI_TEXT); }
        }
    }

    pub fn close(&self) {
        drop((self.is_english.take(), self.switch.take(), self.sink.take()));
    }

    fn english(&self) -> bool {
        self.is_english.borrow().as_ref().is_some_and(|ask| ask())
    }
}

impl ITfLangBarItem_Impl for ModeButton_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        let mut about = TF_LANGBARITEMINFO {
            clsidService: CLSID_KEYBOARD,
            guidItem: GUID_LBI_INPUTMODE,
            dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
            ..Default::default()
        };
        about.szDescription.iter_mut().zip("Bangla or English".encode_utf16()).for_each(|(to, from)| *to = from);
        unsafe { info.as_mut().map(|info| *info = about).ok_or_else(|| E_POINTER.into()) }
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        self.GetText()
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(&self, click: TfLBIClick, _: &POINT, _: *const RECT) -> Result<()> {
        if click == TF_LBI_CLK_LEFT {
            let switch = self.switch.borrow().clone();
            guard(|| switch.inspect(|switch| switch()));
        }
        Ok(())
    }

    fn InitMenu(&self, _: Ref<'_, ITfMenu>) -> Result<()> {
        Ok(())
    }

    fn OnMenuSelect(&self, _: u32) -> Result<()> {
        Ok(())
    }

    /// Windows destroys the icon.
    fn GetIcon(&self) -> Result<HICON> {
        guard(|| unsafe { draw(self.english()) }).unwrap_or_else(|| Err(E_FAIL.into()))
    }

    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(guard(|| if self.english() { "Shobdo: English" } else { "Shobdo: Bangla" }).unwrap_or("Shobdo")))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    fn AdviseSink(&self, kind: *const GUID, sink: Ref<'_, IUnknown>) -> Result<u32> {
        if unsafe { kind.as_ref() } != Some(&ITfLangBarItemSink::IID) {
            return Err(E_INVALIDARG.into());
        }
        self.sink.replace(Some(sink.ok()?.cast()?));
        Ok(1)
    }

    fn UnadviseSink(&self, _: u32) -> Result<()> {
        self.sink.take();
        Ok(())
    }
}

/// White or black, whichever shows on the taskbar, with clean edges.
unsafe fn draw(english: bool) -> Result<HICON> {
    let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let picture = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    let dc = CreateCompatibleDC(None);
    let old = SelectObject(dc, picture.into());
    let (letter, name, height) = if english { ("A", w!("Segoe UI"), size) } else { ("অ", w!("Nirmala UI"), size) };
    let font = CreateFontW(-height, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, name);
    let old_font = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0xFF_FFFF));
    let mut text: Vec<u16> = letter.encode_utf16().collect();
    DrawTextW(dc, &mut text, &mut RECT { left: 0, top: 0, right: size, bottom: size }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
    let _ = GdiFlush();
    let ink = if settings::taskbar_is_light() { 0 } else { 0xFF_FFFF };
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
    // Fonts leave room above and below for other letters. Put this one in the middle.
    let has_ink = |line: &[u32]| line.iter().any(|p| p & 0xFF > 0x40);
    let above = pixels.chunks(size as usize).take_while(|l| !has_ink(l)).count();
    let below = pixels.chunks(size as usize).rev().take_while(|l| !has_ink(l)).count();
    if above < below {
        pixels.rotate_right((below - above) / 2 * size as usize);
    } else {
        pixels.rotate_left((above - below) / 2 * size as usize);
    }
    for pixel in pixels {
        *pixel = (*pixel & 0xFF) << 24 | ink; // how white it is says how solid it is
    }
    SelectObject(dc, old_font);
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
    let _ = DeleteDC(dc);
    let mask = CreateBitmap(size, size, 1, 1, None);
    let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: picture, ..Default::default() });
    let _ = DeleteObject(mask.into());
    let _ = DeleteObject(picture.into());
    icon
}
