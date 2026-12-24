//! What changed between two versions of a bundle, for the update notice (`specs/024` §4.3): the top entry of
//! `CHANGELOG.md` and a per-section count from the two file manifests. Pure functions over text.

use std::collections::BTreeMap;

/// The sections the notice counts, in the order it prints them; every other file is "metadata" (`bundle.toml`, README, ...).
pub const SECTIONS: [&str; 6] = ["knowledge", "skills", "agents", "behavior", "evals", "vectors"];
const MAX_NOTICE_LINES: usize = 20;

/// The newest entry of a changelog: the first `## ` heading and what follows it up to the next one, at most 20 lines.
/// A changelog with no `## ` heading gives its first non-title lines instead, so a plain list still shows.
pub fn changelog_top(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.starts_with("## ")).unwrap_or_else(|| lines.iter().position(|l| !l.starts_with("# ") && !l.trim().is_empty()).unwrap_or(lines.len()));
    let mut top: Vec<String> = lines[start.min(lines.len())..]
        .iter()
        .enumerate()
        .take_while(|(i, l)| *i == 0 || !l.starts_with("## "))
        .map(|(_, l)| l.trim_end().to_string())
        .take(MAX_NOTICE_LINES)
        .collect();
    while top.last().is_some_and(|l| l.is_empty()) {
        top.pop();
    }
    top
}

/// Whether the version at `dir` is at least the smallest honest bump over the previous tree `prev` (`validate --against`,
/// `specs/023` §9), and the sentence that says so. `None` when either tree has no readable manifest. The update notice
/// reports this; it does not refuse the update, because the bundle's own `validate` is where a publisher is held to it.
pub fn version_bump(dir: &std::path::Path, prev: &std::path::Path, host: &dyn crate::Host) -> Option<(bool, String)> {
    let mut scratch = crate::Report::default();
    let tree = crate::tree::scan(dir, &mut scratch);
    let m = crate::manifest::check(&tree, &crate::Options::default(), &mut scratch)?;
    let mut r = crate::Report::default();
    crate::manifest::check_against(&tree, Some(&m), prev, host, &mut r);
    r.fails.first().map(|f| (false, f.msg.clone())).or_else(|| r.notes.first().map(|n| (true, n.msg.clone())))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

impl Counts {
    pub fn is_empty(&self) -> bool {
        self.added + self.changed + self.removed == 0
    }
}

fn hashes(files_json: &[u8]) -> BTreeMap<String, String> {
    let v: serde_json::Value = serde_json::from_slice(files_json).unwrap_or_default();
    v["files"].as_object().into_iter().flatten().filter_map(|(p, e)| Some((p.clone(), e["blake3"].as_str()?.to_string()))).collect()
}

/// A `files.json`, read once and strictly: `{"files": {"<path>": {"blake3": "blake3:<hex>", ...}, ...}}`. Valid JSON of any
/// other shape, or an entry without a usable hash, is an error.
fn index(files_json: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let v: serde_json::Value = serde_json::from_slice(files_json).map_err(|e| format!("files.json cannot be read: {}", e))?;
    let files = v.get("files").and_then(|f| f.as_object()).ok_or("files.json has no `files` table")?;
    let mut out = BTreeMap::new();
    for (p, f) in files {
        match f.as_object().and_then(|o| o.get("blake3")).and_then(|h| h.as_str()) {
            Some(h) if h.strip_prefix("blake3:").is_some_and(|x| !x.is_empty()) => {
                out.insert(p.clone(), h.to_string());
            }
            _ => return Err(format!("files.json has no usable hash for {}", p)),
        }
    }
    Ok(out)
}

fn section(path: &str) -> &'static str {
    let top = path.split('/').next().unwrap_or("");
    SECTIONS.iter().copied().find(|s| *s == top).unwrap_or("metadata")
}

/// Files added, changed and removed per section between two `files.json` texts. Sections with no change are left out.
pub fn section_changes(old_files_json: &[u8], new_files_json: &[u8]) -> BTreeMap<&'static str, Counts> {
    let (old, new) = (hashes(old_files_json), hashes(new_files_json));
    let mut out: BTreeMap<&'static str, Counts> = BTreeMap::new();
    for (p, h) in &new {
        let c = out.entry(section(p)).or_default();
        match old.get(p) {
            None => c.added += 1,
            Some(o) if o != h => c.changed += 1,
            Some(_) => {}
        }
    }
    for p in old.keys().filter(|p| !new.contains_key(*p)) {
        out.entry(section(p)).or_default().removed += 1;
    }
    out.retain(|_, c| !c.is_empty());
    out
}

