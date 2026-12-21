//! Answering a card from the window (spec 138a §2.2, slice A2): the one method of the daemon's `answer` grant,
//! `app.approval_resolve`, the console's answer bound to the card's id, its workspace and the hash of the action it showed.
//!
//! The window hands over the card's ids, the answer it chose and, for a denial, the reason the operator typed. This builds the
//! daemon's parameters from those fields alone, each checked for shape: an id is an id, the hash is a hash, the answer is one of
//! the console's four, and the reason is one bounded line. Nothing else the window hands over is passed on, and never a pattern:
//! `allow similar` uses the one the daemon built and the card showed (AC-4).
//!
//! The command is the `main` window's only ([`MAIN_WINDOW`]), as the control commands are, and in the window it is called from the
//! card view alone (`app/src/screens/Card.tsx`; `app/test/call-sites.test.ts` finds every call site).
//!
//! An answer is a bound act (spec 138b §2.1 rule 8): the window sends the card's nonce with it, and the command takes it out and
//! spends it (`nonce`) before these parameters are built. A `nonce` field is never among them, whatever the window sends.

use serde_json::{json, Value};

use crate::client::Method;

/// The one window that may answer a card or stop work (spec 138a §2.2 item 7): the window `tauri.conf.json` names and
/// `capabilities/default.json` grants to.
pub const MAIN_WINDOW: &str = "main";

/// The longest reason a denial carries, in characters (the daemon keeps the first 500).
pub const REASON_MAX: usize = 500;

/// The console's four answers (OD-2): `allow_similar` and `allow_session` only where the card offers them, which the daemon checks.
pub const DECISIONS: [&str; 4] = ["allow", "allow_similar", "allow_session", "deny"];

/// Whether the window that called is the one that may answer or stop work.
pub fn from_main_window(label: &str) -> bool {
    label == MAIN_WINDOW
}

/// A card's id as the daemon makes one: `ap_`, then letters, digits, `_` and `-`.
fn approval_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() > 3 && s.len() <= 64 && s.starts_with("ap_") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

/// A workspace's id as the daemon names one on a card: `ws_` and lower-case hex (or a test's lower-case word).
fn workspace(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() > 3 && s.len() <= 40 && s.starts_with("ws_") && s[3..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// The blake3 of the action the card showed: 64 lower-case hex digits.
fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// An instance nonce or a plan hash as the daemon showed it: letters, digits and `_-:` only, at most 128.
fn tag(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':')))
}

/// What the operator typed as the reason, as one line: line ends and control characters become spaces, runs of space one space.
/// `None` when it is not text or is longer than [`REASON_MAX`].
fn reason(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let line = s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    (line.chars().count() <= REASON_MAX).then_some(line)
}

/// A `source` card's three answers (spec 138b §2.4 K1 item 2; the daemon's `SOURCE_CHOICES`).
pub const SOURCE_CHOICES: [&str; 3] = ["trust", "reject", "not_now"];

/// The closed list of kinds a trusted source is recorded as (spec 028 §10.3; the daemon's `research::trusted::KINDS`).
pub const SOURCE_KINDS: [&str; 6] = ["standards", "government", "journal", "encyclopedia", "documentation", "news"];

/// A raised card's id as the daemon names one: `raised:`, then letters, digits, `_` and `-`.
fn raised_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("raised:").is_some_and(|r| !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')))
}

/// A mission's id as the daemon takes one: lower-case letters, digits and `-`, not starting with `-`, at most 64.
fn mission_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}

/// The parameters of `app.approval_resolve` for a raised `source` card (spec 138b §2.4 K1, AC-14): the window's `{approval_id,
/// mission_id, payload_blake3, choice, kind}`, where `choice` is `trust` with a `kind` from [`SOURCE_KINDS`], or `reject` or `not_now`
/// with no `kind`. Anything else is `None`: a `trust` without a kind, a kind with another answer, a reason, or a broker card's
/// `decision` or `workspace`. Nothing is defaulted; the daemon's parameter for the answer is `decision`.
fn source_params(arg: &Value) -> Option<Value> {
    if !arg["reason"].is_null() || !arg["decision"].is_null() || !arg["workspace"].is_null() {
        return None;
    }
    let choice = arg["choice"].as_str().filter(|c| SOURCE_CHOICES.contains(c))?;
    let mut p = json!({
        "approval_id": raised_id(&arg["approval_id"])?,
        "mission_id": mission_id(&arg["mission_id"])?,
        "payload_blake3": hash(&arg["payload_blake3"])?,
        "decision": choice,
    });
    match (choice, &arg["kind"]) {
        ("trust", Value::String(k)) if SOURCE_KINDS.contains(&k.as_str()) => p["kind"] = json!(k),
        ("trust", _) => return None,
        (_, Value::Null) => {}
        _ => return None,
    }
    Some(p)
}

/// A `fetch_request` card's two answers (spec 138b §2.4 K2 item 3; the daemon's `fetch_request.rs`).
pub const FETCH_CHOICES: [&str; 2] = ["approve", "decline"];

/// At most this many items on a `fetch_request` card (the daemon's `fetch_request::MAX_ITEMS`): an index is below it.
pub const FETCH_MAX: u64 = 10;

