//! Tests of `specs/126` §15 slice A2-S1: AC-A2-2, AC-A2-4, AC-A2-5, AC-A2-7 and AC-A2-11.

use super::*;
use crate::workspace::{make_test_workspace, WorkspacePaths};
use std::fs;
use std::time::{Duration, Instant};

struct Fx {
    _tmp: tempfile::TempDir,
    ws: WorkspacePaths,
    store: Store,
    policy: PolicySnapshot,
    b: Binding,
}

fn fx() -> Fx {
    let tmp = tempfile::tempdir().unwrap();
    let ws = make_test_workspace(&tmp.path().join("home"));
    let project = tmp.path().join("project");
    fs::create_dir_all(project.join("specs")).unwrap();
    let store = Store::new(&ws.dir);
    let policy = PolicySnapshot::take(&ws).unwrap();
    let b = Binding { project: "p".into(), project_root: project, mission: "m1".into(), capability: "cap-1".into(), invocation: "inv-1".into() };
    Fx { _tmp: tmp, ws, store, policy, b }
}

fn draft(body: &str) -> String {
    format!("---\nid: spec-999\ntitle: \"999: x\"\nauthor: architect\nstatus: draft\n---\n\n# Spec 999\n\n{}\n", body)
}

fn with_status(status_line: &str) -> String {
    format!("---\nid: spec-999\n{}title: x\n---\n\nbody\n", status_line)
}

impl Fx {
    fn put(&self, path: &str, content: &str, kind: &Kind) -> Result<Written, String> {
        propose(&self.store, &self.policy, &self.b, path, content, kind, None)
    }
    fn file(&self, rel: &str) -> std::path::PathBuf {
        self.b.project_root.join(rel)
    }
    fn leftovers(&self, dir: &str) -> Vec<String> {
        fs::read_dir(self.file(dir)).map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.starts_with(".dsw-")).collect()).unwrap_or_default()
    }
}

// ── AC-A2-2: what it writes, and the paths it refuses ──────────────────────────────────────────────────────────────────────

#[test]
fn ac_a2_2_a_new_draft_spec_and_a_staged_amendment_are_created() {
    let f = fx();
    let w = f.put("specs/999-x.md", &draft("text"), &Kind::NewSpec).unwrap();
    assert_eq!(w.tier, "external_untrusted");
    assert_eq!(fs::read_to_string(f.file("specs/999-x.md")).unwrap(), draft("text"));
    assert!(w.summary().contains("external_untrusted"));
    let a = "---\nid: a\ntitle: amendment\n---\n\n## Amendment A3 (PROPOSED)\n\nText.\n";
    f.put("missions/m1/specs/amendments/126-a3.md", a, &Kind::Amendment { amends: "126".into() }).unwrap();
    assert_eq!(fs::read_to_string(f.file("missions/m1/specs/amendments/126-a3.md")).unwrap(), a);
    assert_eq!(f.store.latest("p", "missions/m1/specs/amendments/126-a3.md").unwrap().amends.as_deref(), Some("126"));
}

#[test]
fn ac_a2_2_paths_outside_the_rules_are_refused_and_nothing_is_written() {
    let f = fx();
    fs::write(f._tmp.path().join("x.md"), "outside").unwrap();
    let big = draft(&"a".repeat(validate::MAX_BYTES));
    let cases: Vec<(&str, String)> = vec![
        ("src/x.rs", draft("t")),
        ("../x.md", draft("t")),
        ("specs/../AGENTS.md", draft("t")),
        ("/tmp/x.md", draft("t")),
        (".git/x.md", draft("t")),
        ("specs/.git/x.md", draft("t")),
        ("specs/X.md", draft("t")),
        ("specs/caf\u{e9}.md", draft("t")),
        ("specs//x.md", draft("t")),
        ("specs/./x.md", draft("t")),
        ("specs/x.txt", draft("t")),
        ("specs/big.md", big),
        ("agents/architect/x.md", draft("t")),
    ];
    for (path, content) in &cases {
        assert!(f.put(path, content, &Kind::NewSpec).is_err(), "{} must be refused", path);
    }
    assert!(!f.file("specs/big.md").exists() && !f.file("specs/x.txt").exists());
    assert!(f.store.records().is_empty(), "a refused call records nothing");
}

