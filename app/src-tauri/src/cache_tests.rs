//! Spec 138a §14.4 (amendment 138a-A3), slice K2: the app cache's criteria, on the cache itself. The bridge's wiring (the first draw,
//! the wipes on unpair and rotation, the prune on removal) is tested in `bridge.rs` and `lib.rs`.

use super::*;
use serde_json::json;

const WS: &str = "a1b2c3d4e5f6";
const KEY: &str = "00112233aabbccdd";

/// Every file under `dir` (the SQLite file, its `-wal` and `-shm`, the key mark), byte for byte.
fn bytes_under(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(bytes_under(&p));
        } else if let Ok(b) = std::fs::read(&p) {
            out.push((p, b));
        }
    }
    out
}

/// The needles found anywhere under `dir`, with the file each was in.
fn scan(dir: &Path, needles: &[&str]) -> Vec<String> {
    let files = bytes_under(dir);
    needles.iter().flat_map(|n| files.iter().filter(move |(_, b)| b.windows(n.len()).any(|w| w == n.as_bytes())).map(move |(p, _)| format!("{n} in {}", p.display()))).collect()
}

/// A session that read each kind of private row (§14.4 AC-21): `private`, `personal`, `confidential`, `text_held`, and a row written
/// by a task holding the private-read mark (K1 serves each as `cache_private: true`), a row with words and no flag (private under
/// the encyclopedia's policy), and a read of the `private` grant. Returns the needles that must never reach the disk and the ones
/// that must (so the scan is known to see the file).
fn private_session(c: &AppCache) -> (Vec<&'static str>, Vec<&'static str>) {
    let rows = json!([
        {"slug": "pub-page", "title": "K2PUBLIC-title", "cache_private": false},
        {"slug": "K2ID-private", "title": "K2TITLE-private", "body": "K2BODY-private", "cache_private": true, "updated": "2026-12-13T10:00:00Z"},
        {"slug": "K2ID-personal", "title": "K2TITLE-personal", "cache_private": true},
        {"slug": "K2ID-confidential", "title": "K2TITLE-confidential", "cache_private": true},
        {"slug": "K2ID-textheld", "title": "K2TITLE-textheld", "text": "K2BODY-textheld", "cache_private": true},
        {"slug": "K2ID-marktask", "title": "K2TITLE-marktask", "cache_private": true, "role": "scout"},
        {"slug": "K2ID-unflagged", "title": "K2TITLE-unflagged"}
    ]);
    c.put(&view_key("ency", "pages.list", &json!({})), &json!({"pages": rows}));
    c.put(&view_key("ency", "pages.get", &json!({"slug": "K2ID-argslug"})), &json!({"slug": "K2ID-argslug", "title": "K2TITLE-argpage", "body": "K2BODY-argpage", "cache_private": true}));
    c.put(&view_key("ency", "library.claim", &json!({"id": "c1"})), &json!({"claim": {"text": "K2PUBLIC-claim"}, "sources": [{"id": "K2ID-src", "title": "K2TITLE-src", "cache_private": true}], "cache_private": false}));
    c.put(&view_key("private", "history", &json!({})), &json!({"records": [{"id": "K2ID-hist", "text": "K2BODY-history"}]}));
    c.put("read:state", &json!({"forget_epoch": 1, "cache_private_keys": [], "agents": {}, "tasks": {"t1": {"prompt": "K2PUBLIC-prompt", "cache_private": false}}, "approvals": {"ap_x": {"summary": "K2TITLE-flagged-card", "cache_private": true}}}));
    let never = vec![
        "K2ID-private", "K2TITLE-private", "K2BODY-private", "K2ID-personal", "K2TITLE-personal", "K2ID-confidential", "K2TITLE-confidential",
        "K2ID-textheld", "K2TITLE-textheld", "K2BODY-textheld", "K2ID-marktask", "K2TITLE-marktask", "K2ID-unflagged", "K2TITLE-unflagged",
        "K2ID-argslug", "K2TITLE-argpage", "K2BODY-argpage", "K2ID-src", "K2TITLE-src", "K2ID-hist", "K2BODY-history", "K2TITLE-flagged-card",
    ];
    (never, vec!["K2PUBLIC-title", "K2PUBLIC-claim", "K2PUBLIC-prompt"])
}

