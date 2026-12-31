//! Pictures of the suggestion list and of every page of the window: `look <folder>`.
//! Presses its buttons, too. Fails if one does nothing, or if a page of the guide does not fit: the window has no scrolling.

#[cfg(target_os = "macos")]
#[path = "../src/list.rs"]
mod list;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/sources.rs"]
mod sources;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/window/mod.rs"]
mod window;

#[cfg(target_os = "macos")]
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    Some(f())
}

#[cfg(target_os = "macos")]
fn main() {
    use mac::place::Area;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use settings::{Choices, Theme};

    let main = MainThreadMarker::new().unwrap();
    NSApplication::sharedApplication(main);
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let list = list::List::new(main, |_| ());
    let mut session = session::Session::default();
    for (name, theme, large_list, number_keys, keys) in [
        ("light", Theme::Light, false, true, "bari"), ("dark", Theme::Dark, false, true, "bari"),
        ("large", Theme::Light, true, true, "bissho"), ("plain", Theme::Dark, false, false, "ami"),
    ] {
        session.set_choices(false, number_keys);
        for c in keys.chars() {
            let letters = "abcdefghijklmnopqrstuvwxyz";
            let i = letters.find(c).unwrap();
            session.press(session::Key::Text(&letters[i..=i]));
        }
        list.hide();
        list.show(session.rows(), session.page(), Area { x: 200.0, y: 400.0, width: 0.0, height: 20.0 }, Choices { theme, large_list, ..Choices::default() });
        session.end();
        let view = list.view();
        std::fs::write(format!("{folder}/list-{name}.png"), window::png(view)).unwrap();
        println!("list-{name}: {}x{}", view.bounds().size.width, view.bounds().size.height);
    }

    let key = format!("{} look", settings::test_key());
    let words = [("", "সুন্দরবন"), ("adr", "১২ মিরপুর রোড, ঢাকা"), ("dmc", "ঢাকা মেডিকেল কলেজ"), ("", "রাজশাহী")];
    settings::words::save(&key, &words.map(|(t, b)| settings::words::OwnWord::new(t, b).unwrap())).unwrap();
    let ui = window::open(main, &key, window::Page::Settings);
    let tried = ui.try_words();
    println!("the buttons of the window: {tried:?}");
    let mut fits = tried.is_ok();
    for (name, theme) in [("light", Theme::Light), ("dark", Theme::Dark)] {
        ui.look(theme);
        for page in [window::Page::Settings, window::Page::Words, window::Page::About, window::Page::Welcome] {
            ui.go_to(page);
            std::fs::write(format!("{folder}/{name}-{page:?}.png"), window::png(&ui.canvas)).unwrap();
        }
        ui.go_to(window::Page::Guide);
        for (i, (tab, cards)) in window::guide::TABS.iter().enumerate() {
            ui.open_tab(i);
            std::fs::write(format!("{folder}/{name}-Guide-{tab}.png"), window::png(&ui.canvas)).unwrap();
            let end = ui.guide(cards, false);
            if end > window::HEIGHT - 10.0 {
                fits = false;
                println!("the guide page {tab} ends at {end}, which is too low");
            }
        }
    }
    settings::remove_test(&key);
    println!("every button works and every page fits: {fits}");
    std::process::exit(!fits as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {}
