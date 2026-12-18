//! `delphi sources add|list|show|purge` (`specs/055` §3): the central library's sources layer, per install.
//!
//! The operator's command. Inside an agent seat `add` and `purge` are refused: an agent cannot set a licence, raise a
//! capture level or delete a capture (§10). Capture goes through the V2a fetcher in `delphi-engine`; this file only
//! reads arguments and prints.

use delphi_engine::fact_fetch::FetchPolicy;
use delphi_engine::library::bib::{self, Format};
use delphi_engine::library::excerpts::ExcerptOpts;
use delphi_engine::library::{AddOpts, ArchiveConfig, ArchiveOutcome, Budgets, Level, Library, Outcome, Recheck, Stored};
use serde_json::Value;
use std::path::Path;

const USAGE: &str = "usage:
  delphi sources add <url | file | doi> [--level full|excerpts|pointer] [--licence <id>] [--private]
    [--title <t>] [--rights-holder <name>] [--attribution <text>] [--max-text-mib <n>] [--max-source-mib <n>] [--home <dir>]
  delphi sources list [--json] [--home <dir>]
  delphi sources show <id> [--json] [--offline] [--home <dir>]
  delphi sources history <id> [--json] [--home <dir>]
  delphi sources verify [<id>] [--json] [--home <dir>]
  delphi sources reextract <id> | --all [--apply] [--json] [--home <dir>]
  delphi sources capture <file.json> [--dry-run] [--json] [--home <dir>]
  delphi sources lint [<id>] [--json] [--home <dir>]
  delphi sources archive <id | url> [--licence <id>] [--title <t>] [--level full|excerpts|pointer] [--workspace <name>] [--home <dir>]
  delphi sources excerpt add <id> --locator <where> --purpose <why> (--text <passage> | --file <file>) [--prefix <t>] [--suffix <t>]
    [--work-bytes <n>] [--home <dir>]
  delphi sources excerpt list <id> [--json] [--home <dir>]
  delphi sources bib [<id>...] [--format apa|mla|chicago|plain|csl-json|bibtex] [--home <dir>]
  delphi sources purge <id> [--home <dir>]
  delphi sources cache list [--json] | purge [<id>...] [--older-than <days>] [--home <dir>]
  delphi sources pin|unpin <id> [--home <dir>]   (also `sources cache pin|unpin <id>`)
  delphi sources private list [--json] [--home <dir>]
  delphi sources private purge [--older-than <days>] [--home <dir>]
  delphi sources trust <host> --kind <kind> | reject <host> | untrust <host> | unblock <host> [--home <dir>]
  delphi sources hosts [--workspace <name>] [--home <dir>]";

/// A line for a terminal: external titles never carry control characters into it.
fn clean(s: &str, n: usize) -> String {
    let one: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if one.chars().count() > n { format!("{}…", one.chars().take(n - 1).collect::<String>()) } else { one }
}

fn value_of(args: &[String], name: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args.get(i + 1).filter(|v| !v.starts_with("--")).cloned().map(Some).ok_or_else(|| format!("{} needs a value", name)),
    }
}

fn mib(args: &[String], name: &str) -> Result<Option<u64>, String> {
    value_of(args, name)?.map(|v| v.parse::<u64>().ok().filter(|n| *n > 0).map(|n| n * 1024 * 1024).ok_or_else(|| format!("{} must be a whole number of MiB", name))).transpose()
}

/// The words that are not flags or flag values.
fn positional(args: &[String]) -> Vec<&String> {
    const WITH_VALUE: [&str; 18] = ["--older-than", "--level", "--licence", "--title", "--rights-holder", "--attribution", "--max-text-mib", "--max-source-mib", "--home", "--workspace", "--locator", "--purpose", "--text", "--file", "--prefix", "--suffix", "--work-bytes", "--format"];
    args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && (*i == 0 || !WITH_VALUE.contains(&args[*i - 1].as_str()))).map(|(_, a)| a).collect()
}

fn parse_opts(args: &[String]) -> Result<AddOpts, String> {
    let level = match value_of(args, "--level")? {
        None => None,
        Some(l) => Some(Level::parse(&l).ok_or("--level must be full, excerpts or pointer")?),
    };
    Ok(AddOpts {
        licence: value_of(args, "--licence")?,
        level,
        private: args.iter().any(|a| a == "--private"),
        title: value_of(args, "--title")?,
        rights_holder: value_of(args, "--rights-holder")?,
        attribution_text: value_of(args, "--attribution")?,
        doi: None,
        raise_text: mib(args, "--max-text-mib")?,
        raise_source: mib(args, "--max-source-mib")?,
        by_operator: true,
        ..Default::default()
    })
}

fn report(s: &Stored) {
    let what = match &s.outcome {
        Outcome::Added => "captured".to_string(),
        Outcome::NewVersion(n) => format!("captured as version {} (the earlier one is kept under versions/)", n),
        Outcome::Unchanged => "unchanged (last_checked updated)".to_string(),
        Outcome::KeptRicher => "not changed".to_string(),
    };
    println!("{} {} at level {} (not validated)", s.id, what, s.level.as_str());
    for n in &s.notes {
        println!("  note: {}", n);
    }
}

