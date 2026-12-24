//! The operator's routing examples (`specs/041` §14 item 4): task texts the operator typed for an agent, so the ranking finds that
//! agent for similar tasks.
//!
//! - **Only the operator writes them.** The one writer is `delphi route examples` at the operator's terminal, which reads the text
//!   at a prompt and refuses inside any agent seat. The daemon has no method that lists, adds or removes an example, no MCP tool
//!   or hook reaches this module, and nothing is ever captured from events: `route.decided` stays text-free (§13 item 2).
//! - **Local only.** One workspace file, `local/route-examples.json`, with the operator's file permissions (0600). It is not
//!   part of a bundle and is not shared by Xenia. A text is embedded only by the local embedder ([`crate::embed::open_default`]
//!   has no hosted model), and no example text is ever written to a log or an error message.
//! - **Ranking only.** The example part of a score moves a candidate up the list; it never reaches dispatch eligibility,
//!   scope, trust or taint (I-1, §4.2). `[routing] examples = false` turns the scoring off and keeps the file.

use crate::agent_registry::{self as ar, Candidate, RegEntry};
use crate::embed::Embedder;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Examples kept per target; adding one more drops the oldest.
pub const PER_TARGET: usize = 20;
/// The longest example text kept, in characters.
pub const MAX_TEXT: usize = 1000;
/// An example part below this counts as none: a word or two in common is not a near duplicate.
pub const FLOOR: f32 = 0.3;
/// How far a full example match moves a score toward 1 (`score + (1 - score) * WEIGHT * part`). Provisional: it only has to
/// lift a near duplicate's target over the agents that merely share its words; the matched comparison of §14 item 6 measures it.
pub const WEIGHT: f32 = 0.6;

/// The most bytes the examples file may hold; a larger file is refused unread, and a write that would pass it is refused.
/// Sized for [`MAX_EXAMPLES`] examples with a local model's vector each (compact JSON, a few KiB per example).
pub const MAX_FILE_BYTES: u64 = 8 << 20;
/// The most examples the file may hold in all (twenty-five full targets).
pub const MAX_EXAMPLES: usize = 500;
/// The hard ceiling for the operator's recovery: a file past the read limits but under this can still be listed by id and
/// target and have examples removed by `delphi route examples`; ranking never reads past [`MAX_FILE_BYTES`].
pub const RECOVERY_MAX_BYTES: u64 = 32 << 20;
/// The longest target, model id and vector the file may hold.
const MAX_TARGET: usize = 300;
const MAX_MODEL: usize = 200;
const MAX_DIM: usize = 4096;

/// Staging copies are named `.route-examples.<unique>.tmp`, one name per transaction.
const STAGING_PREFIX: &str = ".route-examples.";
const STAGING_SUFFIX: &str = ".tmp";

/// Whether `id` has the form [`add`] gives an id (`ex_` and ten lowercase hex digits).
pub fn is_id(id: &str) -> bool {
    id.strip_prefix("ex_").is_some_and(|h| h.len() == 10 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)))
}

/// The examples file of a workspace.
pub fn path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("local/route-examples.json")
}

/// A vector made from an example's text by the local embedder named by `model`.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredVector {
    pub model: String,
    pub v: Vec<f32>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Example {
    pub id: String,
    /// `role:<id>` or `bundle:<bundle>/<agent>`.
    pub target: String,
    pub text: String,
    pub added_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector: Option<StoredVector>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Examples {
    #[serde(default)]
    pub examples: Vec<Example>,
}

// `Debug` is redacted (red-team read t_0213): an example's text never reaches a panic message, an assertion's output or a log
// through `{:?}`. Ids, targets and sizes are shown; texts and vectors are not.
impl std::fmt::Debug for StoredVector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StoredVector {{ model: {:?}, dim: {} }}", self.model, self.v.len())
    }
}

impl std::fmt::Debug for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Example {{ id: {:?}, target: {:?}, text: <redacted>, added_ms: {}, vector: {:?} }}", self.id, self.target, self.added_ms, self.vector)
    }
}

impl std::fmt::Debug for Examples {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Examples").field("examples", &self.examples).finish()
    }
}

