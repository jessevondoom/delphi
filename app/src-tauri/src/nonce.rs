//! A per-item nonce for every bound act (spec 138b §2.5 H2, AC-17; A2 red-team #14).
//!
//! When the window draws an item that can be acted on (a card, later a decision, a rule, a handoff), or opens the typed-lesson or
//! settings form, it asks the bridge for a nonce bound to the item's id and the daemon's content hash, or to the form. The bridge
//! keeps 128 random bits in memory with what they are bound to and when they were issued; never on disk, never in a log, never in
//! a refusal's words. An act carries its nonce back; the bridge takes it out of the arguments ([`strip`]) and checks it
//! ([`Nonces::take`]) before anything reaches the daemon, which never sees it and binds by the content hash instead.
//!
//! The act is refused when the nonce is unknown or used, issued for another item or hash, past the item's deadline, or issued less
//! than [`GUARD`] before. A nonce is used once: presenting it spends it, whatever the outcome. [`Nonces::rearm`] (the window's
//! `guard_rearm`) voids an item's nonce and issues a new one after a layout change (a tick, a "show all"), so the 500 ms wait starts
//! again where the view cannot shorten it.
//!
//! **What it is not:** code running in the main window can ask for a nonce and wait. The nonce makes an act need a drawn item and a
//! wait; it does not prove a human clicked, and the daemon cannot tell (spec 138b §1.1, §3: hardening, not a boundary).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

/// The least time between a nonce's issue and the act it allows.
pub const GUARD: Duration = Duration::from_millis(500);

/// The longest a nonce lives when its item gives no nearer deadline (a form, a card without a timeout).
pub const LIFETIME: Duration = Duration::from_secs(60 * 60);

/// The most nonces held at once; issuing past it drops the oldest. One per drawn item, so a window holds a few.
pub const MAX_LIVE: usize = 64;

/// The forms a nonce may be bound to (spec 138b §2.5 H2 item 1): the typed lesson and the settings form.
pub const FORMS: [&str; 2] = ["lesson", "settings"];

/// What a nonce is bound to.
#[derive(Clone, PartialEq, Eq)]
pub enum Bound {
    /// An item the daemon sent with its content hash: its id and that hash.
    Item { id: String, hash: String },
    /// A form the operator types into, by its name in [`FORMS`].
    Form(&'static str),
}

impl Bound {
    /// The item or form this is, without the hash: one live nonce each.
    fn slot(&self) -> String {
        match self {
            Bound::Item { id, .. } => format!("item:{id}"),
            Bound::Form(f) => format!("form:{f}"),
        }
    }

    /// What the window sent for the item: `{"id", "hash"}` (an id of letters, digits, `_`, `-` and `:`; 64 lower-case hex digits), or
    /// `{"form"}` from [`FORMS`]. Anything else is no item.
    pub fn of(arg: &Value) -> Option<Bound> {
        if let Some(f) = arg["form"].as_str() {
            return FORMS.iter().find(|n| **n == f).map(|n| Bound::Form(n));
        }
        let id = arg["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 96 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-:".contains(&b)))?;
        let hash = arg["hash"].as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))?;
        Some(Bound::Item { id: id.into(), hash: hash.into() })
    }
}

struct Issued {
    bound: Bound,
    at: Instant,
    until: Instant,
}

/// Why an act's nonce was refused. The words never hold the nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// No nonce came with the act.
    Missing,
    /// Never issued, already used, or voided by a re-arm.
    Unknown,
    /// Issued for another item, another hash of it, or another form.
    OtherItem,
    /// Past the item's deadline.
    Expired,
    /// Issued less than [`GUARD`] before the act.
    TooSoon,
}

impl Refused {
    pub fn words(self) -> &'static str {
        match self {
            Refused::Missing => "the act came without the nonce of a drawn item: the bridge refused it and asked the daemon nothing",
            Refused::Unknown => "the act's nonce is unknown or already used: the bridge refused it and asked the daemon nothing",
            Refused::OtherItem => "the act's nonce was issued for another item or another version of it: the bridge refused it and asked the daemon nothing",
            Refused::Expired => "the act's nonce is past the item's deadline: the bridge refused it and asked the daemon nothing",
            Refused::TooSoon => "the act came too soon after the item was drawn: the bridge refused it and asked the daemon nothing",
        }
    }
}

/// The nonces the bridge holds: in this process's memory only.
pub struct Nonces {
    live: Mutex<HashMap<[u8; 16], Issued>>,
    random: fn() -> [u8; 16],
}

impl Default for Nonces {
    fn default() -> Self {
        Nonces::new()
    }
}

