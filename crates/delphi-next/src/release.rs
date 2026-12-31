//! The release folder (HOST-20): what `scripts/pack.sh` makes, `RELEASE.json` lists and an install or update checks before it uses it.
//!
//! `RELEASE.json` holds the version, the build (a commit), the date and the SHA-256 of every other file, paths sorted. A signature will
//! sign its bytes, so it needs no change for that; the signature's own file must then be allowed beside it in [`verify`].

use crate::library::sha256_hex;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "RELEASE.json";
pub const PROGRAM: &str = "delphi";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub build: String,
    pub date: String,
    /// Path in the folder, with `/`, to the SHA-256 of the file.
    pub files: BTreeMap<String, String>,
}

/// Read `RELEASE.json` without checking the files it lists.
pub fn read(dir: &Path) -> Result<Manifest, String> {
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{FILE} is not valid JSON: {e}"))?;
    let word = |k: &str| v[k].as_str().filter(|s| !s.is_empty() && !s.contains(char::is_control)).map(String::from).ok_or_else(|| format!("{FILE} has no `{k}`"));
    let files = v["files"].as_object().ok_or_else(|| format!("{FILE} has no `files`"))?;
    let files = files.iter().map(|(p, h)| Ok((p.clone(), h.as_str().ok_or_else(|| format!("{FILE} has no hash for {p}"))?.to_string()))).collect::<Result<_, String>>()?;
    Ok(Manifest { version: word("version")?, build: word("build")?, date: word("date")?, files })
}

/// The SHA-256 of every file in the folder but `RELEASE.json`, and a line for each thing that is not a plain file. No link is followed.
fn hashes(dir: &Path) -> (BTreeMap<String, String>, Vec<String>) {
    let (mut files, mut faults) = (BTreeMap::new(), Vec::new());
    for entry in walkdir::WalkDir::new(dir).min_depth(1).sort_by_file_name() {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                faults.push(format!("unreadable: {e}"));
                continue;
            }
        };
        let rel = entry.path().strip_prefix(dir).unwrap_or(entry.path());
        let shown = rel.display().to_string();
        let kind = entry.file_type();
        if kind.is_symlink() {
            faults.push(format!("link: {shown}"));
        } else if kind.is_file() {
            match (rel.to_str(), std::fs::read(entry.path())) {
                (Some(FILE), _) => {}
                // Finder writes one into any folder a person opens.
                _ if entry.file_name() == ".DS_Store" => {}
                (Some(rel), Ok(bytes)) => {
                    files.insert(rel.to_string(), sha256_hex(&bytes));
                }
                (None, _) => faults.push(format!("name is not plain text: {shown}")),
                (_, Err(e)) => faults.push(format!("unreadable: {shown}: {e}")),
            }
        } else if !kind.is_dir() {
            faults.push(format!("not a plain file: {shown}"));
        }
    }
    (files, faults)
}

/// Write `RELEASE.json` for the files now in the folder.
pub fn write(dir: &Path, version: &str, build: &str, date: &str) -> Result<(), String> {
    let (files, faults) = hashes(dir);
    if !faults.is_empty() {
        return Err(faults.join("\n"));
    }
    let text = serde_json::to_string_pretty(&json!({"version": version, "build": build, "date": date, "files": files})).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(FILE), text + "\n").map_err(|e| format!("cannot write {FILE}: {e}"))
}

/// Check a folder against its `RELEASE.json`. On failure, one line for each file at fault.
/// The files are found by walking the folder, so a listed path that leaves it is never opened: it counts as missing.
pub fn verify(dir: &Path) -> Result<Manifest, Vec<String>> {
    let manifest = read(dir).map_err(|e| vec![e])?;
    let (found, mut faults) = hashes(dir);
    if !manifest.files.contains_key(PROGRAM) {
        faults.push(format!("not listed: {PROGRAM}, the program itself"));
    }
    for (path, hash) in &manifest.files {
        match found.get(path) {
            None => faults.push(format!("missing: {path}")),
            Some(now) if now != hash => faults.push(format!("changed: {path}")),
            Some(_) => {}
        }
    }
    faults.extend(found.keys().filter(|p| !manifest.files.contains_key(*p)).map(|p| format!("extra: {p}")));
    if faults.is_empty() {
        Ok(manifest)
    } else {
        Err(faults)
    }
}

/// The folder of the running program, links resolved: an installed program is started through a link to a link.
pub fn program_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| format!("cannot locate the current executable: {e}"))?;
    exe.parent().map(Path::to_path_buf).ok_or_else(|| format!("{} is in no folder", exe.display()))
}

/// What `--version` says: the line, and the same as data. It reads `RELEASE.json` and hashes nothing.
pub fn version() -> (String, Value) {
    let own = env!("CARGO_PKG_VERSION");
    let dir = program_dir().ok().filter(|d| d.join(FILE).exists());
    match dir.map(|d| read(&d)) {
        None => (format!("{PROGRAM} {own}, built from source\n"), json!({"version": own})),
        Some(Ok(m)) if m.version == own => (format!("{PROGRAM} {own}, build {}, {}\n", m.build, m.date), json!({"version": own, "build": m.build, "date": m.date})),
        Some(Ok(m)) => (format!("{PROGRAM} {own}, but the {FILE} beside it is for {}\n", m.version), json!({"version": own, "problem": "RELEASE.json is for another version"})),
        Some(Err(e)) => (format!("{PROGRAM} {own}, but {e}\n"), json!({"version": own, "problem": e})),
    }
}

/// Make `to` hold exactly the release in `from`, whose manifest was just verified. An existing copy is repaired where it stands, file by
/// file, so that nothing reading it ever finds the folder gone; `RELEASE.json` comes last.
pub fn copy(from: &Path, to: &Path, manifest: &Manifest) -> Result<(), String> {
    let at = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(to).map_err(|e| at(to, e))?;
    // What is not in the release goes first: a link in place of a folder would lead the copy elsewhere.
    for entry in walkdir::WalkDir::new(to).min_depth(1).into_iter().flatten().filter(|e| !e.file_type().is_dir()) {
        let rel = entry.path().strip_prefix(to).ok().and_then(Path::to_str).unwrap_or_default();
        if !entry.file_type().is_file() || !(rel == FILE || manifest.files.contains_key(rel)) {
            std::fs::remove_file(entry.path()).map_err(|e| at(entry.path(), e))?;
        }
    }
    for rel in manifest.files.keys().map(String::as_str).chain([FILE]) {
        let (source, target) = (from.join(rel), to.join(rel));
        if manifest.files.get(rel).is_some_and(|hash| std::fs::read(&target).is_ok_and(|b| sha256_hex(&b) == *hash)) {
            if rel == PROGRAM {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).map_err(|e| at(&target, e))?;
            }
            continue;
        }
        let tmp = to.join(".arriving");
        let copy_one = || -> Result<(), String> {
            std::fs::copy(&source, &tmp).map_err(|e| at(&source, e))?;
            if rel == PROGRAM {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| at(&tmp, e))?;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| at(parent, e))?;
            }
            if target.is_dir() {
                std::fs::remove_dir_all(&target).map_err(|e| at(&target, e))?;
            }
            std::fs::rename(&tmp, &target).map_err(|e| at(&target, e))
        };
        if let Err(e) = copy_one() {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    match verify(to) {
        Ok(copied) if copied == *manifest => Ok(()),
        Ok(_) => Err("the folder changed while it was copied".into()),
        Err(faults) => Err(faults.join("; ")),
    }
}
