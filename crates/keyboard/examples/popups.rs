//! Shows which keyboard is active before, during and after popups. Never looks at keys or text.
//! Needs the installed keyboard. Run it from an ordinary terminal, not from a packaged app.
//! It chooses Shobdo and puts the earlier choice back at the end. How it chooses matters:
//! `popups` presses Win+Space as a user does; `popups call` asks the text system, which leaves the
//! layout of the window as it was. `popups layout` presses Win+Space, then gives this window US
//! keys with the Bangla language, and tries only the popup of the same program.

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

fn main() {
    unsafe {
        if std::env::args().nth(1).as_deref() == Some("box") {
            MessageBoxW(None, w!("A popup from another program. It closes by itself."), w!("Shobdo popup from outside"), MB_OK | MB_SETFOREGROUND);
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
        manager.Activate().unwrap();
        LoadLibraryW(w!("Msftedit.dll")).unwrap();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("ShobdoPopupTest"), ..Default::default() };
        RegisterClassW(&class);
        let window = CreateWindowExW(WS_EX_TOPMOST, class.lpszClassName, TITLE, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 420, 160, None, None, None, None).unwrap();
        CreateWindowExW(Default::default(), w!("RICHEDIT50W"), w!(""), WS_CHILD | WS_VISIBLE, 10, 10, 380, 90, Some(window), None, None, None).unwrap();
        let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).unwrap();
        let desk = Desk { profiles, window, by_call: std::env::args().nth(1).as_deref() == Some("call") };
        let before = desk.active();
        desk.back_to_front();
        desk.report("start");
        desk.choose_shobdo();
        desk.report("Shobdo chosen");
        println!("Shobdo loaded in this program: {}", GetModuleHandleW(w!("bangla_tsf.dll")).is_ok());
        // Keys we pass on, such as those of a password, must stay English letters.
        let mut letters = [0u16; 8];
        let n = ToUnicodeEx(VK_A.0 as u32, 0x1E, &[0; 256], &mut letters, 0, Some(GetKeyboardLayout(0)));
        println!("a passed-on A key types: {:?}", String::from_utf16_lossy(&letters[..n.max(0) as usize]));

        let me = std::env::current_exe().unwrap();
        let by_layout = std::env::args().nth(1).as_deref() == Some("layout");
        for (name, how) in [("popup of the same program", 0), ("popup of another program", 1), ("window of a 32-bit program", 2), ("Start menu (Win key)", 3)] {
            desk.choose_shobdo();
            desk.back_to_front();
            if by_layout {
                if how > 0 {
                    break;
                }
                println!("\nlayout 04090845 for this window: {:?}", ActivateKeyboardLayout(HKL(0x0409_0845 as *mut _), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)).is_ok());
                wait(300);
                desk.report("after the layout");
                desk.choose_shobdo();
            }
            println!();
            desk.report("before");
            match how {
                0 => {
                    // A message box runs its own loop, so another thread closes it.
                    let owner = window.0 as usize;
                    let front = std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(1200));
                        let front = GetForegroundWindow();
                        let layout = GetKeyboardLayout(GetWindowThreadProcessId(front, None)).0 as usize as u32;
                        close(w!("Shobdo popup inside"), false);
                        (front.0 as usize != owner, layout)
                    });
                    MessageBoxW(Some(window), w!("A popup. It closes by itself."), w!("Shobdo popup inside"), MB_OK);
                    let (popup_in_front, layout) = front.join().unwrap();
                    println!("{name}: popup in front: {popup_in_front}, its layout: {layout:08x}");
                }
                1 => {
                    let mut child = Command::new(&me).arg("box").spawn().unwrap();
                    wait(1500);
                    desk.report(name);
                    close(w!("Shobdo popup from outside"), false);
                    let _ = child.wait();
                }
                2 => {
                    let mut child = Command::new("C:\\Windows\\SysWOW64\\charmap.exe").spawn().unwrap();
                    wait(2000);
                    desk.report(name);
                    let _ = child.kill();
                    let _ = child.wait();
                }
                _ => {
                    press(&[VK_LWIN]);
                    wait(1500);
                    desk.report(name);
                    press(&[VK_LWIN]);
                }
            }
            wait(400);
            desk.report("closed");
            desk.back_to_front();
            desk.report("back in the first window");
        }
        let kind = before.dwProfileType;
        let _ = desk.profiles.ActivateProfile(kind, before.langid, &before.clsid, &before.guidProfile, before.hkl, TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
        wait(300);
        println!();
        desk.report("earlier keyboard put back");
        let _ = DestroyWindow(window);
    }
}
