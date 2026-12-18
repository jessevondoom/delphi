//! Tests of `specs/126` §15 slice A2-S3: rule 7 and AC-A2-8. The one gate for governed writes, and the overlap check.

use super::overlap::{globs_overlap, grant_overlaps};
use super::*;
use delphi_core::pathguard::{Access, Denied, Guard, Zones};
use std::fs;

/// The architect's own governed globs are exercised only through `propose_spec`. The orchestrator's `missions/**` is the one other
/// manifest glob that reaches a governed path: it is not narrowed here (a ratified manifest changes only by the operator's
/// ratification), and the guard's deny of rule 7 makes it ineffective; this table names it, with its reason, so that no other
/// role gains an overlap unseen.
const EXCEPTIONS: [(&str, &str, &str); 3] = [
    ("architect", "specs/**", "exercised only through propose_spec and its validator"),
    ("architect", "missions/**/specs/**", "exercised only through propose_spec and its validator"),
    ("orchestrator", "missions/**", "a broad mission scope; the path guard denies the governed part (rule 7), so no write tool uses the overlap"),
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
        ("missions/**/research/**", "missions/**/specs/**", false),
        ("missions/**/roadmap.md", "missions/**/specs/**", false),
        ("**", "specs/**", true),
        ("@worktree/**", "specs/**", false),
        ("@worktree/docs/**", "specs/**", false),
        ("missions/*/specs/**", "missions/**/specs/**", true),
        ("missions/m1/*", "missions/**/specs/**", false),
        ("context/**", "specs/**", false),
        ("sp*/**", "specs/**", true),
        ("missions/**/councils/*-verdict.md", "missions/**/specs/**", false),
        ("Specs/**", "specs/**", true),
        ("missions/m1/specs/**", "missions/**/specs/**", true),
    ] {
        assert_eq!(globs_overlap(a, b), want, "{a} vs {b}");
    }
}

fn repo_manifests() -> Vec<crate::workspace::AgentManifest> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
    let mut out = Vec::new();
    for e in fs::read_dir(&dir).unwrap().flatten() {
        let f = e.path().join("AGENT.md");
        if let Ok(text) = fs::read_to_string(&f) {
            out.push(crate::workspace::AgentManifest::parse(&text).unwrap_or_else(|e| panic!("{}: {e:?}", f.display())));
        }
    }
    assert!(out.len() >= 12, "the roles' manifests were found");
    out
}

/// The roles' manifest write globs that overlap a governed glob and are not in [`EXCEPTIONS`].
fn unexcused(manifests: &[crate::workspace::AgentManifest]) -> Vec<String> {
    let mut bad = Vec::new();
    for m in manifests {
        for o in grant_overlaps(&m.write) {
            if !EXCEPTIONS.iter().any(|(role, glob, _)| *role == m.id && *glob == o.grant) {
                bad.push(format!("{}: `{}` overlaps `{}`", m.id, o.grant, o.governed));
            }
        }
    }
    bad
}

#[test]
fn ac_a2_8_no_role_s_generic_write_grant_overlaps_the_governed_globs() {
    let ms = repo_manifests();
    assert_eq!(unexcused(&ms), Vec::<String>::new());
    // The exception table is not stale: every row names a glob its role holds.
    for (role, glob, reason) in EXCEPTIONS.iter() {
        assert!(!reason.is_empty());
        let m = ms.iter().find(|m| m.id == *role).unwrap_or_else(|| panic!("no role {role}"));
        assert!(m.write.iter().any(|g| g == glob), "{role} no longer holds `{glob}`: remove the exception");
    }
}

#[test]
fn ac_a2_8_a_fixture_that_adds_an_overlapping_grant_fails_the_check() {
    for extra in ["specs/**", "missions/**/specs/**", "missions/**", "**", "missions/*/specs/amendments/*"] {
        for role in ["strategist", "builder", "scout", "investigator", "writer"] {
            let mut ms = repo_manifests();
            ms.iter_mut().find(|m| m.id == role).unwrap().write.push(extra.into());
            let bad = unexcused(&ms);
            assert!(bad.iter().any(|b| b.starts_with(&format!("{role}:"))), "{role} + {extra} must fail: {bad:?}");
        }
    }
    // A grant that is disjoint does not.
    let mut ms = repo_manifests();
    ms.iter_mut().find(|m| m.id == "strategist").unwrap().write.push("missions/**/strategy/**".into());
    assert!(unexcused(&ms).is_empty());
}