/// A source's summary for `show`: `written` with its text, model and date; `pending`; or `none` (nothing to summarise yet).
fn summary_view(lib: &Library, id: &str) -> Value {
    use delphi_engine::source_summary as ss;
    if ss::is_pending(lib, id) {
        return serde_json::json!({"state": "pending"});
    }
    match (ss::summary_of(lib, id), ss::summary_text(lib, id)) {
        (Some(w), Some(text)) => serde_json::json!({"state": "written", "model": w.model, "family": w.family, "text_sha256": w.text_sha256, "at": w.at, "tokens": w.tokens, "text": text, "shown": ss::SHOWN}),
        _ => serde_json::json!({"state": "none"}),
    }
}

pub fn cli(args: &[String], home: &Path) -> i32 {
    // `specs/098` §22.1 item 2: `delphi sources` refreshes the last-good snapshot when it sees a clean parse of the operator's list.
    let _ = delphi_engine::operator_sources::standing(home);
    let lib = Library::in_home(home);
    let rest = &args[args.len().min(1)..];
    match args.first().map(String::as_str) {
        Some("add") => add(&lib, rest),
        Some("list") => list(&lib, rest),
        Some("show") => show(&lib, rest, home),
        Some("archive") => archive(&lib, rest, home),
        Some("purge") => purge(&lib, rest),
        Some("private") => private(&lib, rest),
        Some("cache") => cache(&lib, rest),
        Some(w @ ("pin" | "unpin")) => pin(&lib, w, rest),
        Some("reextract") => reextract(&lib, rest),
        Some("history") => history(&lib, rest),
        Some("verify") => verify(&lib, rest),
        Some("capture") => capture(rest, home),
        Some("lint") => lint(rest, home),
        Some("excerpt") => excerpt(&lib, rest),
        Some("bib") => bibliography(&lib, rest),
        Some("acquire") => crate::sources_acquire_cmd::acquire(home, rest),
        Some("reading-list") => crate::sources_acquire_cmd::reading_list(home, rest),
        Some(w @ ("trust" | "reject" | "untrust" | "unblock")) => crate::sources_trust_cmd::cli(w, rest, home),
        Some("hosts") => hosts(rest, home),
        _ => {
            eprintln!("{}", USAGE);
            2
        }
    }
}

/// The lines of `delphi sources hosts`: your own list's entries, then each org bundle's (`specs/098` §20.10 D2), as the composed list
/// decides them. Hosts are printed only when ASCII.
pub fn hosts_lines(ws: &Path, home: &Path) -> Result<Vec<String>, String> {
    let list = delphi_engine::research_setup::lists(ws, home)?;
    let own = std::fs::read_to_string(delphi_engine::operator_sources::file(home)).ok();
    let own = delphi_adapter::research::trusted::TrustedList::parse("", own.as_deref()).map_err(|e| format!("your own list does not parse: {e}"))?;
    let safe = |h: &str| h.is_ascii() && !h.chars().any(|c| c.is_ascii_control());
    let mut out = Vec::new();
    for h in own.blocked_hosts().into_iter().filter(|h| safe(h)) {
        out.push(format!("{h}  blocked · by you"));
    }
    for s in own.sources().filter(|s| safe(&s.host)) {
        out.push(format!("{}  trusted · by you", s.host.trim()));
    }
    for (host, org, block) in list.org_entries().into_iter().filter(|(h, o, _)| safe(h) && safe(o)) {
        let line = if block {
            match list.blocked_by_org(host) {
                Some(_) => format!("{host}  blocked · by {org}"),
                None => format!("{host}  blocked by {org}, overridden by your own list"),
            }
        } else {
            match list.vouched_by(host) {
                Some(by) if by == org => format!("{host}  trusted · vouched by {org}"),
                _ => format!("{host}  vouched by {org}, decided by your own list or another entry"),
            }
        };
        out.push(line);
    }
    Ok(out)
}

fn hosts(rest: &[String], home: &Path) -> i32 {
    let named = rest.iter().position(|a| a == "--workspace").and_then(|i| rest.get(i + 1)).cloned();
    let Some(ws) = crate::bundle_cmd::label_workspace(home, named) else {
        eprintln!("delphi sources hosts: no workspace");
        return 2;
    };
    match hosts_lines(&ws, home) {
        Ok(lines) if lines.is_empty() => {
            println!("no hosts on your own list or in an org bundle; the shipped list applies");
            0
        }
        Ok(lines) => {
            for l in lines {
                println!("{l}");
            }
            0
        }
        Err(e) => {
            eprintln!("delphi sources hosts: {e}");
            1
        }
    }
}

fn operator_only(cmd: &str) -> bool {
    if crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi sources {}: refused; the library's licences, capture levels and deletions are the operator's and this process was started by an agent seat", cmd);
        return false;
    }
    true
}

fn add(lib: &Library, args: &[String]) -> i32 {
    if !operator_only("add") {
        return 2;
    }
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("delphi sources add: {}\n{}", e, USAGE);
            return 2;
        }
    };
    let pos = positional(args);
    let [target] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    let budgets = Budgets::default();
    let result = if target.starts_with("http://") || target.starts_with("https://") {
        capture_url(lib, target, &opts, &budgets)
    } else if target.starts_with("10.") && target.contains('/') {
        capture_url(lib, &format!("https://doi.org/{}", target), &AddOpts { doi: Some(target.to_string()), ..opts }, &budgets)
    } else if Path::new(target).is_file() {
        lib.add_file(Path::new(target), &opts, &budgets)
    } else {
        eprintln!("delphi sources add: `{}` is not an https URL, a DOI or a file", clean(target, 80));
        return 2;
    };
    match result {
        Ok(s) => {
            report(&s);
            0
        }
        Err(e) => {
            eprintln!("delphi sources add: {}", clean(&e, 300));
            1
        }
    }
}

