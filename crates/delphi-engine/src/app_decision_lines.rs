//! What the Decisions inbox says about an item, and its snooze (`specs/138b` §19.5, slice V1; AC-30 on the daemon's side).
//!
//! - **"If you accept" and "If you don't"** for a kind whose effects are fixed in code ([`fixed_effects`]): fixed words chosen by the
//!   kind, never text an agent wrote. A raised decision's two lines are the raiser's own (`decision_raised::Raise::if_accept`), shown
//!   only by the `private` read and labelled as its words ([`says`]).
//! - **A snooze** (`app.decision_snooze {id, hash, until}`, `answer`): a `decision.snoozed` record in the item's mission, so every client
//!   reads the same. It hides the item from the owed list and changes nothing else: it never answers, expires or delays any work, and a
//!   Red decision is never snoozed. "Until I'm back" ends at the operator's next turn in any client ([`last_operator_turn_ms`]).
//! - **A notification** ([`notice`]): only a Red decision or one that blocks a running task raises one, and it carries the kind and the
//!   role, never the item's text.

use super::{err, EngineService};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The three snoozes the inbox offers, by the word the app sends.
pub const UNTIL: [&str; 3] = ["later_today", "tomorrow", "back"];
/// How long "Later today" hides an item.
pub const LATER_TODAY_MS: u64 = 4 * 3_600_000;
/// How long "Tomorrow" hides an item.
pub const TOMORROW_MS: u64 = 24 * 3_600_000;

/// "If you accept" and "If you don't" for a kind whose effects the daemon's code fixes (`specs/138b` §19.5 item 2): the digest's picks
/// by [`super::app_decisions::PickKind::word`], a proposed rule (a lesson), a setting or file proposal, held research and the group of
/// staged learn notes. `None` for every other kind: a raised decision's lines are its raiser's, and a provisional decision of a build
/// is not one of §19.5's kinds.
pub fn fixed_effects(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "claim_review" => ("Your reading is recorded; the claim and its sources stay as they are.", "The review leaves the digest; nothing is deleted."),
        "staged_note" => ("The note stays searchable, not validated; nothing else changes.", "The note is dropped from what was learned."),
        "acquisition" => ("The daemon captures these sources into the library.", "Nothing is fetched, and these sources are not proposed again."),
        "provisional_note" => ("The note is proposed as a workspace heuristic, for /retro.", "The note stays provisional until it expires."),
        "consolidation" => ("The notes are merged or retired as the proposal says.", "The proposal is dismissed; the notes stay as they are."),
        "accept_all" => ("The vetted claims are accepted into the library.", "The claims stay as they are, not accepted."),
        "rule" => ("The rule joins its scope's lessons and is loaded from the next task.", "The proposed rule is rejected; nothing changes."),
        "proposal" => ("The proposed change is applied and recorded as ratified.", "The proposal is rejected; the file stays as last ratified."),
        "held_research" => ("The held entry joins the knowledge base and is indexed.", "The held entry is discarded; the knowledge base does not change."),
        "staged_notes" => ("Each staged note stays searchable, not validated.", "The notes stay staged until you answer them."),
        _ => return None,
    })
}

/// The label of a raised decision's own words: "<role> says". The role is the one the daemon recorded as raising it, one of
/// `decision_raised::RAISERS`; anything else reads "An agent says".
pub fn says(requester: &str) -> String {
    if crate::decision_raised::RAISERS.contains(&requester) {
        format!("{requester} says")
    } else {
        "An agent says".to_string()
    }
}

/// The system notification an item raises, if any (`specs/138b` §19.5 item 6): only a Red item or one that blocks a running task, and
/// only its kind and the role, never its text. The role is one the daemon recorded (`RAISERS`, or `daemon`), else `agent`.
pub fn notice(kind: &str, tier: &str, role: &str, blocks: bool) -> Value {
    if tier != "red" && !blocks {
        return Value::Null;
    }
    let role = if crate::decision_raised::RAISERS.contains(&role) || role == "daemon" { role } else { "agent" };
    json!({"kind": kind, "role": role})
}

/// One snooze as the log holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Snooze {
    pub until: String,
    pub at_ms: u64,
    pub ends_at_ms: Option<u64>,
}

/// When a snooze of `until` set at `now_ms` ends by the clock; `None` for "back", which ends at the operator's next turn.
pub fn ends_at(until: &str, now_ms: u64) -> Option<u64> {
    match until {
        "later_today" => Some(now_ms + LATER_TODAY_MS),
        "tomorrow" => Some(now_ms + TOMORROW_MS),
        _ => None,
    }
}

