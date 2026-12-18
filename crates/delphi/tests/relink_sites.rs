//! `specs/058` A11 slice S2, read from the source: `relink_commit` is the only writer of a record's root and only the two CLI forms
//! reach it (AC-9); no daemon method, relay route, MCP tool or seat tool names relink (AC-9); and the long form, `relink_commit`'s
//! re-read, register and clone read a marker only through the one reader (AC-20).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The lines of one file that are neither comments nor test code. A `#[cfg(test)] mod` runs to the end of the file; any other
/// `#[cfg(test)]` item ends at the closing line at its own indent, or at its own line when it ends with `;` (as `spawn_sites.rs`).
fn code_lines(src: &str) -> Vec<String> {
    let lines: Vec<&str> = src.split('\n').collect();
    let (mut out, mut i) = (Vec::new(), 0usize);
    while i < lines.len() {
        let line = lines[i];
        let s = line.trim_start();
        if s.starts_with("#![cfg(test)]") {
            return Vec::new();
        }
        if s.starts_with("#[cfg(test)]") {
            let indent = &line[..line.len() - s.len()];
            i += 1;
            while i < lines.len() && lines[i].trim_start().starts_with("#[") {
                i += 1;
            }
            if i >= lines.len() {
                break;
            }
            let first = lines[i].trim_end();
            let head = first.trim_start();
            if (head.starts_with("mod ") || head.starts_with("pub mod ") || head.starts_with("pub(crate) mod ")) && !first.ends_with(';') {
                return out;
            }
            if first.ends_with(';') {
                i += 1;
                continue;
            }
            i += 1;
            let close = format!("{indent}}}");
            while i < lines.len() && lines[i].trim_end() != close {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !s.starts_with("//") {
            out.push(line.to_string());
        }
        i += 1;
    }
    out
}

/// Every non-test source file under `crates/` and the desktop app, by path relative to the repository.
fn sources() -> BTreeMap<String, Vec<String>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<String>>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !(matches!(name.as_str(), "target" | "tests" | "node_modules" | "fixtures") || name.starts_with('.')) {
                    walk(&p, root, out);
                }
            } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), code_lines(&std::fs::read_to_string(&p).unwrap_or_default()));
            }
        }
    }
    let root = root();
    let mut out = BTreeMap::new();
    for dir in ["crates", "app/src-tauri"] {
        walk(&root.join(dir), &root, &mut out);
    }
    out
}

fn hits(src: &BTreeMap<String, Vec<String>>, needle: &str) -> Vec<String> {
    src.iter().flat_map(|(f, lines)| lines.iter().filter(|l| l.contains(needle)).map(move |l| format!("{f}: {}", l.trim()))).collect()
}

/// specs/058 A11 AC-9 (R2): `relink_commit` is called only from the relink module's one dispatcher, and that module is entered only
/// by the two CLI forms (`delphi relink` from `main.rs`, `delphi project relink` from `project.rs`). The registry is written only by
/// `home.rs` and the relink module.
#[test]
fn ac_9_relink_commit_has_the_two_cli_forms_as_its_only_callers() {
    let src = sources();
    let calls: Vec<String> = hits(&src, "relink_commit(").into_iter().filter(|h| !h.contains("pub fn relink_commit(")).collect();
    assert!(calls.iter().all(|h| h.starts_with("crates/delphi/src/relink.rs: ")), "{calls:#?}");
    assert_eq!(calls.len(), 2, "relink_to's two calls (a new relink and a pending journal): {calls:#?}");
    let entries: Vec<String> = hits(&src, "relink::").into_iter().filter(|h| !h.starts_with("crates/delphi/src/relink.rs")).collect();
    assert_eq!(
        entries,
        vec!["crates/delphi/src/main.rs: Some(\"relink\") => relink::cli(&args),".to_string(), "crates/delphi/src/project.rs: (Some(id), Some(path)) => return crate::relink::long_cli(args, id, Path::new(path.as_str())),".to_string()],
        "only the two CLI forms enter the relink module"
    );
    let writers: Vec<String> = hits(&src, "write_registry(").into_iter().filter(|h| !(h.starts_with("crates/delphi/src/home.rs") || h.starts_with("crates/delphi/src/relink.rs"))).collect();
    assert!(writers.is_empty(), "{writers:#?}");
    assert!(hits(&src, "fn relink_project").is_empty(), "the old unguarded relink is gone");
}

