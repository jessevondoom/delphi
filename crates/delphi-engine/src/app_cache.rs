//! The daemon's side of the app cache (`specs/138a` §14.2, amendment 138a-A3; slice K1): the **forget epoch** and each row's
//! **private flag**. The cache itself (its file, its wipes, its first draw) is the app's (slice K2); nothing here reads or writes it.
//!
//! * **The forget epoch** (§14.2 item 3). A counter the daemon serves in `observe.state` as `forget_epoch`, raised on every forget,
//!   redaction, retention cut and change of a row to private ([`Trigger`]). When the app's cached epoch is behind, it wipes that
//!   workspace's cache before drawing anything. Two counters are kept, because the rows the app reads live in two places: the
//!   workspace's (`<ws>/local/forget_epoch.json`: history, notes, findings, handling records of workspace items, private-read marks)
//!   and the install's library (`<home>/library/forget_epoch.json`: sources, claims, pages, handling records of library items). The
//!   epoch served is their sum, so it rises when either does and never goes back. A counter file that exists and cannot be read makes
//!   the epoch served `null` ([`served`]): the app then has no epoch to trust and wipes (fail closed). Raising over a damaged file
//!   starts again from the Unix time in seconds, above any count it can have reached.
//! * **The store id** (erratum 138a-E2, §14.8 items 9 and 13, fix F2). Each counter file also holds a random id of the store it counts,
//!   made by the first raise that finds no file, a damaged one or one without an id, and kept by every raise after it. The daemon
//!   serves both ids beside the epoch as `forget_epoch_store` ([`served_store`]); the app wipes when it differs from the cached one. A
//!   counter deleted and counted again from zero therefore never matches an epoch an app cached, even at the same value.
//! * **A raise is locked across processes** (`flock` on a sibling `.lock` file), because the operator's terminal commands
//!   (`delphi sources purge`, `delphi history purge`) raise it from a process other than the daemon: two raises never write the same
//!   value. A raise that cannot be written is reported to the caller's log line only; it never stops the forget itself.
//! * **The private flag** (§14.2 item 2), served on each encyclopedia row as `cache_private` (the row's existing `private` field keeps
//!   its display meaning, a library-private source). A row is private when its label, computed here from the daemon's records
//!   ([`crate::label::Labeller`]), carries `personal`, `confidential`, `text_held` or `library_private` ([`private_label`]), or when it
//!   was written in a session any of whose tasks holds the private-read mark of `specs/103` §4.1 ([`Marks`]). `internal` alone is not
//!   private. A label that cannot be read is every mark, so it is private. Computing the flag reads only.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::label::{Label, Mark};

/// The counter's file name, in `<ws>/local` and in `<home>/library`.
pub const EPOCH_FILE: &str = "forget_epoch.json";

/// What raised the epoch (§14.2 item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// A record or a source is gone: `delphi sources purge <id>` (a takedown), an unvouched bundle source deleted, a history record
    /// purged or deleted.
    Forget,
    /// Text removed while its record stays: a private source's kept text removed, the text cache purged, a claim's text removed.
    Redaction,
    /// Material dropped by age or by a cap: provisional notes past `valid_until`, the text cache evicted over its cap, built pages and
    /// their kept versions evicted over the page cache's share (`evict_pages`; erratum 138a-E2, fix F1).
    RetentionCut,
    /// A row became private: a `personal` or `confidential` trait added, a task newly holding the private-read mark, a relabel that
    /// changed a stored label, a research record made private after it was written (erratum 138a-E2, fix F1).
    MadePrivate,
    /// A captured source replaced by a host's recapture of it (a new version over the old text; erratum 138a-E2, fix F1).
    Replaced,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::Forget => "forget",
            Trigger::Redaction => "redaction",
            Trigger::RetentionCut => "retention_cut",
            Trigger::MadePrivate => "made_private",
            Trigger::Replaced => "replaced",
        }
    }
}

/// The workspace's counter folder.
pub fn ws_dir(ws: &Path) -> PathBuf {
    ws.join("local")
}

