//! `delphi pages show|check|dispute|search|list|pin` (`specs/055` §6): the readable view of the library's claims.
//!
//! A page is generated, never edited and never trusted text: it carries a banner and a bibliography table the daemon
//! writes, and the daemon's mechanical check (`specs/057` §3.1) rejects a page that cites what the library does not hold
//! or quotes what a source does not say. `dispute` is the operator's
//! "this is wrong" on a sentence (refused inside an agent seat): it files a contested mark on the cited claim.

use delphi_engine::library::bib::Format;
use delphi_engine::library::pages::{Finding, Scope};
use delphi_engine::library::Library;
use serde_json::json;
use std::path::Path;

const USAGE: &str = "usage:
  delphi pages show <topic words...> [--draft <file>] [--style apa|mla|chicago|plain] [--home <dir>]
  delphi pages check <file> [--home <dir>]
  delphi pages dispute <claim> --note <what is wrong> [--home <dir>]
  delphi pages search <question words...> [--internal | --external] [--json] [--home <dir>]
  delphi pages expand <question words...> [--json] [--home <dir>]
  delphi pages list [--json] [--home <dir>]
  delphi pages pin|unpin <key> [--home <dir>]
  delphi pages new <title words...> [--home <dir>]
  delphi pages topics [--json] [--home <dir>]
  delphi pages topic <slug> [--version <stamp>] [--json] [--home <dir>]
  delphi pages versions <slug> [--json] [--home <dir>]
  delphi pages rebuild <slug> [--home <dir>]";

fn value_of(args: &[String], name: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args.get(i + 1).filter(|v| !v.starts_with("--")).cloned().map(Some).ok_or_else(|| format!("{} needs a value", name)),
    }
}

fn positional(args: &[String]) -> Vec<&String> {
    args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && (*i == 0 || !["--draft", "--style", "--note", "--home", "--workspace", "--version"].contains(&args[*i - 1].as_str()))).map(|(_, a)| a).collect()
}

fn report(findings: &[Finding]) {
    eprintln!("the page is rejected: {} finding(s)", findings.len());
    for f in findings {
        eprintln!("  {}", f);
    }
}

fn search(home: &Path, ws_dir: &Path, query: &str, external: Option<bool>, as_json: bool) -> i32 {
    use delphi_core::spawn::{connect_or_spawn, SpawnOptions};
    let Some(exe) = crate::chat::daemon_exe() else {
        eprintln!("delphi pages search: cannot locate this program to start the daemon");
        return 4;
    };
    let mut attached = match connect_or_spawn(&SpawnOptions { home, workspace: ws_dir, daemon_exe: &exe, extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) }) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("delphi pages search: {}", e);
            return 4;
        }
    };
    let r = attached.client.call("pages.search", json!({"query": query, "external": external}));
    if attached.spawned {
        let _ = attached.client.call("daemon.shutdown", json!({}));
    }
    match r {
        Ok(v) if as_json => {
            println!("{}", v);
            0
        }
        Ok(v) => {
            print!("{}", v["markdown"].as_str().unwrap_or(""));
            for n in v["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
                eprintln!("{}", n);
            }
            eprintln!("{} · {}{}", v["path"].as_str().unwrap_or(""), v["outcome"].as_str().unwrap_or(""), if v["cached"] == true { " · cached" } else { "" });
            if v["outcome"] == "claims_only" { 1 } else { 0 }
        }
        Err(e) => {
            eprintln!("delphi pages search: {}", e);
            1
        }
    }
}

fn expand(home: &Path, ws_dir: &Path, query: &str, as_json: bool) -> i32 {
    use delphi_core::spawn::{connect_or_spawn, SpawnOptions};
    let Some(exe) = crate::chat::daemon_exe() else {
        eprintln!("delphi pages expand: cannot locate this program to start the daemon");
        return 4;
    };
    let mut attached = match connect_or_spawn(&SpawnOptions { home, workspace: ws_dir, daemon_exe: &exe, extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) }) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("delphi pages expand: {}", e);
            return 4;
        }
    };
    let r = attached.client.call("pages.expand", json!({"query": query}));
    if attached.spawned {
        let _ = attached.client.call("daemon.shutdown", json!({}));
    }
    match r {
        Ok(v) if as_json => {
            println!("{}", v);
            0
        }
        Ok(v) => {
            print!("{}", v["markdown"].as_str().unwrap_or(""));
            for n in v["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
                eprintln!("{}", n);
            }
            eprintln!("{} · {}{}", v["path"].as_str().unwrap_or(""), v["outcome"].as_str().unwrap_or(""), if v["cached"] == true { " · cached" } else { "" });
            if v["outcome"] == "claims_only" { 1 } else { 0 }
        }
        Err(e) => {
            eprintln!("delphi pages expand: {}", e);
            1
        }
    }
}

