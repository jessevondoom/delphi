//! Reviews from the window (spec 138b §2.3, slice C2; rows 29 and 30): `/retro`'s rules, the accepted lessons and the typed lesson.
//!
//! The window reads by the fixed word `rules` (`app.rules_list`, `private`) and acts by a fixed act word. This module builds the daemon's
//! parameters from the ids, the daemon's hashes and the fields the operator typed; a rule's text, a title or a label never goes back.
//! Accepting a rule is a bound act (spec 138b §3: "yes (accept)"): each rule's nonce is bound to `rule:<key>` and the daemon's hash of the
//! rule drawn, the key being [`rule_key`] of its reference, which the bridge works out again from the reference it sends, so a nonce
//! drawn for one rule is never spent on another. A batch spends one nonce per rule before anything is sent, and the daemon applies it
//! whole or not at all. The typed lesson is bound to the `lesson` form. Reject and unteach take none (§3).

use serde_json::{json, Value};

use crate::client::Method;
use crate::nonce::{Bound, Nonces};

/// The acts, by the word the window names them with, and the daemon's method for each.
pub const ACTS: [(&str, Method); 4] = [("retro_accept", Method::RetroAccept), ("retro_reject", Method::RetroReject), ("lesson_unteach", Method::LessonUnteach), ("lesson_teach", Method::LessonTeach)];

/// The most rules one batch sends (the daemon's `app_review::BATCH_MAX`).
pub const BATCH_MAX: usize = 25;
/// The longest typed lesson sent (the daemon's `app_review::TEACH_MAX`).
pub const TEACH_MAX: usize = 2_000;

/// Whether `act` is one of this module's.
pub fn is_act(arg: &Value) -> bool {
    arg["act"].as_str().is_some_and(|a| ACTS.iter().any(|(w, _)| *w == a))
}

/// A rule's reference as the daemon gives one: `<mission>/<id>`, printable, at most 160 bytes.
fn reference(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 160 && s.contains('/') && !s.chars().any(|c| c.is_control() || c.is_whitespace()))
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// A role's or a lesson's id: letters, digits, `-` and `_`.
fn plain(v: &Value, max: usize) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

/// The item a rule's nonce is bound to: `rule:` and 24 hex digits of the blake3 of its reference (the daemon's `app.rules_list` gives the
/// same as each rule's `key`). A reference holds a `/`, which an item's id cannot.
pub fn rule_key(reference: &str) -> String {
    format!("rule:{}", &blake3::hash(reference.as_bytes()).to_hex()[..24])
}

/// The deadline of a rule's nonce (`crate::nonce::ListOf::Rule`): `app.rules_list` still lists a rule whose reference has that key and
/// whose hash is that hash. No timeout.
pub fn rule_listed(list: &Value, id: &str, hash: &str) -> Result<(), &'static str> {
    let found = list["rules"].as_array().into_iter().flatten().find(|r| r["ref"].as_str().is_some_and(|x| rule_key(x) == id));
    match found {
        None => Err("the daemon no longer lists that rule"),
        Some(r) if r["content_blake3"].as_str() != Some(hash) => Err("the rule changed since it was drawn"),
        Some(_) => Ok(()),
    }
}

/// One rule of an accept: its reference, the daemon's hash and an optional scope (`workspace` or `operator`; the daemon allows only the
/// proposed one or `workspace`). `None` when a field is missing, not of its shape, or one is sent that it does not take.
fn accept_member(v: &Value, extra: &[&str]) -> Option<Value> {
    let o = v.as_object()?;
    if o.keys().any(|k| !["ref", "content_blake3", "scope"].contains(&k.as_str()) && !extra.contains(&k.as_str())) {
        return None;
    }
    let mut p = json!({"ref": reference(&v["ref"])?, "content_blake3": hash(&v["content_blake3"])?});
    match &v["scope"] {
        Value::Null => {}
        Value::String(s) if s == "workspace" || s == "operator" => p["scope"] = json!(s),
        _ => return None,
    }
    Some(p)
}

