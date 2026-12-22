//! A topic's origin (`specs/141` §10, as erratum 141-E2, §11, replaces its checks): the items a topic's title, slug and question were
//! made from, the labels captured for them, and the other origin records they depend on, kept apart from the page so that a rebuild
//! never loses them.
//!
//! * **Origin record.** A file of its own, `library/topic-origins/<id>.json`, written once (`create_new`). It holds no text of the
//!   title, slug or question, only their hashes; the ids of its items; its stored label, the union of the labels captured for those
//!   items in the read that produced the text (§11 item 1); its **dependencies**, the exact origin record ids of the peer topics whose
//!   text it used and of the record it replaced when any old text is kept (§11 item 2); and `slug_from` for a kept slug (§11 item 5).
//!   A record only ever gains marks ([`union_into`]); nothing else of it changes, and relabel writes a new record (§11 item 3).
//! * **Effective label.** [`resolve`] is the union, over every record reachable through dependencies and `slug_from`, of its stored
//!   label and the current labels of its items, under one lowering epoch: a resolution during which any lowering happened starts again.
//!   A new mark is written back into the resolved record's stored label. A missing or corrupt record, or a cycle, is every mark.
//! * **No versions.** Nothing is fingerprinted or verified later: a label taken with the text can only gain marks.
//! * **Locks.** One per topic (its `topic_key`), `flock` on `library/topic-origins/locks/<key>.lock`; a task holds at most one. A
//!   record's write-back takes only that record's own short lock, which is never held while any other lock is taken.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::label::{Label, Labeller, Mark};
use crate::library::Library;

/// The folder of origin records, under the library's root.
pub const DIR: &str = "topic-origins";
/// What an origin record's `kind` says.
pub const KIND: &str = "topic_origin";
/// The sidecar key that names a topic's current origin record.
pub const SIDE_KEY: &str = "origin_record";
/// The sidecar key that names the origin record the stored page was rendered under, when it differs from the topic's current one (a
/// rebuild from a new origin has not rendered the page again yet): its label joins the page's until the page is rebuilt.
pub const PAGE_KEY: &str = "page_origin_record";
/// The sidecar key of the origin records of the topics a stored page names by title (hatnote, "See also", `page:` links).
pub const LINKS_KEY: &str = "link_origin_records";
/// The topic record's key for the slugs of the topics whose titles its page's writer was shown (`specs/141` §10 item 4).
pub const SHOWN_KEY: &str = "shown_topics";
/// The sidecar key of the topic's lock key (the slug it was created with).
pub const TOPIC_KEY: &str = "topic_key";
/// Where every mark came from when a copy names no origin record, or one that is missing, corrupt or in a cycle.
pub const NO_ORIGIN: &str = "(no origin record)";
/// Where every mark came from when an origin item cannot be read.
pub const UNREADABLE: &str = "(origin item unreadable)";
/// How many times a resolution starts again when a lowering happens during it, before it fails closed.
const TRIES: usize = 40;
/// How deep dependencies are followed before the resolution fails closed.
const MAX_DEPTH: usize = 64;
/// The file of the relabel part of the lowering epoch, in [`DIR`].
const EPOCH_FILE: &str = "lowering-epoch";

fn dir(lib: &Library) -> PathBuf {
    lib.root().join(DIR)
}

fn valid_id(id: &str) -> bool {
    id.len() <= 64 && id.starts_with("o-") && id[2..].chars().all(|c| c.is_ascii_hexdigit())
}

fn record_path(lib: &Library, id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| dir(lib).join(format!("{id}.json")))
}

fn hash(parts: &[&str]) -> String {
    let mut h = blake3::Hasher::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update(&[0]);
    }
    h.finalize().to_hex()[..32].to_string()
}

// ---- the lock ----------------------------------------------------------------------------------------------------------------------

thread_local! {
    static HELD: RefCell<HashMap<String, (usize, Option<std::fs::File>)>> = RefCell::new(HashMap::new());
}

/// A topic's lock, held until dropped. Re-entrant within one thread for the same topic; a thread that holds one topic's lock is
/// refused another's (`specs/141` §11 item 6).
#[derive(Debug)]
pub struct TopicLock {
    key: String,
}

impl Drop for TopicLock {
    fn drop(&mut self) {
        HELD.with(|h| {
            let mut h = h.borrow_mut();
            if let Some(e) = h.get_mut(&self.key) {
                e.0 -= 1;
                if e.0 == 0 {
                    // Closing the file releases the lock.
                    h.remove(&self.key);
                }
            }
        });
    }
}

