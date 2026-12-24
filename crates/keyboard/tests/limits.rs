//! The promises made in docs/design.md. Run in release mode: `./dev.ps1 check`.

mod common;

use std::path::PathBuf;
use std::time::Instant;

use common::TextBox;
use windows::core::{s, Interface, HRESULT, HSTRING, GUID};
use windows::Win32::System::Com::IClassFactory;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_RETURN};
use windows::Win32::UI::TextServices::ITfTextInputProcessorEx;

const MB: usize = 1024 * 1024;

fn dll() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/release/bangla_tsf.dll")
}

/// Names of the DLLs a program file loads.
fn imports(file: &[u8]) -> Vec<String> {
    let u16_at = |o: usize| u16::from_le_bytes(file[o..o + 2].try_into().unwrap()) as usize;
    let u32_at = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap()) as usize;
    let pe = u32_at(60);
    let sections = pe + 24 + u16_at(pe + 20);
    let offset = |rva: usize| {
        (0..u16_at(pe + 6))
            .map(|i| sections + 40 * i)
            .find(|s| (u32_at(s + 12)..u32_at(s + 12) + u32_at(s + 16)).contains(&rva))
            .map(|s| rva - u32_at(s + 12) + u32_at(s + 20))
            .unwrap()
    };
    let name = |rva: usize| file[offset(rva)..].iter().take_while(|b| **b != 0).map(|b| b.to_ascii_lowercase() as char).collect();
    let mut names = Vec::new();
    // Directory 1 lists normal imports, 13 delayed ones.
    for (directory, size, field) in [(1, 20, 12), (13, 32, 4)] {
        let rva = u32_at(pe + 24 + 112 + 8 * directory);
        if rva != 0 {
            names.extend((0..).map(|i| u32_at(offset(rva) + size * i + field)).take_while(|n| *n != 0).map(name));
        }
    }
    names
}

#[test]
#[ignore = "needs the release build"]
fn the_file_is_small_and_has_no_networking() {
    let file = std::fs::read(dll()).unwrap();
    println!("size {:.2} MB", file.len() as f64 / MB as f64);
    assert!(file.len() <= 4 * MB);
    let names = imports(&file);
    println!("uses {names:?}");
    let window = std::fs::read(dll().with_file_name("shobdo-settings.exe")).unwrap();
    println!("settings window: size {:.2} MB, uses {:?}", window.len() as f64 / MB as f64, imports(&window));
    assert!(window.len() <= MB);
    let setup = std::fs::read(dll().with_file_name("shobdo-setup.exe")).unwrap();
    println!("installer: size {:.2} MB, uses {:?}", setup.len() as f64 / MB as f64, imports(&setup));
    assert!(setup.len() <= 6 * MB);
    for (name, file) in [("keyboard", &file), ("window", &window), ("installer", &setup)] {
        let text = String::from_utf8_lossy(file).to_lowercase();
        for own in [env!("CARGO_MANIFEST_DIR").to_lowercase().replace("\\crates\\keyboard", ""), "\\users\\".into()] {
            assert!(!text.contains(&own), "the {name} names a folder of this PC: {own}");
        }
    }
    for file in [&file, &window, &setup] {
        let flags = u16::from_le_bytes(file[60..64].try_into().map(u32::from_le_bytes).map(|pe| [file[pe as usize + 94], file[pe as usize + 95]]).unwrap());
        assert_eq!(flags & 0x0160, 0x0160, "random addresses and no code in data"); // HIGH_ENTROPY_VA, DYNAMIC_BASE, NX_COMPAT
        println!("control flow guard: {}", flags & 0x4000 != 0);
        assert!(flags & 0x4000 != 0 || !cfg!(target_env = "msvc"), "GitHub's build must have control flow guard");
    }
    let names = [names, imports(&window), imports(&setup)].concat();
    assert!(!names.iter().any(|n| n.starts_with("vcruntime") || n.starts_with("msvcp")), "not every PC has these");
    assert!(names.contains(&"user32.dll".to_string()));
    for banned in ["ws2_32", "winhttp", "wininet", "urlmon", "wsock32", "websocket", "iphlpapi", "dnsapi", "mswsock"] {
        assert!(!names.iter().any(|n| n.contains(banned)), "{banned} is a networking library");
    }
}

#[test]
#[ignore = "needs the release build"]
fn windows_can_load_it() {
    unsafe {
        let module = LoadLibraryW(&HSTRING::from(dll().canonicalize().unwrap().as_os_str())).unwrap();
        for name in [s!("DllCanUnloadNow"), s!("DllRegisterServer"), s!("DllUnregisterServer")] {
            assert!(GetProcAddress(module, name).is_some());
        }
        type Get = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut std::ffi::c_void) -> HRESULT;
        let get: Get = std::mem::transmute(GetProcAddress(module, s!("DllGetClassObject")).unwrap());
        let mut factory = std::ptr::null_mut();
        get(&bangla_tsf::CLSID_KEYBOARD, &IClassFactory::IID, &mut factory).ok().unwrap();
        let service: ITfTextInputProcessorEx = IClassFactory::from_raw(factory).CreateInstance(None).unwrap();
        drop(service);
    }
}

fn memory() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut _, m.cb).unwrap() };
    m.PrivateUsage
}

fn report(name: &str, mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    let at = |p: f64| times[((times.len() - 1) as f64 * p) as usize];
    println!("{name}: {} keys, half under {:.2} ms, 99% under {:.2} ms, worst {:.1} ms", times.len(), at(0.5), at(0.99), at(1.0));
    at(0.99)
}

/// One refresh of a 60 Hz screen: a letter can never appear sooner than that.
const REFRESH: f64 = 1000.0 / 60.0;

/// Two limits. The keyboard itself, with Windows' text system but no app, and
/// the whole keypress in a real text box, drawing and suggestion list included.
/// Most of the second is the box redrawing the word, which no keyboard avoids.
#[test]
#[ignore = "needs the release build"]
fn fast_and_light() {
    let desk = TextBox::new();
    let before = memory();
    let words = ["ami", "tumi", "bangladesh", "bishwobidyaloy", "kemon", "shundor", "porikkha", "OgrogoNno", "mukti", "boi"];
    let (_document, memory_only) = desk.document_without_app();
    let (mut alone, mut in_box, mut plain) = (Vec::new(), Vec::new(), Vec::new());
    let ms = |start: Instant| start.elapsed().as_secs_f64() * 1000.0;
    for _ in 0..25 {
        desk.clear();
        for word in words {
            for b in word.bytes() {
                let key = VIRTUAL_KEY(b.to_ascii_uppercase() as u16);
                let start = Instant::now();
                assert!(desk.press_in(&memory_only, key));
                alone.push(ms(start));
            }
            assert!(!desk.press_in(&memory_only, VK_RETURN));
            for b in word.bytes() {
                let start = Instant::now();
                assert!(desk.press(VIRTUAL_KEY(b.to_ascii_uppercase() as u16)));
                in_box.push(ms(start));
            }
            desk.space();
        }
        let text = desk.text();
        desk.clear();
        for c in text.encode_utf16() {
            let start = Instant::now();
            desk.plain_character(c);
            plain.push(ms(start));
        }
    }
    println!("first key, which loads the dictionary: {:.1} ms", alone[0]);
    let alone = report("the keyboard itself", alone);
    let in_box = report("in a text box, with all drawing", in_box);
    report("the text box without a keyboard", plain);
    let added = memory().saturating_sub(before);
    println!("added memory {:.1} MB", added as f64 / MB as f64);
    assert!(alone < 5.0);
    assert!(in_box < REFRESH);
    assert!(added < 10 * MB);
}
