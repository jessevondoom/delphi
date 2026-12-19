//! Tests of `specs/126` §15 slice A2-S3: rule 7 and AC-A2-8. The one gate for governed writes, and the overlap check.

use super::overlap::{confirmed, globs_overlap, grant_overlaps, overlap_witness};
use super::*;
use delphi_core::pathguard::{Access, Denied, Guard, Zones};
use std::fs;

/// Every manifest `write` glob that overlaps a governed glob, reviewed. The overlap is exact (a path both match, see `overlap.rs`), and
/// it is wide: the manifests name a mission folder as `missions/**/research/**`, and `**` can also stand for `m/specs`, so each of
/// these reaches a governed path at some depth (`missions/m/specs/research/x`, or a mission called `specs`). That is not a hole: the
/// guard denies the governed path whatever the grant says, and [`every_accepted_overlap_is_denied_by_the_guard`] proves it for the
/// witness of each row. A new overlap, in a manifest or in a fixture, is in no row and fails the check until it is reviewed. The
/// architect's two governed globs are exercised only through `propose_spec` and its validator. Narrowing the mission grants to
/// `missions/*/<folder>/**` would empty the second half of this table; that is a manifest change the operator ratifies.
const ACCEPTED: [(&str, &str); 19] = [
    ("architect", "specs/**"),
    ("architect", "missions/**/specs/**"),
    ("architect", "missions/**/research/**"),
    ("orchestrator", "missions/**"),
    ("administrator", "missions/**/roadmap.md"),
    ("administrator", "missions/**/councils/**"),
    ("advocate", "missions/**/ux-audit.md"),
    ("advocate", "missions/**/personas.md"),
    ("assistant", "missions/**/briefings.md"),
    ("assistant", "missions/**/digest.md"),
    ("investigator", "missions/**/research/**"),
    ("messenger", "missions/**/comms/**"),
    ("red-team", "missions/**/councils/**"),
    ("red-team", "missions/**/threat-models/**"),
    ("scout", "missions/**/research/**"),
    ("strategist", "missions/**/roadmap.md"),
    ("strategist", "missions/**/councils/**"),
    ("strategist", "missions/**/strategy/**"),
    ("writer", "missions/**/reports/**"),
];

fn guard_in(ws: &std::path::Path, role: &str, write: &[&str]) -> Guard {
    Guard {
        zones: Zones { local: ws.join("local"), team: ws.join("team"), base: ws.join("base"), ratified: ws.join("local/ratified"), worktree: None, projects: vec![], bundles: vec![], payload: None },
        role: role.into(),
        read_globs: vec!["*".into()],
        write_globs: write.iter().map(|s| s.to_string()).collect(),
        protected: Default::default(),
    }
}

fn is_governed_denied(r: Result<(), Denied>) -> bool {
    matches!(r, Err(Denied::Governed(_)))
}

#[test]
fn ac_a2_8_the_guard_denies_a_governed_path_to_every_write_tool_whatever_the_role_s_globs() {
    let t = tempfile::tempdir().unwrap();
    let g = guard_in(t.path(), "architect", &["**"]);
    for p in ["specs/999-x.md", "specs/sub/dir/x.md", "Specs/X.md", "missions/m1/specs/plan.md", "missions/m1/specs/amendments/126-a3.md", "missions/m1/sub/specs/x.md", "./specs/x.md"] {
        assert!(is_governed_denied(g.check_policy(p, Access::Write)), "{p}: policy");
        assert!(matches!(g.write_atomic(p, b"x"), Err(Denied::Governed(_))), "{p}: write_atomic");
        assert!(matches!(g.check(p, Access::Write), Err(Denied::Governed(_))), "{p}: check");
    }
    for p in ["missions/m1/research/a.md", "missions/m1/notes.md", "context/domains/a.md", "missions/m1/specs.md", "scratch/specs/a.md"] {
        assert!(g.check_policy(p, Access::Write).is_ok(), "{p} is not governed");
    }
    // Reading is unaffected.
    fs::create_dir_all(t.path().join("team/specs")).unwrap();
    fs::write(t.path().join("team/specs/001-a.md"), "---\nstatus: approved\n---\n").unwrap();
    assert!(g.read_file("specs/001-a.md", 1000).is_ok());
}

