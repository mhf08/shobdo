//! The bridge to macOS (InputMethodKit). It only passes things on: `typing.rs` decides.

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};

use mac::keys::{read, Modifiers};
use mac::typing::{self, Field, Typing};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, AnyThread, ClassType, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSEvent, NSEventType};
use objc2_foundation::{NSBundle, NSNotFound, NSRange, NSString};
use objc2_input_method_kit::{IMKInputController, IMKServer};

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    /// True while a password is typed anywhere.
    fn IsSecureEventInputEnabled() -> u8;
}

macro_rules! tell {
    ($($what:tt)*) => {
        #[cfg(feature = "tell")]
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/shobdo-tell.txt") {
            use std::io::Write;
            let _ = writeln!(file, $($what)*);
        }
    };
}

thread_local! {
    static TYPING: RefCell<Typing> = RefCell::new({
        let mut typing = Typing::default();
        // There is no list yet, so: the exact Avro spelling.
        typing.session().set_choices(true, false);
        typing
    });
}

/// A fault of ours must not reach macOS, which would stop the keyboard.
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    let result = catch_unwind(AssertUnwindSafe(f)).ok();
    if result.is_none() {
        let _ = catch_unwind(|| TYPING.with(typing::forget));
    }
    result
}

struct Client<'a>(&'a AnyObject);

impl Field for Client<'_> {
    fn show(&self, word: &str) {
        let word = NSString::from_str(word);
        let end = NSRange::new(word.length(), 0);
        unsafe { msg_send![self.0, setMarkedText: &*word, selectionRange: end, replacementRange: nowhere()] }
    }

    fn put(&self, word: &str) {
        let word = NSString::from_str(word);
        unsafe { msg_send![self.0, insertText: &*word, replacementRange: nowhere()] }
    }
}

/// "In place of the word being typed, or at the caret."
fn nowhere() -> NSRange {
    NSRange::new(NSNotFound as usize, NSNotFound as usize)
}

define_class!(
    // SAFETY: IMKInputController is made to be subclassed. This class has no data and no Drop.
    #[unsafe(super(IMKInputController, NSObject))]
    #[name = "ShobdoController"]
    struct Controller;

    impl Controller {
        #[unsafe(method(handleEvent:client:))]
        fn handle_event(&self, event: Option<&NSEvent>, client: Option<&AnyObject>) -> bool {
            tell!("key: event {}, client {}, type {:?}, secure {}", event.is_some(), client.is_some(), event.map(|e| e.r#type()), unsafe { IsSecureEventInputEnabled() });
            let ours = guard(|| {
                let (Some(event), Some(client)) = (event, client) else { return false };
                if event.r#type() != NSEventType::KeyDown || unsafe { IsSecureEventInputEnabled() } != 0 {
                    return false;
                }
                let key = read(event.keyCode(), Modifiers::from_flags(event.modifierFlags().bits()));
                TYPING.with(|t| typing::press(t, self.id(), key, &Client(client)))
            });
            tell!("  ours: {ours:?}");
            ours.unwrap_or(false)
        }

        /// A click elsewhere, or the app wants the word now.
        #[unsafe(method(commitComposition:))]
        fn commit_composition(&self, client: Option<&AnyObject>) {
            tell!("commit");
            self.finish(client);
        }

        /// Another box, app or keyboard.
        #[unsafe(method(deactivateServer:))]
        fn deactivate_server(&self, client: Option<&AnyObject>) {
            tell!("deactivate");
            self.finish(client);
            unsafe { msg_send![super(self), deactivateServer: client] }
        }
    }
);

impl Controller {
    fn id(&self) -> usize {
        self as *const Self as usize
    }

    fn finish(&self, client: Option<&AnyObject>) {
        guard(|| {
            if let Some(client) = client {
                TYPING.with(|t| typing::finish(t, self.id(), &Client(client)));
            }
        });
    }
}

/// Waits for macOS to send keys. Never returns.
pub fn run() {
    let Some(main) = MainThreadMarker::new() else { return };
    // macOS looks the class up by its name, so it must exist first.
    let _ = Controller::class();
    let bundle = NSBundle::mainBundle();
    let Some(id) = bundle.bundleIdentifier() else {
        return eprintln!("Start Shobdo.app, not the program inside it.");
    };
    let name = NSString::from_str(&format!("{id}_Connection")); // also in Info.plist
    let server: Option<Retained<IMKServer>> =
        unsafe { IMKServer::initWithName_bundleIdentifier(IMKServer::alloc(), Some(&name), Some(&id)) };
    tell!("server {}, class {:?}", server.is_some(), objc2::runtime::AnyClass::get(c"ShobdoController"));
    if server.is_none() {
        return eprintln!("macOS did not accept the keyboard.");
    }
    NSApplication::sharedApplication(main).run();
}
