//! The suggestions the user chose, so that they come first the next time.
//!
//! A file, not the registry: Windows gives apps from its Store a private copy of the registry, so a
//! choice made in Notepad would not count in other apps. They can write to a folder that already
//! exists, but one they make themselves is private too. So only ordinary apps make the folder.
//!
//! On a Mac there is only one Shobdo running, in no sandbox, so it is simply a file.
//!
//! Each choice adds one line: letters, tab, Bangla. The last line for the same letters counts.

use std::fs;
use std::io::{Result, Write};
use std::path::PathBuf;
use std::time::SystemTime;

#[cfg(windows)]
use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
#[cfg(windows)]
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

#[cfg(not(windows))]
use crate::files::folder;
use crate::words::is_hidden;

const FILE: &str = "picks.txt";
/// In bytes. A longer file is cut down to its newest choices.
const LARGEST: u64 = 256 << 10;
const KEEP: usize = 2_000;
const LONGEST: usize = 60;

/// Changes whenever the file does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp(Option<(u64, SystemTime)>);

#[cfg(windows)]
fn folder(key: &str) -> Option<PathBuf> {
    if key == crate::KEY {
        return Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Shobdo"));
    }
    Some(std::env::temp_dir().join(key.replace('\\', " ")))
}

fn file(key: &str) -> Option<PathBuf> {
    Some(folder(key)?.join(FILE))
}

pub fn stamp(key: &str) -> Stamp {
    Stamp(file(key).and_then(|f| fs::metadata(f).ok()).and_then(|m| Some((m.len(), m.modified().ok()?))))
}

fn parse(text: &str) -> Vec<(String, String)> {
    let fine = |typed: &str, word: &str| {
        !typed.is_empty() && typed.len() <= LONGEST && typed.bytes().all(|b| b.is_ascii_graphic())
            && word.chars().count() <= 200 && word.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c))
            && !word.chars().any(|c| c.is_control() || is_hidden(c))
    };
    text.lines().filter_map(|l| l.split_once('\t')).filter(|(t, w)| fine(t, w)).map(|(t, w)| (t.to_owned(), w.to_owned())).collect()
}

/// Oldest first. Lines that make no sense are skipped.
pub fn load(key: &str) -> Vec<(String, String)> {
    let Some(path) = file(key) else { return Vec::new() };
    let Ok(about) = fs::metadata(&path) else { return Vec::new() };
    if about.len() > 4 * LARGEST {
        return Vec::new(); // not written by us
    }
    let all = parse(&String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()));
    if about.len() > LARGEST {
        let _ = shorten(&path, &all);
    }
    all
}

fn shorten(path: &std::path::Path, all: &[(String, String)]) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    let mut newest: Vec<_> = all.iter().rev().filter(|(typed, _)| seen.insert(typed)).take(KEEP).collect();
    newest.reverse();
    let text: String = newest.into_iter().map(|(t, w)| format!("{t}\t{w}\n")).collect();
    let new = path.with_extension(format!("new{}", std::process::id()));
    fs::write(&new, text)?;
    fs::rename(&new, path).inspect_err(|_| { let _ = fs::remove_file(&new); })
}

pub fn add(key: &str, typed: &str, word: &str) -> Result<()> {
    let line = format!("{typed}\t{word}\n");
    let (Some(folder), true) = (folder(key), parse(&line) == [(typed.to_owned(), word.to_owned())]) else { return Ok(()) };
    if !folder.exists() {
        // Tests make their own folder if they want one.
        if key != crate::KEY || is_store_app() {
            return Ok(());
        }
        fs::create_dir_all(&folder)?;
    }
    // One write at the end of the file, so two apps cannot mix their lines.
    fs::OpenOptions::new().create(true).append(true).open(folder.join(FILE))?.write_all(line.as_bytes())
}

/// Forgets every choice.
pub fn forget(key: &str) -> Result<()> {
    match file(key).map(fs::remove_file) {
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// For removing Shobdo: the folder, too.
pub fn remove(key: &str) {
    let _ = forget(key);
    if let Some(folder) = folder(key) {
        let _ = fs::remove_dir(folder);
    }
}

#[cfg(not(windows))]
fn is_store_app() -> bool {
    false
}

#[cfg(windows)]
fn is_store_app() -> bool {
    let mut length = 0;
    unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_survive_damage_and_growth_and_can_be_forgotten() {
        let key = format!("{} picks", crate::test_key());
        fs::create_dir_all(folder(&key).unwrap()).unwrap(); // the tests may run inside a Store app
        assert!(load(&key).is_empty());
        let empty = stamp(&key);
        add(&key, "bari", "বাড়ি").unwrap();
        assert_ne!(stamp(&key), empty);
        for (typed, word) in [("a b", "ক"), ("ab", "hello"), ("ab", "ক\nখ"), ("ab", "ক\u{202E}"), ("", "ক")] {
            add(&key, typed, word).unwrap();
        }
        assert_eq!(load(&key), [("bari".to_owned(), "বাড়ি".to_owned())]);

        let path = file(&key).unwrap();
        let mut long = b"\xFF\xFE no tab\n".to_vec();
        (0..20_000).for_each(|i| long.extend(format!("k{}\tক{i}\n", i % 3_000).bytes()));
        fs::write(&path, &long).unwrap();
        assert_eq!(load(&key).last().unwrap().1, "ক19999");
        assert!(fs::metadata(&path).unwrap().len() < LARGEST);
        let kept = load(&key);
        assert_eq!((kept.len(), kept.last().unwrap().1.as_str()), (KEEP, "ক19999"));

        forget(&key).unwrap();
        forget(&key).unwrap();
        assert!(load(&key).is_empty());
        remove(&key);
        assert!(!folder(&key).unwrap().exists());
    }
}