fn cache_in(root: &Path) -> AppCache {
    let c = AppCache::new(Some(root.to_path_buf()));
    c.select(WS, Some(KEY));
    c
}

#[test]
fn spec_138a_ac_21_a_byte_scan_of_the_cache_folder_finds_no_private_title_body_or_daemon_id() {
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    let (never, always) = private_session(&c);
    let dir = c.folder(WS).unwrap();
    // Before any checkpoint of SQLite's own, and after: the WAL is truncated after every write, but scan it and the file either way.
    let found = scan(&dir, &never);
    assert!(found.is_empty(), "private text or ids on disk: {found:?}");
    assert_eq!(scan(&dir, &always).len(), always.len(), "the scan sees the public rows, so it reads the file");
    assert!(dir.to_string_lossy().ends_with(&format!("{WS}.noindex")), "{}", dir.display());
    assert!(dir.join(format!("{KEY}.sqlite")).exists());
    // The private bodies are in this process's memory: the screen draws them while the app runs.
    let shown = c.get(&view_key("ency", "pages.list", &json!({}))).unwrap();
    assert_eq!(shown["pages"][1]["body"], "K2BODY-private");
    assert_eq!(c.get(&view_key("private", "history", &json!({}))).unwrap()["records"][0]["text"], "K2BODY-history");
    // A placeholder keeps an opaque id, the kind, the time and the author role, and nothing else.
    drop(c);
    let fresh = cache_in(t.path());
    let rows = fresh.get(&view_key("ency", "pages.list", &json!({}))).unwrap();
    let p = rows["pages"][1].as_object().unwrap();
    let mut keys: Vec<&str> = p.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["author_role", "kind", "private_ref", "time"]);
    assert_eq!(p["time"], "2026-12-13T10:00:00Z");
    assert_eq!(rows["pages"][5]["author_role"], "scout");
    assert_eq!(rows["pages"][0]["title"], "K2PUBLIC-title", "a public row is kept in full");
    // The opaque id is salted per cache: the same daemon id in another cache has another opaque id.
    let other = tempfile::tempdir().unwrap();
    let c2 = cache_in(other.path());
    private_session(&c2);
    drop(c2);
    let rows2 = cache_in(other.path()).get(&view_key("ency", "pages.list", &json!({}))).unwrap();
    assert_ne!(rows["pages"][1]["private_ref"], rows2["pages"][1]["private_ref"]);
}

#[test]
fn spec_138a_ac_21_the_file_is_opened_with_secure_delete_and_its_wal_is_truncated_after_each_write() {
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    c.put("read:snapshot", &json!({"events": [{"type": "task.output", "payload": {"text": "K2PUBLIC-old", "cache_private": false}}]}));
    c.put("read:snapshot", &json!({"events": []}));
    let dir = c.folder(WS).unwrap();
    let wal = dir.join(format!("{KEY}.sqlite-wal"));
    assert!(std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0) == 0, "the -wal is cut to nothing after the write");
    assert!(scan(&dir, &["K2PUBLIC-old"]).is_empty(), "a replaced row leaves no copy (secure_delete, truncated WAL)");
    let open = c.open.lock().unwrap();
    let db = &open.as_ref().unwrap().db;
    assert_eq!(db.query_row("PRAGMA secure_delete", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!(db.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).unwrap(), "wal");
}

#[cfg(target_os = "macos")]
#[test]
fn spec_138a_ac_21_the_folder_carries_the_backup_exclusion_mark() {
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    let dir = c.folder(WS).unwrap();
    let out = std::process::Command::new("xattr").arg("-px").arg("com.apple.metadata:com_apple_backup_excludeItem").arg(&dir).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let hex: String = String::from_utf8_lossy(&out.stdout).split_whitespace().collect();
    assert_eq!(hex.to_lowercase(), BACKUP_EXCLUDE.iter().map(|b| format!("{b:02x}")).collect::<String>());
}

