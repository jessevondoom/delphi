//! Decisions and Councils from the desktop app (`specs/138b` §2.2 P2; rows 19 answer, 31, 33).
//!
//! - **Reading one decision** (`app.decision_get`, the `private` grant): a raised decision (`raised:<id>`) or the digest's current pick
//!   (`digest:<pick id>`, or `digest:accept-all-…` for the accept-all card), built from the log and the files as `decision.list` builds
//!   it but **without** its brief: nothing here starts a model call, a job or a write (§2.1 rule 5). Its body is what an agent or the
//!   daemon wrote and can quote the operator, so it is `private`'s alone; the reply says which method answers it and with which choices.
//! - **Answering** (`app.decision_resolve`, `app.digest_answer` under `answer`; `app.digest_review` under `review`; no seat since `specs/138a` §13.2 item 3): the
//!   console's own paths (`resolve_raised`, `digest_act_by`) with `by: app:<key name>`, bound by the daemon's hash of what was drawn. The
//!   digest is split by effect (§6 P11): `app.digest_answer` takes the picks whose app choices only record a reading (a claim review, a
//!   staged learn note: keep or dismiss), `app.digest_review` the picks whose answer acts (an acquisition starts a capture, a consolidation
//!   proposal or a provisional note moves memory, the accept-all card's reject changes validation). Each refuses the other's picks and any
//!   choice not listed for the pick. Choices the app does not offer (a claim's `confirm` or `check`, a note's `promote`) stay the console's.
//! - **Councils** (`app.council_start`, `app.council_follow` under `control`, no seat since `specs/138a` §13.2 item 3): a typed proposition with the console's tier
//!   choice, and the last verdict's next steps followed with an option named by its number. The console's paths.

use super::{err, EngineService};
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::sync::Arc;

/// The prefix of a digest pick's id in the app (`specs/138b` §2.2 P2 item 2).
pub const DIGEST_PREFIX: &str = "digest:";
/// The longest proposition the app's Council form takes, in characters (§2.2 P2 item 3).
pub const PROPOSITION_MAX: usize = 4_000;
/// The longest typed note an app answer to a raised decision carries, in characters: what the daemon keeps of a note
/// (`decision_raised`'s `NOTE_MAX`), so nothing typed is cut silently.
pub const NOTE_MAX: usize = 400;
/// The console's tiers (`council::tier_refusal`).
pub const TIERS: [&str; 3] = ["fast", "workhorse", "frontier"];
/// How many seats an app's Council may name (`GOVERNANCE.md` §3.2: 3 to 5 roles; the engine checks the same).
pub const SEATS_MIN: usize = 3;
pub const SEATS_MAX: usize = 5;

/// A role id as a seat names it: lowercase letters, digits and `-`, starting with a letter, at most 40 characters.
pub fn seat_role_form(r: &str) -> bool {
    (1..=40).contains(&r.len()) && r.as_bytes()[0].is_ascii_lowercase() && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The most options a ruling offers (`council_decision`'s `opt_1` to `opt_5`).
pub const OPTIONS_MAX: u64 = 5;

/// What the app is told when the accept-all card's own checks refuse its answer: fixed words, since those checks can name a claim.
pub const ACCEPT_ALL_REFUSED: &str = "the accept-all card changed, or does not take that answer; open it again";

/// Who answers a digest pick, and so what may be answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestUse {
    /// `digest.act`: every pick, every choice.
    Console,
    /// `app.digest_answer`: the picks whose app choices only record a reading.
    Answer,
    /// `app.digest_review`: the picks whose answer acts.
    Review,
}

/// What a digest pick is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    ClaimReview,
    StagedNote,
    Acquisition,
    ProvisionalNote,
    Consolidation,
    AcceptAll,
}

impl PickKind {
    pub fn of(p: &crate::digest_review::Pick) -> PickKind {
        use crate::digest_review::Pick;
        match p {
            Pick::Review(_) => PickKind::ClaimReview,
            Pick::Note(_) => PickKind::StagedNote,
            Pick::Acquire(_) => PickKind::Acquisition,
            Pick::Provisional(_) => PickKind::ProvisionalNote,
            Pick::Consolidation(_) => PickKind::Consolidation,
        }
    }

