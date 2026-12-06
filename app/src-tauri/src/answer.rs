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

/// What the operator typed as the reason, as one line: line ends and control characters become spaces, runs of space one space.
/// `None` when it is not text or is longer than [`REASON_MAX`].
fn reason(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let line = s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    (line.chars().count() <= REASON_MAX).then_some(line)
}

/// The parameters of `app.approval_resolve` for what the window handed over, or `None` when a field is missing or not of its
/// shape, or a reason comes with anything but a denial. A field the method does not take is dropped.
pub fn params(arg: &Value) -> Option<Value> {
    let decision = arg["decision"].as_str().filter(|d| DECISIONS.contains(d))?;
    let mut p = json!({
        "approval_id": approval_id(&arg["approval_id"])?,
        "workspace": workspace(&arg["workspace"])?,
        "payload_blake3": hash(&arg["payload_blake3"])?,
        "decision": decision,
    });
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
        assert_eq!(params(&full).unwrap(), json!({"approval_id": "ap_1a2b3c4d_0007", "workspace": "ws_0123456789abcdef", "payload_blake3": H, "decision": "allow_similar"}));
        for d in DECISIONS {
            assert_eq!(params(&json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": d})).unwrap()["decision"], d);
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
        assert_eq!(cap["permissions"], json!(["core:event:default"]));
        assert!(from_main_window("main") && !from_main_window("Main") && !from_main_window("") && !from_main_window("main2"));
        // The commands themselves refuse any other window: the answer and, for the control methods, the request.
        let lib = include_str!("lib.rs");
        let body = |name: &str| lib.split(&format!("fn {name}(")).nth(1).and_then(|s| s.split("\n}\n").next()).unwrap_or_default().to_string();
        assert!(body("answer").contains("answer::from_main_window(window.label())"), "the answer command checks its window");
        assert!(body("request").contains("answer::from_main_window(window.label())"), "the request command checks its window for a control");
        assert!(body("drive").contains("answer::from_main_window(window.label())"), "the claim of the driver seat checks its window");
    }
}