#[test]
fn spec_138a_ac_22_a_cold_start_with_no_daemon_draws_from_the_cache_with_private_rows_as_placeholders() {
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    private_session(&c);
    c.put("read:snapshot", &json!({"events": [{"type": "task.output", "seq": 4}]}));
    c.put("read:approvals", &json!([{"approval_id": "ap_1", "payload_blake3": "h1", "cache_private": false}]));
    drop(c);
    // A new process: nothing in memory, the daemon not reachable.
    let c = AppCache::new(Some(t.path().to_path_buf()));
    assert_eq!(c.last().as_deref(), Some(WS), "the workspace shown last");
    c.select(WS, Some(KEY));
    let drawn = c.first_draw(None);
    assert_eq!(drawn["cached"], true);
    assert_eq!(drawn["state"]["tasks"]["t1"]["prompt"], "K2PUBLIC-prompt");
    assert_eq!(drawn["snapshot"]["events"][0]["seq"], 4);
    assert_eq!(drawn["approvals"][0]["approval_id"], "ap_1");
    let card = drawn["state"]["approvals"].as_object().unwrap().values().next().unwrap().clone();
    assert!(card["private_ref"].is_string(), "a flagged row is a placeholder: {}", drawn["state"]);
    let page = c.get(&view_key("ency", "pages.list", &json!({}))).unwrap();
    assert!(page["pages"][1]["private_ref"].is_string() && page["pages"][1].get("title").is_none());
    // A private read is a placeholder as a whole: the bridge says PRIVATE_WORDS for it.
    assert!(c.get(&view_key("private", "history", &json!({}))).unwrap()["private_ref"].is_string());
    // With no cache, nothing to draw; with no key, nothing on disk.
    let none = AppCache::new(Some(t.path().join("empty")));
    none.select(WS, Some(KEY));
    assert_eq!(none.first_draw(None), Value::Null);
    let unpaired = AppCache::new(Some(t.path().join("unpaired")));
    unpaired.select(WS, None);
    unpaired.put("read:state", &json!({"forget_epoch": 1}));
    assert!(!t.path().join("unpaired").join(format!("{WS}.noindex")).exists(), "an unpaired window keeps nothing on disk");
}

#[test]
fn spec_138a_ac_23_a_forget_epoch_that_moved_or_is_null_wipes_the_cache_before_the_first_draw() {
    for served in [json!(2), json!(null), json!(0)] {
        let t = tempfile::tempdir().unwrap();
        let c = cache_in(t.path());
        let (never, _) = private_session(&c);
        c.put("read:snapshot", &json!({"events": [{"payload": {"text": "K2PUBLIC-forgotten"}}]}));
        drop(c);
        let c = AppCache::new(Some(t.path().to_path_buf()));
        c.select(WS, Some(KEY));
        assert!(!c.checked(), "a newly selected cache is not checked until the daemon's epoch is read");
        let drawn = c.first_draw(Some(json!({"forget_epoch": served, "tasks": {}})));
        assert!(c.checked());
        assert_eq!(drawn["cached"], false);
        assert_eq!(drawn["snapshot"], Value::Null, "served {served}: the forgotten view is not drawn");
        assert!(c.get(&view_key("ency", "pages.list", &json!({}))).is_none());
        let dir = c.folder(WS).unwrap();
        let mut needles = never.clone();
        needles.extend(["K2PUBLIC-forgotten", "K2PUBLIC-title", "K2PUBLIC-prompt"]);
        assert!(scan(&dir, &needles).is_empty(), "served {served}: {:?}", scan(&dir, &needles));
    }
    // The same epoch keeps the cache.
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    private_session(&c);
    c.put("read:snapshot", &json!({"events": [{"seq": 9}]}));
    drop(c);
    let c = cache_in(t.path());
    assert_eq!(c.first_draw(Some(json!({"forget_epoch": 1})))["snapshot"]["events"][0]["seq"], 9);
}