/// The ticked items of an approve: a non-empty list of whole numbers below [`FETCH_MAX`], strictly ascending (so none twice).
fn selected(v: &Value) -> Option<Value> {
    let a = v.as_array().filter(|a| !a.is_empty() && a.len() as u64 <= FETCH_MAX)?;
    let mut last: Option<u64> = None;
    for x in a {
        let i = x.as_u64().filter(|i| *i < FETCH_MAX)?;
        if last.is_some_and(|l| l >= i) {
            return None;
        }
        last = Some(i);
    }
    Some(Value::Array(a.clone()))
}

/// The parameters of `app.approval_resolve` for a raised `fetch_request` card (spec 138b §2.4 K2, AC-15): the window's `{approval_id,
/// mission_id, payload_blake3, choice, selected}`, where `choice` is `approve` with `selected`, the ticked items' indices ascending, or
/// `decline` with none. Anything else is `None`: an approve with nothing ticked, a decline with ticks, a reason, a `kind`, or a broker
/// card's `decision` or `workspace`. The daemon's parameter for the answer is `decision`.
fn fetch_params(arg: &Value) -> Option<Value> {
    if !arg["reason"].is_null() || !arg["decision"].is_null() || !arg["workspace"].is_null() || !arg["kind"].is_null() {
        return None;
    }
    let choice = arg["choice"].as_str().filter(|c| FETCH_CHOICES.contains(c))?;
    let mut p = json!({
        "approval_id": raised_id(&arg["approval_id"])?,
        "mission_id": mission_id(&arg["mission_id"])?,
        "payload_blake3": hash(&arg["payload_blake3"])?,
        "decision": choice,
    });
    match (choice, &arg["selected"]) {
        ("approve", v) => p["selected"] = selected(v)?,
        (_, Value::Null) => {}
        _ => return None,
    }
    Some(p)
}

/// The parameters of `app.approval_resolve` for what the window handed over, or `None` when a field is missing or not of its
/// shape, or a reason comes with anything but a denial. A field the method does not take is dropped. A `raised:` id is a `source`
/// card's answer and takes [`source_params`]'s shape alone, or, when its choice is a fetch card's, [`fetch_params`]'s; the two sets
/// of choices do not meet, and the daemon checks the card's kind again.
pub fn params(arg: &Value) -> Option<Value> {
    if arg["approval_id"].as_str().is_some_and(|i| i.starts_with("raised:")) {
        if arg["choice"].as_str().is_some_and(|c| FETCH_CHOICES.contains(&c)) {
            return fetch_params(arg);
        }
        return source_params(arg);
    }
    let decision = arg["decision"].as_str().filter(|d| DECISIONS.contains(d))?;
    let mut p = json!({
        "approval_id": approval_id(&arg["approval_id"])?,
        "workspace": workspace(&arg["workspace"])?,
        "payload_blake3": hash(&arg["payload_blake3"])?,
        "decision": decision,
    });
    // An approving answer carries the card's instance and plan hash, and the press's `isTrusted` (spec 058 §24.14 E3-6 items 2 and 3).
    // The window's own claim is `trusted`; this bridge attests the other two: the press is on the card's button, and it comes after the
    // focus guard, since the bridge spent a nonce at least its own 500 ms old before it called the daemon.
    if decision != "deny" {
        // the typed action, derived from the decision (the daemon requires it and checks it is the decision's own)
        p["action"] = json!(match decision {
            "allow_similar" => "similar",
            "allow_session" => "session",
            _ => "once",
        });
        if let Some(i) = tag(&arg["instance"]) {
            p["instance"] = json!(i);
        }
        if let Some(h) = tag(&arg["plan_hash"]) {
            p["plan_hash"] = json!(h);
        }
        if arg["trusted"] == json!(true) {
            p["trusted"] = json!("1");
            p["on_button"] = json!("1");
            p["past_guard"] = json!("1");
        }
    }
    match &arg["reason"] {
        Value::Null => {}
        v if decision == "deny" => {
            let r = reason(v)?;
            if !r.is_empty() {
                p["reason"] = json!(r);
            }
        }
        _ => return None,
    }
    Some(p)
}

