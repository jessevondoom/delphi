//! Ratification in the app, the bridge's half (`specs/138b` §19.9 to §19.11, erratum §19.16; slice R2).
//!
//! The window edits a setting in place: it names the kind, the target and the value the operator typed, and the bridge builds
//! `app.ratify_preview`'s parameters from those three alone ([`preview_params`]). The daemon computes the change and writes nothing; its
//! reply (the whole diff, "What changes if you apply this", Red, `preview_id`, `hash`, `expires_in`) goes to the window, and the bridge
//! keeps the preview's id, hash and deadline in memory ([`Previews`]) when the daemon offers Apply. That record is what vouches for the
//! preview when the window asks for its nonce (`nonce::ListOf::Ratify`): the daemon has no read of a preview, and the bridge saw the
//! reply itself.
//!
//! Apply is `app.ratify_apply {preview_id, hash}` with the drawn preview's nonce (H2): the nonce is taken out and spent first, on
//! `ratify:<preview_id>` and the hash, so a malformed apply uses it up too ([`apply`]); the 500 ms guard is the nonce's own. Nothing the
//! window drew (the diff, the lines, the target's words) goes back.
//!
//! Held back (§19.9 item 4): a setting whose name holds a secret is never previewed from here, so a value typed for it never reaches
//! the daemon or this bridge's traffic ([`secret_key`], the daemon's own rule); a credential goes only as a reference, and no value goes with
//! a table in it, where either could hide (spec 151 §17.2 item 4, [`refused`]); `specs/` files are refused before anything is sent; a
//! `rewind` is slice R3's. Pairing and grants have no method here.
//!
//! What this is (§19.10 item 2): the grant, the preview, the hash, the nonce and the guard are confirmations against a mistaken click,
//! not boundaries against a process with the operator's reach.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::client::Error;
use crate::nonce::{Bound, Nonces};

/// The daemon's refusal reasons for the two methods (`error.data.reason`, `crates/delphi-engine/src/app_ratify.rs` and the server's
/// `ratify_not_local`). Any other reason is not passed on as one.
pub const REASONS: [&str; 11] = [
    "ratify_not_local",
    "ratify_refused",
    "ratify_unsupported",
    "ratify_pending",
    "ratify_unknown",
    "ratify_expired",
    "ratify_hash",
    "ratify_secret",
    "ratify_invalid",
    "ratify_stale",
    "ratify_denied",
];

/// The longest a preview lives (§19.9 item 1: ten minutes), whatever the daemon's reply says.
pub const PREVIEW_MAX: Duration = Duration::from_secs(600);
/// At most this many previews are kept at once (the daemon's own ceiling); the oldest goes first.
const MAX_KEPT: usize = 64;

/// A setting's name that holds a secret, whatever its value (the daemon's `secret_key`): `api_key`, `token`, `secret`, `password`, or a
/// name ending in `_key`, `_token`, `_secret` or `_password`.
pub fn secret_key(seg: &str) -> bool {
    let s = seg.to_ascii_lowercase();
    ["api_key", "token", "secret", "password"].contains(&s.as_str()) || ["_key", "_token", "_secret", "_password"].iter().any(|e| s.ends_with(e))
}

/// A setting's name that holds a credential (spec 151 §17.2 item 4): `credential`, or a name ending in `_credential`.
fn credential_key(seg: &str) -> bool {
    let s = seg.to_ascii_lowercase();
    s == "credential" || s.ends_with("_credential")
}

