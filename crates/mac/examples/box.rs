//! Two text boxes and real key events, typed with the installed Shobdo: `./mac.sh try`.
//!
//! macOS does not pass every kind of key event on to a keyboard, so there are two ways to press one:
//! `Helper`: a second copy of this program (`box --press`), started where it may press real keys.
//! They go to whatever is in front, so this program asks for one only while it is in front itself.
//! `System`: an event made by the system, handed to the box.

#[cfg(target_os = "macos")]
#[repr(C)]
struct SystemEvent {
    _hidden: [u8; 0],
}
#[cfg(target_os = "macos")]
unsafe impl objc2::RefEncode for SystemEvent {
    const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("__CGEvent", &[]));
}

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const std::ffi::c_void, code: u16, down: bool) -> *const SystemEvent;
    fn CGEventCreateMouseEvent(source: *const std::ffi::c_void, kind: u32, at: objc2_foundation::NSPoint, button: u32) -> *const SystemEvent;
    fn CGEventSetIntegerValueField(event: *const SystemEvent, field: u32, value: i64);
    fn CGEventSetFlags(event: *const SystemEvent, flags: u64);
    fn CGEventPost(tap: u32, event: *const SystemEvent);
    fn AXIsProcessTrusted() -> u8;
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Helper,
    System,
}

/// Where the box asks the helper for keys: a code and the modifiers on each line, or "click x y".
#[cfg(target_os = "macos")]
const WISHES: &str = "/tmp/shobdo-box-keys";

