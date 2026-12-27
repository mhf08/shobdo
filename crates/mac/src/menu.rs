//! Shobdo's part of the keyboard menu, at the top of the screen. It has the choices until there is a
//! window for them.

use mac::choices::WORDS_HELP;
use objc2::runtime::Sel;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2::rc::Retained;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuItem};
use objc2_foundation::NSString;
use settings::{Choices, KEY};

/// macOS asks for it again each time it is opened. A click goes to the method of the same name in
/// `controller.rs`.
pub fn menu(main: MainThreadMarker) -> Option<Retained<NSMenu>> {
    let c = Choices::load(KEY);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str("Shobdo"));
    let add = |title: &str, action: Sel, on: bool| {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &NSString::from_str(title), Some(action), &NSString::new())
        };
        item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
        menu.addItem(&item);
    };
    add("Space puts in the exact spelling", sel!(shobdoExact:), c.exact_first);
    add("Keys 1 to 5 choose a suggestion", sel!(shobdoNumbers:), c.number_keys);
    add("Larger list", sel!(shobdoLarge:), c.large_list);
    add("Control + Shift + Space turns selected letters into Bangla", sel!(shobdoTurn:), c.turn);
    add("Remember the suggestions I pick (not in browsers)", sel!(shobdoRemember:), c.remember);
    menu.addItem(&NSMenuItem::separatorItem(main));
    add("My words…", sel!(shobdoWords:), false);
    add("Forget my picks…", sel!(shobdoForget:), false);
    Some(menu)
}

/// Works at the next word.
pub fn change(change: impl FnOnce(&mut Choices)) {
    let mut choices = Choices::load(KEY);
    change(&mut choices);
    let _ = choices.save(KEY);
}

/// Opens the list of own words in TextEdit.
pub fn open_words() {
    let Some(file) = settings::words::file(KEY) else { return };
    if !file.exists() {
        // The mark at the start tells TextEdit that this is Unicode.
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&file, format!("\u{FEFF}{WORDS_HELP}"));
    }
    let _ = std::process::Command::new("/usr/bin/open").arg("-e").arg(file).status();
}

pub fn forget_picks() {
    let Some(main) = MainThreadMarker::new() else { return };
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str("Forget every suggestion you picked?"));
    alert.setInformativeText(&NSString::from_str("Your own words stay."));
    alert.addButtonWithTitle(&NSString::from_str("Forget"));
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    #[allow(deprecated)] // the newer way only asks, and macOS may say no
    NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    if alert.runModal() == NSAlertFirstButtonReturn {
        let _ = settings::picks::forget(KEY);
    }
}