/// Whether `proposed` is one string in quotes, the whole of it a reference: `keychain:` and a name of letters, digits, `.`, `_` and `-`, or
/// `env:` and capitals, digits and `_`. Every other kind of reference is set at a terminal.
fn credential_value(proposed: &str) -> bool {
    let v = proposed.trim();
    let inner = ['"', '\''].iter().find_map(|q| v.strip_prefix(*q)?.strip_suffix(*q));
    let whole = |s: &str, ok: fn(u8) -> bool| !s.is_empty() && s.bytes().all(ok);
    inner.is_some_and(|r| match r.split_once(':') {
        Some(("keychain", name)) => whole(name, |b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')),
        Some(("env", name)) => whole(name, |b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'),
        _ => false,
    })
}

/// Lists inside lists deeper than this are no setting's value.
const DEEPEST: usize = 16;

/// Why a value is not sent, whatever its setting is.
#[derive(Debug, PartialEq, Eq)]
enum Unsent {
    /// It holds a table.
    Table,
    /// It is not one TOML value.
    Unreadable,
}

/// Is `text` one TOML value with no table in it, at any depth? A table is refused whole, whatever its names are and however they are
/// written (quoted, escaped, dotted, in capitals): the daemon takes none here (`holds_table` in `app_ratify.rs`), and one could hold a
/// credential or a secret. A string's end is found as TOML finds it, so no brace is mistaken for text; its escapes are the daemon's to check.
fn plain_value(text: &str) -> Result<(), Unsent> {
    let mut at = Reader { b: text.trim().as_bytes(), i: 0 };
    at.value(0)?;
    if at.i == at.b.len() {
        Ok(())
    } else {
        Err(Unsent::Unreadable)
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn value(&mut self, depth: usize) -> Result<(), Unsent> {
        match self.b.get(self.i) {
            Some(b'{') => Err(Unsent::Table),
            Some(_) if depth > DEEPEST => Err(Unsent::Unreadable),
            Some(q @ (b'"' | b'\'')) => self.string(*q),
            Some(b'[') => self.list(depth),
            _ => {
                let word = &self.b[self.i..];
                let n = word.iter().take_while(|b| b.is_ascii_alphanumeric() || b"+_.:-".contains(b)).count();
                self.i += n;
                if bare(&word[..n]) { Ok(()) } else { Err(Unsent::Unreadable) }
            }
        }
    }

    fn list(&mut self, depth: usize) -> Result<(), Unsent> {
        self.i += 1;
        loop {
            self.space();
            if self.b.get(self.i) == Some(&b']') {
                self.i += 1;
                return Ok(());
            }
            self.value(depth + 1)?;
            self.space();
            match self.b.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b']') => {}
                _ => return Err(Unsent::Unreadable),
            }
        }
    }

    fn string(&mut self, q: u8) -> Result<(), Unsent> {
        let long = self.b[self.i..].starts_with(&[q; 3]);
        let end = if long { 3 } else { 1 };
        self.i += end;
        while let Some(&c) = self.b.get(self.i) {
            if q == b'"' && c == b'\\' {
                self.i += 2;
            } else if !long && c == b'\n' {
                break;
            } else if self.b[self.i..].starts_with(&[q; 3][..end]) {
                self.i += end;
                // A long string may end in one or two quotes of its own.
                self.i += self.b[self.i..].iter().take(if long { 2 } else { 0 }).take_while(|b| **b == q).count();
                return Ok(());
            } else {
                self.i += 1;
            }
        }
        Err(Unsent::Unreadable)
    }

    /// Past spaces, line breaks and comments, which a list may hold.
    fn space(&mut self) {
        while let Some(c) = self.b.get(self.i) {
            match c {
                b' ' | b'\t' | b'\r' | b'\n' => self.i += 1,
                b'#' => self.i += self.b[self.i..].iter().take_while(|b| **b != b'\n').count(),
                _ => return,
            }
        }
    }
}

/// A bare word TOML reads: `true`, `false`, a number, or a date.
fn bare(word: &[u8]) -> bool {
    let Ok(w) = std::str::from_utf8(word) else { return false };
    let unsigned = w.strip_prefix(['+', '-']).unwrap_or(w);
    if matches!(w, "true" | "false") || matches!(unsigned, "inf" | "nan") {
        return true;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = w.strip_prefix(prefix) {
            return !digits.is_empty() && digits.chars().all(|c| c == '_' || c.is_digit(radix));
        }
    }
    let b = w.as_bytes();
    let digits = |n: usize, then: u8| b.len() > n && b[..n].iter().all(u8::is_ascii_digit) && b[n] == then;
    if digits(4, b'-') || digits(2, b':') {
        return b.iter().all(|c| c.is_ascii_digit() || b"TZtz:.+-".contains(c));
    }
    // Rust reads `1.` as a number and TOML does not.
    let whole = unsigned.split(['e', 'E']).next().is_some_and(|w| !w.ends_with('.'));
    whole && unsigned.starts_with(|c: char| c.is_ascii_digit()) && unsigned.bytes().all(|c| c.is_ascii_digit() || b"_.eE+-".contains(&c)) && unsigned.replace('_', "").parse::<f64>().is_ok()
}

/// config.toml's ratified blocks and single keys, the only settings the daemon previews: `ACCESS_KEYS` and `PINNED_KEYS` of
/// `crates/delphi-core/src/lock.rs`, compared with that file by a test. The window holds them too (`src/ratify.ts`).
const RATIFIED_BLOCKS: [&str; 14] = ["endpoints", "access", "auth", "harness", "connectors", "exec", "relay", "hooks", "update", "search", "library", "grades", "daemon", "bridge"];
const RATIFIED_KEYS: [(&str, &str); 3] = [("seats", "spread"), ("routing", "max_cost_class"), ("forge", "ask_family_tools")];

/// Whether the name is one of a ratified setting (spec 151 §17.2 item 4): the daemon records the name in its event log, so a key pasted
/// as one must not be sent. A connector's name is of the config reader's form. A key pasted as a later part of a name still passes.
fn ratified_name(segs: &[&str]) -> bool {
    match segs {
        [a, b] if RATIFIED_KEYS.contains(&(*a, *b)) => true,
        ["connectors", name, _, ..] => name.len() <= 32 && !name.starts_with('-') && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        ["connectors", ..] => false,
        [a, _, ..] => RATIFIED_BLOCKS.contains(a),
        _ => false,
    }
}

/// Why a setting's name or value is not sent, by the reason the window reads first; `None` when it may be. No refusal repeats the value: it may be
/// a pasted key. The window holds the same rule (`valueRefused` in `src/ratify.ts`), so this one is met only when it is passed by.
fn refused(segs: &[&str], proposed: &str) -> Option<&'static str> {
    if segs.iter().any(|s| secret_key(s)) {
        return Some("ratify_secret: a secret is set at a terminal, never through the app; nothing was sent");
    }
    if !ratified_name(segs) {
        return Some("ratify_name: that is not the name of a setting this app can change; nothing was sent");
    }
    if segs.iter().any(|s| credential_key(s)) {
        return (!credential_value(proposed)).then_some("ratify_credential: a credential is `keychain:` and a name, or `env:` and a variable's name, never the key itself; nothing was sent");
    }
    match plain_value(proposed) {
        Ok(()) => None,
        Err(Unsent::Table) => Some("ratify_table: a setting is one plain value; a table is edited at a terminal; nothing was sent"),
        Err(Unsent::Unreadable) => Some("ratify_unreadable: the value is not one TOML value; nothing was sent"),
    }
}

