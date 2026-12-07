//! Links to rejected hosts (spec 138b K3, amendment 138b-A3 §14.2 item 2: "`open_url` asks once before opening it"). The bridge keeps
//! its own copy of the daemon's `sources.blocked` list ([`Gate`]), read when `open_url` needs it and forgotten on an attach, a change
//! of connection, a resync and a source event, so the window cannot open a link to a rejected host, or a subdomain of one, by calling
//! `open_url` directly. Such a link opens only with a confirmation token: one-time, for that exact address, issued by `open_ask` when
//! the window draws its code-drawn question, and spent on "Open it" at least [`GUARD`] later (the pattern of spec 138b §2.5 H2).
//! A list that could not be read is not taken as empty: every web address then asks, with words that say why.
//!
//! The token proves that the window drew the question and waited, not that a human read it (§1.1): the window is the operator's own.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long after the question is drawn its token may be spent: no sooner (a click meant for the link cannot land on "Open it").
pub const GUARD: Duration = Duration::from_millis(500);
/// How long a token lives.
pub const LIFETIME: Duration = Duration::from_secs(10 * 60);
/// The most hosts kept from one reply.
pub const LISTED_MAX: usize = 10_000;

/// The start of every refusal that asks the window to show its question: `open_url` refused, and the window asks the operator.
pub const ASK: &str = "ask before opening: ";
/// The words after [`ASK`] when the list could not be read.
pub const UNREAD: &str = "the rejected-source list could not be read";

/// What the bridge knows of the rejected hosts of the daemon it is attached to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// Not read since the last attach, connection change, resync or source event: read before an address is judged.
    Unread,
    /// The read was refused, or its reply was not of the daemon's shape.
    Failed,
    Read { hosts: BTreeSet<String>, subdomains: bool },
}

/// A listed host checked for shape: lower case, one trailing dot dropped, ASCII labels of letters, digits, `-` and `_`, none empty,
/// at most 253 characters.
pub fn listed_host(h: &str) -> Option<String> {
    let s = h.to_ascii_lowercase();
    let s = s.strip_suffix('.').unwrap_or(&s);
    let label_ok = |l: &str| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') && !l.starts_with('-') && !l.ends_with('-');
    (!s.is_empty() && s.len() <= 253 && s.split('.').all(label_ok)).then(|| s.to_string())
}

/// The list from a `sources.blocked` reply: [`Listed::Failed`] when it is not `{hosts: [...]}`. Entries not of a host's shape are left
/// out; `covers_subdomains` other than `false` covers them, as the daemon's own rule does.
pub fn listed_of(reply: &Value) -> Listed {
    let Some(hosts) = reply.get("hosts").and_then(Value::as_array) else { return Listed::Failed };
    let hosts = hosts.iter().take(LISTED_MAX).filter_map(Value::as_str).filter_map(listed_host).collect();
    Listed::Read { hosts, subdomains: reply.get("covers_subdomains") != Some(&Value::Bool(false)) }
}

/// The host of an address `web_address` takes, split as it splits it (after `http://` or `https://`, up to the first `/`, `?` or `#`,
/// before the first `:`), in the ASCII form the browser looks up (IDNA, by the URL parser), with trailing dots dropped. `None` when it
/// has none or the parser refuses it.
pub fn ascii_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.split_once(':').map_or(authority, |(h, _)| h);
    if host.is_empty() {
        return None;
    }
    let parsed = tauri::Url::parse(&format!("http://{host}/")).ok()?;
    let ascii = parsed.host_str()?.trim_end_matches('.').to_string();
    (!ascii.is_empty()).then_some(ascii)
}

/// The listed host an address goes to, or the longest listed parent of its host; `None` for any other.
pub fn rejected_host(url: &str, hosts: &BTreeSet<String>, subdomains: bool) -> Option<String> {
    let host = ascii_host(url)?;
    if hosts.contains(&host) {
        return Some(host);
    }
    if !subdomains {
        return None;
    }
    host.match_indices('.').map(|(i, _)| &host[i + 1..]).find(|p| hosts.contains(*p)).map(str::to_string)
}

/// Whether an address (one `web_address` took) may open without the question: `Ok` for a host not listed, else the refusal that asks.
/// A host the parser cannot read is asked about as an unread list is.
pub fn judge(url: &str, listed: &Listed) -> Result<(), String> {
    match listed {
        Listed::Read { hosts, subdomains } => {
            if ascii_host(url).is_none() {
                return Err(format!("{ASK}{UNREAD}"));
            }
            match rejected_host(url, hosts, *subdomains) {
                Some(h) => Err(format!("{ASK}rejected host {h}")),
                None => Ok(()),
            }
        }
        Listed::Unread | Listed::Failed => Err(format!("{ASK}{UNREAD}")),
    }
}

