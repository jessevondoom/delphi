//! Spec Handoff (O-163): one folder that product hands to engineering, holding a working demo, the spec, the standalone spec-review
//! page, and optionally `plan.toml` and an audit report, with `HANDOFF-MANIFEST.json` naming every file's SHA-256, path and size.
//! The same inputs give the same bytes: no dates, no places on this computer. No symlink is followed and no secret goes in.

use crate::library::sha256_hex;
use delphi_bundle::scan::{scan_text, Context};
use delphi_guard::secret::secret_listed;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "HANDOFF-MANIFEST.json";

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "netbsd", target_os = "openbsd"))]
const O_NOFOLLOW: i32 = 0x0100;
#[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
const O_NOFOLLOW: i32 = 0o100000;
#[cfg(all(target_os = "linux", not(any(target_arch = "aarch64", target_arch = "arm"))))]
const O_NOFOLLOW: i32 = 0o400000;

/// What goes in. `demo` is a file or a folder; the rest are files.
#[derive(Debug, Clone)]
pub struct Inputs {
    pub demo: PathBuf,
    pub spec: PathBuf,
    pub review_html: PathBuf,
    pub plan: Option<PathBuf>,
    pub audit_report: Option<PathBuf>,
}

/// One packaged file, as the manifest names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

struct Taken {
    bytes: Vec<u8>,
    permissions: fs::Permissions,
}

type Files = BTreeMap<String, Taken>;

/// Makes the handoff folder at `out`, which must not exist yet. Everything is read and checked before anything is written, and the
/// folder appears whole or not at all.
pub fn package(inputs: &Inputs, out: &Path) -> Result<Vec<Entry>, String> {
    if fs::symlink_metadata(out).is_ok() {
        return Err(format!("{} already exists: name a new folder", out.display()));
    }
    let files = collect(inputs)?;
    let entries: Vec<Entry> = files.iter().map(|(path, t)| Entry { path: path.clone(), sha256: sha256_hex(&t.bytes), size: t.bytes.len() as u64 }).collect();

    let name = out.file_name().ok_or_else(|| format!("cannot write {}", out.display()))?.to_string_lossy();
    let temp = out.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::create_dir(&temp).map_err(|e| format!("cannot create {}: {e}", temp.display()))?;
    let written = write(&temp, &files, &entries).and_then(|()| fs::rename(&temp, out).map_err(|e| format!("cannot create {}: {e}", out.display())));
    if written.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    written.map(|()| entries)
}

fn write(folder: &Path, files: &Files, entries: &[Entry]) -> Result<(), String> {
    for (path, taken) in files {
        let to = folder.join(path);
        let failed = |e: std::io::Error| format!("cannot write {path}: {e}");
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        fs::write(&to, &taken.bytes).map_err(failed)?;
        // A demo's script stays runnable.
        fs::set_permissions(&to, taken.permissions.clone()).map_err(failed)?;
    }
    let listed: Vec<serde_json::Value> = entries.iter().map(|e| serde_json::json!({"path": e.path, "sha256": e.sha256, "size": e.size})).collect();
    let manifest = serde_json::to_string_pretty(&serde_json::json!({"version": 1, "files": listed})).map_err(|e| e.to_string())?;
    fs::write(folder.join(MANIFEST), format!("{manifest}\n")).map_err(|e| format!("cannot write {MANIFEST}: {e}"))
}

fn collect(inputs: &Inputs) -> Result<Files, String> {
    let mut files = Files::new();
    demo(&inputs.demo, &mut files)?;

    let spec_name = file_name(&inputs.spec)?;
    take(&inputs.spec, "spec file", format!("spec/{spec_name}"), &mut files)?;
    take(&inputs.review_html, "spec-review page", "review/spec-review.html".into(), &mut files)?;
    if let Some(plan) = &inputs.plan {
        let taken = take(plan, "plan file", "plan.toml".into(), &mut files)?;
        std::str::from_utf8(&taken.bytes).ok().and_then(|t| t.parse::<toml::Table>().ok()).ok_or_else(|| format!("plan file {} is not TOML", plan.display()))?;
    }
    if let Some(report) = &inputs.audit_report {
        let taken = take(report, "audit report", "audit-report.json".into(), &mut files)?;
        serde_json::from_slice::<serde_json::Value>(&taken.bytes).map_err(|e| format!("audit report {} is not JSON: {e}", report.display()))?;
    }
    Ok(files)
}

