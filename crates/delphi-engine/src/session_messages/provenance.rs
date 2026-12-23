//! The read-time provenance function (`specs/001` §6H.6 item 1, OD-19): a **label**, not a gate. It answers one question for a
//! record a session wrote (a `writer` captured when the write began): *did this session read messages from other sessions before
//! it wrote this?* It gates, asks and refuses nothing.
//!
//! Three results: [`Provenance::After`] (it did, from whom), [`Provenance::NoMessagesRead`] (the store shows none), and
//! [`Provenance::Unknown`] (the store cannot say: say so, never guess). The answer comes from `taint` rows only, so it holds
//! after the `sent` and `read` rows expire (AC-H3), and it is unknown, not "none", whenever the rows could be incomplete:
//! no writer, an unreadable store, a different `store_id` (the store was replaced), a gap in `taint_seq` up to the writer's
//! `seen_taint_seq`, or a tail torn by a crash.

use super::binding::{self, HostProc};
use super::store::{Access, Body, Store};
use super::{host_id_ok, role_id_ok, session_id_ok, Messaging, ProjectKey};
use std::path::Path;
use std::time::Duration;

/// What a writing session captures when a write begins (§6H.6 item 1): which store, which session, and how far its `taint` rows had
/// counted. It is a few short fields, never message text.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Writer {
    pub project_key: String,
    pub store_id: String,
    pub host: String,
    pub session: String,
    pub seen_taint_seq: u64,
    pub arrived_ms: u64,
}

/// Why a record whose only reads were tombstoned is `unknown` (§6H.6 item 1).
pub const REMOVED: &str = "a read was removed by the operator";

/// The label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provenance {
    /// The writer read `count` messages from other sessions (before the write began), from these senders (at most three shown,
    /// then `more`). `removed` counts the messages behind `taint` rows the operator removed: the count is then partial.
    After { count: usize, senders: Vec<String>, more: usize, removed: usize },
    NoMessagesRead,
    Unknown(String),
}

impl std::fmt::Display for Provenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // The words of §6H.6 item 1: `after N messages` with the senders, `(M removed by the operator)` when partial.
            Provenance::After { count, senders, more, removed } => {
                let mut list = senders.join(", ");
                if *more > 0 {
                    list.push_str(&format!(", +{more}"));
                }
                if *removed > 0 {
                    write!(f, "after {count} messages ({removed} removed by the operator); from {list}")
                } else {
                    write!(f, "after {count} messages; from {list}")
                }
            }
            Provenance::NoMessagesRead => write!(f, "no messages read"),
            Provenance::Unknown(why) if why == REMOVED => write!(f, "unknown ({why})"),
            Provenance::Unknown(_) => write!(f, "unknown"),
        }
    }
}

/// Capture the `writer` for the session bound to `proc`: **one try at the lock, no wait**, so a held lock never delays a write; the
/// field is then simply omitted (`None`), and the label will read `unknown`. `None` also when the store is absent, the process
/// binds to no single session, or the store cannot be read.
pub fn capture_writer(on: &Messaging, home: &Path, key: &ProjectKey, proc: &HostProc, now_ms: u64) -> Option<Writer> {
    let store = Store::open(on, home, key, false).ok()?;
    store
        .transact(Access::Read, Duration::ZERO, now_ms, |tx| {
            let row = binding::bind(&tx.presence().rows, proc, &binding::process_running).map_err(|_| super::Error::Invalid("not bound".into()))?;
            let store_id = tx.store_id().ok_or_else(|| super::Error::NoStore("no store_id".into()))?.to_string();
            if tx.torn() {
                return Err(super::Error::Corrupt("torn".into()));
            }
            Ok(Writer { project_key: key.as_str().to_string(), store_id, host: row.host.clone(), session: row.session.clone(), seen_taint_seq: tx.last_taint_seq(), arrived_ms: now_ms })
        })
        .ok()
}

fn sender_label(host: &str, session: &str, role: &str) -> String {
    if !host_id_ok(host) || !session_id_ok(session) {
        return "unknown sender".into();
    }
    let role = if role == delphi_core::messenger::HOST_ROLE {
        "role unknown".to_string()
    } else if role_id_ok(role) {
        role.to_string()
    } else {
        "role unknown".to_string()
    };
    format!("{role} @ {host}:{session}")
}

/// The label for a record written by `writer` (§6H.6 item 1). Reads the store under the lock for `wait`; never writes.
pub fn provenance(on: &Messaging, home: &Path, writer: Option<&Writer>, wait: Duration, now_ms: u64) -> Provenance {
    let Some(w) = writer else { return Provenance::Unknown("no writer was recorded".into()) };
    let Some(key) = ProjectKey::parse(&w.project_key) else { return Provenance::Unknown("the writer's store is not a store".into()) };
    if !host_id_ok(&w.host) || !session_id_ok(&w.session) {
        return Provenance::Unknown("the writer's session is not valid".into());
    }
    let store = match Store::open(on, home, &key, false) {
        Ok(s) => s,
        Err(_) => return Provenance::Unknown("the message store cannot be opened".into()),
    };
    let r = store.transact(Access::Read, wait, now_ms, |tx| {
        if tx.store_id() != Some(w.store_id.as_str()) {
            return Ok(Provenance::Unknown("the message store is not the one this was written against".into()));
        }
        if tx.torn() {
            return Ok(Provenance::Unknown("the message store ends in a torn row".into()));
        }
        // The counter is whole up to what the writer had seen, or the rows could be incomplete.
        let mut seqs: Vec<u64> = tx.rows().iter().filter_map(|r| if let Body::Taint { taint_seq, .. } = &r.body { Some(*taint_seq) } else { None }).collect();
        seqs.sort_unstable();
        let whole = seqs.iter().take_while(|s| **s <= w.seen_taint_seq).copied().eq(1..=w.seen_taint_seq);
        if !whole || seqs.windows(2).any(|p| p[0] == p[1]) {
            return Ok(Provenance::Unknown("the store's read records are incomplete".into()));
        }
        let mut mine: Vec<(u64, &Body)> = tx
            .rows()
            .iter()
            .filter(|r| matches!(&r.body, Body::Taint { taint_seq, host, session, .. } if *taint_seq <= w.seen_taint_seq && *host == w.host && *session == w.session))
            .map(|r| (r.seq, &r.body))
            .collect();
        mine.sort_by_key(|(seq, _)| *seq);
        if mine.is_empty() {
            return Ok(Provenance::NoMessagesRead);
        }
        let mut count = 0usize;
        let mut senders: Vec<String> = Vec::new();
        let mut removed = 0usize;
        for (seq, body) in &mine {
            let Body::Taint { senders: ss, .. } = body else { continue };
            if tx.taint_removed(&w.host, &w.session, *seq) {
                removed += ss.len();
                continue;
            }
            for s in ss {
                count += 1;
                let label = sender_label(&s.host, &s.session, &s.role);
                if !senders.contains(&label) {
                    senders.push(label);
                }
            }
        }
        if count == 0 {
            return Ok(Provenance::Unknown(REMOVED.into()));
        }
        let more = senders.len().saturating_sub(3);
        senders.truncate(3);
        Ok(Provenance::After { count, senders, more, removed })
    });
    r.unwrap_or_else(|_| Provenance::Unknown("the message store cannot be read".into()))
}
