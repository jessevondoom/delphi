//! Tests of `specs/126` §15 slice A2-S3 and amendment A3 (§16): rule 7, AC-A2-8 and AC-A3-1. The one gate for governed writes, and the
//! reviewed overlap table with its drift test. The dispatcher tests are AC-A3-2 (`artifacts.rs`) and AC-A3-3 (`tools.rs`).

use super::overlap::{confirmed, globs_overlap, grant_overlaps, overlap_witness};
use super::*;
use delphi_core::pathguard::{Access, Denied, Guard, Zones};
use std::fs;

/// The reviewed overlap table of `specs/126` §16 (amendment A3, rule 7, AC-A3-1): every generic write grant that overlaps a governed
/// glob, keyed by `(role, grant source, grant glob, governed glob)`, with the reason it is harmless. The rows must equal the
/// intersections computed from the manifests and from the cardless grants ([`computed`]): a missing, stale, duplicate or reasonless row
/// fails [`problems`]. A row grants nothing: authorization never consults it, and the guard denies every governed path whatever the
/// grants say (§16 (d), proven for every row by [`every_row_s_witness_is_denied_by_the_guard`] and, through the dispatcher, by
/// `ac_a3_2_…` in `artifacts.rs`). Adding a row is a reviewed change in a pull request. Grant sources: `manifest` (a manifest `write`
/// glob) and `cardless` (a parity row `write:*` of spec 058 §24.16 item 6, read as the globs of [`cardless_globs`]). A worker file
/// carries no glob: its write tools are checked by the drift test of rule 12, and a role's write globs reach it only from the manifest.
const REVIEWED: [(&str, &str, &str, &str, &str); 33] = [
    ("architect", "manifest", "specs/**", "specs/**", "the architect's own governed glob: exercised only through propose_spec and the validator (§16 (d))"),
    ("architect", "manifest", "missions/**/specs/**", "missions/**/specs/**", "the architect's own governed glob: exercised only through propose_spec and the validator (§16 (d))"),
    ("architect", "manifest", "missions/**/research/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("orchestrator", "manifest", "missions/**", "missions/**/specs/**", "the mission root reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("administrator", "manifest", "missions/**/roadmap.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("administrator", "manifest", "missions/**/councils/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("advocate", "manifest", "missions/**/ux-audit.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("advocate", "manifest", "missions/**/personas.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("assistant", "manifest", "missions/**/briefings.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("assistant", "manifest", "missions/**/digest.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("investigator", "manifest", "missions/**/research/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("messenger", "manifest", "missions/**/comms/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("red-team", "manifest", "missions/**/councils/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("red-team", "manifest", "missions/**/threat-models/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("scout", "manifest", "missions/**/research/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("strategist", "manifest", "missions/**/roadmap.md", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("strategist", "manifest", "missions/**/councils/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("strategist", "manifest", "missions/**/strategy/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("writer", "manifest", "missions/**/reports/**", "missions/**/specs/**", "`**` can stand for `m/specs` or a mission called `specs`, so the grant reaches a governed path; the guard denies the governed path whatever the grant (§16 (d))"),
    ("administrator", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("advocate", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("architect", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("assistant", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("builder", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("investigator", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("messenger", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("orchestrator", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("red-team", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("scout", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("strategist", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("writer", "cardless", "missions/**", "missions/**/specs/**", "`write:note` (any role) reaches `missions/**`, which reaches `missions/<m>/specs/**`; the guard denies the governed part whatever the grant (§16 (d))"),
    ("architect", "cardless", "specs/**", "specs/**", "`write:governed` is the architect's own governed glob: exercised only through propose_spec and the validator (§16 (d))"),
    ("architect", "cardless", "missions/**/specs/**", "missions/**/specs/**", "`write:governed` is the architect's own governed glob: exercised only through propose_spec and the validator (§16 (d))"),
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

/// The globs a cardless `write:*` parity row stands for. An unmapped `write:` row fails [`computed`]: a new cardless write grant must
/// say which globs it reaches before the drift test passes.
fn cardless_globs(grant: &str) -> Option<&'static [&'static str]> {
    match grant {
        "write:note" => Some(&["missions/**", "context/**"]),
        "write:worktree" => Some(&["@worktree/**"]),
        "write:governed" => Some(&["specs/**", "missions/**/specs/**"]),
        _ => None,
    }
}

type Key = (String, &'static str, String, String);

/// Every `(role, source, grant, governed)` intersection of the manifests' write globs and of the cardless write grants, with a witness
/// path (bytes) that both patterns match. A role with no manifest write glob holds no write capability, so no cardless grant reaches
/// for it. An unmapped cardless row or an unreadable grant is a problem, not a skip.
fn computed(ms: &[crate::workspace::AgentManifest], bad: &mut Vec<String>) -> Vec<(Key, Vec<u8>)> {
    let mut out = Vec::new();
    for m in ms {
        for o in grant_overlaps(&m.write) {
            if !o.confirmed {
                bad.push(format!("invalid: {} `{}` vs `{}`: the witness {:?} is not accepted by the runtime matcher for both patterns", m.id, o.grant, o.governed, o.witness));
            }
            out.push(((m.id.clone(), "manifest", o.grant, o.governed.to_string()), o.witness));
        }
        if m.write.is_empty() {
            continue;
        }
        for row in crate::parity::rows().iter().filter(|r| r.grant.starts_with("write:")) {
            let applies = match row.roles {
                crate::parity::Roles::Any => true,
                crate::parity::Roles::Only(rs) => rs.contains(&m.id.as_str()),
            };
            if !applies {
                continue;
            }
            let Some(globs) = cardless_globs(row.grant) else {
                bad.push(format!("invalid: the cardless grant `{}` is not mapped to globs", row.grant));
                continue;
            };
            let globs: Vec<String> = globs.iter().map(|g| g.to_string()).collect();
            for o in grant_overlaps(&globs) {
                if !o.confirmed {
                    bad.push(format!("invalid: {} cardless `{}` vs `{}`: the witness {:?} is not accepted for both patterns", m.id, o.grant, o.governed, o.witness));
                }
                out.push(((m.id.clone(), "cardless", o.grant, o.governed.to_string()), o.witness));
            }
        }
    }
    out
}

/// What fails the drift gate: a computed intersection with no row (missing), a row with no computed intersection (stale), a row listed
/// twice, a row with no reason, or a witness that the runtime matcher does not accept for both patterns.
fn problems(reviewed: &[(&str, &str, &str, &str, &str)], ms: &[crate::workspace::AgentManifest]) -> Vec<String> {
    let mut bad = Vec::new();
    let comp = computed(ms, &mut bad);
    let mut seen = std::collections::HashSet::new();
    for (role, source, grant, gov, why) in reviewed {
        if !seen.insert((*role, *source, *grant, *gov)) {
            bad.push(format!("duplicate: {role} {source} `{grant}` vs `{gov}`"));
        }
        if why.trim().len() < 20 {
            bad.push(format!("reasonless: {role} {source} `{grant}` vs `{gov}`"));
        }
        if !comp.iter().any(|((r, s, g, v), _)| r == role && s == source && g == grant && v == gov) {
            bad.push(format!("stale: {role} {source} `{grant}` vs `{gov}` is no intersection"));
        }
    }
    for ((r, s, g, v), w) in &comp {
        if !reviewed.iter().any(|(rr, ss, gg, vv, _)| rr == r && ss == s && gg == g && vv == v) {
            bad.push(format!("missing: {r} {s} `{g}` overlaps `{v}` (at `{}`)", String::from_utf8_lossy(w)));
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

#[test]
fn ac_a3_1_the_reviewed_rows_equal_the_computed_intersections() {
    let ms = repo_manifests();
    assert_eq!(problems(&REVIEWED, &ms), Vec::<String>::new());
    let mut bad = vec![];
    let mut comp: Vec<Key> = computed(&ms, &mut bad).into_iter().map(|c| c.0).collect();
    comp.sort();
    comp.dedup();
    assert_eq!((comp.len(), REVIEWED.len(), bad.len()), (33, 33, 0), "one row for each computed intersection");
    // Both sources are in play: cardless grants are included, and a role with no write grant has no row.
    assert!(comp.iter().any(|k| k.1 == "cardless") && comp.iter().any(|k| k.1 == "manifest"));
    assert!(!comp.iter().any(|k| k.0 == "validator"));
}

#[test]
fn ac_a3_1_a_fixture_that_adds_an_unlisted_overlap_fails_the_drift_test() {
    for extra in ["specs/**", "missions/**/specs/**", "missions/**", "**", "missions/*/specs/amendments/*", "missions/*/*/specs/x.md", "*", "sp*/**", "missions/**/briefings-new.md"] {
        for role in ["strategist", "builder", "scout", "investigator", "writer", "validator"] {
            let mut ms = repo_manifests();
            ms.iter_mut().find(|m| m.id == role).unwrap().write.push(extra.into());
            let already = REVIEWED.iter().any(|(r, s, g, _, _)| *r == role && *s == "manifest" && *g == extra);
            let bad = problems(&REVIEWED, &ms);
            assert!(already || bad.iter().any(|b| b.starts_with("missing:") && b.contains(&format!(": {role} "))), "{role} + {extra} must fail: {bad:?}");
        }
    }
    // A disjoint grant does not, and a grant that is no glob at all does.
    let mut ms = repo_manifests();
    ms.iter_mut().find(|m| m.id == "strategist").unwrap().write.push("docs/**".into());
    assert!(problems(&REVIEWED, &ms).is_empty());
    for odd in ["", "missions//specs", "a\0b"] {
        let mut ms = repo_manifests();
        ms.iter_mut().find(|m| m.id == "builder").unwrap().write.push(odd.into());
        assert!(problems(&REVIEWED, &ms).iter().any(|b| b.contains(": builder ")), "`{odd}` is rejected");
    }
    // The cardless grants are included: a role that had no write grant and is given one holds `write:note`, whose `missions/**` overlaps.
    let mut ms = repo_manifests();
    ms.iter_mut().find(|m| m.id == "validator").unwrap().write.push("docs/**".into());
    let bad = problems(&REVIEWED, &ms);
    assert!(bad.iter().any(|b| b.starts_with("missing: validator cardless `missions/**`")), "{bad:?}");
}

#[test]
fn ac_a3_1_a_stale_duplicate_or_reasonless_row_fails() {
    let ms = repo_manifests();
    // Stale: a grant is removed from its manifest; its row remains.
    let mut less = repo_manifests();
    less.iter_mut().find(|m| m.id == "strategist").unwrap().write.retain(|g| g != "missions/**/strategy/**");
    let bad = problems(&REVIEWED, &less);
    assert!(bad.iter().any(|b| b.starts_with("stale: strategist manifest `missions/**/strategy/**`")), "{bad:?}");
    // Stale: a row for a pair that never intersects, and a row whose governed glob is the wrong one.
    let extra = [REVIEWED.as_slice(), &[("builder", "manifest", "@worktree/**", "specs/**", "a row for a pair that never intersects")]].concat();
    assert!(problems(&extra, &ms).iter().any(|b| b.starts_with("stale: builder")));
    let mut wrong = REVIEWED.to_vec();
    wrong[3].3 = "specs/**";
    let bad = problems(&wrong, &ms);
    assert!(bad.iter().any(|b| b.starts_with("stale: orchestrator")) && bad.iter().any(|b| b.starts_with("missing: orchestrator")), "{bad:?}");
    // Duplicate, and reasonless.
    let dup = [REVIEWED.as_slice(), &[REVIEWED[0]]].concat();
    assert!(problems(&dup, &ms).iter().any(|b| b.starts_with("duplicate:")));
    let mut mute = REVIEWED.to_vec();
    mute[5].4 = "";
    assert!(problems(&mute, &ms).iter().any(|b| b.starts_with("reasonless: administrator")));
    // A row that is missing.
    assert!(problems(&REVIEWED[1..], &ms).iter().any(|b| b.starts_with("missing: architect manifest `specs/**`")));
}

/// §16 (b): every row has a witness path built as bytes and accepted by the runtime matcher for both patterns, and the runtime guard,
/// holding exactly that role's grants (its manifest globs and the cardless globs), denies the witness as governed to every guard
/// entry point. (The tools above the guard are proven by `ac_a3_2_…` in `artifacts.rs`.)
#[test]
fn every_row_s_witness_is_denied_by_the_guard() {
    let t = tempfile::tempdir().unwrap();
    let ms = repo_manifests();
    let mut bad = vec![];
    let comp = computed(&ms, &mut bad);
    assert!(bad.is_empty() && comp.len() == REVIEWED.len(), "{bad:?}");
    for ((role, source, grant, governed), witness) in comp {
        assert!(confirmed(&grant, &governed, &witness), "{role} {grant} vs {governed}: {witness:?}");
        let w = std::str::from_utf8(&witness).unwrap();
        // The guard holds the grant the row names, and (for the role) the whole of its manifest write globs and the cardless globs.
        let m = ms.iter().find(|m| m.id == role).unwrap();
        let mut globs: Vec<&str> = m.write.iter().map(String::as_str).collect();
        globs.extend(["missions/**", "context/**"]);
        globs.push(grant.as_str());
        let g = guard_in(t.path(), &role, &globs);
        assert!(is_governed_denied(g.check_policy(w, Access::Write)), "{role} {source} `{grant}` at `{w}`: check_policy");
        assert!(matches!(g.check(w, Access::Write), Err(Denied::Governed(_))), "{role} {source} `{grant}` at `{w}`: check");
        assert!(matches!(g.write_atomic(w, b"x"), Err(Denied::Governed(_))), "{role} {source} `{grant}` at `{w}`: write_atomic");
    }
    assert!(!t.path().join("team").exists() && !t.path().join("local").exists(), "nothing was written");
}
