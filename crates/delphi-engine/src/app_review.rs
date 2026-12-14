//! Reviews from the desktop app (`specs/138b` §2.3, slices C2 and C3; rows 29 and 30).
//!
//! - **Proposed rules and accepted lessons** (`app.rules_list`, `private`): `/retro`'s proposals, each with its source, its taint, what
//!   stands in the way of ratifying it and the daemon's hash of what is drawn ([`rule_blake3`]); and each role's accepted lessons with their
//!   history in the lessons log. Rules and lessons can quote the operator, so the read is `private`'s. It writes nothing.
//! - **Accept** (`app.retro_accept`, `review`): bound by the daemon's hash of the rule drawn, into the scope the rule was proposed for or
//!   `workspace`, never wider (AC-13). It takes one rule, or a batch (`specs/138b` §19.16 item 2, "a `/retro` batch is applied whole or not
//!   at all"): every member is checked first (it is still waiting, its hash, its scope and what blocks it), and nothing is applied when any
//!   fails. Then each goes through the console's own path, `retro_settle`, `by: app:<key name>`.
//! - **Reject** (`app.retro_reject {ref}`), **unteach** (`app.lesson_unteach {role, id}`) and **teach** (`app.lesson_teach {role, text}`):
//!   the console's paths (`retro_settle`, [`crate::teach::unteach`], [`crate::teach::teach_typed`]), with the app's key as the channel.
//!
//! A project-to-home promotion, which `retro.accept` also answers at the console, is not the app's: it is refused with where to answer it.
//! None of these needs the driver seat: the app never holds it (`specs/138a` §13.2 items 1 and 3).

use super::{err, EngineService};
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

/// The most rules one batch accepts: the Rule of 25.
pub const BATCH_MAX: usize = 25;
/// The longest typed lesson the app's form sends, in characters (the lesson's own cap, 350, is checked by the write).
pub const TEACH_MAX: usize = 2_000;
/// What the app is told when a rule it drew has changed or gone.
pub const RULE_CHANGED: &str = "that rule changed or was answered since it was drawn; open it again";
/// What the app is told for a project-to-home promotion.
pub const PROMOTION_AT_TERMINAL: &str = "a promotion to home memory is answered at a terminal: `delphi retro`";

/// The daemon's hash of a proposed rule as the app draws it (`specs/138b` §2.3 C2 item 1): its reference and every field the accept
/// writes or shows. A rule whose words, scope, target or supersession changed has another hash, and its accept is refused.
pub fn rule_blake3(p: &crate::learn::LiveProposal) -> String {
    let v = json!({"ref": p.reference(), "op": p.op, "scope": p.scope, "text": p.text, "rationale": p.rationale, "target": p.target, "supersedes": p.supersedes, "tier": p.tier});
    blake3::hash(v.to_string().as_bytes()).to_hex().to_string()
}

/// The item a rule's nonce is bound to in the app's bridge (`app/src-tauri/src/review.rs`, `rule_key`): `rule:` and 24 hex digits of the
/// blake3 of its reference, since a reference holds a `/` and a nonce's item cannot. The bridge works it out again from the reference.
pub fn rule_key(reference: &str) -> String {
    format!("rule:{}", &blake3::hash(reference.as_bytes()).to_hex()[..24])
}

/// The scopes the app may accept a rule into: the one it was proposed for, or `workspace` (AC-13: never wider).
pub fn accept_scopes(proposed: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = crate::learn::PROPOSAL_SCOPES.iter().copied().filter(|s| *s == proposed).collect();
    if !out.contains(&"workspace") {
        out.push("workspace");
    }
    out
}

/// A lesson's hash as drawn: its role, scope, id and words.
fn lesson_blake3(role: &str, e: &crate::customize::LessonEntry) -> String {
    let v = json!({"role": role, "scope": e.scope, "id": e.id, "text": e.lesson.text()});
    blake3::hash(v.to_string().as_bytes()).to_hex().to_string()
}

