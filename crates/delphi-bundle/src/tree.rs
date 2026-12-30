//! Steps 1 to 3 of `specs/023` §10: the shape of the tree, its bytes, and the entries a plugin brings that Delphi ignores.

use crate::{sources, Report};
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

pub const MAX_FILES: usize = 2000;
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_TREE_BYTES: u64 = 64 * 1024 * 1024;
/// Entries the standard defines at the top level; anything else is ignored with a note (step 3).
const KNOWN_TOP: [&str; 15] = ["bundle.toml", "README.md", "LICENSE", "CHANGELOG.md", ".delphi-bundle", ".claude-plugin", "knowledge", "skills", "agents", "behavior", "evals", "vectors", ".mcp.json", "sources", "tools"];
/// What a Claude Code plugin brings that a bundle ignores (`specs/025` §2.3).
const PLUGIN_IGNORED: [&str; 9] = ["commands", "hooks", "output-styles", "workflows", "monitors", "themes", ".lsp.json", "settings.json", "CLAUDE.md"];

/// One regular file of the bundle, by its path relative to the root with `/` separators.
#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub abs: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Default)]
pub struct Tree {
    pub root: PathBuf,
    /// Regular files only, sorted by path. Anything else was reported by step 1 and left out.
    pub entries: Vec<Entry>,
}

impl Tree {
    /// The regular files of the directory, as step 1 sees them (problems are `validate`'s to report, not this).
    pub fn open(dir: &Path) -> Tree {
        scan(dir, &mut Report::default())
    }

    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.entries.binary_search_by(|e| e.path.as_str().cmp(path)).ok().map(|i| &self.entries[i])
    }

    pub fn has_dir(&self, dir: &str) -> bool {
        let p = format!("{}/", dir);
        self.entries.iter().any(|e| e.path.starts_with(&p))
    }

    pub fn under<'a>(&'a self, prefix: &str) -> impl Iterator<Item = &'a Entry> + 'a {
        let prefix = prefix.to_string();
        self.entries.iter().filter(move |e| e.path.starts_with(&prefix))
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(&self.get(path)?.abs).ok()
    }

    /// The file as text, or `None` when it is missing or not UTF-8 (step 2 reports the latter).
    pub fn text(&self, path: &str) -> Option<String> {
        String::from_utf8(self.read(path)?).ok()
    }

    /// Every text file under `prefix` ending in `ext`, as path to text.
    pub fn texts(&self, prefix: &str, ext: &str) -> BTreeMap<String, String> {
        self.under(prefix).filter(|e| e.path.ends_with(ext)).filter_map(|e| Some((e.path.clone(), self.text(&e.path)?))).collect()
    }
}

/// Files outside `vectors/` and `sources/` are subject to the file and size caps; each of those has its own
/// (step 12 and `specs/023` §2.1).
pub fn in_vectors(path: &str) -> bool {
    path.starts_with("vectors/")
}

fn plain(path: &str) -> bool {
    !in_vectors(path) && !sources::in_sources(path)
}

pub fn scan(dir: &Path, r: &mut Report) -> Tree {
    let mut tree = Tree { root: dir.to_path_buf(), entries: Vec::new() };
    let name_ok = Regex::new(r"^[A-Za-z0-9._-]{1,64}$").unwrap();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut top: Vec<String> = Vec::new();
    walk(dir, "", &name_ok, &mut tree, &mut seen, &mut top, r);
    // `specs/138a` §3 (red-team P2 item 5): the desktop app's private key is never part of a bundle: not hashed, not packaged, not exported,
    // wherever a tree holds a file `app/key.json`.
    tree.entries.retain(|e| !crate::export::is_app_key(&e.path));
    tree.entries.sort_by(|a, b| a.path.cmp(&b.path));

    let outside: Vec<&Entry> = tree.entries.iter().filter(|e| plain(&e.path)).collect();
    if outside.len() > MAX_FILES {
        r.fail(1, "", format!("{} files outside vectors/ (cap {})", outside.len(), MAX_FILES));
    }
    let total: u64 = outside.iter().map(|e| e.bytes).sum();
    if total > MAX_TREE_BYTES {
        r.fail(1, "", format!("{} MiB outside vectors/ (cap {} MiB)", total / (1024 * 1024), MAX_TREE_BYTES / (1024 * 1024)));
    }
    for e in &outside {
        if e.bytes > MAX_FILE_BYTES {
            r.fail(1, &e.path, format!("{} bytes (cap {} bytes outside vectors/)", e.bytes, MAX_FILE_BYTES));
        }
    }
    let src: Vec<&Entry> = tree.entries.iter().filter(|e| sources::in_sources(&e.path)).collect();
    if src.len() > sources::MAX_FILES {
        r.fail(1, "sources/", format!("{} files (cap {})", src.len(), sources::MAX_FILES));
    }
    let src_total: u64 = src.iter().map(|e| e.bytes).sum();
    if src_total > sources::MAX_BYTES {
        r.fail(1, "sources/", format!("{} MiB (cap {} MiB)", src_total / (1024 * 1024), sources::MAX_BYTES / (1024 * 1024)));
    }
    for e in &src {
        let cap = if sources::is_asset(&e.path) { sources::MAX_ASSET_BYTES } else { sources::MAX_TEXT_BYTES };
        if e.bytes > cap {
            r.fail(1, &e.path, format!("{} bytes (cap {} bytes for a source {})", e.bytes, cap, if cap == sources::MAX_ASSET_BYTES { "asset" } else { "text file" }));
        }
    }
    check_bytes(&tree, r);
    for t in &top {
        if PLUGIN_IGNORED.contains(&t.as_str()) {
            r.note(3, t, "a plugin entry Delphi ignores (specs/025 §2.3)");
        } else if !KNOWN_TOP.contains(&t.as_str()) && t != "bin" {
            r.note(3, t, "not part of the bundle standard; ignored");
        }
    }
    tree
}

