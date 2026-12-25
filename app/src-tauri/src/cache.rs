//! The app cache (spec 138a §14.2, amendment 138a-A3; slice K2): what the window last drew, kept so each screen draws at once on the
//! next start, before the daemon answers or while it cannot.
//!
//! * **Where** (item 1). One folder per workspace, `<app data>/cache/<workspace hash>.noindex/` (Spotlight skips a `.noindex` folder;
//!   on macOS it also carries Time Machine's exclusion mark), holding one SQLite file per paired key, `<key id>.sqlite`. The file is
//!   opened with `secure_delete` on, in WAL mode, and checkpointed with `TRUNCATE` after every write, so a replaced or wiped row
//!   leaves no copy in the `-wal`. With no paired key nothing goes to disk.
//! * **What goes on disk** (item 2). Every view the window read, in full, unless it is private ([`Policy`]). A private row keeps on
//!   disk only an opaque id (a keyed hash of the daemon's id under a salt of this cache's own), its kind, its time and its author role
//!   ([`placeholder`]); its body and title stay in this process's memory. The views are keyed on disk by the same keyed hash of the
//!   read and its arguments, so an argument (a page's slug, a source's id) is never written either.
//! * **Wipes** (item 3). The workspace's folder is deleted on unpair, on key rotation (a file made for another key is never read: the
//!   folder goes), on the workspace's removal ([`AppCache::prune`]), and when the daemon's `forget_epoch` is ahead of the cached one,
//!   behind it, or `null` ([`AppCache::put`] of `observe.state`), before anything is drawn from it. The same holds for the ids of the
//!   stores the epoch counts, `forget_epoch_store` (erratum 138a-E2, fix F2): a changed or `null` id wipes, so a counter deleted and
//!   counted again to the cached value is not taken for the one it replaced.
//! * **A view, never a source** (item 5). Nothing here is read to act: the acts read the daemon again (`nonce::issue_for`), so an act
//!   on a stale cached row is refused there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

/// What a private row shows on a screen while the daemon cannot be asked (§14.2 item 4).
pub const PRIVATE_WORDS: &str = "Private: loads when connected";

/// The most views one cache keeps on disk; the oldest go first.
const VIEWS_MAX: i64 = 400;

/// The `private` grant's reads: private as a whole (slice K1's note: the operator's private records carry no per-row flag).
pub const PRIVATE_READS: &[&str] = &["history", "notes", "decision", "export", "handoff", "context"];

/// How a view's rows are judged before it goes to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// The knowledge base and `pages.links`: kept in full, except a row the daemon flags `cache_private: true`.
    Public,
    /// The narrator-scope reads the daemon flags row by row (`observe.state`, `observe.snapshot`, `approval.list`, `session.snapshot`,
    /// `app.owed_list`, `usage.get`): a row flagged `cache_private: true`, or one with words ([`STRUCT_KEYS`]) and no flag, is private; a
    /// private row keeps its non-text fields, its ids hashed. The top level is no row: its fields with words are dropped when the daemon
    /// lists them in `cache_private_keys`, and all of them when it lists nothing (fail closed).
    Rows,
    /// The encyclopedia's reads (K1): a row with a title or a body is kept only when the daemon flags it `cache_private: false`, or a
    /// row around it is; a row with no flag is private (fail closed).
    PerRow,
    /// A read of the `private` grant: memory only, a placeholder on disk.
    Private,
}

/// The policy for a view's key: `<kind>:<read>[:<arguments>]`, as [`view_key`] makes it.
pub fn policy(key: &str) -> Policy {
    let mut parts = key.splitn(3, ':');
    match (parts.next(), parts.next()) {
        (Some("private"), _) => Policy::Private,
        // `pages.links` gives slugs only and carries no flag (K1's note): public metadata.
        (Some("ency"), Some("pages.links")) => Policy::Public,
        (Some("ency"), _) => Policy::PerRow,
        (Some("read"), Some("state" | "snapshot" | "approvals" | "session" | "owed" | "usage")) => Policy::Rows,
        _ => Policy::Public,
    }
}

