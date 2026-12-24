//! Presses real keys to see whether the installed keyboard switches with Ctrl+Space and F12.
//! Only the key chosen in Settings should change the language.
//! Run it from an ordinary terminal, and do not type meanwhile.
#![allow(unused_imports, dead_code)]

use std::process::Command;
use std::time::{Duration, Instant};

use bangla_tsf::{CLSID_KEYBOARD, GUID_PROFILE};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TITLE: PCWSTR = w!("Shobdo popup test");

fn wait(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn pump() {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

struct Desk {
    profiles: ITfInputProcessorProfileMgr,
    window: HWND,
    by_call: bool,
}

fn press(keys: &[VIRTUAL_KEY]) {
    let key = |k: &VIRTUAL_KEY, flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: flags, ..Default::default() } } };
    let down = keys.iter().map(|k| key(k, KEYBD_EVENT_FLAGS(0)));
    let up = keys.iter().rev().map(|k| key(k, KEYEVENTF_KEYUP));
    let all: Vec<INPUT> = down.chain(up).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

impl Desk {
    fn active(&self) -> TF_INPUTPROCESSORPROFILE {
        let mut p = TF_INPUTPROCESSORPROFILE::default();
        unsafe { let _ = self.profiles.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p); }
        p
    }

    fn report(&self, when: &str) {
        unsafe {
            let p = self.active();
            let here = if p.clsid == CLSID_KEYBOARD { "Shobdo".to_owned() } else { format!("{:04x} layout {:08x}", p.langid, p.hkl.0 as usize as u32) };
            let front = GetForegroundWindow();
            let thread = GetWindowThreadProcessId(front, None);
            let mut class = [0u16; 64];
            let n = GetClassNameW(front, &mut class) as usize;
            println!("{when:<34} here: {here:<26} front window: {:<22} its layout: {:08x}  mine in front: {}", String::from_utf16_lossy(&class[..n]), GetKeyboardLayout(thread).0 as usize as u32, front == self.window);
        }
    }

    fn choose_shobdo(&self) {
        if self.by_call {
            unsafe {
                let result = self.profiles.ActivateProfile(TF_PROFILETYPE_INPUTPROCESSOR, 0x0845, &CLSID_KEYBOARD, &GUID_PROFILE, HKL::default(), TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
                if let Err(e) = result {
                    println!("could not choose Shobdo: {e}");
                }
            }
            return wait(500);
        }
        self.back_to_front();
        for _ in 0..4 {
            if self.active().clsid == CLSID_KEYBOARD {
                return;
            }
            press(&[VK_LWIN, VK_SPACE]);
            wait(900);
        }
        println!("Win+Space did not reach Shobdo");
    }

    fn back_to_front(&self) {
        unsafe {
            let _ = SetForegroundWindow(self.window);
            let _ = SetFocus(GetWindow(self.window, GW_CHILD).ok());
        }
        wait(500);
    }
}

fn close(title_or_class: PCWSTR, by_class: bool) {
    unsafe {
        let found = if by_class { FindWindowW(title_or_class, None) } else { FindWindowW(None, title_or_class) };
        if let Ok(window) = found {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, message, w, l)
}

fn text(window: HWND) -> String {
    let mut text = [0u16; 200];
    let n = unsafe { GetWindowTextW(GetWindow(window, GW_CHILD).unwrap(), &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
        manager.Activate().unwrap();
        LoadLibraryW(w!("Msftedit.dll")).unwrap();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("ShobdoSwitchTest"), ..Default::default() };
        RegisterClassW(&class);
        let window = CreateWindowExW(WS_EX_TOPMOST, class.lpszClassName, TITLE, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 420, 160, None, None, None, None).unwrap();
        CreateWindowExW(Default::default(), w!("RICHEDIT50W"), w!(""), WS_CHILD | WS_VISIBLE, 10, 10, 380, 90, Some(window), None, None, None).unwrap();
        let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).unwrap();
        let desk = Desk { profiles, window, by_call: true };
        let before = desk.active();
        desk.back_to_front();
        desk.report("start");
        desk.choose_shobdo();
        desk.report("Shobdo chosen");
        println!("Shobdo loaded: {}", GetModuleHandleW(w!("bangla_tsf.dll")).is_ok());
        let word = |what: &str| {
            for k in [VK_A, VK_M, VK_I, VK_SPACE] {
                press(&[k]);
                wait(120);
            }
            println!("{what:<22} {:?}", text(window));
        };
        word("ami");
        for (round, keys) in [("Ctrl+Space, ami", &[VK_CONTROL, VK_SPACE][..]), ("again, ami", &[VK_CONTROL, VK_SPACE]), ("F12, ami", &[VK_F12]), ("again, ami", &[VK_F12])] {
            press(keys);
            wait(400);
            word(round);
        }
        let _ = desk.profiles.ActivateProfile(before.dwProfileType, before.langid, &before.clsid, &before.guidProfile, before.hkl, TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
        wait(300);
        let _ = DestroyWindow(window);
    }
}