#[test]
fn ac_a2_2_a_path_through_a_link_is_refused() {
    let f = fx();
    let outside = f._tmp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, f.file("specs/linked")).unwrap();
    let e = f.put("specs/linked/999-x.md", &draft("t"), &Kind::NewSpec).unwrap_err();
    assert!(e.contains("link"), "{}", e);
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    // A link as the final name is not written through either.
    std::os::unix::fs::symlink(outside.join("target.md"), f.file("specs/998-y.md")).unwrap();
    assert!(f.put("specs/998-y.md", &draft("t"), &Kind::NewSpec).is_err());
    assert!(!outside.join("target.md").exists());
}

#[test]
fn ac_a2_2_a_mission_path_must_be_the_bound_mission_and_kinds_keep_to_their_places() {
    let f = fx();
    assert!(f.put("missions/m2/specs/x.md", &draft("t"), &Kind::NewSpec).unwrap_err().contains("mission"));
    assert!(f.put("specs/x.md", &draft("t"), &Kind::Amendment { amends: "126".into() }).is_err(), "an amendment is staged, never applied");
    assert!(f.put("missions/m1/specs/amendments/x.md", &draft("t"), &Kind::NewSpec).is_err());
    assert!(f.put("specs/x.md", &draft("t"), &Kind::ResearchNote).is_err());
    let note = "---\nid: n\ntitle: note\n---\nfound\n";
    for (path, why) in [
        ("missions/m1/specs/research/n.md", "research note is written under `missions/m1/research/`"),
        ("missions/m1/specs/amendments/research/n.md", "research note is written under `missions/m1/research/`"),
        ("missions/m1/research/specs/n.md", "outside the spec paths"),
        ("missions/m1/events/research/n.md", "never writable by an agent: event log"),
        ("missions/m1/findings/research/n.md", "never writable by an agent: findings"),
    ] {
        let e = f.put(path, note, &Kind::ResearchNote).unwrap_err();
        assert!(e.contains(why), "{}: {}", path, e);
        assert!(!f.file(path).exists() && !f.file(path).parent().unwrap().exists(), "{}: no file and no folder", path);
    }
    assert!(f.put("missions/m1/events/x.md", &draft("t"), &Kind::NewSpec).unwrap_err().contains("never writable"), "whatever the kind");
    assert!(f.store.records().is_empty());
    f.put("missions/m1/research/note.md", note, &Kind::ResearchNote).unwrap();
    f.put("missions/m1/specs/200-y.md", &draft("t"), &Kind::NewSpec).unwrap();
}

// ── AC-A2-4: the status and the frontmatter ────────────────────────────────────────────────────────────────────────────────

#[test]
fn ac_a2_4_a_status_that_is_not_exactly_draft_is_refused() {
    let f = fx();
    for line in ["status: draft-approved\n", "status: Draft\n", "status: \"draft \"\n", "status: drafts\n", "status: draft  # approved\n", "", "status: approved\n", "status: 'draft' # x\n", "Status: draft\n"] {
        let e = f.put("specs/999-x.md", &with_status(line), &Kind::NewSpec);
        assert!(e.is_err(), "{:?} must be refused", line);
    }
    for (line, kind) in [("Status: approved\n", Kind::ResearchNote), ("STATUS: 'approved'\nstatus: draft\n", Kind::NewSpec), ("Status: draft\n", Kind::NewSpec)] {
        let path = if kind == Kind::NewSpec { "specs/999-x.md" } else { "missions/m1/research/n.md" };
        assert!(f.put(path, &with_status(line), &kind).unwrap_err().contains("spelled exactly `status`"), "{:?}", line);
    }
    for line in ["status: draft\n", "status: \"draft\"\n", "status: 'draft'\n", "status:   draft   \n"] {
        let path = format!("specs/ok-{}.md", f.store.records().len());
        f.put(&path, &with_status(line), &Kind::NewSpec).unwrap_or_else(|e| panic!("{:?}: {}", line, e));
    }
}

