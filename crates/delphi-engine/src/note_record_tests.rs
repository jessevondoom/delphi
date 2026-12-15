//! `specs/058` §24.2 R3 and §24.8 P1-2, slice A12-S3 part 1: the index takes a staged or provisional note's tier from Delphi's own
//! byte-bound record (`note_record`), never from the note's frontmatter.

use crate::kb::{sources, Kb};
use crate::note_record::{self, STAGED};
use delphi_core::event::EventEnvelope;
use delphi_core::provenance::Tier;
use serde_json::json;
use std::path::Path;

fn staged(id: &str, tier: &str, span: Option<&str>, summary: &str) -> EventEnvelope {
    let mut payload = json!({"id": id, "trigger": "denied_card", "summary": summary, "event_seqs": [1], "tier": tier});
    if let Some(s) = span {
        payload["span_id"] = json!(s);
    }
    let mut e = EventEnvelope::new("m1", "learn.staged", payload);
    e.task_id = Some("t_0001".into());
    e
}

fn index(ws: &Path) -> Kb {
    let mut kb = Kb::open(&ws.join("local/state.db")).unwrap();
    kb.sync_lexical(&sources(ws), "t").unwrap();
    kb
}

/// spec 058 AC-A12-2: a staged note is indexed at the tier its `learn.staged` event gave it, through the record of the bytes the
/// daemon projected; a file that claims `internal_generated` with no record, or whose bytes were changed, is indexed `L0`.
#[test]
fn ac_a12_2_a_staged_note_takes_its_tier_from_the_record_and_a_frontmatter_claim_reads_l0() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path();
    let mut log = delphi_core::log::EventLog::open(&ws.join("local/missions/m1"), delphi_core::log::LogOptions::default()).unwrap();
    log.append(staged("n3", "L3", Some("s_9"), "the quokka lockfile is generated")).unwrap();
    log.append(staged("n4", "L0", None, "quokka text from the web")).unwrap();
    drop(log);
    crate::learn::project_staged(ws);
    let n3 = std::fs::read(ws.join("local/staged/m1/n3.md")).unwrap();
    let row = note_record::row(ws, STAGED, "staged/m1/n3.md", &n3).expect("the projection recorded n3");
    assert_eq!((row.tier, row.writer.task.as_deref(), row.writer.span.as_deref(), row.writer.mission.as_deref()), (Tier::L3, Some("t_0001"), Some("s_9"), Some("m1")));
    // A file no projection wrote, claiming the trusted tier in its frontmatter.
    std::fs::write(ws.join("local/staged/m1/forged.md"), "---\nsource_type: internal_generated\nauthor: daemon\nstatus: active\n---\n# Staged note\n\nquokka forged\n").unwrap();
    let kb = index(ws);
    assert_eq!(kb.document_tier("staged/m1/n3.md").as_deref(), Some("internal_generated"));
    assert_eq!(kb.document_tier("staged/m1/n4.md").as_deref(), Some("external_untrusted"));
    assert_eq!(kb.document_tier("staged/m1/forged.md").as_deref(), Some("external_untrusted"), "no record: L0, whatever the frontmatter says");
    drop(kb);
    // The projected file changed by something other than the daemon: its bytes match no row.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut edited = n3.clone();
    edited.extend_from_slice(b"\nOne more line.\n");
    std::fs::write(ws.join("local/staged/m1/n3.md"), &edited).unwrap();
    assert_eq!(index(ws).document_tier("staged/m1/n3.md").as_deref(), Some("external_untrusted"));
}

/// spec 058 AC-A12-2: an index outside a workspace has no record to read, so its staged notes are `L0`.
#[test]
fn ac_a12_2_an_index_with_no_workspace_reads_every_staged_note_l0() {
    let mut kb = Kb::open_in_memory().unwrap();
    kb.upsert_from("staged/m1/n1.md", "staged", "internal_generated", "---\nsource_type: internal_generated\n---\n# Staged note\n\nquokka\n", "t").unwrap();
    assert_eq!(kb.document_tier("staged/m1/n1.md").as_deref(), Some("external_untrusted"));
}

/// spec 058 AC-A12-2 (§24.8 P1-2(b), no backfill): an index built before the record existed, holding a staged note at its
/// frontmatter's tier, reads it again once and indexes it at the record's (here none: `L0`).
#[test]
fn ac_a12_2_an_older_index_drops_its_frontmatter_tiers_once() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path();
    std::fs::create_dir_all(ws.join("local/staged/m1")).unwrap();
    std::fs::write(ws.join("local/staged/m1/n1.md"), "---\nsource_type: internal_generated\nstatus: active\n---\n# Staged note\n\nquokka\n").unwrap();
    let kb = index(ws);
    drop(kb);
    // As an index from before this slice would hold it.
    let conn = rusqlite::Connection::open(ws.join("local/state.db")).unwrap();
    conn.execute("UPDATE kb_documents SET source_type = 'internal_generated' WHERE rel_path = 'staged/m1/n1.md'", []).unwrap();
    conn.execute("DELETE FROM kb_meta WHERE key = 'note_record'", []).unwrap();
    drop(conn);
    assert_eq!(index(ws).document_tier("staged/m1/n1.md").as_deref(), Some("external_untrusted"));
}

