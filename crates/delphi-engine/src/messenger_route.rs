//! The messenger in the engine (`specs/001` §6E.3, slice A6-S2): every message between agents that the daemon carries is
//! wrapped by [`wrap`] when it is accepted from the sender, logged as `messenger.sent`, and checked by [`deliver`] against
//! the payload handed to the receiver: `messenger.delivered`, or `messenger.mismatch` and the fixed line, nothing delivered.
//!
//! * **Agent text only.** A [`Post`] has no origin: the engine can only make `source: agent` envelopes. `source: operator`
//!   needs [`delphi_core::messenger::OperatorWords`], which no code outside `delphi-core` can construct (§6E.2 item 3).
//! * **Set by code.** `route` comes from the daemon's [`RouteFacts`]; `xenia_tier` is always `local` (001-A7).
//! * **Exact or nothing.** A payload over its route's limit is refused by the caller with that limit's error before it is
//!   wrapped; a payload that leaves its scope is refused whole with R8's line ([`delphi_core::messenger::scope_check`]).
//! * **No model call.** Everything here is hashing and bookkeeping; nothing in this module reaches a provider (§6E.2 item 4).
//! * **It grants nothing.** No caller reads an approval, a merge instruction or a card's answer out of an envelope (§6E.5).

use delphi_core::event::EventEnvelope;
use delphi_core::messenger::{self as msg, Kind, MessengerEnvelope, Origin, RouteFacts};
use serde_json::{json, Value};
use std::path::Path;

pub const SENT: &str = "messenger.sent";
pub const DELIVERED: &str = "messenger.delivered";
pub const MISMATCH: &str = "messenger.mismatch";

/// `specs/135` §16.3 item 3: a coordination note's free text, at most 200 characters.
pub const NOTE_TEXT_MAX: usize = 200;

/// What the engine hands the messenger. There is no field for `route`, `xenia_tier` or `provenance`.
#[derive(Debug, Clone)]
pub struct Post<'a> {
    pub kind: Kind,
    pub from_role: &'a str,
    pub from_agent_id: Option<&'a str>,
    pub to_role: Option<&'a str>,
    pub facts: RouteFacts<'a>,
    /// `<event kind>:<id>` of the event or file that already holds the payload, so nothing is stored twice.
    pub payload_ref: String,
    /// The exact payload about to be delivered; hashed, never read.
    pub payload: &'a Value,
    pub project: Option<&'a str>,
    pub private: bool,
    /// `Some` when the message leaves its scope (another workspace, another project, a machine-wide file): the project
    /// names the receiving side must not learn of. Then the payload passes [`msg::scope_check`] or is refused whole.
    pub leaves_scope: Option<&'a [String]>,
    pub sent_ms: u64,
}

/// Wrap a message as agent text, refusing a payload that leaves its scope carrying a path or a project's name.
pub fn wrap(ws_dir: &Path, p: &Post) -> Result<MessengerEnvelope, String> {
    if let Some(names) = p.leaves_scope {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        msg::scope_check(p.payload, &names).map_err(|r| r.0)?;
    }
    let workspace = crate::approval::workspace_id(ws_dir);
    let mut facts = p.facts;
    facts.sender.workspace = &workspace;
    if facts.receiver.workspace.is_empty() {
        facts.receiver.workspace = &workspace;
    }
    msg::wrap(&msg::Wrap {
        kind: p.kind,
        from_role: p.from_role,
        from_agent_id: p.from_agent_id,
        to_role: p.to_role,
        facts,
        origin: Origin::Agent,
        payload_ref: &p.payload_ref,
        payload: p.payload,
        project: p.project,
        private: p.private,
        sent_ms: p.sent_ms,
    })
    .map_err(|e| e.to_string())
}

/// `messenger.sent`: the envelope, the payload by reference only.
pub fn sent_event(mission_id: &str, env: &MessengerEnvelope) -> EventEnvelope {
    EventEnvelope::new(mission_id, SENT, json!({"envelope": env}))
}

/// What delivery found.
#[derive(Debug, Clone)]
pub enum Delivery {
    /// The payload is what was wrapped: hand it over, and log the event.
    Delivered(EventEnvelope),
    /// It changed in transit: deliver nothing, log the event, and give the receiver and the sender `line`.
    Changed { event: EventEnvelope, line: String },
}

impl Delivery {
    pub fn event(&self) -> &EventEnvelope {
        match self {
            Delivery::Delivered(e) | Delivery::Changed { event: e, .. } => e,
        }
    }

