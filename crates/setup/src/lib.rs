//! The part of installing that changes the whole PC: files, the Start menu, Installed apps.
//! Every place is given from outside, so tests can use a folder of their own.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::core::{Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DLL: &str = "bangla_tsf.dll";
pub const WINDOW: &str = "shobdo-settings.exe";
pub const SETUP: &str = "shobdo-setup.exe";
const ICON: &str = "shobdo.ico";
const LICENCES: &str = "Licences.txt";

/// What the installer carries.
pub struct Files<'a> {
    pub dll: &'a [u8],
    pub window: &'a [u8],
    pub icon: &'a [u8],
    pub licences: &'a [u8],
    /// This program without its files. It stays on the PC to remove Shobdo.
    pub remover: &'a [u8],
}

/// Where it goes.
pub struct Places {
    pub folder: PathBuf,
    pub shortcut: PathBuf,
    pub root: HKEY,
    /// The entry in Windows' list of installed apps.
    pub entry: String,
}

impl Places {
    pub fn of_this_pc() -> Result<Places> {
        let known = |id| unsafe {
            let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
            let text = path.to_string();
            CoTaskMemFree(Some(path.0 as *const _));
            Ok::<_, windows::core::Error>(PathBuf::from(text?))
        };
        Ok(Places {
            // Windows gives Store apps the right to read files here, and only administrators may change them.
            folder: known(&FOLDERID_ProgramFiles)?.join("Shobdo"),
            shortcut: known(&FOLDERID_CommonPrograms)?.join("Shobdo.lnk"),
            root: HKEY_LOCAL_MACHINE,
            entry: "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Shobdo".into(),
        })
    }

    pub fn installed(&self) -> bool {
        self.folder.join(DLL).exists()
    }
}

/// Everything comes from the running program. Reading a file by name here would let another program,
/// without administrator rights, swap it and get into the folder.
pub fn put_in_place(files: &Files, places: &Places) -> io::Result<()> {
    let folder = &places.folder;
    fs::create_dir_all(folder)?;
    remove_set_aside(folder);
    let mut size = 0;
    for (name, bytes) in [(DLL, files.dll), (WINDOW, files.window), (ICON, files.icon), (LICENCES, files.licences), (SETUP, files.remover)] {
        replace(&folder.join(name), bytes)?;
        size += bytes.len();
    }
    shortcut(&places.shortcut, &folder.join(WINDOW))?;
    entry(places, &folder.join(SETUP), size)?;
    Ok(())
}

/// Leaves only files that are still in use. Windows deletes those at the next start.
pub fn take_away(places: &Places) {
    unsafe { let _ = RegDeleteTreeW(places.root, &HSTRING::from(places.entry.as_str())); }
    let _ = fs::remove_file(&places.shortcut);
    for name in [DLL, WINDOW, ICON, LICENCES, SETUP] {
        let _ = set_aside(&places.folder.join(name));
    }
    remove_set_aside(&places.folder);
    if fs::remove_dir(&places.folder).is_err() {
        at_next_start(&places.folder);
    }
}

/// The new file is complete before the old one goes away.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, bytes)?;
    set_aside(path)?;
    fs::rename(&new, path)
}

/// Open apps keep the old file in use. It cannot be deleted then, but it can be renamed.
fn set_aside(path: &Path) -> io::Result<()> {
    if !path.exists() || fs::remove_file(path).is_ok() {
        return Ok(());
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let old = path.with_file_name(format!("old-{now}-{}", path.file_name().unwrap().to_string_lossy()));
    fs::rename(path, &old)?;
    at_next_start(&old);
    Ok(())
}

fn remove_set_aside(folder: &Path) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        if file.file_name().to_string_lossy().starts_with("old-") {
            let _ = fs::remove_file(file.path());
        }
    }
}

fn at_next_start(path: &Path) {
    unsafe { let _ = MoveFileExW(&HSTRING::from(path), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT); }
}

fn shortcut(at: &Path, target: &Path) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
    }
}

fn entry(places: &Places, setup: &Path, size: usize) -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyW(places.root, &HSTRING::from(places.entry.as_str()), &mut key).ok()?;
        let text = |name: &str, value: &str| {
            let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(&bytes)).ok()
        };
        let number = |name: &str, value: u32| RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&value.to_le_bytes())).ok();
        let setup = setup.display();
        let result = (|| {
            text("DisplayName", "Shobdo")?;
            text("DisplayVersion", VERSION)?;
            text("Publisher", "Shobdo contributors")?;
            text("DisplayIcon", &places.folder.join(ICON).to_string_lossy())?;
            text("InstallLocation", &places.folder.to_string_lossy())?;
            text("URLInfoAbout", env!("CARGO_PKG_REPOSITORY"))?;
            text("UninstallString", &format!("\"{setup}\" --uninstall"))?;
            text("QuietUninstallString", &format!("\"{setup}\" --uninstall --quiet"))?;
            number("EstimatedSize", (size / 1024) as u32)?;
            number("NoModify", 1)?;
            number("NoRepair", 1)
        })();
        let _ = RegCloseKey(key);
        result
    }
}
