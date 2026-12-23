//! The message store (`specs/001` §6H.4): `$DELPHI_HOME/messages/<project key>/`.
//!
//! * `messages.jsonl`: append-only; every row carries a `seq`, one more than the last, assigned under the lock. Row kinds: `sent`
//!   (the envelope, the body and `source_type`), `read`, `mismatch`, `expired`, `taint` (provenance only, with the time it was
//!   written and its senders, copied from the `sent` rows so it explains itself after they expire), `announced`, `subagent` and
//!   `tombstone`.
//! * `presence.json` ([`super::presence`]), `project.json` (the `store_id` and the key's source), `cursor` (the daemon's
//!   `last_logged_seq`) and `lock`.
//!
//! **Hardening (item 2).** `$DELPHI_HOME/messages` and `<key>/` are opened with `O_NOFOLLOW | O_DIRECTORY` and checked with
//! `fstat` on the open descriptor: owned by the current user, mode 0700. Every file inside is opened with `openat` relative to
//! that descriptor with `O_NOFOLLOW` and checked the same way: owned by the current user, mode 0600. Temporary files are renamed
//! with `renameat` in the same folder. A wrong owner, a wrong mode or a symlink refuses the operation ([`Error::Refused`]); Delphi
//! never chmods or deletes to repair it. Every write is under the lock, which is the `flock` of `delphi_core::lock`, taken on the
//! lock file opened that way (`lock::with_locked_file`).
//!
//! **No daemon.** Everything here reads and writes the folder directly. The daemon's `last_logged_seq` only decides what the
//! expiry rewrite may drop: it never drops a row whose `seq` is above it, and never a `taint` or `mismatch` row.

use super::{presence, CapRefused, CapScope, Error, Messaging, ProjectKey, CAP_WINDOW_MS, DELIVERABLE_MS, KEEP_MS, PROJECT_CAP, SESSION_CAP, SOURCE_TYPE};
use delphi_core::messenger::{self, Kind, MessengerEnvelope, Origin, Place, RouteFacts, Wrap};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::time::Duration;

/// One sender behind a `taint` row, copied from its `sent` row (§6H.4 item 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaintSender {
    pub host: String,
    pub session: String,
    pub role: String,
    pub envelope_id: String,
}

/// What a tombstone removes: the existing `taint` rows of one (`host`, `session`), never later reads; or one `mismatch` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum Target {
    Taint { host: String, session: String },
    Mismatch { envelope_id: String },
}

/// The kinds of row (§6H.4 item 1). `Sent` is the large one; rows are short-lived values read and written one at a time.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "row", rename_all = "snake_case")]
pub enum Body {
    Sent {
        envelope: MessengerEnvelope,
        from_host: String,
        to_host: String,
        subject: String,
        body: String,
        /// Always `external_untrusted` (L0), set by code (§6H.6 item 1).
        source_type: String,
    },
    Read {
        envelope_id: String,
        host: String,
        session: String,
        /// The hash checked at delivery.
        hash: String,
    },
    Mismatch {
        envelope_id: String,
        host: String,
        session: String,
    },
    Expired {
        envelope_id: String,
    },
    /// Provenance only: it gates, asks and refuses nothing (§6H.6 item 1). `taint_seq` is a counter only these rows take.
    Taint {
        taint_seq: u64,
        host: String,
        session: String,
        senders: Vec<TaintSender>,
    },
    Announced {
        host: String,
        session: String,
        last_announced_seq: u64,
    },
    /// A refused subagent call (§6H.6 item 6): the host and the refusal, no message text.
    Subagent {
        host: String,
        refusal: String,
    },
    Tombstone {
        target: Target,
    },
}

/// One line of `messages.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub seq: u64,
    pub ts_ms: u64,
    #[serde(flatten)]
    pub body: Body,
}

/// `project.json`: the `store_id` (random, written once when the store is created) and the key's source, for `delphi messages`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub version: u32,
    pub store_id: String,
    pub key_source: String,
    pub created_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

/// An open store: the descriptors of `messages/<key>/`. Cheap; [`Store::transact`] does the work under the lock.
pub struct Store {
    key_fd: OwnedFd,
    key: String,
    source: String,
}

// ---- openat helpers -------------------------------------------------------------------------------------------------------

fn cname(s: &str) -> Result<CString, Error> {
    CString::new(s).map_err(|_| Error::Refused(format!("`{s}` is not a file name")))
}

fn fstat(fd: RawFd) -> Result<libc::stat, Error> {
    // SAFETY: an all-zero stat is a valid value; fstat fills it for a descriptor this module holds open.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut st) } != 0 {
        return Err(Error::from(std::io::Error::last_os_error()));
    }
    Ok(st)
}

