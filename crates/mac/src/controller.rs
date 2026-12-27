//! The bridge to macOS (InputMethodKit). It only passes things on: `typing.rs` decides.

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use mac::choices::{is_browser, Kept};
use mac::keys::{is_turn, read, Modifiers};
use mac::place::Area;
use mac::typing::{self, Field, Typing};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, AnyThread, ClassType, MainThreadMarker, Message};
use objc2_app_kit::{NSApplication, NSEvent, NSEventType, NSMenu, NSWorkspace};
use objc2_foundation::{NSAttributedString, NSBundle, NSDictionary, NSNotFound, NSRange, NSRect, NSString, NSURL};
use objc2_input_method_kit::{IMKInputController, IMKServer};
use session::Key;

use crate::list::List;
use crate::menu;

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
    static TYPING: RefCell<Typing> = RefCell::default();
    static KEPT: RefCell<Kept> = RefCell::new(Kept::new(settings::KEY));
    static LIST: RefCell<Option<Rc<List>>> = const { RefCell::new(None) };
    /// The box the list belongs to: a click on the list says nothing about it.
    static LISTED: RefCell<Option<(usize, Retained<AnyObject>)>> = const { RefCell::new(None) };
    /// The app of the last word, and whether it is a browser.
    static APP: RefCell<(Option<String>, bool)> = const { RefCell::new((None, true)) };
}

/// A fault of ours must not reach macOS, which would stop the keyboard.
pub fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    let result = catch_unwind(AssertUnwindSafe(f)).ok();
    if result.is_none() {
        let _ = catch_unwind(|| {
            TYPING.with(typing::forget);
            hide_list();
        });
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

    fn selected(&self, most: usize) -> Option<String> {
        let range: NSRange = unsafe { msg_send![self.0, selectedRange] };
        if range.location == NSNotFound as usize || range.length == 0 || range.length > most {
            return None;
        }
        let text: Option<Retained<NSAttributedString>> = unsafe { msg_send![self.0, attributedSubstringFromRange: range] };
        // An app that shares only a part would lose the rest.
        text.map(|t| t.string()).filter(|t| t.length() == range.length).map(|t| t.to_string())
    }
}

impl Client<'_> {
    /// Where the word is on the screen.
    fn place(&self) -> Area {
        let mut line = NSRect::default();
        let _: Option<Retained<NSDictionary>> = unsafe { msg_send![self.0, attributesForCharacterIndex: 0usize, lineHeightRectangle: &mut line] };
        Area { x: line.origin.x, y: line.origin.y, width: line.size.width, height: line.size.height }
    }

    /// Nothing typed in a browser is remembered: its window may be a private one.
    fn is_private(&self) -> bool {
        let app: Option<Retained<NSString>> = unsafe { msg_send![self.0, bundleIdentifier] };
        let app = app.map(|a| a.to_string());
        let known = APP.with_borrow(|(last, private)| (*last == app).then_some(*private));
        known.unwrap_or_else(|| {
            let private = is_browser(app.as_deref(), &browsers());
            APP.replace((app, private));
            private
        })
    }
}

/// Every app on this Mac that says it opens web pages.
fn browsers() -> Vec<String> {
    let Some(page) = NSURL::URLWithString(&NSString::from_str("https://example.com")) else { return Vec::new() };
    let apps = NSWorkspace::sharedWorkspace().URLsForApplicationsToOpenURL(&page);
    apps.iter().filter_map(|app| Some(NSBundle::bundleWithURL(&app)?.bundleIdentifier()?.to_string())).collect()
}

fn hide_list() {
    LISTED.take();
    let list = LIST.with_borrow(|l| l.clone());
    if let Some(list) = list {
        list.hide();
    }
}

/// After every key and click. The app is asked for the word's place, so nothing is borrowed then.
fn update_list(owner: usize, client: &AnyObject) {
    let (rows, page) = TYPING.with_borrow_mut(|t| (t.session().rows(), t.session().page()));
    let (Some(main), true) = (MainThreadMarker::new(), rows.len() > 1) else { return hide_list() };
    let place = Client(client).place();
    let list = LIST.with_borrow_mut(|l| l.get_or_insert_with(|| Rc::new(List::new(main, picked))).clone());
    LISTED.replace(Some((owner, client.retain())));
    list.show(rows, page, place, KEPT.with_borrow(Kept::choices));
}

/// A click on a suggestion.
fn picked(index: usize) {
    if let Some((owner, client)) = LISTED.with_borrow(|l| l.clone()) {
        TYPING.with(|t| typing::pick(t, owner, index, &Client(&client)));
        save_learned();
        hide_list();
    }
}

fn save_learned() {
    TYPING.with_borrow_mut(|t| KEPT.with_borrow(|k| k.save_learned(t.session())));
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
                let (code, modifiers) = (event.keyCode(), Modifiers::from_flags(event.modifierFlags().bits()));
                if is_turn(code, modifiers) && settings::Choices::load(settings::KEY).turn {
                    let turned = TYPING.with(|t| typing::turn(t, self.id(), &Client(client)));
                    hide_list();
                    return turned;
                }
                let key = read(code, modifiers);
                let starts = matches!(key, Key::Text(_) | Key::Digit(_)) && TYPING.with_borrow_mut(|t| !t.is_typing(self.id()));
                if starts {
                    let private = Client(client).is_private();
                    TYPING.with_borrow_mut(|t| KEPT.with_borrow_mut(|k| k.read(t.session(), private)));
                }
                let ours = TYPING.with(|t| typing::press(t, self.id(), key, &Client(client)));
                save_learned();
                update_list(self.id(), client);
                ours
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

        #[unsafe(method(hidePalettes))]
        fn hide_palettes(&self) {
            guard(hide_list);
        }

        /// Shobdo's part of the keyboard menu.
        #[unsafe(method_id(menu))]
        fn menu(&self) -> Option<Retained<NSMenu>> {
            guard(|| menu::menu(MainThreadMarker::new()?)).flatten()
        }

        #[unsafe(method(shobdoExact:))]
        fn exact(&self, _: Option<&AnyObject>) {
            guard(|| menu::change(|c| c.exact_first = !c.exact_first));
        }

        #[unsafe(method(shobdoNumbers:))]
        fn numbers(&self, _: Option<&AnyObject>) {
            guard(|| menu::change(|c| c.number_keys = !c.number_keys));
        }

        #[unsafe(method(shobdoLarge:))]
        fn large(&self, _: Option<&AnyObject>) {
            guard(|| menu::change(|c| c.large_list = !c.large_list));
        }

        #[unsafe(method(shobdoTurn:))]
        fn turn(&self, _: Option<&AnyObject>) {
            guard(|| menu::change(|c| c.turn = !c.turn));
        }

        #[unsafe(method(shobdoRemember:))]
        fn remember(&self, _: Option<&AnyObject>) {
            guard(|| menu::change(|c| c.remember = !c.remember));
        }

        #[unsafe(method(shobdoWords:))]
        fn words(&self, _: Option<&AnyObject>) {
            guard(menu::open_words);
        }

        #[unsafe(method(shobdoForget:))]
        fn forget(&self, _: Option<&AnyObject>) {
            guard(menu::forget_picks);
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
                save_learned();
            }
            // News about a box that is over must not hide the list of the next one.
            if LISTED.with_borrow(|l| l.as_ref().is_none_or(|(owner, _)| *owner == self.id())) {
                hide_list();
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