fn capture_url(lib: &Library, url: &str, opts: &AddOpts, budgets: &Budgets) -> Result<Stored, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(lib.add_url(&FetchPolicy::default(), url, opts, budgets))
}

fn list(lib: &Library, args: &[String]) -> i32 {
    let all = lib.list();
    if args.iter().any(|a| a == "--json") {
        let v: Vec<Value> = all.iter().map(|(id, m)| serde_json::json!({"id": id, "meta": m})).collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    if all.is_empty() {
        println!("the library has no sources; `delphi sources add <url | file | doi>` adds one");
        return 0;
    }
    println!("{} source(s), {} KiB in the library", all.len(), lib.used_bytes() / 1024);
    for (id, m) in all {
        let s = |k: &str| m[k].as_str().unwrap_or("?").to_string();
        let private = if m["private"] == true { " private" } else { "" };
        let purged = if m["purged"].is_null() { "" } else { " purged" };
        println!("  {:<52} {:<9} {:<22} v{}{}{}  {}", id, s("capture_level"), clean(&s("licence"), 22), s("version"), private, purged, clean(&s("title"), 48));
    }
    0
}

/// `[research] archive_fallback` and `archive_endpoint` (`specs/101` §8) from the config.toml of the workspace named by `--workspace`,
/// `DELPHI_WORKSPACE`, or the default workspace; the defaults (off, the pinned endpoint) when there is none or it does not read.
fn archive_config(home: &Path, args: &[String]) -> ArchiveConfig {
    let name = value_of(args, "--workspace").ok().flatten().or_else(|| std::env::var("DELPHI_WORKSPACE").ok()).unwrap_or_else(|| crate::start::DEFAULT_WORKSPACE.to_string());
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) || name.starts_with('.') {
        return ArchiveConfig::default();
    }
    std::fs::read_to_string(home.join("workspaces").join(name).join("config.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()).map(|v| delphi_engine::boot::settings_from(&v).archive).unwrap_or_default()
}

/// `delphi sources archive <id | url>` (`specs/101` §5): look for a copy of a public page in a web archive and keep it as a labelled
/// version of the source. Read-only (nothing is ever saved to the archive). The operator's own act, so `archive_fallback` need not be on;
/// a private source, or an address that is not public, sends nothing.
fn archive(lib: &Library, args: &[String], home: &Path) -> i32 {
    if !operator_only("archive") {
        return 2;
    }
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("delphi sources archive: {}\n{}", e, USAGE);
            return 2;
        }
    };
    let pos = positional(args);
    let [target] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
    let (cfg, policy, budgets) = (archive_config(home, args), FetchPolicy::default(), Budgets::default());
    let outcome = if target.starts_with("http://") || target.starts_with("https://") {
        rt.block_on(lib.add_archived_url(&policy, &cfg, target, &opts, &budgets))
    } else {
        rt.block_on(lib.add_archived_copy(&policy, &cfg, target, &budgets, false))
    };
    println!("{}", outcome.line());
    match outcome {
        ArchiveOutcome::Captured { .. } | ArchiveOutcome::NotNeeded(_) => 0,
        ArchiveOutcome::NoCopy | ArchiveOutcome::Unavailable(_) => 1,
        ArchiveOutcome::Refused(_) => 2,
    }
}

