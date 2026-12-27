//! Pictures of the suggestion list: `look <folder>`.

#[cfg(target_os = "macos")]
#[path = "../src/list.rs"]
mod list;

#[cfg(target_os = "macos")]
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    Some(f())
}

#[cfg(target_os = "macos")]
fn main() {
    use mac::place::Area;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace};
    use objc2_foundation::NSDictionary;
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
        // Twice as many pixels, as on the screens of most Macs.
        let size = view.bounds().size;
        let picture = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), size.width as isize * 2, size.height as isize * 2, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
            )
        }.unwrap();
        picture.setSize(size);
        view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &picture);
        let png = unsafe { picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }.unwrap();
        std::fs::write(format!("{folder}/list-{name}.png"), png.to_vec()).unwrap();
        println!("list-{name}: {}x{}", view.bounds().size.width, view.bounds().size.height);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