/// A view's key: its kind (`read`, `ency`, `kb`, `private`), the read, and its arguments as JSON when there are any.
pub fn view_key(kind: &str, read: &str, arg: &Value) -> String {
    match arg {
        Value::Null => format!("{kind}:{read}"),
        Value::Object(m) if m.is_empty() => format!("{kind}:{read}"),
        a => format!("{kind}:{read}:{a}"),
    }
}

/// String fields that name, count, time or route a row, never words: the daemon's list (`crates/delphi-engine/src/app_cache.rs`,
/// `STRUCT_KEYS`), which it flags rows by. Any other string field, or array holding a string, is words.
pub const STRUCT_KEYS: &[&str] = &[
    "id", "task_id", "approval_id", "mission_id", "mission", "session", "role", "agent", "state", "status", "kind", "type", "flow", "model",
    "model_id", "endpoint", "endpoint_id", "family", "tier", "default_tier", "requested_tier", "model_tier", "phase", "tool", "timestamp", "at",
    "since", "created", "updated", "time", "by", "from", "to", "source", "target", "pool_slot", "parent", "sha", "hash", "payload_blake3",
    "output_blake3", "resolution", "mode", "scope", "version", "branch", "merge", "trace_id", "span_id", "parent_span_id", "access_path",
    "enabled_agents", "interactive_agents", "forbidden_agents", "tasks", "task", "after", "attempts", "bundle_agent", "default_view",
    "pace_mode", "forget_epoch_store",
];

/// The fields of a private row that hold a daemon id or a hash of its text: written only as their opaque id.
const ID_KEYS: &[&str] = &["id", "task_id", "approval_id", "session", "parent", "task", "trace_id", "span_id", "parent_span_id", "sha", "hash", "payload_blake3", "output_blake3"];

fn words(k: &str, v: &Value) -> bool {
    !STRUCT_KEYS.contains(&k) && (v.is_string() || v.as_array().is_some_and(|a| a.iter().any(Value::is_string)))
}

/// A private row of a [`Policy::Rows`] read as it goes to disk: its non-text fields, each id as its opaque id, and the placeholder's
/// own fields. Nested objects and arrays are dropped (they may hold words).
fn row_placeholder(salt: &[u8; 32], kind: &str, row: &Map<String, Value>) -> Value {
    let mut out = placeholder(salt, kind, row).as_object().cloned().unwrap_or_default();
    for (k, v) in row {
        if k == "cache_private" || words(k, v) || v.is_object() || v.is_array() {
            continue;
        }
        let kept = match v.as_str() {
            Some(s) if ID_KEYS.contains(&k.as_str()) => Value::String(opaque(salt, s)),
            _ => v.clone(),
        };
        out.entry(k.clone()).or_insert(kept);
    }
    out.insert("cache_private".into(), Value::Bool(true));
    Value::Object(out)
}

/// Fields that hold a row's words: a row with one of them and no flag is private under [`Policy::PerRow`].
const TEXT_KEYS: &[&str] = &["title", "body", "text", "answer", "question", "record", "summary", "content", "markdown"];

fn first_str<'a>(m: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().filter_map(|k| m.get(*k)).find(|v| v.is_string() || v.is_number())
}

/// A short plain value (a time or a role), cut to 64 characters; anything else is dropped.
fn short(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => Value::String(s.chars().take(64).collect()),
        Some(n @ Value::Number(_)) => n.clone(),
        _ => Value::Null,
    }
}

/// The opaque id of a daemon id: blake3 keyed with this cache's salt, 32 hex digits. The id itself is never written.
pub fn opaque(salt: &[u8; 32], id: &str) -> String {
    blake3::keyed_hash(salt, id.as_bytes()).to_hex()[..32].to_string()
}

