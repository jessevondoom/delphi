//! `/ratify` in the console (`specs/005` §3.1): review pending proposals one at a time, with their diffs,
//! and ratify or reject each individually. Ratifying is bound to the version you reviewed: if the file
//! changed after the list was fetched, the daemon refuses and you review it again.

use delphi_core::client::{Client, ClientError};
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
pub enum Cmd {
    List,
    Show(usize),
    Apply(usize),
    Reject(usize),
    Bad(String),
}

pub fn parse(args: &[String]) -> Cmd {
    let idx = |s: Option<&String>| s.and_then(|x| x.parse::<usize>().ok()).filter(|n| *n >= 1);
    match args.first().map(|s| s.as_str()) {
        None | Some("list") => Cmd::List,
        Some("show") => idx(args.get(1)).map(Cmd::Show).unwrap_or_else(|| Cmd::Bad("usage: /ratify show <number>".into())),
        Some("apply") | Some("ratify") => idx(args.get(1)).map(Cmd::Apply).unwrap_or_else(|| Cmd::Bad("usage: /ratify apply <number>".into())),
        Some("reject") => idx(args.get(1)).map(Cmd::Reject).unwrap_or_else(|| Cmd::Bad("usage: /ratify reject <number>".into())),
        Some(other) => Cmd::Bad(format!("unknown /ratify action `{}` (list, show, apply, reject)", other)),
    }
}

pub fn format_list(items: &[Value]) -> String {
    if items.is_empty() {
        return "no pending proposals\n".to_string();
    }
    let mut s = format!("{} pending proposal(s). Nothing below takes effect until you ratify it.\n", items.len());
    for (i, p) in items.iter().enumerate() {
        let red = if p["kind"] == "config-access" { " [RED]" } else { "" };
        s.push_str(&format!("{:>3}. [{}]{} {}\n", i + 1, p["kind"].as_str().unwrap_or("?"), red, p["summary"].as_str().unwrap_or("")));
    }
    s.push_str("/ratify show <n> · apply <n> · reject <n>\n");
    s
}

pub fn format_show(p: &Value) -> String {
    let diff = p["diff"].as_str().unwrap_or("");
    let alignment: Vec<&str> = p["alignment"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).take(20).collect()).unwrap_or_default();
    let notes = if alignment.is_empty() { String::new() } else { format!("\nAlignment (advice, never blocks your decision):\n{}", alignment.iter().map(|l| format!("  {}", l)).collect::<Vec<_>>().join("\n")) };
    format!("{} — {}{}\n{}", p["id"].as_str().unwrap_or("?"), p["summary"].as_str().unwrap_or(""), notes, if diff.is_empty() { "(no diff for this kind of change)\n".to_string() } else { diff.to_string() })
}

fn rpc_error(e: &ClientError) -> String {
    crate::chat::rpc_error(e)
}

/// The values of the `env:` names a proposal names and the daemon lacks (`env_names`, `specs/137` §4.1 item 3, 137-A1), taken from this
/// console's own environment, to hand over once with the ratification; and the names this console does not have either.
pub fn env_for(p: &Value) -> (serde_json::Map<String, Value>, Vec<String>) {
    env_from(p, &|k| std::env::var(k).ok())
}

fn env_from(p: &Value, get: &dyn Fn(&str) -> Option<String>) -> (serde_json::Map<String, Value>, Vec<String>) {
    let (mut env, mut lacking) = (serde_json::Map::new(), Vec::new());
    for name in p["env_names"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
        match get(name).filter(|v| !v.is_empty()) {
            Some(v) => {
                env.insert(name.to_string(), Value::String(v));
            }
            None => lacking.push(name.to_string()),
        }
    }
    (env, lacking)
}

/// The line that says which named credentials this console could not hand over (names only).
fn lacking_line(lacking: &[String]) -> String {
    if lacking.is_empty() {
        return String::new();
    }
    format!("this console does not have {}: the endpoint that names it stays unusable until the variable is set where the daemon starts (or use a `keychain:` reference)\n", lacking.join(", "))
}

