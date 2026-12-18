//! Lists the release's own specs and reference for the `about/` seed (`specs/064` §7). Markdown only, so the binary
//! does not carry the specs' images.
//!
//! Also the release's expected plugin payload (spec 074-A1 (b), S7 part 3): the path and sha256 of every file of each checked-in
//! plugin tree the release ships, from the checked-in list `release-payload.list`, so a host-produced payload can be verified
//! against the release. Reads only, under the repository.

mod build_payload;

use std::path::Path;

/// The release's expected payload, from the checked-in list (see `build_payload.rs`), read through one pinned descriptor of the
/// repository root; any error stops the build. This script starts no process: that the list names exactly the tracked files of
/// each shipped tree is checked by `tests/release_payload_list.rs`, which CI runs on every pull request.
fn payload_tables(root: &Path) -> String {
    let pinned = build_payload::pin(root).unwrap_or_else(|e| panic!("{e}"));
    let list_path = root.join(build_payload::LIST);
    println!("cargo:rerun-if-changed={}", list_path.display());
    let list = build_payload::read_file(&pinned, Path::new(build_payload::LIST), 1 << 20).unwrap_or_else(|e| panic!("{e}"));
    let list = String::from_utf8(list).unwrap_or_else(|e| panic!("{}: {e}", list_path.display()));
    let entries = build_payload::parse(&list).unwrap_or_else(|e| panic!("{e}"));
    build_payload::table(&pinned, root, &entries, &mut |f| println!("cargo:rerun-if-changed={}", f.display())).unwrap_or_else(|e| panic!("{e}"))
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().unwrap_or(root);
    let mut out = String::from("pub static ABOUT: &[(&str, &[u8])] = &[\n");
    for (dir, prefix) in [("specs", "about/specs"), ("docs/reference", "about/reference")] {
        let d = root.join(dir);
        println!("cargo:rerun-if-changed={}", d.display());
        let mut names: Vec<String> = std::fs::read_dir(&d).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".md")).collect()).unwrap_or_default();
        names.sort();
        for n in names {
            let abs = d.join(&n).canonicalize().unwrap();
            out.push_str(&format!("    ({:?}, include_bytes!({:?})),\n", format!("{}/{}", prefix, n), abs.to_string_lossy()));
        }
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("about.rs");
    std::fs::write(dest, out).unwrap();
    let payload = Path::new(&std::env::var("OUT_DIR").unwrap()).join("release_payload.rs");
    std::fs::write(payload, payload_tables(&root)).unwrap();
}