/// The library's counter folder (the library's root, `<home>/library`).
pub fn library_dir(home: &Path) -> PathBuf {
    home.join("library")
}

/// The counter kept in `dir`: `Some(0)` when there is none, `None` when one exists and cannot be read.
pub fn read(dir: &Path) -> Option<u64> {
    match std::fs::read(dir.join(EPOCH_FILE)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(0),
        Err(_) => None,
        Ok(b) => serde_json::from_slice::<Value>(&b).ok().and_then(|v| v["epoch"].as_u64()),
    }
}

/// The epoch `observe.state` serves for the workspace `ws` under `home`: the sum of the two counters, or `null` when either cannot be
/// read.
pub fn served(home: &Path, ws: &Path) -> Value {
    match (read(&ws_dir(ws)), read(&library_dir(home))) {
        (Some(a), Some(b)) => json!(a.saturating_add(b)),
        _ => Value::Null,
    }
}

/// The store id kept in `dir` (fix F2): `Some("")` when there is no counter yet or it was written before ids were (the next raise makes
/// one), `None` when the file exists and cannot be read.
pub fn read_store(dir: &Path) -> Option<String> {
    match std::fs::read(dir.join(EPOCH_FILE)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
        Ok(b) => {
            let v = serde_json::from_slice::<Value>(&b).ok()?;
            v["epoch"].as_u64()?;
            Some(v["store"].as_str().filter(|s| store_form(s)).unwrap_or("").to_string())
        }
    }
}

/// A store id: 16 random bytes as 32 lowercase hex digits.
fn store_form(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The store ids `observe.state` serves beside the epoch as `forget_epoch_store` (fix F2): `<workspace's id>:<library's id>`, an id
/// empty where its counter has none yet, or `null` when either counter cannot be read. The app wipes its cache of the workspace when
/// this differs from the one it cached, so a counter that was deleted and counted again is never taken for the one it replaced.
pub fn served_store(home: &Path, ws: &Path) -> Value {
    match (read_store(&ws_dir(ws)), read_store(&library_dir(home))) {
        (Some(a), Some(b)) => json!(format!("{a}:{b}")),
        _ => Value::Null,
    }
}

struct Lock(#[allow(dead_code)] std::fs::File);

fn lock(dir: &Path) -> Result<Lock, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("the forget epoch's folder could not be made: {e}"))?;
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(dir.join("forget_epoch.lock")).map_err(|e| format!("the forget epoch could not be locked: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        // SAFETY: flock on an open descriptor has no other preconditions; the lock is released when `file` is closed on drop.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err("the forget epoch could not be locked".into());
        }
    }
    Ok(Lock(file))
}

