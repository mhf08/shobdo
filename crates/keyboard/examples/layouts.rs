//! Prints what Windows knows about Shobdo's layout. Changes nothing outside this program.
//! Run it from an ordinary terminal, with the keyboard installed.

use bangla_tsf::{CLSID_KEYBOARD, GUID_PROFILE};
use windows::core::{w, Interface};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::*;

fn hex(layout: HKL) -> String {
    format!("{:08x}", layout.0 as usize as u32)
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let loaded = || {
            let mut list = [HKL::default(); 32];
            let n = GetKeyboardLayoutList(Some(&mut list)) as usize;
            list[..n].iter().map(|l| hex(*l)).collect::<Vec<_>>()
        };
        println!("loaded layouts: {:?}, this thread: {}", loaded(), hex(GetKeyboardLayout(0)));
        let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).unwrap();
        let mut p = TF_INPUTPROCESSORPROFILE::default();
        println!("Shobdo known: {:?}", profiles.GetProfile(TF_PROFILETYPE_INPUTPROCESSOR, 0x0845, &CLSID_KEYBOARD, &GUID_PROFILE, HKL::default(), &mut p));
        println!("substitute: {}, layout: {}, flags: {:x}", hex(p.hklSubstitute), hex(p.hkl), p.dwFlags);
        // What the text system would use in place of the missing Bangla (Bangladesh) layout.
        let ask = profiles.cast::<ITfInputProcessorProfileSubstituteLayout>().and_then(|p| p.GetSubstituteKeyboardLayout(&CLSID_KEYBOARD, 0x0845, &GUID_PROFILE));
        println!("substitute, asked directly: {:?}", ask.map(hex));
        for language in [0x0409u16, 0x0845] {
            let Ok(all) = profiles.EnumProfiles(language) else { continue };
            let mut one = [TF_INPUTPROCESSORPROFILE::default()];
            let mut n = 0;
            while all.Next(&mut one, &mut n).is_ok() && n == 1 {
                let p = &one[0];
                if p.dwFlags & TF_IPP_FLAG_ENABLED != 0 {
                    println!("  {language:04x}: kind {}, layout {}, substitute {}, flags {:x}, Shobdo {}", p.dwProfileType, hex(p.hkl), hex(p.hklSubstitute), p.dwFlags, p.clsid == CLSID_KEYBOARD);
                }
            }
        }
        // Only for this thread: can Windows use US keys with the Bangla language?
        for (name, layout) in [("04090845", 0x0409_0845usize), ("08450845", 0x0845_0845)] {
            let old = ActivateKeyboardLayout(HKL(layout as *mut _), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0));
            println!("activate {name}: {}, now {}", if old.is_ok() { "yes" } else { "refused" }, hex(GetKeyboardLayout(0)));
        }
        println!("load 00000845: {:?}, then loaded: {:?}", LoadKeyboardLayoutW(w!("00000845"), KLF_NOTELLSHELL).map(hex), loaded());
        let mut letters = [0u16; 8];
        let n = ToUnicodeEx(VK_A.0 as u32, 0x1E, &[0; 256], &mut letters, 0, Some(GetKeyboardLayout(0)));
        println!("the A key here types {:?}", String::from_utf16_lossy(&letters[..n.max(0) as usize]));
    }
}