#[test]
fn ac_a2_8_a_span_cannot_rewrite_an_approved_spec_in_place() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("team/specs")).unwrap();
    let approved = "---\nstatus: approved\napproved_by: operator\n---\n# 001\n";
    fs::write(t.path().join("team/specs/001-a.md"), approved).unwrap();
    let g = guard_in(t.path(), "architect", &["specs/**", "missions/**/specs/**"]);
    assert!(matches!(g.write_atomic("specs/001-a.md", b"---\nstatus: approved\n---\nrewritten\n"), Err(Denied::Governed(_))));
    assert_eq!(fs::read_to_string(t.path().join("team/specs/001-a.md")).unwrap(), approved, "the bytes are unchanged");
    let msg = crate::tools::denied(Denied::Governed("why".into()));
    assert!(msg.content.contains("denied") && msg.content.contains("why"));
}

#[test]
fn ac_a2_8_the_validator_s_own_writer_still_writes_a_governed_path() {
    let tmp = tempfile::tempdir().unwrap();
    let ws = crate::workspace::make_test_workspace(&tmp.path().join("home"));
    let project = tmp.path().join("project");
    fs::create_dir_all(project.join("specs")).unwrap();
    let store = Store::new(&ws.dir);
    let policy = PolicySnapshot::take(&ws).unwrap();
    let b = Binding { project: "p".into(), project_root: project, mission: "m1".into(), capability: "cap-1".into(), invocation: "inv-1".into() };
    let draft = "---\nid: spec-999\ntitle: x\nstatus: draft\n---\n\nbody\n";
    let w = propose(&store, &policy, &b, "specs/999-x.md", draft, &Kind::NewSpec, None).unwrap();
    assert_eq!(w.tier, "external_untrusted");
    let g = guard_in(b.project_root.as_path(), "architect", &["specs/**"]);
    assert!(is_governed_denied(g.check_policy("specs/999-x.md", Access::Write)), "the same path is denied through the guard");
}

#[test]
fn glob_overlap_is_computed_across_segments_and_wildcards() {
    for (a, b, want) in [
        ("specs/**", "specs/**", true),
        ("missions/**", "missions/**/specs/**", true),
        ("missions/**/research/**", "missions/**/specs/**", true), // missions/m/specs/research/x
        ("missions/*/research/**", "missions/**/specs/**", true),  // a mission called `specs`
        ("missions/*/research/**", "missions/*/specs/**", false),
        ("missions/**/roadmap.md", "missions/**/specs/**", true),
        ("missions/m1/*.md", "missions/**/specs/**", false),
        ("missions/m1/*", "missions/**/specs/**", true),
        ("**", "specs/**", true),
        ("*", "specs/**", true),
        ("@worktree/**", "specs/**", false),
        ("@worktree/specs/**", "specs/**", false),
        ("context/**", "specs/**", false),
        ("sp*/**", "specs/**", true),
        ("spec?/**", "specs/**", true),
        ("specx/**", "specs/**", false),
        ("*/specs/**", "specs/**", true),
        ("**/specs.md", "specs/**", true),
        ("Specs/**", "specs/**", true),
        ("missions/m1/specs/**", "missions/**/specs/**", true),
        ("a/**/b", "a/b/**", true),
        ("a/*/b", "a/b/**", true),
        ("a/*/b", "a/**/c", false),
        ("*a*", "*b*", true),
        ("a*", "*b", true),
        ("?a", "b?", true),  // `ba`
        ("?a", "b?c", false),
    ] {
        assert_eq!(globs_overlap(a, b), want, "{a} vs {b}");
    }
}