fn show(lib: &Library, args: &[String], home: &Path) -> i32 {
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    if lib.read_meta(id).is_none() {
        eprintln!("delphi sources show: no source `{}`", clean(id, 80));
        return 1;
    }
    // opening a source is when the 30-day recheck runs (`specs/055` §3.5); its answer goes to stderr so --json stays clean
    let checked = if args.iter().any(|a| a == "--offline") {
        None
    } else {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build();
        rt.ok().and_then(|rt| rt.block_on(lib.recheck_on_open(&FetchPolicy::default(), id, &Budgets::default())).map_err(|e| eprintln!("recheck: {}", clean(&e, 200))).ok())
    };
    match checked {
        Some(Recheck::Unchanged) => eprintln!("rechecked: unchanged (last_checked updated)"),
        Some(Recheck::Changed(n)) => eprintln!("rechecked: the source changed; version {} stored, the earlier one is kept under versions/", n),
        Some(Recheck::Retired) => {
            eprintln!("rechecked: the source is gone; the last capture is kept and the source is marked retired");
            // `[research] archive_fallback` (`specs/101` §5, off by default): look for a copy, only for a public source with no readable text
            let cfg = archive_config(home, args);
            if cfg.enabled {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    eprintln!("{}", rt.block_on(lib.add_archived_copy(&FetchPolicy::default(), &cfg, id, &Budgets::default(), true)).line());
                }
            }
        }
        Some(Recheck::Offline) => eprintln!("recheck skipped: offline (nothing changed)"),
        Some(Recheck::CapReached) => eprintln!("recheck skipped: the daily cap on rechecks was reached"),
        Some(Recheck::Fresh) | Some(Recheck::NotApplicable(_)) | None => {}
    }
    let Some(m) = lib.read_meta(id) else { return 1 };
    // The operator opened it: a use, written to the ledger before this command ends (`specs/142` §2.4 item 2).
    lib.note_use(&[id.as_str()], delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or(0));
    lib.flush_uses();
    // `specs/142` §2.3 item 3: the anchors into this source that no longer resolve, each with its own quote, the version and date it
    // last resolved in, and why.
    let orphans = lib.orphans_of(id);
    // `specs/142` §2.6: the source's summary, as a model wrote it, or that it is pending.
    let summary = summary_view(lib, id);
    if args.iter().any(|a| a == "--json") {
        let mut m = m;
        if !orphans.is_empty() {
            m["orphans"] = Value::Array(orphans.iter().map(|o| o.to_json()).collect());
        }
        m["summary"] = summary;
        println!("{}", serde_json::to_string_pretty(&m).unwrap_or_default());
        return 0;
    }
    let dir = lib.source_dir(id);
    let size = |p: &str| std::fs::metadata(dir.join(p)).map(|m| m.len()).ok();
    println!("{}  {}", id, clean(m["title"].as_str().unwrap_or("?"), 100));
    for k in ["type", "licence", "rights_holder", "share_alike", "capture_level", "version", "retrieved", "last_checked", "canonical_url", "content_hash", "origin", "source_class", "status", "imported_from", "change_note", "retired", "purged"] {
        if !m[k].is_null() {
            let v = m[k].as_str().map(String::from).unwrap_or_else(|| m[k].to_string());
            println!("  {:<14} {}", k, clean(&v, 120));
        }
    }
    if m["private"] == true {
        println!("  private        yes: never leaves this install and is not indexed");
    }
    if let Some(n) = size("source.md") {
        println!("  text           {} bytes at {}", n, dir.join("source.md").display());
    }
    let kept = lib.excerpts(id);
    if !kept.is_empty() {
        let bytes: usize = kept.iter().map(|e| e["bytes"].as_u64().unwrap_or(0) as usize).sum();
        let contested = kept.iter().filter(|e| e["contested"] == true).count();
        println!("  excerpts       {} ({} bytes){}", kept.len(), bytes, if contested > 0 { format!(", {} contested", contested) } else { String::new() });
    }
    let r = lib.reliability_of_source(id);
    if r.claims > 0 {
        println!("  claims         {} ({} stood, {} contested, {} disproved)", r.claims, r.stood, r.contested, r.disproved);
    }
    if let Some(origin) = m["origin"].as_str() {
        let o = lib.reliability_of_origin(origin);
        if o.claims > 0 {
            println!("  origin {}  {} claims ({} stood, {} contested, {} disproved)", clean(origin, 40), o.claims, o.stood, o.contested, o.disproved);
        }
    }
    let versions = std::fs::read_dir(dir.join("versions")).map(|d| d.flatten().count()).unwrap_or(0);
    if versions > 0 {
        println!("  earlier versions: {}", versions);
    }
    if let Some(rec) = lib.capture_record(id) {
        let gone = if rec["purged"].is_string() { "; text purged" } else if rec["evicted"]["text"].is_string() { "; text evicted" } else if rec["evicted"]["raw"].is_string() { "; raw evicted" } else { "" };
        println!("  capture        by {}, text by {}{}, {} revisit(s){}", clean(rec["captured_by"].as_str().unwrap_or("?"), 60), clean(rec["extractor"]["name"].as_str().unwrap_or("?"), 40), rec["extractor"]["version"].as_str().map(|v| format!(" {}", clean(v, 10))).unwrap_or_default(), rec["revisits"].as_array().map_or(0, Vec::len) as u64 + rec["revisits_more"].as_u64().unwrap_or(0), gone);
    }
    // `specs/142` §2.2 items 3 and 5: text a host handed over is the host's word until the daemon reads the same text itself.
    match delphi_engine::library::capture::host_word(&m) {
        Some(w) => println!("  host capture   {}: counts for no corroboration{}", w, if w == delphi_engine::library::capture::CANNOT_CONFIRM { " (read privately, or of a kind Delphi never reads)" } else { " until Delphi reads the address and finds the same text" }),
        None if !m["confirmed_by_daemon"].is_null() => println!("  host capture   confirmed by the daemon on {}", clean(m["confirmed_by_daemon"].as_str().unwrap_or("?"), 30)),
        None => {}
    }
    match summary["state"].as_str() {
        Some("written") => {
            println!("  summary        by {} on {} ({})", clean(summary["model"].as_str().unwrap_or("?"), 60), clean(summary["at"].as_str().unwrap_or("?"), 30), delphi_engine::source_summary::SHOWN);
            for line in summary["text"].as_str().unwrap_or("").lines() {
                println!("    {}", clean(line, 200));
            }
        }
        Some("pending") => println!("  {}", delphi_engine::source_summary::PENDING),
        _ => {}
    }
    if let Some(c) = m["licence_claimed"].as_str() {
        println!("  licence claimed {} (the host's word; never changes what is kept or what may leave)", clean(c, 60));
    }
    if !orphans.is_empty() {
        println!("  orphans        {} anchor(s) that no longer resolve", orphans.len());
        for o in &orphans {
            let quote = if o.quote.is_empty() { "(the quote went with the capture)".to_string() } else { format!("\"{}\"", clean(&o.quote, 120)) };
            println!("    {}  last found in version {}{}: {}  ({})", quote, clean(&o.version, 10), if o.date.is_empty() { String::new() } else { format!(" of {}", clean(&o.date, 10)) }, o.reason(), clean(&o.claim, 40));
        }
    }
    0
}

