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
  delphi pages search <question words...> [--internal | --external] [--refresh] [--json] [--home <dir>]
  delphi pages expand <question words...> [--json] [--home <dir>]
  delphi pages list [--json] [--home <dir>]
  delphi pages pin|unpin <key> [--home <dir>]
  delphi pages new <title words...> [--home <dir>]
  delphi pages rename <slug> <title words...> [--home <dir>]
  delphi pages retitle [--apply] [--json] [--home <dir>] [--workspace <name>]
  delphi pages topics [--json] [--home <dir>]
  delphi pages topic <slug> [--version <stamp>] [--json] [--home <dir>]
  delphi pages versions <slug> [--json] [--home <dir>]
  delphi pages rebuild <slug> [--home <dir>]
  delphi pages seeds --count [--json] [--home <dir>] [--workspace <name>]
  delphi pages replay-failed [--since <date>] [--json] [--home <dir>]
  delphi pages history <slug> [--json] [--home <dir>]
  delphi pages disputes [--json] [--home <dir>]
  delphi pages disputes resolve <slug> <unit> --keep | --drop | --note <text> [--home <dir>]";

fn value_of(args: &[String], name: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args.get(i + 1).filter(|v| !v.starts_with("--")).cloned().map(Some).ok_or_else(|| format!("{} needs a value", name)),
    }
}

fn positional(args: &[String]) -> Vec<&String> {
    args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && (*i == 0 || !["--draft", "--style", "--note", "--home", "--workspace", "--version", "--since"].contains(&args[*i - 1].as_str()))).map(|(_, a)| a).collect()
}

fn report(findings: &[Finding]) {
    eprintln!("the page is rejected: {} finding(s)", findings.len());
    for f in findings {
        eprintln!("  {}", f);
    }
}

/// May this page be printed (`specs/142` §2.5 item 4 (d))? Not when it carries more of a held source than may leave this machine: a page
/// printed goes wherever the terminal's output goes. Says why on standard error when it may not.
///
/// Printed to a file or a pipe rather than to the terminal, the page has left the operator's view: it is the page-export sink of
/// `specs/141` §2.4 (`delphi pages` output to a file). Its label is read from the records by what it carries (`egress::check_output`:
/// a run of a labelled page or of a private source); a refusing mark stops it, and an internal page is asked about at the terminal
/// (on stderr) and must carry its visible line.
fn printable(home: &Path, ws: Option<&Path>, markdown: &str) -> bool {
    use std::io::IsTerminal;
    printable_to(home, ws, markdown, std::io::stdout().is_terminal(), delphi_engine::egress::Confirm::Terminal(&mut delphi_engine::egress::terminal_yes))
}

/// [`printable`] with the terminal test and the confirmation given, so the check a page meets on its way to a file can be tested.
fn printable_to(home: &Path, ws: Option<&Path>, markdown: &str, terminal: bool, confirm: delphi_engine::egress::Confirm<'_>) -> bool {
    if let Err(e) = emit(home, markdown, &mut std::io::sink()) {
        eprintln!("delphi pages: the page is not printed: {}", e);
        return false;
    }
    terminal || to_file(home, ws, markdown, confirm)
}

/// `delphi pages topic <slug> [--version <v>] [--json]`: a topic's page, plain or as JSON, through the same sink check as `pages show`,
/// `search` and `expand` (`specs/141` §2.4, the page-export row): nothing is written to `out` unless `may_print` lets the page leave.
fn topic(lib: &Library, ws_dir: Option<&Path>, slug: &str, version: Option<&str>, as_json: bool, out: &mut dyn std::io::Write, may_print: &mut dyn FnMut(&str) -> bool) -> i32 {
    let ctx = delphi_engine::library::topics::DueCtx { ws: ws_dir, now: now_unix(), index: true };
    let Some((e, md)) = lib.topic_get(slug, version, &ctx) else {
        eprintln!("delphi pages topic: no topic `{}`{}", slug, version.map(|v| format!(" with a version `{}`", v)).unwrap_or_default());
        return 1;
    };
    if !may_print(&md) {
        return 1;
    }
    let text = if as_json {
        let mut v = e.to_json();
        v["markdown"] = json!(md);
        format!("{}\n", v)
    } else {
        let mut t = String::new();
        if let Some(c) = &e.change {
            t.push_str(&format!("changed: {}\n", c));
        }
        if md.is_empty() {
            t.push_str(&format!("{} is not built yet\n", e.slug));
        }
        t.push_str(&md);
        t
    };
    match out.write_all(text.as_bytes()) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("delphi pages topic: {}", err);
            1
        }
    }
}

/// The page-export check of a page printed to a file or a pipe.
fn to_file(home: &Path, ws: Option<&Path>, markdown: &str, confirm: delphi_engine::egress::Confirm<'_>) -> bool {
    let files = [("page.md".to_string(), markdown.as_bytes().to_vec())];
    delphi_engine::egress::check_output(home, ws, None, &files, delphi_engine::egress::Sink::PageExport, confirm).map_err(|e| eprintln!("delphi pages: the page is not written out: {}", e)).is_ok()
}

/// Write `markdown` to `out` when it may leave, and nothing when it may not.
fn emit(home: &Path, markdown: &str, out: &mut dyn std::io::Write) -> Result<(), String> {
    delphi_engine::held_text::check_in_home(home, markdown, &[])?;
    out.write_all(markdown.as_bytes()).map_err(|e| e.to_string())
}

/// The daemon method `delphi pages search` asks (`specs/146` §17.1 item 3, row 68): `pages.refresh` with `--refresh`, the method the
/// console's `r` used, under the same authorization, outbound policy, budget and workspace scope; `pages.search` without it.
fn search_method(refresh: bool) -> &'static str {
    if refresh { "pages.refresh" } else { "pages.search" }
}

/// Ask `call` (the daemon) for the page of `query`, by [`search_method`].
fn ask_page(call: &mut dyn FnMut(&str, serde_json::Value) -> Result<serde_json::Value, String>, query: &str, external: Option<bool>, refresh: bool) -> Result<serde_json::Value, String> {
    call(search_method(refresh), json!({"query": query, "external": external}))
}

