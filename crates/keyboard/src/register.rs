//! Tells Windows about the keyboard. Needs administrator rights.

use windows::core::{w, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::*;

use crate::{module, CLSID_KEYBOARD, GUID_PROFILE};

const NAME: &str = "Shobdo";
const BANGLA_BANGLADESH: u16 = 0x0845;
/// Keys we pass on (passwords, for example) must type English letters, not
/// those of the Bangla layout Windows would otherwise use for this language.
/// Upper half: the US keys. Lower half: our language. Versions 0.1 to 0.3 had English there.
/// Meant to stop popups from switching to English, but not proven: see "Known problems" in README.md.
const US_LAYOUT: isize = 0x0409_0845;

const CATEGORIES: [GUID; 5] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

fn class_key() -> HSTRING {
    HSTRING::from(format!("Software\\Classes\\CLSID\\{{{CLSID_KEYBOARD:?}}}"))
}

fn set(key: HKEY, name: PCWSTR, value: &str) -> Result<()> {
    let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    unsafe { RegSetValueExW(key, name, None, REG_SZ, Some(&bytes)).ok() }
}

fn create(path: &HSTRING) -> Result<HKEY> {
    let mut key = HKEY::default();
    unsafe { RegCreateKeyW(HKEY_LOCAL_MACHINE, path, &mut key).ok()? };
    Ok(key)
}

pub fn register() -> Result<()> {
    let mut path = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(module()), &mut path) } as usize;
    if len == 0 || len >= path.len() {
        return Err(E_FAIL.into());
    }
    let path = &path[..len];

    let key = create(&class_key())?;
    let result = set(key, PCWSTR::null(), NAME);
    unsafe { let _ = RegCloseKey(key); }
    result?;
    let key = create(&HSTRING::from(format!("{}\\InprocServer32", class_key())))?;
    let result = set(key, PCWSTR::null(), &String::from_utf16_lossy(path))
        .and_then(|_| set(key, w!("ThreadingModel"), "Apartment"));
    unsafe { let _ = RegCloseKey(key); }
    result?;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let name: Vec<u16> = NAME.encode_utf16().collect();
        // The installer puts the icon next to the DLL.
        let folder = path.iter().rposition(|&c| c == b'\\' as u16).map_or(0, |i| i + 1);
        let icon: Vec<u16> = path[..folder].iter().copied().chain("shobdo.ico".encode_utf16()).collect();
        profiles.RegisterProfile(&CLSID_KEYBOARD, BANGLA_BANGLADESH, &GUID_PROFILE, &name, &icon, 0, HKL(US_LAYOUT as *mut _), 0, true, 0)?;
        let categories: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        for category in &CATEGORIES {
            categories.RegisterCategory(&CLSID_KEYBOARD, category, &CLSID_KEYBOARD)?;
        }
    }
    Ok(())
}

/// Removes as much as it can, even if a step fails.
pub fn unregister() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) {
            for category in &CATEGORIES {
                let _ = categories.UnregisterCategory(&CLSID_KEYBOARD, category, &CLSID_KEYBOARD);
            }
        }
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) {
            let _ = profiles.UnregisterProfile(&CLSID_KEYBOARD, BANGLA_BANGLADESH, &GUID_PROFILE, 0);
        }
        match RegDeleteTreeW(HKEY_LOCAL_MACHINE, &class_key()) {
            ERROR_FILE_NOT_FOUND => Ok(()),
            other => other.ok(),
        }
    }
}