/// Every kept capture, oldest first, with the change note and the claims anchored in it. Read only.
fn history(lib: &Library, args: &[String]) -> i32 {
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    let Some(h) = lib.history(id) else {
        eprintln!("delphi sources history: no source `{}`", clean(id, 80));
        return 1;
    };
    if args.iter().any(|a| a == "--json") {
        let v: Vec<Value> = h.iter().map(|e| e.to_json()).collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    for e in &h {
        let day = e.retrieved.as_deref().map(|r| clean(r.get(..10).unwrap_or(r), 10)).unwrap_or_else(|| "?".into());
        let size = e.bytes.map_or("no text".to_string(), |b| format!("{} bytes", b));
        println!("v{}{}  {}  {}  {} anchor(s)", e.version, if e.current { " (current)" } else { "" }, day, size, e.anchors);
        println!("    {}", clean(e.change_note.as_deref().unwrap_or(if e.version == 1 { "first capture" } else { "no change note" }), 200));
    }
    0
}

fn purge(lib: &Library, args: &[String]) -> i32 {
    if !operator_only("purge") {
        return 2;
    }
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    match lib.purge(id) {
        Ok(Some(n)) => {
            println!("{}: capture deleted ({} bytes); the citation and the content hash are kept", id, n);
            0
        }
        Ok(None) => {
            eprintln!("delphi sources purge: no source `{}`", clean(id, 80));
            1
        }
        Err(e) => {
            eprintln!("delphi sources purge: {}", e);
            1
        }
    }
}

/// `delphi sources verify [<id>]` (`specs/142` §2.1 item 6): hash again every kept `raw` and `source.md` and report each that is not
/// what its capture record states. It reads only. Exit 0 when every kept file matches, 1 when one differs or the source is unknown.
fn verify(lib: &Library, args: &[String]) -> i32 {
    let pos = positional(args);
    let id = match pos[..] {
        [] => None,
        [id] => Some(id.as_str()),
        _ => {
            eprintln!("{}", USAGE);
            return 2;
        }
    };
    if let Some(id) = id {
        if lib.read_meta(id).is_none() {
            eprintln!("delphi sources verify: no source `{}`", clean(id, 80));
            return 1;
        }
    }
    let v = lib.verify(id);
    if args.iter().any(|a| a == "--json") {
        let rows: Vec<Value> = v.differ.iter().map(|d| serde_json::json!({"id": d.id, "version": d.version, "file": d.file, "recorded": d.recorded, "found": d.found})).collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"checked": v.checked, "unrecorded": v.unrecorded, "differ": rows})).unwrap_or_default());
    } else {
        for d in &v.differ {
            println!("{} version {}: {} is not what was captured (recorded sha256 {}, found {})", d.id, d.version, d.file, d.recorded.get(..12).unwrap_or(&d.recorded), d.found.get(..12).unwrap_or(&d.found));
        }
        println!("{} capture(s) checked, {} differ; {} kept from before captures were recorded (nothing to compare with). Nothing was changed.", v.checked, v.differ.len(), v.unrecorded);
    }
    i32::from(!v.differ.is_empty())
}

/// `delphi sources capture <file.json> [--dry-run]` (`specs/142` §2.2 item 10): the operator hands the library sources as
/// `capture_source` takes them, through the same checks, and they are kept as `captured_by: operator`. A file named in an item is read
/// beneath the folder of the JSON file. With --dry-run nothing is written and each item shows the record it would be stored as.
fn capture(args: &[String], home: &Path) -> i32 {
    if !operator_only("capture") {
        return 2;
    }
    let pos = positional(args);
    let [file] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    let toml = std::fs::read_to_string(home.join("config.toml")).unwrap_or_default();
    let cap = delphi_adapter::config::Config::parse(&toml).map(|c| c.library.text_cache_max_mib).unwrap_or(1024);
    let dry = args.iter().any(|a| a == "--dry-run");
    match delphi_engine::host_capture::operator_call(home, Path::new(file), dry, delphi_adapter::config::UnknownLicence::read(&toml).as_str(), Some(cap.saturating_mul(1024 * 1024))) {
        Err(e) => {
            eprintln!("delphi sources capture: {}", clean(&e, 300));
            1
        }
        Ok(v) => {
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for item in v["sources"].as_array().into_iter().flatten() {
                    println!("{}  {}  {}{}", item["index"], item["outcome"].as_str().unwrap_or("?"), item["source_id"].as_str().unwrap_or("-"), item["why"].as_str().map(|w| format!(": {}", clean(w, 200))).unwrap_or_default());
                    for f in item["findings"].as_array().into_iter().flatten() {
                        println!("    {} {}: {} ({})", f["kind"].as_str().unwrap_or(""), clean(f["field"].as_str().unwrap_or(""), 40), clean(f["problem"].as_str().unwrap_or(""), 120), clean(f["fix"].as_str().unwrap_or(""), 120));
                    }
                }
                println!("{}", if dry { "dry run: nothing was written" } else { "kept as not validated" });
            }
            i32::from(v["sources"].as_array().into_iter().flatten().any(|i| i["outcome"] == "refused"))
        }
    }
}

/// `delphi sources lint [<id>]` (`specs/142` §2.2 item 10): the validation of `capture_source` run over stored records, listing what
/// normalising each again would change. It reads only; exit 1 when a record would change.
fn lint(args: &[String], home: &Path) -> i32 {
    let pos = positional(args);
    let id = match pos[..] {
        [] => None,
        [id] => Some(id.as_str()),
        _ => {
            eprintln!("{}", USAGE);
            return 2;
        }
    };
    let found = delphi_engine::host_capture::lint(home, id);
    if args.iter().any(|a| a == "--json") {
        let rows: Vec<Value> = found.iter().map(|(i, f)| serde_json::json!({"id": i, "findings": f.iter().map(|x| x.to_json()).collect::<Vec<_>>()})).collect();
        println!("{}", serde_json::to_string_pretty(&rows).unwrap_or_default());
    } else {
        for (i, f) in &found {
            println!("{}", i);
            for x in f {
                println!("    {}", clean(&delphi_engine::host_capture::finding_line(x), 240));
            }
        }
        println!("{} source(s) would change if normalised again. Nothing was changed.", found.len());
    }
    i32::from(!found.is_empty())
}