/// Raise the counter kept in `dir` by one, for `why`. Returns the new value. Atomic (a sibling file renamed over it) and locked.
pub fn raise(dir: &Path, why: Trigger) -> Result<u64, String> {
    let _g = lock(dir)?;
    let next = match read(dir) {
        Some(n) => n.saturating_add(1),
        // A damaged counter starts again above any count it can have reached, so the epoch served never goes back.
        None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).saturating_add(1),
    };
    // Fix F2: the store's id is kept across raises; a new counter, a damaged one or one written before ids were gets a new one.
    let store = match read_store(dir).filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => crate::bridge::random_hex(16).map_err(|e| format!("the forget epoch's store id could not be made: {e}"))?,
    };
    let body = json!({"epoch": next, "store": store, "last": why.as_str(), "at": delphi_core::time::now_rfc3339()});
    let tmp = dir.join(format!("{EPOCH_FILE}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, body.to_string()).map_err(|e| format!("the forget epoch could not be written: {e}"))?;
    std::fs::rename(&tmp, dir.join(EPOCH_FILE)).map_err(|e| format!("the forget epoch could not be written: {e}"))?;
    Ok(next)
}

/// [`raise`], for a caller that must not fail because of it: a failure goes to the error log and the caller goes on.
pub fn raise_or_log(dir: &Path, why: Trigger) {
    if let Err(e) = raise(dir, why) {
        delphi_core::elog::error("app_cache", "forget_epoch_not_raised", &e, json!({"trigger": why.as_str()}));
    }
}

/// The library's own log events that raise the epoch, and as what. `bodies_removed` is a retention cut when the cache evicted the
/// text and a redaction when the operator purged it.
pub fn library_event(event: &str, data: &Value) -> Option<Trigger> {
    match event {
        "purge" | "unvouch_delete" => Some(Trigger::Forget),
        "private_text_removed" | "cache_purged" | "claim_text_removed" => Some(Trigger::Redaction),
        "bodies_removed" if data["why"] == crate::library::claims::TEXT_EVICTED => Some(Trigger::RetentionCut),
        "bodies_removed" => Some(Trigger::Redaction),
        _ => None,
    }
}

/// The marks of §14.2 item 2 that make a row private. `internal` is not one of them.
pub const PRIVATE_MARKS: [Mark; 4] = [Mark::Personal, Mark::Confidential, Mark::TextHeld, Mark::LibraryPrivate];

/// Does this label make its row private?
pub fn private_label(label: &Label) -> bool {
    PRIVATE_MARKS.iter().any(|m| label.has(*m))
}

/// The private-read marks of a workspace, read once for one reply: the keys that are marked, and the record files that cannot be read
/// (by file name, since their key cannot be read either).
pub struct Marks {
    keys: Vec<String>,
    unreadable: Vec<String>,
}

impl Marks {
    pub fn of(ws: &Path) -> Marks {
        let mut keys = Vec::new();
        let mut unreadable = Vec::new();
        for e in std::fs::read_dir(crate::private_read::dir(ws)).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            if stem == "counter" || p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let key = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["key"].as_str().map(str::to_string));
            match key {
                Some(k) => {
                    if crate::private_read::state(ws, &k) != crate::private_read::State::Unmarked {
                        keys.push(k);
                    }
                }
                None => unreadable.push(stem),
            }
        }
        Marks { keys, unreadable }
    }

    /// Was a row of session `mission` written by a task or a session holding the mark? Any marked task of the session counts, since a
    /// row does not always say which task wrote it; an unreadable record whose file name could be the session's counts too.
    pub fn session(&self, mission: &str) -> bool {
        if mission.is_empty() {
            return false;
        }
        let file = mission.replace('/', "__").replace(':', "_");
        self.keys.iter().any(|k| k == mission || k.strip_prefix(mission).is_some_and(|r| r.starts_with('/'))) || self.unreadable.iter().any(|u| u == &file || u.starts_with(&format!("{file}__")))
    }
}

/// The flag a row is served with: private by its label or by who wrote it.
pub fn flag(label: &Label, marks: &Marks, mission: Option<&str>) -> bool {
    private_label(label) || mission.is_some_and(|m| marks.session(m))
}

/// String fields that name, count, time or route a row, never words a task, an agent or the operator wrote (§14.2 item 2; slice K2, for the
/// narrator-scope reads the app caches). Any other string field, or array holding a string, is words. The app's cache keeps the same list
/// (`app/src-tauri/src/cache.rs`, `STRUCT_KEYS`; its tests compare the two): an object with words and no flag is private there.
pub const STRUCT_KEYS: &[&str] = &[
    "id", "task_id", "approval_id", "mission_id", "mission", "session", "role", "agent", "state", "status", "kind", "type", "flow", "model",
    "model_id", "endpoint", "endpoint_id", "family", "tier", "default_tier", "requested_tier", "model_tier", "phase", "tool", "timestamp", "at",
    "since", "created", "updated", "time", "by", "from", "to", "source", "target", "pool_slot", "parent", "sha", "hash", "payload_blake3",
    "output_blake3", "resolution", "mode", "scope", "version", "branch", "merge", "trace_id", "span_id", "parent_span_id", "access_path",
    "enabled_agents", "interactive_agents", "forbidden_agents", "tasks", "task", "after", "attempts", "bundle_agent", "default_view",
    "pace_mode", "forget_epoch_store",
];