/// Compact JSON with every object's keys sorted: the daemon's `canonical_json`, which its hash covers. Numbers are written from
/// the parsed value as the daemon writes them, so the digits drawn are the daemon's, not what JavaScript would make of them.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[k.as_str()]))).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// `approval.list` with each card's arguments added as the card draws them (`payload_fields`): one `[name, text]` per field, in
/// the hash's order, a text field as its text and any other as its canonical JSON (spec 138a §2.2 item 1). A payload that is not
/// an object is one field, `(the whole action)`.
pub fn with_fields(mut list: Value) -> Value {
    if let Some(cards) = list.as_array_mut() {
        for c in cards.iter_mut() {
            let text = |v: &Value| v.as_str().map(String::from).unwrap_or_else(|| canonical(v));
            let fields: Vec<Value> = match &c["payload"] {
                Value::Object(m) => {
                    let mut keys: Vec<&String> = m.keys().collect();
                    keys.sort();
                    keys.into_iter().map(|k| json!([k, text(&m[k.as_str()])])).collect()
                }
                other => vec![json!(["(the whole action)", text(other)])],
            };
            if c.is_object() {
                c["payload_fields"] = Value::Array(fields);
            }
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Method;

    /// Red-team P3 #12: a number is drawn as the daemon's digits. JavaScript would make `12345678901234567891` into
    /// `12345678901234567000`; the bridge writes the field from the parsed value as the daemon hashed it.
    #[test]
    fn spec_058_e3_an_approval_carries_the_instance_the_plan_and_the_trusted_press_and_a_denial_none() {
        let a = |d: &str, extra: Value| {
            let mut v = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": d, "instance": "in_7", "plan_hash": H});
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            params(&v).unwrap()
        };
        let ok = a("allow", json!({"trusted": true}));
        assert_eq!((ok["instance"].as_str(), ok["plan_hash"].as_str(), ok["trusted"].as_str(), ok["on_button"].as_str(), ok["past_guard"].as_str()), (Some("in_7"), Some(H), Some("1"), Some("1"), Some("1")));
        let untrusted = a("allow", json!({"trusted": false}));
        assert!(untrusted.get("trusted").is_none() && untrusted.get("on_button").is_none() && untrusted.get("past_guard").is_none());
        let deny = a("deny", json!({"trusted": true}));
        assert!(deny.get("instance").is_none() && deny.get("trusted").is_none());
        assert!(a("allow", json!({"instance": "bad value!"})).get("instance").is_none());
    }

    #[test]
    fn spec_138a_ac_5_the_cards_fields_are_the_daemons_text_numbers_included() {
        let list: Value = serde_json::from_str(r#"[{"approval_id": "ap_1", "payload": {"z": 12345678901234567891, "a": "rm  -rf\n", "m": {"b": 0.1, "a": [1, "x"]}, "n": -9007199254740993}}, {"approval_id": "ap_2", "payload": "whole"}, "not a card"]"#).unwrap();
        let out = with_fields(list);
        assert_eq!(out[0]["payload_fields"], json!([["a", "rm  -rf\n"], ["m", "{\"a\":[1,\"x\"],\"b\":0.1}"], ["n", "-9007199254740993"], ["z", "12345678901234567891"]]));
        assert_eq!(out[1]["payload_fields"], json!([["(the whole action)", "whole"]]));
        assert_eq!(out[2], json!("not a card"));
        assert_eq!(canonical(&json!({"b": 1, "a": {"d": null, "c": "\u{202e}"}})), "{\"a\":{\"c\":\"\u{202e}\",\"d\":null},\"b\":1}");
    }

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn spec_138a_an_answer_is_the_cards_ids_the_answer_and_a_typed_reason_and_nothing_else() {
        let full = json!({"approval_id": "ap_1a2b3c4d_0007", "workspace": "ws_0123456789abcdef", "payload_blake3": H, "decision": "allow_similar",
            "pattern": "shell *", "by": "console-1", "tool": "shell", "payload": {"command": "rm -rf ~"}, "totp": "123456"});
        assert_eq!(params(&full).unwrap(), json!({"approval_id": "ap_1a2b3c4d_0007", "workspace": "ws_0123456789abcdef", "payload_blake3": H, "decision": "allow_similar", "action": "similar"}));
        for d in DECISIONS {
            let p = params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": d})).unwrap();
            assert_eq!(p["decision"], d);
            assert_eq!(p.get("action").and_then(Value::as_str), match d { "allow" => Some("once"), "allow_similar" => Some("similar"), "allow_session" => Some("session"), _ => None }, "the typed action is sent for an approval, none for a denial");
        }
        // A denial carries what the operator typed, as one line; an empty reason is no reason.
        let deny = |r: Value| params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "deny", "reason": r}));
        assert_eq!(deny(json!("  not\nthis \u{7}one\t")).unwrap()["reason"], "not this one");
        assert!(deny(json!("   ")).unwrap().get("reason").is_none());
        assert_eq!(deny(json!("x".repeat(REASON_MAX))).unwrap()["reason"].as_str().unwrap().len(), REASON_MAX);
        assert!(deny(json!("x".repeat(REASON_MAX + 1))).is_none() && deny(json!(7)).is_none());
        // A reason with an allow, an unknown answer, or an id, a workspace or a hash of another shape: no answer at all.
        assert!(params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow", "reason": "x"})).is_none());
        for bad in [
            json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "approve"}),
            json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H}),
            json!({"approval_id": "../ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": "ap_1 ", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": "ap_", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": 7, "workspace": "ws_test", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": "ap_1", "workspace": "/Users/x", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": "ap_1", "workspace": "ws_TEST", "payload_blake3": H, "decision": "allow"}),
            json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": &H[1..], "decision": "allow"}),
            json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H.to_uppercase(), "decision": "allow"}),
            Value::Null,
        ] {
            assert!(params(&bad).is_none(), "{bad}");
        }
        // The answer is the `answer` grant's, sent as a request is, and not a read.
        assert!(Method::ApprovalResolve.asks() && Method::ApprovalResolve.grant() == "answer" && !Method::ApprovalResolve.paired_only());
        assert_eq!(Method::ApprovalResolve.name(), "app.approval_resolve");
    }

    /// Spec 138b AC-14: a source card's answer is `trust` with a kind from the closed list, `reject` or `not_now`, bound to the card's
    /// id, its mission and its hash; nothing is defaulted, and no other shape leaves the bridge.
    #[test]
    fn spec_138b_ac_14_a_source_answer_has_only_its_shape_and_trust_needs_a_kind() {
        let base = |choice: &str| json!({"approval_id": "raised:rd_001", "mission_id": "m-research-1", "payload_blake3": H, "choice": choice});
        let with = |choice: &str, k: Value| {
            let mut a = base(choice);
            a["kind"] = k;
            a
        };
        // The three answers, and only the fields the daemon takes: `choice` becomes its `decision`; the nonce and anything else are dropped.
        let mut t = with("trust", json!("documentation"));
        t["nonce"] = json!("x");
        t["host"] = json!("evil.example");
        t["summary"] = json!("trust me");
        assert_eq!(params(&t).unwrap(), json!({"approval_id": "raised:rd_001", "mission_id": "m-research-1", "payload_blake3": H, "decision": "trust", "kind": "documentation"}));
        for k in SOURCE_KINDS {
            assert_eq!(params(&with("trust", json!(k))).unwrap()["kind"], k);
        }
        assert_eq!(params(&base("reject")).unwrap(), json!({"approval_id": "raised:rd_001", "mission_id": "m-research-1", "payload_blake3": H, "decision": "reject"}));
        assert_eq!(params(&base("not_now")).unwrap()["decision"], "not_now");
        // Trust needs a kind from the list; no other answer takes one; no broker answer, reason or workspace rides along.
        let mut bad = vec![
            base("trust"),
            with("trust", json!("")),
            with("trust", json!("blog")),
            with("trust", json!("Documentation")),
            with("trust", json!(["documentation"])),
            with("reject", json!("news")),
            with("not_now", json!("news")),
            base("allow"),
            base("deny"),
            base("approve"),
            json!({"approval_id": "raised:rd_001", "mission_id": "m-1", "payload_blake3": H, "decision": "reject"}),
        ];
        for (k, v) in [("reason", json!("because")), ("decision", json!("reject")), ("workspace", json!("ws_test"))] {
            let mut a = base("reject");
            a[k] = v;
            bad.push(a);
        }
        for (k, v) in [
            ("approval_id", json!("raised:")),
            ("approval_id", json!("raised:../x")),
            ("approval_id", json!("raised:rd 1")),
            ("approval_id", json!(format!("raised:{}", "a".repeat(65)))),
            ("mission_id", json!("")),
            ("mission_id", json!("-m")),
            ("mission_id", json!("M-1")),
            ("mission_id", json!("../m")),
            ("mission_id", json!("a".repeat(65))),
            ("mission_id", Value::Null),
            ("payload_blake3", json!(&H[1..])),
            ("payload_blake3", json!(H.to_uppercase())),
        ] {
            let mut a = base("reject");
            a[k] = v;
            bad.push(a);
        }
        for b in bad {
            assert!(params(&b).is_none(), "{b}");
        }
        // A broker card's answer cannot name a source answer, nor take a kind or a mission.
        assert!(params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "choice": "trust", "kind": "news"})).is_none());
        assert_eq!(params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "deny", "kind": "news", "mission_id": "m-1"})).unwrap(), json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "deny"}));
        // The lists are the daemon's: its answers and the closed list of kinds (028 §10.3).
        let daemon = include_str!("../../../crates/delphi-engine/src/source_answer.rs");
        assert!(daemon.contains(&format!("pub const SOURCE_CHOICES: [&str; 3] = [{}];", SOURCE_CHOICES.map(|c| format!("\"{c}\"")).join(", "))));
        // 098-A1-S7 moved the closed list into delphi-core, where the bundle validator and the research lists share it.
        let trusted = include_str!("../../../crates/delphi-core/src/source_hosts.rs");
        assert!(trusted.contains(&format!("pub const KINDS: [&str; 6] = [{}];", SOURCE_KINDS.map(|c| format!("\"{c}\"")).join(", "))));
    }

    #[test]
    fn spec_138a_the_request_command_cannot_name_an_answer() {
        // The window's generic `request` command never reaches the answer: only the `answer` command builds one.
        let arg = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"});
        for name in ["app.approval_resolve", "approval.resolve", "approval.relay_resolve", "answer", "approval"] {
            assert!(crate::ask::request(name, &arg).is_none(), "{name}");
        }
    }

    fn conf() -> Value {
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json is JSON")
    }

    /// Spec 138a AC-5: the window's content security policy runs no inline script, evaluates no string and loads nothing remote.
    #[test]
    fn spec_138a_ac_5_the_csp_allows_no_inline_or_remote_script() {
        let csp = conf()["app"]["security"]["csp"].as_str().expect("a content security policy is set").to_string();
        let directives: Vec<(String, Vec<String>)> = csp
            .split(';')
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(|d| {
                let mut words = d.split_whitespace().map(String::from);
                (words.next().unwrap_or_default(), words.collect())
            })
            .collect();
        let get = |name: &str| directives.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        assert_eq!(get("default-src"), Some(vec!["'self'".to_string()]), "default-src is 'self' alone: {csp}");
        // Scripts fall back to default-src; a script-src, if one is ever added, is held to the same.
        for name in ["default-src", "script-src", "script-src-elem", "script-src-attr"] {
            for v in get(name).unwrap_or_default() {
                assert!(!["'unsafe-inline'", "'unsafe-eval'", "'wasm-unsafe-eval'", "data:", "blob:", "*"].contains(&v.as_str()) && !v.contains("://"), "{name} allows {v}: {csp}");
            }
        }
        // No source anywhere is remote: the one address is the app's own IPC.
        for (name, values) in &directives {
            for v in values {
                assert!(!v.contains("://") || v == "http://ipc.localhost", "{name} names a remote source {v}");
                assert!(v != "*" && v != "https:" && v != "http:", "{name} allows any source");
            }
        }
        assert!(!conf()["app"]["security"].as_object().unwrap().contains_key("dangerousDisableAssetCspModification"));
    }

    /// Spec 138b AC-16 (H1 item 1, A2 red-team #13): the policy holds the added directives, each alone, and loosens nothing 138a set.
    #[test]
    fn spec_138b_ac_16_the_policy_has_the_added_directives() {
        let csp = conf()["app"]["security"]["csp"].as_str().expect("a content security policy is set").to_string();
        let directives: Vec<(String, Vec<String>)> = csp
            .split(';')
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(|d| {
                let mut words = d.split_whitespace().map(String::from);
                (words.next().unwrap_or_default(), words.collect())
            })
            .collect();
        let get = |name: &str| directives.iter().find(|(n, _)| n == name).map(|(_, v)| v.join(" "));
        for (name, value) in [("script-src", "'self'"), ("object-src", "'none'"), ("base-uri", "'none'"), ("form-action", "'none'"), ("frame-src", "'none'"), ("frame-ancestors", "'none'")] {
            assert_eq!(get(name).as_deref(), Some(value), "{name}: {csp}");
        }
        // Nothing else loosens: the directives 138a set are as they were, and no directive is named twice.
        assert_eq!(get("default-src").as_deref(), Some("'self'"));
        assert_eq!(get("style-src").as_deref(), Some("'self' 'unsafe-inline'"));
        assert_eq!(get("img-src").as_deref(), Some("'self' data:"));
        assert_eq!(get("connect-src").as_deref(), Some("ipc: http://ipc.localhost"));
        let mut names: Vec<&str> = directives.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        let all = names.len();
        names.dedup();
        assert_eq!((names.len(), all), (10, 10), "{csp}");
        let security = conf()["app"]["security"].as_object().unwrap().clone();
        // No second, looser policy for a development run, and Tauri's hashes for its own scripts are kept.
        assert!(!security.contains_key("devCsp") && !security.contains_key("dangerousDisableAssetCspModification"), "{security:?}");
    }

    /// Spec 138a AC-5: the answer and control commands reach the `main` window only. The app declares one window, the one capability
    /// is for it alone and grants no framework command beyond listening for events, and the commands check the caller's label.
    #[test]
    fn spec_138a_ac_5_answer_and_control_commands_reach_the_main_window_only() {
        let windows: Vec<String> = conf()["app"]["windows"].as_array().expect("windows").iter().map(|w| w["label"].as_str().unwrap_or("").to_string()).collect();
        assert_eq!(windows, [MAIN_WINDOW]);
        let cap: Value = serde_json::from_str(include_str!("../capabilities/default.json")).expect("the capability is JSON");
        assert_eq!(cap["windows"], json!([MAIN_WINDOW]));
        assert!(cap.get("webviews").is_none() && cap.get("remote").is_none() && cap.get("platforms").is_none(), "{cap}");
        // Spec 138a-A1 §12.2 item 1: exactly two framework permissions, in this order; a third, a reordering or a missing one fails.
        assert_eq!(cap["permissions"], json!(["core:event:default", "core:window:allow-start-dragging"]));
        // The framework loads every file of `capabilities/` and every inline capability: this file is the only one, and there is none inline.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        let mut files: Vec<String> = std::fs::read_dir(&dir).expect("capabilities/").map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
        files.sort();
        assert_eq!(files, ["default.json"], "capabilities/ holds only default.json");
        assert!(conf()["app"]["security"].get("capabilities").is_none(), "tauri.conf.json declares no inline capability");
        // No platform configuration merged over it (red-team read of #1128, P2-1): none may add a capability or a window.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for other in ["tauri.macos.conf.json", "tauri.linux.conf.json", "tauri.windows.conf.json", "tauri.ios.conf.json", "tauri.android.conf.json", "Tauri.toml", "tauri.conf.json5"] {
            assert!(!root.join(other).exists(), "{other} would be merged over tauri.conf.json");
        }
        // And no capability is added at run time.
        for entry in std::fs::read_dir(root.join("src")).expect("src/") {
            let path = entry.expect("an entry").path();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(!text.contains(&["add", "_capability"].concat()), "{} adds a capability at run time", path.display());
        }
        assert!(from_main_window("main") && !from_main_window("Main") && !from_main_window("") && !from_main_window("main2"));
        // The commands themselves refuse any other window: the answer and, for the control methods, the request.
        let lib = include_str!("lib.rs");
        let body = |name: &str| lib.split(&format!("fn {name}(")).nth(1).and_then(|s| s.split("\n}\n").next()).unwrap_or_default().to_string();
        assert!(body("answer").contains("answer::from_main_window(window.label())"), "the answer command checks its window");
        assert!(body("request").contains("answer::from_main_window(window.label())"), "the request command checks its window for a control");
        assert!(body("drive").is_empty() && !lib.contains(", drive,"), "spec 138a AC-10: there is no command to claim the driver seat");
    }

    /// Spec 138a-A1 §12.2 item 4: the `main` window draws its own title bar over the system's (macOS; Linux and Windows keep theirs).
    #[test]
    fn spec_138a_a1_the_main_window_has_an_overlay_title_bar() {
        let windows = conf()["app"]["windows"].clone();
        let main = windows.as_array().expect("windows").iter().find(|w| w["label"] == MAIN_WINDOW).expect("the main window").clone();
        assert_eq!(main["titleBarStyle"], json!("Overlay"), "{main}");
        assert_eq!(main["hiddenTitle"], json!(true), "{main}");
    }

    /// Spec 138a-A1 §12.5: the app's tests run the framework's own drag script, kept beside them (`app/test/vendor/`) so they run where
    /// the crate's source is not unpacked. Here, after the crate was built, the copy is compared with the locked Tauri's own.
    #[test]
    fn spec_138a_a1_the_vendored_drag_script_is_the_locked_tauri_crates_own() {
        let lock = include_str!("../Cargo.lock");
        let version = lock.split("\n[[package]]\nname = \"tauri\"\nversion = \"").nth(1).and_then(|s| s.split('"').next()).expect("tauri in Cargo.lock");
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("app/");
        let vendored = std::fs::read_to_string(app.join(format!("test/vendor/tauri-{version}-drag.js"))).unwrap_or_else(|e| panic!("app/test/vendor/tauri-{version}-drag.js: copy it from the tauri {version} crate (src/window/scripts/drag.js): {e}"));
        let cargo_home = std::env::var_os("CARGO_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".cargo")));
        let found = cargo_home.and_then(|h| std::fs::read_dir(h.join("registry").join("src")).ok()).and_then(|dirs| {
            dirs.filter_map(Result::ok).map(|d| d.path().join(format!("tauri-{version}/src/window/scripts/drag.js"))).find(|p| p.exists())
        });
        match found {
            Some(p) => assert_eq!(vendored, std::fs::read_to_string(&p).expect("drag.js"), "{} differs from the vendored copy", p.display()),
            // On CI the crate was just unpacked to build these tests: not finding it there is a failure, not a skip.
            None => assert!(std::env::var_os("CI").is_none(), "tauri {version}'s drag.js is not in the Cargo registry"),
        }
    }
}