/// A setting target as the daemon takes one: dotted keys of letters, digits, `_` and `-`, at most eight, at most 128 bytes.
fn setting_target(t: &str) -> Option<Vec<&str>> {
    let segs: Vec<&str> = t.split('.').collect();
    let ok = t.len() <= 128 && segs.len() <= 8 && segs.iter().all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
    ok.then_some(segs)
}

/// A file target: a relative path of letters, digits, `.`, `_` and `-` (`op:` for the operator scope), at most 200 bytes, never `specs/`.
fn file_target(t: &str) -> Result<&str, String> {
    let logical = t.strip_prefix("op:").unwrap_or(t);
    let seg = |s: &str| !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if t.len() > 200 || !logical.split('/').all(seg) {
        return Err("a file is a relative path of letters, digits, `.`, `_` and `-`".into());
    }
    if logical.to_ascii_lowercase().starts_with("specs/") {
        return Err("ratify_refused: specs/ files are not edited in the app; they follow the spec flow".into());
    }
    Ok(t)
}

/// `app.ratify_preview`'s parameters from the window's `{kind, target, proposed}`, each a string and nothing else. Refused here, before a
/// byte is sent: a setting whose name holds a secret ([`secret_key`]: it is set at a terminal), a credential that is not a reference, a
/// table, a value that cannot be read, a name outside the ratified blocks ([`refused`]), a `specs/` file, a `rewind` (slice R3),
/// any other kind, a field of another shape, and a value over a megabyte.
pub fn preview_params(arg: &Value) -> Result<Value, String> {
    let o = arg.as_object().ok_or("a preview names a kind, a target and the proposed value")?;
    if o.keys().any(|k| !["kind", "target", "proposed"].contains(&k.as_str())) || o.len() != 3 || o.values().any(|v| !v.is_string()) {
        return Err("a preview is `kind`, `target` and `proposed`, each a string, and nothing else".into());
    }
    let (kind, target, proposed) = (arg["kind"].as_str().unwrap_or(""), arg["target"].as_str().unwrap_or(""), arg["proposed"].as_str().unwrap_or(""));
    if proposed.len() > 1_000_000 {
        return Err("the proposed value is at most a megabyte".into());
    }
    match kind {
        "setting" => {
            let segs = setting_target(target).ok_or("a setting is a dotted key of config.toml")?;
            if let Some(why) = refused(&segs, proposed) {
                return Err(why.into());
            }
        }
        "file" => {
            file_target(target)?;
        }
        "rewind" => return Err("ratify_unsupported: a rewind is previewed from History (slice R3); nothing was sent".into()),
        _ => return Err("a preview's kind is `setting` or `file`".into()),
    }
    Ok(json!({"kind": kind, "target": target, "proposed": proposed}))
}