/// Erratum 138a-E2 fix F2 (§14.8 item 13, AC-23): a counter deleted and counted again to the very epoch the cache holds serves another
/// store id, and that wipes the cache before the first draw; a `null` id wipes too; the same id keeps it; a cache kept before ids were
/// is wiped once by a daemon that serves one.
#[test]
fn spec_138a_ac_23_a_changed_store_id_at_the_same_epoch_wipes_the_cache_before_the_first_draw() {
    let first = format!("{}:{}", "a".repeat(32), "b".repeat(32));
    let kept = |t: &Path, store: Value| {
        let c = cache_in(t);
        c.first_draw(Some(json!({"forget_epoch": 4, "forget_epoch_store": first, "tasks": {}})));
        c.put("read:snapshot", &json!({"events": [{"seq": 9, "payload": {"text": "F2PUBLIC-kept"}}]}));
        drop(c);
        let c = cache_in(t);
        let drawn = c.first_draw(Some(json!({"forget_epoch": 4, "forget_epoch_store": store, "tasks": {}})));
        (c, drawn)
    };
    for (served, why) in [(json!(format!("{}:{}", "c".repeat(32), "b".repeat(32))), "another workspace store"), (json!(format!(":{}", "b".repeat(32))), "a deleted counter"), (json!(null), "an unreadable counter")] {
        let t = tempfile::tempdir().unwrap();
        let (c, drawn) = kept(t.path(), served);
        assert_eq!(drawn["snapshot"], Value::Null, "{why}: the cache is wiped at the same epoch");
        assert!(scan(&c.folder(WS).unwrap(), &["F2PUBLIC-kept"]).is_empty(), "{why}");
    }
    let t = tempfile::tempdir().unwrap();
    let (_, drawn) = kept(t.path(), json!(first));
    assert_eq!(drawn["snapshot"]["events"][0]["seq"], 9, "the same store and epoch keep the cache");

    // A cache kept against a daemon that served no id, then a daemon that serves one: wiped once, then kept.
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    c.first_draw(Some(json!({"forget_epoch": 4, "tasks": {}})));
    c.put("read:snapshot", &json!({"events": [{"seq": 9}]}));
    drop(c);
    let c = cache_in(t.path());
    assert_eq!(c.first_draw(Some(json!({"forget_epoch": 4, "forget_epoch_store": first, "tasks": {}})))["snapshot"], Value::Null);
    c.put("read:snapshot", &json!({"events": [{"seq": 10}]}));
    drop(c);
    let c = cache_in(t.path());
    assert_eq!(c.first_draw(Some(json!({"forget_epoch": 4, "forget_epoch_store": first, "tasks": {}})))["snapshot"]["events"][0]["seq"], 10);
}

#[test]
fn spec_138a_ac_25_unpair_rotation_and_removal_each_leave_no_cache_folder_for_that_workspace() {
    let t = tempfile::tempdir().unwrap();
    // Unpair.
    let c = cache_in(t.path());
    private_session(&c);
    c.wipe(WS);
    assert!(!c.folder(WS).unwrap().exists());
    assert!(c.get("read:state").is_none());
    assert!(c.memory.lock().unwrap().is_empty(), "the private views in memory go too");
    // Rotation: a cache made for another key is never read; the folder goes before the new key's file is made.
    let c = cache_in(t.path());
    let (never, always) = private_session(&c);
    c.select(WS, Some("ffeeddccbbaa9988"));
    let dir = c.folder(WS).unwrap();
    assert!(!dir.join(format!("{KEY}.sqlite")).exists());
    let mut all = never.clone();
    all.extend(always);
    assert!(scan(&dir, &all).is_empty());
    assert!(c.get("read:state").is_none());
    c.wipe(WS);
    assert!(!dir.exists());
    // Removal: a workspace no longer in the home's list.
    let c = cache_in(t.path());
    private_session(&c);
    c.select("0f0f0f0f0f0f", Some(KEY));
    c.put("read:state", &json!({"forget_epoch": 1}));
    c.prune(&["0f0f0f0f0f0f".to_string()]);
    assert!(!c.folder(WS).unwrap().exists(), "the removed workspace's folder is gone");
    assert!(c.folder("0f0f0f0f0f0f").unwrap().exists(), "a listed workspace's stays");
}