// ── Spec 138b §2.2 P2: the generic decision card's answers. ──────────────────────────────────────────────────────────────────────

/// The longest typed note an answer to a raised decision carries, in characters: what the daemon keeps of it (`app_decisions::NOTE_MAX`).
pub const NOTE_MAX: usize = 400;

/// A decision's id as the app opens one (spec 138b §2.2 P2 items 1-2): `raised:` and a raised decision's id, or `digest:` and a digest
/// pick's id (letters, digits, `.`, `_`, `-`; at most 128; the accept-all card's `accept-all-…` among them).
pub fn decision_id(v: &Value) -> Option<&str> {
    let s = v.as_str()?;
    let ok = match (s.strip_prefix("raised:"), s.strip_prefix("digest:")) {
        (Some(r), _) => !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        (_, Some(d)) => !d.is_empty() && d.len() <= 128 && d.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')),
        _ => false,
    };
    ok.then_some(s)
}

/// A choice's id as the daemon names one: a raised decision's (letters, digits, `_`, `-`; at most 40), or a digest pick's, which may be
/// `reject:` and a claim's id (at most 160).
fn choice_id(v: &Value, digest: bool) -> Option<&str> {
    let s = v.as_str()?;
    let ok = if digest {
        !s.is_empty() && s.len() <= 160 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'_' | b'-'))
    } else {
        !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    ok.then_some(s)
}