/// Check a set against the file's limits, on read and on write: the count, each field's size and form, unique well-formed ids,
/// at most [`PER_TARGET`] per target. Errors name the limit, never a text.
pub fn validate(set: &Examples) -> Result<(), String> {
    let bad = |m: &str| Err(format!("the examples file breaks a limit ({m}); it is not used"));
    if set.examples.len() > MAX_EXAMPLES {
        return bad(&format!("more than {MAX_EXAMPLES} examples"));
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut per: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for e in &set.examples {
        if !is_id(&e.id) || !ids.insert(e.id.as_str()) {
            return bad("an id that is malformed or repeated");
        }
        let target_ok = (e.target.starts_with("role:") || e.target.starts_with("bundle:")) && e.target.len() <= MAX_TARGET && !e.target.chars().any(|c| c.is_control() || c.is_whitespace());
        if !target_ok {
            return bad("a malformed target");
        }
        if e.text.chars().count() > MAX_TEXT || clean(&e.text).ok().as_deref() != Some(e.text.as_str()) {
            return bad("a text that is empty, too long or not one plain line");
        }
        if let Some(v) = &e.vector {
            if v.model.is_empty() || v.model.len() > MAX_MODEL || v.v.is_empty() || v.v.len() > MAX_DIM || !v.v.iter().all(|x| x.is_finite()) {
                return bad("a malformed vector");
            }
        }
        let n = per.entry(e.target.as_str()).or_default();
        *n += 1;
        if *n > PER_TARGET {
            return bad(&format!("more than {PER_TARGET} examples for one target"));
        }
    }
    Ok(())
}

/// The examples file's name inside `local/`.
const FILE: &str = "route-examples.json";
/// The lock's name inside `local/`.
const LOCK: &str = ".route-examples.lock";

fn c_name(n: &str) -> std::ffi::CString {
    std::ffi::CString::new(n).expect("a fixed name has no NUL")
}

fn errno() -> std::io::Error {
    std::io::Error::last_os_error()
}

/// The workspace's `local/` folder, opened once as a descriptor (`O_DIRECTORY | O_NOFOLLOW`) and checked on that descriptor:
/// a folder, owned by this user, writable by no one else. Every later create, open, rename, unlink and sync is relative to
/// this descriptor, so swapping `local/` for a symbolic link after the check changes nothing: the write still lands in the
/// folder that was checked, never outside the workspace (`specs/041` §14 item 4; red-team read t_0208 P0). `create` makes the
/// folder (0700) when it is missing; without it a missing folder is `None`.
fn open_local(ws_dir: &Path, create: bool) -> Result<Option<std::os::fd::OwnedFd>, String> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::OpenOptionsExt;
    let ws = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY).open(ws_dir) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !create => return Ok(None),
        Err(e) => return Err(format!("the workspace folder cannot be opened ({})", e.kind())),
    };
    let name = c_name("local");
    if create {
        // SAFETY: a valid descriptor and a NUL-terminated name; EEXIST is the ordinary case and is checked below by the open.
        if unsafe { libc::mkdirat(ws.as_raw_fd(), name.as_ptr(), 0o700) } != 0 && errno().raw_os_error() != Some(libc::EEXIST) {
            return Err(format!("cannot create the workspace's local folder ({})", errno().kind()));
        }
    }
    // SAFETY: a valid descriptor and a NUL-terminated name; the returned descriptor is owned below.
    let fd = unsafe { libc::openat(ws.as_raw_fd(), name.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 {
        let e = errno();
        return match e.raw_os_error() {
            Some(libc::ENOENT) if !create => Ok(None),
            Some(libc::ELOOP) | Some(libc::ENOTDIR) => Err("the workspace's local folder is a symbolic link or not a folder; the examples are not read or written through it".into()),
            _ => Err(format!("the workspace's local folder cannot be opened ({})", e.kind())),
        };
    }
    // SAFETY: `fd` was just opened and is owned by nothing else.
    let dir = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: fstat on an open descriptor into a zeroed stat buffer.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(dir.as_raw_fd(), &mut st) } != 0 {
        return Err(format!("the workspace's local folder cannot be read ({})", errno().kind()));
    }
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if (st.st_mode as u32) & (libc::S_IFMT as u32) != libc::S_IFDIR as u32 || st.st_uid != me || (st.st_mode as u32) & 0o022 != 0 {
        return Err("the workspace's local folder is not a folder of this user that no one else can write; the examples are not read or written through it".into());
    }
    #[cfg(test)]
    tests_hook::after_check();
    Ok(Some(dir))
}

/// Open `name` inside the checked folder, never following a link.
fn open_at(dir: &std::os::fd::OwnedFd, name: &str, flags: libc::c_int, mode: libc::c_uint) -> std::io::Result<std::fs::File> {
    use std::os::fd::{AsRawFd, FromRawFd};
    let n = c_name(name);
    // SAFETY: a valid descriptor and a NUL-terminated name; the returned descriptor is owned by the File.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), n.as_ptr(), flags | libc::O_NOFOLLOW | libc::O_CLOEXEC, mode) };
    if fd < 0 {
        return Err(errno());
    }
    // SAFETY: `fd` was just opened and is owned by nothing else.
    Ok(unsafe { std::fs::File::from_raw_fd(fd) })
}

fn unlink_at(dir: &std::os::fd::OwnedFd, name: &str) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let n = c_name(name);
    // SAFETY: a valid descriptor and a NUL-terminated name.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), n.as_ptr(), 0) } != 0 {
        return Err(errno());
    }
    Ok(())
}