/// The narrator-scope reads the app caches whose rows are flagged here (§14.2 item 2; slice K2).
pub const FLAGGED_READS: &[&str] = &["observe.state", "observe.snapshot", "approval.list", "session.snapshot", "app.owed_list", "usage.get"];

fn words(k: &str, v: &Value) -> bool {
    !STRUCT_KEYS.contains(&k) && (v.is_string() || v.as_array().is_some_and(|a| a.iter().any(Value::is_string)))
}

/// Does a row carry a label that makes it private (a `personal`, `confidential` or `text_held` trait, or a `private` label)?
fn labelled(m: &serde_json::Map<String, Value>) -> bool {
    const WORDS: [&str; 5] = ["private", "personal", "confidential", "text_held", "library_private"];
    let has = |v: &Value| v.as_str().is_some_and(|s| WORDS.contains(&s)) || v.as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|s| WORDS.contains(&s))));
    ["label", "labels", "traits", "marks"].iter().any(|k| m.get(*k).is_some_and(has))
}

/// Flag the rows of a narrator-scope reply the app caches (§14.2 item 2; slice K2): every object below the top with words, or naming a
/// task or a card, gets
/// `cache_private`, true when its text came from a task (or session) holding the private-read mark of `specs/103` §4.1 (by the task it or
/// a row around it names, with the task's recorded ancestors and its session, [`crate::private_read::task_scope`], asked under the
/// mission and under any mission as the relay asks of a card), when it names no task and any task of `mission` holds the mark ([`Marks::session`]), or when it
/// carries a private label. A mark record that cannot be read is a mark (fail closed). Non-text fields stay, so the app still draws the
/// structure; a private row's fields below it are not flagged again. The top level's own fields with words are listed in
/// `cache_private_keys` when private, since they belong to no row. Reads only.
pub fn flag_rows(ws: &Path, mission: Option<&str>, reply: &mut Value) {
    let session = match mission {
        Some(m) => Marks::of(ws).session(m),
        None => true,
    };
    let Value::Object(top) = reply else { return };
    let private_keys: Vec<String> = if session { top.iter().filter(|(k, v)| words(k, v)).map(|(k, _)| k.clone()).collect() } else { Vec::new() };
    for (k, v) in top.iter_mut() {
        walk(ws, mission, session, v, None, k == "tasks");
    }
    top.insert("cache_private_keys".into(), json!(private_keys));
}

/// Flag an array reply (`approval.list`): each card is a row.
pub fn flag_list(ws: &Path, mission: Option<&str>, reply: &mut Value) {
    let session = mission.map(|m| Marks::of(ws).session(m)).unwrap_or(true);
    walk(ws, mission, session, reply, None, false);
}

fn walk(ws: &Path, mission: Option<&str>, session: bool, v: &mut Value, task: Option<String>, task_map: bool) {
    match v {
        Value::Object(m) => {
            let task = m.get("task_id").and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_string).or(task);
            // A row with words, or one that names a task or a card (its ids are a private row's daemon ids when it is private).
            if m.iter().any(|(k, x)| words(k, x)) || m.contains_key("task_id") || m.contains_key("approval_id") {
                // The task's mark under this mission and, as a card that names no mission is asked on the relay, under any mission.
                let held = |mission: Option<&str>, t: &str| !crate::private_read::stream_text_can_go(&crate::private_read::task_scope(ws, mission, t).state);
                let by_task = match &task {
                    Some(t) => held(mission, t) || held(None, t),
                    None => session,
                };
                let private = labelled(m) || by_task;
                m.insert("cache_private".into(), json!(private));
                if private {
                    return;
                }
            }
            for (k, x) in m.iter_mut() {
                // The entries of a map of tasks are named by their task id.
                let t = if task_map { Some(k.clone()) } else { task.clone() };
                walk(ws, mission, session, x, t, k == "tasks" && x.is_object());
            }
        }
        Value::Array(a) => {
            for x in a {
                walk(ws, mission, session, x, task.clone(), false);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "app_cache_tests.rs"]
mod tests;
