//! The workspace-wide provenance record (`specs/145` amendment 145-A2).
//!
//! A mission's [`crate::provenance::Index`] lives in that mission's log (`specs/001` amendment 001-A4), so a file a tainted span
//! wrote would read back at its path's default in a later mission. This record is the one place that outlives the mission: for
//! each file a tainted span wrote, its zone, path, content hash and taint. It is kept by the daemon in `local/provenance.db`, a
//! file of its own (not a table of `local/state.db`, the rebuildable search index the knowledge tools reset), under `local/`,
//! which no agent tool may read or write (`pathguard`: `local/` and `provenance` are never readable, so never writable) and
//! which no sandboxed command reaches (commands run in a worktree).
//!
//! How it is used, always through the mission's index:
//! - **written** on every stamp at `L1` or below (a marked write: the file tools, the artifact tools, the files a command
//!   changed, a harness seat's edits, a finding), in the zones agents write (`local`, `team`, `worktree`);
//! - **read** on every read of a file in those zones: a row for the file's exact content lowers what the read is taken at, and
//!   never raises it ([`crate::provenance::Index::tier_of`]);
//! - **cleared** by a stamp above `L1` for the same content (a clean span's write, a ratification); a write of other content, or
//!   the operator's own edit, leaves a row that no longer matches the file, so the file reads at its default;
//! - **copies**: a write whose content equals a marked file's is stamped at that mark ([`crate::provenance::Index::stamp`]).
//!
//! It fails safe. A row that fails its check, or a record that cannot be opened or queried, makes every file it could name read
//! as `L0` ([`Mark::Unverifiable`]). A record that is missing is rebuilt from every mission's `provenance.stamp` events before
//! it is used, so a deleted record forgets nothing the logs hold.

use crate::provenance::{is_tainted, Tier, Zone};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Where the record lives, relative to the workspace.
pub const RECORD_FILE: &str = "local/provenance.db";
const SCHEMA_VERSION: i64 = 1;
/// The blake3 of no bytes: an empty file carries no text, so its hash is never a copy's mark.
const EMPTY_BLAKE3: &str = "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262";

/// What the record says about one file's current content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// No mark: the file reads as the index or its path's default say.
    None,
    /// Written at this taint by a tainted span.
    At(Tier),
    /// The record names the file (or might) and cannot verify it: read as `L0`.
    Unverifiable,
}

impl Mark {
    /// The tier this mark holds a read to, if any (`Unverifiable` is `L0`).
    pub fn cap(self) -> Option<Tier> {
        match self {
            Mark::None => None,
            Mark::At(t) => Some(t),
            Mark::Unverifiable => Some(Tier::L0),
        }
    }
}

/// The zones a span writes, and so the only ones the record holds marks for. Release, project, bundle and Xenia tiers are
/// computed by their own rules each time; the record never touches them.
pub fn covers(zone: Zone) -> bool {
    matches!(zone, Zone::Local | Zone::Team | Zone::Worktree)
}

/// The workspace-wide record. One per workspace per process ([`Record::for_workspace`]).
pub struct Record {
    path: PathBuf,
    /// `None` when the record could not be opened or rebuilt: every covered read is then unverifiable.
    conn: Mutex<Option<Connection>>,
    /// Set when a write to the record failed: from then on this process cannot vouch for it, so covered reads are unverifiable.
    degraded: std::sync::atomic::AtomicBool,
}

impl std::fmt::Debug for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Record").field("path", &self.path).field("readable", &self.readable()).finish()
    }
}

fn check_of(zone: &str, path: &str, blake3: &str, tier: &str) -> String {
    blake3::hash(format!("delphi-provenance-mark-v1\n{zone}\n{path}\n{blake3}\n{tier}").as_bytes()).to_hex().to_string()
}

fn schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS marks (zone TEXT NOT NULL, path TEXT NOT NULL, blake3 TEXT NOT NULL, tier TEXT NOT NULL, chk TEXT NOT NULL, PRIMARY KEY (zone, path, blake3));
         CREATE INDEX IF NOT EXISTS marks_by_hash ON marks (blake3);",
    )?;
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
}

/// One stamp, as the record keeps it: `(zone, path, blake3, tier)`.
type Stamp = (String, String, String, Tier);