/// What `delphi pages rebuild` rebuilds.
pub(crate) enum Target<'a> {
    Slug(&'a str),
    Due,
    All,
}

/// `delphi pages rebuild <slug> | --due | --all` (`specs/117` §2 item 2, `specs/143` §2.8): the daemon rebuilds topic pages as the job
/// `pages` started by the operator. Before anything runs it asks the daemon what the job would meet at the bridge: `off` refuses and
/// says why; past the window, the daily cap or the weekly budget it asks for the typed confirmation (a terminal, no agent seat, the
/// word typed back), and without it stays within the limits; past the ceiling nothing runs. Exit codes: 0 built · 1 a page failed or
/// is the claims alone · 2 off or usage · 3 a limit · 4 the daemon could not start.
fn rebuild(home: &Path, ws_dir: &Path, target: Target<'_>) -> i32 {
    use delphi_core::spawn::{connect_or_spawn, SpawnOptions};
    let Some(exe) = crate::chat::daemon_exe() else {
        eprintln!("delphi pages rebuild: cannot locate this program to start the daemon");
        return 4;
    };
    let mut attached = match connect_or_spawn(&SpawnOptions { home, workspace: ws_dir, daemon_exe: &exe, extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) }) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("delphi pages rebuild: {}", e);
            return 4;
        }
    };
    let code = rebuild_on(&mut attached.client, target);
    if attached.spawned {
        let _ = attached.client.call("daemon.shutdown", json!({}));
    }
    code
}

fn rebuild_on(client: &mut delphi_core::client::Client, target: Target<'_>) -> i32 {
    let pre = client.call("bridge.preflight", json!({"job": "pages"})).unwrap_or_else(|_| json!({"admission": "admit"}));
    let mut confirmed = false;
    match pre["admission"].as_str().unwrap_or("admit") {
        "off" => {
            eprintln!("delphi pages rebuild: {}", delphi_engine::service::PAGES_OFF);
            return 2;
        }
        "ceiling" => {
            eprintln!("delphi pages rebuild: {}; nothing passes it. {}", delphi_engine::service::CEILING, crate::bridge_cmd::usage_line(&pre["usage"]));
            return 3;
        }
        "confirm" => {
            let what = format!("{}.\n{} Passing it spends more of your subscription's quota.", delphi_engine::service::LIMIT, crate::bridge_cmd::usage_line(&pre["usage"]));
            if let Err(why) = crate::bridge_cmd::confirm_at_terminal(&what) {
                eprintln!("delphi pages rebuild: {}", why);
                return 3;
            }
            confirmed = true;
        }
        _ => {}
    }
    let params = match target {
        Target::Slug(slug) => json!({"slug": slug, "confirmed": confirmed}),
        Target::Due => json!({"due": true, "confirmed": confirmed}),
        Target::All => json!({"all": true, "confirmed": confirmed}),
    };
    let passed = |client: &mut delphi_core::client::Client| {
        if confirmed {
            if let Ok(p) = client.call("bridge.preflight", json!({"job": "pages"})) {
                eprintln!("Passed the limit by the confirmation. {}", crate::bridge_cmd::usage_line(&p["usage"]));
            }
        }
    };
    match (target_is_one(&params), client.call("pages.rebuild", params)) {
        (true, Ok(v)) => {
            println!("{} version {} · {} · {}", v["slug"].as_str().unwrap_or(""), v["version"], v["outcome"].as_str().unwrap_or(""), v["change"].as_str().unwrap_or(""));
            passed(client);
            if v["outcome"] == "claims_only" { 1 } else { 0 }
        }
        (false, Ok(v)) => {
            let built = v["built"].as_array().cloned().unwrap_or_default();
            for b in &built {
                println!("{} version {} · {} · {}", b["slug"].as_str().unwrap_or(""), b["version"], b["outcome"].as_str().unwrap_or(""), b["change"].as_str().unwrap_or(""));
            }
            for f in v["failed"].as_array().into_iter().flatten() {
                eprintln!("{}: {}", f["slug"].as_str().unwrap_or(""), f["error"].as_str().unwrap_or(""));
            }
            println!("{} of {} topics rebuilt", built.len(), v["topics"]);
            passed(client);
            if let Some(why) = v["stopped"].as_str() {
                eprintln!("delphi pages rebuild: stopped: {}", why);
                return 3;
            }
            if v["failed"].as_array().is_some_and(|f| !f.is_empty()) || built.iter().any(|b| b["outcome"] == "claims_only") { 1 } else { 0 }
        }
        (_, Err(e)) => {
            eprintln!("delphi pages rebuild: {}", e);
            if e.to_string().contains("[bridge.jobs] pages") { 2 } else { 1 }
        }
    }
}

