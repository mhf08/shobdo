//! Where the choices and own words are on Windows: the user's part of the registry.

pub use windows::core::Result;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Registry::*;

pub fn number(key: &str, name: &str) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size))
    };
    found.is_ok().then_some(value)
}

pub fn save_numbers(key: &str, values: &[(&str, u32)]) -> Result<()> {
    unsafe {
        let mut handle = HKEY::default();
        RegCreateKeyW(HKEY_CURRENT_USER, &HSTRING::from(key), &mut handle).ok()?;
        let saved = values.iter().try_for_each(|(name, value)| {
            let name = HSTRING::from(*name);
            RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_DWORD, Some(&value.to_le_bytes())).ok()
        });
        let _ = RegCloseKey(handle);
        saved
    }
}

/// Empty if there is nothing, or more than `largest` bytes.
pub fn bytes(key: &str, name: &str, largest: usize) -> Vec<u8> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut size = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_BINARY, None, None, Some(&mut size)).is_err() || size as usize > largest {
            return Vec::new();
        }
        let mut bytes = vec![0u8; size as usize];
        // Fails if it grew in between. The next word reads it again.
        match RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_BINARY, None, Some(bytes.as_mut_ptr() as *mut _), Some(&mut size)).is_ok() {
            true => bytes.truncate(size as usize),
            false => bytes.clear(),
        }
        bytes
    }
}

pub fn save_bytes(key: &str, name: &str, bytes: &[u8]) -> Result<()> {
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_BINARY.0, Some(bytes.as_ptr() as *const _), bytes.len() as u32).ok()
    }
}

/// Everything under this key.
pub fn remove(key: &str) -> Result<()> {
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)).ok() }
}
