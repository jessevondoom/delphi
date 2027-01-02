//! Opt-in CI audit report (D-130): one Markdown and JSON summary of the receipts already on this machine.
//!
//! It reads files only. A receipt records that a review was filed, not that the work passed (READ-3).

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// Receipt fields carried into the report. Free text such as `reason` stays out: it can hold local paths.
const READ_FIELDS: [&str; 5] = ["/work_sha256", "/ended", "/provider_reached", "/reader/family", "/reader/model_reported"];
const DRIFT_FIELDS: [&str; 9] = ["/kind", "/carrier", "/model", "/requested", "/actual", "/requested_effort", "/effective_effort", "/work_sha256", "/ts_unix_ms"];

/// Where the receipts are. A file or folder that does not exist holds none.
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    /// Drift rows that name another project are left out.
    pub project_id: String,
    /// `<library>/projects/<id>/reads`: `<work-hash>/*-receipt.json`.
    pub reads_dir: PathBuf,
    /// Self-review receipts, one file each.
    pub self_review_dir: PathBuf,
    /// `<library>/.local/routing-drift.jsonl`, shared by every project in the library.
    pub drift_ledger: PathBuf,
    /// The Ares fresh-read receipt a release names (W-10). Naming one that is missing or empty is an error.
    pub ares_receipt: Option<PathBuf>,
}