/// `delphi sources private list|purge` (`specs/119` §3 item 4): the text research kept privately under `[library] unknown_licence =
/// "private_text"`. `list` shows each source, its size and when it was last read or checked; `purge` removes the text (all of it, or what
/// is older than `--older-than` days) and keeps the pointer and the claims, whose anchors into it are marked `text_removed`. Sources the
/// operator flagged private by hand are not listed or touched. `purge` is refused inside an agent seat.
fn private(lib: &Library, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("list") => {
            let all = lib.private_texts();
            if args.iter().any(|a| a == "--json") {
                let rows: Vec<Value> = all.iter().map(|p| serde_json::json!({"id": p.id, "title": p.title, "bytes": p.bytes, "touched": p.touched})).collect();
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({"sources": rows, "bytes": all.iter().map(|p| p.bytes).sum::<u64>()})).unwrap_or_default());
                return 0;
            }
            if all.is_empty() {
                println!("No text is kept privately. ([library] unknown_licence = \"private_text\" keeps it; the default keeps quoted passages only.)");
                return 0;
            }
            for p in &all {
                println!("{}  {} bytes  {}  {}", p.id, p.bytes, p.touched.get(..10).unwrap_or(&p.touched), clean(&p.title, 70));
            }
            println!("{} source(s), {} bytes kept privately (never exported, never in a bundle; quoted at most 300 characters at a time)", all.len(), all.iter().map(|p| p.bytes).sum::<u64>());
            0
        }
        Some("purge") => {
            if !operator_only("private purge") {
                return 2;
            }
            let older = match value_of(args, "--older-than").map(|v| v.map(|d| d.parse::<u64>())) {
                Ok(None) => None,
                Ok(Some(Ok(d))) => Some(d),
                Ok(Some(Err(_))) | Err(_) => {
                    eprintln!("delphi sources private purge: --older-than takes a whole number of days\n{}", USAGE);
                    return 2;
                }
            };
            let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or(0);
            match lib.purge_private_text(older, now) {
                Ok(done) => {
                    for (id, n) in &done {
                        println!("{}: text removed ({} bytes); the pointer and its claims are kept, their anchors marked text_removed", id, n);
                    }
                    println!("{} source(s), {} bytes removed", done.len(), done.iter().map(|(_, n)| n).sum::<u64>());
                    0
                }
                Err(e) => {
                    eprintln!("delphi sources private purge: {}", e);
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

/// `delphi sources reextract <id> | --all [--apply] [--json]` (`specs/142` §2.1 item 5): make a source's text again from its kept `raw`
/// with the current extractor. It prints what would change and writes nothing; `--apply` keeps each changed text as a new version with
/// the same `raw`, and its anchors are found again by their quotes. A second run changes nothing. `--apply` is the operator's alone.
fn reextract(lib: &Library, args: &[String]) -> i32 {
    use delphi_engine::library::capture::Remade;
    let apply = args.iter().any(|a| a == "--apply");
    if apply && !operator_only("reextract --apply") {
        return 2;
    }
    let pos = positional(args);
    let all = args.iter().any(|a| a == "--all");
    let ids: Vec<String> = match (all, &pos[..]) {
        (true, []) => lib.list().into_iter().map(|(id, _)| id).collect(),
        (false, [id]) => vec![id.to_string()],
        _ => {
            eprintln!("delphi sources reextract: name one source or pass --all\n{}", USAGE);
            return 2;
        }
    };
    let done: Vec<_> = ids.iter().map(|id| lib.reextract(id, apply, &Budgets::default())).collect();
    if args.iter().any(|a| a == "--json") {
        let rows: Vec<Value> = done
            .iter()
            .map(|r| match &r.outcome {
                Remade::Same => serde_json::json!({"id": r.id, "outcome": "same"}),
                Remade::Changed { from, to, was, version } => serde_json::json!({"id": r.id, "outcome": if version.is_some() { "new_version" } else { "would_change" }, "from_text_sha256": from, "to_text_sha256": to, "made_by": was, "version": version}),
                Remade::Skipped(why) => serde_json::json!({"id": r.id, "outcome": "skipped", "why": why}),
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"applied": apply, "sources": rows})).unwrap_or_default());
    } else {
        for r in &done {
            match &r.outcome {
                Remade::Same => println!("{}: the same text; nothing to do", r.id),
                Remade::Changed { was, version: Some(v), .. } => println!("{}: made again (was {}): version {} with the same raw; its anchors were found again", r.id, was, v),
                Remade::Changed { was, .. } => println!("{}: the current extractor makes other text (was {}); --apply keeps it as a new version", r.id, was),
                Remade::Skipped(why) if !all => println!("{}: skipped: {}", clean(&r.id, 80), clean(why, 200)),
                Remade::Skipped(_) => {}
            }
        }
        let n = |f: fn(&Remade) -> bool| done.iter().filter(|r| f(&r.outcome)).count();
        let changed = n(|o| matches!(o, Remade::Changed { .. }));
        println!("{} source(s) checked: {} {}, {} the same, {} skipped.{}", done.len(), changed, if apply { "made again" } else { "would change" }, n(|o| *o == Remade::Same), n(|o| matches!(o, Remade::Skipped(_))), if apply || changed == 0 { "" } else { " Nothing was written." });
    }
    let failed = !all && matches!(done[0].outcome, Remade::Skipped(_));
    i32::from(failed)
}

/// `delphi sources pin|unpin <id>` (`specs/142` §2.4 item 4): a pinned source is never evicted from the text cache, whatever its last
/// use, and never purged by `cache purge`. The operator's alone: refused inside an agent seat.
fn pin(lib: &Library, word: &str, args: &[String]) -> i32 {
    if !operator_only(word) {
        return 2;
    }
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("delphi sources {}: name one source\n{}", word, USAGE);
        return 2;
    };
    match lib.set_pinned(id, word == "pin") {
        Ok(changed) => {
            let state = if word == "pin" { "pinned: never evicted from the text cache, never purged by `cache purge`" } else { "not pinned: it may be evicted when the text cache is full" };
            println!("{} {}{}", clean(id, 80), state, if changed { "" } else { " (it already was)" });
            0
        }
        Err(e) => {
            eprintln!("delphi sources {}: {}", word, clean(&e, 200));
            1
        }
    }
}

