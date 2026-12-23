//! Installing, updating and removing, in a folder of our own. Needs no administrator rights and
//! does not touch an installed Shobdo.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;

use setup::{put_in_place, take_away, Files, Places, DLL, SETUP, WINDOW};
use windows::core::HSTRING;
use windows::Win32::System::Registry::*;

fn files(dll: &[u8]) -> Files<'_> {
    Files { dll, window: b"window", icon: b"icon", licences: b"licences" }
}

fn read(places: &Places, name: &str) -> Option<String> {
    let (mut text, mut size) = ([0u16; 512], 1024u32);
    let key = HSTRING::from(places.entry.as_str());
    let found = unsafe { RegGetValueW(places.root, &key, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as *mut _), Some(&mut size)) };
    found.is_ok().then(|| String::from_utf16_lossy(&text[..size as usize / 2 - 1]))
}

#[test]
fn install_update_and_remove() {
    let base = std::env::temp_dir().join(format!("shobdo test {}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let places = Places {
        folder: base.join("Shobdo"),
        shortcut: base.join("Shobdo.lnk"),
        root: HKEY_CURRENT_USER,
        entry: format!("Software\\Shobdo setup test {}", std::process::id()),
    };
    let me = base.join("downloaded.exe");
    fs::write(&me, b"installer").unwrap();

    assert!(!places.installed());
    put_in_place(&files(b"one"), &places, &me).unwrap();
    assert!(places.installed());
    assert_eq!(fs::read(places.folder.join(DLL)).unwrap(), b"one");
    assert_eq!(fs::read(places.folder.join(SETUP)).unwrap(), b"installer");
    assert!(places.shortcut.exists());
    assert_eq!(read(&places, "DisplayVersion").unwrap(), setup::VERSION);
    assert_eq!(read(&places, "UninstallString").unwrap(), format!("\"{}\" --uninstall", places.folder.join(SETUP).display()));

    // An app that uses the keyboard keeps the old file open, the way Windows does with a DLL:
    // others may read and rename it.
    let in_use = fs::OpenOptions::new().read(true).share_mode(1 | 4).open(places.folder.join(DLL)).unwrap();
    // The copy in the folder may update itself too.
    put_in_place(&files(b"two"), &places, &places.folder.join(SETUP)).unwrap();
    assert_eq!(fs::read(places.folder.join(DLL)).unwrap(), b"two");
    assert_eq!(fs::read(places.folder.join(SETUP)).unwrap(), b"installer");
    drop(in_use);

    put_in_place(&files(b"three"), &places, &me).unwrap();
    let mut names: Vec<_> = fs::read_dir(&places.folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["Licences.txt", DLL, SETUP, WINDOW, "shobdo.ico"].map(String::from).into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), "nothing old may stay");

    take_away(&places);
    assert!(!places.folder.exists() && !places.shortcut.exists());
    assert_eq!(read(&places, "DisplayName"), None);
    fs::remove_dir_all(&base).unwrap();
}
