//! Xenia team updates projection, anti-surveillance filtering, hold-back exclusions,
//! and local overview read cursors (`SHARE-14`, `SHARE-15`, `SHARE-16`, `REV-8`, `D-120`).

use crate::project::atomic_write;
use crate::summary::{self, Board};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const UPDATES_DIR: &str = "updates";
pub const HOLDBACK_FILE: &str = ".local/share-holdback.toml";
pub const SEEN_FILE: &str = ".local/overview-seen.toml";
pub const UNCHECKED_NOTE_LABEL: &str = "[unchecked team note]";

/// True when a path inside a team repository is under `updates/**/docs/` or is `pointers.md`
/// and must unconditionally be treated as data-only `[unchecked team note]` (`SHARE-15`, `GUARD-10`).
pub fn is_unchecked_team_note(rel: &str) -> bool {
    let mut parts = rel.split('/');
    if parts.next() != Some(UPDATES_DIR) {
        return false;
    }
    let Some(_operator) = parts.next() else { return false };
    let Some(_project) = parts.next() else { return false };
    match parts.next() {
        Some("docs") => true,
        Some("pointers.md") => parts.next().is_none(),
        _ => false,
    }
}

/// Render a projected, anti-surveillance `status.md` (`SHARE-15`, `D-120`).
/// Excludes `prompt_epoch`, local `host`, and intra-session `normal` digest entries.
pub fn render_projected_status(b: &Board) -> String {
    let escape = |s: &str| s.replace('\\', "\\\\").replace('|', "\\|");
    let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut out = String::from("---\n");
    out.push_str(&format!("project: {}\n", b.project));
    if let Some(ws) = &b.workstream {
        out.push_str(&format!("workstream: {}\n", quote(ws)));
    }
    if !b.headline.is_empty() {
        out.push_str(&format!("headline: {}\n", quote(&b.headline)));
    }
    out.push_str("---\n\n## Work in progress\n| Work | Size | Status update |\n| :-- | :-- | :-- |\n");
    for r in &b.wip {
        out.push_str(&format!("| {} | {} | {} |\n", escape(&r.work), r.size, escape(&r.status)));
    }
    out.push_str("\n## Planned ahead\n| Work | Size | Status update |\n| :-- | :-- | :-- |\n");
    for r in &b.planned {
        out.push_str(&format!("| {} | {} | {} |\n", escape(&r.work), r.size, escape(&r.status)));
    }
    let major: Vec<_> = b.digest.iter().filter(|d| d.major).collect();
    if !major.is_empty() {
        out.push_str("\n## Highlights\n");
        for d in major {
            out.push_str(&format!("- [{}] {}\n", d.kind, d.text));
        }
    }
    out
}

/// True when a summary note should be excluded from team projections by default (`SHARE-15`, `D-120`).
pub fn is_excluded_summary(text: &str) -> bool {
    let normalized = text.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else { return false };
    let Some((fm, _)) = rest.split_once("\n---\n") else { return false };
    fm.lines().any(|line| {
        line.split_once(':').is_some_and(|(k, v)| k.trim() == "kind" && v.trim().trim_matches('"') == "session-end")
    })
}

/// Validate and read an allowlisted `share_docs` file from `project_root` (`SHARE-14`, `SHARE-16`).
/// Checks `validate_share_doc_path`, rejects symlinks via `symlink_metadata`, and checks `realpath` stays inside `project_root`.
pub fn read_allowlisted_doc(project_root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    crate::project::validate_share_doc_path(rel)?;
    let canon_root = fs::canonicalize(project_root).map_err(|e| format!("cannot resolve project root: {e}"))?;
    let mut cur = canon_root.clone();
    for part in rel.split('/') {
        cur.push(part);
        let meta = fs::symlink_metadata(&cur).map_err(|e| format!("cannot inspect share_docs entry `{rel}`: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!("share_docs entry `{rel}` is or crosses a symbolic link"));
        }
    }
    let canon_file = fs::canonicalize(&cur).map_err(|e| format!("cannot resolve share_docs entry `{rel}`: {e}"))?;
    if !canon_file.starts_with(&canon_root) {
        return Err(format!("share_docs entry `{rel}` escapes the project root"));
    }
    if !canon_file.is_file() {
        return Err(format!("share_docs entry `{rel}` is not a regular file"));
    }
    fs::read(&canon_file).map_err(|e| format!("cannot read share_docs entry `{rel}`: {e}"))
}

/// Local-only file-level hold-back exclusions (`SHARE-16`, `D-120`): `.local/share-holdback.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holdback {
    /// Excluded `docs/` paths, `summaries/<id>.md` paths, or `"pointers.md"` per project id.
    pub by_project: BTreeMap<String, BTreeSet<String>>,
}