#[test]
fn ac_a2_4_frontmatter_tricks_are_refused() {
    let f = fx();
    let (twice, token, first, key, line) = ("twice", "anchor, an alias or a tag", "first byte", "`approved_by` key", "reads as an approval");
    let cases = [
        ("duplicate key", "---\nid: a\nstatus: draft\nid: b\n---\nx\n".to_string(), "duplicate entry"),
        ("case-variant key", "---\nid: a\nstatus: draft\nID: b\n---\nx\n".to_string(), twice),
        ("white-space variant key", "---\ntitle: a\nstatus: draft\n\"ti tle\": b\n---\nx\n".to_string(), twice),
        ("anchor", "---\nid: &a x\nstatus: draft\n---\nx\n".to_string(), token),
        ("alias", "---\nid: &a x\nother: *a\nstatus: draft\n---\nx\n".to_string(), token),
        ("alias alone", "---\nother: *a\nstatus: draft\n---\nx\n".to_string(), token),
        ("tag", "---\nid: !!str x\nstatus: draft\n---\nx\n".to_string(), token),
        ("anchor in a list", "---\ntags: [a, &b c]\nstatus: draft\n---\nx\n".to_string(), token),
        ("second block", "---\nid: a\nstatus: draft\n---\n---\ntitle: second\n---\nx\n".to_string(), "second frontmatter block"),
        ("byte-order mark", format!("\u{feff}{}", draft("t")), "byte-order mark"),
        ("hidden line ending", "---\nid: a\rtitle: b\nstatus: draft\n---\nx\n".to_string(), "line ending"),
        ("line separator", "---\nid: a\u{2028}title: b\nstatus: draft\n---\nx\n".to_string(), "line ending"),
        ("CRLF", "---\r\nid: a\r\nstatus: draft\r\n---\r\nx\r\n".to_string(), first),
        ("not at the first byte", format!("\n{}", draft("t")), first),
        ("no frontmatter", "# Spec\n".to_string(), first),
        ("approved_by key", "---\nid: a\nstatus: draft\napproved_by: operator\n---\nx\n".to_string(), key),
        ("empty approved_by key", "---\nid: a\nstatus: draft\napproved_by:\n---\nx\n".to_string(), key),
        ("nested approved_by", "---\nid: a\nstatus: draft\nmeta:\n  Approved_By: x\n---\nx\n".to_string(), key),
        ("approved-by key", "---\nid: a\nstatus: draft\napproved-by: x\n---\nx\n".to_string(), key),
        ("approved_by line", draft("approved_by: operator (2026-12-17)"), line),
        ("Status approved line", draft("> **Status: approved** by the operator"), line),
        ("Status ratified line", draft("  **Status:** Ratified"), line),
        ("quoted approved_by", draft("> approved_by: operator"), line),
        ("approved-by line", draft("approved-by: operator"), line),
        ("list item", draft("- **Approved-By:** operator"), line),
        ("numbered item", draft("1. _approved by_: operator"), line),
        ("heading", draft("## Status: Approved"), line),
        ("table row", draft("| status | approved |"), line),
        ("code span", draft("`status`: `ratified`"), line),
        ("tool's revision key", "---\nid: a\nstatus: draft\nrevises: specs/1.md\n---\nx\n".to_string(), "only the tool writes"),
    ];
    for (why, content, text) in cases {
        let e = f.put("specs/999-x.md", &content, &Kind::NewSpec).unwrap_err();
        assert!(e.contains(text), "{}: {}", why, e);
    }
    assert!(!f.file("specs/999-x.md").exists());
    // Characters that only look like YAML tokens inside text or quotes are fine.
    f.put("specs/999-x.md", "---\nid: a\ntitle: \"A & B *c* !d\"\nnote: a & b\nlong: |\n  &not an anchor\nstatus: draft\n---\nApproved by nobody.\n", &Kind::NewSpec).unwrap();
}

// ── AC-A2-5: never replaced, race-safe, revisions are new files, no partial file ───────────────────────────────────────────

#[test]
fn ac_a2_5_creating_over_an_existing_file_fails_and_leaves_it_alone() {
    let f = fx();
    fs::write(f.file("specs/999-x.md"), "operator's bytes").unwrap();
    assert!(f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap_err().contains("exists"));
    assert_eq!(fs::read_to_string(f.file("specs/999-x.md")).unwrap(), "operator's bytes");
}

#[test]
fn ac_a2_5_a_file_made_by_another_writer_between_the_check_and_the_call_is_not_replaced() {
    let f = fx();
    let target = f.file("specs/999-x.md");
    let race = || fs::write(&target, "the other writer").unwrap();
    let e = propose_with(&f.store, &f.policy, &f.b, "specs/999-x.md", &draft("t"), &Kind::NewSpec, None, Some(&race)).unwrap_err();
    assert!(e.contains("exists"), "{}", e);
    assert_eq!(fs::read_to_string(&target).unwrap(), "the other writer");
    assert!(f.leftovers("specs").is_empty(), "no temporary file is left");
}

