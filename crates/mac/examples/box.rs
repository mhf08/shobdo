//! Two text boxes and real key events, typed with the installed Shobdo: `./mac.sh try`.
//! Three ways to press a key, because macOS does not pass every kind on to a keyboard:
//! as the real keyboard does (needs permission, and types into whatever is in front), through this
//! program's own queue, and straight to the box.

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const std::ffi::c_void, code: u16, down: bool) -> *const std::ffi::c_void;
    fn CGEventPost(tap: u32, event: *const std::ffi::c_void);
    fn AXIsProcessTrusted() -> u8;
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Real,
    Queue,
    Direct,
}

#[cfg(target_os = "macos")]
#[path = "../src/sources.rs"]
#[allow(dead_code)]
mod sources;

#[cfg(target_os = "macos")]
fn main() {
    use mac::keys::{read, Modifiers};
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::*;
    use objc2_foundation::*;
    use session::Key;

    let main = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let at = |y: f64, h: f64| NSRect::new(NSPoint::new(0.0, y), NSSize::new(500.0, h));
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), at(0.0, 200.0), NSWindowStyleMask::Titled, NSBackingStoreType::Buffered, false)
    };
    unsafe { window.setReleasedWhenClosed(false) };
    let new_box = |y| {
        let b = NSTextView::initWithFrame(NSTextView::alloc(main), at(y, 90.0));
        window.contentView().unwrap().addSubview(&b);
        b
    };
    let (one, two) = (new_box(105.0), new_box(5.0));
    app.finishLaunching();
    window.center();
    window.makeKeyAndOrderFront(None);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);

    let wait = |seconds: f64| {
        let end = NSDate::dateWithTimeIntervalSinceNow(seconds);
        while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&end), unsafe { NSDefaultRunLoopMode }, true) {
            app.sendEvent(&event);
        }
    };
    let way = std::cell::Cell::new(Way::Real);
    let press = |code: u16, text: &str| {
        for (kind, down) in [(NSEventType::KeyDown, true), (NSEventType::KeyUp, false)] {
            if way.get() == Way::Real {
                // Never into someone else's window.
                if app.isActive() {
                    unsafe { CGEventPost(0, CGEventCreateKeyboardEvent(std::ptr::null(), code, down)) };
                }
                wait(0.03);
                continue;
            }
            let text = NSString::from_str(text);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, &text, &text, false, code,
            ).unwrap();
            if way.get() == Way::Queue {
                app.postEvent_atStart(&event, false);
            } else if down {
                let taken = window.firstResponder().and_then(|r| r.downcast::<NSTextView>().ok()).and_then(|v| v.inputContext()).map(|c| {
                    c.activate();
                    c.handleEvent(&event)
                });
                if taken != Some(true) {
                    print!("  not taken: {code} {taken:?}");
                }
            }
        }
        wait(0.25);
    };
    let write = |text: &str| {
        for c in text.chars() {
            let c = c.to_string();
            let code = (0..50).find(|code| c == " " && *code == 49 || matches!(read(*code, Modifiers::default()), Key::Text(t) if t == c)).unwrap();
            press(code, &c);
        }
    };
    let text = |b: &Retained<NSTextView>| b.string().to_string();

    for _ in 0..12 {
        wait(1.0);
        if app.isActive() {
            break;
        }
        app.activate();
        window.makeKeyAndOrderFront(None);
    }
    println!("active: {}, window in front: {}", app.isActive(), window.isKeyWindow());
    sources::enable();
    sources::select();
    wait(2.0);
    sources::status();
    println!("active: {}, may press real keys: {}", app.isActive(), unsafe { AXIsProcessTrusted() } != 0);

    let mut good = false;
    for next in [Way::Real, Way::Queue, Way::Direct] {
        way.set(next);
        for b in [&one, &two] {
            b.setString(&NSString::new());
        }
        window.makeFirstResponder(Some(&one));
        wait(0.5);
        write("ami");
        let marked = one.markedRange().length;
        println!("{next:?}: ami  [{}], unfinished letters: {marked}", text(&one));
        write(" banglay likhi");
        println!("  banglay likhi  [{}]", text(&one));
        if let Some(path) = std::env::args().nth(1) {
            let _ = std::process::Command::new("screencapture").args(["-x", &format!("{path}/{next:?}.png")]).status();
        }
        // Go to the other box in the middle of a word.
        window.makeFirstResponder(Some(&two));
        wait(0.5);
        write("tumi ");
        println!("  other box      [{}] [{}]", text(&one), text(&two));
        write("ke");
        press(51, "\u{7f}");
        println!("  Backspace      [{}]", text(&two));
        window.makeFirstResponder(None);
        wait(0.3);
        good |= marked > 0 && text(&one) == "আমি বাংলা\u{9df} লিখি" && text(&two) == "তুমি ক";
    }
    println!("{}", if good { "GOOD" } else { "WRONG" });
    std::process::exit(!good as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