/// The demo: one file, or every file of a folder. `.git` and `.DS_Store` are left out, as they are no part of a demo; a symlink or a
/// secret anywhere else refuses the whole handoff, so that nothing is dropped without a word.
fn demo(root: &Path, files: &mut Files) -> Result<(), String> {
    // A trailing `/` would follow a link at the root itself.
    let root = &root.components().collect::<PathBuf>();
    let meta = fs::symlink_metadata(root).map_err(|e| format!("demo {} is missing: {e}", root.display()))?;
    if !meta.is_dir() {
        let name = file_name(root)?;
        take(root, "demo", format!("demo/{name}"), files)?;
        return Ok(());
    }
    // `.` and `..` have no name of their own, so the folder's real one is asked for.
    let real = root.canonicalize().map_err(|e| format!("cannot read demo {}: {e}", root.display()))?;
    if real.file_name().and_then(|n| n.to_str()).is_some_and(secret_listed) {
        return Err(format!("demo {} is on the secret list", root.display()));
    }
    let before = files.len();
    let walk = walkdir::WalkDir::new(root).follow_links(false).sort_by_file_name().into_iter();
    for found in walk.filter_entry(|e| e.depth() == 0 || !(e.file_name() == ".git" || e.file_name() == ".DS_Store")) {
        let found = found.map_err(|e| format!("cannot read the demo: {e}"))?;
        if found.file_type().is_dir() {
            continue;
        }
        let parts = found.path().strip_prefix(root).map_err(|e| e.to_string())?;
        no_links_under(root, parts)?;
        let parts: Option<Vec<&str>> = parts.components().map(|c| c.as_os_str().to_str()).collect();
        let rel = parts.ok_or_else(|| format!("{}: the name is not plain text", found.path().display()))?.join("/");
        take(found.path(), "demo file", format!("demo/{rel}"), files)?;
    }
    if files.len() == before {
        return Err(format!("demo {} holds no files", root.display()));
    }
    Ok(())
}

fn file_name(path: &Path) -> Result<&str, String> {
    path.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("{}: no file name in plain text", path.display()))
}

/// Refuses a symlink at any step from `root` down to `rel`.
fn no_links_under(root: &Path, rel: &Path) -> Result<(), String> {
    let mut at = root.to_path_buf();
    for part in rel.components() {
        at.push(part);
        let meta = fs::symlink_metadata(&at).map_err(|e| format!("cannot read {}: {e}", at.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{} is a symlink: symlinks are not packaged", at.display()));
        }
    }
    Ok(())
}

/// The bytes and permissions of a plain file, both from one handle that does not follow a link.
fn read_plain(path: &Path) -> std::io::Result<Taken> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, O_NOFOLLOW);
    let mut file = options.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::other("not a plain file"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Taken { bytes, permissions: meta.permissions() })
}

/// Reads one file into `files` under `to`, unless it is a symlink, not a plain file, on the secret list, or holds a credential.
fn take<'a>(from: &Path, what: &str, to: String, files: &'a mut Files) -> Result<&'a Taken, String> {
    let shown = from.display();
    let meta = fs::symlink_metadata(from).map_err(|e| format!("{what} {shown} is missing: {e}"))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{what} {shown} is a symlink: symlinks are not packaged"));
    }
    if !meta.is_file() {
        return Err(format!("{what} {shown} is not a plain file"));
    }
    if secret_listed(&to) || secret_listed(file_name(from)?) {
        return Err(format!("{what} {shown} is on the secret list"));
    }
    let taken = read_plain(from).map_err(|e| format!("cannot read {what} {shown}: {e}"))?;
    // The line, never the value.
    let hits = scan_text(&String::from_utf8_lossy(&taken.bytes), &Context::default());
    if let Some(hit) = hits.iter().find(|h| matches!(h.class, "secret" | "token" | "private-key")) {
        return Err(format!("{what} {shown}, line {}: likely credentials ({})", hit.line, hit.class));
    }
    Ok(files.entry(to).or_insert(taken))
}

