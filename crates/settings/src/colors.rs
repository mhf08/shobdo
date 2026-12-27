//! Colours of the suggestion list and the settings window.

#[cfg(windows)]
use windows::Win32::Foundation::COLORREF;

/// As on Windows: red in the lowest byte, then green and blue.
#[cfg(not(windows))]
#[derive(Clone, Copy, PartialEq)]
pub struct COLORREF(pub u32);

#[derive(Clone, Copy, PartialEq)]
pub struct Colors {
    /// Behind the cards of the Shobdo window.
    pub page: COLORREF,
    pub back: COLORREF,
    pub word: COLORREF,
    /// Numbers and English.
    pub soft: COLORREF,
    pub line: COLORREF,
    /// The logo's red: one small dot, nowhere else.
    pub dot: COLORREF,
    pub edge: COLORREF,
    pub chosen_back: COLORREF,
    pub chosen_word: COLORREF,
}

const fn rgb(hex: u32) -> COLORREF {
    COLORREF((hex & 0xFF) << 16 | hex & 0xFF00 | hex >> 16)
}

pub const LIGHT: Colors = Colors {
    page: rgb(0xEDF4F1), back: rgb(0xFBFDFC), word: rgb(0x17231E), soft: rgb(0x5E6E67), line: rgb(0x00704F), dot: rgb(0xD23B34), edge: rgb(0xCBD6D1),
    chosen_back: rgb(0xD9ECE4), chosen_word: rgb(0x17231E),
};
pub const DARK: Colors = Colors {
    page: rgb(0x18201D), back: rgb(0x232D29), word: rgb(0xEAF1EE), soft: rgb(0x9AAAA3), line: rgb(0x45CBA0), dot: rgb(0xFF6F61), edge: rgb(0x3D4945),
    chosen_back: rgb(0x2C443B), chosen_word: rgb(0xEAF1EE),
};

#[cfg(windows)]
pub use of_windows::taskbar_is_light;

#[cfg(windows)]
mod of_windows {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST};

    use super::*;
    use crate::Theme;

    /// The taskbar has a choice of its own.
    pub fn taskbar_is_light() -> bool {
        is_light(w!("SystemUsesLightTheme"))
    }

    fn is_light(what: PCWSTR) -> bool {
        let (mut light, mut size) = (1u32, 4u32);
        unsafe {
            let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                what, RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as *mut _), Some(&mut size));
        }
        light != 0
    }

    impl Colors {
        /// Light or dark as chosen. High contrast colours always win: the user needs them.
        pub fn of(theme: Theme) -> Colors {
            unsafe {
                let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
                let asked = SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, Some(&mut contrast as *mut _ as *mut _), Default::default());
                if asked.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
                    let system = |index| COLORREF(GetSysColor(index));
                    let (word, chosen) = (system(COLOR_WINDOWTEXT), system(COLOR_HIGHLIGHTTEXT));
                    return Colors { page: system(COLOR_WINDOW), back: system(COLOR_WINDOW), word, soft: word, line: chosen, dot: chosen, edge: word, chosen_back: system(COLOR_HIGHLIGHT), chosen_word: chosen };
                }
                match theme {
                    Theme::Light => return LIGHT,
                    Theme::Dark => return DARK,
                    Theme::Windows => {}
                }
                if is_light(w!("AppsUseLightTheme")) { LIGHT } else { DARK }
            }
        }

        pub fn is_dark(&self) -> bool {
            let brightness = |c: COLORREF| (c.0 & 0xFF) * 2 + (c.0 >> 8 & 0xFF) * 5 + (c.0 >> 16 & 0xFF);
            brightness(self.back) < brightness(self.word)
        }
    }
}
