// Calls ld.lld for rustc. rustc writes long commands to a file with "\ " for spaces, but ld.lld on
// Windows expects quotes there, which breaks folders with a space in their name. This rewrites the file.
// It also puts our import files first: Rust's own ones keep unused functions, among them all of networking.
use std::{env, fs, process::{exit, Command}};
fn main() {
    let args = env::args().skip(1).map(|a| {
        let Some(file) = a.strip_prefix('@') else { return a };
        let mut lines = Vec::new();
        for line in fs::read_to_string(file).unwrap().lines() {
            let (mut out, mut chars) = (String::new(), line.chars());
            while let Some(c) = chars.next() {
                out.push(if c == '\\' { chars.next().unwrap_or('\\') } else { c });
            }
            lines.push(format!("\"{}\"", out.replace('"', "\\\"")));
        }
        let new = format!("{file}.win");
        fs::write(&new, lines.join("\r\n")).unwrap();
        format!("@{new}")
    });
    exit(Command::new(env!("LLD")).arg(concat!("-L", env!("IMPORT_LIBS"))).args(args).status().unwrap().code().unwrap_or(1));
}
