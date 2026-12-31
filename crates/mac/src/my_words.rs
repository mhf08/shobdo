//! What the page "My words" does. No Mac code: the window only shows it. Same rules and texts as
//! on Windows (`crates/settings/src/window.rs`).

use settings::words::{self, OwnWord};

pub const HINT: &str = "Leave “You type” empty to find the word by its sound.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Bangla,
    Typed,
}

pub struct MyWords {
    key: String,
    pub list: Vec<OwnWord>,
    /// The word being changed.
    pub changing: Option<usize>,
    removed: Option<(usize, OwnWord)>,
    /// What is wrong with the boxes, if anything.
    pub problem: Option<&'static str>,
    news: Option<String>,
}

impl MyWords {
    pub fn load(key: &str) -> MyWords {
        MyWords { key: key.to_owned(), list: words::parse(&words::read(key)), changing: None, removed: None, problem: None, news: None }
    }

    /// Saves the new list. Keeps the old one if that fails.
    fn keep(&mut self, new: Vec<OwnWord>) -> bool {
        if words::save(&self.key, &new).is_err() {
            self.tell("Your Mac did not let Shobdo save your words.");
            return false;
        }
        self.list = new;
        true
    }

    pub fn tell(&mut self, news: impl Into<String>) {
        self.removed = None;
        self.news = Some(news.into());
    }

    /// Below the list.
    pub fn news(&self) -> String {
        self.news.clone().unwrap_or_else(|| match self.list.len() {
            0 => "Your words stay on this Mac".into(),
            1 => "1 word, kept only on this Mac".into(),
            n => format!("{n} words, kept only on this Mac"),
        })
    }

    pub fn can_undo(&self) -> bool {
        self.removed.is_some()
    }

    /// The place of the new word, or the box to look at again.
    pub fn add(&mut self, typed: &str, bangla: &str) -> Result<usize, Field> {
        let Some(word) = OwnWord::new(typed, bangla) else {
            let wrong_letters = !typed.trim().bytes().all(|b| b.is_ascii_alphabetic());
            let (problem, field) = if bangla.trim().is_empty() {
                ("Write the word first.", Field::Bangla)
            } else if wrong_letters {
                ("“You type” can only have English letters, without spaces or digits.", Field::Typed)
            } else {
                ("This has no Bangla letters. Write what you will type for it, too.", Field::Typed)
            };
            self.problem = Some(problem);
            return Err(field);
        };
        let mut new = self.list.clone();
        let place = match self.changing {
            Some(i) if i < new.len() => { new.remove(i); i }
            _ => 0,
        };
        self.problem = if new.contains(&word) {
            Some("This word is already in your list.")
        } else if new.len() >= words::MOST_WORDS {
            Some("Your list is full. Remove a word first.")
        } else {
            None
        };
        if self.problem.is_some() {
            return Err(Field::Bangla);
        }
        new.insert(place, word);
        if !self.keep(new) {
            return Err(Field::Bangla);
        }
        (self.changing, self.removed, self.news) = (None, None, None);
        Ok(place)
    }

    /// The word to put into the boxes.
    pub fn change(&mut self, i: usize) -> Option<OwnWord> {
        let word = self.list.get(i).cloned()?;
        (self.changing, self.problem) = (Some(i), None);
        Some(word)
    }

    pub fn stop_changing(&mut self) {
        (self.changing, self.problem) = (None, None);
    }

    pub fn remove(&mut self, i: usize) {
        let mut new = self.list.clone();
        if i < new.len() {
            let word = new.remove(i);
            if self.keep(new) {
                self.stop_changing();
                self.news = Some(format!("Removed {}", word.bangla));
                self.removed = Some((i, word));
            }
        }
    }

    pub fn undo(&mut self) -> Option<usize> {
        let (i, word) = self.removed.clone()?;
        let mut new = self.list.clone();
        let i = i.min(new.len());
        new.insert(i, word);
        self.keep(new).then(|| {
            (self.removed, self.news) = (None, None);
            i
        })
    }

    pub fn save_file(&mut self, path: &std::path::Path) {
        let done = std::fs::write(path, words::to_text(&self.list));
        self.tell(if done.is_ok() { "Saved." } else { "This file cannot be written." });
    }

    pub fn load_file(&mut self, path: &std::path::Path) {
        let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= words::LARGEST as u64);
        let found = match std::fs::read(path) {
            Ok(bytes) if small => words::parse(&bytes),
            _ => return self.tell("This file cannot be read."),
        };
        let mut new = self.list.clone();
        for word in &found {
            if new.len() < words::MOST_WORDS && !new.contains(word) {
                new.push(word.clone());
            }
        }
        let added = new.len() - self.list.len();
        if found.is_empty() {
            self.tell("No words found in this file.");
        } else if added == 0 {
            self.tell("You already have these words.");
        } else if self.keep(new) {
            self.stop_changing();
            self.tell(format!("Added {added} {}.", if added == 1 { "word" } else { "words" }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_changing_removing() {
        let key = format!("{} my words", settings::test_key());
        let mut my = MyWords::load(&key);
        assert_eq!(my.add("", " "), Err(Field::Bangla));
        assert_eq!(my.add("a1", "ঢাকা"), Err(Field::Typed));
        assert_eq!(my.add("", "hello"), Err(Field::Typed));
        assert!(my.problem.is_some());
        assert_eq!(my.add("dhk", "ঢাকা মেডিকেল"), Ok(0));
        assert_eq!(my.add("", "রাজশাহী"), Ok(0));
        assert_eq!((my.problem, my.news().as_str()), (None, "2 words, kept only on this Mac"));
        assert_eq!(my.add("dhk", "ঢাকা মেডিকেল"), Err(Field::Bangla), "twice");

        assert_eq!(my.change(1).unwrap().typed, "dhk");
        assert_eq!(my.add("dmc", "ঢাকা মেডিকেল"), Ok(1));
        assert_eq!(MyWords::load(&key).list, my.list, "it is saved");

        my.remove(0);
        assert_eq!((my.list.len(), my.can_undo(), my.news().as_str()), (1, true, "Removed রাজশাহী"));
        assert_eq!(my.undo(), Some(0));
        assert_eq!((my.list.len(), my.can_undo()), (2, false));

        let file = std::env::temp_dir().join(format!("shobdo words {}.txt", settings::test_id()));
        my.save_file(&file);
        my.load_file(&file);
        assert_eq!(my.news(), "You already have these words.");
        my.remove(0);
        my.load_file(&file);
        assert_eq!((my.news().as_str(), my.list.len()), ("Added 1 word.", 2));
        std::fs::write(&file, "nothing").unwrap();
        my.load_file(&file);
        assert_eq!(my.news(), "No words found in this file.");
        std::fs::remove_file(&file).unwrap();
        my.load_file(&file);
        assert_eq!(my.news(), "This file cannot be read.");
        settings::remove_test(&key);
    }
}