impl Holdback {
    pub fn load(library: &Path) -> Result<Self, String> {
        let path = library.join(HOLDBACK_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{HOLDBACK_FILE}: {}", e.message()))?;
        let mut out = BTreeMap::new();
        for (pid, val) in table {
            let arr = val.as_array().ok_or_else(|| format!("{HOLDBACK_FILE}: `{pid}` must be a list of relative paths"))?;
            let mut set = BTreeSet::new();
            for item in arr {
                let s = item.as_str().ok_or_else(|| format!("{HOLDBACK_FILE}: `{pid}` entries must be strings"))?;
                set.insert(s.to_string());
            }
            if !set.is_empty() {
                out.insert(pid, set);
            }
        }
        Ok(Self { by_project: out })
    }

    pub fn is_held(&self, project_id: &str, rel: &str) -> bool {
        self.by_project.get(project_id).is_some_and(|s| s.contains(rel))
    }

    pub fn held_count(&self, project_id: &str) -> usize {
        self.by_project.get(project_id).map_or(0, BTreeSet::len)
    }
}

/// Local-only projection output for one opted-in project (`SHARE-15`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Projection {
    pub files: BTreeMap<String, Vec<u8>>,
    pub held_back: usize,
    pub doc_names: Vec<String>,
}

/// Build the projected `updates/<operator-slug>/<project-id>/` file map for one project (`SHARE-15`, `SHARE-16`).
pub fn project_files(
    library: &Path,
    project_id: &str,
    project_root: &Path,
    operator_slug: &str,
    share_docs: &[String],
    holdback: &Holdback,
) -> Result<Projection, String> {
    if !delphi_xenia::is_slug(operator_slug, 32) {
        return Err(format!("operator slug `{operator_slug}` must be a lowercase slug of at most 32 characters"));
    }
    if !crate::project::valid_id(project_id) {
        return Err(format!("project id `{project_id}` is invalid"));
    }
    let prefix = format!("{UPDATES_DIR}/{operator_slug}/{project_id}");
    let mut proj = Projection::default();

    // 1. status.md (sanitized board; no prompt_epoch, host, or normal digest entries)
    let board = summary::read(library, project_id)?;
    if !holdback.is_held(project_id, "status.md") {
        proj.files.insert(format!("{prefix}/status.md"), render_projected_status(&board).into_bytes());
    } else {
        proj.held_back += 1;
    }

    // 2. summaries/*.md (excluding kind: session-end by default; reject symlinks)
    let summaries_dir = library.join("projects").join(project_id).join(summary::SUMMARIES_DIR);
    if fs::symlink_metadata(&summaries_dir).is_ok_and(|m| m.is_dir()) {
        let mut entries: Vec<PathBuf> = fs::read_dir(&summaries_dir)
            .map_err(|e| format!("cannot read {}: {e}", summaries_dir.display()))?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        entries.sort();
        for p in entries {
            let meta = fs::symlink_metadata(&p).map_err(|e| format!("cannot inspect {}: {e}", p.display()))?;
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!("refusing symlink or non-regular summary file {}", p.display()));
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let rel = format!("summaries/{name}");
            if holdback.is_held(project_id, &rel) {
                proj.held_back += 1;
                continue;
            }
            let text = fs::read_to_string(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
            if is_excluded_summary(&text) {
                continue;
            }
            proj.files.insert(format!("{prefix}/{rel}"), text.into_bytes());
        }
    }

    // 3. pointers.md (if present in project section; reject symlinks)
    let pointers_src = library.join("projects").join(project_id).join("pointers.md");
    if let Ok(meta) = fs::symlink_metadata(&pointers_src) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!("refusing symlink or non-regular pointers.md at {}", pointers_src.display()));
        }
        if holdback.is_held(project_id, "pointers.md") {
            proj.held_back += 1;
        } else {
            let bytes = fs::read(&pointers_src).map_err(|e| format!("cannot read {}: {e}", pointers_src.display()))?;
            proj.files.insert(format!("{prefix}/pointers.md"), bytes);
        }
    }

    // 4. allowlisted share_docs -> docs/<rel>
    for rel in share_docs {
        if holdback.is_held(project_id, rel) || holdback.is_held(project_id, &format!("docs/{rel}")) {
            proj.held_back += 1;
            continue;
        }
        let bytes = read_allowlisted_doc(project_root, rel)?;
        let dest = format!("{prefix}/docs/{rel}");
        proj.doc_names.push(rel.clone());
        proj.files.insert(dest, bytes);
    }

    Ok(proj)
}

/// One team's read cursor entry in `.local/overview-seen.toml` (`REV-8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenEntry {
    pub seen_head: String,
    pub seen_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverviewSeen {
    pub teams: BTreeMap<String, SeenEntry>,
}