impl Inputs {
    pub fn under(library: &Path, project_id: &str, ares_receipt: Option<PathBuf>) -> Self {
        let section = library.join("projects").join(project_id);
        Inputs {
            project_id: project_id.to_string(),
            reads_dir: section.join("reads"),
            self_review_dir: section.join("self-reviews"),
            drift_ledger: library.join(".local").join("routing-drift.jsonl"),
            ares_receipt,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub markdown: String,
    pub json: Value,
    /// SHA-256 over the normalized entries alone, so the generated time does not change it.
    pub fingerprint: String,
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn cannot_read(path: &Path, error: std::io::Error) -> String {
    format!("cannot read {}: {error}", path.display())
}

/// The names in `dir` that are not hidden, sorted; none when it does not exist.
fn names(dir: &Path) -> Result<Vec<(OsString, std::fs::FileType)>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(cannot_read(dir, e)),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| cannot_read(dir, e))?;
        let name = entry.file_name();
        if !name.as_encoded_bytes().starts_with(b".") {
            found.push((name, entry.file_type().map_err(|e| cannot_read(&entry.path(), e))?));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// The chosen fields of one JSON record, keys in the order of `fields`' names.
fn pick(record: &Value, fields: &[&str]) -> Value {
    let mut sorted: Vec<&&str> = fields.iter().collect();
    sorted.sort();
    let mut out = Map::new();
    for pointer in sorted {
        if let Some(v) = record.pointer(pointer).filter(|v| v.is_string() || v.is_number() || v.is_boolean()) {
            out.insert(pointer[1..].replace('/', "_"), v.clone());
        }
    }
    Value::Object(out)
}

fn entry(kind: &str, source: &str, bytes: &[u8], fields: Value) -> Value {
    json!({"fields": fields, "kind": kind, "sha256": hex(bytes), "source": source})
}

fn gather(inputs: &Inputs) -> Result<Vec<Value>, String> {
    let mut entries = Vec::new();

    for (hash, kind) in names(&inputs.reads_dir)? {
        if !kind.is_dir() {
            continue;
        }
        let dir = inputs.reads_dir.join(&hash);
        for (name, kind) in names(&dir)? {
            if !kind.is_file() || !name.as_encoded_bytes().ends_with(b"-receipt.json") {
                continue;
            }
            let path = dir.join(&name);
            let bytes = std::fs::read(&path).map_err(|e| cannot_read(&path, e))?;
            // A damaged receipt is listed, never dropped.
            let fields = serde_json::from_slice::<Value>(&bytes).map_or_else(|_| json!({"unreadable": true}), |r| pick(&r, &READ_FIELDS));
            entries.push(entry("fresh-read", &format!("{}/{}", hash.to_string_lossy(), name.to_string_lossy()), &bytes, fields));
        }
    }

    for (name, kind) in names(&inputs.self_review_dir)? {
        if kind.is_file() {
            let path = inputs.self_review_dir.join(&name);
            let bytes = std::fs::read(&path).map_err(|e| cannot_read(&path, e))?;
            entries.push(entry("self-review", &name.to_string_lossy(), &bytes, json!({})));
        }
    }

    match std::fs::read(&inputs.drift_ledger) {
        Ok(bytes) => {
            for line in bytes.split(|b| *b == b'\n').map(<[u8]>::trim_ascii).filter(|l| !l.is_empty()) {
                let record = serde_json::from_slice::<Value>(line);
                let owner = record.as_ref().ok().and_then(|r| r.get("project_id")).filter(|v| !v.is_null());
                if owner.is_some_and(|v| v.as_str() != Some(inputs.project_id.as_str())) {
                    continue;
                }
                let fields = record.map_or_else(|_| json!({"unreadable": true}), |r| pick(&r, &DRIFT_FIELDS));
                entries.push(entry("routing-drift", "routing-drift.jsonl", line, fields));
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(cannot_read(&inputs.drift_ledger, e)),
    }

    if let Some(path) = &inputs.ares_receipt {
        let bytes = std::fs::read(path).map_err(|e| cannot_read(path, e))?;
        if bytes.is_empty() {
            return Err(format!("the Ares receipt is empty: {}", path.display()));
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        entries.push(entry("ares", &name, &bytes, json!({})));
    }

    entries.sort_by_cached_key(|e| (e["kind"].to_string(), e["source"].to_string(), e["sha256"].to_string()));
    Ok(entries)
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn markdown(entries: &[Value], counts: &[(&str, usize)], fingerprint: &str, generated_unix_ms: u64) -> String {
    let mut out = format!("# Audit report\n\nGenerated (Unix ms): {generated_unix_ms}\nFingerprint (SHA-256 of entries): `{fingerprint}`\nReceipts: {}\n\n", entries.len());
    out.push_str("A receipt records that a review or routing event was filed. It does not say that the work passed, and approves nothing.\n\n");
    for (kind, n) in counts {
        out.push_str(&format!("- {kind}: {n}\n"));
    }
    if entries.is_empty() {
        out.push_str("\nNo receipts found.\n");
        return out;
    }
    out.push_str("\n| Kind | Source | Details | SHA-256 |\n|---|---|---|---|\n");
    for e in entries {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
        let details = e["fields"].as_object().into_iter().flatten().map(|(k, v)| format!("{k}={}", text(v))).collect::<Vec<_>>().join("; ");
        out.push_str(&format!("| {} | {} | {} | `{}` |\n", cell(&text(&e["kind"])), cell(&text(&e["source"])), cell(&details), text(&e["sha256"])));
    }
    out
}

/// Build the report. `generated_unix_ms` is the caller's clock, and is no part of the fingerprint.
pub fn build(inputs: &Inputs, generated_unix_ms: u64) -> Result<Report, String> {
    let entries = gather(inputs)?;
    let normalized = serde_json::to_vec(&entries).map_err(|e| format!("cannot serialize the entries: {e}"))?;
    let fingerprint = hex(&normalized);
    let counts = ["fresh-read", "self-review", "routing-drift", "ares"].map(|kind| (kind, entries.iter().filter(|e| e["kind"] == kind).count()));
    let markdown = markdown(&entries, &counts, &fingerprint, generated_unix_ms);
    let by_kind: Map<String, Value> = counts.iter().map(|(kind, n)| ((*kind).to_string(), json!(n))).collect();
    let json = json!({
        "counts": by_kind,
        "entries": entries,
        "fingerprint_sha256": fingerprint,
        "generated_unix_ms": generated_unix_ms,
        "receipts": entries.len(),
    });
    Ok(Report { markdown, json, fingerprint })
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

/// Plain command `delphi audit-report [--project <id>] [--out <path>] [--ares-receipt <path>]` (ARCH-9).
pub fn command(ctx: &crate::cli::Ctx) -> crate::cli::Outcome {
    use crate::cli::{fail, Outcome};
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let project_id = if let Some(p) = &ctx.project {
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return fail(2, format!("`{p}` is not a plain project id"), "pass a plain project id with `--project <id>`");
        }
        p.clone()
    } else {
        let here = ctx.repo.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        match crate::project::find(&lib.root, &here) {
            Ok(p) if !p.is_unsettled() => p.section_id().to_string(),
            Ok(_) => "unfiled".to_string(),
            Err(e) => return fail(2, e, "pass `--project <id>` or run inside a project folder"),
        }
    };
    let ares_receipt = match flag_value(&ctx.args, "--ares-receipt") {
        Ok(v) => v.map(PathBuf::from),
        Err(e) => return fail(2, e, "pass `--ares-receipt <path>`"),
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let inputs = Inputs::under(&lib.root, &project_id, ares_receipt);
    let report = match build(&inputs, now_ms) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "check the receipt paths and permissions"),
    };
    if let Some(out_path) = &ctx.out {
        let out = Path::new(out_path);
        let is_json = ctx.json || out.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let body = if is_json {
            match serde_json::to_string_pretty(&report.json) {
                Ok(s) => format!("{s}\n"),
                Err(e) => return fail(2, format!("cannot serialize audit report JSON: {e}"), "check the report entries"),
            }
        } else {
            report.markdown.clone()
        };
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return fail(2, format!("cannot create {}: {e}", parent.display()), "choose a writable `--out` path");
            }
        }
        if let Err(e) = std::fs::write(out, body) {
            return fail(2, format!("cannot write {}: {e}", out.display()), "choose a writable `--out` path");
        }
        let msg = format!("audit-report: wrote {} ({} receipt(s), sha256 {})", out.display(), report.json["receipts"], &report.fingerprint[..12]);
        let next = if is_json {
            "pass this file to `delphi handoff make --audit-report <path>` when packaging a handoff".into()
        } else {
            "pass `--out <file.json>` to write JSON consumable by `delphi handoff make --audit-report <file.json>`".into()
        };
        return Outcome {
            code: 0,
            verdict: msg.clone(),
            text: format!("{msg}\n"),
            next,
            data: report.json,
            ..Default::default()
        };
    }
    let count = report.json["receipts"].clone();
    Outcome {
        code: 0,
        text: report.markdown,
        verdict: format!("{count} receipt(s) summarized for {project_id}"),
        next: "pass `--out <file.json>` to write JSON for `delphi handoff make --audit-report <file.json>`".into(),
        data: report.json,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn empty_dir_reports_zero_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let report = build(&Inputs::under(dir.path(), "p", None), 1).unwrap();
        assert_eq!(report.json["receipts"], 0);
        assert_eq!(report.json["entries"], json!([]));
        assert!(report.markdown.contains("No receipts found."));
        assert_eq!(report.fingerprint, hex(b"[]"));
    }

    #[test]
    fn another_projects_drift_rows_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = dir.path().join(".local/routing-drift.jsonl");
        write(ledger.clone(), "{\"kind\":\"mine\",\"project_id\":\"p\"}\n");
        let run = || build(&Inputs::under(dir.path(), "p", None), 1).unwrap();
        let alone = run().fingerprint;
        write(ledger, "{\"kind\":\"mine\",\"project_id\":\"p\"}\n{\"kind\":\"theirs\",\"project_id\":\"q\"}\n");
        assert_eq!(run().fingerprint, alone);
        assert!(!run().markdown.contains("theirs"));
    }

    #[test]
    fn populated_dir_aggregates_with_a_stable_hash() {
        let files = [
            ("projects/p/reads/aaa/1-receipt.json", r#"{"work_sha256":"aaa","ended":"completed","reason":"/private/path","reader":{"family":"google"}}"#),
            ("projects/p/reads/bbb/2-receipt.json", "not json"),
            ("projects/p/self-reviews/one.md", "looked again"),
            (".local/routing-drift.jsonl", "{\"kind\":\"effort_capped\"}\n{\"kind\":\"model_mismatch\"}\n"),
            ("ares.md", "ready"),
        ];
        let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        files.iter().for_each(|(p, t)| write(first.path().join(p), t));
        files.iter().rev().for_each(|(p, t)| write(second.path().join(p), t));
        let run = |root: &Path, at| build(&Inputs::under(root, "p", Some(root.join("ares.md"))), at).unwrap();

        let a = run(first.path(), 1);
        let b = run(second.path(), 2);
        assert_eq!(a.json["counts"], json!({"fresh-read": 2, "self-review": 1, "routing-drift": 2, "ares": 1}));
        assert_eq!(a.json["entries"], b.json["entries"]);
        assert_eq!(a.fingerprint, b.fingerprint);
        assert!(a.markdown.contains("unreadable=true"));
        assert!(!a.markdown.contains("/private/path"));

        write(second.path().join("projects/p/self-reviews/one.md"), "changed");
        assert_ne!(run(second.path(), 2).fingerprint, a.fingerprint);
    }
}