/// What a private row keeps on disk (§14.2 item 2): its opaque id, its kind, its time and its author role.
pub fn placeholder(salt: &[u8; 32], kind: &str, row: &Map<String, Value>) -> Value {
    let id = first_str(row, &["id", "slug", "key", "path"]).map(|v| v.to_string()).unwrap_or_else(|| Value::Object(row.clone()).to_string());
    json!({
        "private_ref": opaque(salt, &id),
        "kind": row.get("kind").and_then(Value::as_str).map(|k| k.chars().take(32).collect::<String>()).unwrap_or_else(|| kind.to_string()),
        "time": short(first_str(row, &["updated", "built", "at", "at_ms", "timestamp", "time", "created", "since_ms"])),
        "author_role": short(first_str(row, &["role", "author", "by", "from"])),
    })
}

/// The view as it goes to disk, and whether anything in it was private.
pub fn scrub(salt: &[u8; 32], key: &str, view: &Value) -> (Value, bool) {
    let read = key.split(':').nth(1).unwrap_or(key);
    match policy(key) {
        Policy::Private => {
            let mut m = Map::new();
            m.insert("id".into(), Value::String(key.to_string()));
            m.insert("kind".into(), Value::String(read.to_string()));
            (placeholder(salt, read, &m), true)
        }
        Policy::Rows => {
            let mut private = false;
            let out = match view {
                Value::Object(top) => {
                    // The top level's own words: those the daemon listed, or all of them when it listed nothing.
                    let listed: Option<Vec<&str>> = top.get("cache_private_keys").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect());
                    let mut out = Map::new();
                    for (k, v) in top {
                        if words(k, v) && listed.as_ref().is_none_or(|l| l.contains(&k.as_str())) {
                            private = true;
                            continue;
                        }
                        out.insert(k.clone(), rows(salt, read, v, false, &mut private));
                    }
                    Value::Object(out)
                }
                other => rows(salt, read, other, false, &mut private),
            };
            (out, private)
        }
        p => {
            let mut private = false;
            let out = walk(salt, read, view, p == Policy::PerRow, false, &mut private);
            (out, private)
        }
    }
}

/// [`Policy::Rows`] below the top: a flagged or unflagged-with-words row is private; in a map of rows (every value an object), a private
/// row's key (its daemon id) is written as its opaque id.
fn rows(salt: &[u8; 32], kind: &str, v: &Value, covered: bool, private: &mut bool) -> Value {
    let is_private = |m: &Map<String, Value>| match m.get("cache_private").and_then(Value::as_bool) {
        Some(f) => f,
        // No flag (a daemon from before the flags): a row with words, or naming a task or a card, is private (fail closed).
        None => !covered && (m.iter().any(|(k, x)| words(k, x)) || m.contains_key("task_id") || m.contains_key("approval_id")),
    };
    match v {
        Value::Object(m) => {
            if is_private(m) {
                *private = true;
                return row_placeholder(salt, kind, m);
            }
            let covered = covered || m.get("cache_private").and_then(Value::as_bool) == Some(false);
            let map_of_rows = !m.is_empty() && m.values().all(Value::is_object);
            m.iter()
                .map(|(k, x)| {
                    let shown = rows(salt, kind, x, covered, private);
                    let key = if map_of_rows && shown.get("private_ref").is_some() { opaque(salt, k) } else { k.clone() };
                    (key, shown)
                })
                .collect::<Map<String, Value>>()
                .into()
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| rows(salt, kind, x, covered, private)).collect()),
        other => other.clone(),
    }
}

