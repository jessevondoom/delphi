//! Answering a `source` card from the app, and the two reads the app needs for it (`specs/098` §20.3 R7, §20.9 P1 3, §20.10).
//!
//! - **Who answers.** A trust or reject answer reaches the daemon only through `app.approval_resolve` under the app key's `answer` grant
//!   (`specs/138a` §2.2), or as an operator change of its own through `delphi sources` at a terminal (`crate::operator_sources`). The
//!   console's `decision.resolve` takes `not now` only, because a console call cannot be told apart from `delphi run`, a timer or a tool
//!   call inside `delphi chat`; no model tool reaches either path. **The boundary relied on is the same-user process boundary**: the
//!   app's key is a file of the operator's (mode 0600), so a process running as the operator that reads that file could answer as the
//!   app. Nothing here defends against the operator's own account (`specs/098` §12.1, the stated limit).
//! - **Bound and single-use.** The answer names the card (`raised:<id>` and its mission) and the payload hash the app showed, which
//!   covers the host and the counts (`decision_raised::payload_hash`). A changed card, a card of another kind, or one already answered
//!   is refused whole and writes nothing.
//! - **One at a time, recoverably.** [`ANSWER`] is held from the replay of the card through the change to the operator's list and the
//!   `decision.resolved` line, so of two concurrent answers exactly one commits. The change is idempotent: a restart after the list was
//!   written but before the card was closed leaves the card open, and answering it again completes it without a second change.

use super::{err, EngineService};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::sync::Arc;

