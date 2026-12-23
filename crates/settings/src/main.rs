#![windows_subsystem = "windows"]

// Not in the library: the keyboard uses that, and must not carry a window along.
mod window;

fn main() {
    if window::run(settings::KEY).is_err() {
        std::process::exit(1);
    }
}