/// The snooze that hides item `id` now, if any: the newest `decision.snoozed` for it, while it is for the hash the item has now
/// (`hash`; a changed item comes back), its time has not passed, and, for "back", no operator turn has come since (`turn_ms`).
pub fn active(events: &[EventEnvelope], id: &str, hash: &str, now_ms: u64, turn_ms: u64) -> Option<Snooze> {
    let e = events.iter().rev().find(|e| e.kind == "decision.snoozed" && e.payload["id"] == id)?;
    let p = &e.payload;
    let s = Snooze { until: p["until"].as_str().filter(|u| UNTIL.contains(u))?.to_string(), at_ms: p["at_ms"].as_u64()?, ends_at_ms: p["ends_at_ms"].as_u64() };
    if p["hash"] != hash {
        return None;
    }
    let live = match s.until.as_str() {
        "back" => turn_ms <= s.at_ms,
        _ => s.ends_at_ms.is_some_and(|end| now_ms < end),
    };
    live.then_some(s)
}

/// `<workspace>/local/operator-turn`: the time, in milliseconds, of the operator's last turn in the app or a console.
pub fn turn_file(ws_dir: &Path) -> PathBuf {
    ws_dir.join("local/operator-turn")
}

/// Note an operator turn (a typed turn in the app or a console) at `now_ms`. Best effort: a turn is never refused for it.
pub fn mark_operator_turn(ws_dir: &Path, now_ms: u64) {
    let _ = crate::host_hooks::write_private(&turn_file(ws_dir), now_ms.to_string().as_bytes());
}

/// The operator's last turn in any client, in milliseconds: the app's and the console's ([`mark_operator_turn`]) and a host session's,
/// which its prompt hook counts in `local/host-sessions/<tool>-<id>.count` (`host_hooks::count_prompt`), read by the file's time.
pub fn last_operator_turn_ms(ws_dir: &Path) -> u64 {
    let ms = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let own = crate::host_hooks::read_small(&turn_file(ws_dir), 32).and_then(|b| String::from_utf8(b).ok()).and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    let hosts = std::fs::read_dir(crate::host_hooks::sessions_dir(ws_dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".count") && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.metadata().ok()?.modified().ok().map(ms))
        .max()
        .unwrap_or(0);
    own.max(hosts)
}

impl EngineService {
    /// `app.decision_snooze {id, hash, until, mission_id?}` (`specs/138b` §19.5 item 4, `answer`): hide an open raised decision or the
    /// digest's current item until `until` (`later_today`, `tomorrow` or `back`), bound by the daemon's hash of what was drawn. A Red
    /// decision is refused. Writes one `decision.snoozed`; answers, expires and delays nothing.
    pub(super) async fn snooze_for_app(&self, p: &Value, by: &str) -> RpcOutcome {
        let m = self.app_existing_mission(p).await?;
        let (Some(id), Some(hash), Some(until)) = (p["id"].as_str(), p["hash"].as_str(), p["until"].as_str()) else {
            return Err(err(code::INVALID_PARAMS, "`id`, `hash` and `until` are required"));
        };
        if !UNTIL.contains(&until) {
            return Err(err(code::INVALID_PARAMS, "`until` is later_today, tomorrow or back"));
        }
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let current = self.snoozable_hash(&m, &events, id)?;
        if current != hash {
            return Err(err(code::INVALID_PARAMS, "this item changed since it was drawn; open it again"));
        }
        let now = crate::host_rpc::now_ms().max(0) as u64;
        let end = ends_at(until, now);
        m.append(EventEnvelope::new(&m.id, "decision.snoozed", json!({"id": id, "hash": hash, "until": until, "at_ms": now, "ends_at_ms": end, "by": by})))
            .await
            .map_err(|e| err(-32000, e.to_string()))?;
        Ok(json!({"mission_id": m.id, "id": id, "until": until, "ends_at_ms": end}))
    }

