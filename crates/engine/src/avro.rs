// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Avro Phonetic's spelling rules.
//!
//! Ported from Avro Keyboard's `Classes/clsEnglishToBangla.pas` (MPL 2.0),
//! with "ja with nukta" off, which is Avro's default. Do not "improve" these
//! rules: they must match Avro exactly. `tools/avro_oracle.py` checks that.

/// Consonants and conjuncts. The first match wins, so the order matters.
#[rustfmt::skip]
pub(crate) const CLUSTERS: &[(&str, &str)] = &[
    // BEGIN TABLE
    ("bdh", "ব্ধ"),
    ("bhl", "ভ্ল"),
    ("bj", "ব্জ"),
    ("bd", "ব্দ"),
    ("bb", "ব্ব"),
    ("bl", "ব্ল"),
    ("bh", "ভ"),
    ("vl", "ভ্ল"),
    ("b", "ব"),
    ("v", "ভ"),
    ("cNG", "চ্ঞ"),
    ("cch", "চ্ছ"),
    ("cc", "চ্চ"),
    ("ch", "ছ"),
    ("c", "চ"),
    ("dhn", "ধ্ন"),
    ("dhm", "ধ্ম"),
    ("dgh", "দ্ঘ"),
    ("ddh", "দ্ধ"),
    ("dbh", "দ্ভ"),
    ("dv", "দ্ভ"),
    ("dm", "দ্ম"),
    ("DD", "ড্ড"),
    ("Dh", "ঢ"),
    ("dh", "ধ"),
    ("dg", "দ্গ"),
    ("dd", "দ্দ"),
    ("D", "ড"),
    ("d", "দ"),
    ("ghn", "ঘ্ন"),
    ("Ghn", "ঘ্ন"),
    ("gdh", "গ্ধ"),
    ("Gdh", "গ্ধ"),
    ("gN", "গ্ণ"),
    ("GN", "গ্ণ"),
    ("gn", "গ্ন"),
    ("Gn", "গ্ন"),
    ("gm", "গ্ম"),
    ("Gm", "গ্ম"),
    ("gl", "গ্ল"),
    ("Gl", "গ্ল"),
    ("gg", "জ্ঞ"),
    ("GG", "জ্ঞ"),
    ("Gg", "জ্ঞ"),
    ("gG", "জ্ঞ"),
    ("gh", "ঘ"),
    ("Gh", "ঘ"),
    ("g", "গ"),
    ("G", "গ"),
    ("hN", "হ্ণ"),
    ("hn", "হ্ন"),
    ("hm", "হ্ম"),
    ("hl", "হ্ল"),
    ("h", "হ"),
    ("jjh", "জ্ঝ"),
    ("jNG", "জ্ঞ"),
    ("jh", "ঝ"),
    ("jj", "জ্জ"),
    ("j", "জ"),
    ("kkhN", "ক্ষ্ণ"),
    ("kShN", "ক্ষ্ণ"),
    ("kkhm", "ক্ষ্ম"),
    ("kShm", "ক্ষ্ম"),
    ("kxN", "ক্ষ্ণ"),
    ("kxm", "ক্ষ্ম"),
    ("kkh", "ক্ষ"),
    ("kSh", "ক্ষ"),
    ("ksh", "কশ"),
    ("kx", "ক্ষ"),
    ("kk", "ক্ক"),
    ("kT", "ক্ট"),
    ("kt", "ক্ত"),
    ("km", "ক্ম"),
    ("kl", "ক্ল"),
    ("ks", "ক্স"),
    ("kh", "খ"),
    ("k", "ক"),
    ("lbh", "ল্ভ"),
    ("ldh", "ল্ধ"),
    ("lkh", "লখ"),
    ("lgh", "লঘ"),
    ("lph", "লফ"),
    ("lk", "ল্ক"),
    ("lg", "ল্গ"),
    ("lT", "ল্ট"),
    ("lD", "ল্ড"),
    ("lp", "ল্প"),
    ("lv", "ল্ভ"),
    ("lm", "ল্ম"),
    ("ll", "ল্ল"),
    ("lb", "ল্ব"),
    ("l", "ল"),
    ("mth", "ম্থ"),
    ("mph", "ম্ফ"),
    ("mbh", "ম্ভ"),
    ("mpl", "মপ্ল"),
    ("mn", "ম্ন"),
    ("mp", "ম্প"),
    ("mv", "ম্ভ"),
    ("mm", "ম্ম"),
    ("ml", "ম্ল"),
    ("mb", "ম্ব"),
    ("mf", "ম্ফ"),
    ("m", "ম"),
    ("NgkSh", "ঙ্ক্ষ"),
    ("Ngkkh", "ঙ্ক্ষ"),
    ("NGch", "ঞ্ছ"),
    ("Nggh", "ঙ্ঘ"),
    ("Ngkh", "ঙ্খ"),
    ("NGjh", "ঞ্ঝ"),
    ("ngOU", "ঙ্গৌ"),
    ("ngOI", "ঙ্গৈ"),
    ("Ngkx", "ঙ্ক্ষ"),
    ("NGc", "ঞ্চ"),
    ("nch", "ঞ্ছ"),
    ("njh", "ঞ্ঝ"),
    ("ngh", "ঙ্ঘ"),
    ("Ngk", "ঙ্ক"),
    ("Ngx", "ঙ্ষ"),
    ("Ngg", "ঙ্গ"),
    ("Ngm", "ঙ্ম"),
    ("NGj", "ঞ্জ"),
    ("ndh", "ন্ধ"),
    ("nTh", "ন্ঠ"),
    ("NTh", "ণ্ঠ"),
    ("nth", "ন্থ"),
    ("nkh", "ঙ্খ"),
    ("ngo", "ঙ্গ"),
    ("nga", "ঙ্গা"),
    ("ngi", "ঙ্গি"),
    ("ngI", "ঙ্গী"),
    ("ngu", "ঙ্গু"),
    ("ngU", "ঙ্গূ"),
    ("nge", "ঙ্গে"),
    ("ngO", "ঙ্গো"),
    ("NDh", "ণ্ঢ"),
    ("nsh", "নশ"),
    ("Ngr", "ঙর"),
    ("NGr", "ঞর"),
    ("ngr", "ংর"),
    ("nj", "ঞ্জ"),
    ("Ng", "ঙ"),
    ("NG", "ঞ"),
    ("nk", "ঙ্ক"),
    ("ng", "ং"),
    ("nn", "ন্ন"),
    ("NN", "ণ্ণ"),
    ("Nn", "ণ্ন"),
    ("nm", "ন্ম"),
    ("Nm", "ণ্ম"),
    ("nd", "ন্দ"),
    ("nT", "ন্ট"),
    ("NT", "ণ্ট"),
    ("nD", "ন্ড"),
    ("ND", "ণ্ড"),
    ("nt", "ন্ত"),
    ("ns", "ন্স"),
    ("nc", "ঞ্চ"),
    ("n", "ন"),
    ("N", "ণ"),
    ("phl", "ফ্ল"),
    ("pT", "প্ট"),
    ("pt", "প্ত"),
    ("pn", "প্ন"),
    ("pp", "প্প"),
    ("pl", "প্ল"),
    ("ps", "প্স"),
    ("ph", "ফ"),
    ("fl", "ফ্ল"),
    ("f", "ফ"),
    ("p", "প"),
    ("shch", "শ্ছ"),
    ("ShTh", "ষ্ঠ"),
    ("Shph", "ষ্ফ"),
    ("Sch", "শ্ছ"),
    ("skl", "স্ক্ল"),
    ("skh", "স্খ"),
    ("sth", "স্থ"),
    ("sph", "স্ফ"),
    ("shc", "শ্চ"),
    ("sht", "শ্ত"),
    ("shn", "শ্ন"),
    ("shm", "শ্ম"),
    ("shl", "শ্ল"),
    ("Shk", "ষ্ক"),
    ("ShT", "ষ্ট"),
    ("ShN", "ষ্ণ"),
    ("Shp", "ষ্প"),
    ("Shf", "ষ্ফ"),
    ("Shm", "ষ্ম"),
    ("spl", "স্প্ল"),
    ("sk", "স্ক"),
    ("Sc", "শ্চ"),
    ("sT", "স্ট"),
    ("st", "স্ত"),
    ("sn", "স্ন"),
    ("sp", "স্প"),
    ("sf", "স্ফ"),
    ("sm", "স্ম"),
    ("sl", "স্ল"),
    ("sh", "শ"),
    ("Sc", "শ্চ"),
    ("St", "শ্ত"),
    ("Sn", "শ্ন"),
    ("Sm", "শ্ম"),
    ("Sl", "শ্ল"),
    ("Sh", "ষ"),
    ("s", "স"),
    ("S", "শ"),
    ("tth", "ত্থ"),
    ("t``", "ৎ"),
    ("TT", "ট্ট"),
    ("Tm", "ট্ম"),
    ("Th", "ঠ"),
    ("tn", "ত্ন"),
    ("tm", "ত্ম"),
    ("th", "থ"),
    ("tt", "ত্ত"),
    ("T", "ট"),
    ("t", "ত"),
    // END TABLE
];