    /// The word the app is told: a fixed word, never the pick's text.
    pub fn word(self) -> &'static str {
        match self {
            PickKind::ClaimReview => "claim_review",
            PickKind::StagedNote => "staged_note",
            PickKind::Acquisition => "acquisition",
            PickKind::ProvisionalNote => "provisional_note",
            PickKind::Consolidation => "consolidation",
            PickKind::AcceptAll => "accept_all",
        }
    }

    /// Which app method answers it.
    pub fn app_use(self) -> DigestUse {
        match self {
            PickKind::ClaimReview | PickKind::StagedNote => DigestUse::Answer,
            _ => DigestUse::Review,
        }
    }
}

/// The choices the app may send for a pick of `kind` (`specs/138b` §2.2 P2 item 2): for the record-only picks, keep and dismiss; for
/// the picks that act, the daemon's own choices of the pick (checked again by the pick's own `act`). `None`: every choice the pick has.
fn app_choices(kind: PickKind) -> Option<&'static [&'static str]> {
    match kind {
        PickKind::ClaimReview | PickKind::StagedNote => Some(&["keep", "dismiss"]),
        _ => None,
    }
}

/// Whether `using` may answer a pick of `kind` with `choice`. The console may answer anything (the pick's own `act` checks the choice).
pub fn digest_allows(using: DigestUse, kind: PickKind, choice: &str) -> Result<(), RpcError> {
    if using == DigestUse::Console {
        return Ok(());
    }
    if kind.app_use() != using {
        return Err(err(
            code::INVALID_PARAMS,
            match using {
                DigestUse::Answer => "this digest item acts when answered: it is answered with `app.digest_review`, which needs the `review` grant",
                _ => "this digest item only records a reading: it is answered with `app.digest_answer`",
            },
        ));
    }
    match app_choices(kind) {
        Some(allowed) if !allowed.contains(&choice) => Err(err(code::INVALID_PARAMS, format!("from the app this digest item takes {}; its other choices are the console's", allowed.join(" or ")))),
        _ => Ok(()),
    }
}

/// The pick id an app call names (`digest:<pick id>`, required from the app, of the form `[A-Za-z0-9._-]{1,128}`), or `None` for the
/// console, which answers the current pick. The accept-all card's id keeps its own form under the prefix.
pub fn digest_pick_named(p: &Value, using: DigestUse) -> Result<Option<String>, RpcError> {
    if using == DigestUse::Console {
        return Ok(None);
    }
    let id = p["id"].as_str().and_then(|i| i.strip_prefix(DIGEST_PREFIX)).filter(|i| valid_pick_id(i));
    match id {
        Some(i) => Ok(Some(i.to_string())),
        None => Err(err(code::INVALID_PARAMS, "`id` is `digest:` and the pick's id (letters, digits, `.`, `_`, `-`; at most 128)")),
    }
}

/// A pick id as the app may name one.
pub fn valid_pick_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The hash an answer to `pick` is bound to, and the pick's own id: what `digest.act` checks.
pub fn pick_hash_and_id(pick: &crate::digest_review::Pick) -> (String, String) {
    use crate::digest_review::Pick;
    match pick {
        Pick::Review(i) => (crate::digest_review::payload_hash(i), i.id.clone()),
        Pick::Acquire(a) => (crate::digest_review::acquire_hash(a), a.id.clone()),
        Pick::Note(n) => (crate::digest::payload_hash(n), n.id.clone()),
        Pick::Provisional(n) => (crate::digest::note_hash(n), crate::digest::note_id(n)),
        Pick::Consolidation(c) => (crate::consolidate::hash(c), c.id.clone()),
    }
}

/// The decision the app draws for a pick: the daemon-built entry `decision.list` would show, with the app's id.
fn pick_entry(pick: &crate::digest_review::Pick, left: usize, now: &str) -> Value {
    use crate::digest_review::Pick;
    match pick {
        Pick::Review(i) => crate::digest_review::to_decision(i, left, now),
        Pick::Acquire(a) => crate::digest_review::acquire_decision(a, left, now),
        Pick::Note(n) => crate::digest::to_decision(n, left, now),
        Pick::Provisional(n) => crate::digest::note_decision(n, left, now),
        Pick::Consolidation(c) => crate::consolidate::decision(c, left, &crate::digest::card_id(now)),
    }
}

/// The fields of a decision entry the app draws, and nothing else: no brief state, no thread, no tickable flag.
fn shown(d: &Value, id: &str, kind: &str, hash: &str) -> Value {
    json!({
        "id": id, "source": d["source"], "kind": kind, "tier": d["tier"], "title": d["title"], "requester": d["requester"],
        "raised_at": d["raised_at"], "summary": d["brief"]["summary"], "changes": d["brief"]["changes"], "recommendation": d["brief"]["recommendation"],
        "choices": d["choices"], "related": d.get("related").cloned().unwrap_or(Value::Null), "items": d.get("items").cloned().unwrap_or(Value::Null),
        "payload_blake3": hash,
    })
}