fn flag_value(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            let v = args.get(i + 1).ok_or_else(|| format!("{flag} requires a value"))?;
            return Ok(Some(v.clone()));
        }
        i += 1;
    }
    Ok(None)
}

/// Plain command `delphi handoff make --demo <path> --spec <file> --review <html-file> --out <dir> [--plan <toml>] [--audit-report <json>]` (ARCH-11).
pub fn command(ctx: &crate::cli::Ctx) -> crate::cli::Outcome {
    use crate::cli::{fail, Outcome};
    let sub = ctx.args.first().map(String::as_str).unwrap_or("");
    if sub != "make" {
        return fail(
            2,
            if sub.is_empty() { "`handoff` requires subcommand `make`".to_string() } else { format!("unknown handoff subcommand `{sub}`") },
            "run `delphi handoff make --demo <path> --spec <file> --review <html-file> --out <dir>`",
        );
    }
    let rest = &ctx.args[1..];
    // Reject unexpected positional arguments (only known --flag <value> pairs allowed).
    let mut idx = 0;
    while idx < rest.len() {
        match rest[idx].as_str() {
            "--demo" | "--spec" | "--review" | "--plan" | "--audit-report" => idx += 2,
            other => return fail(2, format!("unexpected argument `{other}` for `handoff make`"), "pass values with `--demo`, `--spec`, `--review`, `--plan`, `--audit-report`, and `--out`"),
        }
    }
    let req = |flag: &str| match flag_value(rest, flag) {
        Ok(Some(v)) => Ok(PathBuf::from(v)),
        Ok(None) => Err(format!("`handoff make` requires `{flag} <path>`")),
        Err(e) => Err(e),
    };
    let demo = match req("--demo") { Ok(v) => v, Err(e) => return fail(2, e, "pass `--demo <path>`") };
    let spec = match req("--spec") { Ok(v) => v, Err(e) => return fail(2, e, "pass `--spec <file>`") };
    let review_html = match req("--review") { Ok(v) => v, Err(e) => return fail(2, e, "pass `--review <html-file>`") };
    let plan = match flag_value(rest, "--plan") { Ok(v) => v.map(PathBuf::from), Err(e) => return fail(2, e, "pass `--plan <toml-file>`") };
    let audit_report = match flag_value(rest, "--audit-report") { Ok(v) => v.map(PathBuf::from), Err(e) => return fail(2, e, "pass `--audit-report <json-file>`") };
    let out_dir = match &ctx.out {
        Some(p) => PathBuf::from(p),
        None => return fail(2, "`handoff make` requires `--out <dir>`", "pass a new folder with `--out <dir>`"),
    };
    let out_parent = match out_dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(p) => Some(p.to_path_buf()),
        None => std::env::current_dir().ok(),
    };
    if let (Ok(demo_real), Some(parent)) = (demo.canonicalize(), out_parent) {
        if let Ok(parent_real) = parent.canonicalize() {
            if parent_real.starts_with(&demo_real) {
                return fail(2, "`--out` must not be inside `--demo`", "choose an output folder outside the demo folder");
            }
        }
    }
    let inputs = Inputs { demo, spec, review_html, plan, audit_report };
    match package(&inputs, &out_dir) {
        Ok(entries) => {
            let listed: Vec<serde_json::Value> = entries
                .iter()
                .map(|e| serde_json::json!({"path": e.path, "sha256": e.sha256, "size": e.size}))
                .collect();
            let msg = format!("handoff: packaged {} file(s) into {} with {MANIFEST}", entries.len(), out_dir.display());
            Outcome {
                code: 0,
                verdict: msg.clone(),
                text: format!("{msg}\n"),
                next: "verify HANDOFF-MANIFEST.json before sharing manually".into(),
                data: serde_json::json!({
                    "out": out_dir.display().to_string(),
                    "manifest": out_dir.join(MANIFEST).display().to_string(),
                    "files": listed,
                }),
                ..Default::default()
            }
        }
        Err(e) => fail(2, e, "fix the missing file, symlink, or credential finding and run `delphi handoff make` again"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(dir: &Path) -> Inputs {
        fs::create_dir_all(dir.join("app/src")).unwrap();
        fs::write(dir.join("app/index.html"), "<h1>demo</h1>\n").unwrap();
        fs::write(dir.join("app/src/main.js"), "run();\n").unwrap();
        fs::write(dir.join("feature.md"), "# Spec\n").unwrap();
        fs::write(dir.join("review.html"), "<html>review</html>\n").unwrap();
        fs::write(dir.join("plan.toml"), "[plan]\ntitle = \"x\"\n").unwrap();
        fs::write(dir.join("audit.json"), "{\"ok\":true}\n").unwrap();
        Inputs {
            demo: dir.join("app"),
            spec: dir.join("feature.md"),
            review_html: dir.join("review.html"),
            plan: Some(dir.join("plan.toml")),
            audit_report: Some(dir.join("audit.json")),
        }
    }

    #[test]
    fn packages_required_files_and_writes_a_verifiable_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let inputs = inputs(tmp.path());
        let (out, again) = (tmp.path().join("handoff"), tmp.path().join("again"));
        let entries = package(&inputs, &out).unwrap();

        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["audit-report.json", "demo/index.html", "demo/src/main.js", "plan.toml", "review/spec-review.html", "spec/feature.md"]);

        let text = fs::read_to_string(out.join(MANIFEST)).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
        let listed = manifest["files"].as_array().unwrap();
        assert_eq!(listed.len(), entries.len());
        for file in listed {
            let bytes = fs::read(out.join(file["path"].as_str().unwrap())).unwrap();
            assert_eq!(file["sha256"], sha256_hex(&bytes));
            assert_eq!(file["size"], bytes.len() as u64);
        }

        package(&inputs, &again).unwrap();
        assert_eq!(fs::read_to_string(again.join(MANIFEST)).unwrap(), text);
        assert!(package(&inputs, &out).unwrap_err().contains("already exists"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_any_step_is_refused() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let good = inputs(tmp.path());
        symlink(good.demo.join("src"), good.demo.join("also")).unwrap();
        assert!(no_links_under(&good.demo, Path::new("also/main.js")).unwrap_err().contains("symlink"));
        assert!(read_plain(&good.demo.join("also")).is_err());
        let linked = tmp.path().join("linked-app");
        symlink(&good.demo, &linked).unwrap();
        let slashed = Inputs { demo: format!("{}/", linked.display()).into(), ..good };
        assert!(package(&slashed, &tmp.path().join("handoff")).unwrap_err().contains("symlink"));
    }

    #[test]
    fn rejects_a_missing_spec_or_a_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let good = inputs(tmp.path());
        let out = tmp.path().join("handoff");

        let missing = Inputs { spec: tmp.path().join("absent.md"), ..good.clone() };
        assert!(package(&missing, &out).unwrap_err().contains("spec file"));
        assert!(!out.exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = tmp.path().join("linked.md");
            symlink(&good.spec, &link).unwrap();
            let linked = Inputs { spec: link, ..good.clone() };
            assert!(package(&linked, &out).unwrap_err().contains("symlink"));

            symlink(&good.spec, good.demo.join("inside")).unwrap();
            assert!(package(&good, &out).unwrap_err().contains("symlink"));
            assert!(!out.exists());
        }
    }
}
