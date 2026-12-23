//! Presence: one row per live host session (`specs/001` §6H.2).
//!
//! Kept in the per-machine store (`presence.json`, written to a temporary file and renamed), keyed by (`host`, `session`).
//! The `session-start` and `prompt` hooks write or refresh a row ([`File::register`]); `session-end` sets `ended_ms`, a
//! tombstone, instead of deleting it ([`File::end`]); the expiry pass drops it 30 days later ([`File::expire`]).
//!
//! * **Supersession only on an explicit signal.** A start with a new session id on the same `host_pid` and `host_started`
//!   supersedes an older row of that process only when the start says it replaces one (`source: clear`, or `source: resume`
//!   with a new id on the same live process) or the older row has `ended_ms`. Otherwise both rows stay and a call from that
//!   process binds to neither (two concurrent conversations in one host app fail closed).
//! * **A subagent writes no row** (the caller passes the host's mark): a row for it on the parent's process would lock the
//!   parent out.
//! * **Resume.** A start for a key that already has a row moves that row to the new process in two cases, whether or not the
//!   host says it resumes: the old process is no longer running, or the row is ended or superseded. A move clears `ended_ms` and
//!   `superseded_by`. While the old process still runs and the row is neither, the newcomer gets no row and binds nothing; the
//!   live owner's row is never touched. The key's `taint` rows stay in the store, so a resumed session still carries its label.
//! * **Two clocks.** *Shown as live*: active within 30 minutes and neither superseded nor ended. *Bindable*: neither
//!   superseded nor ended, and the process still running, however old `last_active_ms` is.

use super::{claims, host_id_ok, role_id_ok, session_id_ok, workspace_id_ok, DELIVERABLE_MS, KEEP_MS, LIVE_WINDOW_MS};
use super::binding::HostProc;
use serde::{Deserialize, Serialize};

/// One presence row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub host: String,
    pub session: String,
    pub host_pid: i32,
    pub host_started: u64,
    /// `ws_<16 hex>`: shown by `delphi messages`, never used to decide scope (§6H.2).
    pub workspace: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    /// The role the session last adopted through `get_agent` (§6H.6 item 3); `None` is shown as `role unknown`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub started_ms: u64,
    pub last_active_ms: u64,
    /// Every claim key the session holds, each on the allowlist (`claims`); no key is marked current.
    #[serde(default)]
    pub claims: Vec<String>,
    /// Grows each time the row is created, superseded or moved; a call that bound an earlier value is stale (H2).
    pub generation: u64,
}

impl Row {
    /// Shown as live: active within the display window and neither superseded nor ended (OD-17).
    pub fn shown_live(&self, now_ms: u64) -> bool {
        self.ended_ms.is_none() && self.superseded_by.is_none() && now_ms.saturating_sub(self.last_active_ms) <= LIVE_WINDOW_MS
    }

    /// Bindable: neither superseded nor ended, and its process still running (`running(pid, started)`).
    pub fn bindable(&self, running: &dyn Fn(i32, u64) -> bool) -> bool {
        self.ended_ms.is_none() && self.superseded_by.is_none() && running(self.host_pid, self.host_started)
    }

    /// "Recently live" (for `to: session:<id>`): not superseded, and not ended or ended within the 7-day expiry.
    pub fn recently_live(&self, now_ms: u64) -> bool {
        self.superseded_by.is_none() && self.ended_ms.is_none_or(|e| now_ms.saturating_sub(e) <= DELIVERABLE_MS)
    }

    /// Whether every field is in its charset: a row read back from the file is shown only if it is.
    pub fn valid(&self) -> bool {
        host_id_ok(&self.host)
            && session_id_ok(&self.session)
            && workspace_id_ok(&self.workspace)
            && self.role.as_deref().is_none_or(role_id_ok)
            && self.superseded_by.as_deref().is_none_or(session_id_ok)
    }
}

/// What a start says about itself (the hook's `source`). `Prompt` is the `prompt` hook, which carries no replacement signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Startup,
    Resume,
    Clear,
    Compact,
    Prompt,
}

impl Source {
    /// The host's own word (`startup`, `resume`, `clear`, `compact`); anything else is a start with no signal.
    pub fn from_hook(source: Option<&str>) -> Source {
        match source {
            Some("resume") => Source::Resume,
            Some("clear") => Source::Clear,
            Some("compact") => Source::Compact,
            _ => Source::Startup,
        }
    }
}

/// One `session-start` or `prompt` hook's facts.
#[derive(Debug, Clone)]
pub struct Start<'a> {
    pub host: &'a str,
    /// Read from the hook's input, never from the environment (§6H.6 item 2).
    pub session: &'a str,
    pub proc: HostProc,
    pub workspace: &'a str,
    pub source: Source,
    /// The host marked this hook call as a subagent's (§6H.6 item 6): nothing is written.
    pub subagent: bool,
    pub now_ms: u64,
}

/// What a start did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Created,
    Refreshed,
    /// The row moved to the new process (a resume): `ended_ms` and `superseded_by` are cleared.
    Moved,
    /// Nothing was written for this start.
    NoRow(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The call is a subagent's.
    Subagent,
    /// A row of this key belongs to a process that still runs; the newcomer binds nothing.
    OwnerLive,
    /// A field is outside its charset.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub action: Action,
    /// The sessions this start superseded (`/clear`, an in-process resume, or an ended row).
    pub superseded: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    #[serde(default)]
    pub rows: Vec<Row>,
}