/// What is printed for an answer that is not `--json`: the exit code, the page, and the lines for standard error. A page is called
/// refreshed only when `--refresh` was asked and the daemon says it was not served from the cache; a refused or failed refresh says
/// it was not refreshed and never shows a page.
/// The outcomes of a page the writer wrote and the validator passed (`library::page_validate::Outcome`): the only ones a refresh that
/// stored a fresh page answers with. `claims_only` is the fallback, `seed` is assembled from notes and never comes from a refresh, and an
/// outcome this build does not know is never read as a refresh (review t_0010 P2 item 6).
const STORED_PAGE_OUTCOMES: [&str; 2] = ["pass", "pass_contested"];

fn answer_lines(r: &Result<serde_json::Value, String>, refresh: bool) -> (i32, Option<String>, Vec<String>) {
    match r {
        Ok(v) => {
            let mut err: Vec<String> = v["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect();
            // "refreshed" only on the daemon's explicit word that a page was written now (`cached: false`) and that it is a page, not
            // the claims-only fallback (review t_0009 P2 item 5): a missing or malformed field is never read as a refresh.
            let label = match (v["cached"].as_bool(), refresh) {
                (Some(true), true) => " · cached (not refreshed)",
                (Some(true), false) => " · cached",
                (Some(false), true) if v["outcome"] == "claims_only" => " · not refreshed (claims only)",
                (Some(false), true) if v["outcome"].as_str().is_some_and(|o| STORED_PAGE_OUTCOMES.contains(&o)) => " · refreshed",
                (_, true) => " · not confirmed refreshed (the daemon's answer did not say)",
                (_, false) => "",
            };
            err.push(format!("{} · {}{}", v["path"].as_str().unwrap_or(""), v["outcome"].as_str().unwrap_or(""), label));
            (if v["outcome"] == "claims_only" { 1 } else { 0 }, Some(v["markdown"].as_str().unwrap_or("").to_string()), err)
        }
        Err(e) if refresh => (1, None, vec![format!("delphi pages search --refresh: not refreshed: {}", e)]),
        Err(e) => (1, None, vec![format!("delphi pages search: {}", e)]),
    }
}

fn search(home: &Path, ws_dir: &Path, query: &str, external: Option<bool>, as_json: bool, refresh: bool) -> i32 {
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
    let r = ask_page(&mut |method, params| attached.client.call(method, params).map_err(|e| e.to_string()), query, external, refresh);
    if attached.spawned {
        let _ = attached.client.call("daemon.shutdown", json!({}));
    }
    match &r {
        Ok(v) if !printable(home, Some(ws_dir), v["markdown"].as_str().unwrap_or("")) => return 1,
        Ok(v) if as_json => {
            println!("{}", v);
            return 0;
        }
        _ => {}
    }
    let (code, page, err) = answer_lines(&r, refresh);
    if let Some(page) = page {
        print!("{}", page);
    }
    for l in err {
        eprintln!("{}", l);
    }
    code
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
        Ok(v) if !printable(home, Some(ws_dir), v["markdown"].as_str().unwrap_or("")) => 1,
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
    /// Every page due because the writer's role changed (`specs/139` §2.6 item 5).
    StaleWriter,
}

/// `delphi pages rebuild <slug> | --due | --all | --stale-writer` (`specs/117` §2 item 2, `specs/143` §2.8): the daemon rebuilds topic pages as the job
/// `pages` started by the operator. Before anything runs it asks the daemon what the job would meet at the bridge: `off` refuses and
/// says why; past the window, the daily cap or the weekly budget it asks for the typed confirmation (a terminal, no agent seat, the
/// word typed back), and without it stays within the limits; past the ceiling nothing runs. Exit codes: 0 built · 1 a page failed or
/// is the claims alone · 2 off or usage · 3 a limit · 4 the daemon could not start.
fn rebuild(home: &Path, ws_dir: &Path, target: Target<'_>) -> i32 {
    crate::bridge_cmd::with_daemon(home, ws_dir, "pages rebuild", |client| rebuild_on(client, target))
}

fn rebuild_on(client: &mut delphi_core::client::Client, target: Target<'_>) -> i32 {
    let confirmed = match crate::bridge_cmd::preflight(client, "pages", "pages rebuild") {
        Ok(c) => c,
        Err(code) => return code,
    };
    let params = match target {
        Target::Slug(slug) => json!({"slug": slug, "confirmed": confirmed}),
        Target::Due => json!({"due": true, "confirmed": confirmed}),
        Target::All => json!({"all": true, "confirmed": confirmed}),
        Target::StaleWriter => json!({"stale_writer": true, "confirmed": confirmed}),
    };
    let passed = |client: &mut delphi_core::client::Client| crate::bridge_cmd::say_passed(client, "pages", confirmed);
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

/// `delphi pages replay-failed [--since <date>] [--json]` (`specs/144` §11 item 2): the daemon judges each logged failed topic-page
/// draft again, one validator call each and no writer call, counted against the page budget as the operator's `pages` command, and this
/// prints what each would be now. It writes no page and nothing of the library. Exit codes: 0 replayed · 1 the daemon refused · 2 usage
/// or off · 3 a limit stopped it · 4 the daemon could not start.
fn replay_failed(home: &Path, ws_dir: &Path, since: Option<&str>, as_json: bool) -> i32 {
    crate::bridge_cmd::with_daemon(home, ws_dir, "pages replay-failed", |client| {
        let confirmed = match crate::bridge_cmd::preflight(client, "pages", "pages replay-failed") {
            Ok(c) => c,
            Err(code) => return code,
        };
        match client.call("pages.replay_failed", json!({"since": since, "confirmed": confirmed})) {
            Ok(v) => {
                if as_json {
                    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                } else {
                    for l in replay_lines(&v) {
                        println!("{l}");
                    }
                }
                crate::bridge_cmd::say_passed(client, "pages", confirmed);
                if v["stopped"].is_string() { 3 } else { 0 }
            }
            Err(e) => {
                eprintln!("delphi pages replay-failed: {}", e);
                if e.to_string().contains("[bridge.jobs] pages") || e.to_string().contains("enabled = false") { 2 } else { 1 }
            }
        }
    })
}

/// The lines `replay-failed` prints from the daemon's answer: one per draft (its time, topic and attempt, then what it would be now and
/// why), the skipped, the stop, and the count.
pub(crate) fn replay_lines(v: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    let head = |r: &serde_json::Value| format!("{} {} (attempt {})", r["at"].as_str().unwrap_or("").chars().take(19).collect::<String>(), r["topic"].as_str().unwrap_or(""), r["attempt"]);
    let mut passing = 0;
    let replayed = v["replayed"].as_array().cloned().unwrap_or_default();
    for r in &replayed {
        let outcome = r["outcome"].as_str().unwrap_or("");
        if outcome == "would pass" {
            passing += 1;
        }
        let mut line = format!("{}: {} · dropped_uncited {}", head(r), outcome, r["dropped_uncited"]);
        if r["figures_left_out"].as_u64().unwrap_or(0) > 0 {
            line.push_str(&format!(" · {} figure block(s) left out", r["figures_left_out"]));
        }
        out.push(line);
        for why in r["reasons"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            out.push(format!("  {}", why.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    for r in v["skipped"].as_array().into_iter().flatten() {
        out.push(format!("{}: skipped: {}", head(r), r["skipped"].as_str().unwrap_or("")));
    }
    if let Some(why) = v["stopped"].as_str() {
        out.push(format!("stopped: {why}"));
    }
    out.push(format!("{} of {} replayed drafts would pass ({} logged); {}", passing, replayed.len(), v["drafts"], v["material"].as_str().unwrap_or("")));
    out
}

fn target_is_one(params: &serde_json::Value) -> bool {
    params["slug"].is_string()
}

/// `delphi pages seeds --count` (`specs/139` §4 slice A, AC-17): for each topic, how many spans each row of §2.1 would give its seed, and
/// what the caps keep. Reads only: no page, record or index is written, and no model is called.
fn seeds_count(lib: &Library, home: &Path, ws: &Path, as_json: bool) -> i32 {
    use delphi_engine::topic_seed::{assemble, count_json, Assemble, Row};
    let ids = delphi_engine::query_guard::identifiers(ws);
    let ctx = delphi_engine::library::topics::DueCtx { ws: Some(ws), now: now_unix(), index: false };
    let topics = lib.topic_pages(&ctx);
    let lines: Vec<serde_json::Value> = topics.iter().map(|t| count_json(&t.slug, &assemble(lib, home, ws, &t.side, &Assemble { identifiers: &ids, search: true }))).collect();
    if as_json {
        println!("{}", json!({"topics": lines}));
        return 0;
    }
    if lines.is_empty() {
        println!("no topics yet: a research run makes one, or `delphi pages new <title>`");
        return 0;
    }
    for l in &lines {
        let rows: Vec<String> = Row::ALL
            .iter()
            .map(|r| {
                let row = &l["rows"][r.number() - 1];
                let (o, k) = (row["offered"].as_u64().unwrap_or(0), row["kept"].as_u64().unwrap_or(0));
                if o == k { format!("{} {}", r.name(), k) } else { format!("{} {} of {}", r.name(), k, o) }
            })
            .collect();
        let named = l["named_sources"].as_u64().unwrap_or(0);
        let waiting = if l["spans"] == 0 { "  (waiting for material)" } else { "" };
        println!("{}\n  {}{}\n  = {} spans, {} bytes, answer {} characters{}", l["slug"].as_str().unwrap_or(""), rows.join(" · "), if named > 0 { format!(" · {} source(s) named only", named) } else { String::new() }, l["spans"], l["bytes"], l["answer_chars"], waiting);
    }
    0
}

/// `delphi pages retitle [--apply]` (`specs/139` §2.4 item 4, AC-9): the titles code would give the topics whose title it made from
/// their question, and the slugs they would take. It prints first; only `--apply` writes, and a collision is never applied.
fn retitle(lib: &Library, ws: &Path, apply: bool, as_json: bool) -> i32 {
    let plan = lib.topic_retitle(ws, apply);
    let collisions = plan.iter().filter(|p| p.collision).count();
    if as_json {
        println!("{}", json!({"applied": apply, "topics": plan.iter().map(|p| p.to_json()).collect::<Vec<_>>(), "collisions": collisions}));
        return if apply && collisions > 0 { 1 } else { 0 };
    }
    if plan.is_empty() {
        println!("every topic already has the title code would give it");
        return 0;
    }
    for p in &plan {
        let slug = if p.new_slug == p.slug { format!("{} (keeps its slug)", p.slug) } else { format!("{} -> {}", p.slug, p.new_slug) };
        let mark = if p.collision { "  COLLISION: another topic has or would take this slug; left as it is" } else { "" };
        println!("{}  \"{}\" -> \"{}\" ({}){}", slug, p.title, p.new_title, p.source.as_str(), mark);
    }
    let done = plan.len() - collisions;
    if apply {
        println!("{} topic(s) retitled{}", done, if collisions > 0 { format!(", {} collision(s) left as they are", collisions) } else { String::new() });
        if collisions > 0 { 1 } else { 0 }
    } else {
        println!("nothing written; run again with --apply to retitle {} topic(s){}", done, if collisions > 0 { format!(" ({} collision(s) are refused)", collisions) } else { String::new() });
        0
    }
}

/// `delphi pages history <slug> [--json]` (`specs/139` §11 item 1): each version of a topic's page, the current one first, with its
/// marks by class, `citations_repointed`, the spot-check line and its tokens. Reads only.
fn history(lib: &Library, slug: &str, as_json: bool) -> i32 {
    let Some(rows) = lib.page_history(slug) else {
        eprintln!("delphi pages history: no topic `{slug}`");
        return 1;
    };
    if as_json {
        println!("{}", json!(rows));
        return 0;
    }
    if rows.is_empty() {
        println!("{slug} is not built yet");
    }
    for l in history_lines(&rows) {
        println!("{l}");
    }
    0
}

/// Two lines a version: its stamp, number, date, outcome and tokens; then its marks by class, repointed citations and spot-check line.
pub(crate) fn history_lines(rows: &[serde_json::Value]) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        let tokens = r["tokens"].as_u64().map(|t| format!(", {t} tokens")).unwrap_or_default();
        out.push(format!("{}  version {}, {}, {}{}", r["version"].as_str().unwrap_or(""), r["number"], r["date"].as_str().unwrap_or("not built"), r["outcome"].as_str().unwrap_or("-"), tokens));
        let m = &r["marks"];
        if m.is_null() {
            out.push("  no marks (a seed, or a page built before marks)".into());
            continue;
        }
        let n = |k: &str| m[k].as_u64().unwrap_or(0);
        out.push(format!(
            "  supported {}, supported (repaired) {}, unchecked {}, citation needed {}, failed verification {}{}; {} citations repointed; {}",
            n("supported"),
            n("supported_repaired"),
            n("unchecked"),
            n("citation_needed"),
            n("failed_verification"),
            if n("contested") > 0 { format!(", contested {}", n("contested")) } else { String::new() },
            r["citations_repointed"].as_u64().unwrap_or(0),
            r["spot_check"].as_str().unwrap_or("")
        ));
    }
    out
}

/// `delphi pages disputes [--json]` and `delphi pages disputes resolve <slug> <unit> --keep | --drop | --note <text>` (`specs/139` §11
/// item 3). The queue reads only, and an agent may read it. An answer is the operator's (refused inside an agent seat): the daemon records
/// it and judges that unit alone again, as the job `validation` held to the bridge's limits. Exit codes: 0 ok · 1 refused or not
/// disputed · 2 usage or off · 3 a limit · 4 the daemon could not start.
fn disputes(lib: &Library, home: &Path, ws_dir: Option<&Path>, rest: &[String], pos: &[&String], note: Option<&str>) -> i32 {
    match pos {
        [] => {
            let q = lib.page_disputes();
            if rest.iter().any(|a| a == "--json") {
                println!("{}", json!(q));
                return 0;
            }
            if q.is_empty() {
                println!("no disputed statement waits: no failed verification or contested statement is unanswered");
            }
            for d in &q {
                let what = if d["contested"] == true && d["mark"] != "failed verification" { "contested".to_string() } else { d["mark"].as_str().unwrap_or("").to_string() };
                let cites = d["cites"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).collect::<Vec<_>>().join(", ");
                println!("{} {}  {}  [{}]  {}", d["slug"].as_str().unwrap_or(""), d["unit"], what, cites, d["text"].as_str().unwrap_or(""));
            }
            0
        }
        [verb, slug, unit] if verb.as_str() == "resolve" => {
            if crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages disputes resolve: refused; a dispute's answer is the operator's to give and this process was started by an agent seat");
                return 2;
            }
            let Ok(unit) = unit.parse::<usize>() else {
                eprintln!("delphi pages disputes resolve: <unit> is the statement's number, as `delphi pages disputes` prints it");
                return 2;
            };
            let (keep, drop) = (rest.iter().any(|a| a == "--keep"), rest.iter().any(|a| a == "--drop"));
            let answer = match (keep, drop, note) {
                (true, false, None) => json!({"answer": "keep"}),
                (false, true, None) => json!({"answer": "drop"}),
                (false, false, Some(t)) => json!({"answer": "note", "note": t}),
                _ => {
                    eprintln!("delphi pages disputes resolve: give one of --keep, --drop or --note <text>");
                    return 2;
                }
            };
            let Some(ws) = ws_dir else { return 4 };
            let slug = slug.to_string();
            crate::bridge_cmd::with_daemon(home, ws, "pages disputes resolve", |client| {
                let confirmed = match crate::bridge_cmd::preflight(client, "validation", "pages disputes resolve") {
                    Ok(c) => c,
                    Err(code) => return code,
                };
                let mut params = answer;
                params["slug"] = json!(slug);
                params["unit"] = json!(unit);
                params["confirmed"] = json!(confirmed);
                match client.call("pages.dispute_answer", params) {
                    Ok(v) => {
                        let now = v["now"]["mark"].as_str().unwrap_or("unchecked");
                        match v["stopped"].as_str() {
                            Some(why) => println!("{} statement {}: answered {}; not judged again now ({why}), so it is unchecked until the idle pass", v["slug"].as_str().unwrap_or(""), unit, v["answer"].as_str().unwrap_or("")),
                            None => println!("{} statement {}: answered {}; judged again: {now}. {}", v["slug"].as_str().unwrap_or(""), unit, v["answer"].as_str().unwrap_or(""), v["spot_check"].as_str().unwrap_or("")),
                        }
                        crate::bridge_cmd::say_passed(client, "validation", confirmed);
                        0
                    }
                    Err(e) => {
                        eprintln!("delphi pages disputes resolve: {e}");
                        if e.to_string().contains("[bridge.jobs] validation") { 2 } else { 1 }
                    }
                }
            })
        }
        _ => {
            eprintln!("usage: delphi pages disputes [--json] | delphi pages disputes resolve <slug> <unit> --keep | --drop | --note <text>");
            2
        }
    }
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
                Ok(p) if !printable(home, ws_dir, &p.markdown) => 1,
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
            search(home, ws, &pos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "), mode, rest.iter().any(|a| a == "--json"), rest.iter().any(|a| a == "--refresh"))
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
        Some("rename") if pos.len() >= 2 => {
            if crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages rename: refused; a topic's title is the operator's to give and this process was started by an agent seat");
                return 2;
            }
            let title = pos[1..].iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
            match lib.topic_rename(pos[0], &title) {
                Ok(e) if e.slug == *pos[0] => {
                    println!("{} is now titled {}", e.slug, e.title);
                    0
                }
                Ok(e) => {
                    println!("{} is now {} ({}); it had no writer's page, so it took the slug of its title and keeps {} as an alias", pos[0], e.slug, e.title, pos[0]);
                    0
                }
                Err(e) => {
                    eprintln!("delphi pages rename: {}", e);
                    1
                }
            }
        }
        Some("retitle") if pos.is_empty() => {
            let Some(ws) = ws_dir else { return 4 };
            let apply = rest.iter().any(|a| a == "--apply");
            if apply && crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages retitle --apply: refused; a topic's title is the operator's to change and this process was started by an agent seat");
                return 2;
            }
            retitle(&lib, ws, apply, rest.iter().any(|a| a == "--json"))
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
                let built = t.built.map(|b| format!("version {}, built {}{}", t.version, delphi_engine::library::page_meta::ymd(b), t.outcome.as_deref().filter(|o| *o == "seed").map(|_| ", seed draft").unwrap_or_default())).unwrap_or_else(|| if t.waiting { delphi_engine::topic_seed::WAITING.into() } else { "not built".into() });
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
            topic(&lib, ws_dir, pos[0], version.as_deref(), rest.iter().any(|a| a == "--json"), &mut std::io::stdout(), &mut |md| printable(home, ws_dir, md))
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
        Some("seeds") if pos.is_empty() && rest.iter().any(|a| a == "--count") => {
            let Some(ws) = ws_dir else { return 4 };
            seeds_count(&lib, home, ws, rest.iter().any(|a| a == "--json"))
        }
        Some("replay-failed") if pos.is_empty() => {
            if crate::xenia_terminal::inside_an_agent_seat() {
                eprintln!("delphi pages replay-failed: refused; a replay spends the page budget and is the operator's to start, and this process was started by an agent seat");
                return 2;
            }
            let since = match value_of(rest, "--since") {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("delphi pages replay-failed: {e}");
                    return 2;
                }
            };
            if let Some(s) = &since {
                let b = s.as_bytes();
                if !(b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && b[..4].iter().chain(&b[5..7]).chain(&b[8..10]).all(|c| c.is_ascii_digit())) {
                    eprintln!("delphi pages replay-failed: --since is a date, YYYY-MM-DD");
                    return 2;
                }
            }
            let Some(ws) = ws_dir else {
                eprintln!("delphi pages replay-failed: no workspace; pass --workspace <name>");
                return 4;
            };
            replay_failed(home, ws, since.as_deref(), rest.iter().any(|a| a == "--json"))
        }
        Some("rebuild") => {
            let Some(ws) = ws_dir else { return 4 };
            let (due, all, stale) = (rest.iter().any(|a| a == "--due"), rest.iter().any(|a| a == "--all"), rest.iter().any(|a| a == "--stale-writer"));
            match (pos.as_slice(), due, all, stale) {
                ([slug], false, false, false) => rebuild(home, ws, Target::Slug(slug)),
                ([], true, false, false) => rebuild(home, ws, Target::Due),
                ([], false, true, false) => rebuild(home, ws, Target::All),
                ([], false, false, true) => rebuild(home, ws, Target::StaleWriter),
                _ => {
                    eprintln!("usage: delphi pages rebuild <slug> | --due | --all | --stale-writer");
                    2
                }
            }
        }
        Some("history") if pos.len() == 1 => history(&lib, pos[0], rest.iter().any(|a| a == "--json")),
        Some("disputes") => disputes(&lib, home, ws_dir, rest, &pos, note.as_deref()),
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

    /// A daemon with a page cache, for `delphi pages search` (`specs/146` AC-A6-2): `pages.search` serves the cached page, `pages.refresh`
    /// replaces it unless it is refused, and every method asked is recorded.
    struct FakeDaemon {
        cache: std::collections::BTreeMap<String, String>,
        asked: Vec<(String, serde_json::Value)>,
        refuse_refresh: bool,
    }

    impl FakeDaemon {
        fn with(query: &str, page: &str, refuse_refresh: bool) -> FakeDaemon {
            FakeDaemon { cache: [(query.to_string(), page.to_string())].into(), asked: Vec::new(), refuse_refresh }
        }

        fn call(&mut self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
            self.asked.push((method.to_string(), params.clone()));
            let q = params["query"].as_str().unwrap_or("").to_string();
            match method {
                "pages.search" => Ok(json!({"markdown": self.cache.get(&q).cloned().unwrap_or_default(), "path": "p.md", "outcome": "pass", "cached": true, "notes": []})),
                "pages.refresh" if self.refuse_refresh => Err("the daily budget for pages is spent".into()),
                "pages.refresh" => {
                    self.cache.insert(q.clone(), format!("# {q} (fresh)\n"));
                    Ok(json!({"markdown": self.cache[&q], "path": "p.md", "outcome": "pass", "cached": false, "notes": []}))
                }
                _ => Err("unknown method".into()),
            }
        }
    }

    /// Review t_0009 P2 item 5: a refresh is labelled "refreshed" only on an explicit `cached: false` for a page that is not the
    /// claims-only fallback; a missing `cached`, a `cached` that is not a boolean, a missing outcome or a claims-only page never is.
    #[test]
    fn spec_146_ac_a6_2_refreshed_is_said_only_on_the_daemons_explicit_word() {
        let label = |v: serde_json::Value| {
            let (_, _, err) = answer_lines(&Ok(v), true);
            err.last().unwrap().clone()
        };
        for o in STORED_PAGE_OUTCOMES {
            assert!(label(json!({"path": "p", "outcome": o, "cached": false, "markdown": "m"})).ends_with(" · refreshed"), "{o}");
        }
        for v in [
            json!({"path": "p", "outcome": "pass", "markdown": "m"}),
            json!({"path": "p", "outcome": "pass", "cached": "false", "markdown": "m"}),
            json!({"path": "p", "outcome": "pass", "cached": 0, "markdown": "m"}),
            json!({"path": "p", "cached": false, "markdown": "m"}),
            json!({"path": "p", "outcome": "claims_only", "cached": false, "markdown": "m"}),
            json!({"path": "p", "outcome": "rewritten", "cached": false, "markdown": "m"}),
            json!({"path": "p", "outcome": "seed", "cached": false, "markdown": "m"}),
            json!({"path": "p", "outcome": "pass", "cached": true, "markdown": "m"}),
        ] {
            let l = label(v.clone());
            assert!(!l.ends_with(" · refreshed") && l.contains("not"), "{v}: {l}");
        }
    }

    #[test]
    fn spec_146_ac_a6_2_refresh_asks_pages_refresh_for_the_query_and_never_pages_search() {
        let mut d = FakeDaemon::with("q", "# q (cached)\n", false);
        let r = ask_page(&mut |m, p| d.call(m, p), "q", None, true);
        assert_eq!(d.asked.iter().map(|(m, p)| (m.as_str(), p["query"].as_str())).collect::<Vec<_>>(), vec![("pages.refresh", Some("q"))]);
        let (code, page, err) = answer_lines(&r, true);
        assert_eq!((code, page.as_deref()), (0, Some("# q (fresh)\n")));
        assert!(err.last().unwrap().ends_with(" · refreshed"), "{err:?}");
    }

    #[test]
    fn spec_146_ac_a6_2_without_the_flag_the_cached_page_is_served() {
        let mut d = FakeDaemon::with("q", "# q (cached)\n", false);
        let r = ask_page(&mut |m, p| d.call(m, p), "q", Some(false), false);
        assert_eq!(d.asked.len(), 1);
        assert_eq!((d.asked[0].0.as_str(), &d.asked[0].1), ("pages.search", &json!({"query": "q", "external": false})));
        let (code, page, err) = answer_lines(&r, false);
        assert_eq!((code, page.as_deref()), (0, Some("# q (cached)\n")));
        assert!(err.last().unwrap().ends_with(" · cached") && !err.iter().any(|l| l.contains("refreshed")), "{err:?}");
    }

    #[test]
    fn spec_146_ac_a6_2_a_refused_refresh_leaves_the_cache_and_never_says_refreshed() {
        let mut d = FakeDaemon::with("q", "# q (cached)\n", true);
        let r = ask_page(&mut |m, p| d.call(m, p), "q", None, true);
        assert_eq!(d.cache["q"], "# q (cached)\n", "the cache is as it was");
        let (code, page, err) = answer_lines(&r, true);
        assert_eq!((code, page), (1, None), "no page is shown for a refused refresh");
        let all = err.join("\n");
        assert!(all.contains("not refreshed") && all.contains("budget") && !all.replace("not refreshed", "").contains("refreshed"), "{all}");
        // A page the daemon still served from its cache is never labelled refreshed either.
        let cached = Ok(json!({"markdown": "# q (cached)\n", "path": "p.md", "outcome": "pass", "cached": true}));
        let (_, _, err) = answer_lines(&cached, true);
        assert!(err.last().unwrap().ends_with("cached (not refreshed)"), "{err:?}");
    }

    /// A held source written as the library keeps one (`specs/142` §2.5 item 2): its record with the `text_held` mark and its text.
    pub(crate) fn held_source(home: &Path, id: &str, text: &str) {
        let dir = home.join("library/sources").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("meta.json"), json!({"type": "webpage", "title": "Held", "licence": "unknown", "capture_level": "full", "text_held": true, "status": "not validated"}).to_string()).unwrap();
        std::fs::write(dir.join("source.md"), text).unwrap();
    }

    /// `specs/142` AC-9, a page printed: a page that carries 400 characters of a held source no record of it names is not printed, and
    /// nothing reaches the output; a page that quotes 200 characters of it is printed whole.
    #[test]
    fn a_page_that_carries_a_held_source_past_the_bound_is_not_printed() {
        let home = tempfile::tempdir().unwrap();
        let text: String = (0..300).map(|i| format!("Held sentence {i:03} runs on and on. ")).collect();
        held_source(home.path(), "held-a", &text);
        let long = format!("# Tides\n\nA note copied this: {}\n", text.chars().skip(50).take(400).collect::<String>());
        let mut out = Vec::new();
        let err = emit(home.path(), &long, &mut out).unwrap_err();
        assert!(err.contains("s-held-a") && out.is_empty(), "{err}");
        let short = format!("# Tides\n\nA short quote: {}\n", text.chars().skip(50).take(200).collect::<String>());
        emit(home.path(), &short, &mut out).unwrap();
        assert_eq!(out, short.as_bytes());
    }

    /// `specs/141` §2.4, the page-export row at `delphi pages` printed to a file or a pipe: a page that carries a run of a private
    /// source's kept text is `library_private` and is not written out, whatever the operator answers; a page of its own words is.
    #[test]
    fn a_page_printed_to_a_file_follows_the_page_export_row() {
        let home = tempfile::tempdir().unwrap();
        let text: String = (0..60).map(|i| format!("Private sentence {i:03} of the harbour log. ")).collect();
        let dir = home.path().join("library/sources/priv-a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("meta.json"), json!({"type": "note", "title": "Log", "licence": "private", "private": true, "capture_level": "full", "status": "not validated"}).to_string()).unwrap();
        std::fs::write(dir.join("source.md"), &text).unwrap();
        let copied = format!("# Harbour\n\n{}\n", text.chars().take(400).collect::<String>());
        assert!(!to_file(home.path(), None, &copied, delphi_engine::egress::Confirm::Terminal(&mut |_| true)), "a private source's text is refused");
        assert!(to_file(home.path(), None, "# Harbour\n\nWords of our own.\n", delphi_engine::egress::Confirm::Nobody), "an unlabelled page is written out");
    }

    fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(tree(&p));
            } else {
                out.push((p.display().to_string(), std::fs::read(&p).unwrap_or_default()));
            }
        }
        out.sort();
        out
    }

    /// `specs/139` AC-17: `delphi pages seeds --count` counts each topic's spans by row and writes nothing.
    #[test]
    fn pages_seeds_count_counts_by_row_and_writes_nothing() {
        use delphi_engine::research_record::{Asker, Begin, Topic};
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        std::fs::create_dir_all(ws.join("local")).unwrap();
        let t = Topic::begin(&ws, &Begin { question: "Why do tides lag?", asked_by: Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: "r-1" }).unwrap();
        t.finish("r-1", "done", Some(&json!({"answer": "Tides lag.\n\n## Why\n\nThe estuary is shallow.", "claims": []})), &[], None, 0).unwrap();
        let lib = Library::in_home(home.path());
        lib.topics_from_research(&ws, 1);
        lib.topic_create("Lighthouses", delphi_engine::library::topics::Origin::Operator, 1).unwrap();
        let before = tree(home.path());
        assert_eq!(cli(&["seeds".into(), "--count".into(), "--json".into()], home.path(), Some(&ws)), 0);
        assert_eq!(cli(&["seeds".into(), "--count".into()], home.path(), Some(&ws)), 0);
        assert_eq!(tree(home.path()), before, "the count writes nothing");
        assert_eq!(cli(&["seeds".into()], home.path(), Some(&ws)), 2, "only the count exists");
        let seed = delphi_engine::topic_seed::assemble(&lib, home.path(), &ws, &lib.topic_side("do-tides-lag").unwrap(), &delphi_engine::topic_seed::Assemble { identifiers: &[], search: true });
        let line = delphi_engine::topic_seed::count_json("do-tides-lag", &seed);
        assert_eq!((line["rows"][0]["kept"].clone(), line["spans"].clone()), (json!(2), json!(2)));
    }

    /// `specs/139` AC-9: on three unbuilt topics and one built, `pages retitle` prints and writes nothing; `--apply` gives each unbuilt
    /// topic its new slug, and the built one its title only; a second run changes nothing; two topics that would take one slug are a
    /// collision, and `--apply` leaves them as they are.
    #[test]
    fn pages_retitle_prints_first_applies_only_with_apply_and_refuses_a_collision() {
        use delphi_engine::library::topics::Origin;
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        std::fs::create_dir_all(&ws).unwrap();
        let lib = Library::in_home(home.path());
        for q in ["What is Web Bot Auth?", "How do tides turn?", "Why is the sky blue?", "How does lamp oil burn?"] {
            lib.topic_create(q, Origin::Research(format!("t-{}", q.len())), 1).unwrap();
        }
        let built = lib.root().join("pages/how-does-lamp-oil-burn.json");
        let mut side: serde_json::Value = serde_json::from_slice(&std::fs::read(&built).unwrap()).unwrap();
        side["version"] = json!(1);
        side["built"] = json!(1);
        side["outcome"] = json!("pass");
        std::fs::write(&built, serde_json::to_vec(&side).unwrap()).unwrap();
        let before = tree(home.path());
        assert_eq!(cli(&["retitle".into()], home.path(), Some(&ws)), 0);
        let plan = lib.topic_retitle(&ws, false);
        assert_eq!(tree(home.path()), before, "without --apply nothing is written");
        let moves: Vec<(&str, &str, &str)> = plan.iter().map(|p| (p.slug.as_str(), p.new_slug.as_str(), p.new_title.as_str())).collect();
        assert_eq!(moves, [("how-do-tides-turn", "tides-turn", "Tides turn"), ("how-does-lamp-oil-burn", "how-does-lamp-oil-burn", "Lamp oil burn"), ("what-is-web-bot-auth", "web-bot-auth", "Web Bot Auth"), ("why-is-the-sky-blue", "the-sky-blue", "The sky blue")]);
        assert!(plan.iter().all(|p| !p.collision));

        assert_eq!(cli(&["retitle".into(), "--apply".into()], home.path(), Some(&ws)), 0);
        let slugs: Vec<String> = lib.topic_pages(&delphi_engine::library::topics::DueCtx { ws: None, now: 2, index: false }).into_iter().map(|t| format!("{}={}", t.slug, t.title)).collect();
        assert_eq!(slugs, ["how-does-lamp-oil-burn=Lamp oil burn", "the-sky-blue=The sky blue", "tides-turn=Tides turn", "web-bot-auth=Web Bot Auth"]);
        assert_eq!(lib.topic_side("web-bot-auth").unwrap()["query"], "What is Web Bot Auth?", "the question stays the query");
        let after = tree(home.path());
        assert!(lib.topic_retitle(&ws, true).is_empty(), "a second run changes nothing");
        assert_eq!(tree(home.path()), after);

        lib.topic_create("What is tide power?", Origin::Research("t-a".into()), 1).unwrap();
        lib.topic_create("Is tide power?", Origin::Research("t-b".into()), 1).unwrap();
        let clash = lib.topic_retitle(&ws, false);
        assert_eq!(clash.iter().filter(|p| p.collision && p.new_slug == "tide-power").count(), 2, "{clash:?}");
        assert_eq!(cli(&["retitle".into(), "--apply".into()], home.path(), Some(&ws)), 1, "a collision is refused");
        assert!(lib.topic_side("what-is-tide-power").is_some() && lib.topic_side("is-tide-power").is_some() && lib.topic_side("tide-power").is_none());
    }

    /// The operator's ruling of 2026-11-26: a re-slugged topic's old slug is an alias, so `pages topic <old slug>` finds it.
    #[test]
    fn pages_topic_finds_a_renamed_topic_by_its_old_slug() {
        use delphi_engine::library::topics::Origin;
        let home = tempfile::tempdir().unwrap();
        let lib = Library::in_home(home.path());
        lib.topic_create("How do tides turn?", Origin::Research("t-1".into()), 1).unwrap();
        assert_eq!(lib.topic_rename("how-do-tides-turn", "Tidal turning").unwrap().slug, "tidal-turning");
        assert_eq!(cli(&["topic".into(), "tidal-turning".into()], home.path(), None), 0);
        assert_eq!(cli(&["topic".into(), "how-do-tides-turn".into()], home.path(), None), 0, "the old slug is an alias");
        assert_eq!(cli(&["topic".into(), "no-such-topic".into()], home.path(), None), 1);
    }

    /// `specs/141` §2.4, the page-export row at `delphi pages topic` (plain, `--json` and `--version`) printed to a file or a pipe: a
    /// topic page that carries a run of a private source's kept text is refused exactly as `pages show` refuses it, and nothing is
    /// written; an unlabelled page is written out as `pages show` writes it. Before this, `pages topic` printed with no check at all.
    #[test]
    fn spec_141_pages_topic_refuses_or_labels_a_page_exactly_as_pages_show_does() {
        use delphi_engine::egress::Confirm;
        use delphi_engine::library::topics::Origin;
        let home = tempfile::tempdir().unwrap();
        let text: String = (0..60).map(|i| format!("Private sentence {i:03} of the harbour log. ")).collect();
        let dir = home.path().join("library/sources/priv-a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("meta.json"), json!({"type": "note", "title": "Log", "licence": "private", "private": true, "capture_level": "full", "status": "not validated"}).to_string()).unwrap();
        std::fs::write(dir.join("source.md"), &text).unwrap();
        let lib = Library::in_home(home.path());
        lib.topic_create("Harbour", Origin::Operator, 1).unwrap();
        let page = home.path().join("library/pages/harbour.md");
        assert!(home.path().join("library/pages/harbour.json").exists(), "the topic lives where the test writes its page");
        let private = format!("# Harbour\n\n{}\n", text.chars().take(400).collect::<String>());
        let own = "# Harbour\n\nWords of our own.\n".to_string();
        // The check `pages show` makes on a page printed to a file, with no person to ask.
        let show = |md: &str| printable_to(home.path(), None, md, false, Confirm::Nobody);
        for (md, leaves) in [(&private, false), (&own, true)] {
            std::fs::write(&page, md).unwrap();
            assert_eq!(show(md), leaves, "pages show's own verdict on this page");
            for as_json in [false, true] {
                let mut out = Vec::new();
                let code = topic(&lib, None, "harbour", None, as_json, &mut out, &mut |m| show(m));
                assert_eq!(code == 0, leaves, "pages topic (json: {as_json}) decides as pages show does");
                if leaves {
                    assert!(String::from_utf8(out).unwrap().contains("Words of our own."), "an unlabelled page is written whole");
                } else {
                    assert!(out.is_empty(), "nothing of a refused page is written (json: {as_json})");
                }
            }
        }
        // `--version` reads an earlier version's file and meets the same check: a private earlier version is refused, plain or JSON.
        let versions = home.path().join("library/pages/versions/harbour");
        std::fs::create_dir_all(&versions).unwrap();
        std::fs::write(versions.join("20261201T120000Z.md"), &private).unwrap();
        for as_json in [false, true] {
            let mut out = Vec::new();
            assert_eq!(topic(&lib, None, "harbour", Some("20261201T120000Z"), as_json, &mut out, &mut |m| show(m)), 1, "a private earlier version is refused");
            assert!(out.is_empty());
        }
        let mut out = Vec::new();
        assert_eq!(topic(&lib, None, "harbour", Some("not-a-stamp"), false, &mut out, &mut |m| show(m)), 1, "an unknown version is not found");
        assert!(out.is_empty());
    }

    /// AC-A2: `replay-failed` prints each replayed draft's new outcome, its reasons, the skipped and the count.
    #[test]
    fn pages_replay_failed_prints_each_new_outcome() {
        let v = json!({"drafts": 3, "material": "judged now", "stopped": null,
            "replayed": [
                {"at": "2026-11-27T10:00:00Z", "topic": "Harbour tides", "attempt": 1, "outcome": "would pass", "reasons": [], "dropped_uncited": 1, "figures_left_out": 0},
                {"at": "2026-11-27T11:00:00Z", "topic": "Harbour tides", "attempt": 2, "outcome": "would fail", "reasons": ["a statement with no citation: unit 3 (table row): | Wall | twice |"], "dropped_uncited": 0, "figures_left_out": 1}
            ],
            "skipped": [{"at": "2026-11-27T12:00:00Z", "topic": "What is a tide", "attempt": 1, "skipped": "a search page's draft"}]});
        let l = super::replay_lines(&v);
        assert_eq!(l[0], "2026-11-27T10:00:00 Harbour tides (attempt 1): would pass · dropped_uncited 1");
        assert_eq!(l[1], "2026-11-27T11:00:00 Harbour tides (attempt 2): would fail · dropped_uncited 0 · 1 figure block(s) left out");
        assert_eq!(l[2], "  a statement with no citation: unit 3 (table row): | Wall | twice |");
        assert!(l[3].contains("skipped: a search page's draft"));
        assert_eq!(l.last().unwrap(), "1 of 2 replayed drafts would pass (3 logged); judged now");
    }

    /// `specs/139` §11 item 1: `pages history` prints each version with its marks by class, repointed citations, spot-check line and
    /// tokens; a version without marks says so. A topic not there is exit 1; the disputes queue of an empty library is empty.
    #[test]
    fn pages_history_prints_the_versions_with_their_marks() {
        let rows = vec![
            json!({"version": "current", "number": 2, "date": "2026-11-29", "outcome": "pass", "tokens": 1244, "citations_repointed": 1, "spot_check": "spot-checked: 3 of 6 supported, 1 repaired, 1 unchecked, 1 failed verification",
                "marks": {"supported": 3, "supported_repaired": 1, "unchecked": 1, "citation_needed": 0, "failed_verification": 1, "contested": 0}}),
            json!({"version": "20261128T120000Z", "number": 1, "date": "2026-11-28", "outcome": "seed", "tokens": null, "marks": null}),
        ];
        let l = super::history_lines(&rows);
        assert_eq!(l[0], "current  version 2, 2026-11-29, pass, 1244 tokens");
        assert_eq!(l[1], "  supported 3, supported (repaired) 1, unchecked 1, citation needed 0, failed verification 1; 1 citations repointed; spot-checked: 3 of 6 supported, 1 repaired, 1 unchecked, 1 failed verification");
        assert_eq!(l[2], "20261128T120000Z  version 1, 2026-11-28, seed");
        assert!(l[3].contains("no marks"));
        let home = tempfile::tempdir().unwrap();
        assert_eq!(cli(&["history".into(), "no-such-topic".into()], home.path(), None), 1);
        assert_eq!(cli(&["disputes".into(), "--json".into()], home.path(), None), 0);
        assert_eq!(cli(&["disputes".into(), "resolve".into(), "t".into(), "1".into()], home.path(), None), 2, "an answer is needed");
    }

    #[test]
    fn pages_expand_usage_on_missing_args() {
        let d = tempfile::tempdir().unwrap();
        let code = cli(&["expand".to_string()], d.path(), None);
        assert_eq!(code, 2);
    }
}
