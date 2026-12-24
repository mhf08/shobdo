//! `shobdo-setup.exe`: installs, updates and removes Shobdo. One file, no downloads.
//!
//! It starts with ordinary rights. Only the part that changes the whole PC asks Windows for more,
//! by starting this program once again. The keyboard list belongs to the user, so that part must
//! not run as administrator: it could be a different person's account.
#![windows_subsystem = "windows"]

#[allow(dead_code)]
#[path = "../../settings/src/system.rs"]
mod system;

use std::path::PathBuf;
use std::process::{exit, Command};

use setup::{Files, Places, DLL, VERSION, WINDOW};
use windows::core::{w, Result, BOOL, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[cfg(feature = "payload")]
const FILES: Files = Files {
    dll: include_bytes!(concat!(env!("SHOBDO_PAYLOAD"), "/bangla_tsf.dll")),
    window: include_bytes!(concat!(env!("SHOBDO_PAYLOAD"), "/shobdo-settings.exe")),
    icon: include_bytes!("../../../assets/shobdo.ico"),
    licences: include_bytes!(concat!(env!("SHOBDO_PAYLOAD"), "/Licences.txt")),
    remover: include_bytes!(concat!(env!("SHOBDO_PAYLOAD"), "/shobdo-setup.exe")),
};
#[cfg(not(feature = "payload"))]
const FILES: Files = Files { dll: &[], window: &[], icon: &[], licences: &[], remover: &[] };

fn main() {
    // Never load a library from the folder this was downloaded to.
    unsafe { let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); }
    let has = |name: &str| std::env::args().skip(1).any(|a| a.eq_ignore_ascii_case(name));
    let quiet = has("--quiet");
    let done = if has("--machine-install") {
        exit(code(machine_install()))
    } else if has("--machine-uninstall") {
        exit(code(machine_uninstall()))
    } else if has("--uninstall") {
        uninstall(quiet)
    } else {
        install(quiet)
    };
    if let Err(e) = done {
        let cancelled = e.code() == ERROR_CANCELLED.to_hresult();
        if !quiet && !cancelled {
            say(w!("Shobdo could not finish"), &format!("Windows reported: {} ({:08X}).\nTry again after restarting the PC.", e.message(), e.code().0), TD_ERROR_ICON);
        }
        exit(if cancelled { ERROR_CANCELLED.0 as i32 } else { 1 });
    }
}

fn code(result: Result<()>) -> i32 {
    result.map_or_else(|e| e.code().0, |_| 0)
}

fn install(quiet: bool) -> Result<()> {
    let places = Places::of_this_pc()?;
    let update = places.installed();
    if FILES.dll.is_empty() {
        return Err(windows::core::Error::new(E_FAIL, "this installer was built without its files"));
    }
    if !is_64_bit_intel() {
        if !quiet {
            say(w!("Shobdo does not work on this PC yet"), "It needs a 64-bit Windows on an Intel or AMD processor.", TD_ERROR_ICON);
        }
        exit(1);
    }
    let version = VERSION.strip_suffix(".0").unwrap_or(VERSION);
    if !quiet {
        let what = format!("{} Shobdo {version}", if update { "Update to" } else { "Install" });
        let about = "Type Bangla by its sound, in any app. Shobdo works without the internet and never sends what you type.\n\nWindows will ask for permission.";
        if !ask(&what, about, if update { w!("Update") } else { w!("Install") }, None).0 {
            return Ok(());
        }
    }
    as_administrator("--machine-install")?;
    if !system::add_to_keyboard_list() {
        return Err(windows::core::Error::new(E_FAIL, "Shobdo is installed, but Windows did not add it to your keyboards. Open Shobdo from the Start menu to add it"));
    }
    if !quiet {
        let _ = Command::new(places.folder.join(WINDOW)).spawn();
        if update {
            say(w!("Shobdo is up to date"), "Close and reopen the apps you type in.", TD_INFORMATION_ICON);
        }
    }
    Ok(())
}

