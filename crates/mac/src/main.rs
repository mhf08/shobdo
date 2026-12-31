//! Shobdo for Mac: the program macOS starts when someone chooses the keyboard.

#[cfg(target_os = "macos")]
mod controller;
#[cfg(target_os = "macos")]
mod list;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod sources;

#[cfg(target_os = "macos")]
use controller::guard;

#[cfg(target_os = "macos")]
fn main() {
    let done = match std::env::args().nth(1).as_deref() {
        Some("--register") => sources::register(),
        Some("--enable") => sources::enable(),
        Some("--select") => sources::select(),
        Some("--status") => sources::status(),
        _ => {
            controller::run();
            true
        }
    };
    std::process::exit(!done as i32);
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This part of Shobdo is for Macs.");
}
