//! `specs/138a` AC-23, the daemon's side (slice K1): the forget epoch rises on each of its four triggers and is read back from disk, and
//! each encyclopedia row carries the private flag of §14.2 item 2.

use super::*;
use crate::egress::sink_d_tests::Fx;
use crate::handling::{self, Handling, Trait};
use crate::library::{AddOpts, Budgets, Library};
use std::path::Path;

fn epoch_at(dir: &Path) -> (u64, String) {
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join(EPOCH_FILE)).unwrap_or_else(|_| b"{\"epoch\":0}".to_vec())).unwrap();
    (v["epoch"].as_u64().unwrap(), v["last"].as_str().unwrap_or("").to_string())
}

/// A capture held in the text cache, written as the library keeps one (as `library_private`'s own tests write it). Returns its id.
fn fetched(lib: &Library, n: u32) -> String {
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let id = format!("tide-{n}");
    let dir = lib.source_dir(&id);
    std::fs::create_dir_all(&dir).unwrap();
    let (raw, text) = (vec![b'r'; 2048], "The tide turns twice a day, as the harbour master logs it.".repeat(40));
    let when = delphi_core::time::format_unix_millis(1_795_564_800 - i64::from(10 - n) * 86_400, 0);
    std::fs::write(dir.join("raw"), &raw).unwrap();
    std::fs::write(dir.join("source.md"), &text).unwrap();
    let meta = json!({"title": id, "type": "webpage", "licence": "unknown", "capture_level": "full", "version": "1", "retrieved": when, "last_checked": when, "status": "not validated", "cited_by": [], "canonical_url": format!("https://example.org/{id}"), "origin": "example.org", "content_hash": format!("sha256:{}", hex(&raw))});
    std::fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    let rec = json!({"version": "1", "raw_sha256": hex(&raw), "text_sha256": hex(text.as_bytes()), "bytes": raw.len(), "media_type": "text/html", "retrieved": when, "captured_by": "daemon", "extractor": {"name": "fact-fetch-text", "version": "1"}, "rights": "held", "revisits": []});
    std::fs::write(dir.join("capture.json"), serde_json::to_vec(&rec).unwrap()).unwrap();
    id
}

fn plain(fx: &Fx, name: &str) -> String {
    let p = fx.home.join(name);
    std::fs::write(&p, "A public note about the harbour.").unwrap();
    Library::in_home(&fx.home).with_workspace(&fx.ws).add_file(&p, &AddOpts { licence: Some("CC0-1.0".into()), ..Default::default() }, &Budgets::default()).unwrap().id
}

fn history_record(ws: &Path) {
    use crate::history_record::*;
    crate::history_consent::answer_yes_in(ws);
    let d = Draft {
        trigger: Trigger::ResearchRun,
        mission: "m1".into(),
        project: "home".into(),
        at: "2026-11-10T00:00:00Z".into(),
        prompt: PromptIn::Observed { text: "CANARY forget me".into(), marked: vec![], typing: crate::history_redact::Typing::Typed },
        reply: Some(Reply { asked: "asked".into(), did: "did".into(), open: String::new() }),
        outcome: Outcome { value: OutcomeValue::Done, provenance: Provenance::Observed },
        observed: Observed::default(),
    };
    assert!(matches!(append(ws, &Settings { enabled: true, ..Settings::default() }, d), Appended::Written(_)));
}

