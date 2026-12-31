//! The list of keyboards in System Settings (Text Input Sources, a part of Carbon).

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSBundle, NSString};

type Source = *const c_void;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyBundleID: *const c_void;
    static kTISPropertyInputSourceIsEnableCapable: *const c_void;
    static kTISPropertyInputSourceIsSelectCapable: *const c_void;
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
    let ours = NSString::from_str(mac::ID);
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

/// Tells macOS about Shobdo.
pub fn register() -> bool {
    let url = NSBundle::mainBundle().bundleURL();
    say("registered", unsafe { TISRegisterInputSource(Retained::as_ptr(&url).cast()) })
}

/// Asks for a place in the user's list. macOS lets the user decide.
pub fn enable() -> bool {
    with_shobdo(|s| say("asked to enable", unsafe { TISEnableInputSource(s) })).unwrap_or_else(|| say("found", -1))
}

pub fn select() -> bool {
    with_shobdo(|s| say("selected", unsafe { TISSelectInputSource(s) })).unwrap_or_else(|| say("found", -1))
}

unsafe fn is(source: Source, key: *const c_void) -> bool {
    let value = TISGetInputSourceProperty(source, key);
    !value.is_null() && CFBooleanGetValue(value) != 0
}

/// Is it one of the user's keyboards?
#[allow(dead_code)] // for the window
pub fn is_enabled() -> bool {
    with_shobdo(|s| unsafe { is(s, kTISPropertyInputSourceIsEnabled) }).unwrap_or(false)
}

/// The same, and prints all that macOS knows.
pub fn status() -> bool {
    with_shobdo(|s| unsafe {
        let enabled = is(s, kTISPropertyInputSourceIsEnabled);
        println!(
            "found: yes, can be enabled: {}, enabled: {enabled}, can be selected: {}, selected: {}",
            is(s, kTISPropertyInputSourceIsEnableCapable), is(s, kTISPropertyInputSourceIsSelectCapable), is(s, kTISPropertyInputSourceIsSelected)
        );
        enabled
    })
    .unwrap_or_else(|| say("found", -1))
}
