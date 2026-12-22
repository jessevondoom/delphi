//! A topic's origin (`specs/141` §10, erratum 141-E1): the items a topic's title, slug and question were derived from, and the label
//! they had, kept apart from the page so that a rebuild never loses it.
//!
//! * **Origin record.** Each is a file of its own, `library/topic-origins/<id>.json`, written once (`create_new`) and never overwritten
//!   with a different origin: a new origin (a research record named again, a writer's title, a rebuild from a new origin) is a new
//!   record, and the old one stays, so a copy made under it (a brief, a failed-draft log entry, a kept version of the sidecar) always
//!   resolves to the origin it came from. A record holds no text of the title, slug or question, only their hashes and the ids of the
//!   items, each with its fingerprint.
//! * **Item fingerprint.** For an origin item the fingerprint is the item's *identity*: what the title was derived from (a research
//!   record's id, question and creation time; a claim's id and text; a source's id, type and address; a record's path). It holds no
//!   mark-bearing fact, so the operator lowering a mark leaves it equal and `relabel` may lower the stored label; an item *replaced*
//!   under the same key (a new question under the same research id) has a new fingerprint and gives every mark (item 2).
//! * **Sticky.** [`resolve`] joins the stored label with the label of the items read now, and writes any new mark back as an atomic union
//!   under the topic's lock (§10 item 2). Only [`relabel`] lowers it, and only when every item's fingerprint is the stored one.
//! * **The lock.** One per topic (its `topic_key`, the slug it was created with, kept across renames): `flock` on
//!   `library/topic-origins/locks/<key>.lock`, re-entrant within a thread. A capture of a topic's title, slug, question and origin
//!   record id ([`capture`]), a resolution, a relabel and a rebuild's publish take it.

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
/// The sidecar key of the origin records of the topics a stored page links to by title (hatnote, "See also", `page:` links).
pub const LINKS_KEY: &str = "link_origin_records";
/// The sidecar key of the topic's lock key (the slug it was created with).
pub const TOPIC_KEY: &str = "topic_key";
/// Where every mark came from when a copy names no origin record, or one that does not exist.
pub const NO_ORIGIN: &str = "(no origin record)";
/// Where every mark came from when an origin item was replaced, cannot be read, or changed during the use.
pub const REPLACED: &str = "(origin item replaced or unreadable)";
/// How many times a use is tried again when an origin item changes during it.
const TRIES: usize = 3;
/// The fingerprint of an item a record was made without a workspace to read it in: it never matches, so the record is every mark until
/// a rebuild from a new origin read from a verified snapshot ([`Library::topic_reorigin`]).
const PENDING: &str = "pending";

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

/// A topic's lock, held until dropped. Re-entrant within one thread, so a use that resolves an origin while its topic is locked does
/// not wait on itself.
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

// ---- reading an origin item --------------------------------------------------------------------------------------------------------

/// One read of an origin item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRead {
    /// Its label now and its fingerprint, from one versioned read.
    Read(Label, String),
    /// It cannot be read (gone, no workspace to read it in, a record that does not parse).
    Unreadable,
    /// Its version changed while it was read.
    Changed,
    /// This reader cannot know: it has no workspace to read a research record in. Every mark for the use, and nothing written back.
    NoWorkspace,
}

fn item_fingerprint(lib: &Library, ws: Option<&Path>, item: &str) -> Option<String> {
    if let Some(id) = item.strip_prefix("research/topics/") {
        let rec = crate::research_record::find(ws?, id)?.read().ok()?;
        return Some(research_fp(id, &rec));
    }
    if let Some(id) = item.strip_prefix("claim/") {
        let c = lib.claim(id)?;
        return Some(hash(&["claim", id, c["text"].as_str().unwrap_or("")]));
    }
    if let Some(id) = item.strip_prefix("source/") {
        let m = lib.read_meta(id)?;
        return Some(hash(&["source", id, m["type"].as_str().unwrap_or(""), m["url"].as_str().unwrap_or(""), m["content_hash"].as_str().unwrap_or("")]));
    }
    item.strip_prefix("record/").map(|rel| hash(&["record", rel]))
}

fn research_fp(id: &str, rec: &Value) -> String {
    hash(&["research", id, rec["question"].as_str().unwrap_or(""), &rec["subject"].to_string(), &rec["created"].to_string()])
}

/// Hook for tests: called between an item's label and its second fingerprint read, so a test can replace the item during a use.
pub type DuringRead<'a> = &'a dyn Fn(&str);

