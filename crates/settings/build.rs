//! Puts the icon and the manifest into the program. Needs no resource compiler: a .res file is only
//! a list of entries. LLVM's and Microsoft's linkers read it; GNU ld does not.

use std::{env, fs, path::Path};

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;
const MANIFEST: u16 = 24;

fn entry(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for n in [0xFFFF, kind, 0xFFFF, id, 0, 0, 0, if data.is_empty() { 0 } else { 0x0409 }, 0, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn main() {
    println!("cargo:rerun-if-changed=manifest.xml");
    println!("cargo:rerun-if-changed=../../assets/shobdo.ico");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let mut out = Vec::new();
    entry(&mut out, 0, 0, &[]);
    entry(&mut out, MANIFEST, 1, &fs::read("manifest.xml").unwrap());

    // An .ico file and an icon group differ only in how they point to the pictures.
    let ico = fs::read("../../assets/shobdo.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let about = &ico[6 + 16 * i as usize..][..16];
        let number = |at: usize| u32::from_le_bytes(about[at..at + 4].try_into().unwrap()) as usize;
        entry(&mut out, ICON, i + 1, &ico[number(12)..][..number(8)]);
        group.extend(&about[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    entry(&mut out, ICON_GROUP, 1, &group);

    let file = Path::new(&env::var("OUT_DIR").unwrap()).join("shobdo.res");
    fs::write(&file, out).unwrap();
    println!("cargo:rustc-link-arg-bins={}", file.display());
    println!("cargo:rustc-link-arg-tests={}", file.display());
}