/// AC-23 (daemon side): each of the four triggers raises the epoch `observe.state` serves, and what is served is read from disk, so a
/// restarted daemon serves the same value.
#[test]
fn spec_138a_ac_23_each_trigger_raises_the_forget_epoch_and_it_is_read_back_from_disk() {
    let fx = Fx::new();
    let (lib_dir, ws_d) = (library_dir(&fx.home), ws_dir(&fx.ws));
    assert_eq!(served(&fx.home, &fx.ws), json!(0), "nothing forgotten yet");
    let lib = Library::in_home(&fx.home).with_workspace(&fx.ws);
    let mut total = 0u64;
    let mut expect = |dir: &Path, why: Trigger, what: &str| {
        let (n, last) = epoch_at(dir);
        assert_eq!(last, why.as_str(), "{what}");
        let now = served(&fx.home, &fx.ws).as_u64().unwrap();
        assert!(now > total, "{what}: the served epoch rose ({total} -> {now}, this counter {n})");
        total = now;
    };

    // Forget: a takedown of a source (`delphi sources purge <id>`), and a history record deleted (`delphi history delete`).
    let a = plain(&fx, "a.txt");
    lib.purge(&a).unwrap().expect("the source was there");
    expect(&lib_dir, Trigger::Forget, "a source purged");
    history_record(&fx.ws);
    crate::history_manage::erase(&fx.ws, "home", crate::history_manage::Which::All, "2026-11-20T00:00:00Z").unwrap();
    expect(&ws_d, Trigger::Forget, "history purged");

    // Redaction: a capture's text purged while its record stays (`delphi sources cache purge <id>`).
    let b = fetched(&lib, 1);
    let purged = lib.purge_cache(std::slice::from_ref(&b), None, 1_800_000_000).unwrap();
    assert_eq!(purged.removed.len(), 1, "{:?}", purged.kept);
    expect(&lib_dir, Trigger::Redaction, "a capture's text purged");

    // Retention cut: the text cache evicted over its cap, and provisional notes past `valid_until`.
    let (_c, d) = (fetched(&lib, 2), fetched(&lib, 3));
    assert!(!lib.cap_text_cache(1, &d, 1_800_000_000).is_empty(), "the cache was over its cap");
    expect(&lib_dir, Trigger::RetentionCut, "text evicted");
    assert!(crate::provisional_notes::keep_daemon_fact(&fx.ws, "tide-fact", "The tide turns twice a day.", "2026-11-01T00:00:00Z").unwrap().is_some());
    assert_eq!(crate::provisional_notes::sweep(&fx.ws, "2027-06-01"), 1);
    expect(&ws_d, Trigger::RetentionCut, "a note expired");

    // Made private: a trait added to a workspace item and to a library item, and a task newly holding the private-read mark.
    let h = Handling::of(&fx.ws, &fx.home);
    let before = served(&fx.home, &fx.ws);
    h.operator_set("local/knowledge/harbour.md", Trait::Internal).unwrap();
    assert_eq!(served(&fx.home, &fx.ws), before, "internal alone makes nothing private");
    h.operator_set("local/knowledge/harbour.md", Trait::Personal).unwrap();
    expect(&ws_d, Trigger::MadePrivate, "a workspace item made personal");
    h.operator_set(&handling::source_item(&b), Trait::Confidential).unwrap();
    expect(&lib_dir, Trigger::MadePrivate, "a library source made confidential");
    assert!(crate::private_read::mark(&fx.ws, "m1/t_0001", "e1", 1).unwrap());
    expect(&ws_d, Trigger::MadePrivate, "a task newly marked");
    assert!(!crate::private_read::mark(&fx.ws, "m1/t_0001", "e1", 2).unwrap());
    assert_eq!(served(&fx.home, &fx.ws).as_u64(), Some(total), "an entry read again changes nothing");

    // Read back: the served value is the sum of the two files, with nothing held in memory.
    let (w, l) = (read(&ws_d).unwrap(), read(&lib_dir).unwrap());
    assert_eq!(w + l, total);
}

/// A counter file that cannot be read serves `null` (the app then wipes), and the next raise starts above any count it can have reached.
#[test]
fn spec_138a_ac_23_a_damaged_counter_serves_null_and_the_next_raise_never_goes_back() {
    let fx = Fx::new();
    let d = ws_dir(&fx.ws);
    for _ in 0..3 {
        raise(&d, Trigger::Forget).unwrap();
    }
    assert_eq!(served(&fx.home, &fx.ws), json!(3));
    std::fs::write(d.join(EPOCH_FILE), b"{not json").unwrap();
    assert_eq!(served(&fx.home, &fx.ws), Value::Null);
    let next = raise(&d, Trigger::Redaction).unwrap();
    assert!(next > 1_700_000_000, "{next}");
    assert_eq!(served(&fx.home, &fx.ws), json!(next));
}