fn clean_key(key: &str) -> String {
    let k: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(120).collect();
    if k.is_empty() {
        "_".into()
    } else {
        k
    }
}

/// Take the lock of the topic whose key is `key` (its `topic_key`, else its slug). Blocks until it is free.
pub fn lock(lib: &Library, key: &str) -> Result<TopicLock, String> {
    let key = format!("{}|{}", lib.root().display(), clean_key(key));
    let again = HELD.with(|h| {
        let mut h = h.borrow_mut();
        match h.get_mut(&key) {
            Some(e) => {
                e.0 += 1;
                true
            }
            None => false,
        }
    });
    if again {
        return Ok(TopicLock { key });
    }
    // `specs/141` §11 item 6: a task holds at most one topic lock at a time, so no two tasks can wait on each other's.
    if let Some(other) = HELD.with(|h| h.borrow().keys().find(|k| **k != key).cloned()) {
        return Err(format!("refused: this task already holds the lock of the topic `{}`, and a task holds one topic lock at a time", other.rsplit('|').next().unwrap_or("_")));
    }
    let locks = dir(lib).join("locks");
    std::fs::create_dir_all(&locks).map_err(|e| format!("the topic's lock folder could not be made: {e}"))?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(locks.join(format!("{}.lock", clean_key(key.rsplit('|').next().unwrap_or("_"))))).map_err(|e| format!("the topic could not be locked: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        // SAFETY: flock on an open descriptor has no other preconditions; the lock is released when `file` is closed.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err("the topic could not be locked".into());
        }
    }
    HELD.with(|h| h.borrow_mut().insert(key.clone(), (1, Some(file))));
    Ok(TopicLock { key })
}

/// The lock key of a topic's sidecar: the slug it was created with, else its slug.
pub fn key_of(side: &Value) -> String {
    side[TOPIC_KEY].as_str().or_else(|| side["slug"].as_str()).unwrap_or("_").to_string()
}

// ---- the lowering epoch (§11 item 3) -----------------------------------------------------------------------------------------------

/// The lowering epoch: it advances on every lowering, an item's mark lowered (the library's and the workspace's handling records) or a
/// topic relabelled, and never on a raise; each lowering advances it before and again after the lowered state is written, so a reader
/// that saw any part of a lowering sees a different epoch. A resolution reads it before and after, and starts again if it moved.
/// `None`: one of its files cannot be read as a number, or a lowering is in progress (odd): the caller starts over, and fails closed
/// if it never settles.
pub fn epoch(lib: &Library, ws: Option<&Path>) -> Option<(u64, u64, u64)> {
    let own = crate::handling::read_epoch_file(&dir(lib).join(EPOCH_FILE))?;
    let library = crate::handling::lowering_epoch(&lib.root().join("handling"))?;
    let workspace = match ws {
        Some(w) => crate::handling::lowering_epoch(&crate::handling::dir(w))?,
        None => 0,
    };
    Some((own, library, workspace))
}


/// A pause before a resolution starts over after a lowering in progress.
fn settle_wait() {
    #[cfg(test)]
    ON_SETTLE_WAIT.with(|h| {
        if let Some(f) = h.borrow().as_ref() {
            f()
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(25));
}

#[cfg(test)]
std::thread_local! {
    /// Run each time a resolution starts over because a lowering is in progress or the epoch moved (tests).
    pub(crate) static ON_SETTLE_WAIT: std::cell::RefCell<Option<Box<dyn Fn()>>> = std::cell::RefCell::new(None);
}

/// A short lock of one file under [`DIR`] (a record's write-back, the epoch): never held while another lock is taken.
fn leaf_lock(lib: &Library, name: &str) -> Result<std::fs::File, String> {
    // Apart from the topics' locks, so no topic key can name a leaf lock's file.
    let locks = dir(lib).join("leaf-locks");
    std::fs::create_dir_all(&locks).map_err(|e| e.to_string())?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(locks.join(format!("leaf-{}.lock", clean_key(name)))).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        // SAFETY: flock on an open descriptor has no other preconditions; the lock is released when `file` is closed.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err("the origin record could not be locked".into());
        }
    }
    Ok(file)
}

// ---- reading an origin item --------------------------------------------------------------------------------------------------------

/// One read of an origin item's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRead {
    /// Its label now.
    Read(Label),
    /// It cannot be read (gone, a record that does not parse, an id of no known kind): every mark.
    Unreadable,
    /// This reader has no workspace to read a research record in: every mark for the use, and nothing written back.
    NoWorkspace,
}

