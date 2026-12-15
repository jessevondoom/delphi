//! Delphi's own record of the tier of each project note it writes (`specs/058` §24.2 R3, §24.8 P1-2; slice A12-S3, part 1).
//!
//! A note's frontmatter proves nothing: it is text in a file. This record is what the index takes a staged or provisional note's
//! tier from instead. It binds `(store, note id, sha256 of the exact bytes the daemon wrote)` to the tier the daemon computed for
//! the note, and to the writing span (or, for a note staged before the span was recorded, the task).
//!
//! - **Where.** `local/note-provenance.db`, daemon-owned, under the workspace's `local/`, outside any project checkout or worktree.
//!   No agent tool reads or writes `local/` (`pathguard`), and no sandboxed command reaches it.
//! - **Written** at every daemon write of a note: each staged file `learn::project_staged` projects, and every write of a
//!   provisional note (`provisional_notes`: `keep`, `write_merged`, `keep_daemon_note`, `keep_daemon_fact`, each in-place `edit`,
//!   which `record_uses`, `leave` and `merge_into` go through, and each move to a shelf).
//! - **Carried** by an in-place rewrite only when the bytes it replaces still match their row: the new bytes take that row's tier.
//!   Bytes with no matching row give the rewrite `L0`. (The reading of §24.8 P1-2(a) for in-place edits, A12-S3 part 1.)
//! - **Read** by the index for the `staged` and `provisional` zones ([`tier_of`]). A note with no row, bytes that do not hash to
//!   its row, or a record that cannot be opened reads as `L0` (`external_untrusted`): it fails closed. Nothing is ever backfilled
//!   from a note's frontmatter (§24.8 P1-2(b)).
//!
//! One row per note: a later write replaces it, so the record names each note's current bytes only.

use delphi_core::provenance::Tier;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the record lives, relative to the workspace.
pub const RECORD_FILE: &str = "local/note-provenance.db";
/// The store of a staged note (`learn::project_staged`); its id is the note's logical path, `staged/<mission>/<id>.md` (home) or
/// `projects/<project>/staged/<mission>/<id>.md`.
pub const STAGED: &str = "staged";
/// The store of a provisional note (`provisional_notes`); its id is the note's logical path (`Note::rel_path`, or the shelf's).
pub const PROVISIONAL: &str = crate::provisional_notes::ZONE;
/// How long a write or a read waits for another process holding the record.
const BUSY: Duration = Duration::from_millis(250);

/// Who wrote a note, as far as Delphi knows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Writer {
    pub mission: Option<String>,
    pub task: Option<String>,
    pub span: Option<String>,
}

/// One row: the note's tier and writer, for its current bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub tier: Tier,
    pub writer: Writer,
}

/// The SHA-256 of `bytes`, in hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn path(ws_dir: &Path) -> PathBuf {
    ws_dir.join(RECORD_FILE)
}

