//! Reviews from the desktop app (`specs/138b` §2.3, slices C2 and C3; rows 29 and 30).
//!
//! - **Proposed rules and accepted lessons** (`app.rules_list`, `private`): `/retro`'s proposals, each with its source, its taint, what
//!   stands in the way of ratifying it and the daemon's hash of what is drawn ([`rule_blake3`]); and each role's accepted lessons with their
//!   history in the lessons log. Rules and lessons can quote the operator, so the read is `private`'s. It writes nothing.
//! - **Accept** (`app.retro_accept`, `review`): bound by the daemon's hash of the rule drawn, into the scope the rule was proposed for or
//!   `workspace`, never wider (AC-13). It takes one rule, or a batch (`specs/138b` §19.16 item 2, "a `/retro` batch is applied whole or not
//!   at all"): every member is checked first (it is still waiting, its hash, its scope and what blocks it), and nothing is applied when any
//!   fails. Then every member's rule is written, and a write that fails puts back every rules file the batch wrote
//!   ([`crate::retro::accept_all`]); only then is each recorded as the console records it, `by: app:<key name>`.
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
    /// proposed one or `workspace`), and nothing that blocks it. One that fails refuses the whole call and nothing is applied. Then the
    /// rules are written as one unit ([`crate::retro::accept_all`]) and each recorded through the console's path, in order. Returns the
    /// refs settled, for the record.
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
        // Whole or not at all (`specs/138b` §19.16 item 2): every mission is opened before anything is written; then every member's rule
        // is written, and a write that fails now (a later member repeating an earlier one, a file edited by hand in between) puts back
        // every rules file the batch wrote.
        let mut missions = Vec::new();
        for f in &found {
            match self.mission(Some(&f.mission)).await {
                Ok(m) => missions.push(m),
                Err(e) => return (ids, Err(err(e.code, format!("{}; nothing was accepted", e.message)))),
            }
        }
        let (home, ws, batch) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone(), found.clone());
        let (done, undo) = match tokio::task::spawn_blocking(move || crate::retro::accept_all(&home, &ws, &batch)).await {
            Ok(Ok(d)) => d,
            Ok(Err(e)) => return (ids, Err(err(code::INVALID_PARAMS, format!("{e}; nothing was accepted")))),
            Err(e) => return (ids, Err(err(-32000, e.to_string()))),
        };
        let mut settled = Vec::new();
        for ((f, m), d) in found.into_iter().zip(missions).zip(done) {
            let reference = f.reference();
            match self.retro_record(&m, f, Some(d), by).await {
                Ok(v) => settled.push(v),
                // Nothing recorded yet: the rules files go back, and nothing was accepted.
                Err(e) if settled.is_empty() => {
                    let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
                    let undone = tokio::task::spawn_blocking(move || undo.restore(&home, &ws)).await.map_err(|e| e.to_string()).and_then(|r| r);
                    return (ids, Err(err(e.code, match undone {
                        Ok(()) => format!("recording {} failed ({}); nothing was accepted", reference, e.message),
                        Err(u) => format!("recording {} failed ({}), and putting the rules files back failed ({u})", reference, e.message),
                    })));
                }
                // Every rule is written; a record that fails after others were appended is named, with the ones recorded.
                Err(e) => return (ids, Err(err(e.code, format!("every rule was written, but recording {} failed ({}); recorded before it: {}", reference, e.message, settled.iter().filter_map(|v| v["ref"].as_str()).collect::<Vec<_>>().join(", "))))),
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

/// The prefix of a held entry's id in the app (`specs/138b` §2.3 C3 item 2): the app names an entry by this id alone, never by its path.
pub const ENTRY_PREFIX: &str = "he-";
/// What ratifying from the app makes an entry (C3 item 2): it joins the knowledge base as noted, and no one has validated it.
pub const NOTED: &str = "noted, not validated";

/// A held entry's id: `he-` and 24 hex digits of the blake3 of its `host/slug.md`. The daemon maps it back by listing; a path is never
/// taken from the app.
pub fn entry_id(rel: &str) -> String {
    format!("{ENTRY_PREFIX}{}", &blake3::hash(rel.as_bytes()).to_hex()[..24])
}

/// An id of [`entry_id`]'s form: no `/`, no `.`, nothing a path could be made of.
pub fn entry_id_ok(id: &str) -> bool {
    id.len() == ENTRY_PREFIX.len() + 24 && id.starts_with(ENTRY_PREFIX) && id[ENTRY_PREFIX.len()..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl EngineService {
    fn held_for(&self, p: &Value) -> Result<crate::research_pending::Held, delphi_core::proto::RpcError> {
        Ok(self.named_project(p)?.map(crate::research_pending::Held::Project).unwrap_or(crate::research_pending::Held::Pending))
    }

    /// `app.pending_list {project?}` (`specs/138b` §2.3 C3 item 2, `private`): the research held back from the knowledge base, each entry
    /// by its id (never its path), with its source, its taint, a summary (its title) and the blake3 of the entry as it is on disk. It
    /// writes nothing.
    pub(super) async fn held_for_app(&self, p: &Value) -> RpcOutcome {
        let held = self.held_for(p)?;
        let ws = self.engine.ws.dir.clone();
        let items = tokio::task::spawn_blocking(move || {
            crate::research_pending::list(&ws, &held)
                .into_iter()
                .map(|i| {
                    // The hash and the preview come from one read of the entry (`research_pending::list`), so a ratify bound to it binds
                    // what was shown.
                    let host = i.rel.split('/').next().unwrap_or("").to_string();
                    json!({"entry_id": entry_id(&i.rel), "source": {"host": host, "url": i.url, "class": i.class, "retrieved": i.retrieved}, "taint": "external_untrusted", "summary": i.title, "content_blake3": i.content_blake3})
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        // `specs/138b` §19.9 item 6: the changes staged for `/ratify` belong to the workspace and the home, not to a project.
        if p["project"].is_null() {
            let staged = self.staged_for_app().await?;
            return Ok(json!({"items": items, "project": p["project"], "staged": staged}));
        }
        Ok(json!({"items": items, "project": p["project"]}))
    }

    /// The entry an id names, looked up in the list (never joined as a path); `None` for an id of another form or one no entry has.
    fn held_rel(&self, held: &crate::research_pending::Held, id: &str) -> Option<String> {
        if !entry_id_ok(id) {
            return None;
        }
        crate::research_pending::list(&self.engine.ws.dir, held).into_iter().map(|i| i.rel).find(|rel| entry_id(rel) == id)
    }

    /// `app.pending_ratify {entry_id, content_blake3, project?}` (C3 item 2, `review`): `pending.ratify`'s path for the entry the id names,
    /// bound to the blake3 of the entry as drawn (checked on the text the ratify itself reads, `research_pending::ratify_bound`). The entry
    /// joins the knowledge base noted, not validated. An id of another form (a path, `../`, a ratification preview's id) is refused.
    pub(super) async fn pending_ratify_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let (Some(id), Some(hash)) = (p["entry_id"].as_str(), p["content_blake3"].as_str()) else {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`entry_id` and `content_blake3` are strings")));
        };
        // `specs/138b` §19.9 item 6: a change staged for `/ratify`, by its own id; never with a project.
        if super::app_staged::staged_id_ok(id) {
            if !p["project"].is_null() {
                return (json!({"entry_id": id}), Err(err(code::INVALID_PARAMS, "a staged change belongs to the workspace, not to a project")));
            }
            return (json!({"entry_id": id, "staged": true}), self.staged_ratify_for_app(id, hash, by).await);
        }
        if !entry_id_ok(id) {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`entry_id` is a held entry's id (`he-` and 24 hex digits) or a staged change's (`sp-` and 24); a path is never taken")));
        }
        let ids = json!({"entry_id": id});
        let held = match self.held_for(p) {
            Ok(h) => h,
            Err(e) => return (ids, Err(e)),
        };
        let Some(rel) = self.held_rel(&held, id) else { return (ids, Err(err(code::NOT_FOUND, "no held entry has that id; open the list again"))) };
        let (ws, home, hash) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone(), hash.to_string());
        let out = tokio::task::spawn_blocking(move || -> Result<Value, String> {
            let (wrote, path) = crate::research_pending::ratify_bound(&ws, &held, &rel, Some(&hash))?;
            if wrote != crate::research::Wrote::Unchanged {
                super::refresh_kb(&ws, &home)?;
            }
            Ok(json!({"ratified": path, "standing": "noted", "words": NOTED}))
        })
        .await
        .map_err(|e| err(-32000, e.to_string()));
        (ids, match out {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(err(code::INVALID_PARAMS, e)),
            Err(e) => Err(e),
        })
    }

    /// `app.pending_discard {entry_id, project?}` (C3 item 2, `review`): `pending.discard`'s path for the entry the id names. A project's
    /// research is the project's to delete, as at the console.
    pub(super) async fn pending_discard_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        if let Some(id) = p["entry_id"].as_str().filter(|i| super::app_staged::staged_id_ok(i)) {
            if !p["project"].is_null() {
                return (json!({"entry_id": id}), Err(err(code::INVALID_PARAMS, "a staged change belongs to the workspace, not to a project")));
            }
            return (json!({"entry_id": id, "staged": true}), self.staged_discard_for_app(id, by).await);
        }
        let Some(id) = p["entry_id"].as_str().filter(|i| entry_id_ok(i)) else {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`entry_id` is a held entry's id (`he-` and 24 hex digits) or a staged change's (`sp-` and 24); a path is never taken")));
        };
        let ids = json!({"entry_id": id});
        let held = match self.held_for(p) {
            Ok(h) => h,
            Err(e) => return (ids, Err(e)),
        };
        let Some(rel) = self.held_rel(&held, id) else { return (ids, Err(err(code::NOT_FOUND, "no held entry has that id; open the list again"))) };
        let ws = self.engine.ws.dir.clone();
        let out = tokio::task::spawn_blocking(move || crate::research_pending::discard(&ws, &held, &rel)).await.map_err(|e| err(-32000, e.to_string()));
        (ids, match out {
            Ok(Ok(())) => Ok(json!({"discarded": id})),
            Ok(Err(e)) => Err(err(code::INVALID_PARAMS, e)),
            Err(e) => Err(e),
        })
    }

    /// `app.pending_pass {project?}` (C3 item 2, `review`): `pending.pass`'s validator pass, inline (B4): every held entry whose source
    /// the operator's list trusts goes into the shared base. It queues no work. The reply names the moved entries by id.
    pub(super) async fn pending_pass_for_app(&self, p: &Value, _by: &str) -> (Value, RpcOutcome) {
        let held = match self.held_for(p) {
            Ok(h) => h,
            Err(e) => return (json!({}), Err(e)),
        };
        let ids = json!({"project": p["project"].as_str().map(|s| s.chars().take(64).collect::<String>())});
        let (ws, home) = (self.engine.ws.dir.clone(), self.engine.ws.home.clone());
        let sources = crate::fact_sources::SourceList::new(self.engine.cfg.get().validator.sources.clone());
        let out = tokio::task::spawn_blocking(move || super::run_pass(&ws, &home, &held, &sources)).await.map_err(|e| err(-32000, e.to_string()));
        (ids, match out {
            Ok(Ok(moved)) => Ok(json!({"promoted": moved.iter().map(|r| entry_id(r)).collect::<Vec<_>>()})),
            Ok(Err(e)) => Err(err(code::INVALID_PARAMS, e)),
            Err(e) => Err(e),
        })
    }

    /// `app.decisions_review {decision_id, payload_blake3, resolution, note?, mission_id?}` (C3 item 1, `review` only; no seat): the
    /// console's `decisions.review`, bound to the decision's payload hash, recorded with the key as `by`.
    pub(super) async fn decisions_review_for_app(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let id = p["decision_id"].as_str().unwrap_or("");
        if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return (json!({}), Err(err(code::INVALID_PARAMS, "`decision_id` is a provisional decision's id")));
        }
        let ids = json!({"decision_id": id, "resolution": p["resolution"].as_str().filter(|r| matches!(*r, "ratified" | "rejected"))});
        // The mission named, when it has the form of one (§21.2 item 1): this act calls it `mission_id`.
        let ids = super::app_requests::named_ids(&json!({"mission": p["mission_id"]}), ids);
        let m = match self.app_existing_mission(p).await {
            Ok(m) => m,
            Err(e) => return (ids, Err(e)),
        };
        (ids, self.decisions_review_on(&m, p, by).await)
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

    /// Every file a rules write touches, as bytes (`None` when absent): the workspace's and the operator's.
    fn rules_files(f: &Fx) -> Vec<Option<Vec<u8>>> {
        let (home, ws) = (&f.engine.ws.home, &f.engine.ws.dir);
        [crate::ratify::Scope::Workspace, crate::ratify::Scope::Operator].into_iter().flat_map(|s| crate::ratify::pinned_files(home, ws, s, "heuristics.md")).map(|p| std::fs::read(p).ok()).collect()
    }

    /// `specs/138b` §19.16 item 2 (red-team t_0050 P0): a member that passes the check but fails at its write, after an earlier member was
    /// written, leaves no rule accepted and no record: every rules file is put back, and the reply says nothing was accepted. (Run as
    /// root, the read-only folder does not stop the write.)
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c2_a_batch_whose_second_write_fails_accepts_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        propose(&f, "Pin the toolchain in CI images.", "workspace").await;
        propose(&f, "Pin the toolchain version in every CI image before the build starts and caches warm.", "workspace").await;
        propose(&f, "Pin the toolchain version in every CI image before the build starts and caches warm always.", "workspace").await;
        propose(&f, "Prefer rg over grep.", "operator").await;
        let svc = service(&f);
        key_holds(&f, &["review", "private"]);
        let listed = read(&svc, "app.rules_list", Scope::App).await.unwrap();
        let m = |t: &str| { let r = rule(&listed, t); json!({"ref": r["ref"], "content_blake3": r["content_blake3"]}) };
        let untouched = rules_files(&f);
        // 1. The second repeats the first: each passes the check alone, and the second's write is refused once the first is written.
        let dup = act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain version in every CI image before the build starts and caches warm."), m("Pin the toolchain version in every CI image before the build starts and caches warm always.")]})).await.unwrap_err();
        assert!(dup.message.contains("was not accepted") && dup.message.contains("nothing was accepted") && !dup.message.contains("putting"), "{}", dup.message);
        assert_eq!(rules_files(&f), untouched, "the first member's write is put back");
        // 2. The second's ratified copy cannot be written (its folder is read-only), after its live file and the workspace's whole
        // write: all of it is put back.
        use std::os::unix::fs::PermissionsExt;
        let ratified = f.engine.ws.home.join("operator/ratified");
        std::fs::create_dir_all(&ratified).unwrap();
        // The fixture pins the operator's copy without a live file; serve it as ratified, so only the folder stands in the way.
        if let Ok(b) = std::fs::read(ratified.join("heuristics.md")) {
            std::fs::write(f.engine.ws.home.join("operator/heuristics.md"), b).unwrap();
        }
        let before = rules_files(&f);
        std::fs::set_permissions(&ratified, std::fs::Permissions::from_mode(0o555)).unwrap();
        let io = act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain in CI images."), m("Prefer rg over grep.")]})).await.unwrap_err();
        assert!(io.message.contains("nothing was accepted") && io.message.contains("denied") && !io.message.contains("putting"), "{}", io.message);
        assert_eq!(rules_files(&f), before, "every rules file is as it was");
        assert!(events_of(&f, "learn.proposal_resolved").is_empty() && events_of(&f, "provenance.stamp").is_empty(), "no record");
        assert_eq!(read(&svc, "app.rules_list", Scope::App).await.unwrap()["rules"].as_array().unwrap().len(), 4, "all still waiting");
        std::fs::set_permissions(&ratified, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ok = act(&svc, "app.retro_accept", json!({"batch": [m("Pin the toolchain in CI images."), m("Prefer rg over grep.")]})).await.unwrap();
        assert_eq!(ok["accepted"].as_array().unwrap().len(), 2);
        assert!(heuristics(&f).contains("Pin the toolchain in CI images") && events_of(&f, "learn.proposal_resolved").len() == 2);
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

    fn held(f: &Fx, rel: &str, title: &str) -> std::path::PathBuf {
        let p = f.engine.ws.dir.join(crate::research::PENDING_DIR).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, format!("---\ntitle: \"{title}\"\nsource_url: \"https://example.org/x\"\nsource_class: weak\nretrieved: 2026-12-14\n---\n\n# {title}\n")).unwrap();
        p
    }

    /// `specs/138b` AC-13 and AC-28 (C3's rows): held research is ratified only by its entry id with its hash (a `../`, any path or a
    /// ratification preview's id is refused, and `app.ratify_apply` refuses an entry's id), noted, not validated; discarded and passed
    /// through the console's paths; read only on the app's scope, writing nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c3_ac_13_held_research_is_ratified_by_id_and_hash_only() {
        let f = setup(vec![], 5.0, |_| {});
        let a = held(&f, "example.org/a-page.md", "MARK-c3 the held page");
        held(&f, "example.org/b-page.md", "B");
        let svc = service(&f);
        key_holds(&f, &["review", "private", "ratify"]);
        let before = f.m.replay().unwrap().len();
        let listed = svc.extension().call("app.pending_list", json!({}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled").unwrap();
        assert_eq!(f.m.replay().unwrap().len(), before, "the read writes nothing");
        assert_eq!(svc.extension().call("app.pending_list", json!({}), CallContext { scope: Scope::Console, client_id: 7 }).await.expect("handled").unwrap_err().code, code::FORBIDDEN);
        assert!(svc.extension().call("app.pending_list", json!({"rel": "example.org/a-page.md"}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled").is_err());
        let items = listed["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        let it = items.iter().find(|i| i["summary"] == "MARK-c3 the held page").unwrap();
        let (id, hash) = (it["entry_id"].as_str().unwrap().to_string(), it["content_blake3"].as_str().unwrap().to_string());
        assert!(entry_id_ok(&id) && !listed.to_string().contains("a-page.md"), "an id, never the path: {listed}");
        assert_eq!((it["taint"].as_str(), it["source"]["host"].as_str()), (Some("external_untrusted"), Some("example.org")));
        // Paths, `../`, a preview's id and a stale hash are refused; nothing moves.
        for bad in ["example.org/a-page.md", "../../etc/passwd", "he-../../x", "rp_0123456789abcdef01234567", "he-0123456789abcdef0123456"] {
            assert!(act(&svc, "app.pending_ratify", json!({"entry_id": bad, "content_blake3": hash})).await.is_err(), "{bad}");
        }
        assert!(act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": "0".repeat(64)})).await.is_err(), "another hash");
        assert!(act(&svc, "app.ratify_apply", json!({"preview_id": id, "hash": hash})).await.is_err(), "AC-28: ratify_apply refuses an entry's id");
        assert!(a.exists(), "nothing moved");
        // The entry changed after it was drawn: the hash no longer holds.
        std::fs::write(&a, std::fs::read_to_string(&a).unwrap() + "\nedited\n").unwrap();
        assert!(act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": hash})).await.unwrap_err().message.contains("changed"));
        let fresh = crate::research_pending::entry_blake3(&f.engine.ws.dir, &crate::research_pending::Held::Pending, "example.org/a-page.md").unwrap();
        let ok = act(&svc, "app.pending_ratify", json!({"entry_id": id, "content_blake3": fresh})).await.unwrap();
        assert_eq!((ok["standing"].as_str(), ok["words"].as_str()), (Some("noted"), Some(NOTED)));
        assert!(!a.exists() && f.engine.ws.dir.join(crate::research::DIR).join("example.org/a-page.md").exists());
        // Discard by id; the pass names the project or nothing.
        let b = entry_id("example.org/b-page.md");
        assert_eq!(act(&svc, "app.pending_discard", json!({"entry_id": b})).await.unwrap()["discarded"], json!(b));
        assert!(act(&svc, "app.pending_discard", json!({"entry_id": b})).await.is_err(), "once");
        assert!(act(&svc, "app.pending_pass", json!({"project": "no-such-project"})).await.is_err());
        assert_eq!(act(&svc, "app.pending_pass", json!({})).await.unwrap()["promoted"], json!([]));
        let text = events_of(&f, "app.request").iter().map(|e| e.payload.to_string()).collect::<String>();
        assert!(!text.contains("MARK-c3") && !text.contains("a-page.md"), "{text}");
        key_holds(&f, &["private"]);
        assert_eq!(act(&svc, "app.pending_pass", json!({})).await.unwrap_err().code, code::FORBIDDEN, "AC-1: `review` only");
    }

    /// `specs/138b` §2.3 C3 item 2 (red-team t_0050 P1): the listed hash is of the bytes the listed preview was read from, so an entry
    /// changed after the list (its title too) is refused at the old hash, and the new hash lists the new title.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c3_the_listed_hash_binds_the_listed_preview() {
        let f = setup(vec![], 5.0, |_| {});
        let a = held(&f, "example.org/a-page.md", "Shown title");
        let shown = std::fs::read(&a).unwrap();
        let svc = service(&f);
        key_holds(&f, &["review", "private", "ratify"]);
        async fn first(svc: &Arc<EngineService>) -> Value {
            svc.extension().call("app.pending_list", json!({}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled").unwrap()["items"][0].clone()
        }
        let it = first(&svc).await;
        assert_eq!((it["summary"].as_str(), it["content_blake3"].as_str()), (Some("Shown title"), Some(blake3::hash(&shown).to_hex().as_str())));
        held(&f, "example.org/a-page.md", "Swapped title");
        let refused = act(&svc, "app.pending_ratify", json!({"entry_id": it["entry_id"], "content_blake3": it["content_blake3"]})).await.unwrap_err();
        assert!(refused.message.contains("changed"), "{}", refused.message);
        assert!(a.exists(), "nothing moved");
        let now = first(&svc).await;
        assert_eq!((now["summary"].as_str(), now["content_blake3"].as_str()), (Some("Swapped title"), Some(blake3::hash(&std::fs::read(&a).unwrap()).to_hex().as_str())));
    }

    /// `specs/138b` AC-13 (C3 item 1): a provisional decision is kept or reverted bound by its payload hash, under `review` only, through
    /// `decisions.review`'s path, recorded with the key.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_c3_ac_13_a_provisional_decision_is_reviewed_by_its_hash_under_review_only() {
        let f = setup(vec![], 5.0, |_| {});
        let c = crate::tools::Classified { tool: "write_file".into(), tier: crate::tools::ToolTier::Amber, kind: crate::tools::ActionKind::WorktreeEdit, summary: "write src/a.rs".into(), payload: json!({"tool": "write_file", "path": "@worktree/src/a.rs", "bytes": 3, "blake3": "ab"}), pattern: "write_file @worktree/src/*".into() };
        let v = crate::provisional::Verdict::by_rule(true, "ok".into(), crate::provisional::Risk::Routine);
        let ev = crate::provisional::decision_event("dec_a", &c, crate::approval::Tier::Amber, &v, "builder");
        let hash = ev["payload_blake3"].as_str().unwrap().to_string();
        let mut e = EventEnvelope::new(&f.m.id, "decision.provisional", ev);
        e.task_id = Some("t_0001".into());
        e.agent = Some("builder".into());
        f.m.append(e).await.unwrap();
        let svc = service(&f);
        key_holds(&f, &["read", "answer", "control", "private"]);
        let p = json!({"decision_id": "dec_a", "payload_blake3": hash, "resolution": "rejected", "note": "keep t_016 paused"});
        assert_eq!(act(&svc, "app.decisions_review", p.clone()).await.unwrap_err().code, code::FORBIDDEN, "not under `answer` or `control`");
        key_holds(&f, &["read", "review"]);
        // The owed list carries the hash the review is bound to.
        let owed = read(&svc, "app.owed_list", Scope::App).await.unwrap();
        assert!(owed["items"].as_array().unwrap().iter().any(|r| r["kind"] == "provisional" && r["payload_blake3"] == json!(hash)), "{owed}");
        assert!(act(&svc, "app.decisions_review", json!({"decision_id": "dec_a", "payload_blake3": "0".repeat(64), "resolution": "ratified"})).await.unwrap_err().message.contains("changed"));
        assert!(act(&svc, "app.decisions_review", json!({"decision_id": "dec_a", "payload_blake3": hash, "resolution": "allow"})).await.is_err());
        assert!(act(&svc, "app.decisions_review", json!({"decision_id": "../dec_a", "payload_blake3": hash, "resolution": "ratified"})).await.is_err());
        let ok = act(&svc, "app.decisions_review", p).await.unwrap();
        assert_eq!(ok["resolution"], "rejected");
        let r = events_of(&f, "decision.reviewed");
        assert_eq!((r[0].payload["by"].as_str(), r[0].payload["note"].as_str()), (Some("app:app-0c2c3c"), Some("keep t_016 paused")));
        let text = events_of(&f, "app.request").iter().map(|e| e.payload.to_string()).collect::<String>();
        assert!(!text.contains("t_016 paused"), "the record never carries the note: {text}");
    }

    /// `specs/138b` §21.2 item 1: a provisional decision is reviewed in the mission it was drawn in, whichever the daemon has open. A
    /// review that reaches another mission finds no such decision there and records none; the act's record names the mission sent.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_a_provisional_decision_drawn_before_another_pick_is_reviewed_where_it_was_drawn() {
        let f = setup(vec![], 5.0, |_| {});
        let c = crate::tools::Classified { tool: "write_file".into(), tier: crate::tools::ToolTier::Amber, kind: crate::tools::ActionKind::WorktreeEdit, summary: "write src/a.rs".into(), payload: json!({"tool": "write_file", "path": "@worktree/src/a.rs", "bytes": 3, "blake3": "ab"}), pattern: "write_file @worktree/src/*".into() };
        let v = crate::provisional::Verdict::by_rule(true, "ok".into(), crate::provisional::Risk::Routine);
        let raise = |mission: &str, id: &str| {
            let ev = crate::provisional::decision_event(id, &c, crate::approval::Tier::Amber, &v, "builder");
            let hash = ev["payload_blake3"].as_str().unwrap().to_string();
            let mut e = EventEnvelope::new(mission, "decision.provisional", ev);
            e.task_id = Some("t_0001".into());
            (e, hash)
        };
        let (e, hash) = raise(&f.m.id, "dec_a");
        f.m.append(e).await.unwrap();
        let svc = service(&f);
        key_holds(&f, &["read", "review"]);
        std::fs::create_dir_all(delphi_core::sessions::dir(&f.engine.ws.dir, "m-other").join("events")).unwrap();
        svc.set_app_mission(Some("m-other".into()));
        // The same action was decided in the other mission too: its hash is the same, its id is not, and the id is what a review looks up.
        let other = svc.mission(Some("m-other")).await.unwrap();
        let (e, same) = raise("m-other", "dec_b");
        other.append(e).await.unwrap();
        assert_eq!(same, hash);
        let reviewed = |m: &crate::mission::MissionState| m.replay().unwrap().iter().filter(|e| e.kind == "decision.reviewed").count();

        let p = |mission: Option<&str>| {
            let mut p = json!({"decision_id": "dec_a", "payload_blake3": hash, "resolution": "ratified"});
            if let Some(m) = mission {
                p["mission_id"] = json!(m);
            }
            p
        };
        // An app that names none asks the mission the daemon has open, as before: refused, nothing recorded in either.
        assert_eq!(act(&svc, "app.decisions_review", p(None)).await.unwrap_err().code, code::NOT_FOUND);
        assert_eq!(act(&svc, "app.decisions_review", p(Some("m-nowhere"))).await.unwrap_err().code, code::NOT_FOUND);
        assert_eq!(act(&svc, "app.decisions_review", p(Some("../x"))).await.unwrap_err().code, code::INVALID_PARAMS);
        assert_eq!((reviewed(&f.m), reviewed(&other)), (0, 0));
        assert!(!delphi_core::sessions::dir(&f.engine.ws.dir, "m-nowhere").exists());
        act(&svc, "app.decisions_review", p(Some(&f.m.id))).await.unwrap_or_else(|e| panic!("{}", e.message));
        assert_eq!((reviewed(&f.m), reviewed(&other)), (1, 0));
        let records = events_of(&f, "app.request");
        assert!(records.iter().any(|e| e.payload["method"] == "app.decisions_review" && e.payload["state"] == "done" && e.payload["ids"]["mission_id"] == json!(f.m.id)), "the record names the mission");
        assert!(!records.iter().any(|e| e.payload["ids"]["mission_id"] == "../x"), "never the raw input");
    }
}
