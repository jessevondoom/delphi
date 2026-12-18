//! Lists the release's own specs and reference for the `about/` seed (`specs/064` §7). Markdown only, so the binary
//! does not carry the specs' images.
//!
//! Also the release's expected plugin payload (spec 074-A1 (b), S7 part 3): the path and sha256 of every file of each checked-in
//! plugin tree the release ships, from the checked-in list `release-payload.list`, so a host-produced payload can be verified
//! against the release. Reads only, under the repository.

mod build_payload;

use std::path::Path;

/// The release's expected payload, from the checked-in list (see `build_payload.rs`), read through one pinned descriptor of the
/// repository root; any error stops the build. Inside a git checkout whose top level is this root, the list must name exactly the
/// tracked files of each shipped tree (`git ls-files`), or the build stops; outside one (a source tarball) the list alone decides.
fn payload_tables(root: &Path) -> String {
    let pinned = build_payload::pin(root).unwrap_or_else(|e| panic!("{e}"));
    let list_path = root.join(build_payload::LIST);
    println!("cargo:rerun-if-changed={}", list_path.display());
    let list = build_payload::read_file(&pinned, Path::new(build_payload::LIST), 1 << 20).unwrap_or_else(|e| panic!("{e}"));
    let list = String::from_utf8(list).unwrap_or_else(|e| panic!("{}: {e}", list_path.display()));
    let entries = build_payload::parse(&list).unwrap_or_else(|e| panic!("{e}"));
    if let Some(tracked) = tracked_files(root) {
        for (tree, _) in build_payload::TREES {
            build_payload::membership(&entries, tree, &tracked(tree)).unwrap_or_else(|e| panic!("{e}"));
        }
    }
    build_payload::table(&pinned, root, &entries, &mut |f| println!("cargo:rerun-if-changed={}", f.display())).unwrap_or_else(|e| panic!("{e}"))
}

/// When `root` is the top level of a git checkout: a lookup of the tracked files of a shipped tree. A `git ls-files` that fails
/// there stops the build; no git, or another top level, is `None`.
fn tracked_files(root: &Path) -> Option<impl Fn(&str) -> Vec<String>> {
    let git = move |args: &[&str]| std::process::Command::new("git").arg("-C").arg(root).args(args).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").output();
    let top = git(&["rev-parse", "--show-toplevel"]).ok().filter(|o| o.status.success())?;
    let top = std::path::PathBuf::from(String::from_utf8(top.stdout).ok()?.trim_end());
    if top.canonicalize().ok()? != root.canonicalize().ok()? {
        return None;
    }
    if let Some(index) = git(&["rev-parse", "--git-path", "index"]).ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()) {
        let index = Path::new(index.trim_end());
        println!("cargo:rerun-if-changed={}", if index.is_absolute() { index.to_path_buf() } else { root.join(index) }.display());
    }
    Some(move |tree: &str| {
        let dir = build_payload::TREES.iter().find(|(t, _)| *t == tree).map(|(_, d)| *d).unwrap_or_else(|| panic!("unknown tree {tree}"));
        let out = git(&["ls-files", "-z", "--", dir]).unwrap_or_else(|e| panic!("git ls-files {dir}: {e}"));
        if !out.status.success() {
            panic!("git ls-files {dir}: {}", String::from_utf8_lossy(&out.stderr));
        }
        out.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8(s.to_vec()).unwrap_or_else(|e| panic!("git ls-files {dir}: {e}"))).collect()
    })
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