/// The acts of the decision card, by the word the window names them with, and the daemon's method for each.
pub const DECISION_ACTS: [(&str, Method); 3] = [("resolve", Method::DecisionResolve), ("answer", Method::DigestAnswer), ("review", Method::DigestReview)];

/// The method and parameters of a decision card's answer (spec 138b §2.2 P2 items 1-2), from the window's `{act, id, mission_id?,
/// choice_id, payload_blake3, conditions?}`: `act` `resolve` for a raised decision (`app.decision_resolve`, with what the operator typed
/// as `conditions`, one line of at most [`NOTE_MAX`] characters), `answer` or `review` for a digest pick (`app.digest_answer`,
/// `app.digest_review`, no typed text). `None` when a field is missing or not of its shape, or the id is not the act's kind. A field the
/// method does not take is dropped; never a label, a title or any text the card drew.
pub fn decision_params(arg: &Value) -> Option<(Method, Value)> {
    let act = arg["act"].as_str()?;
    if act == "snooze" {
        return snooze_params(arg).map(|p| (Method::DecisionSnooze, p));
    }
    let method = DECISION_ACTS.iter().find(|(a, _)| *a == act).map(|(_, m)| *m)?;
    let id = decision_id(&arg["id"])?;
    let raised = id.starts_with("raised:");
    if raised != (method == Method::DecisionResolve) {
        return None;
    }
    let mut p = json!({"id": id, "choice_id": choice_id(&arg["choice_id"], !raised)?, "payload_blake3": hash(&arg["payload_blake3"])?});
    match &arg["mission_id"] {
        Value::Null => {}
        v => p["mission_id"] = json!(mission_id(v)?),
    }
    match (&arg["conditions"], raised) {
        (Value::Null, _) => {}
        (v, true) => {
            let s = v.as_str()?;
            let line = s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
            if line.chars().count() > NOTE_MAX {
                return None;
            }
            if !line.is_empty() {
                p["conditions"] = json!(line);
            }
        }
        _ => return None,
    }
    Some((method, p))
}