/// The names in the checked folder, read through a duplicate of its descriptor.
fn names_at(dir: &std::os::fd::OwnedFd) -> Vec<String> {
    use std::os::fd::AsRawFd;
    let mut out = Vec::new();
    // SAFETY: dup of an open descriptor; fdopendir takes ownership of the duplicate, closedir releases it.
    unsafe {
        let d = libc::dup(dir.as_raw_fd());
        if d < 0 {
            return out;
        }
        let dp = libc::fdopendir(d);
        if dp.is_null() {
            libc::close(d);
            return out;
        }
        // fdopendir shares the offset of the duplicate; start at the beginning.
        libc::rewinddir(dp);
        loop {
            let ent = libc::readdir(dp);
            if ent.is_null() {
                break;
            }
            out.push(std::ffi::CStr::from_ptr((*ent).d_name.as_ptr()).to_string_lossy().into_owned());
        }
        libc::closedir(dp);
    }
    out
}

/// The descriptor's file is a regular file of this user with one link and, when `exact` is given, exactly that mode (otherwise
/// no permission for group or others). Checked on the open descriptor, never by path (red-team read t_0213).
fn private_file(f: &std::fs::File, exact: Option<u32>) -> Result<std::fs::Metadata, String> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata().map_err(|e| format!("cannot read the file's status ({})", e.kind()))?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    let mode_ok = match exact {
        Some(x) => m.mode() & 0o777 == x,
        None => m.mode() & 0o077 == 0,
    };
    if !m.is_file() || m.uid() != me || m.nlink() != 1 || !mode_ok {
        return Err("not a private regular file of this user with one link".into());
    }
    Ok(m)
}

/// Read the examples. The file must be a regular file (not a link), owned by this user, with mode 0600 and one link, at most
/// [`MAX_FILE_BYTES`], and within the limits of [`validate`]; anything else is refused rather than read. Errors name the file
/// and the step, never an example's text.
pub fn load(ws_dir: &Path) -> Result<Examples, String> {
    let Some(dir) = open_local(ws_dir, false)? else { return Ok(Examples::default()) };
    load_at(&dir)
}

/// The file's bytes, at most `cap`: `None` when there is no file. Opened without following links and non-blocking (a FIFO cannot
/// stall a search), and checked on the descriptor before any read.
fn read_at(dir: &std::os::fd::OwnedFd, cap: u64) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    let f = match open_at(dir, FILE, libc::O_RDONLY | libc::O_NONBLOCK, 0) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("the examples file cannot be opened (a link is refused) ({})", e.kind())),
    };
    let m = private_file(&f, Some(0o600)).map_err(|e| format!("the examples file is {e} (expected mode 0600); it is not read"))?;
    let over = || format!("the examples file is larger than {cap} bytes; it is not read");
    if m.len() > cap {
        return Err(over());
    }
    let mut b = Vec::new();
    f.take(cap + 1).read_to_end(&mut b).map_err(|e| format!("the examples file cannot be read ({})", e.kind()))?;
    if b.len() as u64 > cap {
        return Err(over());
    }
    Ok(Some(b))
}

fn load_at(dir: &std::os::fd::OwnedFd) -> Result<Examples, String> {
    let Some(b) = read_at(dir, MAX_FILE_BYTES)? else { return Ok(Examples::default()) };
    let set: Examples = serde_json::from_slice(&b).map_err(|_| "the examples file is not readable JSON; nothing was changed".to_string())?;
    validate(&set)?;
    Ok(set)
}

/// What the operator's `delphi route examples` lists.
#[derive(Debug)]
pub enum OperatorView {
    /// Within the limits: every example in full.
    Full(Examples),
    /// Past the read limits (count, size or form) but under [`RECOVERY_MAX_BYTES`]: every entry as a [`Row`], in file order,
    /// none dropped, and why the file is over. Ranking ignores such a file.
    Recovery { rows: Vec<Row>, reason: String },
}

/// One entry of the raw file, as the operator's recovery listing shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// 1-based, in file order.
    pub position: usize,
    /// The first 16 hex digits of the SHA-256 of the entry's exact bytes.
    pub hash: String,
    /// The first 16 hex digits of the SHA-256 of the whole file as listed: the snapshot the selector is bound to.
    pub file_hash: String,
    /// The entry's `id` and `target` when they are strings (shown only; a malformed entry has `None`).
    pub id: Option<String>,
    pub target: Option<String>,
    /// Whether the entry could be read as a value at all; when not, its id is unknown (it may repeat another's).
    pub readable: bool,
}

impl Row {
    /// The selector that names exactly this row of exactly this file: `@<position>:<row hash>:<file hash>`.
    pub fn selector(&self) -> String {
        format!("@{}:{}:{}", self.position, self.hash, self.file_hash)
    }
}

const HASH_HEX: usize = 16;