/// specs/058 A11 AC-9 (R2): no daemon method, relay route, app method, MCP tool or seat tool names relink, in the lists and in the
/// engine's and core's source.
#[test]
fn ac_9_no_method_route_or_tool_names_relink() {
    use delphi_core::{app_keys, server};
    let lists: Vec<&str> = [
        &server::NARRATOR_METHODS[..],
        &server::RELAY_METHODS[..],
        &server::HOST_METHODS[..],
        &server::APP_ADMIN_METHODS[..],
        &server::APP_UPDATE_ADMIN_METHODS[..],
        &app_keys::ANSWER_METHODS[..],
        &app_keys::CONTROL_METHODS[..],
        &app_keys::JOB_METHODS[..],
        &app_keys::REQUEST_METHODS[..],
        &app_keys::UPDATE_METHODS[..],
        &delphi_engine::encyclopedia::METHODS[..],
        &delphi_engine::service::app_requests::METHODS[..],
        &delphi_engine::mcp_host::HELD_ALLOWED[..],
    ]
    .concat();
    assert!(lists.len() > 60 && !lists.iter().any(|m| m.to_lowercase().contains("relink")), "{lists:?}");
    let tools = delphi_engine::mcp_host::tools();
    let names: Vec<String> = tools.as_array().or_else(|| tools.get("tools").and_then(|t| t.as_array())).unwrap().iter().filter_map(|t| t["name"].as_str().map(String::from)).collect();
    assert!(names.len() > 20 && !names.iter().any(|n| n.contains("relink")), "{names:?}");
    // Nothing in the engine, the core, the sandbox or the app quotes a relink method or calls into the CLI's relink.
    let src = sources();
    let quoted = regex::Regex::new(r#""[A-Za-z_./-]*relink[A-Za-z_./-]*""#).unwrap();
    let found: Vec<String> = src
        .iter()
        .filter(|(f, _)| !f.starts_with("crates/delphi/"))
        // The one exception is the relink journal's file name (`registry_lock::RELINK_JOURNAL`, `specs/138b` §20.5): the app's one writer
        // refuses while it exists. It names a file, not a method, and the CLI's relink reads the same constant.
        .flat_map(|(f, lines)| {
            lines
                .iter()
                .filter(|l| (quoted.is_match(l) && !l.trim_start().starts_with("pub const RELINK_JOURNAL: &str = \"local/relink.journal.json\";")) || l.contains("relink_commit"))
                .map(move |l| format!("{f}: {}", l.trim()))
        })
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

/// specs/058 A11 AC-20 (R5): no code but `project_marker` opens or parses a `.delphi-project` file; the long form, `relink_commit`'s
/// re-read, register and clone call the one reader.
#[test]
fn ac_20_every_marker_read_goes_through_the_one_reader() {
    let src = sources();
    // A direct read naming the marker, or, in a file that names the marker at all, a read of a variable called `marker`.
    let named = regex::Regex::new(r#"(fs::read|read_to_string|File::open|OpenOptions)[^;]*(delphi-project|project_marker::NAME)"#).unwrap();
    let via_var = regex::Regex::new(r#"(fs::read|read_to_string|File::open)\(&?marker\b"#).unwrap();
    let (named, via_var) = (&named, &via_var);
    let found: Vec<String> = src
        .iter()
        .filter(|(f, _)| !f.ends_with("delphi-core/src/project_marker.rs"))
        .flat_map(|(f, lines)| {
            let names_marker = lines.iter().any(|l| l.contains(".delphi-project") || l.contains("project_marker::NAME"));
            lines.iter().filter(move |l| named.is_match(l) || (names_marker && via_var.is_match(l))).map(move |l| format!("{f}: {}", l.trim()))
        })
        .collect();
    assert!(found.is_empty(), "a marker read outside the one reader: {found:#?}");
    let joined = |f: &str| src[f].join("\n");
    let relink = joined("crates/delphi/src/relink.rs");
    assert!(relink.matches("project_marker::read(").count() >= 4, "the short form, the long form, the commit's re-read and the old-root judgement");
    let home = joined("crates/delphi/src/home.rs");
    assert!(home.contains("marker_id(&root)") && home.contains("read_for_replacing(root)"), "register and clone");
    let project = joined("crates/delphi/src/project.rs");
    assert!(project.contains("home::clone_marker_id(&root)") && !project.contains("serde_json::from_slice"), "the clone command no longer parses the marker itself");
}
