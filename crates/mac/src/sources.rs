//! The list of keyboards in System Settings (Text Input Sources, a part of Carbon).

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSBundle, NSString};

type Source = *const c_void;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyBundleID: *const c_void;
    static kTISPropertyInputSourceIsEnabled: *const c_void;
    static kTISPropertyInputSourceIsSelected: *const c_void;
    fn TISRegisterInputSource(url: *const c_void) -> i32;
    fn TISCreateInputSourceList(properties: *const c_void, all: u8) -> *mut NSArray<AnyObject>;
    fn TISGetInputSourceProperty(source: Source, key: *const c_void) -> *const c_void;
    fn TISEnableInputSource(source: Source) -> i32;
    fn TISSelectInputSource(source: Source) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFBooleanGetValue(value: *const c_void) -> u8;
}

/// Runs `f` with Shobdo, if macOS knows it.
fn with_shobdo<T>(f: impl FnOnce(Source) -> T) -> Option<T> {
    let ours = NSBundle::mainBundle().bundleIdentifier()?;
    unsafe {
        let list = Retained::from_raw(TISCreateInputSourceList(std::ptr::null(), 1))?;
        let shobdo = list.iter().find(|s| {
            let id = TISGetInputSourceProperty(Retained::as_ptr(s).cast(), kTISPropertyBundleID).cast::<NSString>();
            id.as_ref().is_some_and(|id| id.isEqualToString(&ours))
        })?;
        Some(f(Retained::as_ptr(&shobdo).cast()))
    }
}

fn say(what: &str, code: i32) -> bool {
    println!("{what}: {}", if code == 0 { "yes".to_owned() } else { format!("no, error {code}") });
    code == 0
}

/// Tells macOS about Shobdo and puts it in the user's list. Needs no sign-out.
pub fn register() -> bool {
    let url = NSBundle::mainBundle().bundleURL();
    let registered = say("registered", unsafe { TISRegisterInputSource(Retained::as_ptr(&url).cast()) });
    let enabled = with_shobdo(|s| say("enabled", unsafe { TISEnableInputSource(s) }));
    registered && enabled.unwrap_or_else(|| say("found", -1))
}

pub fn select() -> bool {
    with_shobdo(|s| say("selected", unsafe { TISSelectInputSource(s) })).unwrap_or_else(|| say("found", -1))
}

pub fn status() -> bool {
    with_shobdo(|s| unsafe {
        let is = |key| CFBooleanGetValue(TISGetInputSourceProperty(s, key)) != 0;
        println!("found: yes, enabled: {}, selected: {}", is(kTISPropertyInputSourceIsEnabled), is(kTISPropertyInputSourceIsSelected));
        true
    })
    .unwrap_or_else(|| say("found", -1))
}