fn is_hex(h: &str) -> bool {
    h.len() == HASH_HEX && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `s` has the form of a row selector, `@<position>:<16 hex digits>:<16 hex digits>`.
pub fn is_selector(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('@') else { return false };
    let parts: Vec<&str> = rest.split(':').collect();
    matches!(parts.as_slice(), [p, h, f] if !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()) && is_hex(h) && is_hex(f))
}

/// The raw file's entries: the text, and each entry of its top-level `examples` list as its exact byte span. Nothing is parsed
/// into values and written back, so untouched entries and the top level stay byte for byte.
/// A byte span, `start..end`, of one entry in the file's text.
type Span = (usize, usize);

fn raw_spans(b: &[u8]) -> Result<(&str, Vec<Span>), String> {
    #[derive(serde::Deserialize)]
    struct Top<'a> {
        #[serde(borrow)]
        examples: Vec<&'a serde_json::value::RawValue>,
    }
    let text = std::str::from_utf8(b).map_err(|_| "the examples file is not UTF-8; nothing was changed".to_string())?;
    // An object root only: a struct would otherwise also accept a list in its place (`[[...]]`).
    if !text.trim_start().starts_with('{') {
        return Err("the examples file is not a JSON object with one `examples` list; nothing was changed".into());
    }
    let top: Top = serde_json::from_str(text).map_err(|_| "the examples file is not a JSON object with one `examples` list; nothing was changed".to_string())?;
    let base = text.as_ptr() as usize;
    Ok((text, top.examples.iter().map(|r| {
        let start = r.get().as_ptr() as usize - base;
        (start, start + r.get().len())
    }).collect()))
}

fn short_hash(raw: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(raw.as_bytes()).iter().take(HASH_HEX / 2).map(|b| format!("{b:02x}")).collect()
}

fn rows_of(text: &str, spans: &[Span]) -> Vec<Row> {
    let file_hash = short_hash(text);
    spans
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let raw = &text[a..b];
            let parsed: Option<serde_json::Value> = serde_json::from_str(raw).ok();
            let s = |k: &str| parsed.as_ref().and_then(|v| v.get(k)).and_then(|x| x.as_str()).map(String::from);
            Row { position: i + 1, hash: short_hash(raw), file_hash: file_hash.clone(), id: s("id"), target: s("target"), readable: parsed.is_some() }
        })
        .collect()
}

/// The operator's listing: in full when the file is within its limits, otherwise each entry as a [`Row`] (position, a hash of
/// its bytes, id and target), so an over-limit file can still be inspected and trimmed. Read only by `delphi route examples`,
/// never by ranking.
pub fn operator_view(ws_dir: &Path) -> Result<OperatorView, String> {
    let Some(dir) = open_local(ws_dir, false)? else { return Ok(OperatorView::Full(Examples::default())) };
    let reason = match load_at(&dir) {
        Ok(set) => return Ok(OperatorView::Full(set)),
        Err(e) => e,
    };
    let Some(b) = read_at(&dir, RECOVERY_MAX_BYTES)? else { return Ok(OperatorView::Full(Examples::default())) };
    let (text, spans) = raw_spans(&b)?;
    Ok(OperatorView::Recovery { rows: rows_of(text, &spans), reason })
}

/// Remove exactly one entry, named by `selector`: an example id, or `@<position>:<row hash>:<file hash>` from [`operator_view`]. One locked
/// transaction on the raw file up to [`RECOVERY_MAX_BYTES`], so it also trims a file past the read limits. The selector is
/// checked against the file as it is under the lock: an id must name exactly one entry, and every entry must be readable for its
/// id (otherwise a repeat could hide; use the selector); a selector needs the whole file unchanged since the listing and the
/// position to hold an entry with that hash (otherwise the listing is stale). Only that entry's bytes and one
/// separator are cut; every other entry and the top level stay byte for byte.
pub fn operator_remove(ws_dir: &Path, selector: &str) -> Result<Committed<()>, String> {
    let (dir, _lock) = lock_local(ws_dir)?;
    let Some(b) = read_at(&dir, RECOVERY_MAX_BYTES)? else { return Err("no example with that id".into()) };
    let (text, spans) = raw_spans(&b)?;
    let rows = rows_of(text, &spans);
    let k = if is_selector(selector) {
        let parts: Vec<&str> = selector[1..].split(':').collect();
        let (p, h, f) = (parts[0], parts[1], parts[2]);
        let pos: usize = p.parse().map_err(|_| "a malformed position".to_string())?;
        // Bound to the snapshot: the whole file must be as it was listed, so two identical rows can never be confused.
        if short_hash(text) != f {
            return Err("that row selector is stale: the file changed since it was listed; list the examples again".into());
        }
        match rows.get(pos.wrapping_sub(1)) {
            Some(r) if r.hash == h => pos - 1,
            _ => return Err("that row selector is stale: the file changed since it was listed; list the examples again".into()),
        }
    } else if is_id(selector) {
        if rows.iter().any(|r| !r.readable) {
            return Err("an entry of the file cannot be read for its id, so removing by id could miss a repeat; remove by the `@<position>:<row hash>:<file hash>` selector from the listing".into());
        }
        let hits: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.id.as_deref() == Some(selector)).map(|(i, _)| i).collect();
        match hits.as_slice() {
            [] => return Err("no example with that id".into()),
            [i] => *i,
            more => return Err(format!("that id names {} entries; remove one by its `@<position>:<row hash>:<file hash>` selector from the listing", more.len())),
        }
    } else {
        return Err("--remove takes an example id or a row selector `@<position>:<row hash>:<file hash>` from the listing".into());
    };
    // Cut the entry and one separator next to it: up to the next entry, or back to the previous one when it is the last.
    let (a, z) = match (spans.get(k + 1), k.checked_sub(1).and_then(|p| spans.get(p))) {
        (Some(next), _) => (spans[k].0, next.0),
        (None, Some(prev)) => (prev.1, spans[k].1),
        (None, None) => spans[k],
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..a]);
    out.push_str(&text[z..]);
    let durable = write_at(&dir, out.as_bytes(), RECOVERY_MAX_BYTES)?;
    Ok(Committed { value: (), durable })
}