/// The method and parameters of an act, from the window's fields (the nonces already taken out):
/// - `retro_accept {ref, content_blake3, scope?}`, or `{batch: [{ref, content_blake3, scope?}, …]}` of 1 to [`BATCH_MAX`];
/// - `retro_reject {ref}`; `lesson_unteach {role, id}`;
/// - `lesson_teach {role, text}`: the text as the operator typed it in the form's fields, at most [`TEACH_MAX`] characters.
///
/// `None` when a field is missing or not of its shape, or one is sent that the act does not take.
pub fn act_params(arg: &Value) -> Option<(Method, Value)> {
    let o = arg.as_object()?;
    let act = arg["act"].as_str()?;
    let method = ACTS.iter().find(|(a, _)| *a == act).map(|(_, m)| *m)?;
    let takes = |keys: &[&str]| o.keys().all(|k| k == "act" || keys.contains(&k.as_str()));
    let params = match method {
        Method::RetroAccept if o.contains_key("batch") => {
            let batch = arg["batch"].as_array().filter(|b| !b.is_empty() && b.len() <= BATCH_MAX)?;
            if !takes(&["batch"]) {
                return None;
            }
            json!({"batch": batch.iter().map(|m| accept_member(m, &["nonce"])).collect::<Option<Vec<_>>>()?})
        }
        Method::RetroAccept => {
            let mut rest = arg.clone();
            rest.as_object_mut()?.remove("act");
            accept_member(&rest, &[])?
        }
        Method::RetroReject if takes(&["ref"]) => json!({"ref": reference(&arg["ref"])?}),
        Method::LessonUnteach if takes(&["role", "id"]) => json!({"role": plain(&arg["role"], 64)?, "id": plain(&arg["id"], 32)?}),
        Method::LessonTeach if takes(&["role", "text"]) => {
            let text = arg["text"].as_str().filter(|t| !t.trim().is_empty() && t.chars().count() <= TEACH_MAX)?;
            json!({"role": plain(&arg["role"], 64)?, "text": text})
        }
        _ => return None,
    };
    Some((method, params))
}

