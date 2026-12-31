//! Shobdo for Mac: the parts that need no Mac, so their tests run anywhere.

pub mod choices;
pub mod keys;
pub mod my_words;
pub mod place;
pub mod typing;

/// Our name for macOS. Also in `package/Info.plist` and `mac.sh`.
pub const ID: &str = "io.github.mhf08.inputmethod.Shobdo";

/// Notes a step, never keys or text, in the test builds for GitHub's Macs. Otherwise nothing.
#[macro_export]
macro_rules! tell {
    ($($what:tt)*) => {
        #[cfg(feature = "tell")]
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/shobdo-tell.txt") {
            use std::io::Write;
            let _ = writeln!(file, $($what)*);
        }
    };
}