/// Every `provenance.stamp` in every mission of `ws` that the record would keep, in the order they were written.
fn stamps_from_logs(ws: &Path) -> Result<Vec<Stamp>, String> {
    let mut all = Vec::new();
    for (id, dir) in crate::sessions::dirs(ws) {
        let events = crate::log::replay(&dir).map_err(|e| format!("mission {id}: {e}"))?;
        for e in events.into_iter().filter(|e| e.kind == "provenance.stamp") {
            let p = &e.payload;
            let (Some(z), Some(path), Some(h), Some(t)) = (p["zone"].as_str(), p["path"].as_str(), p["blake3"].as_str(), p["tier"].as_str().and_then(Tier::parse)) else {
                continue;
            };
            if !matches!(z, "local" | "team" | "worktree") {
                continue;
            }
            all.push((e.timestamp.clone(), id.clone(), e.seq, (z.to_string(), path.to_string(), h.to_string(), t)));
        }
    }
    all.sort_by(|a, b| (&a.0, &a.1, a.2).cmp(&(&b.0, &b.1, b.2)));
    Ok(all.into_iter().map(|x| x.3).collect())
}

fn note_in(conn: &Connection, zone: &str, path: &str, blake3: &str, tier: Tier) -> rusqlite::Result<()> {
    if is_tainted(tier) {
        let old: Option<String> = conn.query_row("SELECT tier FROM marks WHERE zone = ?1 AND path = ?2 AND blake3 = ?3", params![zone, path, blake3], |r| r.get(0)).optional()?;
        let t = old.as_deref().and_then(Tier::parse).map_or(tier, |o| o.min(tier));
        conn.execute("INSERT OR REPLACE INTO marks (zone, path, blake3, tier, chk) VALUES (?1, ?2, ?3, ?4, ?5)", params![zone, path, blake3, t.as_str(), check_of(zone, path, blake3, t.as_str())])?;
    } else {
        conn.execute("DELETE FROM marks WHERE zone = ?1 AND path = ?2 AND blake3 = ?3", params![zone, path, blake3])?;
    }
    Ok(())
}