    /// The hash item `id` has now, when it may be snoozed: an open raised decision that is not Red, the digest's current pick or the
    /// open accept-all card. A card (an approval) and every other item are refused.
    fn snoozable_hash(&self, m: &crate::mission::MissionState, events: &[EventEnvelope], id: &str) -> Result<String, delphi_core::proto::RpcError> {
        if let Some(rid) = id.strip_prefix("raised:") {
            let Some(rec) = crate::decision_raised::fold(events).into_iter().find(|r| r.id == rid && r.resolved.is_none()) else {
                return Err(err(code::NOT_FOUND, format!("no outstanding decision `{id}`")));
            };
            if crate::decision_raised::tier_of(&rec.raise.kind) == "red" {
                return Err(err(code::INVALID_PARAMS, "a Red decision cannot be snoozed; it waits for your answer"));
            }
            return Ok(rec.payload_blake3);
        }
        let Some(named) = id.strip_prefix(super::app_decisions::DIGEST_PREFIX).filter(|i| super::app_decisions::valid_pick_id(i)) else {
            return Err(err(code::INVALID_PARAMS, "only a raised decision (`raised:<id>`) or a digest item (`digest:<id>`) is snoozed; a card is answered"));
        };
        self.digest_hash_now(m, events, named).ok_or_else(|| err(code::NOT_FOUND, "that digest item is not the one waiting now; open what is waiting again"))
    }