/// The library events that raise, and the ones that do not.
#[test]
fn spec_138a_ac_23_library_events_map_to_their_triggers() {
    assert_eq!(library_event("purge", &json!({})), Some(Trigger::Forget));
    assert_eq!(library_event("unvouch_delete", &json!({})), Some(Trigger::Forget));
    assert_eq!(library_event("private_text_removed", &json!({})), Some(Trigger::Redaction));
    assert_eq!(library_event("bodies_removed", &json!({"why": crate::library::claims::TEXT_EVICTED})), Some(Trigger::RetentionCut));
    assert_eq!(library_event("bodies_removed", &json!({"why": crate::library::claims::TEXT_PURGED})), Some(Trigger::Redaction));
    for quiet in ["capture", "claim", "page_built", "source_pinned", "excerpt"] {
        assert_eq!(library_event(quiet, &json!({})), None, "{quiet}");
    }
}

/// §14.2 item 2: the private flag is true for each private kind (the private label, `personal`, `confidential`, `text_held`, a row of a
/// session holding the private-read mark) and false for a public row and for one that is only `internal`.
#[test]
fn spec_138a_ac_23_each_row_carries_the_private_flag_the_daemon_computes() {
    use crate::label::Mark;
    let fx = Fx::new();
    let flag_of = |id: &str| crate::encyclopedia::library_source(&fx.home, &fx.ws, &json!({"id": id}), true).unwrap()["cache_private"].clone();
    for (mark, want) in [(Mark::LibraryPrivate, true), (Mark::Personal, true), (Mark::Confidential, true), (Mark::TextHeld, true), (Mark::Internal, false)] {
        let id = fx.source(&format!("{}.txt", mark.as_str()), "The harbour's own words about its tides.", mark);
        assert_eq!(flag_of(&id), json!(want), "{mark:?}");
    }
    let public = plain(&fx, "public.txt");
    assert_eq!(flag_of(&public), json!(false), "a public row");

    // A finding written in a session one of whose tasks holds the private-read mark is private; one of another session is not.
    for m in ["m1", "m2"] {
        let dir = fx.ws.join(delphi_core::sessions::CURRENT).join(m).join("findings");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f1.md"), format!("---\ntitle: Tide finding {m}\nrole: scout\ntimestamp: 2026-11-10T00:00:00Z\n---\n\nThe tide turns.\n")).unwrap();
    }
    crate::private_read::mark(&fx.ws, "m1/t_0001", "e1", 1).unwrap();
    let role = crate::encyclopedia::memory_role(&fx.home, &fx.ws, &json!({"role": "scout"})).unwrap();
    let by_id = |id: &str| role["findings"].as_array().unwrap().iter().find(|f| f["id"] == id).unwrap_or_else(|| panic!("{role}"))["cache_private"].clone();
    assert_eq!((by_id("m1/f1"), by_id("m2/f1")), (json!(true), json!(false)));
    // The same rows in `changes.since`.
    let changes = crate::encyclopedia::changes_since(&fx.home, &fx.ws, 1_800_000_000, &json!({"time": 0})).unwrap();
    let flags: Vec<(Value, Value)> = changes["findings"].as_array().unwrap().iter().map(|f| (f["id"].clone(), f["cache_private"].clone())).collect();
    assert_eq!(flags, vec![(json!("m1/f1"), json!(true)), (json!("m2/f1"), json!(false))]);

    // A finding made personal by the operator is private whatever its session.
    Handling::of(&fx.ws, &fx.home).operator_set("local/sessions/m2/findings/f1.md", Trait::Personal).unwrap();
    let role = crate::encyclopedia::memory_role(&fx.home, &fx.ws, &json!({"role": "scout"})).unwrap();
    assert_eq!(role["findings"].as_array().unwrap().iter().find(|f| f["id"] == "m2/f1").unwrap()["cache_private"], json!(true), "{role}");
}