/// Held across one source answer (the console's `not now` included), from the replay to the last write.
pub(crate) static ANSWER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The answers a `source` card takes from the app, as `decision` (the §20.10 shape `{"choice", "kind"}` as two string parameters,
/// since every `app.approval_resolve` parameter is a string).
pub const SOURCE_CHOICES: [&str; 3] = ["trust", "reject", "not_now"];

/// The refusal for a second, different answer to an interrupted card. It names the recorded choice and, for `trust`, its kind
/// ("already answered `trust` as `journal`"), the form the app parses to show what was recorded.
fn answered_already(was: &str, kind: Option<&str>) -> String {
    let as_kind = kind.map(|k| format!(" as `{k}`")).unwrap_or_default();
    format!("this card was already answered `{was}`{as_kind}; only that answer can finish it")
}

impl EngineService {
    /// `app.approval_resolve` for a raised `source` card: `approval_id` (`raised:<id>`), `mission_id`, `payload_blake3`, `decision`
    /// (one of [`SOURCE_CHOICES`]) and, with `trust` only, `kind` from the closed list (028 §10.3), never defaulted.
    pub(crate) async fn resolve_source_card(self: &Arc<Self>, p: &Value, by: &str) -> RpcOutcome {
        let bad = |m: &str| Err(err(code::INVALID_PARAMS, m));
        let (Some(id), Some(mission), Some(hash), Some(choice)) = (p["approval_id"].as_str().and_then(|i| i.strip_prefix("raised:")), p["mission_id"].as_str(), p["payload_blake3"].as_str(), p["decision"].as_str()) else {
            return bad("a source card's answer takes `approval_id` (raised:<id>), `mission_id`, `payload_blake3` and `decision`");
        };
        if !SOURCE_CHOICES.contains(&choice) {
            return bad("a source card's `decision` is trust, reject or not_now");
        }
        let kind = p["kind"].as_str();
        match (choice, kind) {
            ("trust", Some(k)) if delphi_adapter::research::trusted::KINDS.contains(&k) => {}
            ("trust", _) => return bad(&format!("`trust` needs a `kind`, one of {}", delphi_adapter::research::trusted::KINDS.join(", "))),
            (_, Some(_)) => return bad("`kind` goes with `trust` only"),
            _ => {}
        }
        let _one = ANSWER.lock().await;
        // The card's mission comes from the daemon's own record of the card, never from the request alone: an id for a mission that
        // does not hold this card is refused before any mission is opened, so an answer cannot create one.
        let state = crate::source_triage::State::load(&self.engine.ws.dir);
        if !state.hosts.values().any(|seen| matches!(&seen.card, Some((c, m, _)) if c == id && m == mission)) {
            return Err(err(code::NOT_FOUND, format!("no outstanding decision `raised:{id}` in mission `{mission}` (a card is answered once)")));
        }
        let m = self.mission(Some(mission)).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let Some(rec) = crate::decision_raised::fold(&events).into_iter().find(|r| r.id == id && r.resolved.is_none()) else {
            return Err(err(code::NOT_FOUND, format!("no outstanding decision `raised:{id}` (a card is answered once)")));
        };
        if rec.raise.kind != "source" {
            return bad("this answer is a source card's; the card is not one");
        }
        if rec.payload_blake3 != hash {
            return bad("the card changed since it was shown; open it again");
        }
        let Some(host) = crate::source_triage::host_of(&format!("https://{}/", rec.raise.related)) else {
            return bad("the card names no host");
        };
        // A card answered once and interrupted before it was closed (the list written, `decision.resolved` not): only that answer
        // may finish it (`specs/098` §20.9 P1 3).
        if let Some((was, was_kind)) = crate::operator_sources::recorded_for_card(&self.engine.ws.home, &format!("raised:{id}")) {
            if was != choice || was_kind.as_deref() != kind {
                return bad(&answered_already(&was, was_kind.as_deref()));
            }
        }
        let change = match (choice, kind) {
            ("trust", Some(k)) => Some(crate::operator_sources::Change::Trust { host: host.clone(), kind: k.to_string() }),
            ("reject", _) => Some(crate::operator_sources::Change::Reject { host: host.clone() }),
            _ => None,
        };
        let mut changed = false;
        if let Some(change) = change {
            let (home, by_s, card) = (self.engine.ws.home.clone(), by.to_string(), format!("raised:{id}"));
            let applied = tokio::task::spawn_blocking(move || crate::operator_sources::apply_to_home(&home, &change, &crate::operator_sources::Via { by: &by_s, card: Some(&card) }))
                .await
                .map_err(|e| err(-32000, e.to_string()))?
                .map_err(|e| err(code::INVALID_PARAMS, e))?;
            changed = applied.changed;
        }
        m.append(EventEnvelope::new(&m.id, "decision.resolved", json!({"id": id, "choice_id": choice, "kind": kind, "note": "", "conditions": [], "by": by, "surface": "app", "payload_blake3": hash})))
            .await
            .map_err(|e| err(-32000, e.to_string()))?;
        {
            let _g = super::SOURCE_TRIAGE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = crate::source_triage::State::load(&self.engine.ws.dir);
            if choice == "not_now" {
                state.snooze(&host, &delphi_core::time::now_rfc3339(), &self.engine.settings.triage);
            } else {
                state.answered(&host);
            }
            let _ = state.save(&self.engine.ws.dir);
        }
        Ok(json!({"ok": true, "id": format!("raised:{id}"), "choice_id": choice, "host": host, "changed": changed}))
    }

    /// `sources.cards`: the open `source` cards of this workspace, counts and fixed labels only (`specs/098` §20.3 R4), each with what
    /// an answer must name: its id, mission and payload hash, its choices and the closed list of kinds.
    pub(crate) async fn sources_cards(&self) -> RpcOutcome {
        let state = crate::source_triage::State::load(&self.engine.ws.dir);
        let mut out = Vec::new();
        for (host, seen) in &state.hosts {
            let Some((id, mission, _)) = &seen.card else { continue };
            let Ok(m) = self.mission(Some(mission)).await else { continue };
            let Ok(events) = m.replay() else { continue };
            let Some(rec) = crate::decision_raised::fold(&events).into_iter().find(|r| &r.id == id && r.resolved.is_none() && r.raise.kind == "source") else { continue };
            out.push(json!({
                "id": format!("raised:{}", rec.id),
                "mission_id": m.id,
                "host": host,
                "host_unicode": crate::source_triage::unicode_of(host),
                "evidence": rec.evidence,
                "payload_blake3": rec.payload_blake3,
                "choices": SOURCE_CHOICES,
                "kinds": delphi_adapter::research::trusted::KINDS,
                "scope": {"trust": "this exact host only, reached only at addresses a search returned", "reject": "this host and its subdomains, never fetched"},
                "raised": rec.at,
            }));
        }
        Ok(json!({"cards": out}))
    }

    /// `sources.blocked`: the hosts the operator rejected, ASCII, each covering its subdomains; what the app marks links with.
    pub(crate) fn sources_blocked(&self) -> RpcOutcome {
        crate::operator_sources::blocked_hosts(&self.engine.ws.home).map(|hosts| json!({"hosts": hosts, "covers_subdomains": true})).map_err(|e| err(-32000, e))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_refusal_names_the_recorded_choice_and_its_kind() {
        assert_eq!(super::answered_already("trust", Some("journal")), "this card was already answered `trust` as `journal`; only that answer can finish it");
        assert_eq!(super::answered_already("reject", None), "this card was already answered `reject`; only that answer can finish it");
    }
}