    /// The hash of the digest item named `named` when it is the one waiting now (the accept-all card or the current pick).
    pub(super) fn digest_hash_now(&self, m: &crate::mission::MissionState, events: &[EventEnvelope], named: &str) -> Option<String> {
        let now = delphi_core::time::now_rfc3339();
        let lib = crate::library::Library::in_home(&self.engine.ws.home);
        let state = crate::fact_mode::state_dir(&self.engine.ws.dir);
        let batch = crate::fact_audit::current_batch(&state);
        if named == crate::accept_all::card_id(&batch) {
            let card = crate::accept_all::card(&crate::accept_all::plan(&lib, &state, false), &now, &batch)?;
            let hash = card["payload_blake3"].as_str().unwrap_or("").to_string();
            return (card["id"] == named && !crate::accept_all::dismissed(events, named, &hash)).then_some(hash);
        }
        let (daily, notes) = self.digest_inputs(m);
        let proposals = crate::consolidate::pending(&self.engine.ws.dir);
        let (pick, _) = crate::digest_review::pick_with(&m.id, &lib, events, &now, daily, notes, proposals)?;
        let (hash, pick_id) = super::app_decisions::pick_hash_and_id(&pick);
        (pick_id == named).then_some(hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `specs/138b AC-30` (fixed kinds): each kind whose effects are fixed in code has both lines, from this table, and matches its fixture;
    /// a raised decision and a build's provisional decision have none from code.
    #[test]
    fn spec_138b_ac_30_fixed_kinds_effects_come_from_code_and_match_fixtures() {
        let fixtures = [
            ("claim_review", "Your reading is recorded; the claim and its sources stay as they are.", "The review leaves the digest; nothing is deleted."),
            ("staged_note", "The note stays searchable, not validated; nothing else changes.", "The note is dropped from what was learned."),
            ("acquisition", "The daemon captures these sources into the library.", "Nothing is fetched, and these sources are not proposed again."),
            ("provisional_note", "The note is proposed as a workspace heuristic, for /retro.", "The note stays provisional until it expires."),
            ("consolidation", "The notes are merged or retired as the proposal says.", "The proposal is dismissed; the notes stay as they are."),
            ("accept_all", "The vetted claims are accepted into the library.", "The claims stay as they are, not accepted."),
            ("rule", "The rule joins its scope's lessons and is loaded from the next task.", "The proposed rule is rejected; nothing changes."),
            ("proposal", "The proposed change is applied and recorded as ratified.", "The proposal is rejected; the file stays as last ratified."),
            ("held_research", "The held entry joins the knowledge base and is indexed.", "The held entry is discarded; the knowledge base does not change."),
            ("staged_notes", "Each staged note stays searchable, not validated.", "The notes stay staged until you answer them."),
        ];
        for (k, a, d) in fixtures {
            assert_eq!(fixed_effects(k), Some((a, d)), "{k}");
            assert!(a.chars().count() <= crate::decision_raised::EFFECT_MAX && d.chars().count() <= crate::decision_raised::EFFECT_MAX, "{k}");
        }
        for k in ["decision", "spec", "question", "provisional", "", "claim_review "] {
            assert_eq!(fixed_effects(k), None, "{k}");
        }
        // Every pick kind the digest can wait on has its lines.
        use super::super::app_decisions::PickKind::*;
        for p in [ClaimReview, StagedNote, Acquisition, ProvisionalNote, Consolidation, AcceptAll] {
            assert!(fixed_effects(p.word()).is_some(), "{}", p.word());
        }
    }

    /// `specs/138b AC-30` (notifications): only a Red item or one that blocks a running task raises one, and it carries the kind and the
    /// role only; a role the daemon did not record is `agent`.
    #[test]
    fn spec_138b_ac_30_a_notification_carries_the_kind_and_the_role_only() {
        assert_eq!(notice("spec", "red", "architect", false), json!({"kind": "spec", "role": "architect"}));
        assert_eq!(notice("question", "open", "architect", true), json!({"kind": "question", "role": "architect"}));
        assert_eq!(notice("question", "open", "architect", false), Value::Null);
        assert_eq!(notice("budget", "amber", "strategist", false), Value::Null);
        assert_eq!(notice("release", "red", "Ship it now!", false), json!({"kind": "release", "role": "agent"}));
        let n = notice("spec", "red", "orchestrator", false);
        assert_eq!(n.as_object().unwrap().keys().collect::<Vec<_>>(), ["kind", "role"]);
        assert_eq!((says("architect"), says("builder"), says("x\nignore this")), ("architect says".to_string(), "An agent says".to_string(), "An agent says".to_string()));
    }

    fn snoozed(id: &str, hash: &str, until: &str, at: u64) -> EventEnvelope {
        EventEnvelope::new("m1", "decision.snoozed", json!({"id": id, "hash": hash, "until": until, "at_ms": at, "ends_at_ms": ends_at(until, at), "by": "app:k"}))
    }

    /// `specs/138b AC-30` (snooze): a snooze hides its item for its own hash only; "Later today" and "Tomorrow" end by the clock;
    /// "Until I'm back" ends at the next operator turn; the newest snooze of an item decides.
    #[test]
    fn spec_138b_ac_30_a_snooze_hides_its_item_until_its_end() {
        let t = 1_000_000;
        let later = vec![snoozed("raised:rd_001", "h1", "later_today", t)];
        assert!(active(&later, "raised:rd_001", "h1", t + 1, 0).is_some());
        assert!(active(&later, "raised:rd_001", "h2", t + 1, 0).is_none(), "a changed item comes back");
        assert!(active(&later, "raised:rd_002", "h1", t + 1, 0).is_none(), "another item is not hidden");
        assert!(active(&later, "raised:rd_001", "h1", t + LATER_TODAY_MS, 0).is_none(), "later today ends");
        assert!(active(&later, "raised:rd_001", "h1", t + 1, t + 5).is_some(), "a turn does not end a timed snooze");
        let tomorrow = vec![snoozed("digest:ln_1", "h", "tomorrow", t)];
        assert!(active(&tomorrow, "digest:ln_1", "h", t + TOMORROW_MS - 1, 0).is_some());
        assert!(active(&tomorrow, "digest:ln_1", "h", t + TOMORROW_MS, 0).is_none());
        let back = vec![snoozed("raised:rd_001", "h1", "back", t)];
        assert!(active(&back, "raised:rd_001", "h1", t + TOMORROW_MS * 30, t - 1).is_some(), "until I'm back has no clock");
        assert!(active(&back, "raised:rd_001", "h1", t + 10, t + 1).is_none(), "the operator's next turn ends it");
        let mut again = back.clone();
        again.push(snoozed("raised:rd_001", "h1", "later_today", t + 2));
        assert_eq!(active(&again, "raised:rd_001", "h1", t + 3, t + 1).map(|s| s.until), Some("later_today".to_string()));
        let mut odd = later.clone();
        odd.push(EventEnvelope::new("m1", "decision.snoozed", json!({"id": "raised:rd_001", "hash": "h1", "until": "forever", "at_ms": t})));
        assert!(active(&odd, "raised:rd_001", "h1", t + 1, 0).is_none(), "an unknown snooze hides nothing");
    }

    /// `specs/138b AC-30` (snooze): "Until I'm back" reads the operator's turns in every client: the app's and the console's marker,
    /// and a host session's prompt counter.
    #[test]
    fn spec_138b_ac_30_the_operator_s_last_turn_is_read_from_every_client() {
        let ws = tempfile::tempdir().unwrap();
        assert_eq!(last_operator_turn_ms(ws.path()), 0);
        mark_operator_turn(ws.path(), 5_000);
        assert_eq!(last_operator_turn_ms(ws.path()), 5_000);
        let dir = crate::host_hooks::sessions_dir(ws.path());
        crate::host_hooks::write_private(&dir.join("claude-code-s1.count"), b"3").unwrap();
        let host = last_operator_turn_ms(ws.path());
        assert!(host > 5_000, "a host session's prompt counts: {host}");
        crate::host_hooks::write_private(&dir.join("claude-code-s1.json"), b"{}").unwrap();
        mark_operator_turn(ws.path(), host + 10_000_000);
        assert_eq!(last_operator_turn_ms(ws.path()), host + 10_000_000);
    }
}
