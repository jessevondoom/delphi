//! Git-pinned extension pointers for org bundles (O-161). A pointer is data only: nothing here
//! clones, fetches or runs anything. Staging writes an inert pending file; activation records the
//! pinned commit and the checked manifest hash.

use crate::library::sha256_hex;
use crate::summary::with_lock;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const PENDING_FILE: &str = "ext-pending.json";
const VETTED_FILE: &str = "ext-vetted.json";
const LOCK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtKind {
    Skill,
    Carrier,
    Tool,
}

impl ExtKind {
    fn word(self) -> &'static str {
        match self {
            ExtKind::Skill => "skill",
            ExtKind::Carrier => "carrier",
            ExtKind::Tool => "tool",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtStatus {
    Active,
    Yanked,
}

impl ExtStatus {
    fn word(self) -> &'static str {
        match self {
            ExtStatus::Active => "active",
            ExtStatus::Yanked => "yanked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtPointer {
    pub id: String,
    pub kind: ExtKind,
    pub repo_url: String,
    pub commit_sha: String,
    pub manifest_sha256: String,
    pub capabilities: Vec<String>,
    pub min_delphi_version: String,
    pub status: ExtStatus,
    pub superseded_by: Option<String>,
}

impl ExtPointer {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind.word(),
            "repo_url": self.repo_url,
            "commit_sha": self.commit_sha,
            "manifest_sha256": self.manifest_sha256,
            "capabilities": self.capabilities,
            "min_delphi_version": self.min_delphi_version,
            "status": self.status.word(),
            "superseded_by": self.superseded_by,
        })
    }
}

fn is_lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The host and the path segments of a plain `https://host/org/repo` address.
fn repo_parts(repo_url: &str) -> Result<(&str, Vec<&str>), String> {
    let rest = repo_url.strip_prefix("https://").ok_or("repo_url must start with https://")?;
    // No user info, ref suffix, query, fragment or encoded characters.
    if rest.chars().any(|c| c.is_whitespace() || c.is_control() || "@?#%\\".contains(c)) {
        return Err("repo_url must be a plain address with no user, ref, query or fragment".into());
    }
    let mut segments: Vec<&str> = rest.strip_suffix('/').unwrap_or(rest).split('/').collect();
    let host = segments.remove(0);
    if host.is_empty() || segments.len() < 2 || segments.iter().any(|s| matches!(*s, "" | "." | "..")) {
        return Err("repo_url must name a host, an organisation and a repository".into());
    }
    if segments[2..].iter().any(|s| matches!(*s, "-" | "tree" | "blob" | "raw" | "commit" | "archive" | "releases")) {
        return Err("repo_url must not point at a branch, tag or file; commit_sha is the pin".into());
    }
    Ok((host, segments))
}

pub fn validate_pointer(pointer: &ExtPointer) -> Result<(), String> {
    if pointer.id.trim().is_empty() {
        return Err("the extension id is empty".into());
    }
    repo_parts(&pointer.repo_url)?;
    if !is_lower_hex(&pointer.commit_sha, 40) {
        return Err("commit_sha must be 40 lowercase hex digits".into());
    }
    if !is_lower_hex(&pointer.manifest_sha256, 64) {
        return Err("manifest_sha256 must be 64 lowercase hex digits".into());
    }
    Ok(())
}

fn project_dir(library_root: &Path, project_id: &str) -> Result<PathBuf, String> {
    let plain = !project_id.is_empty() && project_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !plain {
        return Err(format!("`{project_id}` is not a project id"));
    }
    Ok(library_root.join("projects").join(project_id))
}

fn write_json(dir: &Path, name: &str, value: &Value) -> Result<PathBuf, String> {
    let path = dir.join(name);
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&temp, text + "\n"))
        .and_then(|()| std::fs::rename(&temp, &path))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// Replaces the project's pending list. All pointers must be valid, or nothing is written.
pub fn stage_pointers(library_root: &Path, project_id: &str, pointers: &[ExtPointer]) -> Result<PathBuf, String> {
    let dir = project_dir(library_root, project_id)?;
    for (at, pointer) in pointers.iter().enumerate() {
        validate_pointer(pointer).map_err(|e| format!("extension `{}`: {e}", pointer.id))?;
        if pointers[..at].iter().any(|p| p.id == pointer.id) {
            return Err(format!("extension `{}` is listed twice", pointer.id));
        }
    }
    let pending: Vec<Value> = pointers.iter().map(ExtPointer::to_json).collect();
    write_json(&dir, PENDING_FILE, &json!({ "pending": pending }))
}