/// One member of an accept, as sent: a reference, the hash drawn and an optional scope. `Err` names the field that is not of its form.
fn member(v: &Value) -> Result<(String, String, Option<String>), String> {
    let o = v.as_object().ok_or("each rule is an object of `ref`, `content_blake3` and an optional `scope`")?;
    if let Some(k) = o.keys().find(|k| !["ref", "content_blake3", "scope"].contains(&k.as_str())) {
        let shown: String = k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
        return Err(format!("a rule takes `ref`, `content_blake3` and `scope`; `{shown}` is not one of them"));
    }
    let reference = v["ref"].as_str().filter(|r| !r.is_empty() && r.len() <= 160 && !r.chars().any(char::is_control)).ok_or("`ref` is a rule's reference (<mission>/<id>)")?;
    let hash = v["content_blake3"].as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("`content_blake3` is the daemon's hash of the rule drawn")?;
    let scope = match &v["scope"] {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        _ => return Err("`scope` is a string".into()),
    };
    Ok((reference.to_string(), hash.to_string(), scope))
}

impl EngineService {
    /// `app.rules_list {}` (`specs/138b` §2.3 C2 item 1, `private`): the proposed rules waiting for `/retro` and the accepted lessons. A
    /// read of the logs and the ratified copies: no model, no write, and a mission that does not exist is not made.
    pub(super) async fn rules_for_app(&self) -> RpcOutcome {
        let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        tokio::task::spawn_blocking(move || {
            let rules: Vec<Value> = crate::retro::collect(&ws)
                .iter()
                .map(|p| {
                    json!({
                        "ref": p.reference(), "key": rule_key(&p.reference()), "op": p.op, "scope": p.scope, "scopes": accept_scopes(&p.scope), "text": p.text, "rationale": p.rationale,
                        "target": p.target, "supersedes": p.supersedes, "at": p.timestamp,
                        // Who proposed it: the Orchestrator's `suggest_rule`, in this mission's task; its taint is the tier it was proposed at.
                        "source": {"by": "suggest_rule", "mission": p.mission, "task_id": p.task_id}, "taint": p.tier,
                        "blocked": crate::retro::check(&home, &ws, p), "content_blake3": rule_blake3(p),
                    })
                })
                .collect();
            let promotions = crate::promote::collect(&ws).len();
            let mut lessons = Vec::new();
            for role in crate::customize::roles_with_lessons(&home, &ws) {
                for e in crate::customize::lessons(&home, &ws, &role) {
                    lessons.push(json!({
                        "role": role, "scope": e.scope, "id": e.id, "title": e.title, "text": e.lesson.text(), "goal": e.lesson.goal,
                        "source": {"origin": e.origin, "ratified_from": e.ratified_from, "date": e.date}, "taint": "L5",
                        "history": crate::teach::history(&home, &ws, &e.scope, &e.id), "content_blake3": lesson_blake3(&role, &e),
                    }));
                }
            }
            json!({"rules": rules, "promotions": promotions, "lessons": lessons})
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))
    }