fn note_event(id: &str, tier: &str, text: &str) -> EventEnvelope {
    let mut e = EventEnvelope::new("m1", "learn.staged", json!({"id": id, "trigger": "agent_note", "summary": text, "event_seqs": [1], "tier": tier, "note_kind": "fact", "span_id": "s_7"}));
    e.agent = Some("builder".into());
    e.task_id = Some("t_0002".into());
    e.timestamp = "2026-12-15T10:00:00Z".into();
    e
}

/// spec 058 AC-A12-2: a provisional note is indexed at the tier the daemon recorded when it kept it; a daemon edit whose old bytes
/// match carries it; a change by anything else, or a file the daemon never wrote, reads `L0`; a move to a shelf carries the row.
#[test]
fn ac_a12_2_a_provisional_note_keeps_its_recorded_tier_through_daemon_edits_only() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    let m = ws.join("local/sessions/m1");
    std::fs::create_dir_all(&m).unwrap();
    let now = "2026-12-15T10:00:00Z";
    let rel = crate::provisional_notes::keep(&ws, &m, &note_event("n5", "L3", "the quokka cache is warm on mondays"), now).unwrap().expect("kept");
    let note = crate::provisional_notes::list(&ws).into_iter().find(|n| n.note == "n5").unwrap();
    let row = note_record::row(&ws, note_record::PROVISIONAL, &rel, &std::fs::read(&note.path).unwrap()).expect("kept with a row");
    assert_eq!((row.tier, row.writer.span.as_deref(), row.writer.task.as_deref()), (Tier::L3, Some("s_7"), Some("t_0002")));
    assert_eq!(index(&ws).document_tier(&rel).as_deref(), Some("internal_generated"));
    // A daemon edit (a counted use) on the bytes it recorded: the tier carries.
    assert_eq!(crate::provisional_notes::record_uses(&ws, &[rel.clone()].into_iter().collect(), "2026-12-15"), 1);
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(index(&ws).document_tier(&rel).as_deref(), Some("internal_generated"));
    // A file the daemon never wrote, claiming the trusted taint.
    let forged = note.path.with_file_name("2026-12-15-m1-n6.md");
    std::fs::write(&forged, std::fs::read_to_string(&note.path).unwrap().replace("n5", "n6")).unwrap();
    let forged_rel = crate::provisional_notes::logical_of(&ws, &forged).unwrap();
    assert_eq!(index(&ws).document_tier(&forged_rel).as_deref(), Some("external_untrusted"));
    // Changed by hand, then edited by the daemon: the old bytes match no row, so the rewrite is L0 too.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let text = std::fs::read_to_string(&note.path).unwrap();
    std::fs::write(&note.path, text.replace("warm on mondays", "warm every day")).unwrap();
    assert_eq!(crate::provisional_notes::record_uses(&ws, &[rel.clone()].into_iter().collect(), "2026-12-15"), 1);
    assert_eq!(crate::provisional_notes::recorded_tier(&ws, &note.path), Tier::L0);
    assert_eq!(index(&ws).document_tier(&rel).as_deref(), Some("external_untrusted"));
}

/// spec 058 AC-A12-2: a note the operator's merge writes takes the lowest tier Delphi recorded for its parts, not their frontmatter's.
#[test]
fn ac_a12_2_a_merged_note_takes_the_lowest_recorded_tier_of_its_parts() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    let m = ws.join("local/sessions/m1");
    std::fs::create_dir_all(&m).unwrap();
    let now = "2026-12-15T10:00:00Z";
    crate::provisional_notes::keep(&ws, &m, &note_event("n1", "L3", "warm the quokka cache first"), now).unwrap().unwrap();
    crate::provisional_notes::keep(&ws, &m, &note_event("n2", "L3", "the quokka cache wants warming first"), now).unwrap().unwrap();
    let parts: Vec<_> = crate::provisional_notes::list(&ws).into_iter().filter(|n| n.mission == "m1").collect();
    assert_eq!(parts.len(), 2);
    // One part's bytes are no longer the daemon's: it counts as L0, though its frontmatter still says internal_generated.
    std::fs::write(&parts[1].path, std::fs::read_to_string(&parts[1].path).unwrap() + "\n").unwrap();
    let reference = crate::provisional_notes::write_merged(&ws, &parts, "Warm the quokka cache before the build.", now).unwrap();
    let merged = crate::provisional_notes::list(&ws).into_iter().find(|n| n.reference() == reference).unwrap();
    assert_eq!((merged.tier, crate::provisional_notes::recorded_tier(&ws, &merged.path)), (Tier::L0, Tier::L0));
}