/// `delphi sources cache list|purge|pin|unpin` (`specs/142` §2.4 item 5): the text kept with no open licence (held text, a host's
/// captures, text research kept privately). `list` shows each capture's size, its last use and whether its `raw` is held; `purge`
/// removes the text and the `raw` and keeps the records, the excerpts and the claims (their anchors become orphans, `text purged`).
/// `delphi sources private list|purge` keeps its own narrower meaning (text kept under `private_text` only).
fn cache(lib: &Library, args: &[String]) -> i32 {
    let rest = &args[args.len().min(1)..];
    match args.first().map(String::as_str) {
        Some("list") => {
            let all = lib.cached();
            let day = |t: i64| delphi_core::time::format_unix_millis(t, 0).get(..10).unwrap_or("").to_string();
            if rest.iter().any(|a| a == "--json") {
                let rows: Vec<Value> = all.iter().map(|c| serde_json::json!({"id": c.id, "title": c.title, "bytes": c.bytes(), "raw_bytes": c.raw_bytes, "text_bytes": c.text_bytes, "raw_held": c.raw_bytes > 0, "last_use": c.last_use.map(day), "pinned": c.pinned, "kept_for_good": c.kept_for_good, "host_unconfirmed": c.host_unconfirmed})).collect();
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({"sources": rows, "bytes": all.iter().map(|c| c.bytes()).sum::<u64>()})).unwrap_or_default());
                return 0;
            }
            if all.is_empty() {
                println!("The text cache is empty: no held text, host capture or text kept privately.");
                return 0;
            }
            for c in &all {
                let last = c.last_use.map_or_else(|| "never used".to_string(), |t| format!("used {}", day(t)));
                let raw = if c.raw_bytes > 0 { "raw held" } else { "no raw" };
                let pin = if c.pinned { "  pinned" } else if c.kept_for_good { "  added by you" } else { "" };
                println!("{}  {} bytes  {}  {}{}  {}", c.id, c.bytes(), last, raw, pin, clean(&c.title, 60));
            }
            println!("{} source(s), {} bytes in the text cache, least recently used first", all.len(), all.iter().map(|c| c.bytes()).sum::<u64>());
            0
        }
        Some("purge") => {
            if !operator_only("cache purge") {
                return 2;
            }
            let older = match value_of(rest, "--older-than").map(|v| v.map(|d| d.parse::<u64>())) {
                Ok(None) => None,
                Ok(Some(Ok(d))) => Some(d),
                Ok(Some(Err(_))) | Err(_) => {
                    eprintln!("delphi sources cache purge: --older-than takes a whole number of days\n{}", USAGE);
                    return 2;
                }
            };
            let ids: Vec<String> = positional(rest).into_iter().cloned().collect();
            let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or(0);
            match lib.purge_cache(&ids, older, now) {
                Ok(done) => {
                    for (id, n) in &done.removed {
                        println!("{}: text and raw removed ({} bytes); its record, excerpts and claims are kept, their anchors marked text purged", id, n);
                    }
                    for (id, why) in &done.kept {
                        println!("{}: kept ({})", clean(id, 80), why);
                    }
                    println!("{} source(s), {} bytes removed", done.removed.len(), done.removed.iter().map(|(_, n)| n).sum::<u64>());
                    0
                }
                Err(e) => {
                    eprintln!("delphi sources cache purge: {}", clean(&e, 200));
                    1
                }
            }
        }
        Some(w @ ("pin" | "unpin")) => pin(lib, w, rest),
        _ => {
            eprintln!("{}", USAGE);
            2
        }
    }
}

fn excerpt(lib: &Library, args: &[String]) -> i32 {
    let rest = &args[args.len().min(1)..];
    match args.first().map(String::as_str) {
        Some("add") => excerpt_add(lib, rest),
        Some("list") => excerpt_list(lib, rest),
        _ => {
            eprintln!("{}", USAGE);
            2
        }
    }
}