/// Build a new record at `path` from the mission logs, atomically: it appears whole or not at all.
fn rebuild(path: &Path, ws: &Path) -> Result<Connection, String> {
    let stamps = stamps_from_logs(ws)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!("db.rebuild-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    {
        let mut conn = Connection::open(&tmp).map_err(|e| e.to_string())?;
        schema(&conn).map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (z, p, h, t) in &stamps {
            note_in(&tx, z, p, h, *t).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    open_existing(path)
}

fn open_existing(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(|e| e.to_string())?;
    if v != SCHEMA_VERSION {
        return Err(format!("schema version {v}, expected {SCHEMA_VERSION}"));
    }
    conn.query_row("SELECT count(*) FROM marks", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    Ok(conn)
}

impl Record {
    /// Open the record of the workspace at `ws` (rebuilding it from the logs when it is missing). Never fails: a record that
    /// cannot be opened is kept as unreadable, which reads as `L0`.
    pub fn open(ws: &Path) -> Record {
        let path = ws.join(RECORD_FILE);
        let conn = if path.exists() { open_existing(&path) } else { rebuild(&path, ws) };
        let conn = match conn {
            Ok(c) => Some(c),
            Err(e) => {
                crate::elog::error(
                    "provenance",
                    "record_unreadable",
                    "the provenance record cannot be read; every file it could name reads as L0 until it is repaired (move it aside to rebuild it from the logs)",
                    serde_json::json!({"path": path.display().to_string(), "error": e}),
                );
                None
            }
        };
        Record { path, conn: Mutex::new(conn), degraded: Default::default() }
    }

    /// The one record of the workspace at `ws` in this process, shared by every mission open on it.
    pub fn for_workspace(ws: &Path) -> Arc<Record> {
        static OPEN: OnceLock<Mutex<HashMap<PathBuf, Weak<Record>>>> = OnceLock::new();
        let mut open = OPEN.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner());
        let key = ws.to_path_buf();
        if let Some(r) = open.get(&key).and_then(Weak::upgrade) {
            return r;
        }
        open.retain(|_, w| w.strong_count() > 0);
        let r = Arc::new(Record::open(ws));
        open.insert(key, Arc::downgrade(&r));
        r
    }

    /// The workspace a mission directory (`<ws>/local/sessions/<id>` or `<ws>/local/missions/<id>`) belongs to, if it is one.
    pub fn workspace_of_mission(dir: &Path) -> Option<PathBuf> {
        let parent = dir.parent()?;
        let local = parent.parent()?;
        if matches!(parent.file_name()?.to_str()?, "sessions" | "missions") && local.file_name()? == "local" {
            local.parent().map(Path::to_path_buf)
        } else {
            None
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn readable(&self) -> bool {
        !self.degraded.load(std::sync::atomic::Ordering::SeqCst) && self.conn.lock().map(|c| c.is_some()).unwrap_or(false)
    }

    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        if self.degraded.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let guard = self.conn.lock().ok()?;
        f(guard.as_ref()?).ok()
    }

    /// The mark on the file `(zone, path)` whose content hashes to `blake3`. Every row for the path is checked: one that fails
    /// its check might be this content's, so the file is unverifiable.
    pub fn mark(&self, zone: Zone, path: &str, blake3: &str) -> Mark {
        if !covers(zone) {
            return Mark::None;
        }
        let rows = self.with_conn(|c| {
            let mut st = c.prepare_cached("SELECT blake3, tier, chk FROM marks WHERE zone = ?1 AND path = ?2")?;
            let rows = st.query_map(params![zone.as_str(), path], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        });
        let Some(rows) = rows else {
            return Mark::Unverifiable;
        };
        let mut found = Mark::None;
        for (h, t, chk) in rows {
            let Some(tier) = Tier::parse(&t).filter(|_| chk == check_of(zone.as_str(), path, &h, &t)) else {
                return Mark::Unverifiable;
            };
            if h == blake3 {
                found = Mark::At(tier);
            }
        }
        found
    }

    /// The lowest mark on any file whose content hashes to `blake3` (a copy keeps its source's mark). An empty file has none.
    pub fn content_mark(&self, blake3: &str) -> Mark {
        if blake3 == EMPTY_BLAKE3 {
            return Mark::None;
        }
        let rows = self.with_conn(|c| {
            let mut st = c.prepare_cached("SELECT zone, path, tier, chk FROM marks WHERE blake3 = ?1")?;
            let rows = st.query_map(params![blake3], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        });
        let Some(rows) = rows else {
            return Mark::Unverifiable;
        };
        let mut low: Option<Tier> = None;
        for (z, p, t, chk) in rows {
            let Some(tier) = Tier::parse(&t).filter(|_| chk == check_of(&z, &p, blake3, &t)) else {
                return Mark::Unverifiable;
            };
            low = Some(low.map_or(tier, |l| l.min(tier)));
        }
        low.map_or(Mark::None, Mark::At)
    }

    /// Record a stamp: at `L1` or below it marks the file's content (keeping the lower of two marks); above, it clears the mark
    /// on that exact content. A failed write leaves this process unable to vouch for the record, so it reads as unverifiable.
    pub fn note(&self, zone: Zone, path: &str, blake3: &str, tier: Tier) {
        if !covers(zone) {
            return;
        }
        if self.with_conn(|c| note_in(c, zone.as_str(), path, blake3, tier)).is_none() && !self.degraded.swap(true, std::sync::atomic::Ordering::SeqCst) {
            crate::elog::error(
                "provenance",
                "record_write_failed",
                "a stamp could not be written to the provenance record; until the daemon restarts every file it could name reads as L0",
                serde_json::json!({"path": self.path.display().to_string()}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventEnvelope;
    use crate::provenance::Index;

    fn ws() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("local")).unwrap();
        t
    }

    #[test]
    fn a_tainted_stamp_marks_its_content_and_a_clean_one_clears_it() {
        let t = ws();
        let r = Record::open(t.path());
        r.note(Zone::Local, "missions/m1/notes.md", "h1", Tier::L0);
        assert_eq!(r.mark(Zone::Local, "missions/m1/notes.md", "h1"), Mark::At(Tier::L0));
        assert_eq!(r.mark(Zone::Local, "missions/m1/notes.md", "h2"), Mark::None, "other content carries no mark");
        r.note(Zone::Local, "missions/m1/notes.md", "h1", Tier::L1);
        assert_eq!(r.mark(Zone::Local, "missions/m1/notes.md", "h1"), Mark::At(Tier::L0), "the lower mark stays");
        assert_eq!(r.content_mark("h1"), Mark::At(Tier::L0));
        r.note(Zone::Local, "missions/m1/notes.md", "h1", Tier::L5);
        assert_eq!(r.mark(Zone::Local, "missions/m1/notes.md", "h1"), Mark::None, "a ratification of that content clears it");
        r.note(Zone::Xenia, "x", "h1", Tier::L0);
        assert_eq!(r.mark(Zone::Xenia, "x", "h1"), Mark::None, "computed zones are never recorded");
        r.note(Zone::Local, "scratch/e.txt", EMPTY_BLAKE3, Tier::L0);
        assert_eq!(r.content_mark(EMPTY_BLAKE3), Mark::None, "an empty file marks no copy");
    }

    #[test]
    fn a_mark_survives_reopening_and_a_missing_record_is_rebuilt_from_the_logs() {
        let t = ws();
        {
            let r = Record::open(t.path());
            r.note(Zone::Team, "specs/x.md", "h1", Tier::L0);
        }
        assert_eq!(Record::open(t.path()).mark(Zone::Team, "specs/x.md", "h1"), Mark::At(Tier::L0));

        // A mission log holds the same stamps: delete the record and it comes back from them, later stamps winning.
        let dir = t.path().join("local/sessions/m1");
        let mut log = crate::log::EventLog::open(&dir, Default::default()).unwrap();
        log.append(EventEnvelope::new("m1", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/a.md", "ha", Tier::L0))).unwrap();
        log.append(EventEnvelope::new("m1", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/b.md", "hb", Tier::L0))).unwrap();
        log.append(EventEnvelope::new("m1", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/b.md", "hb", Tier::L5))).unwrap();
        drop(log);
        std::fs::remove_file(t.path().join(RECORD_FILE)).unwrap();
        let r = Record::open(t.path());
        assert_eq!(r.mark(Zone::Local, "missions/m1/a.md", "ha"), Mark::At(Tier::L0));
        assert_eq!(r.mark(Zone::Local, "missions/m1/b.md", "hb"), Mark::None, "cleared later in the log");
        assert_eq!(r.mark(Zone::Team, "specs/x.md", "h1"), Mark::None, "a mark no log holds is not invented");
    }

    #[test]
    fn spec_145_ac_a2_an_unverifiable_record_reads_as_untrusted() {
        // A row that fails its check: the file it names cannot be verified, whatever its content now is.
        let t = ws();
        let r = Record::open(t.path());
        r.note(Zone::Local, "missions/m1/notes.md", "h1", Tier::L0);
        r.with_conn(|c| c.execute("UPDATE marks SET blake3 = 'h9' WHERE path = 'missions/m1/notes.md'", [])).unwrap();
        assert_eq!(r.mark(Zone::Local, "missions/m1/notes.md", "h2"), Mark::Unverifiable);
        assert_eq!(Mark::Unverifiable.cap(), Some(Tier::L0));
        assert_eq!(r.mark(Zone::Local, "missions/m1/other.md", "h2"), Mark::None, "a path it does not name is unaffected");
        // A record that cannot be read at all: every file it could name is unverifiable, and nothing else is.
        let t2 = ws();
        std::fs::write(t2.path().join(RECORD_FILE), b"not a database, just bytes long enough to not be empty....").unwrap();
        let bad = Record::open(t2.path());
        assert_eq!(bad.mark(Zone::Local, "missions/m1/notes.md", "h1"), Mark::Unverifiable);
        assert_eq!(bad.content_mark("h1"), Mark::Unverifiable);
        assert_eq!(bad.mark(Zone::Release, "agents/x/AGENT.md", "h1"), Mark::None);
    }

    #[test]
    fn the_workspace_of_a_mission_is_two_levels_above_its_root() {
        assert_eq!(Record::workspace_of_mission(Path::new("/w/local/sessions/m1")), Some(PathBuf::from("/w")));
        assert_eq!(Record::workspace_of_mission(Path::new("/w/local/missions/m1")), Some(PathBuf::from("/w")));
        assert_eq!(Record::workspace_of_mission(Path::new("/tmp/abc")), None);
    }
}