impl OverviewSeen {
    pub fn load(library: &Path) -> Result<Self, String> {
        let path = library.join(SEEN_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{SEEN_FILE}: {}", e.message()))?;
        let mut teams = BTreeMap::new();
        for (tid, val) in table {
            let t = val.as_table().ok_or_else(|| format!("{SEEN_FILE}: `[{tid}]` must be a table"))?;
            let seen_head = t.get("seen_head").and_then(toml::Value::as_str).unwrap_or("").to_string();
            let seen_at = t.get("seen_at").and_then(toml::Value::as_str).unwrap_or("").to_string();
            teams.insert(tid, SeenEntry { seen_head, seen_at });
        }
        Ok(Self { teams })
    }

    pub fn save(&self, library: &Path) -> Result<(), String> {
        let path = library.join(SEEN_FILE);
        let mut out = String::new();
        for (tid, entry) in &self.teams {
            if !delphi_xenia::is_slug(tid, 32) {
                return Err(format!("{SEEN_FILE}: invalid team id `{tid}`"));
            }
            out.push_str(&format!(
                "[{tid}]\nseen_head = \"{}\"\nseen_at = \"{}\"\n\n",
                entry.seen_head.replace('\\', "\\\\").replace('"', "\\\""),
                entry.seen_at.replace('\\', "\\\\").replace('"', "\\\""),
            ));
        }
        atomic_write(&path, out.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn is_new(&self, team_id: &str, current_head: Option<&str>) -> bool {
        let Some(head) = current_head else { return false };
        self.teams.get(team_id).is_none_or(|e| e.seen_head != head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::summary::{DigestEntry, SliceRow};

    #[test]
    fn share_15_projected_status_strips_telemetry() {
        let b = Board {
            project: "delphi-abc123".into(),
            prompt_epoch: 42,
            updated: "2026-12-30T15:00:00Z".into(),
            headline: "Shipping team updates".into(),
            headline_from: Some("local".into()),
            workstream: Some("xenia-updates".into()),
            wip: vec![SliceRow { work: "Multi-team pins".into(), size: "S".into(), host: "laptop-1".into(), status: "in progress".into() }],
            planned: vec![SliceRow { work: "Overview page".into(), size: "M".into(), host: "laptop-2".into(), status: "queued".into() }],
            digest: vec![
                DigestEntry { epoch: 42, major: false, kind: "note".into(), text: "private scratch".into() },
                DigestEntry { epoch: 41, major: true, kind: "landed".into(), text: "Pins schema landed".into() },
            ],
        };
        let rendered = render_projected_status(&b);
        assert!(!rendered.contains("prompt_epoch"));
        assert!(!rendered.contains("laptop-1"));
        assert!(!rendered.contains("private scratch"));
        assert!(rendered.contains("workstream: \"xenia-updates\""));
        assert!(rendered.contains("Pins schema landed"));
    }

    #[test]
    fn share_15_excludes_session_end_and_marks_unchecked_paths() {
        assert!(is_excluded_summary("---\nkind: session-end\nhost: mac\n---\nbye\n"));
        assert!(!is_excluded_summary("---\nkind: landed\nhost: mac\n---\ndone\n"));
        assert!(is_unchecked_team_note("updates/alice/delphi-123/docs/arch.md"));
        assert!(is_unchecked_team_note("updates/alice/delphi-123/pointers.md"));
        assert!(!is_unchecked_team_note("updates/alice/delphi-123/status.md"));
        assert!(!is_unchecked_team_note("roles/writer.md"));
    }

    #[test]
    fn share_16_rejects_symlinks_and_traversal_in_share_docs() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tmp.path().join("secret.md");
        fs::write(&outside, "nope").unwrap();
        let proj = tmp.path().join("proj");
        fs::create_dir_all(proj.join("docs")).unwrap();
        fs::write(proj.join("docs/ok.md"), "# OK\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, proj.join("docs/link.md")).unwrap();

        assert_eq!(read_allowlisted_doc(&proj, "docs/ok.md").unwrap(), b"# OK\n");
        assert!(read_allowlisted_doc(&proj, "../secret.md").is_err());
        #[cfg(unix)]
        assert!(read_allowlisted_doc(&proj, "docs/link.md").is_err());
    }

    #[test]
    fn rev_8_overview_seen_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join(".local")).unwrap();
        let mut seen = OverviewSeen::default();
        assert!(seen.is_new("alpha", Some("abc123")));
        seen.teams.insert("alpha".into(), SeenEntry { seen_head: "abc123".into(), seen_at: "2026-12-30T15:00:00Z".into() });
        seen.save(tmp.path()).unwrap();
        let reloaded = OverviewSeen::load(tmp.path()).unwrap();
        assert!(!reloaded.is_new("alpha", Some("abc123")));
        assert!(reloaded.is_new("alpha", Some("def456")));
    }
}