/// The `answer` part of the reply: the method that answers this decision, its grant, whether it needs the seat, and the choices the app
/// may send (the rest are the console's).
/// `act` is the window's word for the method (`resolve`, `answer`, `review`, or `source` for a source card answered on its own card), so
/// the window never names a daemon method.
fn how(method: &str, act: &str, grant: &str, seat: bool, choices: Vec<String>) -> Value {
    json!({"method": method, "act": act, "grant": grant, "seat": seat, "choices": choices})
}

impl EngineService {
    /// `app.decision_get {id, mission_id?}` (`specs/138b` §2.2 P2 items 1-2, `private`): one open raised decision or the digest's current
    /// pick, with the daemon's hash and the method and choices the app answers it with. No brief, no model call, no job, no write.
    pub(super) async fn decision_for_app(&self, p: Value) -> RpcOutcome {
        let m = self.app_existing_mission(&p).await?;
        let Some(id) = p["id"].as_str() else { return Err(err(code::INVALID_PARAMS, "`id` is `raised:<id>` or `digest:<pick id>`")) };
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        if let Some(rid) = id.strip_prefix("raised:") {
            let Some(rec) = crate::decision_raised::fold(&events).into_iter().find(|r| r.id == rid && r.resolved.is_none()) else {
                return Err(err(code::NOT_FOUND, format!("no outstanding decision `{id}`")));
            };
            let d = crate::decision_raised::to_decision(&rec);
            let mut out = shown(&d, id, &rec.raise.kind, &rec.payload_blake3);
            // Every field the hash covers is sent, so the card can draw them all (§2.1 rule 6): `related` and a source card's counts too.
            out["related"] = json!(rec.raise.related);
            out["evidence"] = rec.evidence.clone();
            // `specs/138b` §19.5 item 2 (V1): the raiser's own two lines, labelled as its words; `null` when it gave none.
            let line = |t: &str| if t.is_empty() { Value::Null } else { json!(t) };
            out["if_accept"] = line(&rec.raise.if_accept);
            out["if_decline"] = line(&rec.raise.if_decline);
            out["says"] = json!(super::app_decision_lines::says(&rec.requester));
            out["notify"] = super::app_decision_lines::notice(&rec.raise.kind, crate::decision_raised::tier_of(&rec.raise.kind), &rec.requester, false);
            out["snoozed"] = self.snooze_shown(&events, id, &rec.payload_blake3);
            let answer = if rec.raise.kind == "source" { how("app.approval_resolve", "source", "answer", false, vec![]) } else { how("app.decision_resolve", "resolve", "answer", false, rec.raise.choices.iter().map(|(c, _, _)| c.clone()).collect()) };
            return Ok(json!({"mission_id": m.id, "decision": out, "answer": answer}));
        }
        let Some(named) = id.strip_prefix(DIGEST_PREFIX).filter(|i| valid_pick_id(i)) else {
            return Err(err(code::INVALID_PARAMS, "`id` is `raised:<id>` or `digest:<pick id>` (letters, digits, `.`, `_`, `-`; at most 128)"));
        };
        let now = delphi_core::time::now_rfc3339();
        let lib = crate::library::Library::in_home(&self.engine.ws.home);
        let state = crate::fact_mode::state_dir(&self.engine.ws.dir);
        let batch = crate::fact_audit::current_batch(&state);
        // The accept-all card by its exact id only (red-team read of #1068); any other id is a pick's, looked up below.
        if named == crate::accept_all::card_id(&batch) {
            let card = crate::accept_all::card(&crate::accept_all::plan(&lib, &state, false), &now, &batch);
            let Some(card) = card.filter(|c| c["id"] == named && !crate::accept_all::dismissed(&events, named, c["payload_blake3"].as_str().unwrap_or(""))) else {
                return Err(err(code::NOT_FOUND, "that accept-all card is not open"));
            };
            let hash = card["payload_blake3"].as_str().unwrap_or("").to_string();
            let choices: Vec<String> = card["choices"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)).collect();
            let mut out = shown(&card, id, PickKind::AcceptAll.word(), &hash);
            self.fixed_lines(&mut out, PickKind::AcceptAll.word(), &events, id, &hash);
            return Ok(json!({"mission_id": m.id, "decision": out, "answer": how("app.digest_review", "review", "review", false, choices)}));
        }
        let (daily, notes) = self.digest_inputs(&m);
        let proposals = crate::consolidate::pending(&self.engine.ws.dir);
        let Some((pick, left)) = crate::digest_review::pick_with(&m.id, &lib, &events, &now, daily, notes, proposals) else {
            return Err(err(code::NOT_FOUND, "no digest item is waiting"));
        };
        let (hash, pick_id) = pick_hash_and_id(&pick);
        if pick_id != named {
            return Err(err(code::NOT_FOUND, "that digest item is not the one waiting now; open what is waiting again"));
        }
        let kind = PickKind::of(&pick);
        let d = pick_entry(&pick, left, &now);
        let all: Vec<String> = d["choices"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)).collect();
        let choices: Vec<String> = match app_choices(kind) {
            Some(allowed) => all.into_iter().filter(|c| allowed.contains(&c.as_str())).collect(),
            None => all,
        };
        let answer = match kind.app_use() {
            DigestUse::Answer => how("app.digest_answer", "answer", "answer", false, choices),
            _ => how("app.digest_review", "review", "review", false, choices),
        };
        let mut out = shown(&d, id, kind.word(), &hash);
        self.fixed_lines(&mut out, kind.word(), &events, id, &hash);
        Ok(json!({"mission_id": m.id, "decision": out, "answer": answer}))
    }

    /// A digest item's §19.5 fields (`specs/138b`, V1): both lines from code by its kind, no raiser's label, no notification (nothing
    /// in the digest is Red or blocks a task), and its snooze.
    fn fixed_lines(&self, out: &mut Value, kind: &str, events: &[delphi_core::event::EventEnvelope], id: &str, hash: &str) {
        let lines = super::app_decision_lines::fixed_effects(kind);
        out["if_accept"] = json!(lines.map(|l| l.0));
        out["if_decline"] = json!(lines.map(|l| l.1));
        out["says"] = Value::Null;
        out["notify"] = Value::Null;
        out["snoozed"] = self.snooze_shown(events, id, hash);
    }

    /// The snooze that hides `id` now, as the app is told it (`until` and the end by the clock, `null` for "back"), or `null`.
    fn snooze_shown(&self, events: &[delphi_core::event::EventEnvelope], id: &str, hash: &str) -> Value {
        let (now_ms, turn_ms) = (crate::host_rpc::now_ms().max(0) as u64, super::app_decision_lines::last_operator_turn_ms(&self.engine.ws.dir));
        super::app_decision_lines::active(events, id, hash, now_ms, turn_ms).map_or(Value::Null, |s| json!({"until": s.until, "ends_at_ms": s.ends_at_ms}))
    }

    /// `app.decision_resolve`: the console's answer to a raised decision, `by` the key, on the `app` surface. `conditions` is what the
    /// operator typed (at most [`NOTE_MAX`] characters), kept as the answer's note.
    pub(super) async fn decision_resolve_for_app(&self, p: &Value, by: &str) -> RpcOutcome {
        let m = self.app_existing_mission(p).await?;
        let (Some(id), Some(choice), Some(hash)) = (p["id"].as_str(), p["choice_id"].as_str(), p["payload_blake3"].as_str()) else {
            return Err(err(code::INVALID_PARAMS, "`id`, `choice_id` and `payload_blake3` are required"));
        };
        let typed = p["conditions"].as_str().unwrap_or("");
        if typed.chars().count() > NOTE_MAX {
            return Err(err(code::INVALID_PARAMS, format!("`conditions` is at most {NOTE_MAX} characters")));
        }
        self.resolve_raised(&m, id, choice, hash, typed, &[], by, "app").await
    }

    /// `app.digest_answer` and `app.digest_review`: `digest.act`'s path for the app's split (`using`).
    pub(super) async fn digest_for_app(&self, p: &Value, by: &str, using: DigestUse) -> RpcOutcome {
        let m = self.app_existing_mission(p).await?;
        if p["choice_id"].as_str().is_none() || p["payload_blake3"].as_str().is_none() {
            return Err(err(code::INVALID_PARAMS, "`id`, `choice_id` and `payload_blake3` are required"));
        }
        self.digest_act_by(&m, p, by, using).await
    }

    /// `app.council_start {proposition, tier?, seats?}`: a typed proposition of 1 to [`PROPOSITION_MAX`] characters, one of the console's
    /// tiers, refused as the console's `--tier` is when it would lower a seat, and the seats the operator chose on the sheet (`specs/138b`
    /// §19.6 item 2, V3): 3 to 5 distinct roles that can take a seat, as the console's `--seats` names them; the console's default
    /// seats without them. Families and lenses are the console's defaults.
    pub(super) async fn council_start_for_app(&self, p: &Value) -> RpcOutcome {
        let proposition = p["proposition"].as_str().unwrap_or("").trim().to_string();
        if proposition.is_empty() || proposition.chars().count() > PROPOSITION_MAX {
            return Err(err(code::INVALID_PARAMS, format!("`proposition` must be 1 to {PROPOSITION_MAX} characters")));
        }
        let seats = self.seats_for_app(&p["seats"])?;
        let roles: Vec<&str> = if seats.is_empty() { crate::council::DEFAULT_SEATS.to_vec() } else { seats.iter().map(String::as_str).collect() };
        let tier = match &p["tier"] {
            Value::Null => None,
            Value::String(t) if TIERS.contains(&t.as_str()) => {
                if let Some(why) = crate::council::tier_refusal(&roles, t, &|r| self.engine.role_default_tier(r)) {
                    return Err(err(code::INVALID_PARAMS, why));
                }
                Some(t.clone())
            }
            _ => return Err(err(code::INVALID_PARAMS, "`tier` is fast, workhorse or frontier")),
        };
        // The mission the act was drawn in, never one opened in a held folder (red-team read of #1072).
        let m = self.act_mission(p).await?;
        let opts = crate::council::CouncilOpts { tier, seats, ..Default::default() };
        self.council_start_in(m, proposition, opts)
    }

    /// The seats an app's Council asks for (`specs/138b` §19.6 item 2): absent is the default set (`[]`); otherwise 3 to 5 distinct role
    /// ids, each a role that can take a seat now (never the `orchestrator`, which rules), checked here so a refusal is said at once
    /// rather than as a failed task.
    pub(super) fn seats_for_app(&self, v: &Value) -> Result<Vec<String>, delphi_core::proto::RpcError> {
        let Some(list) = v.as_array() else {
            return if v.is_null() { Ok(Vec::new()) } else { Err(err(code::INVALID_PARAMS, "`seats` is a list of 3 to 5 role ids")) };
        };
        let mut out: Vec<String> = Vec::new();
        for r in list {
            let Some(r) = r.as_str().filter(|r| seat_role_form(r)) else {
                return Err(err(code::INVALID_PARAMS, "`seats` is a list of 3 to 5 role ids"));
            };
            if out.iter().any(|o| o == r) {
                return Err(err(code::INVALID_PARAMS, "a Council has 3 to 5 distinct seats"));
            }
            out.push(r.to_string());
        }
        if !(SEATS_MIN..=SEATS_MAX).contains(&out.len()) {
            return Err(err(code::INVALID_PARAMS, "a Council has 3 to 5 distinct seats"));
        }
        if let Some(bad) = out.iter().find(|r| *r == "orchestrator" || !self.engine.can_work(r)) {
            return Err(err(code::INVALID_PARAMS, format!("`{bad}` cannot take a Council seat (the Orchestrator rules, and every seat must be an available role)")));
        }
        Ok(out)
    }

    /// `app.council_follow {council_id, verdict_blake3, option?, again?}`: the last verdict's next steps, bound to the Council the app drew
    /// and the daemon's hash of its verdict (red-team read of #1068), an option named by its number (1 to 5) only, never by its label, so
    /// no text drawn from a ruling comes back.
    pub(super) async fn council_follow_for_app(self: &Arc<Self>, p: &Value, by: &str) -> RpcOutcome {
        let council = p["council_id"].as_str().filter(|t| t.len() > 2 && t.len() <= 24 && t.starts_with("t_") && t[2..].bytes().all(|b| b.is_ascii_digit()));
        let hash = p["verdict_blake3"].as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        let (Some(council), Some(hash)) = (council, hash) else {
            return Err(err(code::INVALID_PARAMS, "`council_id` (the Council's task id) and `verdict_blake3` (the hash of the verdict drawn) are required"));
        };
        let option = match &p["option"] {
            Value::Null => Value::Null,
            Value::Number(n) if n.as_u64().is_some_and(|k| (1..=OPTIONS_MAX).contains(&k)) => p["option"].clone(),
            _ => return Err(err(code::INVALID_PARAMS, "`option` is a ruling's option by its number, 1 to 5")),
        };
        let again = match &p["again"] {
            Value::Null => false,
            Value::Bool(b) => *b,
            _ => return Err(err(code::INVALID_PARAMS, "`again` is true or false")),
        };
        let m = self.act_mission(p).await?;
        self.council_follow_in(&m, &option, again, Some((council, hash)), by).await
    }
}