fn walk(dir: &Path, rel: &str, name_ok: &Regex, tree: &mut Tree, seen: &mut BTreeMap<String, String>, top: &mut Vec<String>, r: &mut Report) {
    let Ok(rd) = fs::read_dir(dir) else {
        r.fail(1, rel, "cannot read the directory");
        return;
    };
    let mut names: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    for name in names {
        let path = if rel.is_empty() { name.clone() } else { format!("{}/{}", rel, name) };
        let abs = dir.join(&name);
        if rel.is_empty() {
            top.push(name.clone());
        }
        if name == ".git" {
            r.fail(1, &path, "a `.git` entry (a bundle is a tree, not a repository)");
            continue;
        }
        if !name_ok.is_match(&name) || name == "." || name == ".." {
            r.fail(1, &path, "name outside ^[A-Za-z0-9._-]{1,64}$");
            continue;
        }
        let key: String = path.nfc().collect::<String>().to_lowercase();
        if let Some(prev) = seen.insert(key, path.clone()) {
            r.fail(1, &path, format!("differs from `{}` only by case or normalization", prev));
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&abs) else {
            r.fail(1, &path, "cannot stat");
            continue;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            r.fail(1, &path, "a symbolic link");
        } else if ft.is_dir() {
            if rel.is_empty() && name == "bin" {
                r.fail(1, &path, "a `bin/` directory (Claude Code puts bin/ on the shell PATH; a bundle has none)");
                continue;
            }
            walk(&abs, &path, name_ok, tree, seen, top, r);
        } else if ft.is_file() {
            if hard_linked(&meta) {
                r.fail(1, &path, "a hard link");
                continue;
            }
            tree.entries.push(Entry { path, abs, bytes: meta.len() });
        } else {
            r.fail(1, &path, "not a regular file (device, FIFO or socket)");
        }
    }
}

#[cfg(unix)]
fn hard_linked(m: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    m.nlink() > 1
}

#[cfg(not(unix))]
fn hard_linked(_: &fs::Metadata) -> bool {
    false
}

/// A character a text file may not contain: controls other than `\n` and `\t`, bidi controls, tag characters.
pub fn bad_char(c: char) -> Option<&'static str> {
    match c {
        '\n' | '\t' => None,
        c if c.is_control() => Some("a control character"),
        '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => Some("a bidi control"),
        '\u{e0000}'..='\u{e007f}' => Some("a tag character"),
        _ => None,
    }
}

/// Binary files are allowed only where a bundle needs them, and only as these types (`specs/023` §2).
fn binary_allowed(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("");
    let kind_ok = matches!(ext, "png" | "pdf");
    let place_ok = path.starts_with("knowledge/") || (path.starts_with("skills/") && (path.contains("/templates/") || path.contains("/assets/")));
    kind_ok && place_ok
}

fn check_bytes(tree: &Tree, r: &mut Report) {
    let tool_exempt = crate::manifest::verified_tool_entries_from_tree(tree);
    for e in &tree.entries {
        if in_vectors(&e.path) {
            continue;
        }
        if tool_exempt.contains(&e.path) {
            continue;
        }
        if sources::in_sources(&e.path) && sources::is_asset(&e.path) {
            check_asset(e, r);
            continue;
        }
        let cap = if sources::in_sources(&e.path) { sources::MAX_TEXT_BYTES } else { MAX_FILE_BYTES };
        let ext = e.path.rsplit('.').next().unwrap_or("");
        if !sources::in_sources(&e.path) && matches!(ext, "png" | "pdf") {
            if !binary_allowed(&e.path) {
                r.fail(2, &e.path, format!("a .{} file outside knowledge/ and skills/*/{{templates,assets}}/", ext));
            }
            continue;
        }
        if e.bytes > cap {
            continue; // already reported by step 1; do not read it
        }
        let Ok(bytes) = fs::read(&e.abs) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            r.fail(2, &e.path, "not UTF-8 text (binary files are allowed only as .png/.pdf in knowledge/ and skill templates/assets)");
            continue;
        };
        if text.contains('\r') {
            r.fail(2, &e.path, "carriage returns: line endings must be LF (the packager normalizes them before hashing)");
        }
        if !text.nfc().eq(text.chars()) {
            r.fail(2, &e.path, "not NFC-normalized");
        }
        if let Some((line, what)) = text.lines().enumerate().find_map(|(i, l)| l.chars().find_map(bad_char).map(|w| (i + 1, w))) {
            r.fail(2, &e.path, format!("line {} has {}", line, what));
        }
    }
}

/// A source asset is never executed or decoded here; the check is that its bytes are what its extension says, and that
/// an SVG carries no script.
fn check_asset(e: &Entry, r: &mut Report) {
    if e.bytes > sources::MAX_ASSET_BYTES {
        return; // reported by step 1
    }
    let ext = e.path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let Ok(bytes) = fs::read(&e.abs) else { return };
    let ok = match ext.as_str() {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "pdf" => bytes.starts_with(b"%PDF-"),
        "svg" | "csv" => match std::str::from_utf8(&bytes) {
            Ok(t) if ext == "svg" => {
                let l = t.to_ascii_lowercase();
                !(l.contains("<script") || l.contains("javascript:") || l.contains("<foreignobject") || l.contains("<!entity"))
            }
            Ok(t) => t.chars().all(|c| c == '\r' || bad_char(c).is_none()),
            Err(_) => false,
        },
        _ => return, // an unknown extension is reported by step 7a
    };
    if !ok {
        r.fail(2, &e.path, format!("the bytes are not a plain .{} (wrong signature, not UTF-8, or active content)", ext));
    }
}