fn uninstall(quiet: bool) -> Result<()> {
    let mut forget = false;
    if !quiet {
        let (yes, checked) = ask("Remove Shobdo?", "It leaves your keyboard list and this PC.", w!("Remove"), Some(w!("Also delete my own words and settings")));
        if !yes {
            return Ok(());
        }
        forget = checked;
    }
    // The question about rights comes first: without them nothing may change.
    as_administrator("--machine-uninstall")?;
    system::remove_from_keyboard_list();
    if forget {
        unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(settings::KEY)); }
        settings::picks::remove(settings::KEY);
    }
    if !quiet {
        say(w!("Shobdo is removed"), "Files that open apps still use go away when you restart the PC.", TD_INFORMATION_ICON);
    }
    Ok(())
}

fn machine_install() -> Result<()> {
    let places = Places::of_this_pc()?;
    setup::put_in_place(&FILES, &places)?;
    register(places.folder.join(DLL), &["/s"])
}

fn machine_uninstall() -> Result<()> {
    let places = Places::of_this_pc()?;
    if places.installed() {
        register(places.folder.join(DLL), &["/u", "/s"])?;
    }
    setup::take_away(&places);
    Ok(())
}

/// The keyboard tells Windows about itself.
fn register(dll: PathBuf, how: &[&str]) -> Result<()> {
    let mut system = [0u16; MAX_PATH as usize];
    let len = unsafe { GetSystemDirectoryW(Some(&mut system)) } as usize;
    let program = PathBuf::from(String::from_utf16_lossy(&system[..len])).join("regsvr32.exe");
    let status = Command::new(program).args(how).arg(dll).status()?;
    if status.success() { Ok(()) } else { Err(windows::core::Error::new(E_FAIL, "Windows did not accept the keyboard")) }
}

/// Starts this program again with administrator rights and waits. Windows asks the user.
fn as_administrator(job: &str) -> Result<()> {
    unsafe {
        let me = HSTRING::from(std::env::current_exe()?.as_path());
        let job = HSTRING::from(job);
        let mut start = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(me.as_ptr()),
            lpParameters: PCWSTR(job.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut start)?;
        WaitForSingleObject(start.hProcess, INFINITE);
        let mut code = 1;
        let result = GetExitCodeProcess(start.hProcess, &mut code);
        let _ = CloseHandle(start.hProcess);
        result?;
        HRESULT(code as i32).ok()
    }
}

/// Apps on ARM PCs would need a keyboard of their own kind.
fn is_64_bit_intel() -> bool {
    let (mut mine, mut native) = (IMAGE_FILE_MACHINE::default(), IMAGE_FILE_MACHINE::default());
    unsafe { IsWow64Process2(GetCurrentProcess(), &mut mine, Some(&mut native)).is_err() || native == IMAGE_FILE_MACHINE_AMD64 }
}

fn ask(what: &str, about: &str, yes: PCWSTR, check: Option<PCWSTR>) -> (bool, bool) {
    const YES: i32 = 100;
    let (what, about) = (HSTRING::from(what), HSTRING::from(about));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: YES, pszButtonText: yes }];
    let dialog = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        hInstance: unsafe { GetModuleHandleW(None) }.unwrap_or_default().into(),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: PCWSTR(1 as *const u16) }, // our logo, see build.rs
        pszWindowTitle: w!("Shobdo"),
        pszMainInstruction: PCWSTR(what.as_ptr()),
        pszContent: PCWSTR(about.as_ptr()),
        cButtons: 1,
        pButtons: buttons.as_ptr(),
        nDefaultButton: YES,
        pszVerificationText: check.unwrap_or(PCWSTR::null()),
        ..Default::default()
    };
    let (mut pressed, mut checked) = (0, BOOL(0));
    let shown = unsafe { TaskDialogIndirect(&dialog, Some(&mut pressed), None, Some(&mut checked)) };
    (shown.is_ok() && pressed == YES, checked.as_bool())
}

fn say(what: PCWSTR, about: &str, icon: PCWSTR) {
    unsafe { let _ = TaskDialog(None, None, w!("Shobdo"), what, &HSTRING::from(about), TDCBF_OK_BUTTON, icon, None); }
}