/// Marks: a session counts as marked by any of its tasks' marks, by its own, or by a record of its that cannot be read; not by another
/// session whose id it begins.
#[test]
fn spec_138a_ac_23_a_session_is_marked_by_its_tasks_and_by_a_record_that_cannot_be_read() {
    let fx = Fx::new();
    crate::private_read::mark(&fx.ws, "m1/t_0002", "e1", 1).unwrap();
    let m = Marks::of(&fx.ws);
    assert!(m.session("m1") && !m.session("m10") && !m.session("m2") && !m.session(""));
    std::fs::write(crate::private_read::dir(&fx.ws).join("m3__t_0001.json"), b"{damaged").unwrap();
    assert!(Marks::of(&fx.ws).session("m3"), "an unreadable record of the session holds it");
}

/// `specs/138a` AC-21 (slice K2): a card of `approval.list` raised by a private-read task is flagged private by the relay's own test
/// (`private_read::task_scope`, as the relay asks of a card); a card of another task is not; and a card with words and no task is held by the session's mark.
#[test]
fn spec_138a_ac_21_approval_cards_of_a_private_read_task_are_flagged() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path();
    crate::private_read::mark(ws, &crate::private_read::task_key("m1", "t_0001"), "e1", 1).unwrap();
    let mut list = serde_json::json!([
        {"approval_id": "ap_1", "task_id": "t_0001", "summary": "K2PRIV-card", "tool": "shell"},
        {"approval_id": "ap_2", "task_id": "t_0002", "summary": "a public card", "tool": "shell"},
        {"approval_id": "ap_3", "summary": "no task named"}
    ]);
    super::flag_list(ws, Some("m1"), &mut list);
    assert_eq!(list[0]["cache_private"], true);
    assert_eq!(list[1]["cache_private"], false);
    assert_eq!(list[2]["cache_private"], true, "no task: the session (m1) holds a mark");
    let mut other = serde_json::json!([{"approval_id": "ap_3", "summary": "no task named"}]);
    super::flag_list(ws, Some("m2"), &mut other);
    assert_eq!(other[0]["cache_private"], false, "a session with no mark");
    // A labelled row is private whoever wrote it.
    let mut labelled = serde_json::json!({"rows": [{"id": "r1", "text": "x", "traits": ["confidential"]}]});
    super::flag_rows(ws, Some("m2"), &mut labelled);
    assert_eq!(labelled["rows"][0]["cache_private"], true);
}

/// Erratum 138a-E2, fix F1: a host recapture that replaces a source's text raises the library's counter once; the first capture and a
/// revisit of the same text do not.
#[test]
fn spec_138a_ac_23_a_host_recapture_that_replaces_a_source_raises_the_forget_epoch() {
    let fx = Fx::new();
    let lib_dir = library_dir(&fx.home);
    let lib = Library::in_home(&fx.home).with_workspace(&fx.ws);
    let url = "https://example.org/harbour";
    let handed = |words: &str| crate::library::capture::Handed { id: crate::library::source_id(url), url: Some(url.into()), locator: url.into(), kind: "web".into(), retrieved: "2026-12-14T00:00:00Z".into(), raw: words.as_bytes().to_vec(), media_type: "text/plain".into(), captured_by: "host:t/m".into(), keep: "local_text".into(), ..Default::default() };
    lib.add_handed(&handed("The tide turns twice a day in the bay."), &Budgets::default()).unwrap();
    assert_eq!(epoch_at(&lib_dir).0, 0, "a first capture changes no row an app holds");
    lib.add_handed(&handed("The tide turns twice a day in the bay."), &Budgets::default()).unwrap();
    assert_eq!(epoch_at(&lib_dir).0, 0, "a revisit of the same text changes nothing");
    let s = lib.add_handed(&handed("The tide turns once a day in the bay."), &Budgets::default()).unwrap();
    assert!(matches!(s.outcome, crate::library::Outcome::NewVersion(2)), "{:?}", s.outcome);
    assert_eq!(epoch_at(&lib_dir), (1, Trigger::Replaced.as_str().to_string()), "one raise for the recapture");
    assert_eq!(served(&fx.home, &fx.ws), json!(1));
}

