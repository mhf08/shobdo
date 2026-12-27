//! Where the choices and own words are on a Mac: one small file for each, in Shobdo's folder.
//!
//! A file is always replaced as a whole, so nobody reads half of one. Needs no Mac: the tests run
//! on Windows, too.

use std::fs;
pub use std::io::Result;
use std::path::PathBuf;

/// The choices: a name, a space and a number on each line.
const CHOICES: &str = "choices.txt";

/// The folder of Shobdo, or one of its own for each test.
pub fn folder(key: &str) -> Option<PathBuf> {
    if key == crate::KEY {
        return Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Shobdo"));
    }
    Some(std::env::temp_dir().join(key.replace('\\', " ")))
}

pub fn file(key: &str, name: &str) -> Option<PathBuf> {
    Some(folder(key)?.join(format!("{}.txt", name.to_lowercase())))
}

fn choices(key: &str) -> Vec<(String, u32)> {
    let text = folder(key).and_then(|f| fs::read(f.join(CHOICES)).ok()).unwrap_or_default();
    String::from_utf8_lossy(&text).lines().filter_map(|l| l.split_once(' ')).filter_map(|(n, v)| Some((n.to_owned(), v.trim().parse().ok()?))).collect()
}

pub fn number(key: &str, name: &str) -> Option<u32> {
    choices(key).into_iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

pub fn save_numbers(key: &str, values: &[(&str, u32)]) -> Result<()> {
    let mut all = choices(key);
    all.retain(|(name, _)| !values.iter().any(|(n, _)| n == name));
    all.extend(values.iter().map(|(n, v)| (n.to_string(), *v)));
    let text: String = all.iter().map(|(n, v)| format!("{n} {v}\n")).collect();
    folder(key).map_or(Ok(()), |f| replace(f.join(CHOICES), text.as_bytes()))
}

/// Empty if there is nothing, or more than `largest` bytes.
pub fn bytes(key: &str, name: &str, largest: usize) -> Vec<u8> {
    let Some(path) = file(key, name) else { return Vec::new() };
    if fs::metadata(&path).map_or(true, |m| m.len() > largest as u64) {
        return Vec::new();
    }
    fs::read(path).unwrap_or_default()
}

pub fn save_bytes(key: &str, name: &str, bytes: &[u8]) -> Result<()> {
    file(key, name).map_or(Ok(()), |path| replace(path, bytes))
}

/// The whole folder.
pub fn remove(key: &str) -> Result<()> {
    folder(key).map_or(Ok(()), fs::remove_dir_all)
}

fn replace(path: PathBuf, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension(format!("new{}", std::process::id()));
    fs::write(&new, bytes)?;
    fs::rename(&new, &path).inspect_err(|_| { let _ = fs::remove_file(&new); })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_survive_saving_and_damage() {
        let key = format!("{} files", crate::test_key());
        assert_eq!((number(&key, "Theme"), bytes(&key, "Words", 100)), (None, Vec::new()));
        save_numbers(&key, &[("Theme", 2), ("Turn", 0)]).unwrap();
        save_numbers(&key, &[("Theme", 1)]).unwrap();
        assert_eq!((number(&key, "Theme"), number(&key, "Turn"), number(&key, "Them")), (Some(1), Some(0), None));

        save_bytes(&key, "Words", b"abc").unwrap();
        save_bytes(&key, "Words", b"abcd").unwrap();
        assert_eq!((bytes(&key, "Words", 4), bytes(&key, "Words", 3)), (b"abcd".to_vec(), Vec::new()));

        let folder = folder(&key).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2, "no half-written files stay behind");
        fs::write(folder.join(CHOICES), b"\xFF\nTheme x\nTurn 1\nbig 99999999999\n").unwrap();
        assert_eq!((number(&key, "Theme"), number(&key, "Turn"), number(&key, "big")), (None, Some(1), None));
        remove(&key).unwrap();
    }
}
