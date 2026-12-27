//! The user's choices, shared by the keyboard and the settings window.
//!
//! On Windows they are kept in the user's part of the registry, which apps in a sandbox can read
//! too. On a Mac they are files.
//! The keyboard reads them at the start of each word, so a change works at once.

mod colors;
#[cfg(any(test, not(windows)))]
mod files;
pub mod picks;
#[cfg(windows)]
mod registry;
pub mod words;

#[cfg(windows)]
pub use colors::taskbar_is_light;
pub use colors::{Colors, DARK, LIGHT};
#[cfg(not(windows))]
pub use colors::COLORREF;

#[cfg(not(windows))]
use files as store;
#[cfg(windows)]
use registry as store;
use store::Result;

pub const KEY: &str = "Software\\Shobdo";
/// How Windows names the keyboard in a user's list: language, class and profile. A test in the
/// keyboard's crate checks it.
pub const TIP: &str = "0845:{3C27F1DC-4B61-4026-A548-39035208596E}{7F5A8D06-9974-4867-BB32-197D20E9545F}";

/// A place for tests, so that they never touch the user's own choices.
pub fn test_key() -> String {
    format!("Software\\Shobdo test {}", test_id())
}

/// Removes what a test saved, and never the user's own choices.
pub fn remove_test(key: &str) {
    if key.starts_with(&test_key()) {
        let _ = store::remove(key);
        picks::remove(key);
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choices {
    /// Space puts in the exact Avro spelling, not the best guess.
    pub exact_first: bool,
    /// Keys 1 to 5 choose a suggestion.
    pub number_keys: bool,
    pub large_list: bool,
    pub theme: Theme,
    /// Control and Space switch between Bangla and English.
    pub ctrl_space: bool,
    /// Control, Shift and Space turn selected English letters into Bangla.
    pub turn: bool,
    /// A suggestion the user picks comes first the next time.
    pub remember: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { exact_first: false, number_keys: true, large_list: false, theme: Theme::Windows, ctrl_space: true, turn: true, remember: true }
    }
}

impl Choices {
    /// Anything missing or damaged gets its normal value.
    pub fn load(key: &str) -> Choices {
        let normal = Choices::default();
        let read = |name: &str| store::number(key, name);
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
            ctrl_space: yes("CtrlSpace", normal.ctrl_space),
            turn: yes("TurnSelection", normal.turn),
            remember: yes("Remember", normal.remember),
        }
    }

    pub fn save(&self, key: &str) -> Result<()> {
        store::save_numbers(key, &[
            ("ExactFirst", self.exact_first as u32),
            ("NumberKeys", self.number_keys as u32),
            ("LargeList", self.large_list as u32),
            ("Theme", self.theme as u32),
            ("CtrlSpace", self.ctrl_space as u32),
            ("TurnSelection", self.turn as u32),
            ("Remember", self.remember as u32),
        ])
    }
}

/// Has the user been through the welcome page?
pub fn welcomed(key: &str) -> bool {
    store::number(key, "Welcomed").is_some()
}

pub fn set_welcomed(key: &str) {
    let _ = store::save_numbers(key, &[("Welcomed", 1)]);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::{core::HSTRING, Win32::System::Registry::*};

    #[test]
    fn choices_survive_saving_and_damage() {
        let key = test_key();
        assert_eq!(Choices::load(&key), Choices::default());
        let all = Choices { exact_first: true, number_keys: false, large_list: true, theme: Theme::Dark, ctrl_space: false, turn: false, remember: false };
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