/// What a committed transaction did: its value, and whether the change is known to survive a crash. The file was replaced in
/// either case; `durable` is `Err` when the folder could not be synced after the rename (the change is in place, but a crash
/// right now could lose it). A failure before the rename is an `Err` of [`update`] instead, and nothing was replaced.
#[derive(Debug)]
pub struct Committed<T> {
    pub value: T,
    pub durable: Result<(), String>,
}

/// A staging name no other transaction uses: this process, the time and a counter.
fn staging_name() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{STAGING_PREFIX}{}-{nanos}-{}{STAGING_SUFFIX}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// Remove the staging copies an interrupted transaction left behind. Called under the lock, which every writer holds while its
/// staging copy exists, so any copy found is stale. Only a regular file of this user under a staging name is removed (a link or
/// anything else under such a name is left alone and holds no text of ours); a copy that cannot be removed is an error, and
/// nothing is written.
fn remove_stale_staging(dir: &std::os::fd::OwnedFd) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    for n in names_at(dir) {
        if !(n.starts_with(STAGING_PREFIX) && n.ends_with(STAGING_SUFFIX) && n.len() > STAGING_PREFIX.len() + STAGING_SUFFIX.len()) {
            continue;
        }
        let c = c_name(&n);
        // SAFETY: fstatat on the checked descriptor, a NUL-terminated name and a zeroed buffer; links are not followed.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        #[cfg(test)]
        let injected = tests_hook::fstatat_errno();
        #[cfg(not(test))]
        let injected: Option<i32> = None;
        let rc = match injected {
            Some(_) => -1,
            None => unsafe { libc::fstatat(dir.as_raw_fd(), c.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) },
        };
        if rc != 0 {
            let e = injected.map(std::io::Error::from_raw_os_error).unwrap_or_else(errno);
            if e.raw_os_error() == Some(libc::ENOENT) {
                continue;
            }
            return Err(format!("a staging copy of the examples cannot be checked ({}); nothing was written", e.kind()));
        }
        if (st.st_mode as u32) & (libc::S_IFMT as u32) != libc::S_IFREG as u32 || st.st_uid != me {
            continue;
        }
        unlink_at(dir, &n).map_err(|e| format!("a stale staging copy of the examples could not be removed ({}); nothing was written", e.kind()))?;
    }
    Ok(())
}

/// Write the whole set inside a transaction: limits checked, then [`write_at`].
fn save_at(dir: &std::os::fd::OwnedFd, set: &Examples) -> Result<Result<(), String>, String> {
    validate(set)?;
    let bytes = serde_json::to_vec(set).map_err(|_| "cannot encode the examples".to_string())?;
    write_at(dir, &bytes, MAX_FILE_BYTES)
}