/// `last` holds the list the operator last saw: applying uses exactly that version.
pub fn handle(cmd: &mut Client, args: &[String], last: &mut Vec<Value>) -> String {
    match parse(args) {
        Cmd::Bad(m) => format!("{}\n", m),
        Cmd::List => match cmd.call("ratify.list", json!({})) {
            Ok(v) => {
                *last = v.as_array().cloned().unwrap_or_default();
                format_list(last)
            }
            Err(e) => format!("{}\n", rpc_error(&e)),
        },
        Cmd::Show(n) | Cmd::Apply(n) | Cmd::Reject(n) if last.is_empty() => format!("run /ratify first to list proposals (asked for #{})\n", n),
        Cmd::Show(n) => last.get(n - 1).map(format_show).unwrap_or_else(|| format!("no proposal #{}\n", n)),
        c @ (Cmd::Apply(_) | Cmd::Reject(_)) => {
            let (n, method) = match c {
                Cmd::Apply(n) => (n, "ratify.apply"),
                Cmd::Reject(n) => (n, "ratify.reject"),
                _ => unreachable!(),
            };
            let Some(p) = last.get(n - 1).cloned() else { return format!("no proposal #{}\n", n) };
            let Some(expected) = p["live_blake3"].as_str() else {
                // A deletion: the pinned version is the one being decided on.
                return match cmd.call(method, json!({"id": p["id"], "expected_blake3": p["ratified_blake3"]})) {
                    Ok(_) => format!("{} {}\n", if method == "ratify.apply" { "ratified" } else { "rejected" }, p["id"].as_str().unwrap_or("")),
                    Err(e) => format!("{}\n", rpc_error(&e)),
                };
            };
            let mut params = json!({"id": p["id"], "expected_blake3": expected});
            let (env, lacking) = if method == "ratify.apply" { env_for(&p) } else { (serde_json::Map::new(), vec![]) };
            if !env.is_empty() {
                params["env"] = Value::Object(env);
            }
            match cmd.call(method, params) {
                Ok(done) => {
                    last.remove(n - 1);
                    // A ratified change the daemon reads only when it starts: the daemon says a restart is needed.
                    let restart = done["restart"].as_str().map(|r| format!("{}\n", delphi_core::elog::clean_chars(r, 600))).unwrap_or_default();
                    format!("{} {}\n{}{}", if method == "ratify.apply" { "ratified" } else { "rejected" }, p["id"].as_str().unwrap_or(""), restart, lacking_line(&lacking))
                }
                Err(e) => format!("{}\n", rpc_error(&e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// specs/137 AC-7 (137-A1): the console hands over the values of exactly the names the proposal lists, from its own environment, and
    /// names (never shows) the ones it lacks.
    #[test]
    fn specs_137_ac7_the_console_hands_over_only_the_listed_names_and_names_what_it_lacks() {
        let p = json!({"id": "ws:config.toml#access", "env_names": ["FOO_TOKEN", "GONE_TOKEN"]});
        let get = |k: &str| match k {
            "FOO_TOKEN" => Some("x-secret".to_string()),
            "BAR_TOKEN" => Some("b".to_string()),
            _ => None,
        };
        let (env, lacking) = env_from(&p, &get);
        assert_eq!(Value::Object(env), json!({"FOO_TOKEN": "x-secret"}));
        assert_eq!(lacking, ["GONE_TOKEN"]);
        let line = lacking_line(&lacking);
        assert!(line.contains("GONE_TOKEN") && !line.contains("x-secret"), "{line}");
        assert!(env_from(&json!({"id": "x"}), &get).0.is_empty(), "nothing listed, nothing sent");
    }

    #[test]
    fn argument_parsing() {
        assert_eq!(parse(&a(&[])), Cmd::List);
        assert_eq!(parse(&a(&["list"])), Cmd::List);
        assert_eq!(parse(&a(&["show", "2"])), Cmd::Show(2));
        assert_eq!(parse(&a(&["apply", "1"])), Cmd::Apply(1));
        assert_eq!(parse(&a(&["reject", "3"])), Cmd::Reject(3));
        for bad in [vec!["show"], vec!["apply", "0"], vec!["apply", "x"], vec!["nuke"]] {
            assert!(matches!(parse(&a(&bad)), Cmd::Bad(_)), "{:?}", bad);
        }
    }

    #[test]
    fn the_list_marks_red_changes_and_says_nothing_is_active_yet() {
        let items = vec![json!({"id": "ws:REVIEW.md", "kind": "changed", "summary": "changed REVIEW.md"}), json!({"id": "ws:config.toml#access", "kind": "config-access", "summary": "endpoint settings changed"})];
        let s = format_list(&items);
        assert!(s.contains("2 pending") && s.contains("Nothing below takes effect") && s.contains("1. [changed] changed REVIEW.md") && s.contains("2. [config-access] [RED]"), "{}", s);
        assert_eq!(format_list(&[]), "no pending proposals\n");
        assert!(format_show(&json!({"id": "ws:x", "summary": "s", "diff": "- a\n+ b\n"})).contains("+ b"));
        assert!(format_show(&json!({"id": "ws:x", "summary": "s", "diff": ""})).contains("no diff"));
    }
}