/// Hook for tests: called after each item's label is read during a resolution.
pub type DuringRead<'a> = &'a dyn Fn(&str);

/// The label of a research record read as `rec`: the label taken in the same read as its question and subject.
pub fn research_label(item: &str, rec: &Value) -> Label {
    if rec["private"] != false {
        Label::none().with(Mark::LibraryPrivate, item)
    } else {
        Label::none()
    }
}

/// Read `item`'s label now: `research/topics/<id>`, `claim/<id>`, `source/<id>` or `record/<path>`.
pub fn read_item(lib: &Library, ws: Option<&Path>, item: &str) -> ItemRead {
    if let Some(id) = item.strip_prefix("research/topics/") {
        let Some(ws) = ws else { return ItemRead::NoWorkspace };
        return match crate::research_record::find(ws, id).and_then(|t| t.read().ok()) {
            Some(rec) => ItemRead::Read(research_label(item, &rec)),
            None => ItemRead::Unreadable,
        };
    }
    let labeller = Labeller::new(Some(lib), ws);
    if let Some(id) = item.strip_prefix("claim/") {
        if lib.claim(id).is_none() {
            return ItemRead::Unreadable;
        }
        return ItemRead::Read(labeller.claim(id).label);
    }
    if let Some(id) = item.strip_prefix("source/") {
        if lib.read_meta(id).is_none() {
            return ItemRead::Unreadable;
        }
        return ItemRead::Read(labeller.source(id).label);
    }
    if let Some(rel) = item.strip_prefix("record/") {
        return ItemRead::Read(labeller.path("", rel).label);
    }
    ItemRead::Unreadable
}

/// The label of `items` read now: an item that cannot be read is every mark.
pub fn items_label(lib: &Library, ws: Option<&Path>, items: &[String]) -> Label {
    let mut label = Label::none();
    for item in items {
        match read_item(lib, ws, item) {
            ItemRead::Read(l) => label = label.join(&l),
            _ => label = label.join(&Label::every(UNREADABLE)),
        }
    }
    label
}

// ---- the record --------------------------------------------------------------------------------------------------------------------

/// An origin record as stored.
#[derive(Debug, Clone)]
pub struct OriginRecord {
    pub id: String,
    pub topic_key: String,
    pub items: Vec<String>,
    /// The union of the labels captured for its items, and of every mark written back since.
    pub label: Label,
    /// The origin records whose text it used: peer topics' and the one it replaced when old text was kept.
    pub deps: Vec<String>,
    /// The record whose slug it kept (§11 item 5).
    pub slug_from: Option<String>,
    raw: Value,
}

/// Read the record `id`. `None`: no such record, or one that does not parse.
pub fn read(lib: &Library, id: &str) -> Option<OriginRecord> {
    let v: Value = serde_json::from_slice(&std::fs::read(record_path(lib, id)?).ok()?).ok()?;
    if v["kind"] != KIND || v["id"] != id {
        return None;
    }
    // A record of 141-E1 held each item with a fingerprint, and a floor: the item is kept, the floor joins the label.
    let items = v["items"].as_array()?.iter().map(|i| i.as_str().or_else(|| i["item"].as_str()).map(String::from)).collect::<Option<Vec<_>>>()?;
    let mut label = Label::from_stored_marks(&v["label"])?;
    if !v["floor"].is_null() {
        label = label.join(&Label::from_stored_marks(&v["floor"])?);
    }
    // A dependency or a kept slug's record that is not a valid id is a corrupt record, never an edge left out.
    let deps = match &v["deps"] {
        Value::Null => Vec::new(),
        d => d.as_array()?.iter().map(|x| x.as_str().filter(|i| valid_id(i)).map(String::from)).collect::<Option<Vec<_>>>()?,
    };
    let slug_from = match &v["slug_from"] {
        Value::Null => None,
        s => Some(s.as_str().filter(|i| valid_id(i))?.to_string()),
    };
    Some(OriginRecord { id: id.to_string(), topic_key: v[TOPIC_KEY].as_str().unwrap_or("_").to_string(), items, label, deps, slug_from, raw: v })
}

