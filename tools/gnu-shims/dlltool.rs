// Stand-in for GNU dlltool (which needs a missing `as.exe`): builds the import library with rust-lld.
use std::{env, process::{exit, Command}};
fn main() {
    let a: Vec<String> = env::args().collect();
    let get = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].clone());
    let (def, dll, out) = (get("-d").unwrap(), get("-D").unwrap(), get("-l").unwrap());
    let machine = if get("-m").map_or(false, |m| m == "i386") { "x86" } else { "x64" };
    let body = std::fs::read_to_string(&def).unwrap();
    let body = if body.trim_start().starts_with("LIBRARY") { body } else { format!("LIBRARY \"{dll}\"\r\n{body}") };
    let d2 = format!("{def}.lld.def");
    std::fs::write(&d2, body).unwrap();
    let st = Command::new(env!("LLD")).args(["-flavor", "link", "/lib", "/nologo"])
        .arg(format!("/def:{d2}")).arg(format!("/machine:{machine}")).arg(format!("/out:{out}")).status().unwrap();
    exit(st.code().unwrap_or(1));
}