fn excerpt_add(lib: &Library, args: &[String]) -> i32 {
    if !operator_only("excerpt add") {
        return 2;
    }
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    let parsed = (|| -> Result<(String, ExcerptOpts), String> {
        let text = match (value_of(args, "--text")?, value_of(args, "--file")?) {
            (Some(t), None) => t,
            (None, Some(f)) => {
                use std::io::Read;
                let mut s = String::new();
                // one byte past the limit is enough for the bound to refuse it
                std::fs::File::open(&f).and_then(|h| h.take(delphi_engine::library::excerpts::EXCERPT_MAX as u64 + 1).read_to_string(&mut s)).map_err(|e| format!("{}: {}", f, e))?;
                s
            }
            _ => return Err("give the passage with --text or --file".into()),
        };
        let work_bytes = value_of(args, "--work-bytes")?.map(|v| v.parse::<u64>().map_err(|_| "--work-bytes must be a whole number".to_string())).transpose()?;
        Ok((text, ExcerptOpts { locator: value_of(args, "--locator")?.unwrap_or_default(), purpose: value_of(args, "--purpose")?.unwrap_or_default(), prefix: value_of(args, "--prefix")?, suffix: value_of(args, "--suffix")?, work_bytes }))
    })();
    let (text, opts) = match parsed {
        Ok(p) => p,
        Err(e) => {
            eprintln!("delphi sources excerpt add: {}", e);
            return 2;
        }
    };
    match lib.add_excerpt(id, &text, &opts) {
        Ok(e) => {
            println!("{} kept excerpt {} ({} bytes) from {}", id, e["id"].as_str().unwrap_or("?"), e["bytes"], clean(&opts.locator, 60));
            0
        }
        Err(e) => {
            eprintln!("delphi sources excerpt add: {}", clean(&e, 400));
            1
        }
    }
}

fn excerpt_list(lib: &Library, args: &[String]) -> i32 {
    let pos = positional(args);
    let [id] = pos[..] else {
        eprintln!("{}", USAGE);
        return 2;
    };
    if lib.read_meta(id).is_none() {
        eprintln!("delphi sources excerpt list: no source `{}`", clean(id, 80));
        return 1;
    }
    let all = lib.excerpts(id);
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&all).unwrap_or_default());
        return 0;
    }
    if all.is_empty() {
        println!("{} has no excerpts", id);
    }
    for e in all {
        let contested = if e["contested"] == true { " contested" } else { "" };
        println!("  {:<4} {:<24} {:>5} bytes{}  {}", e["id"].as_str().unwrap_or("?"), clean(e["locator"].as_str().unwrap_or("?"), 24), e["bytes"], contested, clean(e["purpose"].as_str().unwrap_or(""), 60));
    }
    0
}

fn bibliography(lib: &Library, args: &[String]) -> i32 {
    if !operator_only("bib") {
        return 2;
    }
    let format = match value_of(args, "--format") {
        Ok(f) => match f.as_deref().map_or(Some(Format::Apa), Format::parse) {
            Some(f) => f,
            None => {
                eprintln!("delphi sources bib: --format must be apa, mla, chicago, plain, csl-json or bibtex");
                return 2;
            }
        },
        Err(e) => {
            eprintln!("delphi sources bib: {}", e);
            return 2;
        }
    };
    let ids: Vec<String> = positional(args).into_iter().cloned().collect();
    // the bibliography sink (`specs/141` §2.4): an internal citation is sent only when you confirm, at this terminal
    match bib::export_with(lib, &ids, format, delphi_engine::egress::Confirm::Terminal(&mut delphi_engine::egress::terminal_yes)) {
        Ok(x) => {
            print!("{}", x.text);
            if x.withheld > 0 {
                eprintln!("{} source(s) left out by their labels: a private, confidential or library-private source is never exported, and an internal one only when you confirm (not in csl-json)", x.withheld);
            }
            0
        }
        Err(e) => {
            eprintln!("delphi sources bib: {}", clean(&e, 200));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    // `specs/098` §20.10 D2: the display names who decided each host: you, or the org that vouches for it.
    #[test]
    fn hosts_lines_say_who_vouches_and_who_overrides() {
        let t = tempfile::tempdir().unwrap();
        let (ws, home) = (t.path().join("ws"), t.path().join("home"));
        std::fs::create_dir_all(home.join("operator")).unwrap();
        std::fs::write(delphi_engine::operator_sources::file(&home), "[[source]]\nhost = \"mine.example\"\nkind = \"news\"\nreuse = \"summary-only\"\nexact = true\n[[source]]\nhost = \"bad.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        let cache = delphi_core::bundles::cache_dir(&home, "acme", "hosts", "blake3:abc");
        std::fs::create_dir_all(cache.join("sources")).unwrap();
        std::fs::write(cache.join(delphi_core::source_hosts::ORG_HOSTS_FILE), "[[host]]\nhost = \"journal.example.org\"\nkind = \"journal\"\n[[host]]\nhost = \"spam.example\"\nblock = true\n[[host]]\nhost = \"mine.example\"\nblock = true\n").unwrap();
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(delphi_core::bundles::lock_path(&ws), "[[bundle]]\norg = \"acme\"\nname = \"hosts\"\nversion = \"1.0.0\"\nhash = \"blake3:abc\"\npublisher_kid = \"unsigned\"\nprovenance = \"p\"\nadded_at = \"2026-12-07\"\norder = 1\nstatus = \"active\"\nreview_by = \"2027-01-01\"\ntitle = \"t\"\n[bundle.source]\nkind = \"directory\"\npath = \"/x\"\n").unwrap();
        let lines = super::hosts_lines(&ws, &home).unwrap();
        for want in ["bad.example  blocked · by you", "mine.example  trusted · by you", "journal.example.org  trusted · vouched by acme", "spam.example  blocked · by acme", "mine.example  blocked by acme, overridden by your own list"] {
            assert!(lines.iter().any(|l| l == want), "{want} not in {lines:?}");
        }
    }
}
