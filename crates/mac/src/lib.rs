//! Shobdo for Mac: the parts that need no Mac, so their tests run anywhere.

pub mod choices;
pub mod keys;
pub mod place;
pub mod typing;

/// Our name for macOS. Also in `package/Info.plist` and `mac.sh`.
pub const ID: &str = "io.github.mhf08.inputmethod.Shobdo";
