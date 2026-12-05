//! `specs/138a` AC-6 (`§3`): the desktop app's private key, `<home>/app/key.json`, never travels by accident. It is not in a
//! `delphi debug bundle`, not in an `/export all`, and not in a bundle export. Every run uses a temporary `--home`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");
/// What the key file holds in the test: a marker no other file has.
const MARKER: &str = "f00dfeedcafe0123456789abcdef138a";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// A key file as the app writes one (`app/src-tauri/src/key.rs`): mode 0600 in a 0700 folder.
fn plant_key(under: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let dir = under.join("app");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir.join("key.json"), format!("{{\"name\":\"app-0a1b2c\",\"seed\":\"{MARKER}{MARKER}\"}}\n")).unwrap();
    std::fs::set_permissions(dir.join("key.json"), std::fs::Permissions::from_mode(0o600)).unwrap();
}

struct Host;

impl delphi_bundle::Host for Host {
    fn provenance(&self, _text: &str) -> Vec<String> {
        Vec::new()
    }
    fn skill_errors(&self, _fm: &serde_yaml::Mapping, _dir: &str) -> Vec<String> {
        Vec::new()
    }
    fn role_scope(&self, _role: &str) -> Option<delphi_bundle::RoleScope> {
        None
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &dest)
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// Every file under `dir`, as text (lossy).
fn texts(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() {
            texts(&e.path(), out);
        } else {
            out.push((e.path(), String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned()));
        }
    }
}

#[test]
fn spec_138a_ac_6_the_app_key_is_never_exported() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    std::fs::create_dir(&home).unwrap();
    plant_key(&home);

    // `delphi debug bundle`: the archive holds none of the key, and its manifest says keys are not included.
    let out = t.path().join("share.tar.gz");
    let o = Command::new(DELPHI).args(["debug", "bundle", "-o"]).arg(&out).arg("--home").arg(&home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_HOME").stdin(Stdio::null()).current_dir(t.path()).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&out).unwrap()));
    let mut names = Vec::new();
    for e in archive.entries().unwrap() {
        let mut e = e.unwrap();
        let name = e.path().unwrap().to_string_lossy().into_owned();
        let mut body = String::new();
        std::io::Read::read_to_string(&mut e, &mut body).unwrap();
        assert!(!body.contains(MARKER) && !name.contains("key.json"), "{name} carries the app key");
        if name.ends_with("MANIFEST.txt") {
            assert!(body.contains("Not included:") && body.contains("keys"), "{body}");
        }
        names.push(name);
    }
    assert!(names.iter().any(|n| n.ends_with("/MANIFEST.txt")), "{names:?}");

    // A bundle export (`delphi bundle export --claude-plugin`): a tree that holds an app key file does not carry it out.
    let src = t.path().join("bundle");
    copy(&repo().join("dev/bundles/acme-platform"), &src);
    plant_key(&src);
    plant_key(&src.join("knowledge"));
    let plugin = t.path().join("plugin");
    delphi_bundle::export::claude_plugin(&src, &plugin, false, &Host).unwrap();
    let mut files = Vec::new();
    texts(&plugin, &mut files);
    assert!(files.iter().any(|(p, _)| p.ends_with("bundle.toml")), "the export wrote the bundle");
    for (p, body) in &files {
        assert!(!body.contains(MARKER), "{} carries the app key", p.display());
    }
    assert!(delphi_bundle::export::is_app_key("app/key.json") && delphi_bundle::export::is_app_key("knowledge/app/key.json") && !delphi_bundle::export::is_app_key("app/key.jsonl"));

    // `delphi bundle package` (red-team P2 item 5): the tree a package is written from holds no app key, so neither does the archive.
    let tree = delphi_bundle::Tree::open(&src);
    assert!(tree.entries.iter().all(|e| !e.path.ends_with("app/key.json")) && tree.get("bundle.toml").is_some(), "the tree is the bundle without the key");
    let mut archive = Vec::new();
    delphi_bundle::archive::write(&tree, &mut archive).unwrap();
    assert!(!String::from_utf8_lossy(&archive).contains(MARKER), "the package carries the app key");

    // `/export all` (the console's `exportAll`) is built from the mission's events alone and reads no file: a static check of its source.
    let session = std::fs::read_to_string(repo().join("ui/src/session.ts")).unwrap();
    let body = &session[session.find("export function exportAll(").expect("exportAll is in session.ts")..];
    assert!(body.starts_with("export function exportAll(events: any[], info: Info, mission: string"), "its inputs are the events, the role names and the mission");
    for read in ["node:fs", "from 'fs'", "readFile", "key.json", "require("] {
        assert!(!session.contains(read), "session.ts must not read files: {read}");
    }
}