/// The `work_act` command's body for this module's acts, after the window check: every nonce is taken out and spent first, against the
/// item its rule or form names (an accept: one per rule, `rule:<key>` and its hash; a teach: the `lesson` form; reject and unteach none),
/// then the parameters are built and sent. A missing, early, reused or wrong-item nonce, or a malformed act, never reaches `send`; a batch
/// with one such rule sends nothing.
pub fn act(nonces: &Nonces, mut arg: Value, now: std::time::Instant, send: impl FnOnce(Method, Value) -> Result<Value, String>) -> Result<Value, String> {
    let presented = crate::nonce::strip(&mut arg);
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    match arg["act"].as_str() {
        Some("retro_accept") if arg.get("batch").is_some() => {
            let members = arg["batch"].as_array().cloned().unwrap_or_default();
            if members.is_empty() || members.len() > BATCH_MAX {
                return Err("a batch is 1 to 25 rules".into());
            }
            // Every rule's own nonce, spent before anything is sent; the batch carries no nonce of its own.
            for m in &members {
                let bound = Bound::Item { id: rule_key(&s(m, "ref")), hash: s(m, "content_blake3"), sel: None };
                nonces.take(m["nonce"].as_str(), &bound, now).map_err(|r| r.words().to_string())?;
            }
        }
        Some("retro_accept") => {
            let bound = Bound::Item { id: rule_key(&s(&arg, "ref")), hash: s(&arg, "content_blake3"), sel: None };
            nonces.take(presented.as_deref(), &bound, now).map_err(|r| r.words().to_string())?;
        }
        Some("lesson_teach") => nonces.take(presented.as_deref(), &Bound::Form("lesson"), now).map_err(|r| r.words().to_string())?,
        _ => {}
    }
    let Some((method, params)) = act_params(&arg) else {
        return Err("that is not a review this app sends, or one of its fields is not of the shape it takes".into());
    };
    send(method, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    /// Spec 138b AC-13 (the bridge's half): an accept is a reference, the daemon's hash and a scope; never a rule's text. A field the act
    /// does not take, a path for a role or a lesson, or a batch past 25 is refused before anything is sent.
    #[test]
    fn spec_138b_c2_ac_13_a_review_is_ids_hashes_and_typed_text_only() {
        assert_eq!(act_params(&json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H})), Some((Method::RetroAccept, json!({"ref": "m1/p1", "content_blake3": H}))));
        assert_eq!(act_params(&json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H, "scope": "workspace"})), Some((Method::RetroAccept, json!({"ref": "m1/p1", "content_blake3": H, "scope": "workspace"}))));
        assert_eq!(act_params(&json!({"act": "retro_accept", "batch": [{"ref": "m1/p1", "content_blake3": H, "nonce": "x"}, {"ref": "m1/p2", "content_blake3": H2}]})), Some((Method::RetroAccept, json!({"batch": [{"ref": "m1/p1", "content_blake3": H}, {"ref": "m1/p2", "content_blake3": H2}]}))));
        assert_eq!(act_params(&json!({"act": "retro_reject", "ref": "m1/p1"})), Some((Method::RetroReject, json!({"ref": "m1/p1"}))));
        assert_eq!(act_params(&json!({"act": "lesson_unteach", "role": "builder", "id": "L-W-001"})), Some((Method::LessonUnteach, json!({"role": "builder", "id": "L-W-001"}))));
        assert_eq!(act_params(&json!({"act": "lesson_teach", "role": "builder", "text": "T: x D: y"})), Some((Method::LessonTeach, json!({"role": "builder", "text": "T: x D: y"}))));
        let many: Vec<Value> = (0..26).map(|i| json!({"ref": format!("m1/p{i}"), "content_blake3": H})).collect();
        for bad in [
            json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H, "text": "Pin the toolchain"}),
            json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H, "scope": "team"}),
            json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": "00"}),
            json!({"act": "retro_accept", "ref": "no slash", "content_blake3": H}),
            json!({"act": "retro_accept", "batch": []}),
            json!({"act": "retro_accept", "batch": many}),
            json!({"act": "retro_accept", "batch": [{"ref": "m1/p1", "content_blake3": H, "text": "x"}]}),
            json!({"act": "retro_accept", "batch": [{"ref": "m1/p1", "content_blake3": H}], "ref": "m1/p2"}),
            json!({"act": "retro_reject", "ref": "m1/p1", "content_blake3": H}),
            json!({"act": "lesson_unteach", "role": "../builder", "id": "L-W-001"}),
            json!({"act": "lesson_unteach", "role": "builder", "id": "L-W-001/../x"}),
            json!({"act": "lesson_teach", "role": "builder", "text": "x".repeat(TEACH_MAX + 1)}),
            json!({"act": "lesson_teach", "role": "builder", "text": "  "}),
            json!({"act": "lesson_teach", "role": "builder", "text": "T: x D: y", "from": "note n3"}),
            json!({"act": "retro_promote", "ref": "m1/p1"}),
        ] {
            assert_eq!(act_params(&bad), None, "{bad}");
        }
        assert!(rule_key("m1/p1").starts_with("rule:") && rule_key("m1/p1").len() == 29 && rule_key("m1/p1") != rule_key("m1/p2"));
        let list = json!({"rules": [{"ref": "m1/p1", "content_blake3": H}]});
        assert_eq!(rule_listed(&list, &rule_key("m1/p1"), H), Ok(()));
        assert!(rule_listed(&list, &rule_key("m1/p1"), H2).is_err() && rule_listed(&list, &rule_key("m1/p2"), H).is_err());
    }

    /// Spec 138b §2.5 H2 for C2's acts: an accept needs its rule's nonce (issued for that rule and hash, at least 500 ms before), a batch
    /// one per rule, and a teach the lesson form's; with one wrong, nothing is sent. Reject and unteach take none.
    #[test]
    fn spec_138b_c2_each_bound_review_spends_its_own_nonce_before_anything_is_sent() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let later = t0 + Duration::from_secs(1);
        let one = n.issue(Bound::Item { id: rule_key("m1/p1"), hash: H.into(), sel: None }, None, t0).unwrap();
        let two = n.issue(Bound::Item { id: rule_key("m1/p2"), hash: H2.into(), sel: None }, None, t0).unwrap();
        let sent = std::cell::Cell::new(0);
        let send = |_: Method, _: Value| { sent.set(sent.get() + 1); Ok(json!({})) };
        // Rule 2's nonce is not rule 1's, and an early one is refused.
        assert!(act(&n, json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H, "nonce": two}), later, send).is_err());
        assert!(act(&n, json!({"act": "retro_accept", "ref": "m1/p1", "content_blake3": H, "nonce": one}), t0, send).is_err(), "within 500 ms");
        assert_eq!(sent.get(), 0);
        let one = n.issue(Bound::Item { id: rule_key("m1/p1"), hash: H.into(), sel: None }, None, t0).unwrap();
        let two = n.issue(Bound::Item { id: rule_key("m1/p2"), hash: H2.into(), sel: None }, None, t0).unwrap();
        // A batch with one member's nonce wrong sends nothing.
        assert!(act(&n, json!({"act": "retro_accept", "batch": [{"ref": "m1/p1", "content_blake3": H, "nonce": one}, {"ref": "m1/p2", "content_blake3": H2, "nonce": "0".repeat(32)}]}), later, send).is_err());
        assert_eq!(sent.get(), 0);
        let one = n.issue(Bound::Item { id: rule_key("m1/p1"), hash: H.into(), sel: None }, None, t0).unwrap();
        assert!(act(&n, json!({"act": "retro_accept", "batch": [{"ref": "m1/p1", "content_blake3": H, "nonce": one}, {"ref": "m1/p2", "content_blake3": H2, "nonce": two}]}), later, send).is_ok());
        assert_eq!(sent.get(), 1, "one call for the batch");
        let form = n.issue(Bound::Form("lesson"), None, t0).unwrap();
        assert!(act(&n, json!({"act": "lesson_teach", "role": "builder", "text": "T: x D: y"}), later, send).is_err(), "no nonce");
        assert!(act(&n, json!({"act": "lesson_teach", "role": "builder", "text": "T: x D: y", "nonce": form}), later, send).is_ok());
        assert!(act(&n, json!({"act": "retro_reject", "ref": "m1/p3"}), later, send).is_ok() && act(&n, json!({"act": "lesson_unteach", "role": "builder", "id": "L-W-001"}), later, send).is_ok());
        assert_eq!(sent.get(), 4);
    }
}
