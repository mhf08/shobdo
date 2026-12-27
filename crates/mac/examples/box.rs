//! Two text boxes and real key events, typed with the installed Shobdo: `./mac.sh try`.
//! The events stay inside this program, so it needs no permission and cannot type anywhere else.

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
    let press = |code: u16, text: &str| {
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let text = NSString::from_str(text);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, &text, &text, false, code,
            );
            app.postEvent_atStart(&event.unwrap(), false);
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

    wait(2.0);
    println!("window in front: {}", window.isKeyWindow());
    sources::enable();
    sources::select();
    wait(2.0);
    sources::status();
    window.makeFirstResponder(Some(&one));
    wait(0.5);

    write("ami");
    let marked = one.markedRange();
    println!("ami            [{}], unfinished letters: {}", text(&one), marked.length);
    write(" banglay likhi");
    println!("banglay likhi  [{}]", text(&one));
    if let Some(path) = std::env::args().nth(1) {
        let _ = std::process::Command::new("screencapture").args(["-x", &path]).status();
    }
    // Go to the other box in the middle of a word.
    window.makeFirstResponder(Some(&two));
    wait(0.5);
    write("tumi ");
    println!("other box      [{}] [{}]", text(&one), text(&two));
    press(51, "\u{7f}");
    write("ke");
    press(51, "\u{7f}");
    println!("Backspace      [{}]", text(&two));

    let good = marked.length > 0 && text(&one) == "আমি বাংলা\u{9df} লিখি" && text(&two).starts_with("তুমি") && !text(&two).contains("লিখি");
    println!("{}", if good { "GOOD" } else { "WRONG" });
    std::process::exit(!good as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