fn write_atomic(path: &Path, v: &Value) -> Result<(), String> {
    let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// What a new origin record is made from.
pub struct NewOrigin<'a> {
    pub topic_key: &'a str,
    pub title: &'a str,
    pub slug: &'a str,
    pub query: &'a str,
    /// The items the title, slug and question were made from: `research/topics/<id>`, `claim/<id>`, `source/<id>`, `record/<path>`.
    pub items: &'a [String],
    /// The labels the caller captured for those items in the read that produced the text (§11 item 1).
    pub captured: &'a Label,
    /// The origin records whose text it used, each read in the same snapshot as that text (§11 item 2).
    pub deps: &'a [String],
    pub slug_from: Option<&'a str>,
    pub now: u64,
    /// The workspace the items are read in, now, besides what was captured (it only adds).
    pub ws: Option<&'a Path>,
}

/// Write a new origin record and return its id. Its stored label is what was captured, joined with its items' labels read now (which
/// only adds; an item that cannot be read, or a research record with no workspace to read it in, is every mark). A dependency must be
/// a published record; one that is not is refused.
pub fn create(lib: &Library, n: &NewOrigin<'_>) -> Result<String, String> {
    let mut items: Vec<String> = Vec::new();
    for i in n.items {
        if !items.contains(i) {
            items.push(i.clone());
        }
    }
    let mut deps: Vec<String> = Vec::new();
    for d in n.deps.iter().chain(n.slug_from.map(String::from).iter()) {
        if read(lib, d).is_none() {
            return Err(format!("the origin record `{d}` a new record depends on is not published"));
        }
        if !deps.contains(d) && Some(d.as_str()) != n.slug_from {
            deps.push(d.clone());
        }
    }
    let label = n.captured.clone().join(&items_label(lib, n.ws, &items));
    std::fs::create_dir_all(dir(lib)).map_err(|e| e.to_string())?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    for attempt in 0..100u32 {
        let id = format!("o-{}", &hash(&[n.topic_key, n.title, n.slug, n.query, &json!(items).to_string(), &json!(deps).to_string(), &n.now.to_string(), &nanos.to_string(), &attempt.to_string()])[..24]);
        let path = dir(lib).join(format!("{id}.json"));
        let v = json!({"kind": KIND, "id": id, TOPIC_KEY: n.topic_key, "title_hash": hash(&[n.title]), "slug_hash": hash(&[n.slug]), "query_hash": hash(&[n.query]), "items": items, "label": label.to_stored("origin"), "deps": deps, "slug_from": n.slug_from, "created": n.now});
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(&serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())?;
                return Ok(id);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free id for the topic's origin record".into())
}

/// Join `marks` into the stored label of the record `id` (an atomic union under the record's own short lock; nothing is lowered).
pub fn union_into(lib: &Library, id: &str, marks: &Label) -> Result<(), String> {
    let path = record_path(lib, id).ok_or("not an origin record id")?;
    let _g = leaf_lock(lib, id)?;
    let rec = read(lib, id).ok_or_else(|| format!("no origin record `{id}`"))?;
    let total = rec.label.clone().join(marks);
    if total.names() == rec.label.names() {
        return Ok(());
    }
    let mut v = rec.raw.clone();
    v["label"] = total.to_stored("origin");
    v.as_object_mut().map(|o| o.remove("floor"));
    write_atomic(&path, &v)
}

// ---- resolving (§11 item 2) --------------------------------------------------------------------------------------------------------

/// The effective origin label of the record `id`, for one use: the union, over every record reachable from it through dependencies
/// and `slug_from`, of its stored label and its items' current labels, under one lowering epoch. A new mark is written back into
/// `id`'s stored label. No record, an unknown, missing, corrupt or cyclic one: every mark. Takes no topic lock.
pub fn resolve(lib: &Library, ws: Option<&Path>, id: Option<&str>) -> Label {
    resolve_with(lib, ws, id, None)
}

/// [`resolve`] with a hook called after each item's label is read (tests).
pub fn resolve_with(lib: &Library, ws: Option<&Path>, id: Option<&str>, during: Option<DuringRead<'_>>) -> Label {
    let Some(id) = id.filter(|i| valid_id(i)) else { return Label::every(NO_ORIGIN) };
    for _ in 0..TRIES {
        let Some(e0) = epoch(lib, ws) else {
            settle_wait();
            continue;
        };
        let mut unknown = false;
        let total = walk(lib, ws, id, during, &mut Vec::new(), &mut Vec::new(), &mut unknown);
        if epoch(lib, ws) != Some(e0) {
            settle_wait();
            continue;
        }
        if let Some(rec) = read(lib, id) {
            if !total.names().iter().all(|m| rec.label.names().contains(m)) && union_into(lib, id, &total).is_err() {
                return Label::every(NO_ORIGIN);
            }
        }
        return if unknown { total.join(&Label::every(UNREADABLE)) } else { total };
    }
    Label::every(NO_ORIGIN)
}

/// The union under `id`. `path` holds the records being walked (a record met again on it is a cycle); `done`, the records walked.
fn walk(lib: &Library, ws: Option<&Path>, id: &str, during: Option<DuringRead<'_>>, path: &mut Vec<String>, done: &mut Vec<String>, unknown: &mut bool) -> Label {
    if path.iter().any(|p| p == id) || path.len() >= MAX_DEPTH {
        return Label::every(NO_ORIGIN);
    }
    if done.iter().any(|d| d == id) {
        return Label::none();
    }
    let Some(rec) = read(lib, id) else { return Label::every(NO_ORIGIN) };
    let mut total = rec.label.clone();
    for item in &rec.items {
        match read_item(lib, ws, item) {
            ItemRead::Read(l) => total = total.join(&l),
            ItemRead::Unreadable => total = total.join(&Label::every(UNREADABLE)),
            ItemRead::NoWorkspace => *unknown = true,
        }
        if let Some(f) = during {
            f(item);
        }
    }
    path.push(id.to_string());
    for d in rec.deps.iter().chain(rec.slug_from.iter()) {
        total = total.join(&walk(lib, ws, d, during, path, done, unknown));
    }
    path.pop();
    done.push(id.to_string());
    total
}

/// The label of a failed draft's payload for a replay (§11 item 4): the labels stored with it, the effective labels of its origin
/// records resolved now and the current labels of its direct items, under one lowering epoch. Stored labels that are missing or not
/// a label, or an origin record id that is not a string: every mark.
pub fn replay_label(lib: &Library, ws: Option<&Path>, stored: &Value, origins: &[Value], items: &[String]) -> Label {
    let Some(base) = Label::from_stored_marks(stored) else { return Label::every(NO_ORIGIN) };
    for _ in 0..TRIES {
        let Some(e0) = epoch(lib, ws) else {
            settle_wait();
            continue;
        };
        let mut total = base.clone();
        for o in origins {
            total = total.join(&match o.as_str() {
                Some(o) => resolve(lib, ws, Some(o)),
                None => Label::every(NO_ORIGIN),
            });
        }
        total = total.join(&items_label(lib, ws, items));
        if epoch(lib, ws) == Some(e0) {
            return total;
        }
        settle_wait();
    }
    Label::every(NO_ORIGIN)
}

// ---- relabel (§11 item 3) ----------------------------------------------------------------------------------------------------------

/// What the operator is shown before `delphi handling relabel --topic`: the topic's title, slug and question, its origin record and
/// that record's effective label and dependencies.
pub fn preview(lib: &Library, slug: &str) -> Result<Value, String> {
    let side = lib.topic_side(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
    let id = side[SIDE_KEY].as_str().map(String::from);
    let label = resolve(lib, lib.workspace(), id.as_deref());
    let rec = id.as_deref().and_then(|i| read(lib, i));
    Ok(json!({
        "slug": slug, "title": side["title"], "question": side["query"], "origin_record": id,
        "label": label.names(), "stored": rec.as_ref().map(|r| r.label.names()),
        "dependencies": rec.as_ref().map(|r| r.deps.clone()).unwrap_or_default(), "slug_from": rec.as_ref().and_then(|r| r.slug_from.clone()),
    }))
}

/// `delphi handling relabel --topic <slug> --record <id> [--drop-dependency <id>]...`: the operator lowers the topic's own stored marks
/// after seeing its title, slug and question. A **new** record is written with the same items and dependencies (less the dropped
/// ones) and an empty stored label, and the topic points at it in one write; the old record is kept and only ever gains marks. Refused
/// when the topic no longer points at `record` (it changed since the preview), or a dropped id is not a dependency. Advances the
/// lowering epoch. Returns the new record's id.
pub fn relabel_topic(lib: &Library, slug: &str, record: &str, drop: &[String]) -> Result<String, String> {
    let side = lib.topic_side(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
    let key = key_of(&side);
    let _g = lock(lib, if key == "_" { slug } else { &key })?;
    let mut side = lib.topic_side(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
    if side[SIDE_KEY].as_str() != Some(record) {
        return Err(format!("refused: the topic `{slug}` now points at the origin record `{}`, not `{record}`; look at the preview again", side[SIDE_KEY].as_str().unwrap_or("(none)")));
    }
    let rec = read(lib, record).ok_or_else(|| format!("the origin record `{record}` cannot be read"))?;
    for d in drop {
        if !rec.deps.contains(d) && rec.slug_from.as_deref() != Some(d.as_str()) {
            return Err(format!("refused: `{d}` is not a dependency of `{record}`"));
        }
    }
    let deps: Vec<String> = rec.deps.iter().filter(|d| !drop.contains(d)).cloned().collect();
    let slug_from = rec.slug_from.as_deref().filter(|s| !drop.iter().any(|d| d == s));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let title = side["title"].as_str().unwrap_or("").to_string();
    let query = side["query"].as_str().unwrap_or("").to_string();
    // The new record's items are read when it is made, so a mark an item still carries is back at once.
    let id = create(lib, &NewOrigin { topic_key: &rec.topic_key, title: &title, slug, query: &query, items: &rec.items, captured: &Label::none(), deps: &deps, slug_from, now, ws: lib.workspace() })?;
    side[SIDE_KEY] = json!(id);
    // A page already rendered stays bound to the record it was rendered under, until it is built again (the red-team read t_0156):
    // the relabel lowers the topic's title, slug and question, not text the page already holds.
    if side[PAGE_KEY].is_null() && lib.topic_file(slug).exists() {
        side[PAGE_KEY] = json!(record);
    }
    // The epoch is odd, under its lock, from before the lowered record is published until after: a reader that overlaps it starts over.
    let lowering = crate::handling::begin_lowering(&dir(lib).join(EPOCH_FILE))?;
    lib.write_topic_side(slug, &side)?;
    lowering.end()?;
    lib.log("topic_origin_relabelled", json!({"slug": slug, "from": record, "to": id, "dropped": drop}));
    Ok(id)
}

// ---- capture -----------------------------------------------------------------------------------------------------------------------

/// One snapshot of a topic for a copy that carries its title away (§10 item 3): title, slug, question and origin record id, read
/// together from the topic's record under its lock, with the origin label resolved for this use.
#[derive(Debug, Clone)]
pub struct Captured {
    pub side: Value,
    pub title: String,
    pub slug: String,
    pub query: String,
    pub origin_record: Option<String>,
    pub origin_label: Label,
}

/// Capture `slug`'s title, slug, question and origin record id from one read of its record, under its lock.
pub fn capture(lib: &Library, slug: &str) -> Result<Captured, String> {
    let side = lib.topic_side(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
    let _g = lock(lib, &key_of(&side))?;
    let side = lib.topic_side(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
    let origin_record = side[SIDE_KEY].as_str().map(String::from);
    let origin_label = resolve(lib, lib.workspace(), origin_record.as_deref());
    Ok(Captured { title: side["title"].as_str().unwrap_or(slug).to_string(), slug: slug.to_string(), query: side["query"].as_str().unwrap_or("").to_string(), origin_record, origin_label, side })
}

/// Was the record `id` made for the title `title`? (A capture's title and origin record id are one pair.)
pub fn title_matches(lib: &Library, id: &str, title: &str) -> bool {
    read(lib, id).is_some_and(|r| r.raw["title_hash"] == hash(&[title]))
}

/// Every item a topic page's brief `g` gives a model, as origin items: its claims, sources, passages, outline spans and evidence packs.
pub fn brief_items(g: &crate::library::page_search::Gathered) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.extend(g.claims.iter().filter_map(|c| c["id"].as_str()).map(|id| format!("claim/{id}")));
    out.extend(g.contradicting.iter().map(|id| format!("claim/{id}")));
    out.extend(g.sources.iter().map(|(id, _, _)| format!("source/{id}")));
    out.extend(g.records.iter().map(|r| format!("record/{}", r.rel_path)));
    out.extend(g.outline.iter().filter_map(|s| s["rel_path"].as_str()).map(|p| format!("record/{p}")));
    out.extend(g.packs.iter().map(|p| format!("record/{p}")));
    out.sort();
    out.dedup();
    out
}

/// The digest of a failed draft's brief manifest (`specs/141` §11 item 4): its direct items, its origin records and its stored labels,
/// in one hash, so a replay can tell a manifest logged whole from one that lost or gained a part.
pub fn manifest_digest<O: serde::Serialize>(items: &[String], origins: &[O], label: &Value) -> String {
    let v = json!({"items": items, "origins": origins, "label": label});
    blake3::hash(v.to_string().as_bytes()).to_hex().to_string()
}
