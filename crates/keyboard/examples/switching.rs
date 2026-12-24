//! Presses real keys to see whether the installed keyboard switches with Ctrl+Space and turns
//! selected letters into Bangla with Ctrl+Shift+Space.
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

/// Keys go to whatever window is in front. Without this they can end up in the user's own text.
fn check_front() {
    let ours = unsafe {
        let mut class = [0u16; 64];
        let n = GetClassNameW(GetForegroundWindow(), &mut class) as usize;
        String::from_utf16_lossy(&class[..n]) == "ShobdoSwitchTest" || title().starts_with("shobdo:")
    };
    if !ours {
        println!("STOPPED: another window is in front");
        std::process::exit(1);
    }
}

fn press(keys: &[VIRTUAL_KEY]) {
    check_front();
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

fn title() -> String {
    let mut text = [0u16; 300];
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

/// The same in a browser. Its page shows the text of its box in the title: `shobdo:text|`.
fn other_app(program: &str, arguments: &[String]) {
    let mut child = Command::new(program).args(arguments).spawn().unwrap();
    let start = Instant::now();
    while !title().starts_with("shobdo:") && start.elapsed().as_secs() < 15 {
        wait(200);
    }
    wait(1500);
    let say = |what: &str| println!("{what:<22} {}", title());
    let ours = || title().starts_with("shobdo:");
    let keys = |list: &[&[VIRTUAL_KEY]]| {
        for k in list {
            if ours() {
                press(k);
            }
            wait(150);
        }
        wait(300);
    };
    println!("layout there: {:08x}", unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)).0 as usize as u32 });
    const AMI: [&[VIRTUAL_KEY]; 4] = [&[VK_A], &[VK_M], &[VK_I], &[VK_SPACE]];
    keys(&AMI);
    say("ami");
    keys(&[&[VK_CONTROL, VK_SPACE]]);
    keys(&AMI);
    say("Ctrl+Space, ami");
    keys(&[&[VK_CONTROL, VK_A], &[VK_BACK]]);
    keys(&AMI);
    keys(&AMI);
    say("in English");
    keys(&[&[VK_CONTROL, VK_A], &[VK_CONTROL, VK_SHIFT, VK_SPACE]]);
    say("Ctrl+Shift+Space");
    keys(&[&[VK_CONTROL, VK_Z]]);
    say("undone");
    keys(&[&[VK_CONTROL, VK_A], &[VK_BACK]]);
    keys(&AMI);
    say("now, ami");
    if ours() {
        press(&[VK_CONTROL, VK_W]);
    }
    wait(500);
    let _ = child.kill();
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
        for (round, keys) in [("Ctrl+Space, ami", &[VK_CONTROL, VK_SPACE]), ("again, ami", &[VK_CONTROL, VK_SPACE])] {
            press(keys);
            wait(400);
            word(round);
        }
        // 4 is the mark of a box of an older program, which shows a keyboard an empty document.
        match manager.GetFocus().and_then(|d| d.GetTop()).and_then(|c| c.GetStatus()) {
            Ok(status) => println!("kind of document {:x} {:x}", status.dwDynamicFlags, status.dwStaticFlags),
            Err(e) => println!("no document: {e}"),
        }
        // Letters typed in English, selected, and turned into Bangla.
        press(&[VK_CONTROL, VK_SPACE]);
        wait(300);
        press(&[VK_CONTROL, VK_A]);
        press(&[VK_BACK]);
        word("in English");
        press(&[VK_CONTROL, VK_A]);
        wait(200);
        press(&[VK_CONTROL, VK_SHIFT, VK_SPACE]);
        wait(400);
        println!("{:<22} {:?}", "Ctrl+Shift+Space", text(window));
        if let Some(start) = std::env::args().nth(1) {
            other_app(&start, &std::env::args().skip(2).collect::<Vec<_>>());
        }
        let _ = desk.profiles.ActivateProfile(before.dwProfileType, before.langid, &before.clsid, &before.guidProfile, before.hkl, TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
        wait(300);
        let _ = DestroyWindow(window);
    }
}