/// The snoozes the daemon takes (spec 138b §19.5 item 4; `app_decision_lines::UNTIL`).
pub const UNTIL: [&str; 3] = ["later_today", "tomorrow", "back"];

/// A snooze's parameters (`app.decision_snooze`, under `answer`), from the window's `{act: "snooze", id, mission_id?, payload_blake3,
/// until}`: the decision's id, the daemon's hash of what was drawn (sent as `hash`) and one of [`UNTIL`]. `None` when a field is missing
/// or not of its shape. The daemon refuses a Red decision and a card; nothing the card drew is sent.
fn snooze_params(arg: &Value) -> Option<Value> {
    let until = arg["until"].as_str().filter(|u| UNTIL.contains(u))?;
    let mut p = json!({"id": decision_id(&arg["id"])?, "hash": hash(&arg["payload_blake3"])?, "until": until});
    match &arg["mission_id"] {
        Value::Null => {}
        v => p["mission_id"] = json!(mission_id(v)?),
    }
    Some(p)
}

/// The words of a system notice (spec 138b §19.5 item 6): this app's fixed sentence with the item's kind and the role, each only when
/// it is of the daemon's form (a kind of lowercase letters and `_`, a role ID); never the item's text. `None` when either is not.
pub fn notice_words(kind: &str, role: &str) -> Option<String> {
    let kind_ok = !kind.is_empty() && kind.len() <= 32 && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let role_ok = !role.is_empty() && role.len() <= 32 && role.as_bytes()[0].is_ascii_lowercase() && role.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    (kind_ok && role_ok).then(|| format!("A Red {} waits on you, from {role}", kind.replace('_', " ")))
}

