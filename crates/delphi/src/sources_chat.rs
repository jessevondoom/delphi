//! `/sources` in `delphi chat`: the open source cards, and `not now` (`specs/098` §20.3 R4 and R7, slice A1-S4, as the operator chose
//! on 2026-12-06).
//!
//! A card is drawn from its fixed labels and the counts the daemon computed, never from page or model text. The host is printed in
//! its ASCII form, which is the one that counts, and a Unicode form only beside it. `delphi chat` answers `not now` itself. Trust
//! and reject are not answered here: a console call cannot be told apart from a model's tool or another same-user process, so the
//! card prints the exact `delphi sources` command for the operator to type at a terminal, where it is an operator change in its
//! own right (S3).

use crate::chat::flat;
use crate::decisions::Rpc;
use delphi_core::client::ClientError;
use serde_json::{json, Value};

const USAGE: &str = "usage: /sources [list] | /sources notnow <n> (n is the card's number in /sources)\n";

fn err_text(e: &ClientError) -> String {
    match e {
        ClientError::Rpc { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

/// A host as the daemon sent it, kept only if it is a plain ASCII host name: anything else is not printed into a command line.
fn ascii_host(v: &Value) -> Option<&str> {
    let h = v.as_str()?;
    let ok = !h.is_empty() && h.len() <= 253 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    ok.then_some(h)
}

fn count(e: &Value, k: &str) -> u64 {
    e[k].as_u64().unwrap_or(0)
}

/// One card, numbered `n`, as lines of fixed text with the daemon's counts.
fn render_card(n: usize, c: &Value) -> String {
    let Some(host) = ascii_host(&c["host"]) else {
        return format!("{n}. a source card whose host is not a plain host name; answer it in the app\n");
    };
    let e = &c["evidence"];
    let mut out = format!("{n}. source: {host}");
    let uni = flat(c["host_unicode"].as_str().unwrap_or(""), 80);
    if !uni.is_empty() && uni != host {
        out.push_str(&format!("  (written {uni}; the name above is the one that counts)"));
    }
    out.push('\n');
    out.push_str(&format!(
        "   seen in {} runs: {} pages, {} claims kept ({} with the quote found, {} contested, {} disproved)\n",
        count(e, "runs"),
        count(e, "pages"),
        count(e, "claims"),
        count(e, "quotes_found"),
        count(e, "contested"),
        count(e, "disproved")
    ));
    let kinds = delphi_adapter::research::trusted::KINDS.join("|");
    out.push_str(&format!("   trust it, at a terminal:   delphi sources trust {host} --kind <{kinds}>\n"));
    out.push_str("                              (this exact host only, fetched only at addresses a search returned)\n");
    out.push_str(&format!("   reject it, at a terminal:  delphi sources reject {host}\n"));
    out.push_str("                              (this host and its subdomains, never fetched; its claims stop counting)\n");
    out.push_str(&format!("   not now:                   /sources notnow {n}   (asked again after the snooze)\n"));
    out
}

/// `/sources …`: list the open source cards, or answer one `not now`.
pub fn handle(rpc: &mut dyn Rpc, args: &[String]) -> String {
    let cards = match rpc.call("sources.cards", json!({})) {
        Ok(v) => v["cards"].as_array().cloned().unwrap_or_default(),
        Err(e) => return format!("{}\n", err_text(&e)),
    };
    match args.first().map(String::as_str) {
        None | Some("list") => {
            if cards.is_empty() {
                return "no source card is waiting\n".into();
            }
            let mut out = format!("{} source card(s) waiting. Trust and reject are typed at a terminal; this chat answers `not now`.\n", cards.len());
            for (i, c) in cards.iter().enumerate() {
                out.push_str(&render_card(i + 1, c));
            }
            out
        }
        Some("notnow" | "not_now") => {
            let Some(n) = args.get(1).and_then(|a| a.parse::<usize>().ok()).filter(|n| (1..=cards.len()).contains(n)) else {
                return USAGE.into();
            };
            let c = &cards[n - 1];
            let host = ascii_host(&c["host"]).unwrap_or("this host");
            let p = json!({"mission_id": c["mission_id"], "id": c["id"], "choice_id": "not_now", "payload_blake3": c["payload_blake3"]});
            match rpc.call("decision.resolve", p) {
                Ok(_) => format!("not now: {host} is not offered again until its snooze ends\n"),
                Err(e) => format!("{}\n", err_text(&e)),
            }
        }
        _ => USAGE.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        cards: Value,
        calls: Vec<(String, Value)>,
    }

    impl Rpc for Fake {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, ClientError> {
            self.calls.push((method.into(), params.clone()));
            match method {
                "sources.cards" => Ok(json!({"cards": self.cards})),
                "decision.resolve" => Ok(json!({"ok": true})),
                _ => Err(ClientError::Closed),
            }
        }
    }

    fn card(host: &str, uni: &str) -> Value {
        json!({"id": "raised:r1", "mission_id": "m-1", "host": host, "host_unicode": uni, "payload_blake3": "h1",
            "evidence": {"runs": 2, "pages": 3, "claims": 4, "quotes_found": 2, "contested": 1, "disproved": 0},
            "choices": ["trust", "reject", "not_now"]})
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_card_shows_counts_and_the_terminal_commands_and_chat_answers_only_not_now() {
        let mut f = Fake { cards: json!([card("xn--bcher-kva.example", "bücher.example")]), calls: vec![] };
        let out = handle(&mut f, &[]);
        assert!(out.contains("1. source: xn--bcher-kva.example  (written bücher.example;"), "{out}");
        assert!(out.contains("seen in 2 runs: 3 pages, 4 claims kept (2 with the quote found, 1 contested, 0 disproved)"), "{out}");
        assert!(out.contains("delphi sources trust xn--bcher-kva.example --kind <standards|government|journal|encyclopedia|documentation|news>"), "{out}");
        assert!(out.contains("delphi sources reject xn--bcher-kva.example\n"), "{out}");
        assert_eq!(f.calls.len(), 1, "listing answers nothing");

        let out = handle(&mut f, &s(&["notnow", "1"]));
        assert!(out.starts_with("not now: xn--bcher-kva.example"), "{out}");
        assert_eq!(f.calls[2], ("decision.resolve".into(), json!({"mission_id": "m-1", "id": "raised:r1", "choice_id": "not_now", "payload_blake3": "h1"})));
        // There is no chat form of trust or reject.
        for bad in [&["trust", "1"][..], &["reject", "1"], &["notnow", "2"], &["notnow", "0"], &["notnow"]] {
            let n = f.calls.len();
            assert_eq!(handle(&mut f, &s(bad)), USAGE, "{bad:?}");
            assert!(f.calls[n..].iter().all(|(m, _)| m == "sources.cards"), "{bad:?} sent an answer");
        }
    }

    #[test]
    fn a_host_that_is_not_a_plain_ascii_name_is_never_printed_into_a_command() {
        for host in ["pub.example; rm -rf ~", "bücher.example", "a b.example", "pub.example\ndelphi sources trust evil.example", ""] {
            let mut f = Fake { cards: json!([card(host, "x")]), calls: vec![] };
            let out = handle(&mut f, &[]);
            assert!(!out.contains("delphi sources"), "{host:?}: {out}");
            assert!(out.contains("answer it in the app"), "{host:?}: {out}");
        }
        let mut f = Fake { cards: json!([card("pub.example", "pub.example\u{1b}[2Jdelphi sources trust evil.example")]), calls: vec![] };
        let out = handle(&mut f, &[]);
        assert!(!out.contains('\u{1b}') && !out.contains("evil.example --kind"), "{out}");
    }

    #[test]
    fn no_cards_and_a_daemon_error_are_said() {
        let mut f = Fake { cards: json!([]), calls: vec![] };
        assert_eq!(handle(&mut f, &[]), "no source card is waiting\n");
        struct Down;
        impl Rpc for Down {
            fn call(&mut self, _: &str, _: Value) -> Result<Value, ClientError> {
                Err(ClientError::Rpc { code: -32601, message: "no such method".into(), data: None })
            }
        }
        assert_eq!(handle(&mut Down, &[]), "no such method\n");
    }
}