/// Owned by the current user and exactly `mode` (0700 for a folder, 0600 for a file): checked on the open descriptor.
fn check_owner_mode(fd: RawFd, what: &str, dir: bool, mode: u32) -> Result<(), Error> {
    let st = fstat(fd)?;
    let kind = st.st_mode & libc::S_IFMT;
    if (dir && kind != libc::S_IFDIR) || (!dir && kind != libc::S_IFREG) {
        return Err(Error::Refused(format!("{what} is not a {}", if dir { "folder" } else { "regular file" })));
    }
    // SAFETY: geteuid has no preconditions.
    if st.st_uid != unsafe { libc::geteuid() } {
        return Err(Error::Refused(format!("{what} is owned by another user")));
    }
    // `mode_t` is u16 on macOS and u32 on Linux.
    #[allow(clippy::useless_conversion)]
    let have = u32::from(st.st_mode) & 0o7777;
    if have != mode {
        return Err(Error::Refused(format!("{what} has mode {have:04o}, not {mode:04o}")));
    }
    Ok(())
}

/// Open the folder `name` of `parent` with `O_NOFOLLOW | O_DIRECTORY`, making it (0700) first when `create`. `None` when it is
/// absent and not `create`. A symlink (or anything that is not a folder) is refused.
fn open_dir_at(parent: RawFd, name: &str, create: bool, what: &str) -> Result<Option<OwnedFd>, Error> {
    let c = cname(name)?;
    for attempt in 0..2 {
        // SAFETY: openat with a NUL-terminated name and a descriptor this module holds open.
        let fd = unsafe { libc::openat(parent, c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        if fd >= 0 {
            // SAFETY: openat returned a fresh descriptor that nothing else owns.
            let owned = unsafe { OwnedFd::from_raw_fd(fd) };
            check_owner_mode(owned.as_raw_fd(), what, true, 0o700)?;
            return Ok(Some(owned));
        }
        let e = std::io::Error::last_os_error();
        match e.raw_os_error() {
            Some(libc::ENOENT) if create && attempt == 0 => {
                // SAFETY: mkdirat as above; an existing folder (a race) is fine, the open that follows checks it.
                let r = unsafe { libc::mkdirat(parent, c.as_ptr(), 0o700) };
                if r != 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EEXIST) {
                    return Err(Error::from(std::io::Error::last_os_error()));
                }
            }
            Some(libc::ENOENT) => return Ok(None),
            Some(libc::ELOOP) | Some(libc::ENOTDIR) => return Err(Error::Refused(format!("{what} is a symlink or not a folder"))),
            _ => return Err(Error::from(e)),
        }
    }
    Ok(None)
}

/// Open the file `name` relative to `dir` with `O_NOFOLLOW`, checked for owner and mode 0600 on the descriptor. `None` when it is
/// absent and `create` is false.
fn open_file_at(dir: RawFd, name: &str, write: bool, create: bool, append: bool, what: &str) -> Result<Option<File>, Error> {
    let c = cname(name)?;
    let mut flags = libc::O_NOFOLLOW | libc::O_CLOEXEC | if write { libc::O_RDWR } else { libc::O_RDONLY };
    if create {
        flags |= libc::O_CREAT;
    }
    if append {
        flags |= libc::O_APPEND;
    }
    // SAFETY: openat with a NUL-terminated name relative to a descriptor this module holds open.
    let fd = unsafe { libc::openat(dir, c.as_ptr(), flags, 0o600 as libc::c_uint) };
    if fd < 0 {
        let e = std::io::Error::last_os_error();
        return match e.raw_os_error() {
            Some(libc::ENOENT) => Ok(None),
            Some(libc::ELOOP) => Err(Error::Refused(format!("{what} is a symlink"))),
            _ => Err(Error::from(e)),
        };
    }
    // SAFETY: a fresh descriptor nothing else owns.
    let file = unsafe { File::from_raw_fd(fd) };
    check_owner_mode(file.as_raw_fd(), what, false, 0o600)?;
    Ok(Some(file))
}

fn fsync_dir(dir: RawFd) -> Result<(), Error> {
    // SAFETY: fsync on a descriptor this module holds open.
    if unsafe { libc::fsync(dir) } != 0 {
        return Err(Error::from(std::io::Error::last_os_error()));
    }
    Ok(())
}

/// Write `bytes` to a new temporary file next to `name` and `renameat` it over `name`. With `sync`, the file and then the folder
/// are synced before it returns (creating the store and the expiry rewrite, §6H.6 item 1).
fn replace_file(dir: RawFd, name: &str, bytes: &[u8], sync: bool, what: &str) -> Result<(), Error> {
    let nonce = crate::bridge::random_hex(6).unwrap_or_else(|_| format!("{:x}", std::process::id()));
    let tmp = format!(".{name}.tmp.{}.{nonce}", std::process::id());
    let c_tmp = cname(&tmp)?;
    let c_name = cname(name)?;
    // SAFETY: openat creating a new file exclusively, so a planted file or symlink of that name is refused, not followed.
    let fd = unsafe { libc::openat(dir, c_tmp.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o600 as libc::c_uint) };
    if fd < 0 {
        return Err(Error::from(std::io::Error::last_os_error()));
    }
    // SAFETY: a fresh descriptor nothing else owns.
    let mut file = unsafe { File::from_raw_fd(fd) };
    let done = (|| -> Result<(), Error> {
        check_owner_mode(file.as_raw_fd(), what, false, 0o600)?;
        file.write_all(bytes)?;
        if sync {
            file.sync_all()?;
        }
        // SAFETY: renameat inside one folder, from a name this function just made.
        if unsafe { libc::renameat(dir, c_tmp.as_ptr(), dir, c_name.as_ptr()) } != 0 {
            return Err(Error::from(std::io::Error::last_os_error()));
        }
        if sync {
            fsync_dir(dir)?;
        }
        Ok(())
    })();
    if done.is_err() {
        // Only the temporary file this call made, by the name it made; never anything Delphi was asked to keep.
        // SAFETY: unlinkat of the name above.
        unsafe { libc::unlinkat(dir, c_tmp.as_ptr(), 0) };
    }
    done
}

fn read_all(file: &mut File) -> Result<Vec<u8>, Error> {
    let mut buf = Vec::new();
    file.seek(std::io::SeekFrom::Start(0))?;
    file.read_to_end(&mut buf)?;
    Ok(buf)
}

// ---- the store ------------------------------------------------------------------------------------------------------------

impl Store {
    /// Open `home/messages/<key>/`. With `create`, the folders are made (0700) when absent; without it an absent store is
    /// `Error::NoStore`. The `Messaging` token is the proof that the switch is on.
    pub fn open(_on: &Messaging, home: &Path, key: &ProjectKey, create: bool) -> Result<Store, Error> {
        if create {
            std::fs::create_dir_all(home)?;
        }
        let c_home = cname(&home.to_string_lossy())?;
        // SAFETY: open of the operator's own home folder, read only; it is the root the openat chain starts from.
        let h = unsafe { libc::open(c_home.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
        if h < 0 {
            return Err(Error::NoStore(format!("the Delphi home cannot be opened: {}", std::io::Error::last_os_error())));
        }
        // SAFETY: a fresh descriptor nothing else owns.
        let home_fd = unsafe { OwnedFd::from_raw_fd(h) };
        let none = || Error::NoStore("this project has no message store yet".into());
        let messages = open_dir_at(home_fd.as_raw_fd(), "messages", create, "messages/")?.ok_or_else(none)?;
        let key_fd = open_dir_at(messages.as_raw_fd(), key.as_str(), create, &format!("messages/{}/", key.as_str()))?.ok_or_else(none)?;
        Ok(Store { key_fd, key: key.as_str().to_string(), source: key.source().to_string() })
    }

    /// Make the `messages/` folder of `home` (mode 0700, checked as [`Store::open`] checks it) and nothing under it: the one thing a
    /// registration makes before it holds the binding lock, which lives in that folder (confirming read of #1409, P2). A project's
    /// store folder is made only under the lock.
    pub fn ensure_root(home: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(home)?;
        let c_home = cname(&home.to_string_lossy())?;
        // SAFETY: open of the operator's own home folder, read only, as in `open`.
        let h = unsafe { libc::open(c_home.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
        if h < 0 {
            return Err(Error::NoStore(format!("the Delphi home cannot be opened: {}", std::io::Error::last_os_error())));
        }
        // SAFETY: a fresh descriptor nothing else owns.
        let home_fd = unsafe { OwnedFd::from_raw_fd(h) };
        open_dir_at(home_fd.as_raw_fd(), "messages", true, "messages/")?;
        Ok(())
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// Run `f` with the store locked for `wait` (zero: one try, no wait; `Error::Busy` when it stays held). A `Read` transaction
    /// writes nothing and does not run the expiry pass; a `Write` one runs it first, saves a changed presence file and cursor
    /// at the end, and creates the files of a new store.
    pub fn transact<T>(&self, access: Access, wait: Duration, now_ms: u64, f: impl FnOnce(&mut Tx) -> Result<T, Error>) -> Result<T, Error> {
        self.transact_checked(access, wait, now_ms, |_| Ok(()), f)
    }

    /// [`Store::transact`] with a `guard` that runs under the lock on the store as read, **before** the expiry pass or anything else
    /// writes. A guard that refuses leaves the store byte for byte as it was: this is how a stale tool call is refused without a
    /// write (`specs/001` §6H.6 item 2, AC-H24).
    pub fn transact_checked<T>(&self, access: Access, wait: Duration, now_ms: u64, guard: impl Fn(&Tx) -> Result<(), Error>, f: impl FnOnce(&mut Tx) -> Result<T, Error>) -> Result<T, Error> {
        let dir = self.key_fd.as_raw_fd();
        // The guard sees a store that was never written before anything is created: a guard that refuses there (a stale call
        // reaching a store recreated since it arrived) leaves no lock file behind (red-team read of #1409, round 1). A guard that
        // passes there runs again under the lock, on the store as loaded (round 2).
        let existing = open_file_at(dir, "lock", access == Access::Write, false, false, "the store's lock file")?;
        let lock = match existing {
            Some(l) => Some(l),
            None => {
                guard(&Tx::empty(self, now_ms))?;
                open_file_at(dir, "lock", access == Access::Write, access == Access::Write, false, "the store's lock file")?
            }
        };
        let Some(lock) = lock else {
            // Never written: nothing to read, and nothing to lock.
            let mut tx = Tx::empty(self, now_ms);
            guard(&tx)?;
            return f(&mut tx);
        };
        delphi_core::lock::with_locked_file(&lock, wait, || -> Result<T, Error> {
            let mut tx = Tx::load(self, access, now_ms)?;
            guard(&tx)?;
            if access == Access::Write {
                tx.maintain()?;
            }
            let out = f(&mut tx)?;
            tx.save()?;
            Ok(out)
        })
        .map_err(Error::from)?
    }
}

/// A transaction: the store's contents read under the lock, and the operations that change them.
pub struct Tx<'a> {
    store: &'a Store,
    access: Access,
    now_ms: u64,
    rows: Vec<Row>,
    torn: bool,
    meta: Option<Meta>,
    msgs: Option<File>,
    presence: presence::File,
    presence_dirty: bool,
    cursor: u64,
    cursor_dirty: bool,
    last_seq: u64,
    last_taint_seq: u64,
}

/// A message as `inbox` hands it back: the envelope, the stored subject and body, and the row's `seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivered {
    pub seq: u64,
    pub from_host: String,
    pub envelope: MessengerEnvelope,
    pub subject: String,
    pub body: String,
}

/// What one `inbox` call produced (§6H.3 item 2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inbox {
    pub messages: Vec<Delivered>,
    /// The fixed refusal line of each message whose body no longer matches its hash (§6E.3 item 2); a `mismatch` row was written.
    pub refusals: Vec<String>,
    /// The `taint_seq` of the row written before the messages were returned; `None` when none was returned.
    pub taint_seq: Option<u64>,
}

impl<'a> Tx<'a> {
    fn empty(store: &'a Store, now_ms: u64) -> Tx<'a> {
        Tx { store, access: Access::Read, now_ms, rows: Vec::new(), torn: false, meta: None, msgs: None, presence: presence::File::default(), presence_dirty: false, cursor: 0, cursor_dirty: false, last_seq: 0, last_taint_seq: 0 }
    }

    fn load(store: &'a Store, access: Access, now_ms: u64) -> Result<Tx<'a>, Error> {
        let dir = store.key_fd.as_raw_fd();
        let write = access == Access::Write;
        let mut tx = Tx::empty(store, now_ms);
        tx.access = access;
        let key = store.key();
        let mut meta_file = open_file_at(dir, "project.json", false, false, false, &format!("messages/{key}/project.json"))?;
        let mut msgs = open_file_at(dir, "messages.jsonl", write, write, write, &format!("messages/{key}/messages.jsonl"))?;
        if write && meta_file.is_none() {
            // A new store: its `store_id` is random and written once; the file and then the folder are synced before the lock is
            // released (§6H.6 item 1).
            let meta = Meta { version: 1, store_id: crate::bridge::random_hex(16).map_err(Error::from)?, key_source: store.source.clone(), created_ms: now_ms };
            let bytes = serde_json::to_vec_pretty(&meta).map_err(|e| Error::Io(e.to_string()))?;
            replace_file(dir, "project.json", &bytes, true, "project.json")?;
            if let Some(m) = msgs.as_ref() {
                m.sync_all()?;
            }
            fsync_dir(dir)?;
            meta_file = open_file_at(dir, "project.json", false, false, false, &format!("messages/{key}/project.json"))?;
        }
        if let Some(mf) = meta_file.as_mut() {
            let bytes = read_all(mf)?;
            tx.meta = Some(serde_json::from_slice::<Meta>(&bytes).map_err(|e| Error::Corrupt(format!("project.json: {e}")))?);
        }
        if let Some(m) = msgs.as_mut() {
            let bytes = read_all(m)?;
            let (rows, torn) = parse_rows(&bytes)?;
            tx.torn = torn;
            tx.last_seq = rows.iter().map(|r| r.seq).max().unwrap_or(0);
            tx.last_taint_seq = rows.iter().filter_map(|r| if let Body::Taint { taint_seq, .. } = &r.body { Some(*taint_seq) } else { None }).max().unwrap_or(0);
            tx.rows = rows;
        }
        tx.msgs = msgs;
        if let Some(mut pf) = open_file_at(dir, "presence.json", false, false, false, &format!("messages/{key}/presence.json"))? {
            let bytes = read_all(&mut pf)?;
            tx.presence = serde_json::from_slice(&bytes).map_err(|e| Error::Corrupt(format!("presence.json: {e}")))?;
        }
        if let Some(mut cf) = open_file_at(dir, "cursor", false, false, false, &format!("messages/{key}/cursor"))? {
            let bytes = read_all(&mut cf)?;
            tx.cursor = String::from_utf8_lossy(&bytes).trim().parse().map_err(|_| Error::Corrupt("cursor is not a number".into()))?;
        }
        Ok(tx)
    }

    /// The expiry pass (§6H.4 item 5), at the first write under the lock after the time: an `expired` row for each message that
    /// is unread past 7 days, then the one rewrite of the file that drops `sent`, `read` and `expired` rows older than 30 days.
    /// **It never drops a `mismatch` or a `taint` row, a row whose `seq` is above `last_logged_seq`, or the last row**, so
    /// neither the rewrite nor a later resume can lose an unlogged event or a label, and `seq` never starts over.
    fn maintain(&mut self) -> Result<(), Error> {
        if self.torn {
            return Ok(());
        }
        let now = self.now_ms;
        let due: Vec<String> = self
            .rows
            .iter()
            .filter_map(|r| match &r.body {
                Body::Sent { envelope, .. } if now.saturating_sub(r.ts_ms) >= DELIVERABLE_MS && !self.is_read(&envelope.envelope_id) && !self.has_expired(&envelope.envelope_id) => Some(envelope.envelope_id.clone()),
                _ => None,
            })
            .collect();
        for id in due {
            self.append(Body::Expired { envelope_id: id })?;
        }
        let cursor = self.cursor;
        let last = self.last_seq;
        let droppable = |r: &Row| matches!(r.body, Body::Sent { .. } | Body::Read { .. } | Body::Expired { .. }) && now.saturating_sub(r.ts_ms) > KEEP_MS && r.seq <= cursor && r.seq != last;
        if self.rows.iter().any(droppable) {
            self.rows.retain(|r| !droppable(r));
            let mut bytes = Vec::new();
            for r in &self.rows {
                bytes.extend(serde_json::to_vec(r).map_err(|e| Error::Io(e.to_string()))?);
                bytes.push(b'\n');
            }
            let dir = self.store.key_fd.as_raw_fd();
            let key = self.store.key().to_string();
            replace_file(dir, "messages.jsonl", &bytes, true, "messages.jsonl")?;
            // The old descriptor names the replaced file: open the new one.
            self.msgs = open_file_at(dir, "messages.jsonl", true, false, true, &format!("messages/{key}/messages.jsonl"))?;
        }
        if self.presence.expire(now, &super::binding::process_running) {
            self.presence_dirty = true;
        }
        Ok(())
    }

    /// Write what changed outside `messages.jsonl`: `presence.json` (a temporary file renamed) and `cursor`.
    fn save(&mut self) -> Result<(), Error> {
        if self.access != Access::Write {
            return Ok(());
        }
        let dir = self.store.key_fd.as_raw_fd();
        if self.presence_dirty {
            let bytes = serde_json::to_vec_pretty(&self.presence).map_err(|e| Error::Io(e.to_string()))?;
            replace_file(dir, "presence.json", &bytes, false, "presence.json")?;
            self.presence_dirty = false;
        }
        if self.cursor_dirty {
            replace_file(dir, "cursor", format!("{}\n", self.cursor).as_bytes(), false, "cursor")?;
            self.cursor_dirty = false;
        }
        Ok(())
    }

    // ---- reads -----------------------------------------------------------------------------------------------------------

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The `store_id`, or `None` for a store that was never written.
    pub fn store_id(&self) -> Option<&str> {
        self.meta.as_ref().map(|m| m.store_id.as_str())
    }

    pub fn meta(&self) -> Option<&Meta> {
        self.meta.as_ref()
    }

    /// The last `taint_seq` (0 when none): what a record's `seen_taint_seq` is.
    pub fn last_taint_seq(&self) -> u64 {
        self.last_taint_seq
    }

    pub fn last_seq(&self) -> u64 {
        self.last_seq
    }

    /// Whether the file's last line is torn (no closing newline): nothing derived from it is trusted, and nothing is appended.
    pub fn torn(&self) -> bool {
        self.torn
    }

    /// The daemon's `last_logged_seq` (§6H.4 item 4); 0 when the daemon has logged nothing.
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    pub fn presence(&self) -> &presence::File {
        &self.presence
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn project_key(&self) -> &str {
        self.store.key()
    }

    fn is_read(&self, envelope_id: &str) -> bool {
        self.rows.iter().any(|r| matches!(&r.body, Body::Read { envelope_id: e, .. } if e == envelope_id))
    }

    fn has_expired(&self, envelope_id: &str) -> bool {
        self.rows.iter().any(|r| matches!(&r.body, Body::Expired { envelope_id: e } if e == envelope_id))
    }

    /// Whether a `tombstone` later than `seq` removes the `taint` row of (`host`, `session`) at `seq`.
    pub fn taint_removed(&self, host: &str, session: &str, seq: u64) -> bool {
        self.rows.iter().any(|r| r.seq > seq && matches!(&r.body, Body::Tombstone { target: Target::Taint { host: h, session: s } } if h == host && s == session))
    }

    /// Whether a `tombstone` removes the `mismatch` row of `envelope_id`.
    pub fn mismatch_removed(&self, envelope_id: &str) -> bool {
        self.rows.iter().any(|r| matches!(&r.body, Body::Tombstone { target: Target::Mismatch { envelope_id: e } } if e == envelope_id))
    }

    /// `read N messages` for a session (§6H.2 item 2): the messages behind its `taint` rows that no tombstone removed.
    pub fn read_count(&self, host: &str, session: &str) -> usize {
        self.rows
            .iter()
            .filter_map(|r| match &r.body {
                Body::Taint { host: h, session: s, senders, .. } if h == host && s == session && !self.taint_removed(h, s, r.seq) => Some(senders.len()),
                _ => None,
            })
            .sum()
    }

    /// The `sent` rows that can be offered to a session now, oldest first: addressed to it, unread, not expired (by row or by
    /// time) and not refused by a `mismatch` row. An expired message is not offered (AC-H7).
    pub fn offered(&self, host: &str, session: &str) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|r| match &r.body {
                Body::Sent { envelope, to_host, .. } => {
                    to_host == host
                        && envelope.to.session == session
                        && self.now_ms.saturating_sub(r.ts_ms) < DELIVERABLE_MS
                        && !self.is_read(&envelope.envelope_id)
                        && !self.has_expired(&envelope.envelope_id)
                }
                _ => false,
            })
            .collect()
    }

    /// The highest `seq` of an `announced` row for a session (`last_announced_seq`, §6H.5); 0 when none.
    pub fn last_announced_seq(&self, host: &str, session: &str) -> u64 {
        self.rows
            .iter()
            .filter_map(|r| match &r.body {
                Body::Announced { host: h, session: s, last_announced_seq } if h == host && s == session => Some(*last_announced_seq),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    // ---- writes ----------------------------------------------------------------------------------------------------------

    pub fn presence_mut(&mut self) -> Result<&mut presence::File, Error> {
        if self.access != Access::Write {
            return Err(Error::Invalid("a read transaction writes nothing".into()));
        }
        self.presence_dirty = true;
        Ok(&mut self.presence)
    }

    /// Record the daemon's `last_logged_seq` (only ever forward).
    pub fn set_cursor(&mut self, seq: u64) -> Result<(), Error> {
        if self.access != Access::Write {
            return Err(Error::Invalid("a read transaction writes nothing".into()));
        }
        if seq > self.cursor {
            self.cursor = seq;
            self.cursor_dirty = true;
        }
        Ok(())
    }

    /// Append one row: its `seq` is one more than the last, set here under the lock, and it is one `write` call of one line.
    /// A `taint` row is synced before this returns. Refused on a torn file, where an append would join two rows.
    pub fn append(&mut self, body: Body) -> Result<u64, Error> {
        if self.access != Access::Write {
            return Err(Error::Invalid("a read transaction writes nothing".into()));
        }
        if self.torn {
            return Err(Error::Corrupt("the last row of messages.jsonl is torn; nothing is appended until the operator repairs it".into()));
        }
        let msgs = self.msgs.as_mut().ok_or_else(|| Error::Io("messages.jsonl is not open".into()))?;
        let is_taint = matches!(body, Body::Taint { .. });
        let row = Row { seq: self.last_seq + 1, ts_ms: self.now_ms, body };
        let mut line = serde_json::to_vec(&row).map_err(|e| Error::Io(e.to_string()))?;
        line.push(b'\n');
        let n = msgs.write(&line)?;
        if n != line.len() {
            return Err(Error::Io("a row was written in part".into()));
        }
        if is_taint {
            msgs.sync_all()?;
        }
        self.last_seq = row.seq;
        if let Body::Taint { taint_seq, .. } = &row.body {
            self.last_taint_seq = *taint_seq;
        }
        let seq = row.seq;
        self.rows.push(row);
        Ok(seq)
    }

    /// The operator's removal of a `taint` or `mismatch` row: appends a `tombstone` and deletes nothing (§6H.4 item 5).
    pub fn tombstone(&mut self, target: Target) -> Result<u64, Error> {
        self.append(Body::Tombstone { target })
    }

    /// Send `subject` and `body` from `from` to each of `to`: one `kind: message` envelope per receiver, `source: agent`,
    /// `xenia_tier: local` and `cross_session` by code (§6H.3 item 3), stamped `external_untrusted` in its row (§6H.6 item 1).
    /// **Nothing the arguments say names the sender**: it is the bound row. The two hourly caps are checked before anything is
    /// written, and a `project` send counts one per receiver (§6H.6 item 4). The text rules (length, characters, fence markers)
    /// are H2's, on the tool. Returns the envelope ids.
    pub fn send(&mut self, from: &presence::Row, to: &[&presence::Row], subject: &str, body: &str, in_reply_to: Option<&str>) -> Result<Vec<String>, Error> {
        if to.is_empty() {
            return Err(Error::Invalid("a message needs a receiver".into()));
        }
        if to.iter().any(|r| r.host == from.host && r.session == from.session) {
            return Err(Error::Invalid("a message to the sender's own session is refused".into()));
        }
        self.check_caps(from, to.len())?;
        if let Some(id) = in_reply_to {
            let named = self.rows.iter().any(|r| matches!(&r.body, Body::Sent { envelope, to_host, .. } if envelope.envelope_id == id && envelope.to.session == from.session && *to_host == from.host));
            if !named {
                return Err(Error::Invalid("in_reply_to must name a message in this project's store that was addressed to the sender".into()));
            }
        }
        let payload = json!({"subject": subject, "body": body});
        let mut ids = Vec::new();
        for rx in to {
            let facts = RouteFacts::upward(
                Place { workspace: &from.workspace, session: &from.session, mission: None },
                Place { workspace: &rx.workspace, session: &rx.session, mission: None },
                &[],
                None,
            );
            let mut env = messenger::wrap(&Wrap {
                kind: Kind::Message,
                from_role: from.role.as_deref().unwrap_or(messenger::HOST_ROLE),
                from_agent_id: None,
                to_role: rx.role.as_deref(),
                facts,
                origin: Origin::Agent,
                payload_ref: "messages:pending",
                payload: &payload,
                project: None,
                private: false,
                sent_ms: self.now_ms,
            })
            .map_err(|e| Error::Invalid(e.to_string()))?;
            env.payload_ref = format!("messages:{}/{}", self.store.key(), env.envelope_id);
            env.check().map_err(|e| Error::Invalid(e.to_string()))?;
            ids.push(env.envelope_id.clone());
            self.append(Body::Sent { envelope: env, from_host: from.host.clone(), to_host: rx.host.clone(), subject: subject.to_string(), body: body.to_string(), source_type: SOURCE_TYPE.to_string() })?;
        }
        Ok(ids)
    }

    /// The two hourly caps (§6H.6 item 4): the session's first, then the project's. Nothing is written when one refuses.
    fn check_caps(&self, from: &presence::Row, k: usize) -> Result<(), Error> {
        let since = self.now_ms.saturating_sub(CAP_WINDOW_MS);
        let mut session: Vec<u64> = Vec::new();
        let mut project: Vec<u64> = Vec::new();
        for r in &self.rows {
            if let Body::Sent { envelope, from_host, .. } = &r.body {
                if r.ts_ms > since {
                    project.push(r.ts_ms);
                    if *from_host == from.host && envelope.from.session == from.session {
                        session.push(r.ts_ms);
                    }
                }
            }
        }
        for (scope, times, limit) in [(CapScope::Session, session, SESSION_CAP), (CapScope::Project, project, PROJECT_CAP)] {
            if times.len() + k > limit {
                let mut sorted = times.clone();
                sorted.sort_unstable();
                // The send fits once this many of the oldest have left the window.
                let leave = (times.len() + k).saturating_sub(limit);
                let oldest = sorted.get(leave.saturating_sub(1)).or(sorted.last()).copied().unwrap_or(self.now_ms);
                return Err(Error::Cap(CapRefused { scope, limit, count: times.len(), frees_in_ms: (oldest + CAP_WINDOW_MS).saturating_sub(self.now_ms) }));
            }
        }
        Ok(())
    }

    /// What `inbox` does with the store (§6H.3 item 2): the session's unread messages, oldest first.
    ///
    /// * Each stored body's hash is recomputed first. A message that no longer matches is not returned: the fixed refusal line
    ///   (§6E.3 item 2) and one `mismatch` row replace it.
    /// * **Taint first.** Before any message is returned, a `taint` row for the reader is appended and synced, whether or not
    ///   `mark_read` is set. If that write fails, nothing is returned. A call that returns no message writes no `taint` row.
    /// * `mark_read` then writes a `read` row for each message, naming the reader and the hash checked.
    ///
    /// The caller has already bound the reader (§6H.6 item 2); this takes the row, never an argument that names one.
    pub fn inbox(&mut self, reader: &presence::Row, mark_read: bool) -> Result<Inbox, Error> {
        self.inbox_since(reader, mark_read, 0)
    }

    /// [`Tx::inbox`] limited to messages whose row `seq` is above `since` (the tool's `since`). A message left out is neither
    /// returned, tainted for nor marked read.
    pub fn inbox_since(&mut self, reader: &presence::Row, mark_read: bool, since: u64) -> Result<Inbox, Error> {
        let offered: Vec<Row> = self.offered(&reader.host, &reader.session).into_iter().filter(|r| r.seq > since).cloned().collect();
        let mut out = Inbox::default();
        for row in offered {
            let Body::Sent { envelope, from_host, subject, body, .. } = &row.body else { continue };
            if !envelope.content_matches(&json!({"subject": subject, "body": body})) {
                let known = self.rows.iter().any(|r| matches!(&r.body, Body::Mismatch { envelope_id, .. } if *envelope_id == envelope.envelope_id));
                if !known {
                    self.append(Body::Mismatch { envelope_id: envelope.envelope_id.clone(), host: reader.host.clone(), session: reader.session.clone() })?;
                }
                out.refusals.push(messenger::mismatch_line(&envelope.envelope_id));
                continue;
            }
            out.messages.push(Delivered { seq: row.seq, from_host: from_host.clone(), envelope: envelope.clone(), subject: subject.clone(), body: body.clone() });
        }
        if out.messages.is_empty() {
            return Ok(out);
        }
        let senders = out.messages.iter().map(|m| TaintSender { host: m.from_host.clone(), session: m.envelope.from.session.clone(), role: m.envelope.from.role.clone(), envelope_id: m.envelope.envelope_id.clone() }).collect();
        let taint_seq = self.last_taint_seq + 1;
        if let Err(e) = self.append(Body::Taint { taint_seq, host: reader.host.clone(), session: reader.session.clone(), senders }) {
            out.messages.clear();
            return Err(e);
        }
        out.taint_seq = Some(taint_seq);
        if mark_read {
            let reads: Vec<Body> = out.messages.iter().map(|m| Body::Read { envelope_id: m.envelope.envelope_id.clone(), host: reader.host.clone(), session: reader.session.clone(), hash: m.envelope.content_blake3.clone() }).collect();
            for b in reads {
                self.append(b)?;
            }
        }
        Ok(out)
    }
}

/// Parse `messages.jsonl`. A last line with no closing newline is a torn row: it is not parsed and the file is `torn`. Any other
/// line that does not parse is corruption.
fn parse_rows(bytes: &[u8]) -> Result<(Vec<Row>, bool), Error> {
    let mut rows = Vec::new();
    let mut torn = false;
    let mut rest = bytes;
    while !rest.is_empty() {
        match rest.iter().position(|b| *b == b'\n') {
            Some(i) => {
                let row: Row = serde_json::from_slice(&rest[..i]).map_err(|e| Error::Corrupt(format!("messages.jsonl row {}: {e}", rows.len() + 1)))?;
                rows.push(row);
                rest = &rest[i + 1..];
            }
            None => {
                torn = true;
                break;
            }
        }
    }
    Ok((rows, torn))
}