const YA_PHALA: &str = "\u{09CD}\u{09AF}";
/// Keeps র and য-ফলা apart, as in র‍্য.
const RA_YA_PHALA: &str = "\u{200D}\u{09CD}\u{09AF}";

pub fn convert(typed: &str) -> String {
    let text: Vec<char> = typed.chars().map(fold_case).collect();
    let mut w = Writer { text, pos: 0, out: String::with_capacity(typed.len() * 3) };
    while w.pos < w.text.len() {
        w.step();
    }
    w.out
}

/// Capitals mean something only for these letters.
fn fold_case(c: char) -> char {
    if "OIUDGNRSTYZ".contains(c) { c } else { c.to_ascii_lowercase() }
}

fn is_vowel(c: Option<char>) -> bool {
    c.is_some_and(|c| "aeiouAEIOU".contains(c))
}

fn is_consonant(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic()) && !is_vowel(c)
}

struct Writer {
    text: Vec<char>,
    pos: usize,
    out: String,
}

impl Writer {
    fn next(&self, n: usize) -> Option<char> {
        self.text.get(self.pos + n).copied()
    }

    fn prev(&self, n: usize) -> Option<char> {
        self.pos.checked_sub(n).map(|i| self.text[i])
    }

    fn put(&mut self, bangla: &str, letters: usize) {
        self.out.push_str(bangla);
        self.pos += letters;
    }