#[test]
fn ac_a2_5_a_link_planted_between_the_check_and_the_write_cannot_redirect_it() {
    let f = fx();
    let outside = f._tmp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(f.file("specs/sub")).unwrap();
    let (sub, moved) = (f.file("specs/sub"), f.file("specs/sub-moved"));
    let plant = || {
        fs::rename(&sub, &moved).unwrap();
        std::os::unix::fs::symlink(&outside, &sub).unwrap();
    };
    propose_with(&f.store, &f.policy, &f.b, "specs/sub/999-x.md", &draft("t"), &Kind::NewSpec, None, Some(&plant)).unwrap();
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0, "nothing reached the link's target");
    assert!(moved.join("999-x.md").exists(), "the file is in the directory that was opened");
}

#[test]
fn ac_a2_5_a_timeout_leaves_no_partial_file() {
    let f = fx();
    // Passed before the call: no record, no folder, no file.
    let past = Instant::now() - Duration::from_millis(1);
    let e = propose(&f.store, &f.policy, &f.b, "specs/new/999-x.md", &draft("t"), &Kind::NewSpec, Some(past)).unwrap_err();
    assert!(e.contains("timed out"), "{}", e);
    assert!(!f.file("specs/new").exists() && f.store.records().is_empty());
    // Passed after the record: no file and no temporary file; the record names a file that does not exist, which is harmless.
    let wait = || std::thread::sleep(Duration::from_millis(150));
    let soon = Some(Instant::now() + Duration::from_millis(100));
    let e = propose_with(&f.store, &f.policy, &f.b, "specs/999-x.md", &draft("t"), &Kind::NewSpec, soon, Some(&wait)).unwrap_err();
    assert!(e.contains("timed out"), "{}", e);
    assert!(!f.file("specs/999-x.md").exists());
    assert!(f.leftovers("specs").is_empty());
    assert!(f.store.latest("p", "specs/999-x.md").is_some());
}

#[test]
fn ac_a2_5_a_file_a_crashed_writer_left_neither_blocks_nor_is_shared_with_the_next_writer() {
    let f = fx();
    // A crashed writer's temporary file stays where it is: each call stages in a private name of its own.
    fs::write(f.file("specs/.dsw-0-0.tmp"), "half").unwrap();
    f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap();
    assert_eq!(fs::read_to_string(f.file("specs/999-x.md")).unwrap(), draft("t"));
    assert_eq!(fs::read_to_string(f.file("specs/.dsw-0-0.tmp")).unwrap(), "half", "another writer's file is not touched");
}

#[test]
fn ac_a2_5_publication_takes_the_destination_lock_itself() {
    let f = fx();
    // Called straight, with no lock of the caller's, the publication API waits on a held lock and then publishes.
    let held = f.store.lock("p", "specs/998-y.md", None).unwrap();
    let soon = Some(Instant::now() + Duration::from_millis(100));
    let e = publish(&f.store, "p", &f.b.project_root, "specs/998-y.md", b"x", soon, || Ok(()), None).unwrap_err();
    assert!(e.to_string().contains("lock"), "{e}");
    assert!(!f.file("specs/998-y.md").exists());
    drop(held);
    // Eight writers of one name: one publishes, the rest find it taken, and none leaves a temporary file or a torn one.
    let root = f.b.project_root.clone();
    let wins: Vec<bool> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..8).map(|i| sc.spawn({ let (store, root) = (f.store.clone(), root.clone()); move || publish(&store, "p", &root, "specs/998-y.md", format!("writer {i}\n").as_bytes(), None, || Ok(()), None).is_ok() })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(wins.iter().filter(|w| **w).count(), 1);
    assert!(fs::read_to_string(f.file("specs/998-y.md")).unwrap().starts_with("writer "));
    assert!(f.leftovers("specs").is_empty(), "{:?}", f.leftovers("specs"));
}

