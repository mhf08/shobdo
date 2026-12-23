//! Small questions to Windows: is Shobdo in the user's keyboard list, and is Avro running?

use windows::core::{s, w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::*;

/// Windows keeps one key for each language, with one value for each of its keyboards.
pub fn in_keyboard_list() -> bool {
    const LANGUAGES: PCWSTR = w!("Control Panel\\International\\User Profile");
    unsafe {
        let mut languages = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, LANGUAGES, None, KEY_READ, &mut languages).is_err() {
            return false;
        }
        let tip = HSTRING::from(settings::TIP);
        let found = (0..).map_while(|i| {
            let (mut name, mut len) = ([0u16; 128], 128u32);
            RegEnumKeyExW(languages, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_ok().then_some(name)
        });
        let found = found.into_iter().any(|name| RegGetValueW(languages, PCWSTR(name.as_ptr()), &tip, RRF_RT_ANY, None, None, None).is_ok());
        let _ = RegCloseKey(languages);
        found
    }
}

/// The same call that Windows' own settings use. Needs no administrator rights.
pub fn add_to_keyboard_list() -> bool {
    change_keyboard_list(0)
}

#[allow(dead_code)] // the installer uses it
pub fn remove_from_keyboard_list() -> bool {
    const REMOVE: u32 = 1; // ILOT_UNINSTALL
    change_keyboard_list(REMOVE)
}

fn change_keyboard_list(how: u32) -> bool {
    unsafe {
        let Ok(input) = LoadLibraryExW(w!("input.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        let Some(install) = GetProcAddress(input, s!("InstallLayoutOrTip")) else { return false };
        let install: unsafe extern "system" fn(PCWSTR, u32) -> BOOL = std::mem::transmute(install);
        let tip = HSTRING::from(settings::TIP);
        install(PCWSTR(tip.as_ptr()), how).as_bool()
    }
}

pub fn avro_is_running() -> bool {
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut one = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut one).is_ok();
        let mut found = false;
        while more && !found {
            found = String::from_utf16_lossy(&one.szExeFile[..13]).eq_ignore_ascii_case("avro keyboard");
            more = Process32NextW(all, &mut one).is_ok();
        }
        let _ = CloseHandle(all);
        found
    }
}