pub fn verify_manifest_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let actual = sha256_hex(bytes);
    if actual != expected_hex {
        return Err(format!("the manifest hash is {actual}, not the pinned {expected_hex}"));
    }
    Ok(())
}

/// Whether `text` holds `value` as a whole word of an address, so `.../demo` is not found in `.../demo-evil`.
fn names_exactly(text: &str, value: &str) -> bool {
    let joins = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
    text.match_indices(value).any(|(at, _)| !text[..at].ends_with(joins) && !text[at + value.len()..].starts_with(joins))
}

/// Records the vetted pin, one per id. The caller asks the operator and applies [`check_allowed_org`].
///
/// The caller must fetch `actual_manifest_bytes` from `pointer.repo_url` at `pointer.commit_sha`
/// before calling this. That fetch is what binds the bytes to the commit: nothing here can check it.
/// A committed file cannot name its own commit SHA, so the manifest is not asked to. Here the bytes
/// are checked against `pointer.manifest_sha256`, and the manifest must name `pointer.repo_url`.
pub fn activate_vetted_pointer(
    library_root: &Path,
    project_id: &str,
    pointer: &ExtPointer,
    actual_manifest_bytes: &[u8],
) -> Result<PathBuf, String> {
    let dir = project_dir(library_root, project_id)?;
    validate_pointer(pointer)?;
    if pointer.status == ExtStatus::Yanked {
        let next = pointer.superseded_by.as_ref().map(|id| format!("; superseded by `{id}`")).unwrap_or_default();
        return Err(format!("extension `{}` is yanked{next}", pointer.id));
    }
    verify_manifest_sha256(actual_manifest_bytes, &pointer.manifest_sha256)?;
    let manifest = std::str::from_utf8(actual_manifest_bytes).map_err(|_| "the manifest is not UTF-8")?;
    if !names_exactly(manifest, &pointer.repo_url) {
        return Err("the manifest does not name the pinned repo_url".into());
    }
    let path = dir.join(VETTED_FILE);
    with_lock(library_root, project_id, LOCK_TIMEOUT, || {
        // A record that cannot be read is an error, never overwritten.
        let mut vetted: Map<String, Value> = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("cannot read {}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        vetted.insert(pointer.id.clone(), pointer.to_json());
        write_json(&dir, VETTED_FILE, &Value::Object(vetted))
    })
}

/// An entry is `host/org`, or a bare `org` meaning github.com. An empty list allows nothing.
pub fn check_allowed_org(repo_url: &str, allowed_orgs: &[String]) -> Result<(), String> {
    let (host, segments) = repo_parts(repo_url)?;
    let org = segments[0];
    let allowed = allowed_orgs.iter().any(|entry| {
        let (want_host, want_org) = entry.split_once('/').unwrap_or(("github.com", entry));
        host.eq_ignore_ascii_case(want_host) && org.eq_ignore_ascii_case(want_org)
    });
    if !allowed {
        return Err(format!("{host}/{org} is not an allowed organisation"));
    }
    Ok(())
}

fn parse_pointer_value(v: &Value) -> Result<ExtPointer, String> {
    let obj = v.as_object().ok_or("each extension pointer must be a JSON object")?;
    let req_str = |k: &str| obj.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("missing string field `{k}`"));
    let kind = match req_str("kind")?.as_str() {
        "skill" => ExtKind::Skill,
        "carrier" => ExtKind::Carrier,
        "tool" => ExtKind::Tool,
        other => return Err(format!("unknown extension kind `{other}` (use skill, carrier, or tool)")),
    };
    let status = match obj.get("status") {
        None => ExtStatus::Active,
        Some(Value::String(s)) if s == "active" => ExtStatus::Active,
        Some(Value::String(s)) if s == "yanked" => ExtStatus::Yanked,
        Some(_) => return Err("field `status` must be \"active\" or \"yanked\"".into()),
    };
    let capabilities = match obj.get("capabilities") {
        None => Vec::new(),
        Some(Value::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str().ok_or("each entry in `capabilities` must be a string")?;
                out.push(s.to_string());
            }
            out
        }
        Some(_) => return Err("field `capabilities` must be a JSON array of strings".into()),
    };
    Ok(ExtPointer {
        id: req_str("id")?,
        kind,
        repo_url: req_str("repo_url")?,
        commit_sha: req_str("commit_sha")?,
        manifest_sha256: req_str("manifest_sha256")?,
        capabilities,
        min_delphi_version: obj.get("min_delphi_version").and_then(Value::as_str).unwrap_or("0.11.0").to_string(),
        status,
        superseded_by: obj.get("superseded_by").and_then(Value::as_str).map(str::to_string),
    })
}