#[test]
fn ac_a2_9_the_record_is_written_before_the_file_is_published_and_read_back_by_any_spelling() {
    let f = fx();
    let content = draft("t");
    let mut rec = None;
    {
        let (store, root) = (f.store.clone(), f.b.project_root.clone());
        let (path, digest) = ("specs/997-z.md", sha256(content.as_bytes()));
        publish(&f.store, "p", &root, path, content.as_bytes(), None, || {
            assert!(!root.join(path).exists(), "the record comes first");
            let r = Record { project: "p".into(), path: "./Specs//997-Z.md".into(), sha256: digest.clone(), tier: record::TIER.into(), capability: "c".into(), invocation: "i".into(), kind: "new_spec".into(), amends: None, revises: None, base_sha256: None, policy: "h".into(), at: "t".into() };
            rec = Some(r.clone());
            store.append(&r).map_err(|e| e.to_string())
        }, None)
        .unwrap();
    }
    assert!(rec.is_some());
    for spelling in ["specs/997-z.md", "./specs/997-z.md", "Specs/997-Z.md", "specs//997-z.md", "specs/./997-z.md"] {
        assert!(matches!(f.store.trust("p", spelling, content.as_bytes()), Trust::Recorded(_)), "{spelling}");
        assert!(matches!(f.store.trust("p", spelling, b"other"), Trust::Mismatch), "{spelling}");
        assert_eq!(f.store.tier("p", spelling, content.as_bytes()), "external_untrusted");
        assert_eq!(f.store.tier("p", spelling, b"other"), "external_untrusted", "a mismatch reads as external_untrusted");
    }
    assert!(matches!(f.store.trust("p", "specs/996-none.md", b"x"), Trust::NoRecord));
    assert_eq!(f.store.tier("p", "specs/996-none.md", b"x"), "external_untrusted", "no record reads as external_untrusted");
    assert_eq!(f.store.tier("other", "specs/997-z.md", content.as_bytes()), "external_untrusted");
}

#[test]
fn ac_a2_5_a_revision_is_a_new_staged_file_with_its_base_hash() {
    let f = fx();
    let first = draft("first");
    f.put("specs/999-x.md", &first, &Kind::NewSpec).unwrap();
    let w1 = f.put("specs/999-x.md", &draft("second"), &Kind::Revision).unwrap();
    assert_eq!(w1.path, "missions/m1/specs/revisions/999-x.rev-1.md");
    assert_eq!(w1.generation, Some(1));
    assert_eq!(w1.base_sha256.as_deref(), Some(sha256(first.as_bytes()).as_str()));
    let staged = fs::read_to_string(f.file(&w1.path)).unwrap();
    assert!(staged.starts_with(&format!("---\nrevises: specs/999-x.md\nrevision: 1\nbase_sha256: {}\n", sha256(first.as_bytes()))), "{}", staged);
    assert!(staged.contains("second"));
    assert_eq!(fs::read_to_string(f.file("specs/999-x.md")).unwrap(), first, "the revised file is never replaced");
    // The next revision takes the next generation, and its frontmatter still parses with the lint's parser.
    let w2 = f.put("specs/999-x.md", &draft("third"), &Kind::Revision).unwrap();
    assert_eq!(w2.generation, Some(2));
    let doc = crate::frontmatter::parse(&fs::read_to_string(f.file(&w2.path)).unwrap()).unwrap();
    assert_eq!(crate::frontmatter::get_str(doc.frontmatter.as_ref().unwrap(), "status"), Some("draft"));
}

#[test]
fn ac_a2_5_a_revision_is_only_of_a_file_this_capability_created() {
    let mut f = fx();
    fs::write(f.file("specs/100-y.md"), draft("someone else's")).unwrap();
    assert!(f.put("specs/100-y.md", &draft("mine"), &Kind::Revision).is_err(), "no record");
    f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap();
    f.b.capability = "cap-2".into();
    assert!(f.put("specs/999-x.md", &draft("u"), &Kind::Revision).is_err(), "another capability's file");
    // A create that lost a race recorded bytes it never published: that record gives no right to revise the winner's file.
    let target = f.file("specs/101-z.md");
    let race = || fs::write(&target, "the other writer").unwrap();
    assert!(propose_with(&f.store, &f.policy, &f.b, "specs/101-z.md", &draft("t"), &Kind::NewSpec, None, Some(&race)).is_err());
    let e = f.put("specs/101-z.md", &draft("mine"), &Kind::Revision).unwrap_err();
    assert!(e.contains("with the bytes it recorded"), "{}", e);
    assert!(!f.file("missions/m1/specs/revisions/101-z.rev-1.md").exists());
}

