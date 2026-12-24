//! The user's choices, shared by the keyboard and the settings window.
//!
//! They are kept in the user's part of the registry, which apps in a sandbox can read too.
//! The keyboard reads them at the start of each word, so a change works at once.

mod colors;
pub mod picks;
pub mod words;

pub use colors::{taskbar_is_light, Colors, DARK, LIGHT};

use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::System::Registry::*;

pub const KEY: &str = "Software\\Shobdo";
/// How Windows names the keyboard in a user's list: language, class and profile. A test in the
/// keyboard's crate checks it.
pub const TIP: &str = "0845:{3C27F1DC-4B61-4026-A548-39035208596E}{7F5A8D06-9974-4867-BB32-197D20E9545F}";

/// A place for tests, so that they never touch the user's own choices.
pub fn test_key() -> String {
    format!("Software\\Shobdo test {}", test_id())
}

/// Different in every run. Windows gives the numbers of ended programs to new ones, which would
/// then find what a broken-off test left behind.
pub fn test_id() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(1, |t| t.as_nanos() as u64);
        now ^ std::process::id() as u64
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Windows,
    Light,
    Dark,
}

/// The key that switches between Bangla and English inside Shobdo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchKey {
    /// As in Avro. Not the default: Avro takes the key first, even from other keyboards.
    F12,
    #[default]
    CtrlSpace,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    /// Space puts in the exact Avro spelling, not the best guess.
    pub exact_first: bool,
    /// Keys 1 to 5 choose a suggestion.
    pub number_keys: bool,
    pub large_list: bool,
    pub theme: Theme,
    pub switch_key: SwitchKey,
    /// A suggestion the user picks comes first the next time.
    pub remember: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { exact_first: false, number_keys: true, large_list: false, theme: Theme::Windows, switch_key: SwitchKey::CtrlSpace, remember: true }
    }
}

impl Choices {
    /// Anything missing or damaged gets its normal value.
    pub fn load(key: &str) -> Choices {
        let normal = Choices::default();
        let key = HSTRING::from(key);
        let read = |name: &str| {
            let (mut value, mut size) = (0u32, 4u32);
            let found = unsafe {
                RegGetValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size))
            };
            found.is_ok().then_some(value)
        };
        let yes = |name, normal| match read(name) {
            Some(0) => false,
            Some(1) => true,
            _ => normal,
        };
        Choices {
            exact_first: yes("ExactFirst", normal.exact_first),
            number_keys: yes("NumberKeys", normal.number_keys),
            large_list: yes("LargeList", normal.large_list),
            theme: match read("Theme") {
                Some(1) => Theme::Light,
                Some(2) => Theme::Dark,
                _ => normal.theme,
            },
            switch_key: match read("SwitchKey") {
                Some(0) => SwitchKey::F12,
                Some(2) => SwitchKey::Off,
                _ => normal.switch_key,
            },
            remember: yes("Remember", normal.remember),
        }
    }

    pub fn save(&self, key: &str) -> Result<()> {
        unsafe {
            let mut handle = HKEY::default();
            RegCreateKeyW(HKEY_CURRENT_USER, &HSTRING::from(key), &mut handle).ok()?;
            let values = [
                ("ExactFirst", self.exact_first as u32),
                ("NumberKeys", self.number_keys as u32),
                ("LargeList", self.large_list as u32),
                ("Theme", self.theme as u32),
                ("SwitchKey", self.switch_key as u32),
                ("Remember", self.remember as u32),
            ];
            let saved = values.iter().try_for_each(|(name, value)| {
                let name = HSTRING::from(*name);
                RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_DWORD, Some(&value.to_le_bytes())).ok()
            });
            let _ = RegCloseKey(handle);
            saved
        }
    }
}

/// Has the user been through the welcome page?
pub fn welcomed(key: &str) -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from("Welcomed"), RRF_RT_REG_DWORD, None, None, None).is_ok() }
}

pub fn set_welcomed(key: &str) {
    let yes = 1u32;
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from("Welcomed"), REG_DWORD.0, Some(&yes as *const u32 as *const _), 4); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_saving_and_damage() {
        let key = test_key();
        assert_eq!(Choices::load(&key), Choices::default());
        let all = Choices { exact_first: true, number_keys: false, large_list: true, theme: Theme::Dark, switch_key: SwitchKey::Off, remember: false };
        all.save(&key).unwrap();
        assert_eq!(Choices::load(&key), all);
        unsafe {
            let path = HSTRING::from(&key);
            for (name, kind, bytes) in [("NumberKeys", REG_SZ, &b"x\0\0\0"[..]), ("Theme", REG_DWORD, &[9, 0, 0, 0])] {
                let name = HSTRING::from(name);
                RegSetKeyValueW(HKEY_CURRENT_USER, &path, &name, kind.0, Some(bytes.as_ptr() as *const _), 4).ok().unwrap();
            }
            assert_eq!(Choices::load(&key), Choices { number_keys: true, theme: Theme::Windows, ..all });
            RegDeleteTreeW(HKEY_CURRENT_USER, &path).ok().unwrap();
        }
    }
}