/// A preview's id as the daemon makes one: `rp_` and 24 hex digits.
pub fn preview_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 27 && s.starts_with("rp_") && s[3..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

struct Kept {
    hash: String,
    until: Instant,
}

/// The previews the daemon offered Apply for, as this bridge relayed them: id, hash and deadline, in this process's memory only.
#[derive(Default)]
pub struct Previews {
    kept: Mutex<HashMap<String, Kept>>,
}

impl Previews {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Kept>> {
        self.kept.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Keep a preview the daemon answered with: only one that offers Apply (`apply: true`), with an id and a hash of their forms. Its
    /// deadline is the daemon's `expires_in`, at most [`PREVIEW_MAX`], counted from now.
    pub fn record(&self, reply: &Value, now: Instant) {
        let (Some(id), Some(h)) = (preview_id(&reply["preview_id"]), hash(&reply["hash"])) else { return };
        if reply["apply"] != Value::Bool(true) {
            return;
        }
        let secs = reply["expires_in"].as_u64().unwrap_or(0).min(PREVIEW_MAX.as_secs());
        let mut kept = self.lock();
        kept.retain(|_, k| k.until > now);
        while kept.len() >= MAX_KEPT {
            let Some(oldest) = kept.iter().min_by_key(|(_, k)| k.until).map(|(k, _)| k.clone()) else { break };
            kept.remove(&oldest);
        }
        if secs > 0 {
            kept.insert(id.to_string(), Kept { hash: h.to_string(), until: now + Duration::from_secs(secs) });
        }
    }

    /// What a nonce request for `ratify:<id>` is checked against (`nonce::ListOf::Ratify`): `{preview_id, hash, remaining_ms}`, or an
    /// error when this bridge holds no live preview of that id.
    pub fn read(&self, item_id: &str, now: Instant) -> Result<Value, String> {
        let id = item_id.strip_prefix("ratify:").unwrap_or("");
        let kept = self.lock();
        match kept.get(id).filter(|k| k.until > now) {
            Some(k) => Ok(json!({"preview_id": id, "hash": k.hash, "remaining_ms": k.until.saturating_duration_since(now).as_millis() as u64})),
            None => Err("the preview is gone: it was applied, expired, or never offered Apply; preview again".into()),
        }
    }

    /// The preview is used: an apply was sent for it, whatever the answer (the daemon uses it once too).
    fn forget(&self, id: &str) {
        self.lock().remove(id);
    }
}

/// The item an apply's arguments name, as they came (not yet checked for shape): `ratify:<preview_id>` and the hash, what its nonce is
/// spent against before the parameters are built.
pub fn apply_bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    Bound::Item { id: format!("ratify:{}", s("preview_id")), hash: s("hash"), sel: None }
}

/// `app.ratify_apply`'s parameters from the window's `{preview_id, hash}` (the nonce already taken out), each of its form and nothing else.
pub fn apply_params(arg: &Value) -> Option<Value> {
    let o = arg.as_object()?;
    if o.keys().any(|k| k != "preview_id" && k != "hash") {
        return None;
    }
    Some(json!({"preview_id": preview_id(&arg["preview_id"])?, "hash": hash(&arg["hash"])?}))
}

/// The `ratify_apply` command's body, after the window check: take the nonce out and spend it on the preview the arguments name, forget
/// the preview, then build the parameters and `send` them. A missing, early, reused or wrong-preview nonce, or a malformed apply, never
/// reaches `send`.
pub fn apply(nonces: &Nonces, previews: &Previews, mut arg: Value, now: Instant, send: impl FnOnce(Value) -> Result<Value, String>) -> Result<Value, String> {
    let presented = crate::nonce::strip(&mut arg);
    nonces.take(presented.as_deref(), &apply_bound(&arg), now).map_err(|r| r.words().to_string())?;
    let params = apply_params(&arg).ok_or("that is not an apply this app sends, or one of its fields is not of the shape it takes")?;
    previews.forget(params["preview_id"].as_str().unwrap_or(""));
    send(params)
}

/// A refusal of either method, in words the window reads by its first word: `<reason>: <the daemon's sentence>` when the daemon's
/// `error.data.reason` is one of [`REASONS`] (the sentence without the reason it already starts with), else the error as it is.
pub fn said(e: &Error) -> String {
    match e {
        Error::Rpc { message, data, .. } => match data["reason"].as_str().filter(|r| REASONS.contains(r)) {
            Some(r) => {
                let rest = message.strip_prefix(r).map(|m| m.trim_start_matches(':').trim_start()).unwrap_or(message);
                format!("{r}: {}", rest.chars().take(300).collect::<String>())
            }
            None => e.to_string(),
        },
        _ => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Method;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const ID: &str = "rp_0123456789abcdef01234567";

    fn offered() -> Value {
        json!({"preview_id": ID, "hash": H, "kind": "setting", "target": "routing.max_cost_class", "red": true, "apply": true, "diff": "- a\n+ b\n", "what_changes": ["Widens what agents can reach."], "expires_in": 600})
    }

    /// Spec 138b AC-28 (the bridge's half): a setting whose name holds a secret is refused before a byte is sent, so a value typed for
    /// it never reaches the daemon; a `specs/` file is refused; a rewind (R3) and any other kind or extra field are refused.
    #[test]
    fn spec_138b_ac_28_secrets_and_specs_never_leave_the_bridge() {
        for t in ["endpoints.openai.api_key", "relay.token", "harness.claude.secret", "connectors.x.client_password", "auth.github_token", "bridge.signing_key"] {
            let e = preview_params(&json!({"kind": "setting", "target": t, "proposed": "\"sk-live-123\""})).unwrap_err();
            assert!(e.starts_with("ratify_secret:") && !e.contains("sk-live"), "{t}: {e}");
        }
        for t in ["specs/138b-x.md", "SPECS/001.md", "op:specs/x.md"] {
            assert!(preview_params(&json!({"kind": "file", "target": t, "proposed": "x"})).unwrap_err().starts_with("ratify_refused:"), "{t}");
        }
        assert!(preview_params(&json!({"kind": "rewind", "target": "m-1", "proposed": "ev_1"})).unwrap_err().starts_with("ratify_unsupported:"));
        for bad in [
            json!({"kind": "setting", "target": "routing.max_cost_class"}),
            json!({"kind": "setting", "target": "routing.max_cost_class", "proposed": "1", "by": "app:x"}),
            json!({"kind": "setting", "target": "routing.max_cost_class", "proposed": 1}),
            json!({"kind": "setting", "target": "../config", "proposed": "1"}),
            json!({"kind": "file", "target": "../GOVERNANCE.md", "proposed": "x"}),
            json!({"kind": "grant", "target": "ratify", "proposed": "app-0a1b2c"}),
            json!({"kind": "pair", "target": "app", "proposed": ""}),
            json!("setting"),
        ] {
            assert!(preview_params(&bad).is_err(), "{bad}");
        }
        let ok = json!({"kind": "setting", "target": "routing.max_cost_class", "proposed": "\"3x\""});
        assert_eq!(preview_params(&ok).unwrap(), ok);
        assert_eq!(preview_params(&json!({"kind": "file", "target": "GOVERNANCE.md", "proposed": "x"})).unwrap()["target"], "GOVERNANCE.md");
        // The bridge names exactly the daemon's `ratify` grant, under that grant and no other, and neither is a read.
        let grants = include_str!("../../../crates/delphi-core/src/app_keys.rs");
        let listed = grants.lines().find(|l| l.contains("pub const RATIFY_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the ratify list is where it was");
        assert_eq!(listed, format!("[{}]", Method::RATIFY.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"ratify\", methods: &RATIFY_METHODS }"));
        assert!(Method::RATIFY.iter().all(|m| m.asks() && m.grant() == "ratify" && !m.paired_only()));
        // Pairing and grants are no method of this app (AC-28): nothing it can name pairs or grants.
        assert!(Method::ALL.iter().all(|m| !m.name().contains("pair") && !m.name().contains("grant")));
    }

    /// Spec 138b AC-26 and AC-27 (the bridge's half, H2): an apply is the preview's id and the daemon's hash with the drawn preview's
    /// nonce, spent first; the nonce is issued only for a preview this bridge relayed with Apply offered; it waits 500 ms and is used once.
    #[test]
    fn spec_138b_ac_27_apply_holds_the_previews_nonce() {
        let (nonces, previews) = (Nonces::new(), Previews::default());
        let t0 = Instant::now();
        let item = json!({"id": format!("ratify:{ID}"), "hash": H});
        // No preview relayed: no nonce.
        let none = crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0);
        assert!(none.is_err());
        // A preview with no Apply (a secret, an invalid config) is never kept: still no nonce.
        previews.record(&json!({"preview_id": ID, "hash": H, "apply": false, "expires_in": 600}), t0);
        assert!(crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).is_err());
        previews.record(&offered(), t0);
        // Another hash of the same preview: refused.
        let other = json!({"id": format!("ratify:{ID}"), "hash": "f".repeat(64)});
        assert!(crate::nonce::issue_for(&nonces, &other, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).is_err());
        let n = crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).unwrap();
        let sent = std::cell::RefCell::new(Vec::new());
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({"applied": true})) };
        // Within 500 ms of the draw: refused, nothing sent, and the nonce is spent.
        let early = apply(&nonces, &previews, json!({"preview_id": ID, "hash": H, "nonce": n}), t0 + Duration::from_millis(499), send);
        assert!(early.unwrap_err().contains("too soon"));
        assert!(sent.borrow().is_empty());
        // A fresh nonce, used after the guard: one apply, of the id and the hash alone.
        let n = crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).unwrap();
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({"applied": true})) };
        apply(&nonces, &previews, json!({"preview_id": ID, "hash": H, "nonce": n.clone()}), t0 + Duration::from_millis(600), send).unwrap();
        assert_eq!(sent.borrow().as_slice(), [json!({"preview_id": ID, "hash": H})]);
        // Used once: the same nonce again, or a new nonce for the used preview, is refused before anything is sent.
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({})) };
        assert!(apply(&nonces, &previews, json!({"preview_id": ID, "hash": H, "nonce": n}), t0 + Duration::from_secs(1), send).is_err());
        assert!(crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).is_err());
        // No nonce, or extra fields (a diff, a target): refused; the nonce of a malformed apply is spent.
        previews.record(&offered(), t0);
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({})) };
        assert!(apply(&nonces, &previews, json!({"preview_id": ID, "hash": H}), t0 + Duration::from_secs(1), send).is_err());
        let n = crate::nonce::issue_for(&nonces, &item, false, |_| previews.read(&format!("ratify:{ID}"), t0), &|| t0).unwrap();
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({})) };
        assert!(apply(&nonces, &previews, json!({"preview_id": ID, "hash": H, "nonce": n.clone(), "target": "GOVERNANCE.md"}), t0 + Duration::from_secs(1), send).is_err());
        let send = |p: Value| { sent.borrow_mut().push(p); Ok(json!({})) };
        assert!(apply(&nonces, &previews, json!({"preview_id": ID, "hash": H, "nonce": n}), t0 + Duration::from_secs(1), send).is_err());
        assert_eq!(sent.borrow().len(), 1);
        // A preview lives at most ten minutes here, whatever the reply says.
        previews.record(&json!({"preview_id": ID, "hash": H, "apply": true, "expires_in": 86_400}), t0);
        assert!(previews.read(&format!("ratify:{ID}"), t0 + PREVIEW_MAX).is_err());
        assert!(crate::nonce::list_of(&Bound::Item { id: format!("ratify:{ID}"), hash: H.into(), sel: None }) == Some(crate::nonce::ListOf::Ratify));
    }

    /// The daemon's reason reaches the window as the refusal's first word, only when it is one the daemon gives.
    #[test]
    fn spec_138b_r2_a_refusal_keeps_the_daemons_reason() {
        let e = Error::Rpc { code: -32001, message: "ratify_stale: the file changed since the preview; preview again".into(), data: json!({"reason": "ratify_stale"}) };
        assert_eq!(said(&e), "ratify_stale: the file changed since the preview; preview again");
        for r in REASONS {
            assert!(said(&Error::Rpc { code: -32001, message: "x".into(), data: json!({"reason": r}) }).starts_with(&format!("{r}: ")));
        }
        let odd = Error::Rpc { code: -32001, message: "ratify_ok: done".into(), data: json!({"reason": "ratify_ok"}) };
        assert!(said(&odd).starts_with("the daemon refused (-32001)"));
    }

    /// Spec 151 AC-A6-17 (§17.2 item 4), the native half, called directly: what a person may paste where a reference belongs is refused
    /// before a byte is sent, and no refusal repeats it. `app/test/ratify-values.json` is the one list; the window's test reads it too.
    #[test]
    fn spec_151_ac_a6_17_a_pasted_key_never_leaves_the_bridge() {
        let cases: Vec<Value> = serde_json::from_str(include_str!("../../test/ratify-values.json")).unwrap();
        let mut wrong = Vec::new();
        for c in &cases {
            let ask = json!({"kind": "setting", "target": c["target"], "proposed": c["proposed"]});
            let got = preview_params(&ask);
            let first = match c["refused"].as_str() {
                None => None,
                Some("name") => Some("ratify_name:"),
                Some("credential") => Some("ratify_credential:"),
                Some("table") => Some("ratify_table:"),
                Some("unreadable") => Some("ratify_unreadable:"),
                Some("secret") => Some("ratify_secret:"),
                Some(other) => panic!("the list names no refusal `{other}`"),
            };
            match (first, &got) {
                (None, Ok(sent)) if *sent == ask => {}
                (Some(word), Err(said)) if said.starts_with(word) && !said.contains("MADEUP") && !said.contains("sk-live") => {}
                _ => wrong.push(format!("{}: {got:?}", c["why"])),
            }
        }
        // The two lists are the daemon's own.
        let lock = include_str!("../../../crates/delphi-core/src/lock.rs");
        let quoted = |name: &str| lock.lines().find(|l| l.contains(name)).and_then(|l| l.split_once('=')).map(|(_, r)| r.split('"').skip(1).step_by(2).map(String::from).collect::<Vec<_>>()).expect("the list is where it was");
        assert_eq!(quoted("pub const ACCESS_KEYS"), RATIFIED_BLOCKS);
        assert_eq!(quoted("pub const PINNED_KEYS"), RATIFIED_KEYS.iter().flat_map(|(a, b)| [*a, *b]).collect::<Vec<_>>());
        assert!(cases.len() > 50 && wrong.is_empty(), "{} of {} wrong:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
        // Nested past any setting's depth: refused, not followed.
        let deep = json!({"kind": "setting", "target": "search.providers", "proposed": "[".repeat(100_000)});
        assert!(preview_params(&deep).unwrap_err().starts_with("ratify_unreadable:"));
    }
}