/// Presses the keys the box asks for, until it is stopped.
#[cfg(target_os = "macos")]
fn help() -> ! {
    use std::thread::sleep;
    use std::time::Duration;
    let may = unsafe { AXIsProcessTrusted() } != 0;
    println!("the helper may press real keys: {may}");
    let mut done = 0;
    loop {
        let wishes = std::fs::read_to_string(WISHES).unwrap_or_default();
        for wish in wishes.lines().skip(done) {
            done += 1;
            let n: Vec<f64> = wish.split(' ').filter_map(|n| n.parse().ok()).collect();
            let [a, b] = n[..] else { continue };
            if wish.starts_with("click") && may {
                // A hand moves the mouse there first.
                unsafe { CGEventPost(0, CGEventCreateMouseEvent(std::ptr::null(), 5, objc2_foundation::NSPoint::new(a, b), 0)) };
                sleep(Duration::from_millis(100));
            }
            for down in [true, false] {
                unsafe {
                    let event = if wish.starts_with("click") {
                        let event = CGEventCreateMouseEvent(std::ptr::null(), if down { 1 } else { 2 }, objc2_foundation::NSPoint::new(a, b), 0);
                        CGEventSetIntegerValueField(event, 1, 1); // one click, not a double one
                        event
                    } else {
                        let event = CGEventCreateKeyboardEvent(std::ptr::null(), a as u16, down);
                        CGEventSetFlags(event, b as u64);
                        event
                    };
                    if may {
                        CGEventPost(0, event);
                    }
                }
                sleep(Duration::from_millis(10));
            }
        }
        sleep(Duration::from_millis(20));
    }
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

    if std::env::args().nth(1).as_deref() == Some("--press") {
        help();
    }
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
    let way = std::cell::Cell::new(Way::Helper);
    let ask = |wish: String| {
        use std::io::Write;
        if app.isActive() {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(WISHES).unwrap();
            writeln!(file, "{wish}").unwrap();
        }
        wait(0.5);
    };
    let press = |code: u16| {
        if way.get() == Way::Helper {
            return ask(format!("{code} 0"));
        }
        let event = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), code, true) };
        let event: Option<Retained<NSEvent>> = unsafe { objc2::msg_send![objc2::class!(NSEvent), eventWithCGEvent: event] };
        app.sendEvent(&event.unwrap());
        wait(0.25);
    };
    let write = |text: &str| {
        for c in text.chars() {
            let c = c.to_string();
            let code = (0..50).find(|code| c == " " && *code == 49 || matches!(read(*code, Modifiers::default()), Key::Text(t) if t == c)).unwrap();
            press(code);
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

    let mut good = false;
    for next in [Way::Helper, Way::System] {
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
        press(51);
        println!("  Backspace      [{}]", text(&two));
        window.makeFirstResponder(None);
        wait(0.3);
        good |= marked > 0 && text(&one) == "আমি বাংলা\u{9df} লিখি" && text(&two) == "তুমি ক";
    }

    // The list: a number key, a click, and what is remembered.
    way.set(Way::Helper);
    let start = |letters: &str| {
        one.setString(&NSString::new());
        window.makeFirstResponder(Some(&one));
        wait(0.5);
        write(letters);
        text(&one)
    };
    // Do clicks of this test arrive at all? One on the second box must move the caret there.
    let top = objc2_app_kit::NSScreen::screens(main).objectAtIndex(0).frame().size.height;
    window.makeFirstResponder(Some(&one));
    let at = window.convertRectToScreen(two.convertRect_toView(two.bounds(), None));
    ask(format!("click {} {}", at.origin.x + 100.0, top - at.origin.y - at.size.height / 2.0));
    let clicks = window.firstResponder().is_some_and(|r| Retained::as_ptr(&r).cast::<()>() == Retained::as_ptr(&two).cast::<()>());
    println!("clicks arrive: {clicks}; the mouse is at {:?}, the box at {at:?}", NSEvent::mouseLocation());
    if !app.isActive() {
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        window.makeKeyAndOrderFront(None);
        wait(1.0);
    }

    let first = start("bari");
    press(19); // 2
    let second = text(&one);
    let after = start("bari");
    println!("list: first {first}, key 2 {second}, next time {after}");
    // The third row of the list, wherever macOS says the list is: the edge, two rows and a half.
    const FIND: &str = r#"ObjC.import("CoreGraphics"); ObjC.bindFunction("CFMakeCollectable", ["id", ["void *"]]);
        ObjC.deepUnwrap($.CFMakeCollectable($.CGWindowListCopyWindowInfo(1, 0))).filter(w => w.kCGWindowOwnerName == "Shobdo" && w.kCGWindowLayer > 0)
            .map(w => `${w.kCGWindowBounds.X} ${w.kCGWindowBounds.Y}`)[0]"#;
    let found = std::process::Command::new("osascript").args(["-l", "JavaScript", "-e", FIND]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let place: Vec<f64> = found.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    if let Some(path) = std::env::args().nth(1) {
        let _ = std::process::Command::new("screencapture").args(["-x", &format!("{path}/list.png")]).status();
    }
    println!("  the list is at {place:?}, counted from the top");
    if let [x, y] = place[..] {
        ask(format!("click {} {}", x + 50.0, y + 5.0 + 2.5 * 28.0));
    }
    let clicked = text(&one);
    println!("  click on row 3: {clicked}, unfinished letters: {}, still in front: {}", one.markedRange().length, app.isActive());
    let list = second != first && after == second;
    let click = clicked != after && one.markedRange().length == 0;

    one.setString(&NSString::from_str("ami tumi"));
    one.setSelectedRange(objc2_foundation::NSRange::new(0, 8));
    ask(format!("49 {}", 0x40000 | 0x20000)); // Control + Shift + Space
    println!("  turned: {}", text(&one));
    let turned = text(&one) == "আমি তুমি";

    // An app that ends a word without asking. What it kept must not come again.
    start("ami");
    if let Some(context) = one.inputContext() {
        context.discardMarkedText();
    }
    wait(0.3);
    println!("  the app ended a word: {}, unfinished letters: {}", text(&one), one.markedRange().length);
    write("tumi");
    println!("  and after the next one: {}", text(&one));
    let clean = text(&one) == "আমিতুমি" || text(&one) == "তুমি";
    println!("click on the list {click}");
    println!("words {good}, list {list}, turned {turned}, clean {clean}");
    good &= list && turned && clean && (click || !clicks);
    println!("{}", if good { "GOOD" } else { "WRONG" });
    std::process::exit(!good as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