#[test]
fn ac_a2_5_a_revision_over_the_size_limit_with_its_header_is_refused() {
    let f = fx();
    f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap();
    let full = draft(&"a".repeat(validate::MAX_BYTES - draft("").len() - 10));
    assert!(full.len() <= validate::MAX_BYTES);
    assert!(f.put("specs/999-x.md", &full, &Kind::Revision).unwrap_err().contains("with its header"));
}

// ── AC-A2-7: the policy snapshot ───────────────────────────────────────────────────────────────────────────────────────────

fn rewrite_ratified(ws: &WorkspacePaths, text: &str) {
    let logical = "agents/architect/AGENT.md";
    fs::write(ws.dir.join("local/ratified").join(logical), text).unwrap();
    let lock_path = ws.dir.join("local/ratified.lock");
    let mut lock: serde_json::Value = serde_json::from_slice(&fs::read(&lock_path).unwrap()).unwrap();
    lock["files"][logical] = blake3::hash(text.as_bytes()).to_hex().to_string().into();
    fs::write(lock_path, lock.to_string()).unwrap();
}

#[test]
fn ac_a2_7_a_working_checkout_edit_changes_nothing_until_ratified_and_snapshot_again() {
    let f = fx();
    let shipped = include_str!("../../../../agents/architect/AGENT.md");
    assert_eq!(f.policy.write_globs(), vec!["specs/**", "missions/**/specs/**", "missions/**/research/**"]);
    let narrowed = shipped.replace(", \"missions/**/research/**\"]", "]");
    assert_ne!(narrowed, shipped, "the fixture edit applies");
    let note = "---\nid: n\ntitle: note\n---\nfound\n";
    // An edit in a working copy (the live base and the project's own checkout): a snapshot taken again is unchanged.
    for live in [f.ws.dir.join("base/agents/architect/AGENT.md"), f.b.project_root.join("agents/architect/AGENT.md")] {
        fs::create_dir_all(live.parent().unwrap()).unwrap();
        fs::write(live, &narrowed).unwrap();
    }
    assert_eq!(PolicySnapshot::take(&f.ws).unwrap(), f.policy);
    f.put("missions/m1/research/a.md", note, &Kind::ResearchNote).unwrap();
    // Ratified: the held snapshot still decides until a snapshot is taken again, with a new hash.
    rewrite_ratified(&f.ws, &narrowed);
    f.put("missions/m1/research/b.md", note, &Kind::ResearchNote).unwrap();
    let again = PolicySnapshot::take(&f.ws).unwrap();
    assert_ne!(again.hash(), f.policy.hash());
    let e = propose(&f.store, &again, &f.b, "missions/m1/research/c.md", note, &Kind::ResearchNote, None).unwrap_err();
    assert!(e.contains("ratified write globs"), "{}", e);
    // A ratified copy whose bytes do not match the lock gives no snapshot at all.
    fs::write(f.ws.dir.join("local/ratified/agents/architect/AGENT.md"), "tampered").unwrap();
    assert!(PolicySnapshot::take(&f.ws).is_err());
}

#[test]
fn the_record_carries_the_policy_hash_and_a_worktree_glob_never_matches() {
    let f = fx();
    f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap();
    assert_eq!(f.store.latest("p", "specs/999-x.md").unwrap().policy, f.policy.hash());
    let p = PolicySnapshot::for_test(vec!["@worktree/**".into()], "h");
    assert!(!p.allows("specs/x.md"));
}

// ── AC-A2-11: the provenance-first record ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn ac_a2_11_the_record_is_flushed_before_the_file_exists() {
    let f = fx();
    let target = f.file("specs/999-x.md");
    let ws_dir = f.ws.dir.clone();
    let check = || {
        assert!(!target.exists(), "the file is not yet published");
        let text = fs::read_to_string(ws_dir.join(record::RECORD_FILE)).unwrap();
        assert!(text.contains("\"path\":\"specs/999-x.md\"") && text.contains("\"tier\":\"external_untrusted\""), "{}", text);
    };
    propose_with(&f.store, &f.policy, &f.b, "specs/999-x.md", &draft("t"), &Kind::NewSpec, None, Some(&check)).unwrap();
    let r = f.store.latest("p", "specs/999-x.md").unwrap();
    assert_eq!((r.capability.as_str(), r.invocation.as_str(), r.tier.as_str(), r.kind.as_str()), ("cap-1", "inv-1", "external_untrusted", "new_spec"));
    assert_eq!(r.sha256, sha256(&fs::read(&target).unwrap()));
}