    /// Writes `bangla` if the text continues with `letters`.
    fn take(&mut self, letters: &str, bangla: &str) -> bool {
        let found = letters.chars().enumerate().all(|(i, c)| self.next(i) == Some(c));
        if found {
            self.put(bangla, letters.len());
        }
        found
    }

    fn step(&mut self) {
        let c = self.text[self.pos];
        let next = self.next(1);
        let forced = next == Some('`');
        let prev = self.prev(1);
        // Not right after a letter or digit.
        let beginning = !prev.is_some_and(|p| p.is_ascii_alphanumeric());
        let after_consonant = is_consonant(prev);
        match c {
            '0'..='9' => {
                let digit = char::from_u32(0x09E6 + c as u32 - '0' as u32).unwrap_or(c);
                self.out.push(digit);
                self.pos += 1;
            }
            'o' => self.small_o(prev, beginning, forced),
            'O' => {
                let _ = self.take("OI`", "ৈ")
                    || self.take("OU`", "ৌ")
                    || self.take("O`", "ো")
                    || (!after_consonant && (self.take("OI", "ঐ") || self.take("OU", "ঔ") || self.take("O", "ও")))
                    || self.take("OI", "ৈ")
                    || self.take("OU", "ৌ")
                    || self.take("O", "ো");
            }
            'a' if next == Some('Z') => self.put("অ্যা", 2),
            'a' if forced => self.put("া", 2),
            'a' if beginning || prev == Some('a') => self.put("আ", 1),
            'a' if !after_consonant => self.put("\u{09DF}া", 1),
            'a' => self.put("া", 1),
            'i' => self.vowel("ই", "ি", after_consonant, forced),
            'I' => self.vowel("ঈ", "ী", after_consonant, forced),
            'u' => self.vowel("উ", "ু", after_consonant, forced),
            'U' => self.vowel("ঊ", "ূ", after_consonant, forced),
            'e' if forced => self.put("ে", 2),
            'e' if next == Some('e') => self.put(if after_consonant { "ী" } else { "ঈ" }, 2),
            'e' => self.put(if after_consonant { "ে" } else { "এ" }, 1),
            'r' | 'R' => self.r(after_consonant),
            'z' => self.put("য", 1),
            'Z' => self.ya_phala(prev),
            'y' if !after_consonant && !beginning => self.put("\u{09DF}", 1),
            'y' if beginning => self.put("ই\u{09DF}", 1),
            'y' => self.ya_phala(prev),
            'Y' => self.put("\u{09DF}", 1),
            'w' if beginning && is_vowel(next) => self.put("ও\u{09DF}", 1),
            'w' if after_consonant => self.put("্ব", 1),
            'w' => self.put("ও", 1),
            'q' => self.put("ক", 1),
            'x' => self.put(if beginning { "এক্স" } else { "ক্স" }, 1),
            '.' => self.dot(next),
            ':' if forced => self.put(":", 2),
            ':' => self.put("ঃ", 1),
            '^' if forced => self.put("^", 2),
            '^' => self.put("ঁ", 1),
            ',' if next == Some(',') => self.put("\u{09CD}\u{200C}", 2),
            '$' => self.put("৳", 1),
            '`' => self.pos += 1,
            _ => {
                if !CLUSTERS.iter().any(|(letters, bangla)| self.take(letters, bangla)) {
                    self.out.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    fn vowel(&mut self, letter: &str, sign: &str, after_consonant: bool, forced: bool) {
        if forced {
            self.put(sign, 2);
        } else {
            self.put(if after_consonant { sign } else { letter }, 1);
        }
    }

    fn small_o(&mut self, prev: Option<char>, beginning: bool, forced: bool) {
        if (!is_consonant(prev) || beginning) && !forced {
            let _ = self.take("oo", "উ")
                || self.take("oZ", "অ্য")
                || self.take("o", if is_vowel(prev) && prev != Some('o') { "ও" } else { "অ" });
        } else {
            let _ = self.take("oo", "ু") || self.take("o`", "") || self.take("o", "");
        }
    }

    fn ya_phala(&mut self, prev: Option<char>) {
        let before = self.prev(2);
        let r_phala = is_consonant(before) && !matches!(before, Some('r' | 'y' | 'w' | 'x'));
        self.put(if prev == Some('r') && !r_phala { RA_YA_PHALA } else { YA_PHALA }, 1);
    }

    fn r(&mut self, after_consonant: bool) {
        let vowel_sign = after_consonant || self.next(3) == Some('`');
        if self.take("rri", if vowel_sign { "ৃ" } else { "ঋ" }) {
            return;
        }
        let after = self.next(2);
        if !after_consonant && !is_vowel(after) && after.is_some() && after != Some('r') && self.take("rr", "র্") {
            return;
        }
        let joins = after_consonant && !matches!(self.prev(1), Some('r' | 'y' | 'w' | 'x' | 'Z'));
        let _ = self.take("Rg", "\u{09DC}্গ")
            || self.take("Rh", "\u{09DD}")
            || self.take("r", if joins { "্র" } else { "র" })
            || self.take("R", "\u{09DC}");
    }

    fn dot(&mut self, next: Option<char>) {
        if next.is_some_and(|c| c.is_ascii_digit()) {
            self.put(".", 1);
            return;
        }
        let _ = self.take("...", "...") || self.take(".`", ".") || self.take("..", "।।") || self.take(".", "।");
    }
}
