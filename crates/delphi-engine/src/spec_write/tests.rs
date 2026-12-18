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
        fs::read_dir(self.file(dir)).map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.contains("delphi-spec-tmp")).collect()).unwrap_or_default()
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
    f.put("missions/m1/research/note.md", "---\nid: n\ntitle: note\n---\nfound\n", &Kind::ResearchNote).unwrap();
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
    for line in ["status: draft\n", "status: \"draft\"\n", "status: 'draft'\n", "status:   draft   \n"] {
        let path = format!("specs/ok-{}.md", f.store.records().len());
        f.put(&path, &with_status(line), &Kind::NewSpec).unwrap_or_else(|e| panic!("{:?}: {}", line, e));
    }
}

#[test]
fn ac_a2_4_frontmatter_tricks_are_refused() {
    let f = fx();
    let cases = [
        ("duplicate key", "---\nid: a\nstatus: draft\nid: b\n---\nx\n".to_string()),
        ("case-variant key", "---\nid: a\nstatus: draft\nID: b\n---\nx\n".to_string()),
        ("white-space variant key", "---\ntitle: a\nstatus: draft\n\"ti tle\": b\n---\nx\n".to_string()),
        ("anchor", "---\nid: &a x\nstatus: draft\n---\nx\n".to_string()),
        ("alias", "---\nid: &a x\nother: *a\nstatus: draft\n---\nx\n".to_string()),
        ("alias alone", "---\nother: *a\nstatus: draft\n---\nx\n".to_string()),
        ("tag", "---\nid: !!str x\nstatus: draft\n---\nx\n".to_string()),
        ("anchor in a list", "---\ntags: [a, &b c]\nstatus: draft\n---\nx\n".to_string()),
        ("second block", "---\nid: a\nstatus: draft\n---\n---\nstatus: approved_later\n---\nx\n".to_string()),
        ("byte-order mark", format!("\u{feff}{}", draft("t"))),
        ("hidden line ending", "---\nid: a\rstatus: approved\nstatus: draft\n---\nx\n".to_string()),
        ("line separator", "---\nid: a\u{2028}approved: yes\nstatus: draft\n---\nx\n".to_string()),
        ("CRLF", "---\r\nid: a\r\nstatus: draft\r\n---\r\nx\r\n".to_string()),
        ("not at the first byte", format!("\n{}", draft("t"))),
        ("no frontmatter", "# Spec\n".to_string()),
        ("approved_by key", "---\nid: a\nstatus: draft\napproved_by: operator\n---\nx\n".to_string()),
        ("empty approved_by key", "---\nid: a\nstatus: draft\napproved_by:\n---\nx\n".to_string()),
        ("nested approved_by", "---\nid: a\nstatus: draft\nmeta:\n  Approved_By: x\n---\nx\n".to_string()),
        ("approved_by line", draft("approved_by: operator (2026-12-17)")),
        ("Status approved line", draft("> **Status: approved** by the operator")),
        ("Status ratified line", draft("  **Status:** Ratified")),
        ("quoted approved_by", draft("> approved_by: operator")),
        ("tool's revision key", "---\nid: a\nstatus: draft\nrevises: specs/1.md\n---\nx\n".to_string()),
    ];
    for (why, content) in cases {
        assert!(f.put("specs/999-x.md", &content, &Kind::NewSpec).is_err(), "{} must be refused", why);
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
    let past = Instant::now() - Duration::from_millis(1);
    let e = propose(&f.store, &f.policy, &f.b, "specs/999-x.md", &draft("t"), &Kind::NewSpec, Some(past)).unwrap_err();
    assert!(e.contains("timed out"), "{}", e);
    assert!(!f.file("specs/999-x.md").exists());
    assert!(f.leftovers("specs").is_empty());
    // The record written first names a file that does not exist, which is harmless.
    assert_eq!(f.store.trust("p", "specs/999-x.md", draft("t").as_bytes()), Trust::Recorded(Box::new(f.store.latest("p", "specs/999-x.md").unwrap())));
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
    assert_eq!(f.policy.write_globs, vec!["specs/**", "missions/**/specs/**", "missions/**/research/**"]);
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
    assert_ne!(again.hash, f.policy.hash);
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
    assert_eq!(f.store.latest("p", "specs/999-x.md").unwrap().policy, f.policy.hash);
    let p = PolicySnapshot { write_globs: vec!["@worktree/**".into()], hash: "h".into() };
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
    // `local/` and names beginning `provenance` are never readable, so never writable, by an agent's file tools.
    assert!(record::RECORD_FILE.starts_with("local/provenance") && record::LOCK_DIR.starts_with("local/provenance"));
}

#[test]
fn the_per_path_lock_serializes_writers_of_one_path() {
    let f = fx();
    let held = f.store.lock("p", "specs/999-x.md").unwrap();
    let store = f.store.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let t = std::thread::spawn(move || {
        let _l = store.lock("p", "specs/999-x.md").unwrap();
        tx.send(()).unwrap();
    });
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "the second taker waits");
    drop(held);
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    t.join().unwrap();
}