/// Replace the file with `bytes` (at most `cap`), inside a transaction: stale staging removed, a new 0600 file under a unique
/// staging name (opened without following links, its mode set and checked on the open descriptor) renamed over the old one,
/// then the folder synced. On failure the staging copy is removed only if this transaction created it, and a failure to remove
/// it is reported with the error. The inner `Err` is "replaced, durability unconfirmed".
fn write_at(dir: &std::os::fd::OwnedFd, bytes: &[u8], cap: u64) -> Result<Result<(), String>, String> {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    if bytes.len() as u64 > cap {
        return Err(format!("the examples would pass {cap} bytes; nothing was written"));
    }
    remove_stale_staging(dir)?;
    #[cfg(test)]
    let staging = tests_hook::staging_name().unwrap_or_else(staging_name);
    #[cfg(not(test))]
    let staging = staging_name();
    let mut created = false;
    let mut write = || -> Result<(), String> {
        let mut f = open_at(dir, &staging, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL, 0o600).map_err(|e| format!("cannot write the examples file ({})", e.kind()))?;
        created = true;
        f.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|e| format!("cannot set the examples file's permissions ({})", e.kind()))?;
        private_file(&f, Some(0o600)).map_err(|e| format!("the new examples file is {e}"))?;
        f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| format!("cannot write the examples file ({})", e.kind()))?;
        drop(f);
        let (from, to) = (c_name(&staging), c_name(FILE));
        // SAFETY: both names are NUL-terminated and relative to the one checked descriptor.
        if unsafe { libc::renameat(dir.as_raw_fd(), from.as_ptr(), dir.as_raw_fd(), to.as_ptr()) } != 0 {
            return Err(format!("cannot replace the examples file ({})", errno().kind()));
        }
        Ok(())
    };
    if let Err(e) = write() {
        if !created {
            return Err(format!("{e}; nothing was replaced"));
        }
        return Err(match unlink_at(dir, &staging) {
            Ok(()) => format!("{e}; nothing was replaced"),
            Err(u) if u.kind() == std::io::ErrorKind::NotFound => format!("{e}; nothing was replaced"),
            Err(u) => format!("{e}; nothing was replaced, and its staging copy could not be removed ({})", u.kind()),
        });
    }
    // Replaced. Syncing the folder makes the rename survive a crash; a failure is reported apart, as the change is in place and
    // a retry would repeat it.
    #[cfg(test)]
    let forced = tests_hook::fail_sync();
    #[cfg(not(test))]
    let forced = false;
    // SAFETY: fsync on an open descriptor.
    if forced || unsafe { libc::fsync(dir.as_raw_fd()) } != 0 {
        return Ok(Err(format!("the examples file was replaced, but the folder could not be synced ({}); a crash now could undo the change", errno().kind())));
    }
    Ok(Ok(()))
}

/// Replace the whole set, as one locked transaction. Tests only: the program changes examples through [`update`].
#[cfg(test)]
pub(crate) fn save(ws_dir: &Path, set: &Examples) -> Result<(), String> {
    update(ws_dir, |s| {
        *s = set.clone();
        Ok(())
    })
    .map(|_| ())
}

/// Open and check `local/` and take the examples lock on it: the folder's descriptor and the held lock (released on drop).
fn lock_local(ws_dir: &Path) -> Result<(std::os::fd::OwnedFd, std::fs::File), String> {
    use std::os::fd::AsRawFd;
    let dir = open_local(ws_dir, true)?.ok_or("the workspace's local folder is missing")?;
    let lock = open_at(&dir, LOCK, libc::O_WRONLY | libc::O_CREAT | libc::O_NONBLOCK, 0o600).map_err(|e| format!("cannot lock the examples file ({})", e.kind()))?;
    private_file(&lock, None).map_err(|e| format!("the examples lock is {e}"))?;
    // SAFETY: flock on an open descriptor has no other preconditions; the lock is released when the file is closed on drop.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err("cannot lock the examples file".into());
    }
    Ok((dir, lock))
}

/// The one way the examples change (with [`operator_remove`]): load, change and save under one lock (`flock` on `local/.route-examples.lock`), so an add
/// that waited at its prompt cannot restore an example another terminal removed meanwhile. Read the text and embed it before
/// calling this. The folder is opened and checked once; the lock, the read and the write all go through that one descriptor,
/// and the lock file is checked on its descriptor (a private regular file of this user with one link).
pub fn update<T>(ws_dir: &Path, change: impl FnOnce(&mut Examples) -> Result<T, String>) -> Result<Committed<T>, String> {
    let (dir, _lock) = lock_local(ws_dir)?;
    let mut set = load_at(&dir)?;
    let value = change(&mut set)?;
    let durable = save_at(&dir, &set)?;
    Ok(Committed { value, durable })
}