/// The search agrees with the runtime matcher on every path it can name: it finds an overlap whenever some path of a few segments
/// matches both globs (so it misses none at an unsampled depth), and the path it returns matches both.
#[test]
fn the_overlap_search_agrees_with_the_runtime_matcher_on_every_small_path() {
    use delphi_core::pathguard::glob_match;
    let atoms = ["specs", "missions", "m", "x", "research", "a.md"];
    let mut paths = vec![];
    for n in 1..=4usize {
        let mut level: Vec<Vec<&str>> = vec![vec![]];
        for _ in 0..n {
            level = level.into_iter().flat_map(|p| atoms.iter().map(move |a| p.iter().copied().chain([*a]).collect())).collect();
        }
        paths.extend(level.into_iter().map(|p| p.join("/")));
    }
    let globs = ["specs/**", "missions/**/specs/**", "**", "*", "*/*", "missions/*/research/**", "missions/**/research/**", "missions/**", "**/a.md", "*/specs/*", "m*/x/**", "sp?cs/**", "**/x/**", "missions/m/*", "**/specs/**/a.md", "x/**/x", "*s*/**"];
    for a in globs {
        for b in globs {
            let brute = paths.iter().any(|p| glob_match(a, p) && glob_match(b, p));
            let found = overlap_witness(a, b);
            if brute {
                assert!(found.is_some(), "{a} vs {b}: a small path matches both and the search found none");
            }
            if let Some(w) = found {
                assert!(confirmed(a, b, &w), "{a} vs {b}: the witness {w:?} is not accepted by the runtime matcher for both");
            }
        }
    }
}

/// The same agreement beyond ASCII: a `?` is one byte in the runtime matcher, so it cannot stand for a multibyte character, and a
/// literal multibyte character is its bytes. Every witness the search returns is checked against the runtime matcher, and every
/// overlap a small non-ASCII path shows is found.
#[test]
fn the_overlap_search_agrees_with_the_runtime_matcher_beyond_ascii() {
    use delphi_core::pathguard::glob_match;
    let atoms = ["é", "x", "日本", "specs", "a.md"];
    let mut paths = vec![];
    for n in 1..=3usize {
        let mut level: Vec<Vec<&str>> = vec![vec![]];
        for _ in 0..n {
            level = level.into_iter().flat_map(|p| atoms.iter().map(move |a| p.iter().copied().chain([*a]).collect())).collect();
        }
        paths.extend(level.into_iter().map(|p| p.join("/")));
    }
    let globs = ["é/**", "*/x", "?/x", "??/x", "???/x", "日*/**", "**/é", "*é*/**", "?é", "é?", "specs/**", "**/日本/**", "*", "??", "??/**", "日本/*"];
    for a in globs {
        for b in globs {
            let brute = paths.iter().any(|p| glob_match(a, p) && glob_match(b, p));
            let found = overlap_witness(a, b);
            if brute {
                assert!(found.is_some(), "{a} vs {b}: a small path matches both and the search found none");
            }
            if let Some(w) = found {
                assert!(confirmed(a, b, &w), "{a} vs {b}: the witness {w:?} is not accepted by the runtime matcher for both");
            }
        }
    }
    // `?` is one byte: it matches no part of a two-byte character alone, so the witness for `?/x` is one ASCII byte.
    assert!(!glob_match("?/x", "é/x") && glob_match("??/x", "é/x"));
    assert_eq!(overlap_witness("?/x", "*/x").as_deref(), Some(&b"x/x"[..]));
}

fn repo_manifests() -> Vec<crate::workspace::AgentManifest> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
    let mut out = Vec::new();
    for e in fs::read_dir(&dir).unwrap_or_else(|e| panic!("the agents folder is unreadable: {e}")) {
        let path = e.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        // An unreadable or unparsable manifest fails the check: it is never skipped.
        let f = path.join("AGENT.md");
        let text = fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: unreadable: {e}", f.display()));
        out.push(crate::workspace::AgentManifest::parse(&text).unwrap_or_else(|e| panic!("{}: {e:?}", f.display())));
    }
    assert!(out.len() >= 12, "the roles' manifests were found");
    out
}