/// The record opened to write (created when missing), or read only: a lookup never creates or changes it. A record that is not a
/// plain file (a link) is not opened.
fn open(ws_dir: &Path, create: bool) -> Option<Connection> {
    let p = path(ws_dir);
    if std::fs::symlink_metadata(&p).is_ok_and(|m| !m.is_file()) {
        return None;
    }
    if !create {
        let conn = Connection::open_with_flags(&p, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
        conn.busy_timeout(BUSY).ok()?;
        return Some(conn);
    }
    std::fs::create_dir_all(p.parent()?).ok()?;
    let conn = Connection::open_with_flags(&p, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    conn.busy_timeout(BUSY).ok()?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS notes (store TEXT NOT NULL, note_id TEXT NOT NULL, sha256 TEXT NOT NULL, tier TEXT NOT NULL, mission TEXT, task TEXT, span TEXT, PRIMARY KEY (store, note_id));").ok()?;
    Some(conn)
}

/// Record that the daemon wrote `bytes` as note `id` of `store`, at `tier`, by `writer`. Replaces the note's earlier row. An error
/// leaves the note without a row for these bytes, so it reads as `L0`.
pub fn record(ws_dir: &Path, store: &str, id: &str, bytes: &[u8], tier: Tier, writer: &Writer) -> Result<(), String> {
    let conn = open(ws_dir, true).ok_or_else(|| format!("{} could not be opened", RECORD_FILE))?;
    conn.execute(
        "INSERT OR REPLACE INTO notes(store, note_id, sha256, tier, mission, task, span) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![store, id, sha256(bytes), tier.as_str(), writer.mission, writer.task, writer.span],
    )
    .map(|_| ())
    .map_err(|e| format!("{}: {e}", RECORD_FILE))
}

/// [`record`], logging a failure instead of returning it: a daemon write of a note never fails for its record. `false` on a failure.
pub fn record_or_log(ws_dir: &Path, store: &str, id: &str, bytes: &[u8], tier: Tier, writer: &Writer) -> bool {
    match record(ws_dir, store, id, bytes, tier, writer) {
        Ok(()) => true,
        Err(e) => {
            delphi_core::elog::warn("engine", "note_record", &e, serde_json::json!({"store": store, "id": id}));
            false
        }
    }
}

/// Forget the rows of `store` whose note id is `id` or starts with `id` followed by `/`: the daemon removed or moved that note (or
/// folder), so its old bytes, should they appear there again, read as `L0`. A record that does not exist holds nothing to forget.
pub fn forget(ws_dir: &Path, store: &str, id: &str) {
    if !path(ws_dir).is_file() {
        return;
    }
    let Some(conn) = open(ws_dir, true) else { return };
    let like = format!("{}/%", id.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    if let Err(e) = conn.execute("DELETE FROM notes WHERE store = ?1 AND (note_id = ?2 OR note_id LIKE ?3 ESCAPE '\\')", params![store, id, like]) {
        delphi_core::elog::warn("engine", "note_record", &e.to_string(), serde_json::json!({"store": store, "forget": id}));
    }
}

/// What the index compares to tell that the record changed since it last read the notes: the file's length and modification time,
/// or `absent`. Any write, a deletion or a replacement changes it, and the index then reads every recorded note again.
pub fn fingerprint(ws_dir: &Path) -> String {
    match std::fs::symlink_metadata(path(ws_dir)) {
        Ok(m) if m.is_file() => format!("{}:{}", m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())),
        Ok(_) => "not-a-file".into(),
        Err(_) => "absent".into(),
    }
}

/// The row of note `id` of `store` when its current bytes are exactly `bytes`; `None` for no row, other bytes, or a record that
/// cannot be read.
pub fn row(ws_dir: &Path, store: &str, id: &str, bytes: &[u8]) -> Option<Row> {
    let conn = open(ws_dir, false)?;
    let (hash, tier, mission, task, span): (String, String, Option<String>, Option<String>, Option<String>) = conn
        .query_row("SELECT sha256, tier, mission, task, span FROM notes WHERE store = ?1 AND note_id = ?2", params![store, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()
        .ok()
        .flatten()?;
    (hash == sha256(bytes)).then_some(())?;
    Some(Row { tier: Tier::parse(&tier)?, writer: Writer { mission, task, span } })
}

/// Who wrote note `id` of `store` last, whatever its bytes now are; `None` for no row or a record that cannot be read.
pub fn writer_of(ws_dir: &Path, store: &str, id: &str) -> Option<Writer> {
    let conn = open(ws_dir, false)?;
    let (mission, task, span) = conn.query_row("SELECT mission, task, span FROM notes WHERE store = ?1 AND note_id = ?2", params![store, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().ok().flatten()?;
    Some(Writer { mission, task, span })
}

/// The tier of note `id` of `store` whose bytes are `bytes`: its row's, or `L0` when there is none, the bytes do not match it, or
/// the record cannot be read (§24.8 P1-2(a)).
pub fn tier_of(ws_dir: &Path, store: &str, id: &str, bytes: &[u8]) -> Tier {
    row(ws_dir, store, id, bytes).map_or(Tier::L0, |r| r.tier)
}

/// An in-place rewrite of a note by the daemon: `new` (at `new_id`, which a move to a shelf changes) takes the row of `old` (at
/// `old_id`) when `old` still matches it, never above `cap` (the tier the rewritten note claims, so a rewrite can lower a note and
/// never raise it), and `L0` with no writer otherwise. A move forgets the old id's row. Logged, never returned.
pub fn carry(ws_dir: &Path, store: &str, old_id: &str, old: &[u8], new_id: &str, new: &[u8], cap: Tier) {
    let r = row(ws_dir, store, old_id, old).unwrap_or(Row { tier: Tier::L0, writer: Writer::default() });
    record_or_log(ws_dir, store, new_id, new, r.tier.min(cap), &r.writer);
    if old_id != new_id {
        forget(ws_dir, store, old_id);
    }
}

/// The workspace of an index at `<ws>/local/state.db`; `None` for any other index, whose staged and provisional notes then read as
/// `L0`.
pub fn ws_of_db(db: Option<&Path>) -> Option<PathBuf> {
    let db = db?;
    let local = db.parent().filter(|p| p.file_name().is_some_and(|n| n == "local") && db.file_name().is_some_and(|n| n == "state.db"))?;
    local.parent().map(Path::to_path_buf)
}

/// The store a zone of the index takes its notes' tiers from, if it is one of the record's.
pub fn store_of_zone(zone: &str) -> Option<&'static str> {
    match zone {
        "staged" => Some(STAGED),
        z if z == crate::provisional_notes::ZONE => Some(PROVISIONAL),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn writer() -> Writer {
        Writer { mission: Some("m1".into()), task: Some("t1".into()), span: Some("s1".into()) }
    }

    /// spec 058 AC-A12-2 (§24.8 P1-2(a)): a note's tier is the row for its exact bytes; other bytes, no row, or no record read `L0`.
    #[test]
    fn ac_a12_2_a_note_reads_its_row_only_for_the_exact_bytes_and_l0_otherwise() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/n1.md", b"x"), Tier::L0, "no record at all");
        record(t.path(), STAGED, "staged/m1/n1.md", b"the bytes", Tier::L3, &writer()).unwrap();
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/n1.md", b"the bytes"), Tier::L3);
        assert_eq!(row(t.path(), STAGED, "staged/m1/n1.md", b"the bytes").unwrap().writer, writer());
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/n1.md", b"the bytes "), Tier::L0, "one byte more");
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/n2.md", b"the bytes"), Tier::L0, "another note with the same bytes");
        assert_eq!(tier_of(t.path(), PROVISIONAL, "staged/m1/n1.md", b"the bytes"), Tier::L0, "another store");
        // A later write replaces the row: the old bytes no longer read at its tier.
        record(t.path(), STAGED, "staged/m1/n1.md", b"new bytes", Tier::L0, &Writer::default()).unwrap();
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/n1.md", b"the bytes"), Tier::L0);
    }

    /// spec 058 AC-A12-2: a record that cannot be read fails closed.
    #[test]
    fn ac_a12_2_a_record_that_cannot_be_read_reads_l0() {
        let t = tempfile::tempdir().unwrap();
        record(t.path(), STAGED, "a", b"b", Tier::L3, &writer()).unwrap();
        std::fs::write(path(t.path()), b"not a database").unwrap();
        assert_eq!(tier_of(t.path(), STAGED, "a", b"b"), Tier::L0);
    }

    /// spec 058 AC-A12-2, the reading of §24.8 P1-2(a) for in-place edits: a rewrite carries the tier only from bytes that match.
    #[test]
    fn ac_a12_2_an_in_place_rewrite_carries_the_tier_only_from_matching_bytes() {
        let t = tempfile::tempdir().unwrap();
        record(t.path(), PROVISIONAL, "p/a.md", b"v1", Tier::L3, &writer()).unwrap();
        carry(t.path(), PROVISIONAL, "p/a.md", b"v1", "p/a.md", b"v2", Tier::L5);
        assert_eq!(row(t.path(), PROVISIONAL, "p/a.md", b"v2").unwrap(), Row { tier: Tier::L3, writer: writer() });
        // The file was changed by something other than the daemon: its bytes match no row, so the rewrite is L0.
        carry(t.path(), PROVISIONAL, "p/a.md", b"edited by hand", "p/a.md", b"v3", Tier::L5);
        assert_eq!(tier_of(t.path(), PROVISIONAL, "p/a.md", b"v3"), Tier::L0);
        // A move to a shelf carries the row to the shelf's path.
        record(t.path(), PROVISIONAL, "p/b.md", b"b", Tier::L3, &writer()).unwrap();
        carry(t.path(), PROVISIONAL, "p/b.md", b"b", "p/expired/b.md", b"b shelved", Tier::L5);
        assert_eq!(tier_of(t.path(), PROVISIONAL, "p/expired/b.md", b"b shelved"), Tier::L3);
        assert_eq!(tier_of(t.path(), PROVISIONAL, "p/b.md", b"b"), Tier::L0, "the move forgot the live path's row");
        // A rewrite that lowers the note's own tier lowers the row; one that claims more does not raise it.
        record(t.path(), PROVISIONAL, "p/c.md", b"c", Tier::L3, &writer()).unwrap();
        carry(t.path(), PROVISIONAL, "p/c.md", b"c", "p/c.md", b"c2", Tier::L0);
        assert_eq!(tier_of(t.path(), PROVISIONAL, "p/c.md", b"c2"), Tier::L0);
    }

    /// spec 058 AC-A12-2: forgetting a note or a folder takes its rows only, and a lookup never creates the record.
    #[test]
    fn ac_a12_2_forget_takes_a_note_or_a_folder_and_a_lookup_creates_nothing() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/a.md", b"a"), Tier::L0);
        assert!(!path(t.path()).exists(), "a lookup created the record");
        for id in ["staged/m1/a.md", "staged/m1/b.md", "staged/m10/a.md", "staged/m1_x/a.md"] {
            record(t.path(), STAGED, id, b"a", Tier::L3, &writer()).unwrap();
        }
        forget(t.path(), STAGED, "staged/m1/a.md");
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/a.md", b"a"), Tier::L0);
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/b.md", b"a"), Tier::L3);
        forget(t.path(), STAGED, "staged/m1");
        assert_eq!(tier_of(t.path(), STAGED, "staged/m1/b.md", b"a"), Tier::L0);
        assert_eq!((tier_of(t.path(), STAGED, "staged/m10/a.md", b"a"), tier_of(t.path(), STAGED, "staged/m1_x/a.md", b"a")), (Tier::L3, Tier::L3), "only that folder");
    }

    #[test]
    fn the_workspace_of_an_index_is_found_only_for_its_own_state_db() {
        assert_eq!(ws_of_db(Some(Path::new("/w/local/state.db"))), Some(PathBuf::from("/w")));
        assert_eq!(ws_of_db(Some(Path::new("/w/other/state.db"))), None);
        assert_eq!(ws_of_db(Some(Path::new("/w/local/x.db"))), None);
        assert_eq!(ws_of_db(None), None);
    }
}