/// 128 bits from the system's generator. Should it fail, no nonce is issued from a weaker source: the act stays refused.
fn system_random() -> [u8; 16] {
    use std::io::Read;
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        b = [0; 16];
    }
    b
}

fn hex(b: &[u8; 16]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<[u8; 16]> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

impl Nonces {
    pub fn new() -> Nonces {
        Nonces { live: Mutex::new(HashMap::new()), random: system_random }
    }

    /// A fresh nonce for `bound`, as 32 hex digits, living until `deadline` or [`LIFETIME`], whichever is nearer. Any nonce the
    /// item or form held is voided: one live nonce each. `None` when the system's generator gave nothing.
    pub fn issue(&self, bound: Bound, deadline: Option<Instant>, now: Instant) -> Option<String> {
        let bits = (self.random)();
        if bits == [0; 16] {
            return None;
        }
        let until = deadline.map_or(now + LIFETIME, |d| d.min(now + LIFETIME));
        let mut live = self.live.lock().unwrap_or_else(|p| p.into_inner());
        let slot = bound.slot();
        live.retain(|_, v| v.bound.slot() != slot && v.until > now);
        while live.len() >= MAX_LIVE {
            let Some(oldest) = live.iter().min_by_key(|(_, v)| v.at).map(|(k, _)| *k) else { break };
            live.remove(&oldest);
        }
        live.insert(bits, Issued { bound, at: now, until });
        Some(hex(&bits))
    }

    /// `guard_rearm {item}`: void the item's nonce and issue a new one, after a layout change. Refused (`None`) for an item that holds
    /// no nonce: only a drawn item is re-armed.
    pub fn rearm(&self, bound: Bound, deadline: Option<Instant>, now: Instant) -> Option<String> {
        let slot = bound.slot();
        let held = self.live.lock().unwrap_or_else(|p| p.into_inner()).values().any(|v| v.bound.slot() == slot);
        if !held {
            return None;
        }
        self.issue(bound, deadline, now)
    }

    /// Spend `nonce` on an act on `bound`: it is gone after this call, whatever the answer.
    pub fn take(&self, nonce: Option<&str>, bound: &Bound, now: Instant) -> Result<(), Refused> {
        let key = unhex(nonce.ok_or(Refused::Missing)?).ok_or(Refused::Unknown)?;
        let issued = self.live.lock().unwrap_or_else(|p| p.into_inner()).remove(&key).ok_or(Refused::Unknown)?;
        if issued.bound != *bound {
            return Err(Refused::OtherItem);
        }
        if now >= issued.until {
            return Err(Refused::Expired);
        }
        if now.saturating_duration_since(issued.at) < GUARD {
            return Err(Refused::TooSoon);
        }
        Ok(())
    }
}

/// The deadline of the card `bound` names, from `approval.list` as the daemon sent it: refused unless the daemon still holds a card
/// with that id and that hash, so a nonce is issued only for what the daemon would bind the act to. The card's age is not on the
/// list, so its timeout counts from now: a bound the daemon's own expiry tightens. A form has no deadline but [`LIFETIME`].
pub fn deadline_of(list: &Value, bound: &Bound, now: Instant) -> Result<Option<Instant>, &'static str> {
    let Bound::Item { id, hash } = bound else { return Ok(None) };
    if !id.starts_with("ap_") {
        return Err("this app draws no item of that kind yet");
    }
    let card = list.as_array().and_then(|a| a.iter().find(|c| c["approval_id"].as_str() == Some(id)));
    let Some(card) = card else { return Err("the daemon no longer holds that card") };
    if card["payload_blake3"].as_str() != Some(hash) {
        return Err("the card changed since it was drawn");
    }
    Ok(card["timeout_secs"].as_u64().filter(|s| *s > 0).map(|s| now + Duration::from_secs(s)))
}