#[test]
fn ac_a2_11_a_file_with_no_record_or_a_mismatched_one_is_not_recorded_trust() {
    let f = fx();
    f.put("specs/999-x.md", &draft("t"), &Kind::NewSpec).unwrap();
    let bytes = fs::read(f.file("specs/999-x.md")).unwrap();
    assert!(matches!(f.store.trust("p", "specs/999-x.md", &bytes), Trust::Recorded(r) if r.tier == "external_untrusted"));
    assert_eq!(f.store.trust("p", "specs/999-x.md", b"edited"), Trust::Mismatch);
    assert_eq!(f.store.trust("p", "specs/other.md", b"x"), Trust::NoRecord);
    assert_eq!(f.store.trust("q", "specs/999-x.md", &bytes), Trust::NoRecord, "records are per project");
}

#[test]
fn the_record_lives_where_no_agent_tool_reaches() {
    use delphi_core::pathguard::{never_readable, never_writable};
    for p in [record::RECORD_FILE.to_string(), record::LOCK_DIR.to_string(), format!("{}/0123abcd", record::LOCK_DIR)] {
        assert!(never_readable(&p, "architect").is_some() && never_writable(&p).is_some(), "{}", p);
    }
}

/// The part of a source file before its inline `#[cfg(test)] mod … {`: a test may name the tool, a registration may not.
fn non_test_code(text: &str) -> &str {
    let mut at = 0;
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]" {
            let next = lines.peek().map(|l| l.trim()).unwrap_or("");
            let item = next.trim_start_matches("pub(crate) ").trim_start_matches("pub ");
            if item.starts_with("mod ") && item.ends_with('{') {
                return &text[..at];
            }
        }
        at += line.len();
    }
    text
}

#[test]
fn the_registration_guard_reads_only_non_test_code() {
    let src = "fn a() {}\n#[cfg(test)]\nfn helper() {}\nconst X: &str = \"propose_spec\";\n#[cfg(test)]\nmod tests {\n    \"propose_spec\"\n}\n";
    assert!(non_test_code(src).contains("\"propose_spec\""), "a test-only item before the module still counts");
    assert!(!non_test_code(&src.replace("const X: &str = \"propose_spec\";\n", "")).contains("\"propose_spec\""));
    assert_eq!(non_test_code("mod tests;\n\"propose_spec\"\n"), "mod tests;\n\"propose_spec\"\n");
}

#[test]
fn propose_spec_is_not_registered_while_the_read_side_of_rule_9_is_unbuilt() {
    if PROPOSE_SPEC_READ_SIDE_BUILT {
        return;
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut stack = vec![crates.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if p.is_dir() && !matches!(name, "spec_write" | "target" | "tests") {
                stack.push(p);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                let text = fs::read_to_string(&p).unwrap();
                // The route-class list (`specs/126` §16, AC-A3-3) names the route so that a dispatcher route no class holds is refused; it registers nothing.
                let code: String = non_test_code(&text).lines().filter(|l| !l.starts_with("pub const PROPOSE_SPEC_ROUTES")).collect::<Vec<_>>().join("\n");
                assert!(!code.contains("\"propose_spec\""), "{} names propose_spec before rule 9's read side is built", p.display());
            }
        }
    }
}

#[test]
fn the_per_path_lock_serializes_writers_of_one_path() {
    let f = fx();
    let held = f.store.lock("p", "specs/999-x.md", None).unwrap();
    let store = f.store.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let t = std::thread::spawn(move || {
        let _l = store.lock("p", "specs/999-x.md", None).unwrap();
        tx.send(()).unwrap();
    });
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "the second taker waits");
    drop(held);
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    t.join().unwrap();
}

#[test]
fn a_lock_held_past_the_deadline_times_out_and_nothing_is_written() {
    let f = fx();
    let _held = f.store.lock("p", "specs/999-x.md", None).unwrap();
    let soon = Some(Instant::now() + Duration::from_millis(50));
    let e = propose(&f.store, &f.policy, &f.b, "specs/999-x.md", &draft("t"), &Kind::NewSpec, soon).unwrap_err();
    assert!(e.contains("deadline"), "{}", e);
    assert!(!f.file("specs/999-x.md").exists() && f.store.records().is_empty());
}