/// Every overlap of the manifests' write globs, as `role: grant overlaps governed (witness)`, that is in no row of [`ACCEPTED`].
fn unreviewed(manifests: &[crate::workspace::AgentManifest]) -> Vec<String> {
    let mut bad = Vec::new();
    for m in manifests {
        for o in grant_overlaps(&m.write) {
            if !ACCEPTED.iter().any(|(role, glob)| *role == m.id && *glob == o.grant) {
                bad.push(format!("{}: `{}` overlaps `{}` (at `{}`)", m.id, o.grant, o.governed, String::from_utf8_lossy(&o.witness)));
            }
        }
    }
    bad
}

#[test]
fn ac_a2_8_no_role_s_generic_write_grant_overlaps_the_governed_globs_unreviewed() {
    let ms = repo_manifests();
    assert_eq!(unreviewed(&ms), Vec::<String>::new());
    // The table is exact: every row is a grant its role holds that overlaps a governed glob.
    for (role, glob) in ACCEPTED.iter() {
        let m = ms.iter().find(|m| m.id == *role).unwrap_or_else(|| panic!("no role {role}"));
        assert!(m.write.iter().any(|g| g == glob), "{role} no longer holds `{glob}`: remove the row");
        assert!(!grant_overlaps(&[glob.to_string()]).is_empty(), "`{glob}` no longer overlaps a governed glob: remove the row");
    }
}

/// The reason a reviewed overlap is harmless is checked, not assumed: for the witness of every overlap, a guard holding exactly the
/// role's write grants refuses the write as governed, to every write tool.
#[test]
fn every_accepted_overlap_is_denied_by_the_guard() {
    let t = tempfile::tempdir().unwrap();
    let mut n = 0;
    for m in repo_manifests() {
        let globs: Vec<&str> = m.write.iter().map(String::as_str).collect();
        let g = guard_in(t.path(), &m.id, &globs);
        for o in grant_overlaps(&m.write) {
            n += 1;
            assert!(o.confirmed, "{}: `{}`: the witness {:?} is not accepted by the runtime matcher", m.id, o.grant, o.witness);
            let w = std::str::from_utf8(&o.witness).unwrap();
            assert!(is_governed_denied(g.check_policy(w, Access::Write)), "{}: `{}` at `{w}` is not denied as governed", m.id, o.grant);
            assert!(matches!(g.write_atomic(w, b"x"), Err(Denied::Governed(_))), "{}: write_atomic at `{w}`", m.id);
        }
    }
    assert!(n == ACCEPTED.len(), "the overlaps were found ({n})");
}

#[test]
fn ac_a2_8_a_fixture_that_adds_an_overlapping_grant_fails_the_check() {
    for extra in ["specs/**", "missions/**/specs/**", "missions/**", "**", "missions/*/specs/amendments/*", "missions/*/*/specs/x.md", "*", "sp*/**", "missions/**/briefings-new.md"] {
        for role in ["strategist", "builder", "scout", "investigator", "writer", "validator"] {
            let mut ms = repo_manifests();
            ms.iter_mut().find(|m| m.id == role).unwrap().write.push(extra.into());
            let bad = unreviewed(&ms);
            let again = ACCEPTED.iter().any(|(r, g)| *r == role && *g == extra);
            assert!(again || bad.iter().any(|b| b.starts_with(&format!("{role}:"))), "{role} + {extra} must fail: {bad:?}");
        }
    }
    // A grant that is disjoint does not, and one that is no glob at all does.
    let mut ms = repo_manifests();
    ms.iter_mut().find(|m| m.id == "strategist").unwrap().write.push("docs/**".into());
    assert!(unreviewed(&ms).is_empty());
    for odd in ["", "missions//specs", "a\0b"] {
        let mut ms = repo_manifests();
        ms.iter_mut().find(|m| m.id == "builder").unwrap().write.push(odd.into());
        assert!(unreviewed(&ms).iter().any(|b| b.starts_with("builder:")), "`{odd}` is rejected");
    }
}
