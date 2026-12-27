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
    fn CGEventPost(tap: u32, event: *const SystemEvent);
    fn AXIsProcessTrusted() -> u8;
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Helper,
    System,
}

/// Where the box asks the helper for keys, one code on each line.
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
        for code in wishes.lines().skip(done).filter_map(|l| l.parse::<u16>().ok()) {
            done += 1;
            if may {
                for down in [true, false] {
                    unsafe { CGEventPost(0, CGEventCreateKeyboardEvent(std::ptr::null(), code, down)) };
                    sleep(Duration::from_millis(10));
                }
            } else {
                let _ = std::process::Command::new("osascript").args(["-e", &format!("tell application \"System Events\" to key code {code}")]).status();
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
    let press = |code: u16| {
        if way.get() == Way::Helper {
            use std::io::Write;
            if app.isActive() {
                let mut file = std::fs::OpenOptions::new().create(true).append(true).open(WISHES).unwrap();
                writeln!(file, "{code}").unwrap();
            }
            wait(0.5);
            return;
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
    println!("{}", if good { "GOOD" } else { "WRONG" });
    std::process::exit(!good as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