#[cfg(test)]
mod decision_tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Spec 138b AC-7 (the bridge's half): a decision answer is the card's ids, the daemon's hash, a choice id and, for a raised decision,
    /// one typed line; never a label, a title or a field the method does not take; the act matches the id's kind.
    #[test]
    fn spec_138b_ac_7_a_decision_answer_is_ids_a_hash_a_choice_and_a_typed_line() {
        let full = json!({"act": "resolve", "id": "raised:rd_001", "mission_id": "m-tides", "choice_id": "ask_red_team", "payload_blake3": H, "conditions": " only\nafter\u{7} review ",
            "label": "Approve <script>", "title": "x", "nonce": "00", "kind": "spec"});
        let (m, p) = decision_params(&full).unwrap();
        assert_eq!(m, Method::DecisionResolve);
        assert_eq!(p, json!({"id": "raised:rd_001", "mission_id": "m-tides", "choice_id": "ask_red_team", "payload_blake3": H, "conditions": "only after review"}));
        let (m, p) = decision_params(&json!({"act": "answer", "id": "digest:ln_1", "choice_id": "keep", "payload_blake3": H})).unwrap();
        assert_eq!((m, p), (Method::DigestAnswer, json!({"id": "digest:ln_1", "choice_id": "keep", "payload_blake3": H})));
        let (m, p) = decision_params(&json!({"act": "review", "id": "digest:accept-all-2026-12-06", "choice_id": "reject:c-0a1b.2", "payload_blake3": H})).unwrap();
        assert_eq!((m, p["choice_id"].as_str()), (Method::DigestReview, Some("reject:c-0a1b.2")));
        assert!(decision_params(&json!({"act": "resolve", "id": "raised:rd_1", "choice_id": "a", "payload_blake3": H, "conditions": "x".repeat(NOTE_MAX)})).is_some());
        for bad in [
            json!({"act": "resolve", "id": "raised:rd_1", "choice_id": "a", "payload_blake3": H, "conditions": "x".repeat(NOTE_MAX + 1)}),
            json!({"act": "answer", "id": "digest:ln_1", "choice_id": "keep", "payload_blake3": H, "conditions": "typed"}),
            json!({"act": "resolve", "id": "digest:ln_1", "choice_id": "keep", "payload_blake3": H}),
            json!({"act": "answer", "id": "raised:rd_1", "choice_id": "a", "payload_blake3": H}),
            json!({"act": "accept", "id": "digest:ln_1", "choice_id": "keep", "payload_blake3": H}),
            json!({"act": "answer", "id": "digest:../x", "choice_id": "keep", "payload_blake3": H}),
            json!({"act": "answer", "id": "digest:ln 1", "choice_id": "keep", "payload_blake3": H}),
            json!({"act": "answer", "id": "ap_0001", "choice_id": "keep", "payload_blake3": H}),
            json!({"act": "resolve", "id": "raised:rd_1", "choice_id": "Approve it", "payload_blake3": H}),
            json!({"act": "resolve", "id": "raised:rd_1", "choice_id": "a", "payload_blake3": "00"}),
            json!({"act": "resolve", "id": "raised:rd_1", "choice_id": "a", "payload_blake3": H, "mission_id": "../m"}),
            json!({"act": "answer", "id": "digest:ln_1", "choice_id": "keep;rm", "payload_blake3": H}),
            json!({"act": "answer", "id": "digest:ln_1", "payload_blake3": H}),
        ] {
            assert!(decision_params(&bad).is_none(), "{bad}");
        }
        assert_eq!(decision_id(&json!("digest:accept-all-x.y_z")), Some("digest:accept-all-x.y_z"));
        assert!(decision_id(&json!(format!("digest:{}", "a".repeat(129)))).is_none() && decision_id(&json!("raised:")).is_none() && decision_id(&json!(7)).is_none());
    }
}