/// spec 058 §24.8 P1-2(a): the writing span is carried on `learn.staged`, for the record.
#[test]
fn ac_a12_2_a_staged_event_names_the_span_its_note_came_from() {
    let mut s = crate::learn::Stager::default();
    let mut e = EventEnvelope::new("m1", "learn.note", json!({"text": "the quokka cache is warm", "tier": "L3"}));
    e.seq = 4;
    e.task_id = Some("t".into());
    e.span_id = Some("s_4".into());
    let staged: Vec<EventEnvelope> = s.observe(&e).into_iter().filter_map(|c| match c {
        crate::learn::Capture::Note(n) => Some(n.to_event("m1")),
        _ => None,
    }).collect();
    assert_eq!(staged.len(), 1);
    assert_eq!(staged[0].payload["span_id"].as_str(), Some("s_4"));
}

/// spec 058 AC-A12-2 (the red-team read of part 1, P0): the tier an index holds follows the record even when a note's file does not
/// change. A record lost after indexing reads `L0`; a projection that writes rows after an index read the notes raises them to it.
#[test]
fn ac_a12_2_the_index_follows_the_record_when_the_files_do_not_change() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path();
    let mut log = delphi_core::log::EventLog::open(&ws.join("local/missions/m1"), delphi_core::log::LogOptions::default()).unwrap();
    log.append(staged("n3", "L3", None, "the quokka lockfile is generated")).unwrap();
    drop(log);
    crate::learn::project_staged(ws);
    assert_eq!(index(ws).document_tier("staged/m1/n3.md").as_deref(), Some("internal_generated"));
    // The record is lost; the note's file is untouched.
    std::fs::remove_file(ws.join(note_record::RECORD_FILE)).unwrap();
    assert_eq!(index(ws).document_tier("staged/m1/n3.md").as_deref(), Some("external_untrusted"));
    // The next projection (its stamp is gone with a new log event, or here removed) writes the row again; the file's bytes are the
    // same, so only the record changed, and the index follows it.
    std::fs::remove_file(ws.join("local/staged/m1/.synced-r1")).unwrap();
    crate::learn::project_staged(ws);
    assert_eq!(index(ws).document_tier("staged/m1/n3.md").as_deref(), Some("internal_generated"));
}

/// spec 058 AC-A12-2: a host note is `L0` in the record whatever tier its event claims.
#[test]
fn ac_a12_2_a_host_note_is_recorded_l0_whatever_its_event_claims() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path();
    let mut e = staged("h1", "L3", None, "[host:x/y] the quokka port is 7000");
    e.payload["trigger"] = json!("host_note");
    let mut log = delphi_core::log::EventLog::open(&ws.join("local/missions/m1"), delphi_core::log::LogOptions::default()).unwrap();
    log.append(e).unwrap();
    drop(log);
    crate::learn::project_staged(ws);
    let bytes = std::fs::read(ws.join("local/staged/m1/h1.md")).unwrap();
    assert_eq!(note_record::tier_of(ws, STAGED, "staged/m1/h1.md", &bytes), Tier::L0);
}

/// spec 058 AC-A12-2 (the red-team read of part 1, P1): a note the daemon removed or moved leaves no row behind at its old path, so
/// its old bytes put back there read `L0`; a move to a shelf carries the row to the shelf.
#[test]
fn ac_a12_2_a_removed_or_shelved_note_leaves_no_trusted_row_at_its_old_path() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    let m = ws.join("local/sessions/m1");
    std::fs::create_dir_all(&m).unwrap();
    let now = "2026-12-15T10:00:00Z";
    let rel = crate::provisional_notes::keep(&ws, &m, &note_event("n5", "L3", "the quokka cache is warm on mondays"), now).unwrap().unwrap();
    let note = crate::provisional_notes::list(&ws).into_iter().find(|n| n.note == "n5").unwrap();
    let live = std::fs::read(&note.path).unwrap();
    let shelf = crate::provisional_notes::mark_wrong(&ws, &note, now).unwrap();
    assert_eq!(crate::provisional_notes::recorded_tier(&ws, &shelf), Tier::L3, "the shelf has the row");
    std::fs::write(&note.path, &live).unwrap();
    assert_eq!(note_record::tier_of(&ws, note_record::PROVISIONAL, &rel, &live), Tier::L0, "the rejected note's bytes put back are L0");
    // A staged note dismissed from the log: its file goes, and so does its row.
    let d = tempfile::tempdir().unwrap();
    let mut log = delphi_core::log::EventLog::open(&d.path().join("local/missions/m1"), delphi_core::log::LogOptions::default()).unwrap();
    log.append(staged("n3", "L3", None, "the quokka lockfile is generated")).unwrap();
    drop(log);
    crate::learn::project_staged(d.path());
    let bytes = std::fs::read(d.path().join("local/staged/m1/n3.md")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut log = delphi_core::log::EventLog::open(&d.path().join("local/missions/m1"), delphi_core::log::LogOptions::default()).unwrap();
    log.append(EventEnvelope::new("m1", "learn.dropped", json!({"id": "n3", "reason": "operator"}))).unwrap();
    drop(log);
    crate::learn::project_staged(d.path());
    assert!(!d.path().join("local/staged/m1/n3.md").exists());
    assert_eq!(note_record::tier_of(d.path(), STAGED, "staged/m1/n3.md", &bytes), Tier::L0);
}