/// Read `item` once, versioned: its label and its fingerprint come from the same version of it. A research record is one read of its
/// file; any other item is read between two reads of its fingerprint, and a difference is [`ItemRead::Changed`].
pub fn read_item(lib: &Library, ws: Option<&Path>, item: &str, during: Option<DuringRead<'_>>) -> ItemRead {
    if let Some(id) = item.strip_prefix("research/topics/") {
        let Some(ws) = ws else { return ItemRead::NoWorkspace };
        let Some(rec) = crate::research_record::find(ws, id).and_then(|t| t.read().ok()) else { return ItemRead::Unreadable };
        if let Some(f) = during {
            f(item);
        }
        let label = if rec["private"] != false { Label::none().with(Mark::LibraryPrivate, item) } else { Label::none() };
        let fp = research_fp(id, &rec);
        // The record is read once, so label and fingerprint are of one version; a change after it is caught by the use's own check.
        return ItemRead::Read(label, fp);
    }
    let Some(before) = item_fingerprint(lib, ws, item) else { return ItemRead::Unreadable };
    let labeller = Labeller::new(Some(lib), ws);
    let label = if let Some(id) = item.strip_prefix("claim/") {
        labeller.claim(id).label
    } else if let Some(id) = item.strip_prefix("source/") {
        labeller.source(id).label
    } else if let Some(rel) = item.strip_prefix("record/") {
        labeller.path("", rel).label
    } else {
        return ItemRead::Unreadable;
    };
    if let Some(f) = during {
        f(item);
    }
    match item_fingerprint(lib, ws, item) {
        Some(after) if after == before => ItemRead::Read(label, before),
        Some(_) => ItemRead::Changed,
        None => ItemRead::Unreadable,
    }
}

// ---- the record --------------------------------------------------------------------------------------------------------------------

/// An origin record as stored.
#[derive(Debug, Clone)]
pub struct OriginRecord {
    pub id: String,
    pub topic_key: String,
    /// The items and the fingerprint each had when the record was made.
    pub items: Vec<(String, String)>,
    pub label: Label,
    /// A record whose slug was kept from an earlier origin names it: the slug keeps that origin's label.
    pub slug_from: Option<String>,
    /// Marks no relabel lowers.
    pub floor: Label,
    raw: Value,
}

/// Read the record `id`. `None`: no such record, or one that does not parse.
pub fn read(lib: &Library, id: &str) -> Option<OriginRecord> {
    let v: Value = serde_json::from_slice(&std::fs::read(record_path(lib, id)?).ok()?).ok()?;
    if v["kind"] != KIND || v["id"] != id {
        return None;
    }
    let items = v["items"].as_array()?.iter().map(|i| Some((i["item"].as_str()?.to_string(), i["fingerprint"].as_str()?.to_string()))).collect::<Option<Vec<_>>>()?;
    let label = Label::from_stored_marks(&v["label"])?;
    let floor = if v["floor"].is_null() { Label::none() } else { Label::from_stored_marks(&v["floor"])? };
    Some(OriginRecord { id: id.to_string(), topic_key: v[TOPIC_KEY].as_str().unwrap_or("_").to_string(), items, label, slug_from: v["slug_from"].as_str().map(String::from), floor, raw: v })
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
    /// The items the title, slug and question were derived from: `research/topics/<id>`, `claim/<id>`, `source/<id>`, `record/<path>`.
    pub items: &'a [String],
    /// Marks the new record starts with besides its items' (an earlier origin's, when the title was derived from it too).
    pub base: &'a Label,
    /// Marks no relabel lowers (a topic made before origins were recorded keeps its page's stored label here).
    pub floor: &'a Label,
    pub slug_from: Option<&'a str>,
    pub now: u64,
    /// The workspace the items are read in.
    pub ws: Option<&'a Path>,
    /// The research records, as `(item, record)`, that the title, slug and question were derived from, read once by the caller: the record
    /// is bound to that version (its label joins, and an item whose version now differs gives every mark).
    pub snapshot: &'a [(String, Value)],
}

/// The fingerprint and label of a research record read as `rec`.
pub fn research_snapshot(item: &str, rec: &Value) -> (String, Label) {
    let id = item.strip_prefix("research/topics/").unwrap_or(item);
    let label = if rec["private"] != false { Label::none().with(Mark::LibraryPrivate, item) } else { Label::none() };
    (research_fp(id, rec), label)
}