fn target_is_one(params: &serde_json::Value) -> bool {
    params["slug"].is_string()
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn cli(args: &[String], home: &Path, ws_dir: Option<&Path>) -> i32 {
    let lib = Library::in_home(home);
    let rest = &args[args.len().min(1)..];
    let pos = positional(rest);
    let (draft, style, note) = match (value_of(rest, "--draft"), value_of(rest, "--style"), value_of(rest, "--note")) {
        (Ok(d), Ok(s), Ok(n)) => (d, s, n),
        (d, s, n) => {
            eprintln!("delphi pages: {}", d.err().or(s.err()).or(n.err()).unwrap_or_default());
            return 2;
        }
    };
    match args.first().map(String::as_str) {
        Some("show") if !pos.is_empty() => {
            let Some(style) = style.as_deref().map_or(Some(Format::Apa), Format::parse).filter(|f| !matches!(f, Format::CslJson | Format::BibTex)) else {
                eprintln!("delphi pages: --style is apa, mla, chicago or plain");
                return 2;
            };
            let draft = match draft.map(|p| std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p, e))).transpose() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("delphi pages: {}", e);
                    return 2;
                }
            };
            let topic = pos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
            match lib.build_page(&topic, draft.as_deref(), style) {
                Ok(p) => {
                    print!("{}", p.markdown);
                    if !p.flags.is_empty() {
                        eprintln!("unverified figure (in no cited material): {}", p.flags.join(", "));
                    }
                    for f in &p.figure_failures {
                        eprintln!("figure dropped: {}", f);
                    }
                    if p.withheld > 0 {
                        eprintln!("{} claim(s) rest on a private source and are left off", p.withheld);
                    }
                    0
                }
                Err(f) => {
                    report(&f);
                    1
                }
            }
        }
        Some("check") if pos.len() == 1 => match std::fs::read_to_string(pos[0]) {
            Ok(t) => {
                let checked = lib.check_page_text(&t, Scope::External);
                if checked.findings.is_empty() {
                    println!("the page passes the mechanical check");
                    if !checked.flags.is_empty() {
                        println!("unverified figure (in no cited material): {}", checked.flags.join(", "));
                    }
                    0
                } else {
                    report(&checked.findings);
                    1
                }
            }
            Err(e) => {
                eprintln!("delphi pages check: {}: {}", pos[0], e);
                2
            }
        },
        Some("search") if !pos.is_empty() => {
            let (internal, external) = (rest.iter().any(|a| a == "--internal"), rest.iter().any(|a| a == "--external"));
            if internal && external {
                eprintln!("delphi pages search: --internal and --external are alternatives");
                return 2;
            }
            let Some(ws) = ws_dir else { return 4 };
            let mode = if external { Some(true) } else if internal { Some(false) } else { None };
            search(home, ws, &pos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "), mode, rest.iter().any(|a| a == "--json"))
        }
        Some("expand") if !pos.is_empty() => {
            let Some(ws) = ws_dir else { return 4 };
            expand(home, ws, &pos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "), rest.iter().any(|a| a == "--json"))
        }
        Some("list") => {
            let ttl = delphi_adapter::config::PagesConfig::default().external_ttl_secs;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let pages = lib.pages(now, ttl);
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(pages.iter().map(|p| p.to_json()).collect::<Vec<_>>()));
            } else if pages.is_empty() {
                println!("no cached pages");
            }
            for p in pages.iter().filter(|_| !rest.iter().any(|a| a == "--json")) {
                println!("{}  {}{}  {}{}", p.key, if p.pinned { "pinned " } else { "" }, p.outcome, p.query, p.stale.as_ref().map(|s| format!("  ({})", s)).unwrap_or_default());
            }
            0
        }
        Some(c @ ("pin" | "unpin")) if pos.len() == 1 => {
            let ttl = delphi_adapter::config::PagesConfig::default().external_ttl_secs;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            match lib.pin_page(pos[0], c == "pin", now, ttl) {
                Ok(_) => {
                    println!("{} {}", pos[0], if c == "pin" { "pinned" } else { "unpinned" });
                    0
                }
                Err(e) => {
                    eprintln!("delphi pages {}: {}", c, e);
                    1
                }
            }
        }
        Some("new") if !pos.is_empty() => {
            if crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages new: refused; a topic is the operator's to make and this process was started by an agent seat");
                return 2;
            }
            let title = pos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
            match lib.topic_create(&title, delphi_engine::library::topics::Origin::Operator, now_unix()) {
                Ok(e) => {
                    println!("topic {} ({}); its page is built when the daemon is idle, or now with `delphi pages rebuild {}`", e.slug, e.title, e.slug);
                    0
                }
                Err(e) => {
                    eprintln!("delphi pages new: {}", e);
                    1
                }
            }
        }
        Some("topics") => {
            let ctx = delphi_engine::library::topics::DueCtx { ws: ws_dir, now: now_unix(), index: true };
            let topics = lib.topic_pages(&ctx);
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(topics.iter().map(|t| t.to_json()).collect::<Vec<_>>()));
                return 0;
            }
            if topics.is_empty() {
                println!("no topics yet: a research run makes one, or `delphi pages new <title>`");
            }
            for t in &topics {
                let built = t.built.map(|b| format!("version {}, built {}", t.version, delphi_engine::library::page_meta::ymd(b))).unwrap_or_else(|| "not built".into());
                println!("{}  {}  {}{}", t.slug, built, t.title, t.due.as_ref().map(|d| format!("  (due: {})", d)).unwrap_or_default());
            }
            0
        }
        Some("topic") if pos.len() == 1 => {
            let version = match value_of(rest, "--version") {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("delphi pages topic: {}", e);
                    return 2;
                }
            };
            let ctx = delphi_engine::library::topics::DueCtx { ws: ws_dir, now: now_unix(), index: true };
            let Some((e, md)) = lib.topic_get(pos[0], version.as_deref(), &ctx) else {
                eprintln!("delphi pages topic: no topic `{}`{}", pos[0], version.map(|v| format!(" with a version `{}`", v)).unwrap_or_default());
                return 1;
            };
            if rest.iter().any(|a| a == "--json") {
                let mut v = e.to_json();
                v["markdown"] = json!(md);
                println!("{}", v);
                return 0;
            }
            if let Some(c) = &e.change {
                println!("changed: {}", c);
            }
            if md.is_empty() {
                println!("{} is not built yet", e.slug);
            }
            print!("{}", md);
            0
        }
        Some("versions") if pos.len() == 1 => {
            let Some(vs) = lib.topic_versions(pos[0]) else {
                eprintln!("delphi pages versions: no topic `{}`", pos[0]);
                return 1;
            };
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(vs));
                return 0;
            }
            if vs.is_empty() {
                println!("no earlier version of {}", pos[0]);
            }
            for v in &vs {
                println!("{}  {}", v["version"].as_str().unwrap_or(""), v["change"].as_str().unwrap_or(""));
            }
            0
        }
        Some("rebuild") => {
            let Some(ws) = ws_dir else { return 4 };
            let (due, all) = (rest.iter().any(|a| a == "--due"), rest.iter().any(|a| a == "--all"));
            match (pos.as_slice(), due, all) {
                ([slug], false, false) => rebuild(home, ws, Target::Slug(slug)),
                ([], true, false) => rebuild(home, ws, Target::Due),
                ([], false, true) => rebuild(home, ws, Target::All),
                _ => {
                    eprintln!("usage: delphi pages rebuild <slug> | --due | --all");
                    2
                }
            }
        }
        Some("dispute") if pos.len() == 1 => {
            if crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages dispute: refused; a dispute is the operator's to file and this process was started by an agent seat");
                return 2;
            }
            match lib.dispute_claim(pos[0], note.as_deref().unwrap_or("")) {
                Ok(c) => {
                    println!("{} contested: {}", pos[0], delphi_engine::library::claims::status(&c).label());
                    0
                }
                Err(e) => {
                    eprintln!("delphi pages dispute: {}", e);
                    1
                }
            }
        }
        _ => {
            eprintln!("{}", USAGE);
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_expand_usage_on_missing_args() {
        let d = tempfile::tempdir().unwrap();
        let code = cli(&["expand".to_string()], d.path(), None);
        assert_eq!(code, 2);
    }
}