#[test]
fn the_policy_of_each_kind_of_view() {
    for r in ["state", "snapshot", "approvals", "session", "owed", "usage"] {
        assert_eq!(policy(&format!("read:{r}")), Policy::Rows, "{r}");
    }
    assert_eq!(policy("kb:/v1/search?q=x"), Policy::Public);
    assert_eq!(policy("ency:pages.links:{\"slug\":\"x\"}"), Policy::Public);
    assert_eq!(policy("ency:pages.get:{\"slug\":\"x\"}"), Policy::PerRow);
    for r in PRIVATE_READS {
        assert_eq!(policy(&view_key("private", r, &json!({}))), Policy::Private);
    }
    assert_eq!(view_key("ency", "pages.list", &json!({})), "ency:pages.list");
    assert_eq!(view_key("ency", "pages.get", &json!({"slug": "a"})), "ency:pages.get:{\"slug\":\"a\"}");
}

#[test]
fn spec_138a_ac_24_a3_an_act_on_a_cached_row_whose_daemon_hash_changed_is_refused_and_the_row_redrawn() {
    const H1: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    c.put("read:state", &json!({"forget_epoch": 1}));
    c.put("read:approvals", &json!([{"approval_id": "ap_1", "payload_blake3": H1, "timeout_secs": 60, "cache_private": false}]));
    drop(c);
    // The next start draws the card as the cache holds it.
    let c = cache_in(t.path());
    let drawn = c.first_draw(None);
    assert_eq!(drawn["approvals"][0]["payload_blake3"], H1);
    // The daemon changed the card meanwhile: the act's nonce is issued only after the daemon is read again, and it is not.
    let live = json!([{"approval_id": "ap_1", "payload_blake3": H2, "timeout_secs": 60, "cache_private": false}]);
    let nonces = crate::nonce::Nonces::new();
    let refused = crate::nonce::issue_for(&nonces, &json!({"id": "ap_1", "hash": H1}), false, |_| Ok(live.clone()), &std::time::Instant::now);
    assert!(refused.as_ref().is_err_and(|e| e.contains("changed")), "{refused:?}");
    // The answer built on what was drawn then carries no nonce, so the bridge refuses it and asks the daemon nothing.
    let bound = crate::nonce::answer_bound(&json!({"approval_id": "ap_1", "payload_blake3": H1}));
    assert_eq!(nonces.take(None, &bound, std::time::Instant::now()), Err(crate::nonce::Refused::Missing));
    // The window reads the cards again; the cache keeps the daemon's version, so the row is redrawn with the new hash.
    c.put("read:approvals", &live);
    assert_eq!(c.get("read:approvals").unwrap()[0]["payload_blake3"], H2);
    // No act reads the cache: the lists an act is checked against are the daemon's own reads.
    let lib = include_str!("lib.rs");
    let read_list = lib.split("fn read_list(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
    assert!(!read_list.contains("kept(") && !read_list.contains("cache"), "{read_list}");
    let issue = lib.split("fn issue_nonce(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
    assert!(!issue.contains("kept(") && !issue.contains("cache"), "{issue}");
}

/// The daemon's list of the string fields that are no words is the cache's: the two judge a row by the same fields.
#[test]
fn spec_138a_ac_21_the_cache_and_the_daemon_judge_words_by_the_same_fields() {
    let daemon = include_str!("../../../crates/delphi-engine/src/app_cache.rs");
    let list = |src: &str| -> Vec<String> {
        let body = src.split("pub const STRUCT_KEYS: &[&str] = &[").nth(1).and_then(|r| r.split("];").next()).expect("STRUCT_KEYS");
        body.split(',').map(|x| x.trim().trim_matches('"').to_string()).filter(|x| !x.is_empty()).collect()
    };
    assert_eq!(list(daemon), STRUCT_KEYS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(list(include_str!("cache.rs")), list(daemon));
}

/// `specs/138a` AC-21 for the narrator-scope reads (slice K2, after the architect's read of #1205): a private-read task's prompt and
/// output, an approval summary it raised and its events' text, as the daemon flags them, leave none of their text or daemon ids on disk;
/// the rows keep their structure for a cold start (AC-22); and a reply from a daemon with no flags keeps no words at all (fail closed).
#[test]
fn spec_138a_ac_21_a_private_read_tasks_prompt_card_and_event_text_never_reach_the_disk() {
    let t = tempfile::tempdir().unwrap();
    let c = cache_in(t.path());
    c.put("read:state", &json!({
        "forget_epoch": 1, "mission_id": "m1", "pace_mode": "frugal",
        "cache_private_keys": ["narrative"],
        "narrative": ["t_0001 started (scout): K2PRIV-narrative"],
        "tasks": {
            "t_0001": {"id": "t_0001", "flow": "scout", "prompt": "K2PRIV-prompt", "output": "K2PRIV-output", "status": "running", "output_blake3": "K2PRIVHASH", "started_ms": 5, "cache_private": true},
            "t_0002": {"id": "t_0002", "flow": "builder", "prompt": "K2PUB-prompt", "status": "done", "cache_private": false}
        },
        "approvals": {"ap_k2": {"role": "scout", "summary": "K2PRIV-summary", "since_ms": 9, "task_id": "t_0001", "cache_private": true}},
        "pending_approvals": {"ap_k2": "K2PRIV-pending", "cache_private": true},
        "agents": {"scout": {"role": "scout", "state": "waiting on you", "task_id": "t_0001", "cache_private": true}}
    }));
    c.put("read:snapshot", &json!({"mission_id": "m1", "cache_private_keys": [], "events": [
        {"type": "task.output", "seq": 3, "task_id": "t_0001", "timestamp": "2026-12-13T10:00:00Z", "payload": {"text": "K2PRIV-event"}, "cache_private": true},
        {"type": "task.created", "seq": 4, "task_id": "t_0002", "payload": {"prompt": "K2PUB-event", "cache_private": false}, "cache_private": false}
    ]}));
    c.put("read:approvals", &json!([
        {"approval_id": "ap_k2", "task_id": "t_0001", "summary": "K2PRIV-card", "tool": "shell", "cache_private": true},
        {"approval_id": "ap_pub", "task_id": "t_0002", "summary": "K2PUB-card", "cache_private": false}
    ]));
    let dir = c.folder(WS).unwrap();
    let never = ["K2PRIV-narrative", "K2PRIV-prompt", "K2PRIV-output", "K2PRIVHASH", "K2PRIV-summary", "K2PRIV-pending", "K2PRIV-event", "K2PRIV-card", "t_0001", "ap_k2"];
    assert!(scan(&dir, &never).is_empty(), "{:?}", scan(&dir, &never));
    let public = ["K2PUB-prompt", "K2PUB-event", "K2PUB-card", "t_0002", "ap_pub"];
    assert_eq!(scan(&dir, &public).len(), public.len(), "the public rows are kept in full");
    // A cold start draws the structure: the private task is a row, with its state and time, under an opaque key.
    drop(c);
    let c = cache_in(t.path());
    let st = c.get("read:state").unwrap();
    let tasks = st["tasks"].as_object().unwrap();
    assert_eq!(tasks.len(), 2);
    let private = tasks.iter().find(|(k, _)| k.as_str() != "t_0002").map(|(_, v)| v).unwrap();
    assert_eq!((private["status"].clone(), private["flow"].clone(), private["started_ms"].clone()), (json!("running"), json!("scout"), json!(5)));
    assert!(private["private_ref"].is_string() && private.get("prompt").is_none());
    assert_eq!(st["approvals"].as_object().unwrap().len(), 1, "the card still counts");
    assert_eq!((st["mission_id"].clone(), st["pace_mode"].clone()), (json!("m1"), json!("frugal")), "unlisted top-level fields stay");
    let ev = c.get("read:snapshot").unwrap();
    assert_eq!((ev["events"][0]["type"].clone(), ev["events"][0]["seq"].clone()), (json!("task.output"), json!(3)));
    // A daemon that flags nothing: no words are kept, at the top or in a row.
    let old = tempfile::tempdir().unwrap();
    let c = cache_in(old.path());
    c.put("read:state", &json!({"forget_epoch": 1, "narrative": ["K2OLD-narrative"], "tasks": {"t_0009": {"id": "t_0009", "prompt": "K2OLD-prompt", "status": "done"}}}));
    c.put("read:approvals", &json!([{"approval_id": "ap_9", "task_id": "t_0009", "payload_blake3": "K2OLDHASH"}]));
    let dir = c.folder(WS).unwrap();
    let old_needles = ["K2OLD-narrative", "K2OLD-prompt", "t_0009", "ap_9", "K2OLDHASH"];
    assert!(scan(&dir, &old_needles).is_empty(), "{:?}", scan(&dir, &old_needles));
}
