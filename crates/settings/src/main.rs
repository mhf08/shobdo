#![windows_subsystem = "windows"]

// Not in the library: the keyboard uses that, and must not carry a window along.
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    if window::run(settings::KEY).is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This window is for Windows.");
}