/// `knowledge: 2 added, 1 changed`, `skills: 1 removed`: one line per changed section, in the notice's order.
pub fn render_sections(changes: &BTreeMap<&'static str, Counts>) -> Vec<String> {
    SECTIONS
        .iter()
        .chain(std::iter::once(&"metadata"))
        .filter_map(|s| {
            let c = changes.get(s)?;
            let parts: Vec<String> = [("added", c.added), ("changed", c.changed), ("removed", c.removed)].iter().filter(|(_, n)| *n > 0).map(|(w, n)| format!("{} {}", n, w)).collect();
            Some(format!("{}: {}", s, parts.join(", ")))
        })
        .collect()
}

/// What an update changes in the `[extends]` tables (`specs/041` §8): one line per extended role that changes, naming every
/// skill and team member added or removed and whether the guidance was added, removed or changed. Empty when no `[extends]`
/// table changes. The `files.json` texts tell a guidance file whose bytes changed under the same name.
/// Either manifest that cannot be read is an error: a failed comparison is never "nothing changed".
pub fn extends_changes(old_toml: &str, new_toml: &str, old_files_json: &[u8], new_files_json: &[u8]) -> Result<Vec<String>, String> {
    let old = crate::extends::parse(old_toml).map_err(|e| format!("the added version's {}", e))?;
    let new = crate::extends::parse(new_toml).map_err(|e| format!("the new version's {}", e))?;
    let old_h = index(old_files_json).map_err(|e| format!("the added version's {}", e))?;
    let new_h = index(new_files_json).map_err(|e| format!("the new version's {}", e))?;
    // Every guidance path a side names must have a usable hash in that side's index, or the comparison cannot say whether
    // the guidance changed: an error, never "unchanged".
    for (side, ext, h) in [("added version's", &old, &old_h), ("new version's", &new, &new_h)] {
        for (role, x) in ext {
            if let Some(g) = &x.guidance {
                if !h.contains_key(g) {
                    return Err(format!("the {} files.json has no hash for {} ([extends.{}] guidance)", side, g, role));
                }
            }
        }
    }
    let roles: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let mut out = Vec::new();
    for role in roles {
        let empty = crate::Extension::default();
        let (a, b) = (old.get(role).unwrap_or(&empty), new.get(role).unwrap_or(&empty));
        let mut parts: Vec<String> = Vec::new();
        match (old.contains_key(role), new.contains_key(role)) {
            (false, true) => parts.push("new extension".into()),
            (true, false) => parts.push("extension removed".into()),
            _ => {}
        }
        let diff = |x: &[String], y: &[String]| -> Vec<String> { y.iter().filter(|n| !x.contains(n)).cloned().collect() };
        for (what, x, y) in [("skills", &a.skills, &b.skills), ("team", &a.team, &b.team)] {
            let (added, removed) = (diff(x, y), diff(y, x));
            if !added.is_empty() {
                parts.push(format!("{} added: {}", what, added.join(", ")));
            }
            if !removed.is_empty() {
                parts.push(format!("{} removed: {}", what, removed.join(", ")));
            }
        }
        match (&a.guidance, &b.guidance) {
            (None, Some(g)) => parts.push(format!("guidance added: {}", g)),
            (Some(g), None) => parts.push(format!("guidance removed: {}", g)),
            (Some(x), Some(y)) if x != y || old_h.get(x) != new_h.get(y) => parts.push(format!("guidance changed: {}", y)),
            _ => {}
        }
        if a.domain != b.domain {
            parts.push(format!("domain: {} -> {}", a.domain.as_deref().unwrap_or("general"), b.domain.as_deref().unwrap_or("general")));
        }
        if !parts.is_empty() {
            out.push(format!("{}: {}", role, parts.join("; ")));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // specs/041 AC-13 (the pure half): an [extends] change lists each role's skills, team and guidance; no change lists nothing.
    #[test]
    fn ac_13_extends_changes_list_skills_team_and_guidance_per_role() {
        let old = "[extends.builder]\nskills = [\"cpp\", \"cmake\"]\nguidance = \"behavior/roles/builder.md\"\nteam = [\"triage\"]\n";
        let new = "[extends.builder]\nskills = [\"cpp\", \"bazel\"]\nguidance = \"behavior/roles/builder.md\"\nteam = [\"triage\", \"sanitizer\"]\n\n[extends.architect]\nskills = [\"adr\"]\n";
        let f1 = fj(&[("behavior/roles/builder.md", "1")]);
        let f2 = fj(&[("behavior/roles/builder.md", "2")]);
        assert_eq!(
            extends_changes(old, new, &f1, &f2).unwrap(),
            vec!["architect: new extension; skills added: adr", "builder: skills added: bazel; skills removed: cmake; team added: sanitizer; guidance changed: behavior/roles/builder.md"]
        );
        assert!(extends_changes(old, old, &f1, &f1).unwrap().is_empty(), "an update that changes no [extends] table shows no list");
        assert_eq!(extends_changes(old, "", &f1, &f1).unwrap(), vec!["builder: extension removed; skills removed: cpp, cmake; team removed: triage; guidance removed: behavior/roles/builder.md"]);
        // the same guidance bytes under the same name are no change
        assert_eq!(extends_changes(old, &old.replace("cmake", "make"), &f1, &f1).unwrap(), vec!["builder: skills added: make; skills removed: cmake"]);
    }

    // Coordinator item 4: a comparison that cannot read either side fails; it never reads as "no change".
    #[test]
    fn a_comparison_that_cannot_read_a_side_is_an_error_not_no_change() {
        let ok = "[extends.builder]\nskills = [\"cpp\"]\n";
        let f = fj(&[]);
        assert!(extends_changes("not = [toml", ok, &f, &f).unwrap_err().contains("added version"));
        assert!(extends_changes(ok, "[extends]\nbuilder = 3\n", &f, &f).unwrap_err().contains("new version"));
        assert!(extends_changes(ok, ok, b"garbage", &f).is_err());
        assert!(extends_changes(ok, ok, &f, &f).unwrap().is_empty());
    }

    // Coordinator round 3 item 3: the index is read with a typed reader; valid JSON of the wrong shape, an entry without a
    // usable hash, and a guidance path the index does not list are errors, never "guidance unchanged".
    #[test]
    fn a_files_json_of_the_wrong_shape_or_missing_the_guidance_is_an_error() {
        let g = "[extends.builder]\nguidance = \"behavior/roles/builder.md\"\n";
        let good = fj(&[("behavior/roles/builder.md", "1")]);
        assert!(extends_changes(g, g, &good, &good).unwrap().is_empty());
        for wrong in [&b"[]"[..], b"{\"files\": []}", b"{\"files\": {\"behavior/roles/builder.md\": \"blake3:1\"}}", b"{}", b"{\"files\": {\"behavior/roles/builder.md\": {\"blake3\": 7}}}"] {
            assert!(extends_changes(g, g, wrong, &good).unwrap_err().contains("added version"), "{}", String::from_utf8_lossy(wrong));
            assert!(extends_changes(g, g, &good, wrong).unwrap_err().contains("new version"), "{}", String::from_utf8_lossy(wrong));
        }
        let unusable = fj(&[("behavior/roles/builder.md", "")]);
        assert!(extends_changes(g, g, &good, &unusable).unwrap_err().contains("no usable hash"));
        // the guidance is named but its entry is missing from one side's index
        let missing = fj(&[("bundle.toml", "1")]);
        let e = extends_changes(g, g, &good, &missing).unwrap_err();
        assert!(e.contains("no hash for behavior/roles/builder.md"), "{e}");
        assert!(extends_changes(g, g, &missing, &good).unwrap_err().contains("added version"));
    }

    fn fj(files: &[(&str, &str)]) -> Vec<u8> {
        let body: Vec<String> = files.iter().map(|(p, h)| format!("\"{p}\": {{\"blake3\": \"blake3:{h}\", \"bytes\": 1}}")).collect();
        format!("{{\"bundle\": 1, \"files\": {{{}}}}}", body.join(",")).into_bytes()
    }

    #[test]
    fn the_top_changelog_entry_is_the_first_section_only() {
        let t = "# Changelog\n\n## 1.5.0\n- Added a runbook.\n- Fixed a link.\n\n## 1.4.0\n- Older.\n";
        assert_eq!(changelog_top(t), vec!["## 1.5.0", "- Added a runbook.", "- Fixed a link."]);
        assert_eq!(changelog_top("# Changelog\n\n- first\n- second\n"), vec!["- first", "- second"]);
        assert!(changelog_top("").is_empty() && changelog_top("# Changelog\n").is_empty());
        let long = format!("## 2.0.0\n{}", "- x\n".repeat(50));
        assert_eq!(changelog_top(&long).len(), MAX_NOTICE_LINES);
    }

    #[test]
    fn sections_count_what_was_added_changed_and_removed() {
        let old = fj(&[("knowledge/a.md", "1"), ("knowledge/b.md", "2"), ("skills/s/SKILL.md", "3"), ("bundle.toml", "4")]);
        let new = fj(&[("knowledge/a.md", "1"), ("knowledge/b.md", "9"), ("knowledge/c.md", "5"), ("agents/x.md", "6"), ("bundle.toml", "7")]);
        let c = section_changes(&old, &new);
        assert_eq!(c["knowledge"], Counts { added: 1, changed: 1, removed: 0 });
        assert_eq!(c["skills"], Counts { added: 0, changed: 0, removed: 1 });
        assert_eq!(c["agents"], Counts { added: 1, changed: 0, removed: 0 });
        assert_eq!(c["metadata"], Counts { added: 0, changed: 1, removed: 0 });
        assert!(!c.contains_key("behavior"));
        assert_eq!(render_sections(&c), vec!["knowledge: 1 added, 1 changed", "skills: 1 removed", "agents: 1 added", "metadata: 1 changed"]);
        assert!(section_changes(&old, &old).is_empty());
        assert!(section_changes(b"not json", b"{}").is_empty());
    }
}