/// A test-only hook run right after `local/` is opened and checked, so a test can swap the folder in that window.
#[cfg(test)]
pub(crate) mod tests_hook {
    use std::cell::RefCell;
    thread_local! {
        static HOOK: RefCell<Option<Box<dyn FnMut()>>> = RefCell::new(None);
        static FAIL_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    thread_local! {
        static STAGING: RefCell<Option<String>> = const { RefCell::new(None) };
        static FSTATAT: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    }
    /// Use `name` as the next transaction's staging name (once).
    pub(crate) fn set_staging_name(name: &str) {
        STAGING.with(|s| *s.borrow_mut() = Some(name.to_string()));
    }
    pub(crate) fn staging_name() -> Option<String> {
        STAGING.with(|s| s.borrow_mut().take())
    }
    /// Make the next staging check fail with `errno` (once).
    pub(crate) fn set_fstatat_errno(errno: i32) {
        FSTATAT.with(|f| f.set(Some(errno)));
    }
    pub(crate) fn fstatat_errno() -> Option<i32> {
        FSTATAT.with(|f| f.take())
    }
    /// Make the next folder sync after a rename report a failure (once).
    pub(crate) fn set_fail_sync() {
        FAIL_SYNC.with(|f| f.set(true));
    }
    pub(crate) fn fail_sync() -> bool {
        FAIL_SYNC.with(|f| f.replace(false))
    }
    pub(crate) fn set(f: Option<Box<dyn FnMut()>>) {
        HOOK.with(|h| *h.borrow_mut() = f);
    }
    pub(crate) fn after_check() {
        let f = HOOK.with(|h| h.borrow_mut().take());
        if let Some(mut f) = f {
            f();
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_id(target: &str, text: &str, at: u64, taken: &[Example]) -> String {
    use sha2::{Digest, Sha256};
    for salt in 0u32.. {
        let h = Sha256::digest(format!("{target}\n{at}\n{salt}\n{}\n{text}", std::process::id()).as_bytes());
        let id = format!("ex_{}", h.iter().take(5).map(|b| format!("{b:02x}")).collect::<String>());
        if !taken.iter().any(|e| e.id == id) {
            return id;
        }
    }
    unreachable!()
}

/// The text as it is kept: one plain line, at most [`MAX_TEXT`] characters. `Err` when nothing is left.
pub fn clean(text: &str) -> Result<String, String> {
    let t: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if ar::tokens(&t).is_empty() {
        return Err("the example has no words the ranking reads; nothing was added".into());
    }
    Ok(t.chars().take(MAX_TEXT).collect())
}

/// Add an example for `target`, embedded by the local embedder when one is given; the oldest of the target's examples past
/// [`PER_TARGET`] is dropped. Returns the new id and how many were dropped.
pub fn add(set: &mut Examples, target: &str, text: &str, emb: Option<&dyn Embedder>) -> Result<(String, usize), String> {
    let text = clean(text)?;
    let vector = embed(&text, emb);
    add_embedded(set, target, &text, vector)
}

/// The local embedder's vector of a cleaned example text, or `None` (no model, an error, a panic or an unusable vector).
///
/// The text goes to the model inside a guard: a panic is caught, its payload, which could quote the text, is dropped unread,
/// and the panic hook prints a fixed line in place of the message (red-team reads t_0213, t_0217). The hook is installed once
/// for the process and redacts only on the thread inside this call; every other panic goes to the previous hook as before.
pub fn embed(text: &str, emb: Option<&dyn Embedder>) -> Option<StoredVector> {
    let m = emb?;
    let t = text.to_string();
    let got = {
        install_redacting_hook();
        let r = {
            let _redact = Redact::on();
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.embed_documents(std::slice::from_ref(&t))))
        };
        match r {
            Ok(Ok(v)) => v.into_iter().next(),
            // The payload and the error are dropped unread: either could hold the text.
            Ok(Err(_)) | Err(_) => None,
        }
    };
    let v = got?;
    (v.len() == m.dim() && v.len() <= MAX_DIM && v.iter().all(|x| x.is_finite())).then(|| StoredVector { model: m.model_id().to_string(), v })
}

thread_local! {
    static REDACTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The line the hook prints for a panic inside [`embed`], in place of its message.
pub const REDACTED_PANIC: &str = "delphi: the local embedding model panicked; its message is withheld because it could quote an example";

/// Install, once for the process, a panic hook that prints [`REDACTED_PANIC`] for a panic on a thread inside [`embed`] and hands
/// every other panic to the hook that was in place before.
fn install_redacting_hook() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if REDACTING.with(|r| r.get()) {
                eprintln!("{REDACTED_PANIC}");
            } else {
                previous(info);
            }
        }));
    });
}

/// Sets this thread's redact flag for its own scope, and restores the previous value on drop (also when unwinding).
struct Redact(bool);

impl Redact {
    fn on() -> Redact {
        Redact(REDACTING.with(|r| r.replace(true)))
    }
}

impl Drop for Redact {
    fn drop(&mut self) {
        REDACTING.with(|r| r.set(self.0));
    }
}

/// [`add`] with the text already cleaned ([`clean`]) and embedded ([`embed`]), for use inside [`update`].
pub fn add_embedded(set: &mut Examples, target: &str, text: &str, vector: Option<StoredVector>) -> Result<(String, usize), String> {
    let text = clean(text)?;
    let at = now_ms().max(set.examples.iter().map(|e| e.added_ms.saturating_add(1)).max().unwrap_or(0));
    let id = new_id(target, &text, at, &set.examples);
    set.examples.push(Example { id: id.clone(), target: target.to_string(), text, added_ms: at, vector });
    let mut mine: Vec<(u64, String)> = set.examples.iter().filter(|e| e.target == target).map(|e| (e.added_ms, e.id.clone())).collect();
    mine.sort();
    let over = mine.len().saturating_sub(PER_TARGET);
    let drop: Vec<String> = mine.into_iter().take(over).map(|(_, id)| id).collect();
    set.examples.retain(|e| !drop.contains(&e.id));
    Ok((id, over))
}