/// Whether a daemon event is a source event, after which the list is read again: `source.*`, `sources.*`, any `decision.resolved`, a
/// `decision.raised` of kind `source` or of no kind said.
pub fn source_event(e: &Value) -> bool {
    let t = e.get("type").and_then(Value::as_str).unwrap_or("");
    if t.starts_with("source.") || t.starts_with("sources.") || t == "decision.resolved" {
        return true;
    }
    t == "decision.raised" && e.pointer("/payload/kind").is_none_or(|k| k.is_null() || k.as_str() == Some("source"))
}

struct Issued {
    token: String,
    url: String,
    at: Instant,
}

/// The bridge's copy of the list, and the one confirmation token live (the window draws one question at a time).
pub struct Gate {
    listed: Mutex<Listed>,
    issued: Mutex<Option<Issued>>,
}

impl Default for Gate {
    fn default() -> Self {
        Gate::new()
    }
}

impl Gate {
    pub fn new() -> Gate {
        Gate { listed: Mutex::new(Listed::Unread), issued: Mutex::new(None) }
    }

    /// Forget the list (an attach, a change of connection, a resync, a source event) and any live token.
    pub fn forget(&self) {
        *self.listed.lock().unwrap_or_else(|e| e.into_inner()) = Listed::Unread;
        *self.issued.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Keep what a read of `sources.blocked` gave: the reply, or a refusal.
    pub fn keep(&self, read: &Result<Value, String>) {
        *self.listed.lock().unwrap_or_else(|e| e.into_inner()) = match read {
            Ok(v) => listed_of(v),
            Err(_) => Listed::Failed,
        };
    }

    pub fn listed(&self) -> Listed {
        self.listed.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Judge an address, reading the list first (`read`) when it is unread; then, when it asks, spend `token`, which must have been
    /// issued for this exact address at least [`GUARD`] and at most [`LIFETIME`] before. A token is spent whatever the outcome.
    pub fn allow(&self, url: &str, token: Option<&str>, read: impl FnOnce() -> Result<Value, String>, now: Instant) -> Result<(), String> {
        if self.listed() == Listed::Unread {
            self.keep(&read());
        }
        let Err(ask) = judge(url, &self.listed()) else { return Ok(()) };
        let Some(token) = token else { return Err(ask) };
        let issued = self.issued.lock().unwrap_or_else(|e| e.into_inner()).take();
        match issued {
            Some(i) if i.token == token && i.url == url => {
                let age = now.saturating_duration_since(i.at);
                if age < GUARD {
                    Err("the confirmation was given too soon after it was shown; nothing was opened".into())
                } else if age > LIFETIME {
                    Err("the confirmation has expired; nothing was opened".into())
                } else {
                    Ok(())
                }
            }
            _ => Err("that confirmation is not one this app issued for this address; nothing was opened".into()),
        }
    }

    /// A token for the question the window draws for `url`; any earlier token is void.
    pub fn issue(&self, url: &str, now: Instant) -> Result<String, String> {
        let token = crate::nonce::hex(&crate::nonce::system_random()?);
        *self.issued.lock().unwrap_or_else(|e| e.into_inner()) = Some(Issued { token: token.clone(), url: url.to_string(), at: now });
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn listed() -> Listed {
        listed_of(&json!({"hosts": ["evil.example", "FARM.example.", "xn--e1afmkfd.example", "<script>.example", "\u{202E}x.live", "ev il.example", 42, ".", ""], "covers_subdomains": true}))
    }

    #[test]
    fn spec_138b_k3_the_list_keeps_hosts_only() {
        let Listed::Read { hosts, subdomains } = listed() else { panic!("read") };
        assert_eq!(hosts.into_iter().collect::<Vec<_>>(), ["evil.example", "farm.example", "xn--e1afmkfd.example"]);
        assert!(subdomains);
        for bad in [json!(null), json!("x"), json!({"hosts": "evil.example"}), json!({"covers_subdomains": true})] {
            assert_eq!(listed_of(&bad), Listed::Failed, "{bad}");
        }
    }

    #[test]
    fn spec_138b_k3_a_rejected_host_or_a_subdomain_asks_a_near_miss_or_a_look_alike_does_not() {
        let l = listed();
        for (url, host) in [
            ("https://evil.example/a", "evil.example"),
            ("http://evil.example", "evil.example"),
            ("https://a.b.evil.example/x?y#z", "evil.example"),
            ("https://EVIL.Example/", "evil.example"),
            ("https://evil.example./x", "evil.example"),
            ("https://evil.example:8443/x", "evil.example"),
            // Full-width letters after an ASCII first one (`host_alone` wants one): the same host once mapped.
            ("https://e\u{FF56}\u{FF49}\u{FF4C}.example/", "evil.example"),
            ("https://www.farm.example/", "farm.example"),
            ("https://www.\u{43F}\u{440}\u{438}\u{43C}\u{435}\u{440}.example/", "xn--e1afmkfd.example"),
        ] {
            assert!(crate::web_address(url), "open_url takes {url}");
            assert_eq!(judge(url, &l), Err(format!("{ASK}rejected host {host}")), "{url}");
        }
        for url in ["https://notevil.example/", "https://evil.example.net/", "https://evilexample/", "https://evil-example/", "https://www.\u{435}vil.example/", "https://good.example/evil.example", "https://good.example/?u=https://evil.example/"] {
            assert!(crate::web_address(url), "open_url takes {url}");
            assert_eq!(judge(url, &l), Ok(()), "{url}");
        }
        // Unread or failed: every address asks, with words that say so; never silently allowed.
        for none in [Listed::Unread, Listed::Failed] {
            assert_eq!(judge("https://good.example/", &none), Err(format!("{ASK}{UNREAD}")));
        }
        assert_eq!(rejected_host("https://a.evil.example/", &BTreeSet::from(["evil.example".to_string()]), false), None);
    }

    #[test]
    fn spec_138b_k3_open_url_on_a_rejected_host_needs_a_token_for_that_address_spent_after_the_guard() {
        let g = Gate::new();
        let t0 = Instant::now();
        let reply = || Ok(json!({"hosts": ["evil.example"], "covers_subdomains": true}));
        // Unread: the list is read first; another host opens at once.
        assert_eq!(g.allow("https://good.example/", None, reply, t0), Ok(()));
        // A rejected host without a token (a direct `invoke('open_url')`) is refused with the words that ask.
        assert_eq!(g.allow("https://a.evil.example/x", None, reply, t0), Err(format!("{ASK}rejected host evil.example")));
        assert!(g.allow("https://a.evil.example/x", Some("00"), reply, t0).is_err(), "a made-up token");
        // A token for another address, too soon, or reused: refused, and spent.
        let tok = g.issue("https://a.evil.example/x", t0).unwrap();
        assert!(g.allow("https://a.evil.example/other", Some(&tok), reply, t0 + GUARD).is_err(), "another address");
        assert!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + GUARD).is_err(), "spent by the failed try");
        let tok = g.issue("https://a.evil.example/x", t0).unwrap();
        assert!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + GUARD / 2).unwrap_err().contains("too soon"));
        let tok = g.issue("https://a.evil.example/x", t0).unwrap();
        assert!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + LIFETIME + GUARD).unwrap_err().contains("expired"));
        let tok = g.issue("https://a.evil.example/x", t0).unwrap();
        let newer = g.issue("https://a.evil.example/x", t0);
        assert!(newer.is_ok());
        assert!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + GUARD).is_err(), "a newer question voids the older token");
        let tok = g.issue("https://a.evil.example/x", t0).unwrap();
        assert_eq!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + GUARD), Ok(()));
        assert!(g.allow("https://a.evil.example/x", Some(&tok), reply, t0 + GUARD).is_err(), "once only");
        // A failed read asks for every address; a forget reads again.
        g.forget();
        assert_eq!(g.allow("https://good.example/", None, || Err("refused".into()), t0), Err(format!("{ASK}{UNREAD}")));
        let tok = g.issue("https://good.example/", t0).unwrap();
        assert_eq!(g.allow("https://good.example/", Some(&tok), || panic!("not read again"), t0 + GUARD), Ok(()));
        g.forget();
        assert_eq!(g.allow("https://good.example/", None, reply, t0), Ok(()));
    }

    #[test]
    fn spec_138b_k3_source_events() {
        for e in [json!({"type": "sources.blocked"}), json!({"type": "source.x"}), json!({"type": "decision.resolved", "payload": {"kind": "news"}}), json!({"type": "decision.raised", "payload": {"kind": "source"}}), json!({"type": "decision.raised"})] {
            assert!(source_event(&e), "{e}");
        }
        for e in [json!({"type": "task.output"}), json!({"type": "decision.raised", "payload": {"kind": "spec"}}), json!({"type": "approval.raised"})] {
            assert!(!source_event(&e), "{e}");
        }
    }
}