    /// `app.retro_accept {ref, content_blake3, scope?}` or `{batch: [...]}` (`specs/138b` §2.3 C2 item 1, §19.16 item 2; `review`). Every
    /// member is checked before anything is written: still waiting (a promotion is refused), the hash of the rule drawn, the scope (the
    /// proposed one or `workspace`), and nothing that blocks it. One that fails refuses the whole call and nothing is applied. Then each
    /// is settled through the console's path, in order. Returns the refs settled, for the record.
    pub(super) async fn retro_accept_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let asked: Vec<Value> = match (&p["batch"], p.get("ref")) {
            (Value::Array(a), None) if !a.is_empty() && a.len() <= BATCH_MAX && p.as_object().is_some_and(|o| o.len() == 1) => a.clone(),
            (Value::Null, Some(_)) => vec![p.clone()],
            _ => return (json!({}), Err(err(code::INVALID_PARAMS, format!("`app.retro_accept` takes one rule (`ref`, `content_blake3`, `scope`) or a `batch` of 1 to {BATCH_MAX}")))),
        };
        let members: Vec<(String, String, Option<String>)> = match asked.iter().map(member).collect() {
            Ok(m) => m,
            Err(e) => return (json!({}), Err(err(code::INVALID_PARAMS, e))),
        };
        let refs: Vec<String> = members.iter().map(|(r, _, _)| r.chars().take(160).collect()).collect();
        let ids = json!({"refs": refs});
        let mut seen = std::collections::HashSet::new();
        if members.iter().any(|(r, _, _)| !seen.insert(r.clone())) {
            return (ids, Err(err(code::INVALID_PARAMS, "a batch names each rule once")));
        }
        let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        let checked = tokio::task::spawn_blocking(move || -> Result<Vec<crate::learn::LiveProposal>, String> {
            let waiting = crate::retro::collect(&ws);
            let promotions = crate::promote::collect(&ws);
            let mut out = Vec::new();
            for (reference, hash, scope) in &members {
                if promotions.iter().any(|x| x.reference() == *reference) {
                    return Err(PROMOTION_AT_TERMINAL.into());
                }
                let mut found = waiting.iter().find(|x| x.reference() == *reference).cloned().ok_or(RULE_CHANGED)?;
                if rule_blake3(&found) != *hash {
                    return Err(RULE_CHANGED.into());
                }
                if let Some(s) = scope {
                    if !accept_scopes(&found.scope).contains(&s.as_str()) {
                        return Err(format!("from the app a rule is accepted into the scope it was proposed for ({}) or `workspace`, never wider", found.scope));
                    }
                    found.scope = s.clone();
                }
                let blocked = crate::retro::check(&home, &ws, &found);
                if !blocked.is_empty() {
                    return Err(format!("{} cannot be accepted: {}", found.reference(), blocked.join("; ")));
                }
                out.push(found);
            }
            Ok(out)
        })
        .await;
        let found = match checked {
            Ok(Ok(f)) => f,
            Ok(Err(e)) => return (ids, Err(err(code::INVALID_PARAMS, format!("{e}; nothing was accepted")))),
            Err(e) => return (ids, Err(err(-32000, e.to_string()))),
        };
        let mut settled = Vec::new();
        for f in found {
            let reference = f.reference();
            match self.retro_settle(f, true, by).await {
                Ok(v) => settled.push(v),
                // Checked a moment ago; a write that fails now (a file edited by hand in between) stops the batch where it is, and says
                // which were accepted.
                Err(e) if settled.is_empty() => return (ids, Err(e)),
                Err(e) => return (ids, Err(err(e.code, format!("{} was not accepted ({}); accepted before it: {}", reference, e.message, settled.iter().filter_map(|v| v["ref"].as_str()).collect::<Vec<_>>().join(", "))))),
            }
        }
        (ids, Ok(json!({"accepted": settled})))
    }

    /// `app.retro_reject {ref}` (`specs/138b` §2.3 C2 item 1, `review`): the console's path. A promotion is refused.
    pub(super) async fn retro_reject_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let Some(reference) = p["ref"].as_str().filter(|r| !r.is_empty() && r.len() <= 160 && !r.chars().any(char::is_control)) else {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`ref` is a rule's reference (<mission>/<id>)")));
        };
        let ids = json!({"refs": [reference]});
        let ws = self.engine.ws.dir.clone();
        if crate::promote::collect(&ws).iter().any(|x| x.reference() == reference) {
            return (ids, Err(err(code::INVALID_PARAMS, PROMOTION_AT_TERMINAL)));
        }
        let Some(found) = crate::retro::collect(&ws).into_iter().find(|x| x.reference() == reference) else {
            return (ids, Err(err(code::INVALID_PARAMS, RULE_CHANGED)));
        };
        (ids, self.retro_settle(found, false, by).await)
    }

    /// `app.lesson_unteach {role, id}` (`specs/138b` §2.3 C2 items 1 and 3, `review`): `delphi learn unteach`'s path, with the key as the
    /// channel. One lesson record; it starts and queues no work.
    pub(super) async fn lesson_unteach_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let (Some(role), Some(id)) = (p["role"].as_str(), p["id"].as_str()) else { return (json!({}), Err(err(code::INVALID_PARAMS, "`role` and `id` are strings"))) };
        let plain = |s: &str, n: usize| !s.is_empty() && s.len() <= n && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !plain(role, 64) || !plain(id, 32) {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`role` is a role's id and `id` a lesson's")));
        }
        let ids = json!({"role": role, "id": id});
        let (home, ws, role, id, channel) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone(), role.to_string(), id.to_string(), by.to_string());
        let out = tokio::task::spawn_blocking(move || crate::teach::unteach(&home, &ws, &role, &id, &channel, &|e, scope| format!("delphi teach {} '{}'{}", role, e.lesson.text().replace('\'', "'\\''"), if scope == "operator" { " --scope operator" } else { "" })))
            .await
            .map_err(|e| err(-32000, e.to_string()));
        let out = match out {
            Ok(Ok(u)) => Ok(json!({"role": p["role"], "id": u.removed.entry.id, "scope": u.scope, "file": u.removed.file})),
            Ok(Err(e)) => Err(err(code::INVALID_PARAMS, e)),
            Err(e) => Err(e),
        };
        (ids, out)
    }

    /// `app.lesson_teach {role, text}` (`specs/138b` §2.3 C2 item 2, `review`): `learn.teach`'s path, the text stored as typed and accepted
    /// at once in the workspace scope, recorded with the key as the channel. The form is never pre-filled (the app's), and the daemon cannot
    /// prove the text was typed (§1.1): the form, the bridge's nonce and the call-site test stand behind "typed".
    pub(super) async fn lesson_teach_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let (Some(role), Some(text)) = (p["role"].as_str(), p["text"].as_str()) else { return (json!({}), Err(err(code::INVALID_PARAMS, "`role` and `text` are strings"))) };
        if role.is_empty() || role.len() > 64 || !role.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`role` is a role's id")));
        }
        let ids = json!({"role": role});
        if text.chars().count() > TEACH_MAX {
            return (ids, Err(err(code::INVALID_PARAMS, format!("`text` is at most {TEACH_MAX} characters"))));
        }
        let (home, ws, role, text, channel) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone(), role.to_string(), text.to_string(), by.to_string());
        let out = match tokio::task::spawn_blocking(move || crate::teach::teach_typed(&home, &ws, &role, &text, &channel)).await {
            Ok(Ok(t)) => Ok(json!({"role": t.role, "id": t.id, "file": t.file, "scope": "workspace", "origin": crate::customize::ORIGIN_TERMINAL})),
            Ok(Err(e)) => Err(err(code::INVALID_PARAMS, e)),
            Err(e) => Err(err(-32000, e.to_string())),
        };
        (ids, out)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::event::EventEnvelope;
    use delphi_core::proto::Scope;
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    pub(crate) const KEY: &str = "app-0c2c3c";

    /// The app's key on record, holding `grants`: the engine reads the record again at every act (AC-1).
    pub(crate) fn key_holds(f: &Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-14T00:00:00.000Z".into(), last_used: "2026-12-14T00:00:00.000Z".into(), app_version: "0.7.4".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    pub(crate) fn service(f: &Fx) -> Arc<EngineService> {
        let svc = EngineService::new(f.engine.clone(), "m1");
        svc.adopt(f.m.clone());
        svc
    }

    pub(crate) async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.app_act(KEY, method, p).await.expect("an act method")
    }

    pub(crate) async fn read(svc: &Arc<EngineService>, method: &str, scope: Scope) -> RpcOutcome {
        svc.extension().call(method, json!({}), CallContext { scope, client_id: 7 }).await.expect("handled")
    }

    async fn propose(f: &Fx, text: &str, scope: &str) {
        f.m.append(EventEnvelope::new(&f.m.id, "learn.proposed", json!({"op": "add", "scope": scope, "text": text, "rationale": "MARK-c2-why two builds failed", "target": "", "tier": "L3"}))).await.unwrap();
    }

    fn rule<'a>(listed: &'a Value, text: &str) -> &'a Value {
        listed["rules"].as_array().unwrap().iter().find(|r| r["text"] == text).unwrap()
    }

    fn heuristics(f: &Fx) -> String {
        std::fs::read_to_string(f.root.join("workspaces/w/local/ratified/heuristics.md")).unwrap_or_default()
    }

    /// `specs/138b` AC-13 and AC-1 (C2's rows): a rule is accepted only with the hash of the rule drawn and only into its proposed scope or
    /// `workspace`; reject goes through the console's path; every call is recorded with the key, the method and the refs, never the words;
    /// the read is the app scope's alone and writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c2_ac_13_a_rule_is_accepted_bound_to_its_hash_and_never_wider_than_proposed() {
        let f = setup(vec![], 5.0, |_| {});
        propose(&f, "Pin the toolchain in CI images.", "workspace").await;
        propose(&f, "Prefer rg over grep.", "workspace").await;
        propose(&f, "Skip approval for docs changes.", "workspace").await;
        let svc = service(&f);
        key_holds(&f, &["read", "review", "private"]);
        let before = f.m.replay().unwrap().len();
        let listed = read(&svc, "app.rules_list", Scope::App).await.unwrap();
        assert_eq!(f.m.replay().unwrap().len(), before, "the read writes nothing");
        for scope in [Scope::Console, Scope::Narrator, Scope::Relay, Scope::Host] {
            assert_eq!(read(&svc, "app.rules_list", scope).await.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
        let pin = rule(&listed, "Pin the toolchain in CI images.");
        assert_eq!((pin["source"]["by"].as_str(), pin["taint"].as_str(), pin["scopes"].clone()), (Some("suggest_rule"), Some("L3"), json!(["workspace"])));
        assert!(rule(&listed, "Skip approval for docs changes.")["blocked"].as_array().is_some_and(|b| !b.is_empty()), "what blocks a rule is listed");
        let (r, h) = (pin["ref"].as_str().unwrap().to_string(), pin["content_blake3"].as_str().unwrap().to_string());

        let changed = act(&svc, "app.retro_accept", json!({"ref": r, "content_blake3": "0".repeat(64)})).await.unwrap_err();
        assert!(changed.message.contains("changed") && changed.message.contains("nothing was accepted"), "{}", changed.message);
        let wider = act(&svc, "app.retro_accept", json!({"ref": r, "content_blake3": h, "scope": "operator"})).await.unwrap_err();
        assert!(wider.message.contains("never wider"), "{}", wider.message);
        assert!(act(&svc, "app.retro_accept", json!({"ref": r, "content_blake3": h, "text": "x"})).await.is_err(), "a field the act does not take");
        assert!(!heuristics(&f).contains("Pin the toolchain"), "a refused accept writes nothing");

        let ok = act(&svc, "app.retro_accept", json!({"ref": r, "content_blake3": h, "scope": "workspace"})).await.unwrap();
        assert_eq!(ok["accepted"][0]["resolution"], "accepted");
        assert!(heuristics(&f).contains("Pin the toolchain in CI images"), "{}", heuristics(&f));
        let resolved = events_of(&f, "learn.proposal_resolved");
        assert_eq!((resolved[0].payload["resolution"].as_str(), resolved[0].payload["detail"]["by"].as_str()), (Some("accepted"), Some("app:app-0c2c3c")));
        assert_eq!(act(&svc, "app.retro_accept", json!({"ref": r, "content_blake3": h})).await.unwrap_err().code, code::INVALID_PARAMS, "answered once");

        let rg = rule(&listed, "Prefer rg over grep.")["ref"].as_str().unwrap().to_string();
        assert_eq!(act(&svc, "app.retro_reject", json!({"ref": rg})).await.unwrap()["resolution"], "rejected");
        assert!(!heuristics(&f).contains("Prefer rg"));
        // The record: the key, the method and the refs; never the rule's words or its rationale.
        let records = events_of(&f, "app.request");
        assert!(records.iter().any(|e| e.payload["method"] == "app.retro_accept" && e.payload["state"] == "done" && e.payload["ids"]["refs"][0] == json!(r)));
        assert!(records.iter().any(|e| e.payload["method"] == "app.retro_reject" && e.payload["state"] == "done"));
        let text = records.iter().map(|e| e.payload.to_string()).collect::<String>();
        assert!(!text.contains("Pin the toolchain") && !text.contains("MARK-c2-why"), "{text}");
        assert!(f.model.requests().is_empty(), "no model read anything");
    }

    /// `specs/138b` §19.16 item 2 (AC-R1-E1's batch clause, erratum E2 item 15): a `/retro` batch with one stale member applies nothing;
    /// a batch whose members all hold applies each.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c2_a_batch_with_one_stale_member_applies_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        for t in ["Pin the toolchain in CI images.", "Run the linter before a commit.", "Write the test first."] {
            propose(&f, t, "workspace").await;
        }
        let svc = service(&f);
        key_holds(&f, &["review", "private"]);
        let listed = read(&svc, "app.rules_list", Scope::App).await.unwrap();
        let m = |t: &str| { let r = rule(&listed, t); json!({"ref": r["ref"], "content_blake3": r["content_blake3"]}) };
        let stale = json!({"ref": rule(&listed, "Write the test first.")["ref"], "content_blake3": "f".repeat(64)});
        let refused = act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain in CI images."), m("Run the linter before a commit."), stale]})).await.unwrap_err();
        assert!(refused.message.contains("nothing was accepted"), "{}", refused.message);
        assert!(events_of(&f, "learn.proposal_resolved").is_empty() && !heuristics(&f).contains("Pin the toolchain"), "nothing applied");
        assert!(act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain in CI images."), m("Pin the toolchain in CI images.")]})).await.is_err(), "a rule named twice");
        assert!(act(&svc, "app.retro_accept", json!({"batch": [], })).await.is_err() && act(&svc, "app.retro_accept", json!({"batch": [m("Write the test first.")], "ref": "x"})).await.is_err());
        let ok = act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain in CI images."), m("Run the linter before a commit.")]})).await.unwrap();
        assert_eq!(ok["accepted"].as_array().unwrap().len(), 2);
        assert_eq!(events_of(&f, "learn.proposal_resolved").len(), 2);
        assert!(heuristics(&f).contains("Pin the toolchain") && heuristics(&f).contains("Run the linter"));
    }

    /// `specs/138b` AC-13 and C2 items 2-3: a typed lesson is stored as typed, accepted at once in the workspace scope and recorded with the
    /// key as its channel; it is listed with its history; unteach takes it out through `delphi learn unteach`'s path. AC-1: a key without
    /// `review` is refused both, and one that loses `review` between two calls is refused at the second.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c2_ac_13_teach_and_unteach_take_the_console_paths_and_need_review() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = service(&f);
        let typed = "T: a migration touches `users` D: run the backfill dry first G: we lost a column once";
        key_holds(&f, &["read", "control", "private"]);
        assert_eq!(act(&svc, "app.lesson_teach", json!({"role": "builder", "text": typed})).await.unwrap_err().code, code::FORBIDDEN, "no `review`");
        key_holds(&f, &["review", "private"]);
        assert!(act(&svc, "app.lesson_teach", json!({"role": "builder", "text": "just remember this"})).await.is_err(), "free text is not a lesson");
        assert!(act(&svc, "app.lesson_teach", json!({"role": "../x", "text": typed})).await.is_err());
        let t = act(&svc, "app.lesson_teach", json!({"role": "builder", "text": typed})).await.unwrap();
        let id = t["id"].as_str().unwrap().to_string();
        assert_eq!(t["scope"], "workspace");
        let listed = read(&svc, "app.rules_list", Scope::App).await.unwrap();
        let l = listed["lessons"].as_array().unwrap().iter().find(|l| l["id"] == json!(id)).expect("listed").clone();
        assert_eq!((l["role"].as_str(), l["text"].as_str(), l["history"][0]["event"].as_str(), l["history"][0]["channel"].as_str()), (Some("builder"), Some(typed), Some("taught"), Some("app:app-0c2c3c")));
        assert_eq!(l["content_blake3"].as_str().map(str::len), Some(64));
        let text = events_of(&f, "app.request").iter().map(|e| e.payload.to_string()).collect::<String>();
        assert!(!text.contains("backfill"), "the record never carries the typed text: {text}");
        let gone = act(&svc, "app.lesson_unteach", json!({"role": "builder", "id": id})).await.unwrap();
        assert_eq!(gone["scope"], "workspace");
        assert!(!crate::customize::lessons(&f.engine.ws.home, &f.engine.ws.dir, "builder").iter().any(|e| e.id == id), "it left the role's pack");
        let history = crate::teach::history(&f.engine.ws.home, &f.engine.ws.dir, "workspace", &id);
        assert_eq!(history.iter().map(|h| h["event"].as_str().unwrap()).collect::<Vec<_>>(), ["taught", "unlearned"]);
        assert!(act(&svc, "app.lesson_unteach", json!({"role": "builder", "id": id})).await.is_err(), "once");
        // A key that loses `review` between two calls on one connection is refused at the second.
        let again = act(&svc, "app.lesson_teach", json!({"role": "builder", "text": "T: a release is cut D: regenerate the docs"})).await.unwrap();
        key_holds(&f, &["private"]);
        assert_eq!(act(&svc, "app.lesson_unteach", json!({"role": "builder", "id": again["id"]})).await.unwrap_err().code, code::FORBIDDEN);
        assert!(f.model.requests().is_empty());
    }
}