/// Erratum 138a-E2, fix F1: a research record made private after it was written raises the workspace's counter once; a write that leaves
/// it public, or one to a record already private, does not.
#[test]
fn spec_138a_ac_23_a_research_record_made_private_raises_the_forget_epoch_and_an_unrelated_write_does_not() {
    use crate::research_record::{Asker, Begin, Topic};
    let fx = Fx::new();
    let ws_d = ws_dir(&fx.ws);
    let t = Topic::begin(&fx.ws, &Begin { question: "Why do estuary tides lag?", asked_by: Asker::host("host:t/m"), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
    t.host_search("r-1", "web", "estuary tide lag").unwrap();
    assert_eq!(epoch_at(&ws_d).0, 0, "a public record written again changes nothing an app must forget");
    t.private_source("r-1", "private-0123456789abcdef", "internal").unwrap();
    assert_eq!(t.read().unwrap()["private"], true);
    assert_eq!(epoch_at(&ws_d), (1, Trigger::MadePrivate.as_str().to_string()), "made private after capture");
    t.private_source("r-1", "private-fedcba9876543210", "internal").unwrap();
    t.host_search("r-1", "web", "tide gauge").unwrap();
    assert_eq!(epoch_at(&ws_d).0, 1, "already private: no second raise");
    assert_eq!(served(&fx.home, &fx.ws), json!(1));
}

/// Erratum 138a-E2 fix F2 (§14.8 item 13, AC-23): each counter carries a store id, kept by every raise, served beside the epoch. A
/// counter deleted and counted again to the very value an app cached serves another id, so the app's cache is wiped; a damaged
/// counter serves `null` and the raise over it makes a new id.
#[test]
fn spec_138a_ac_23_a_counter_counted_again_from_zero_serves_another_store_id() {
    let fx = Fx::new();
    let (d, l) = (ws_dir(&fx.ws), library_dir(&fx.home));
    assert_eq!(served_store(&fx.home, &fx.ws), json!(":"), "no counter yet: no id");
    for _ in 0..3 {
        raise(&d, Trigger::Forget).unwrap();
    }
    raise(&l, Trigger::Redaction).unwrap();
    let (epoch, store) = (served(&fx.home, &fx.ws), served_store(&fx.home, &fx.ws));
    assert_eq!(epoch, json!(4));
    let (ws_id, lib_id) = store.as_str().unwrap().split_once(':').unwrap();
    assert!(ws_id.len() == 32 && lib_id.len() == 32 && ws_id != lib_id, "{store}");
    raise(&d, Trigger::MadePrivate).unwrap();
    assert_eq!(served_store(&fx.home, &fx.ws), store, "a raise keeps the store's id");

    // The workspace's counter deleted and counted again to the same epoch: the same value, another store.
    std::fs::remove_file(d.join(EPOCH_FILE)).unwrap();
    assert_ne!(served_store(&fx.home, &fx.ws), store, "a deleted counter serves no id");
    for _ in 0..4 {
        raise(&d, Trigger::Forget).unwrap();
    }
    assert_eq!(served(&fx.home, &fx.ws), json!(5), "the value an app cached is reached again");
    let again = served_store(&fx.home, &fx.ws);
    assert_ne!(again, store, "but the store's id differs, so the app wipes");
    assert!(again.as_str().unwrap().ends_with(&format!(":{lib_id}")), "the library's id is untouched: {again}");

    // A counter written before ids were serves an empty id, and its next raise makes one.
    std::fs::write(l.join(EPOCH_FILE), br#"{"epoch":7}"#).unwrap();
    assert!(served_store(&fx.home, &fx.ws).as_str().unwrap().ends_with(':'));
    raise(&l, Trigger::Forget).unwrap();
    let lib_now = served_store(&fx.home, &fx.ws).as_str().unwrap().split_once(':').unwrap().1.to_string();
    assert!(lib_now.len() == 32 && lib_now != lib_id);

    // A damaged counter serves null; the raise over it makes a new id.
    std::fs::write(d.join(EPOCH_FILE), b"{not json").unwrap();
    assert_eq!(served_store(&fx.home, &fx.ws), Value::Null);
    raise(&d, Trigger::Redaction).unwrap();
    let healed = served_store(&fx.home, &fx.ws);
    assert!(healed.is_string() && healed != again, "{healed}");
}
