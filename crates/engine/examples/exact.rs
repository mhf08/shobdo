//! Prints the exact Avro spelling of each input line. Used with tools/avro_oracle.py.
use std::io::{stdin, stdout, BufWriter, Write};
fn main() {
    let engine = engine::Engine::new();
    let mut out = BufWriter::new(stdout().lock());
    for line in stdin().lines() {
        let line = line.unwrap();
        writeln!(out, "{line}\t{}", engine.exact(&line)).unwrap();
    }
}
