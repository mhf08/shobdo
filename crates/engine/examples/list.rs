//! Prints the exact spelling and the suggestions for each input line.
use std::io::stdin;
fn main() {
    let mut engine = engine::Engine::new();
    for line in stdin().lines() {
        let line = line.unwrap();
        let list = engine.candidates(&line);
        println!("{line}\t{}\t{}\t{}", engine.exact(&line), list.words.iter().take(6).cloned().collect::<Vec<_>>().join(" "), list.english.unwrap_or_default());
    }
}
