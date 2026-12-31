//! Shobdo's part of the keyboard menu, at the top of the screen.

use objc2::rc::Retained;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSMenu, NSMenuItem};
use objc2_foundation::{NSBundle, NSString};

/// A click goes to the method of the same name in `controller.rs`.
pub fn menu(main: MainThreadMarker) -> Option<Retained<NSMenu>> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str("Shobdo"));
    let title = NSString::from_str("Shobdo settings, words and guide…");
    let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &title, Some(sel!(shobdoWindow:)), &NSString::new()) };
    menu.addItem(&item);
    Some(menu)
}

/// The window is a program of its own: Shobdo can only be typed with in other programs.
pub fn open_window() {
    let window = format!("{}/Contents/Helpers/Shobdo.app", NSBundle::mainBundle().bundlePath());
    let _ = std::process::Command::new("/usr/bin/open").arg(window).status();
}