/// Make a new origin record under the topic's lock and return its id. Each item is read once now: its label joins the record's, and an
/// item that cannot be read, or changes while it is read, gives every mark.
pub fn create(lib: &Library, n: &NewOrigin<'_>) -> Result<String, String> {
    let _g = lock(lib, n.topic_key)?;
    let ws = n.ws;
    let mut label = n.base.clone().join(n.floor);
    let mut items: Vec<Value> = Vec::new();
    let mut seen: Vec<&String> = Vec::new();
    for item in n.items {
        if seen.contains(&item) {
            continue;
        }
        seen.push(item);
        let snap = n.snapshot.iter().find(|(i, _)| i == item).map(|(_, rec)| research_snapshot(item, rec));
        if let Some((_, l)) = &snap {
            label = label.join(l);
        }
        let fp = match read_item(lib, ws, item, None) {
            ItemRead::Read(l, fp) => {
                label = label.join(&l);
                // The text came from the snapshot: the record keeps the snapshot's fingerprint, so a record that is not that version now
                // is replaced at every later use, and no relabel lowers it (no live fingerprint is ever stored in its place).
                match snap.as_ref() {
                    Some((sfp, _)) if *sfp != fp => {
                        label = label.join(&Label::every(REPLACED));
                        sfp.clone()
                    }
                    _ => fp,
                }
            }
            // A record no workspace can be read for: every mark, and no later read adopts a version for this text.
            ItemRead::NoWorkspace => {
                label = label.join(&Label::every(REPLACED));
                PENDING.to_string()
            }
            ItemRead::Unreadable | ItemRead::Changed => {
                label = label.join(&Label::every(REPLACED));
                "unreadable".to_string()
            }
        };
        items.push(json!({"item": item, "fingerprint": fp}));
    }
    std::fs::create_dir_all(dir(lib)).map_err(|e| e.to_string())?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    for attempt in 0..100u32 {
        let id = format!("o-{}", &hash(&[n.topic_key, n.title, n.slug, n.query, &json!(items).to_string(), &n.now.to_string(), &nanos.to_string(), &attempt.to_string()])[..24]);
        let path = dir(lib).join(format!("{id}.json"));
        let v = json!({"kind": KIND, "id": id, TOPIC_KEY: n.topic_key, "title_hash": hash(&[n.title]), "slug_hash": hash(&[n.slug]), "query_hash": hash(&[n.query]), "items": items, "label": label.to_stored("origin"), "floor": n.floor.to_stored("origin"), "slug_from": n.slug_from, "created": n.now});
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

/// The origin label of the record `id`, for one use (§10 items 2 and 3): the stored label joined with the label of its items read now,
/// under the topic's lock; a mark the stored label lacks is written back (an atomic union) before it is returned. An item that cannot
/// be read, or whose fingerprint is not the stored one, gives every mark; an item that changes during the use makes it start again, and
/// after [`TRIES`] it fails closed. No record, or an unknown one: every mark.
pub fn resolve(lib: &Library, ws: Option<&Path>, id: Option<&str>) -> Label {
    resolve_with(lib, ws, id, None)
}

/// [`resolve`] with a hook called during each item's read (tests).
pub fn resolve_with(lib: &Library, ws: Option<&Path>, id: Option<&str>, during: Option<DuringRead<'_>>) -> Label {
    resolve_depth(lib, ws, id, during, 0)
}

fn resolve_depth(lib: &Library, ws: Option<&Path>, id: Option<&str>, during: Option<DuringRead<'_>>, depth: usize) -> Label {
    let Some(id) = id.filter(|i| valid_id(i)) else { return Label::every(NO_ORIGIN) };
    let Some(first) = read(lib, id) else { return Label::every(NO_ORIGIN) };
    if depth > 16 {
        return Label::every(NO_ORIGIN);
    }
    let Ok(_g) = lock(lib, &first.topic_key) else { return Label::every(REPLACED) };
    for _ in 0..TRIES {
        // One snapshot of the record, under the lock.
        let Some(rec) = read(lib, id) else { return Label::every(NO_ORIGIN) };
        let mut now = Label::none();
        let mut changed = false;
        // What this reader cannot know is every mark for this use and is not written back.
        let mut unknown = false;
        let mut seen: Vec<(String, String)> = Vec::new();
        for (item, stored_fp) in &rec.items {
            match read_item(lib, ws, item, during) {
                ItemRead::Read(l, fp) => {
                    if &fp == stored_fp {
                        now = now.join(&l);
                    } else {
                        now = now.join(&Label::every(REPLACED));
                    }
                    seen.push((item.clone(), fp));
                }
                ItemRead::Unreadable => now = now.join(&Label::every(REPLACED)),
                ItemRead::Changed => changed = true,
                ItemRead::NoWorkspace => unknown = true,
            }
        }
        if let Some(from) = &rec.slug_from {
            now = now.join(&resolve_depth(lib, ws, Some(from), during, depth + 1));
        }
        if changed {
            continue;
        }
        let total = rec.label.clone().join(&now);
        if total != rec.label {
            let mut v = rec.raw.clone();
            v["label"] = total.to_stored("origin");
            if let Some(p) = record_path(lib, id) {
                if write_atomic(&p, &v).is_err() {
                    return Label::every(REPLACED);
                }
            }
        }
        // The use's last check: every item read again, still at the version it was read at and carrying no mark the total lacks (a
        // change of label alone, with the same identity, is caught here too); else it starts again.
        let still = seen.iter().all(|(item, fp)| match read_item(lib, ws, item, None) {
            ItemRead::Read(l, f) => &f == fp && total.clone().join(&l) == total,
            _ => false,
        });
        if still {
            return if unknown { total.join(&Label::every(REPLACED)) } else { total };
        }
    }
    Label::every(REPLACED)
}

/// Join `marks` into the stored label of the record `id`, under its topic's lock (an atomic union; nothing is lowered). A record that
/// cannot be read or written is an error.
pub fn raise(lib: &Library, id: &str, marks: &Label) -> Result<(), String> {
    let first = read(lib, id).ok_or_else(|| format!("no origin record `{id}`"))?;
    let _g = lock(lib, &first.topic_key)?;
    let rec = read(lib, id).ok_or_else(|| format!("no origin record `{id}`"))?;
    let total = rec.label.clone().join(marks);
    if total == rec.label {
        return Ok(());
    }
    let mut v = rec.raw.clone();
    v["label"] = total.to_stored("origin");
    write_atomic(&record_path(lib, id).ok_or("no origin record path")?, &v)
}

/// The fingerprint of each of `items` now, as `{item: fingerprint}`; an item that cannot be read has none. Saved with a failed draft so
/// that a replay knows each item is still the version the draft was written from.
pub fn prints(lib: &Library, ws: Option<&Path>, items: &[String]) -> Value {
    let mut m = serde_json::Map::new();
    for item in items {
        if let ItemRead::Read(_, fp) = read_item(lib, ws, item, None) {
            m.insert(item.clone(), json!(fp));
        }
    }
    Value::Object(m)
}

/// The label of `items` read now, each bound to the fingerprint `prints` holds for it: an item with no saved fingerprint, one that is
/// not that version now, or one that cannot be read is every mark.
pub fn items_label_at(lib: &Library, ws: Option<&Path>, items: &[String], prints: &Value) -> Label {
    let mut label = Label::none();
    for item in items {
        match (read_item(lib, ws, item, None), prints[item.as_str()].as_str()) {
            (ItemRead::Read(l, fp), Some(saved)) if fp == saved => label = label.join(&l),
            _ => label = label.join(&Label::every(REPLACED)),
        }
    }
    label
}

/// Is any item of the record `id` replaced (its fingerprint not the stored one) or unreadable? Such an origin can be left only by a
/// rebuild from a new origin ([`Library::topic_reorigin`]).
pub fn replaced(lib: &Library, ws: Option<&Path>, id: &str) -> bool {
    let Some(rec) = read(lib, id) else { return true };
    rec.items.iter().any(|(item, fp)| item_fingerprint(lib, ws, item).as_deref() != Some(fp.as_str()))
}

/// `delphi handling relabel` for origin records (§10 item 2, "Lowering"): the stored label of a record whose every item is read and has
/// its stored fingerprint becomes the label of its items now, so a mark the operator lowered on the item itself is lowered here too. A
/// record with any item replaced or unreadable is left as it is. Returns the records read and the records changed.
pub fn relabel(lib: &Library, ws: Option<&Path>) -> (usize, usize) {
    let Ok(rd) = std::fs::read_dir(dir(lib)) else { return (0, 0) };
    let mut ids: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).map(String::from)).filter(|i| valid_id(i)).collect();
    ids.sort();
    let (mut read_n, mut changed) = (0, 0);
    for id in ids {
        let Some(first) = read(lib, &id) else { continue };
        let Ok(_g) = lock(lib, &first.topic_key) else { continue };
        let Some(rec) = read(lib, &id) else { continue };
        read_n += 1;
        let mut now = rec.floor.clone();
        let mut same = true;
        for (item, stored_fp) in &rec.items {
            match read_item(lib, ws, item, None) {
                ItemRead::Read(l, fp) if &fp == stored_fp => now = now.join(&l),
                _ => same = false,
            }
        }
        if !same || now == rec.label {
            continue;
        }
        let mut v = rec.raw.clone();
        v["label"] = now.to_stored("origin");
        if let Some(p) = record_path(lib, &id) {
            if write_atomic(&p, &v).is_ok() {
                changed += 1;
            }
        }
    }
    (read_n, changed)
}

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
/// Saved with a failed draft, so that a replay classifies the payload again from the items themselves (§10 item 4).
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

/// The label of `items` read now, each once: an item that cannot be read, or changes while it is read, is every mark.
pub fn items_label(lib: &Library, ws: Option<&Path>, items: &[String]) -> Label {
    let mut label = Label::none();
    for item in items {
        match read_item(lib, ws, item, None) {
            ItemRead::Read(l, _) => label = label.join(&l),
            _ => label = label.join(&Label::every(REPLACED)),
        }
    }
    label
}