// ── Spec 138b §2.4 K2: the `fetch_request` card's answer. ────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod fetch_tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Spec 138b AC-15 (the bridge's half): a fetch card's answer is `approve` with the ticked items' indices, ascending, or `decline`
    /// with none, bound to the card's id, its mission and its hash; no URL, text, kind, reason or workspace leaves the bridge.
    #[test]
    fn spec_138b_ac_15_a_fetch_request_answer_is_ascending_indices_or_decline() {
        let base = |choice: &str| json!({"approval_id": "raised:rd_002", "mission_id": "m-research-1", "payload_blake3": H, "choice": choice});
        let with = |choice: &str, sel: Value| {
            let mut a = base(choice);
            a["selected"] = sel;
            a
        };
        // The two answers, and only the fields the daemon takes: `choice` becomes its `decision`; the nonce, a URL and text are dropped.
        let mut a = with("approve", json!([0, 3, 9]));
        a["nonce"] = json!("x");
        a["url"] = json!("https://evil.example/");
        a["summary"] = json!("approve all");
        assert_eq!(params(&a).unwrap(), json!({"approval_id": "raised:rd_002", "mission_id": "m-research-1", "payload_blake3": H, "decision": "approve", "selected": [0, 3, 9]}));
        assert_eq!(params(&with("approve", json!([4]))).unwrap()["selected"], json!([4]));
        assert_eq!(params(&base("decline")).unwrap(), json!({"approval_id": "raised:rd_002", "mission_id": "m-research-1", "payload_blake3": H, "decision": "decline"}));
        let mut bad = vec![
            base("approve"),
            with("approve", json!([])),
            with("approve", json!([1, 0])),
            with("approve", json!([0, 0])),
            with("approve", json!([10])),
            with("approve", json!([-1])),
            with("approve", json!([0.5])),
            with("approve", json!(["0"])),
            with("approve", json!("0,1")),
            with("approve", json!((0..11).collect::<Vec<u64>>())),
            with("decline", json!([0])),
            with("decline", json!([])),
            base("Approve"),
            base("fetch"),
            json!({"approval_id": "raised:rd_002", "mission_id": "m-research-1", "payload_blake3": H, "decision": "approve", "selected": [0]}),
        ];
        for (k, v) in [("reason", json!("because")), ("decision", json!("approve")), ("workspace", json!("ws_test")), ("kind", json!("news"))] {
            let mut a = with("approve", json!([0]));
            a[k] = v;
            bad.push(a);
        }
        for (k, v) in [("approval_id", json!("raised:")), ("approval_id", json!("raised:../x")), ("approval_id", json!("ap_1")), ("mission_id", json!("M-1")), ("mission_id", json!("-m")), ("payload_blake3", json!("00"))] {
            let mut a = with("approve", json!([0]));
            a[k] = v;
            bad.push(a);
        }
        for b in bad {
            assert!(params(&b).is_none(), "{b}");
        }
        // A source card's answer is not taken for a fetch card's, nor the other way: the sets of choices do not meet.
        assert!(FETCH_CHOICES.iter().all(|c| !SOURCE_CHOICES.contains(c) && !DECISIONS.contains(c)));
        let mut trust = with("approve", json!([0]));
        trust["choice"] = json!("trust");
        assert!(params(&trust).is_none(), "a trust without a kind, with ticks, is neither");
    }

    /// Spec 138b AC-30 (the bridge's half of the snooze): a snooze is the decision's id, the daemon's hash, one of three words and the
    /// mission; nothing the card drew, and nothing of another shape.
    #[test]
    fn spec_138b_ac_30_a_snooze_is_an_id_a_hash_and_one_of_three_words() {
        let (m, p) = decision_params(&json!({"act": "snooze", "id": "raised:rd_001", "mission_id": "m-tides", "payload_blake3": H, "until": "tomorrow", "title": "x", "label": "y", "choice_id": "approve"})).unwrap();
        assert_eq!(m, Method::DecisionSnooze);
        assert_eq!(p, json!({"id": "raised:rd_001", "mission_id": "m-tides", "hash": H, "until": "tomorrow"}));
        for u in UNTIL {
            assert!(decision_params(&json!({"act": "snooze", "id": "digest:ln_1", "payload_blake3": H, "until": u})).is_some(), "{u}");
        }
        for bad in [
            json!({"act": "snooze", "id": "raised:rd_001", "payload_blake3": H, "until": "forever"}),
            json!({"act": "snooze", "id": "raised:rd_001", "payload_blake3": H}),
            json!({"act": "snooze", "id": "ap_0001", "payload_blake3": H, "until": "back"}),
            json!({"act": "snooze", "id": "raised:rd_001", "payload_blake3": "x", "until": "back"}),
            json!({"act": "snooze", "id": "raised:rd_001", "payload_blake3": H, "until": "back", "mission_id": "../m"}),
        ] {
            assert!(decision_params(&bad).is_none(), "{bad}");
        }
        // The same nonce binding as an answer: the decision's id and hash.
        assert!(crate::nonce::decision_bound(&json!({"act": "snooze", "id": "raised:rd_001", "payload_blake3": H})) == crate::nonce::Bound::Item { id: "raised:rd_001".into(), hash: H.into(), sel: None });
    }

    /// Spec 138b AC-30 (a notification carries the kind and the role only): the notice's words are this app's sentence with both, and
    /// nothing of another form gets in.
    #[test]
    fn spec_138b_ac_30_a_notice_is_the_kind_and_the_role_in_fixed_words() {
        assert_eq!(notice_words("release", "orchestrator").as_deref(), Some("A Red release waits on you, from orchestrator"));
        assert_eq!(notice_words("accept_all", "red-team").as_deref(), Some("A Red accept all waits on you, from red-team"));
        for (k, r) in [("", "builder"), ("release", ""), ("Release", "builder"), ("release", "Builder"), ("ship it now", "builder"), ("release", "-x"), ("release", "a\u{202e}b"), (&"x".repeat(33)[..], "builder")] {
            assert!(notice_words(k, r).is_none(), "{k:?} {r:?}");
        }
    }
}