/// Remove the example `id`: its text and its vector leave the set. `false` when there is none.
pub fn remove(set: &mut Examples, id: &str) -> bool {
    let before = set.examples.len();
    set.examples.retain(|e| e.id != id);
    set.examples.len() != before
}

/// How alike two texts are by their words: the Dice coefficient of their [`ar::tokens`].
pub fn lexical_similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (ar::tokens(a), ar::tokens(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    let common = x.iter().filter(|t| y.contains(t)).count();
    2.0 * common as f32 / (x.len() + y.len()) as f32
}

/// Scores a query against the examples. Built once per query; holds no text beyond the call.
pub struct Scorer<'a> {
    set: &'a Examples,
    query: String,
    emb: Option<&'a dyn Embedder>,
    qvec: Option<Vec<f32>>,
}

impl<'a> Scorer<'a> {
    pub fn new(set: &'a Examples, query: &str, emb: Option<&'a dyn Embedder>) -> Scorer<'a> {
        let wanted = emb.filter(|m| set.examples.iter().any(|e| e.vector.as_ref().is_some_and(|v| v.model == m.model_id())));
        let qvec = wanted.and_then(|m| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.embed_query(query))).ok()?.ok().filter(|v| v.len() == m.dim() && v.iter().all(|x| x.is_finite())));
        Scorer { set, query: query.to_string(), emb, qvec }
    }

    /// The example part of `target`'s score, 0 to 1: the best match among its examples, by words, and by the local embedder's
    /// vectors as well when the example was embedded by the same model. Below [`FLOOR`] it is 0.
    pub fn part(&self, target: &str) -> f32 {
        let best = self
            .set
            .examples
            .iter()
            .filter(|e| e.target == target)
            .map(|e| {
                let lex = lexical_similarity(&self.query, &e.text);
                match (self.emb, &self.qvec, &e.vector) {
                    (Some(m), Some(q), Some(v)) if v.model == m.model_id() && v.v.len() == q.len() => {
                        let cos: f32 = q.iter().zip(&v.v).map(|(a, b)| a * b).sum();
                        let floor = m.min_similarity();
                        let vec = if cos.is_finite() { ((cos - floor) / (1.0 - floor)).clamp(0.0, 1.0) } else { 0.0 };
                        0.5 * lex + 0.5 * vec
                    }
                    _ => lex,
                }
            })
            .fold(0.0_f32, f32::max);
        if best < FLOOR {
            0.0
        } else {
            best.min(1.0)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.set.examples.is_empty()
    }
}

/// A score raised by an example part: toward 1, never past it, and unchanged by a part of 0.
pub fn lift(score: f32, part: f32) -> f32 {
    (score + (1.0 - score) * WEIGHT * part).clamp(0.0, 1.0)
}

/// Apply the example parts to an untruncated ranking of `pool` (as [`ar::rank_upto`] returns with no cap): every ranked
/// candidate's score is lifted by its part, and an entry the words did not rank at all but an example matches joins with a
/// lexical part of 0 (its `not_for` penalty still applies). Re-sorted with the same tie-break, then cut to `cap`. Returns each
/// candidate with its example part.
pub fn apply(ranked: Vec<Candidate>, pool: &[RegEntry], query: &str, scorer: &Scorer, tie: &dyn Fn(&RegEntry) -> usize, cap: usize) -> Vec<(Candidate, f32)> {
    let mut out: Vec<(Candidate, f32)> = ranked
        .into_iter()
        .map(|mut c| {
            let p = scorer.part(&c.entry.target);
            // A ranked candidate scores above 0, so its score before the penalty is `score + penalty`; the lift applies to that.
            c.score = (lift(c.score + c.penalty, p) - c.penalty).max(0.0);
            (c, p)
        })
        .collect();
    for e in pool {
        if out.iter().any(|(c, _)| c.entry.target == e.target) {
            continue;
        }
        let p = scorer.part(&e.target);
        if p <= 0.0 {
            continue;
        }
        let penalty = ar::not_for_penalty(e, query);
        let score = (lift(0.0, p) - penalty).max(0.0);
        if score > 0.0 {
            out.push((Candidate { entry: e.clone(), lexical: 0.0, vector: None, penalty, score }, p));
        }
    }
    out.sort_by(|(a, _), (b, _)| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then_with(|| tie(&a.entry).cmp(&tie(&b.entry))).then_with(|| a.entry.target.cmp(&b.entry.target)));
    out.truncate(cap.max(1));
    out
}

#[cfg(test)]
#[path = "route_examples_tests.rs"]
mod tests;