fn read_json_or_empty(path: &Path) -> Result<Option<Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| format!("cannot parse {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Plain command `delphi ext list | stage --file <pointers.json> | verify --id <id>` (ARCH-10).
pub fn command(ctx: &crate::cli::Ctx) -> crate::cli::Outcome {
    use crate::cli::{fail, Outcome};
    let sub = ctx.args.first().map(String::as_str).unwrap_or("list");
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let project_id = if let Some(p) = &ctx.project {
        p.clone()
    } else {
        let here = ctx.repo.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        match crate::project::find(&lib.root, &here) {
            Ok(p) if !p.is_unsettled() => p.section_id().to_string(),
            Ok(_) => "unfiled".to_string(),
            Err(e) => return fail(2, e, "pass `--project <id>` or run inside a project folder"),
        }
    };
    let dir = match project_dir(&lib.root, &project_id) {
        Ok(d) => d,
        Err(e) => return fail(2, e, "pass a plain project id with `--project <id>`"),
    };
    match sub {
        "list" => {
            if ctx.args.len() > 1 {
                return fail(2, format!("unexpected argument `{}` for `ext list`", ctx.args[1]), "run `delphi ext list [--project <id>]`");
            }
            let pending = match read_json_or_empty(&dir.join(PENDING_FILE)) {
                Ok(Some(v)) => v.get("pending").and_then(Value::as_array).cloned().unwrap_or_default(),
                Ok(None) => Vec::new(),
                Err(e) => return fail(2, e, "fix or remove ext-pending.json"),
            };
            let vetted = match read_json_or_empty(&dir.join(VETTED_FILE)) {
                Ok(Some(Value::Object(m))) => m,
                Ok(Some(_)) => return fail(2, "ext-vetted.json must be a JSON object", "fix or remove ext-vetted.json"),
                Ok(None) => Map::new(),
                Err(e) => return fail(2, e, "fix or remove ext-vetted.json"),
            };
            let msg = format!(
                "ext: {} pending, {} vetted pointer(s) for {project_id}",
                pending.len(),
                vetted.len()
            );
            Outcome {
                code: 0,
                verdict: msg.clone(),
                text: format!("{msg}\n"),
                next: "run `delphi ext stage --file <pointers.json>` to stage inert pointers".into(),
                data: json!({ "project_id": project_id, "pending": pending, "vetted": vetted }),
                ..Default::default()
            }
        }
        "stage" => {
            if ctx.args.len() != 3 || ctx.args[1] != "--file" {
                return fail(2, "`ext stage` takes only `--file <pointers.json>`", "run `delphi ext stage --file <pointers.json> [--project <id>]`");
            }
            let file = ctx.args[2].clone();
            let raw = match std::fs::read_to_string(&file) {
                Ok(s) => s,
                Err(e) => return fail(2, format!("cannot read {file}: {e}"), "check the path passed to `--file`"),
            };
            let parsed: Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => return fail(2, format!("invalid JSON in {file}: {e}"), "provide a JSON array of extension pointers"),
            };
            let arr = match parsed.as_array() {
                Some(a) => a,
                None => return fail(2, format!("{file} must hold a JSON array of extension pointers"), "wrap pointer object(s) in `[...]`"),
            };
            let mut pointers = Vec::with_capacity(arr.len());
            for item in arr {
                match parse_pointer_value(item) {
                    Ok(p) => pointers.push(p),
                    Err(e) => return fail(2, e, "fix the pointer fields in `--file`"),
                }
            }
            match stage_pointers(&lib.root, &project_id, &pointers) {
                Ok(path) => {
                    let msg = format!("ext: staged {} inert pointer(s) to {}", pointers.len(), path.display());
                    Outcome {
                        code: 0,
                        verdict: msg.clone(),
                        text: format!("{msg}\n"),
                        next: "run `delphi ext list` to inspect staged pointers (nothing was cloned or executed)".into(),
                        data: json!({ "project_id": project_id, "staged": pointers.len(), "path": path.display().to_string() }),
                        ..Default::default()
                    }
                }
                Err(e) => fail(2, e, "fix the invalid pointer(s) and run `delphi ext stage` again"),
            }
        }
        "verify" => {
            if ctx.args.len() > 1 {
                return fail(2, format!("unexpected argument `{}` for `ext verify`", ctx.args[1]), "run `delphi ext verify` (activation stays blocked until pinned fetch is configured)");
            }
            fail(
                2,
                "ext verify refuses unpinned local files: pinned HTTPS manifest fetch and org allowlist configuration are required by ARCH-10",
                "run `delphi ext list` to inspect staged pointers; activation stays blocked until pinned fetch is configured",
            )
        }
        other => fail(2, format!("unknown ext subcommand `{other}`"), "use `delphi ext list`, `delphi ext stage --file <path>`, or `delphi ext verify`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &[u8] = b"name = \"demo\"\nrepo_url = \"https://github.com/acme/demo\"\ncapabilities = [\"read\"]\n";

    fn pointer() -> ExtPointer {
        ExtPointer {
            id: "demo".into(),
            kind: ExtKind::Skill,
            repo_url: "https://github.com/acme/demo".into(),
            commit_sha: "a".repeat(40),
            manifest_sha256: sha256_hex(MANIFEST),
            capabilities: vec!["read".into()],
            min_delphi_version: "0.11.0".into(),
            status: ExtStatus::Active,
            superseded_by: None,
        }
    }

    #[test]
    fn pins_are_exact_and_https() {
        assert!(validate_pointer(&pointer()).is_ok());
        for sha in ["main".to_string(), "a".repeat(39), "A".repeat(40), "g".repeat(40)] {
            assert!(validate_pointer(&ExtPointer { commit_sha: sha, ..pointer() }).is_err());
        }
        assert!(validate_pointer(&ExtPointer { manifest_sha256: "a".repeat(63), ..pointer() }).is_err());
        assert!(validate_pointer(&ExtPointer { id: " ".into(), ..pointer() }).is_err());
        for url in [
            "http://github.com/acme/demo",
            "git@github.com:acme/demo",
            "https://github.com/acme/demo@main",
            "https://github.com/acme/demo?ref=main",
            "https://github.com/acme/demo/tree/main",
            "https://github.com/acme",
        ] {
            assert!(validate_pointer(&ExtPointer { repo_url: url.into(), ..pointer() }).is_err(), "{url}");
        }
    }

    #[test]
    fn staging_is_inert() {
        let t = tempfile::tempdir().unwrap();
        let path = stage_pointers(t.path(), "p-1", &[pointer()]).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains(&"a".repeat(40)));
        let dir = path.parent().unwrap();
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1, "only the pending file, no clone or vetted record");
        assert!(stage_pointers(t.path(), "../out", &[pointer()]).is_err());
        assert!(stage_pointers(t.path(), "p-2", &[pointer(), pointer()]).is_err());
        assert!(!t.path().join("projects/p-2").exists());
    }

    #[test]
    fn mismatch_and_yanked_are_not_vetted() {
        let t = tempfile::tempdir().unwrap();
        let vetted = t.path().join("projects/p-1").join(VETTED_FILE);
        assert!(activate_vetted_pointer(t.path(), "p-1", &pointer(), b"changed").is_err());
        let yanked = ExtPointer { status: ExtStatus::Yanked, ..pointer() };
        assert!(activate_vetted_pointer(t.path(), "p-1", &yanked, MANIFEST).is_err());
        assert!(!vetted.exists());
        activate_vetted_pointer(t.path(), "p-1", &pointer(), MANIFEST).unwrap();
        let record: Value = serde_json::from_str(&std::fs::read_to_string(&vetted).unwrap()).unwrap();
        assert_eq!(record["demo"]["commit_sha"], "a".repeat(40));
    }

    #[test]
    fn manifest_must_name_the_repo() {
        let t = tempfile::tempdir().unwrap();
        let other = ExtPointer { repo_url: "https://github.com/acme/dem".into(), ..pointer() };
        assert!(activate_vetted_pointer(t.path(), "p-1", &other, MANIFEST).unwrap_err().contains("does not name"));
    }

    #[test]
    fn concurrent_activations_keep_every_entry() {
        let t = tempfile::tempdir().unwrap();
        std::thread::scope(|s| {
            for n in 0..8 {
                let root = t.path();
                s.spawn(move || activate_vetted_pointer(root, "p-1", &ExtPointer { id: format!("e{n}"), ..pointer() }, MANIFEST).unwrap());
            }
        });
        let text = std::fs::read_to_string(t.path().join("projects/p-1").join(VETTED_FILE)).unwrap();
        assert_eq!(serde_json::from_str::<Map<String, Value>>(&text).unwrap().len(), 8);
    }

    #[test]
    fn only_allowed_orgs_pass() {
        let orgs = vec!["Acme".to_string(), "git.corp.example/tools".to_string()];
        assert!(check_allowed_org("https://github.com/acme/demo", &orgs).is_ok());
        assert!(check_allowed_org("https://git.corp.example/tools/demo", &orgs).is_ok());
        for url in ["https://github.com/acme-evil/demo", "https://evil.example/acme/demo", "https://github.com.evil.example/acme/demo"] {
            assert!(check_allowed_org(url, &orgs).is_err(), "{url}");
        }
        assert!(check_allowed_org("https://github.com/acme/demo", &[]).is_err());
    }
}