impl File {
    pub fn find(&self, host: &str, session: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.host == host && r.session == session)
    }

    /// Write or refresh the row of a `session-start` or `prompt` hook. `running(pid, started)` says whether a process runs.
    pub fn register(&mut self, s: &Start, running: &dyn Fn(i32, u64) -> bool) -> Outcome {
        let none = |why| Outcome { action: Action::NoRow(why), superseded: Vec::new() };
        if s.subagent {
            return none(Why::Subagent);
        }
        if !(host_id_ok(s.host) && session_id_ok(s.session) && workspace_id_ok(s.workspace)) {
            return none(Why::Invalid);
        }
        let same = |r: &Row| r.host_pid == s.proc.pid && r.host_started == s.proc.started;
        if let Some(i) = self.rows.iter().position(|r| r.host == s.host && r.session == s.session) {
            let r = &mut self.rows[i];
            if same(r) && r.ended_ms.is_none() && r.superseded_by.is_none() {
                r.last_active_ms = s.now_ms;
                r.workspace = s.workspace.to_string();
                return Outcome { action: Action::Refreshed, superseded: Vec::new() };
            }
            let gone = !running(r.host_pid, r.host_started);
            if gone || r.ended_ms.is_some() || r.superseded_by.is_some() {
                r.host_pid = s.proc.pid;
                r.host_started = s.proc.started;
                r.workspace = s.workspace.to_string();
                r.ended_ms = None;
                r.superseded_by = None;
                r.last_active_ms = s.now_ms;
                r.generation += 1;
                return Outcome { action: Action::Moved, superseded: Vec::new() };
            }
            return none(Why::OwnerLive);
        }
        let replaces = matches!(s.source, Source::Clear | Source::Resume);
        let mut superseded = Vec::new();
        for r in self.rows.iter_mut().filter(|r| r.host == s.host && r.host_pid == s.proc.pid && r.host_started == s.proc.started) {
            if r.superseded_by.is_none() && (replaces || r.ended_ms.is_some()) {
                r.superseded_by = Some(s.session.to_string());
                r.generation += 1;
                superseded.push(r.session.clone());
            }
        }
        self.rows.push(Row {
            host: s.host.to_string(),
            session: s.session.to_string(),
            host_pid: s.proc.pid,
            host_started: s.proc.started,
            workspace: s.workspace.to_string(),
            ended_ms: None,
            superseded_by: None,
            role: None,
            started_ms: s.now_ms,
            last_active_ms: s.now_ms,
            claims: Vec::new(),
            generation: 1,
        });
        Outcome { action: Action::Created, superseded }
    }

    /// `session-end`: set `ended_ms` (a tombstone) instead of deleting the row. Whether a row was ended.
    pub fn end(&mut self, host: &str, session: &str, now_ms: u64) -> bool {
        match self.rows.iter_mut().find(|r| r.host == host && r.session == session) {
            Some(r) if r.ended_ms.is_none() => {
                r.ended_ms = Some(now_ms);
                true
            }
            _ => false,
        }
    }

    /// `session-end` from the process `proc`: ends the row only when that process owns it (its `host_pid` and `host_started`), so a
    /// duplicate resume that was refused a row cannot end the live owner's row when it exits (review of #1409). Whether a row ended.
    pub fn end_owned(&mut self, host: &str, session: &str, proc: &HostProc, now_ms: u64) -> bool {
        match self.rows.iter_mut().find(|r| r.host == host && r.session == session) {
            Some(r) if r.ended_ms.is_none() && r.host_pid == proc.pid && r.host_started == proc.started => {
                r.ended_ms = Some(now_ms);
                true
            }
            _ => false,
        }
    }

    /// The role the session adopted through `get_agent` (§6H.6 item 3). A string that is not a role ID is refused.
    pub fn set_role(&mut self, host: &str, session: &str, role: &str) -> bool {
        match self.rows.iter_mut().find(|r| r.host == host && r.session == session) {
            Some(r) if role_id_ok(role) => {
                r.role = Some(role.to_string());
                true
            }
            _ => false,
        }
    }

    /// Set the claim keys the session holds. Each is checked at write (§6H.2 item 1): the keys that fail are dropped, and the
    /// number dropped is returned. The holder is never an argument.
    pub fn set_claims(&mut self, host: &str, session: &str, keys: &[String]) -> Option<usize> {
        let ok = claims::allowed(keys);
        let r = self.rows.iter_mut().find(|r| r.host == host && r.session == session)?;
        let dropped = keys.len().saturating_sub(ok.len());
        r.claims = ok;
        Some(dropped)
    }

    /// The expiry pass: drops a row 30 days after `ended_ms`, and a row that never ended (a crash) whose process is gone and
    /// that has been silent for 30 days. Whether anything was dropped.
    pub fn expire(&mut self, now_ms: u64, running: &dyn Fn(i32, u64) -> bool) -> bool {
        let before = self.rows.len();
        self.rows.retain(|r| match r.ended_ms {
            Some(e) => now_ms.saturating_sub(e) < KEEP_MS,
            None => now_ms.saturating_sub(r.last_active_ms) < KEEP_MS || running(r.host_pid, r.host_started),
        });
        self.rows.len() != before
    }
}