fn walk(salt: &[u8; 32], kind: &str, v: &Value, per_row: bool, covered: bool, private: &mut bool) -> Value {
    match v {
        Value::Object(m) => {
            let flag = m.get("cache_private").and_then(Value::as_bool);
            let unflagged_words = per_row && !covered && flag.is_none() && TEXT_KEYS.iter().any(|k| m.contains_key(*k));
            if flag == Some(true) || unflagged_words {
                *private = true;
                return placeholder(salt, kind, m);
            }
            let covered = covered || flag == Some(false);
            Value::Object(m.iter().map(|(k, x)| (k.clone(), walk(salt, kind, x, per_row, covered, private))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| walk(salt, kind, x, per_row, covered, private)).collect()),
        other => other.clone(),
    }
}

/// The id a key is known by in the cache's file name: 16 hex digits of the blake3 hash of its public half.
pub fn key_id(public_hex: &str) -> String {
    blake3::hash(public_hex.as_bytes()).to_hex()[..16].to_string()
}

fn valid_ws(ws: &str) -> bool {
    !ws.is_empty() && ws.len() <= 64 && ws.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Time Machine's exclusion mark (`tmutil addexclusion` writes the same bytes): the binary plist of the string `com.apple.backupd`.
#[cfg(target_os = "macos")]
const BACKUP_EXCLUDE: &[u8] = b"bplist00_\x10\x11com.apple.backupd\x08\x00\x00\x00\x00\x00\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x1c";

#[cfg(target_os = "macos")]
fn exclude_from_backup(dir: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let (Ok(path), Ok(name)) = (std::ffi::CString::new(dir.as_os_str().as_bytes()), std::ffi::CString::new("com.apple.metadata:com_apple_backup_excludeItem")) else { return };
    // SAFETY: both strings are NUL-terminated and live across the call; the value is a static byte slice with its length.
    unsafe { libc::setxattr(path.as_ptr(), name.as_ptr(), BACKUP_EXCLUDE.as_ptr().cast(), BACKUP_EXCLUDE.len(), 0, 0) };
}

#[cfg(not(target_os = "macos"))]
fn exclude_from_backup(_: &Path) {}

/// One open cache: a workspace and a key.
struct Open {
    ws: String,
    key: String,
    db: Connection,
    salt: [u8; 32],
}

/// The caches of this app: the one open now, and the private views read in this process, which never go to disk.
pub struct AppCache {
    /// `<app data>/cache`; `None`: nothing is ever written (a bridge in a test, a platform with no data folder).
    root: Option<PathBuf>,
    open: Mutex<Option<Open>>,
    /// Private views (and views that held a private row) in full, by workspace and view key, for the life of the process.
    memory: Mutex<HashMap<(String, String), Value>>,
    /// Whether the open cache's epoch was checked against the daemon's since it was selected.
    checked: Mutex<bool>,
    /// Held from [`AppCache::select`] to the read or write it is for, so another thread cannot point the cache elsewhere in between.
    turn: Mutex<()>,
}

impl AppCache {
    pub fn new(root: Option<PathBuf>) -> AppCache {
        AppCache { root, open: Mutex::new(None), memory: Mutex::new(HashMap::new()), checked: Mutex::new(false), turn: Mutex::new(()) }
    }

    /// One use of the cache, from choosing the workspace to keeping or reading its view.
    pub fn turn(&self) -> std::sync::MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The folder of a workspace's caches.
    pub fn folder(&self, ws: &str) -> Option<PathBuf> {
        Some(self.root.as_ref()?.join(format!("{ws}.noindex")))
    }

    /// The workspace the window showed last, so a start with no daemon to find draws it (an unpaired window has no cache).
    pub fn last(&self) -> Option<String> {
        let s = std::fs::read_to_string(self.root.as_ref()?.join("last")).ok()?;
        Some(s.trim().to_string()).filter(|w| valid_ws(w))
    }

    /// Point the cache at a workspace and key (`None`: no paired key, so memory only). A file made for another key is never read: the
    /// workspace's folder is wiped first (key rotation).
    pub fn select(&self, ws: &str, key: Option<&str>) {
        let mut open = self.open.lock().unwrap();
        if open.as_ref().is_some_and(|o| o.ws == ws && Some(o.key.as_str()) == key) {
            return;
        }
        *open = None;
        *self.checked.lock().unwrap() = false;
        let (Some(key), Some(dir)) = (key, self.folder(ws).filter(|_| valid_ws(ws))) else { return };
        if let Some(root) = &self.root {
            let _ = std::fs::create_dir_all(root);
            let _ = std::fs::write(root.join("last"), ws);
        }
        let made_for = dir.join("key");
        if std::fs::read_to_string(&made_for).ok().is_some_and(|k| k.trim() != key) {
            self.wipe_folder(ws);
        }
        let mut db = open_db(&dir, key).ok();
        // Views kept with no epoch (the daemon served `null`, or none was ever read) cannot be checked: they are never drawn.
        if db.as_ref().is_some_and(|(d, _)| meta(d, "epoch").is_none() && count(d) > 0) {
            drop(db.take());
            self.wipe_folder(ws);
            db = open_db(&dir, key).ok();
        }
        *open = db.map(|(db, salt)| Open { ws: ws.to_string(), key: key.to_string(), db, salt });
        if open.is_some() {
            let _ = std::fs::write(&made_for, key);
        }
    }

    /// Whether the open cache's epoch was checked against the daemon's since it was selected (or there is nothing on disk to check).
    pub fn checked(&self) -> bool {
        *self.checked.lock().unwrap() || self.open.lock().unwrap().is_none()
    }

    /// Keep a view the daemon gave. `observe.state` (`read:state`) first checks its `forget_epoch` against the cached one: one that is
    /// ahead, behind or `null` wipes the workspace's cache, private memory included, before this view is kept. So does a
    /// `forget_epoch_store` that differs from the cached one or is `null` (fix F2); a daemon that serves none is taken as serving `""`.
    pub fn put(&self, key: &str, view: &Value) {
        let mut open = self.open.lock().unwrap();
        if key == "read:state" {
            let served = view.get("forget_epoch").and_then(Value::as_u64);
            let served_store = match view.get("forget_epoch_store") {
                None => Some(String::new()),
                Some(v) => v.as_str().map(str::to_string),
            };
            let cached = open.as_ref().and_then(|o| meta(&o.db, "epoch")).and_then(|e| e.parse::<u64>().ok());
            // A cache written before store ids were has none: it differs from any id served, so it is wiped once (fail closed).
            let cached_store = open.as_ref().map(|o| meta(&o.db, "epoch_store").unwrap_or_default());
            // No epoch yet: every view in the file was read in this process (`select` wipes views kept with none), so it is recorded.
            let fresh = cached.is_none();
            let moved = !fresh && (cached != served || cached_store != served_store);
            if let Some(o) = open.as_ref().filter(|_| served.is_none() || served_store.is_none() || moved) {
                let (ws, key) = (o.ws.clone(), o.key.clone());
                *open = None;
                self.wipe_folder(&ws);
                if let Some(dir) = self.folder(&ws) {
                    *open = open_db(&dir, &key).ok().map(|(db, salt)| Open { ws: ws.clone(), key: key.clone(), db, salt });
                    if open.is_some() {
                        let _ = std::fs::write(dir.join("key"), &key);
                    }
                }
            }
            if let (Some(o), Some(e), Some(store)) = (open.as_ref(), served, served_store) {
                let _ = o.db.execute("INSERT OR REPLACE INTO meta (k, v) VALUES ('epoch', ?1)", params![e.to_string()]);
                let _ = o.db.execute("INSERT OR REPLACE INTO meta (k, v) VALUES ('epoch_store', ?1)", params![store]);
            }
            *self.checked.lock().unwrap() = true;
        }
        let Some(o) = open.as_ref() else { return };
        let (disk, private) = scrub(&o.salt, key, view);
        let mut memory = self.memory.lock().unwrap();
        if private {
            memory.insert((o.ws.clone(), key.to_string()), view.clone());
        } else {
            memory.remove(&(o.ws.clone(), key.to_string()));
        }
        drop(memory);
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let _ = o.db.execute("INSERT OR REPLACE INTO views (k, body, at) VALUES (?1, ?2, ?3)", params![opaque(&o.salt, key), disk.to_string(), at]);
        let _ = o.db.execute("DELETE FROM views WHERE k NOT IN (SELECT k FROM views ORDER BY at DESC LIMIT ?1)", params![VIEWS_MAX]);
        truncate(&o.db);
    }

    /// The view as this process last read it when it held a private row, else as it is on disk (private rows as placeholders).
    pub fn get(&self, key: &str) -> Option<Value> {
        let open = self.open.lock().unwrap();
        let o = open.as_ref()?;
        if let Some(v) = self.memory.lock().unwrap().get(&(o.ws.clone(), key.to_string())) {
            return Some(v.clone());
        }
        let body: Option<String> = o.db.query_row("SELECT body FROM views WHERE k = ?1", params![opaque(&o.salt, key)], |r| r.get(0)).optional().ok().flatten();
        serde_json::from_str(&body?).ok()
    }

    /// What the window draws first (§14.2 item 4): with the daemon's `observe.state` in hand (`live`), its epoch is checked first, so a
    /// row forgotten while the app was closed is wiped before anything is drawn; with no daemon to ask, the cache as it is. `cached`
    /// says the state is the cache's, so the connection popover says "Updating…". `null` when there is nothing to draw.
    pub fn first_draw(&self, live: Option<Value>) -> Value {
        let (state, cached) = match live {
            Some(v) => {
                self.put("read:state", &v);
                (Some(v), false)
            }
            None => (self.get("read:state"), true),
        };
        let Some(state) = state else { return Value::Null };
        json!({ "state": state, "snapshot": self.get("read:snapshot"), "approvals": self.get("read:approvals"), "cached": cached })
    }

    /// Delete a workspace's cache folder and forget its private views (unpair, key rotation, a forget epoch that moved).
    pub fn wipe(&self, ws: &str) {
        let mut open = self.open.lock().unwrap();
        if open.as_ref().is_some_and(|o| o.ws == ws) {
            *open = None;
        }
        self.wipe_folder(ws);
    }

    fn wipe_folder(&self, ws: &str) {
        self.memory.lock().unwrap().retain(|(w, _), _| w != ws);
        if let Some(dir) = self.folder(ws).filter(|_| valid_ws(ws)) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Delete the folders of workspaces no longer in the home's list (a workspace removed). `keep`: the hashes the list holds.
    pub fn prune(&self, keep: &[String]) {
        let Some(root) = &self.root else { return };
        let Ok(dir) = std::fs::read_dir(root) else { return };
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(ws) = name.strip_suffix(".noindex").filter(|w| valid_ws(w) && !keep.iter().any(|k| k == w)) {
                self.wipe(ws);
            }
        }
    }
}

fn meta(db: &Connection, k: &str) -> Option<String> {
    db.query_row("SELECT v FROM meta WHERE k = ?1", params![k], |r| r.get(0)).optional().ok().flatten()
}

fn count(db: &Connection) -> i64 {
    db.query_row("SELECT COUNT(*) FROM views", [], |r| r.get(0)).unwrap_or(0)
}

/// Fold the `-wal` into the file and cut it to nothing, so a replaced row has no copy left there.
fn truncate(db: &Connection) {
    let _ = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
}

/// Open (or make) a workspace's file for a key: the folder made private to this user and marked, `secure_delete` on, WAL mode, and a
/// salt of its own kept in the file.
fn open_db(dir: &Path, key: &str) -> Result<(Connection, [u8; 32]), String> {
    if !key.bytes().all(|b| b.is_ascii_hexdigit()) || key.is_empty() || key.len() > 64 {
        return Err("not a key id".into());
    }
    let made = !dir.exists();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    if made {
        exclude_from_backup(dir);
    }
    let db = Connection::open(dir.join(format!("{key}.sqlite"))).map_err(|e| e.to_string())?;
    db.execute_batch(
        "PRAGMA secure_delete = ON;
         PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS views (k TEXT PRIMARY KEY, body TEXT NOT NULL, at INTEGER NOT NULL);",
    )
    .map_err(|e| e.to_string())?;
    let salt = match meta(&db, "salt").and_then(|s| unhex(&s)) {
        Some(s) => s,
        None => {
            let mut s = [0u8; 32];
            getrandom::fill(&mut s).map_err(|e| e.to_string())?;
            db.execute("INSERT OR REPLACE INTO meta (k, v) VALUES ('salt', ?1)", params![s.iter().map(|b| format!("{b:02x}")).collect::<String>()]).map_err(|e| e.to_string())?;
            s
        }
    };
    Ok((db, salt))
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    if s.len() != 64 {
        return None;
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
