//! The Shobdo window, a program of its own inside `Shobdo.app`.

#[cfg(target_os = "macos")]
#[allow(dead_code)] // the keyboard uses the rest
mod list;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
mod sources;
#[cfg(target_os = "macos")]
mod window;

/// The keyboard catches its own faults. A fault here only closes this window.
#[cfg(target_os = "macos")]
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    Some(f())
}

#[cfg(target_os = "macos")]
fn main() {
    window::run(settings::KEY);
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This window is for Macs.");
}
