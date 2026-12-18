//! The overlap check of `specs/126` §15 rule 7 (AC-A2-8): no role's generic write grant may overlap the governed globs, because a
//! general write tool must not be able to write a governed path. The architect's own `specs/**`, `missions/**/specs/**` is
//! exercised only through `propose_spec` and the validator.

use delphi_core::pathguard::GOVERNED_GLOBS;

/// A role's manifest `write` glob that overlaps a governed glob, and which one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    pub grant: String,
    pub governed: String,
}

/// Example paths that each governed glob matches, at its own shape: `**` read as zero, one and two segments. A grant overlaps a
/// governed glob when it matches one of them. Glob intersection alone is too wide: `missions/**/research/**` and
/// `missions/**/specs/**` both match `missions/m/research/specs/x.md`, though the first is a grant for research notes. That path is
/// governed all the same, and the path guard denies it (rule 7), so only a grant that reaches a governed folder as such is an overlap.
fn witnesses(governed: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for seg in governed.split('/') {
        let plain = seg.replace(['*', '?'], "x");
        let options: Vec<&str> = if seg == "**" { vec!["", "x", "x/y"] } else { vec![plain.as_str()] };
        let mut next = Vec::new();
        for base in &out {
            for o in &options {
                next.push(match (base.is_empty(), o.is_empty()) {
                    (_, true) => base.clone(),
                    (true, false) => o.to_string(),
                    (false, false) => format!("{base}/{o}"),
                });
            }
        }
        out = next;
    }
    // `**` at the end matches a file name too.
    out.into_iter().filter(|p| !p.is_empty()).map(|p| if governed.ends_with("**") && !p.contains('.') { format!("{p}/f.md") } else { p }).collect()
}

/// Whether `grant` (a manifest `write` glob) can match a path of the governed glob `governed`.
pub fn globs_overlap(grant: &str, governed: &str) -> bool {
    let grant = grant.to_lowercase();
    let governed = governed.to_lowercase();
    // Both ways: the grant covers a governed example (`missions/**`), or a grant's own example is governed (`missions/m1/specs/**`).
    witnesses(&governed).iter().any(|w| delphi_core::pathguard::glob_match(&grant, w)) || witnesses(&grant).iter().any(|w| delphi_core::pathguard::glob_match(&governed, w))
}

/// Every one of `write_globs` that overlaps a governed glob. A `@worktree` or other zone glob names a repository checkout, not the
/// logical `specs/` of the workspace, and never matches.
pub fn grant_overlaps(write_globs: &[String]) -> Vec<Overlap> {
    let mut out = Vec::new();
    for g in write_globs {
        for gov in GOVERNED_GLOBS {
            if globs_overlap(g, gov) {
                out.push(Overlap { grant: g.clone(), governed: gov.to_string() });
            }
        }
    }
    out
}