    /// The fixed refusal, when nothing may be delivered.
    pub fn refusal(&self) -> Option<&str> {
        match self {
            Delivery::Delivered(_) => None,
            Delivery::Changed { line, .. } => Some(line),
        }
    }
}

/// §6E.3 items 2 and 4: recompute the hash over the payload about to be handed to `reader` (the receiving session).
pub fn deliver(mission_id: &str, env: &MessengerEnvelope, payload: &Value, reader: &str) -> Delivery {
    let base = json!({"envelope_id": env.envelope_id, "route": env.route, "kind": env.kind, "content_blake3": env.content_blake3, "to_session": reader});
    if env.content_matches(payload) {
        Delivery::Delivered(EventEnvelope::new(mission_id, DELIVERED, base))
    } else {
        let mut p = base;
        p["received_blake3"] = json!(crate::approval::payload_blake3(payload));
        Delivery::Changed { event: EventEnvelope::new(mission_id, MISMATCH, p), line: msg::mismatch_line(&env.envelope_id) }
    }
}

/// `specs/001` §6E.4 item 3 (A6-S4): a host renders its own transcript, so a host tool result that carries a `cross_session`
/// envelope carries the relay line as `relay`, beside its `display` line, for the host model to print first. An `internal`
/// envelope adds nothing. The line is drawn from the envelope's code-set fields and `name` (the viewer's theme, role ID to
/// display name) by [`msg::relay_line`]; nothing in `result` is read. A host's `request_help` answer never calls this (OD-A7:
/// its author's `display` line already says who wrote it).
pub fn attach_relay(result: &mut Value, env: &MessengerEnvelope, name: &dyn Fn(&str) -> Option<String>) {
    if let Some(line) = msg::relay_line(env, name) {
        result["relay"] = json!(line);
    }
}

/// [`attach_relay`] in the workspace's active theme, resolved now: a theme switch changes the next result's line and nothing stored.
pub fn attach_relay_for(result: &mut Value, env: &MessengerEnvelope, ws_dir: &Path, home: &Path) {
    attach_relay(result, env, &|role| Some(crate::research_host::display_name(ws_dir, home, role)));
}

/// The envelope the daemon logged for the latest handoff a host session left (`messenger.sent` of kind `handoff` in that session's
/// log), which is what a reader is checked against. The copy beside the handoff (`handoff.envelope.json`) is a file anyone with the
/// session folder can rewrite or delete: an envelope read from it could claim `source: operator` or a changed hash, and a deleted
/// one would let a changed handoff through as if it predated envelopes (found by A6-S5). `None` when the log holds none (a handoff
/// left before envelopes existed).
pub fn logged_handoff_envelope(session_dir: &Path) -> Option<MessengerEnvelope> {
    let events = delphi_core::log::replay(session_dir).ok()?;
    events.iter().rev().filter(|e| e.kind == SENT).filter_map(|e| MessengerEnvelope::parse(&e.payload["envelope"]).ok()).find(|e| e.kind == Kind::Handoff)
}

/// A coordination note (`specs/135` §16.3; OD-A4): a session-to-session message outside any mission, left in the
/// machine-wide `forge/notes.json` for whichever session reads it, so it is `cross_session` and leaves its scope. The
/// note writer stores the envelope beside the note. `names` are the registered projects other than the writer's own.
pub fn note_envelope(ws_dir: &Path, by_session: &str, by_role: &str, note: &Value, names: &[String], sent_ms: u64) -> Result<MessengerEnvelope, String> {
    if let Some(t) = note["text"].as_str().filter(|t| t.chars().count() > NOTE_TEXT_MAX) {
        return Err(format!("`--text` is at most {NOTE_TEXT_MAX} characters; this one is {}", t.chars().count()));
    }
    let any = msg::Place { workspace: "", session: msg::ANY_SESSION, mission: None };
    let facts = RouteFacts::upward(msg::Place { workspace: "", session: by_session, mission: None }, any, &[], None);
    let id = note["id"].as_str().unwrap_or("new");
    wrap(ws_dir, &Post { kind: Kind::CoordinationNote, from_role: by_role, from_agent_id: None, to_role: None, facts, payload_ref: format!("forge.note:{id}"), payload: note, project: None, private: false, leaves_scope: Some(names), sent_ms })
}

#[cfg(test)]
#[path = "messenger_route_tests.rs"]
mod tests;
