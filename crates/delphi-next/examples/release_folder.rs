//! For `scripts/pack.sh` only, and not shipped: write a release folder's `RELEASE.json`, or check the folder against it.
//!
//!   release_folder write <folder> <version> <build> <date>
//!   release_folder check <folder>

use delphi_next::release;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["write", dir, version, build, date] => release::write(Path::new(dir), version, build, date),
        ["check", dir] => release::verify(Path::new(dir)).map(|m| println!("{} files match RELEASE.json", m.files.len())).map_err(|faults| faults.join("\n")),
        _ => Err("usage: release_folder write <folder> <version> <build> <date> | check <folder>".into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