/// Take the nonce out of an act's arguments, so it never reaches the daemon.
pub fn strip(arg: &mut Value) -> Option<String> {
    let n = arg.as_object_mut()?.remove("nonce")?;
    n.as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    fn card(id: &str, hash: &str) -> Bound {
        Bound::Item { id: id.into(), hash: hash.into() }
    }

    #[test]
    fn spec_138b_ac_17_an_act_needs_a_fresh_nonce_for_its_item_used_once() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let later = t0 + GUARD;
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_eq!(a.len(), 32);
        // Without a nonce, with one never issued, or one not of the shape: refused.
        assert_eq!(n.take(None, &card("ap_1", H), later), Err(Refused::Missing));
        assert_eq!(n.take(Some("00112233445566778899aabbccddeeff"), &card("ap_1", H), later), Err(Refused::Unknown));
        assert_eq!(n.take(Some("not a nonce"), &card("ap_1", H), later), Err(Refused::Unknown));
        // The right one works once.
        assert_eq!(n.take(Some(&a), &card("ap_1", H), later), Ok(()));
        assert_eq!(n.take(Some(&a), &card("ap_1", H), later), Err(Refused::Unknown), "a replayed nonce");
        // Another item, another hash of it, or a form: refused, and the nonce is spent by the try.
        for other in [card("ap_2", H), card("ap_1", H2), Bound::Form("lesson")] {
            let b = n.issue(card("ap_1", H), None, t0).unwrap();
            assert_eq!(n.take(Some(&b), &other, later), Err(Refused::OtherItem));
            assert_eq!(n.take(Some(&b), &card("ap_1", H), later), Err(Refused::Unknown));
        }
        // Past the item's deadline.
        let c = n.issue(card("ap_1", H), Some(t0 + Duration::from_secs(2)), t0).unwrap();
        assert_eq!(n.take(Some(&c), &card("ap_1", H), t0 + Duration::from_secs(2)), Err(Refused::Expired));
        let d = n.issue(Bound::Form("settings"), None, t0).unwrap();
        assert_eq!(n.take(Some(&d), &Bound::Form("settings"), t0 + LIFETIME), Err(Refused::Expired));
        // One live nonce per item: a new issue voids the last.
        let e = n.issue(card("ap_1", H), None, t0).unwrap();
        let f = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_ne!(e, f);
        assert_eq!(n.take(Some(&e), &card("ap_1", H), later), Err(Refused::Unknown));
        assert_eq!(n.take(Some(&f), &card("ap_1", H), later), Ok(()));
        // The window names an item as an id and a hash, or a form from the list, and nothing else.
        assert!(Bound::of(&json!({"id": "ap_1", "hash": H})) == Some(card("ap_1", H)));
        assert!(Bound::of(&json!({"form": "lesson"})) == Some(Bound::Form("lesson")));
        for bad in [json!({"id": "ap_1"}), json!({"id": "../x", "hash": H}), json!({"id": "ap_1", "hash": H.to_uppercase()}), json!({"form": "rules"}), json!(null)] {
            assert!(Bound::of(&bad).is_none(), "{bad}");
        }
        // A failed generator issues nothing.
        let dead = Nonces { live: Mutex::new(HashMap::new()), random: || [0; 16] };
        assert!(dead.issue(card("ap_1", H), None, t0).is_none());
        // The live set is bounded.
        for i in 0..(MAX_LIVE * 2) {
            n.issue(card(&format!("ap_{i}"), H), None, t0);
        }
        assert!(n.live.lock().unwrap().len() <= MAX_LIVE);
    }

    #[test]
    fn spec_138b_ac_17_a_nonce_under_500_ms_is_refused() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_eq!(n.take(Some(&a), &card("ap_1", H), t0 + GUARD - Duration::from_millis(1)), Err(Refused::TooSoon));
        assert_eq!(n.take(Some(&a), &card("ap_1", H), t0 + GUARD), Err(Refused::Unknown), "a too-early try spends the nonce");
        // `guard_rearm`: after a layout change the item's nonce is void and the new one waits its own 500 ms.
        let b = n.issue(card("ap_1", H), None, t0).unwrap();
        let t1 = t0 + Duration::from_secs(3);
        let c = n.rearm(card("ap_1", H), None, t1).unwrap();
        assert_eq!(n.take(Some(&b), &card("ap_1", H), t1 + GUARD), Err(Refused::Unknown));
        assert_eq!(n.take(Some(&c), &card("ap_1", H), t1 + Duration::from_millis(100)), Err(Refused::TooSoon));
        // The too-early try spent `c`, so the item holds none to re-arm: the view asks afresh.
        assert!(n.rearm(card("ap_1", H), None, t1).is_none());
        let d = n.issue(card("ap_1", H), None, t1).unwrap();
        let e = n.rearm(card("ap_1", H), None, t1 + Duration::from_millis(400)).unwrap();
        assert_eq!(n.take(Some(&d), &card("ap_1", H), t1 + GUARD), Err(Refused::Unknown), "re-armed: the old nonce is void");
        assert_eq!(n.take(Some(&e), &card("ap_1", H), t1 + GUARD), Err(Refused::TooSoon), "the wait starts again at the re-arm");
        let f = n.issue(card("ap_1", H), None, t1).unwrap();
        assert_eq!(n.take(Some(&f), &card("ap_1", H), t1 + GUARD), Ok(()));
        // Only a drawn item is re-armed.
        assert!(n.rearm(card("ap_9", H), None, t1).is_none());
    }

    #[test]
    fn spec_138b_ac_17_a_nonce_is_issued_only_for_a_card_the_daemon_holds_with_that_hash() {
        let t0 = Instant::now();
        let list = json!([{"approval_id": "ap_1", "payload_blake3": H, "timeout_secs": 30}, {"approval_id": "ap_2", "payload_blake3": H, "timeout_secs": 0}]);
        assert_eq!(deadline_of(&list, &card("ap_1", H), t0), Ok(Some(t0 + Duration::from_secs(30))));
        assert_eq!(deadline_of(&list, &card("ap_2", H), t0), Ok(None));
        assert!(deadline_of(&list, &card("ap_1", H2), t0).is_err(), "a changed card");
        assert!(deadline_of(&list, &card("ap_3", H), t0).is_err(), "a card that is gone");
        assert!(deadline_of(&list, &card("raised:x", H), t0).is_err(), "a kind this app does not draw yet");
        assert_eq!(deadline_of(&json!("not a list"), &Bound::Form("lesson"), t0), Ok(None));
    }

    #[test]
    fn spec_138b_ac_17_the_nonce_is_stripped_and_never_reaches_disk_or_a_log() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        let mut arg = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow", "nonce": a});
        assert_eq!(strip(&mut arg).as_deref(), Some(a.as_str()));
        assert!(arg.get("nonce").is_none());
        assert!(!arg.to_string().contains(&a));
        // The daemon's parameters never carry it, even when it is left in.
        let left = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow", "nonce": a});
        assert!(!crate::answer::params(&left).unwrap().to_string().contains(&a));
        // No refusal's words hold it.
        for r in [Refused::Missing, Refused::Unknown, Refused::OtherItem, Refused::Expired, Refused::TooSoon] {
            assert!(!r.words().contains(&a) && !r.words().is_empty());
        }
        // Nothing in this file or in the commands that handle a nonce writes a file or a log line. (`std::fs` is read once: the
        // system's generator.)
        let own = include_str!("nonce.rs");
        let own = &own[..own.find("#[cfg(test)]").unwrap()];
        for w in ["println!", "eprintln!", "dbg!", "log::", "tracing::", "std::fs::write", "File::create", "OpenOptions", "Debug for Nonces", "derive(Debug)]\npub struct Nonces"] {
            assert!(!own.contains(w), "nonce.rs: {w}");
        }
        let lib = include_str!("lib.rs");
        for name in ["nonce", "guard_rearm", "answer"] {
            let body = lib.split(&format!("fn {name}(")).nth(1).and_then(|s| s.split("\n}\n").next()).unwrap_or_else(|| panic!("fn {name} is gone"));
            for w in ["println!", "eprintln!", "dbg!", "log::", "std::fs", "{:?}"] {
                assert!(!body.contains(w), "lib.rs fn {name}: {w}");
            }
        }
    }

    #[test]
    fn spec_138b_ac_17_a_decision_or_digest_answer_without_a_fresh_nonce_is_refused() {
        // The answer command (the one bound act on main; decisions and digest answers take this path from P2) strips the nonce and
        // spends it before it builds the daemon's parameters, and refuses without asking the daemon.
        let lib = include_str!("lib.rs");
        let body = lib.split("fn answer(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        let (strip_at, take_at, call_at) = (body.find("nonce::strip(").unwrap(), body.find(".take(").unwrap(), body.find("bridge.request(").unwrap());
        assert!(strip_at < take_at && take_at < call_at, "the nonce is stripped and checked before the daemon is asked");
        // An answer with each kind of bad nonce is refused; a fresh one for the same card and hash passes once.
        let n = Nonces::new();
        let t0 = Instant::now();
        let ok = n.issue(card("ap_1", H), None, t0).unwrap();
        let other = n.issue(card("ap_2", H), None, t0).unwrap();
        let arg = |nonce: Option<&str>| {
            let mut a = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"});
            if let Some(x) = nonce {
                a["nonce"] = json!(x);
            }
            a
        };
        let act = |mut a: Value, now: Instant| {
            let nonce = strip(&mut a);
            let p = crate::answer::params(&a).ok_or(Refused::Unknown)?;
            n.take(nonce.as_deref(), &card(p["approval_id"].as_str().unwrap(), p["payload_blake3"].as_str().unwrap()), now)
        };
        assert_eq!(act(arg(None), t0 + GUARD), Err(Refused::Missing));
        assert_eq!(act(arg(Some(&other)), t0 + GUARD), Err(Refused::OtherItem));
        assert_eq!(act(arg(Some(&ok)), t0 + GUARD), Ok(()));
        assert_eq!(act(arg(Some(&ok)), t0 + GUARD), Err(Refused::Unknown));
    }
}
