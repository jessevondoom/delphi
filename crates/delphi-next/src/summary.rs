//! Checkpoint summaries and live Status page board (`D-110`, `D-111`, `REV-5`, `LIB-2`, `ARCH-5`).
//!
//! Stores mutable live state in `<library>/projects/<id>/status.md` (guarded by an advisory per-project lock + atomic rename)
//! and immutable checkpoint notes / optional zero-LLM `session-end` receipts in `<library>/projects/<id>/summaries/<id>.md`.
//! On each genuine user prompt (`new_prompt()` in `message hook prompt`), `prompt_epoch` increments and all `normal` digest
//! entries clear while the newest 3 `major` entries stay regardless of prompt age.

use crate::cli::{fail, Ctx, Outcome};
use crate::project::atomic_write;
use crate::wait;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const STATUS_FILE: &str = "status.md";
pub const SUMMARIES_DIR: &str = "summaries";
pub const KEEP_MAJOR: usize = 3;
pub const MAX_LOG_ENTRIES: usize = 100;
const SIZES: [&str; 5] = ["XS", "S", "M", "L", "XL"];
const KINDS: [&str; 6] = ["finding", "landed", "design", "decision", "session-end", "note"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceRow {
    pub work: String,
    pub size: String,
    pub host: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestEntry {
    pub epoch: u64,
    pub major: bool,
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Board {
    pub project: String,
    pub prompt_epoch: u64,
    pub updated: String,
    pub headline: String,
    pub headline_from: Option<String>,
    /// Optional single-line slug used for exact-string cross-team alignment (SHARE-15, REV-8).
    pub workstream: Option<String>,
    pub wip: Vec<SliceRow>,
    pub planned: Vec<SliceRow>,
    pub digest: Vec<DigestEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryNote {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub host: String,
    pub major: bool,
    pub headline: String,
    pub body: String,
}

pub(crate) fn clean_line(s: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        return Err("value cannot be empty".into());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("value contains control characters".into());
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("value exceeds {max_chars} characters"));
    }
    Ok(trimmed)
}

fn escape_cell(s: &str) -> String {
    s.replace('\\', "\\\\").replace('|', "\\|")
}

fn split_row(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for ch in inner.chars() {
        if esc {
            cur.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur.trim().to_string());
    Some(cells)
}

fn unquote_fm(raw: &str) -> String {
    let t = raw.trim();
    if let Some(inner) = t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        serde_json::from_str::<String>(&format!("\"{inner}\"")).unwrap_or_else(|_| inner.to_string())
    } else {
        t.to_string()
    }
}

fn quote_fm(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{}\"", s.replace('"', "'")))
}

pub(crate) fn status_path(library: &Path, project_id: &str) -> PathBuf {
    library.join("projects").join(project_id).join(STATUS_FILE)
}

fn summaries_dir(library: &Path, project_id: &str) -> PathBuf {
    library.join("projects").join(project_id).join(SUMMARIES_DIR)
}

fn lock_path(library: &Path, project_id: &str) -> PathBuf {
    library.join(".local").join("status-locks").join(format!("{project_id}.lock"))
}

pub(crate) fn with_lock<T>(library: &Path, project_id: &str, timeout: Duration, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let path = lock_path(library, project_id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let file = File::options().create(true).truncate(false).write(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !wait::lock(&file, "waiting for status board", timeout) {
        return Err("status board is busy".into());
    }
    f()
}

pub fn render(b: &Board) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("project: {}\n", b.project));
    out.push_str(&format!("prompt_epoch: {}\n", b.prompt_epoch));
    out.push_str(&format!("updated: {}\n", quote_fm(&b.updated)));
    out.push_str(&format!("headline: {}\n", quote_fm(&b.headline)));
    if let Some(from) = &b.headline_from {
        out.push_str(&format!("headline_from: {}\n", quote_fm(from)));
    }
    if let Some(ws) = &b.workstream {
        out.push_str(&format!("workstream: {}\n", quote_fm(ws)));
    }
    out.push_str("---\n\n## Work in progress\n| Work | Size | Host | Status update |\n| :-- | :-- | :-- | :-- |\n");
    for r in &b.wip {
        out.push_str(&format!("| {} | {} | {} | {} |\n", escape_cell(&r.work), r.size, escape_cell(&r.host), escape_cell(&r.status)));
    }
    out.push_str("\n## Planned ahead\n| Work | Size | Host | Status update |\n| :-- | :-- | :-- | :-- |\n");
    for r in &b.planned {
        out.push_str(&format!("| {} | {} | {} | {} |\n", escape_cell(&r.work), r.size, escape_cell(&r.host), escape_cell(&r.status)));
    }
    out.push_str("\n## Since your last prompt\n");
    for d in &b.digest {
        let m = if d.major { "major" } else { "normal" };
        out.push_str(&format!("- [epoch:{}] [{m}] [{}] {}\n", d.epoch, d.kind, d.text));
    }
    out
}

pub fn parse(text: &str, project_id: &str) -> Result<Board, String> {
    let rest = text.strip_prefix("---\n").ok_or("missing frontmatter opening `---`")?;
    let (fm, body) = rest.split_once("\n---\n").ok_or("missing frontmatter closing `---`")?;
    let mut b = Board { project: project_id.to_string(), ..Default::default() };
    for line in fm.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        match k.trim() {
            "project" => b.project = unquote_fm(v),
            "prompt_epoch" => b.prompt_epoch = v.trim().parse::<u64>().map_err(|_| "invalid `prompt_epoch`")?,
            "updated" => b.updated = unquote_fm(v),
            "headline" => b.headline = unquote_fm(v),
            "headline_from" => {
                let s = unquote_fm(v);
                b.headline_from = (!s.is_empty()).then_some(s);
            }
            "workstream" => {
                let s = unquote_fm(v);
                if !s.is_empty() {
                    if !delphi_xenia::is_slug(&s, 64) {
                        return Err(format!("invalid `workstream` slug `{s}`"));
                    }
                    b.workstream = Some(s);
                }
            }
            _ => {}
        }
    }
    enum Section {
        None,
        Wip,
        Planned,
        Digest,
    }
    let mut sec = Section::None;
    for raw in body.lines() {
        let line = raw.trim();
        if line == "## Work in progress" {
            sec = Section::Wip;
            continue;
        }
        if line == "## Planned ahead" {
            sec = Section::Planned;
            continue;
        }
        if line == "## Since your last prompt" {
            sec = Section::Digest;
            continue;
        }
        if line.is_empty() || line.starts_with("| Work |") || line.starts_with("| :--") {
            continue;
        }
        match sec {
            Section::Wip | Section::Planned => {
                if let Some(cells) = split_row(line).filter(|c| c.len() == 4) {
                    let row = SliceRow { work: cells[0].clone(), size: cells[1].clone(), host: cells[2].clone(), status: cells[3].clone() };
                    if matches!(sec, Section::Wip) {
                        b.wip.push(row);
                    } else {
                        b.planned.push(row);
                    }
                }
            }
            Section::Digest => {
                if let Some(item) = line.strip_prefix("- [epoch:") {
                    if let Some((ep, rem)) = item.split_once("] [") {
                        if let Some((maj, rem)) = rem.split_once("] [") {
                            if let Some((kind, txt)) = rem.split_once("] ") {
                                let epoch = ep.parse::<u64>().map_err(|_| "invalid digest `epoch`")?;
                                let major = match maj {
                                    "major" => true,
                                    "normal" => false,
                                    _ => return Err(format!("invalid digest flag `{maj}`")),
                                };
                                b.digest.push(DigestEntry { epoch, major, kind: kind.to_string(), text: txt.to_string() });
                            }
                        }
                    }
                }
            }
            Section::None => {}
        }
    }
    Ok(b)
}

pub fn read(library: &Path, project_id: &str) -> Result<Board, String> {
    let path = status_path(library, project_id);
    match fs::read_to_string(&path) {
        Ok(text) => parse(&text, project_id),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Board { project: project_id.to_string(), ..Default::default() }),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub(crate) fn now_iso() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    delphi_xenia::time::format_utc(secs)
}

fn slug(s: &str) -> String {
    let out: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    out.chars().take(48).collect::<String>().trim_end_matches('-').to_string()
}

/// Pure retention rule: increment `prompt_epoch`, drop all `normal` entries, keep the newest `KEEP_MAJOR` (3) `major` entries regardless of age.
pub fn prune_board(b: &mut Board, advance_epoch: bool) {
    if advance_epoch {
        b.prompt_epoch = b.prompt_epoch.saturating_add(1);
    }
    let mut kept_major: Vec<DigestEntry> = b.digest.iter().filter(|d| d.major).cloned().collect();
    if kept_major.len() > KEEP_MAJOR {
        kept_major = kept_major.split_off(kept_major.len() - KEEP_MAJOR);
    }
    if advance_epoch {
        b.digest = kept_major;
    } else {
        // Keep current-epoch normal entries + last 3 major entries in original order.
        let mut major_seen = b.digest.iter().filter(|d| d.major).count();
        let skip_major = major_seen.saturating_sub(KEEP_MAJOR);
        let mut skipped = 0;
        major_seen = 0;
        let cur = b.prompt_epoch;
        b.digest.retain(|d| {
            if d.major {
                major_seen += 1;
                if skipped < skip_major {
                    skipped += 1;
                    return false;
                }
                true
            } else {
                d.epoch == cur
            }
        });
        let _ = major_seen;
    }
    b.updated = now_iso();
}

/// Advance `prompt_epoch` and prune `status.md` quietly from the `prompt` hook. Fails closed without touching data on parse error.
pub fn advance_and_prune_quiet(library: &Path, project_id: &str) {
    let path = status_path(library, project_id);
    if !path.exists() {
        return;
    }
    let _ = with_lock(library, project_id, Duration::from_millis(500), || {
        let mut b = read(library, project_id)?;
        prune_board(&mut b, true);
        atomic_write(&path, render(&b).as_bytes())
    });
}

fn write_summary_file(library: &Path, project_id: &str, kind: &str, host: &str, major: bool, headline: &str, body: &str) -> Result<SummaryNote, String> {
    let dir = summaries_dir(library, project_id);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let date = now_iso();
    let day = date.get(..10).unwrap_or("date");
    let base_slug = {
        let s = slug(headline);
        if s.is_empty() { kind.to_string() } else { s }
    };
    let mut id = format!("{day}-{base_slug}");
    let mut path = dir.join(format!("{id}.md"));
    let mut n = 2u32;
    while path.exists() {
        id = format!("{day}-{base_slug}-{n}");
        path = dir.join(format!("{id}.md"));
        n += 1;
    }
    let content = format!(
        "---\nid: {}\nproject: {}\ndate: {}\nkind: {}\nhost: {}\nmajor: {}\nheadline: {}\n---\n\n{}\n",
        quote_fm(&id),
        quote_fm(project_id),
        quote_fm(&date),
        quote_fm(kind),
        quote_fm(host),
        major,
        quote_fm(headline),
        body.trim()
    );
    atomic_write(&path, content.as_bytes())?;
    Ok(SummaryNote { id, date, kind: kind.to_string(), host: host.to_string(), major, headline: headline.to_string(), body: body.trim().to_string() })
}

/// Optional zero-LLM `session-end` receipt (only writes when `status.md` already exists for the project).
pub fn write_session_end_receipt_quiet(library: &Path, project_id: &str, host: &str, session: &str, about: Option<&str>) {
    if !status_path(library, project_id).exists() {
        return;
    }
    let about_clean = about.and_then(|s| clean_line(s, 160).ok());
    let headline = match &about_clean {
        Some(a) => format!("Session ended ({host}): {a}"),
        None => format!("Session ended ({host})"),
    };
    let body = format!("Zero-LLM session-end receipt for host `{host}`, session `{session}`.");
    let _ = write_summary_file(library, project_id, "session-end", host, false, &headline, &body);
    if about_clean.is_some() {
        let _ = with_lock(library, project_id, Duration::from_millis(500), || {
            let mut b = read(library, project_id)?;
            b.digest.push(DigestEntry { epoch: b.prompt_epoch, major: false, kind: "session-end".into(), text: headline });
            b.updated = now_iso();
            atomic_write(&status_path(library, project_id), render(&b).as_bytes())
        });
    }
}

pub fn read_summaries(library: &Path, project_id: &str, limit: usize) -> Vec<SummaryNote> {
    let dir = summaries_dir(library, project_id);
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut notes = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&p) else { continue };
        let Some(rest) = text.strip_prefix("---\n") else { continue };
        let Some((fm, body)) = rest.split_once("\n---\n") else { continue };
        let mut id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let (mut date, mut kind, mut host, mut major, mut headline) = (String::new(), "checkpoint".to_string(), String::new(), false, String::new());
        for line in fm.lines() {
            let Some((k, v)) = line.split_once(':') else { continue };
            match k.trim() {
                "id" => id = unquote_fm(v),
                "date" => date = unquote_fm(v),
                "kind" => kind = unquote_fm(v),
                "host" => host = unquote_fm(v),
                "major" => major = v.trim() == "true",
                "headline" => headline = unquote_fm(v),
                _ => {}
            }
        }
        notes.push(SummaryNote { id, date, kind, host, major, headline, body: body.trim().to_string() });
    }
    notes.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
    notes.truncate(limit);
    notes
}

/// JSON payload embedded in the operator dashboard Status page (`REV-5`).
pub fn status_json(library: &Path, project_id: &str) -> Value {
    let board = match read(library, project_id) {
        Ok(b) => json!({
            "state": "ok",
            "prompt_epoch": b.prompt_epoch,
            "updated": b.updated,
            "headline": b.headline,
            "headline_from": b.headline_from,
            "wip": b.wip.iter().map(|r| json!({"work": r.work, "size": r.size, "host": r.host, "status": r.status})).collect::<Vec<_>>(),
            "planned": b.planned.iter().map(|r| json!({"work": r.work, "size": r.size, "host": r.host, "status": r.status})).collect::<Vec<_>>(),
            "digest": b.digest.iter().map(|d| json!({"epoch": d.epoch, "major": d.major, "kind": d.kind, "text": d.text})).collect::<Vec<_>>(),
        }),
        Err(e) => json!({"state": "unreadable", "reason": e}),
    };
    let log: Vec<Value> = read_summaries(library, project_id, MAX_LOG_ENTRIES)
        .into_iter()
        .map(|n| json!({"id": n.id, "date": n.date, "kind": n.kind, "host": n.host, "major": n.major, "headline": n.headline, "body": n.body}))
        .collect();
    let total_log = fs::read_dir(summaries_dir(library, project_id))
        .map(|rd| rd.flatten().filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("md")).count())
        .unwrap_or(0);
    json!({"board": board, "log": log, "log_total": total_log})
}

/// Deterministic count drift check for `docs/index.html` (never edits benchmark prose/caveats).
pub fn site_check(repo_root: &Path, html_path: &Path, write: bool) -> Result<(Vec<String>, bool), String> {
    let html = fs::read_to_string(html_path).map_err(|e| format!("cannot read {}: {e}", html_path.display()))?;
    let count_dirs = |sub: &str, marker: &str| -> usize {
        fs::read_dir(repo_root.join(sub))
            .map(|rd| rd.flatten().filter(|e| e.path().join(marker).is_file()).count())
            .unwrap_or(0)
    };
    let roles = count_dirs("roles", "AGENT.md");
    let skills = count_dirs("skills", "SKILL.md");
    let mut drift = Vec::new();
    let mut updated = html.clone();
    for (id, want) in [("stat-roles", roles), ("stat-skills", skills)] {
        let needle = format!("id=\"{id}\">");
        if let Some(start) = updated.find(&needle) {
            let val_start = start + needle.len();
            if let Some(rel_end) = updated[val_start..].find('<') {
                let got = updated[val_start..val_start + rel_end].trim().to_string();
                let want_s = want.to_string();
                if got != want_s {
                    drift.push(format!("#{id}: {got} -> {want_s}"));
                    if write {
                        updated.replace_range(val_start..val_start + rel_end, &want_s);
                    }
                }
            }
        }
    }
    if write && !drift.is_empty() {
        atomic_write(html_path, updated.as_bytes())?;
    }
    Ok((drift, write && !updated.is_empty() && updated != html))
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

pub fn command(ctx: &Ctx) -> Outcome {
    let sub = ctx.args.first().map(String::as_str).unwrap_or("show");
    if sub == "site-check" {
        let repo_root = ctx.repo.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let html_path = ctx.paths.first().map(PathBuf::from).or_else(|| flag_value(&ctx.args, "--path").map(PathBuf::from)).unwrap_or_else(|| repo_root.join("docs/index.html"));
        let write = has_flag(&ctx.args, "--write");
        return match site_check(&repo_root, &html_path, write) {
            Ok((drift, _)) if drift.is_empty() => Outcome { code: 0, text: format!("{} is in sync.\n", html_path.display()), verdict: "site counts match repo".into(), next: "nothing".into(), data: json!({"drift": []}), ..Default::default() },
            Ok((drift, wrote)) if wrote => Outcome { code: 0, text: format!("Updated {}:\n  {}\n", html_path.display(), drift.join("\n  ")), verdict: format!("updated {} site count(s)", drift.len()), next: "review git diff docs/index.html".into(), data: json!({"drift": drift, "updated": true}), ..Default::default() },
            Ok((drift, _)) => Outcome { code: 1, text: format!("Drift in {}:\n  {}\n", html_path.display(), drift.join("\n  ")), verdict: format!("{} site count mismatch(es)", drift.len()), next: "run `delphi summary site-check --write`".into(), data: json!({"drift": drift}), word: Some("failed"), ..Default::default() },
            Err(e) => fail(2, e, "pass `--repo <dir>` and/or `--path <docs/index.html>`"),
        };
    }
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let here = ctx.repo.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let place = match crate::project::find(&lib.root, &here) {
        Ok(p) if !p.is_unsettled() => p,
        Ok(_) => return fail(2, "this folder is not settled as one project yet", "run `delphi project start` first"),
        Err(e) => return fail(2, e, "check the project folder"),
    };
    let project_id = place.section_id().to_string();
    match sub {
        "show" => {
            let data = status_json(&lib.root, &project_id);
            let board = match read(&lib.root, &project_id) {
                Ok(b) => b,
                Err(e) => return fail(2, e, "fix or move status.md"),
            };
            let mut text = format!("Headline: {}\nEpoch: {}\nWIP: {} slice(s)\nPlanned: {} slice(s)\nDigest: {} item(s)\n", board.headline, board.prompt_epoch, board.wip.len(), board.planned.len(), board.digest.len());
            for d in &board.digest {
                text.push_str(&format!("  - [{}][{}] {}\n", if d.major { "major" } else { "normal" }, d.kind, d.text));
            }
            Outcome { code: 0, text, verdict: format!("status board for {project_id}"), next: "run `delphi spec review --dashboard` to refresh the HTML page".into(), data, ..Default::default() }
        }
        "headline" => {
            let Some(raw) = ctx.args.get(1) else {
                return fail(2, "usage: summary headline \"<text>\" [--from <id>]", "pass the headline text");
            };
            let text = match clean_line(raw, 200) {
                Ok(t) => t,
                Err(e) => return fail(2, e, "keep headline single-line and under 200 chars"),
            };
            let from = ctx.from.clone().or_else(|| flag_value(&ctx.args, "--from"));
            match with_lock(&lib.root, &project_id, Duration::from_secs(2), || {
                let mut b = read(&lib.root, &project_id)?;
                b.headline = text.clone();
                if from.is_some() {
                    b.headline_from = from;
                }
                b.updated = now_iso();
                atomic_write(&status_path(&lib.root, &project_id), render(&b).as_bytes())
            }) {
                Ok(()) => Outcome { code: 0, verdict: format!("headline updated: {text}"), next: "run `delphi spec review --dashboard`".into(), ..Default::default() },
                Err(e) => fail(2, e, "try again"),
            }
        }
        "slice" => {
            let is_wip = has_flag(&ctx.args, "--wip");
            let is_planned = has_flag(&ctx.args, "--planned");
            if is_wip == is_planned {
                return fail(2, "pass exactly one of `--wip` or `--planned`", "run `delphi summary --help`");
            }
            let Some(work_raw) = flag_value(&ctx.args, "--work") else {
                return fail(2, "missing `--work \"<name>\"`", "run `delphi summary --help`");
            };
            let work = match clean_line(&work_raw, 160) {
                Ok(w) => w,
                Err(e) => return fail(2, e, "fix `--work`"),
            };
            let remove = has_flag(&ctx.args, "--remove");
            let (size, host, status) = if remove {
                (String::new(), String::new(), String::new())
            } else {
                let size_raw = flag_value(&ctx.args, "--size").unwrap_or_default().to_uppercase();
                if !SIZES.contains(&size_raw.as_str()) {
                    return fail(2, "`--size` must be one of XS, S, M, L, XL", "run `delphi summary --help`");
                }
                let host = match ctx.host.clone().or_else(|| flag_value(&ctx.args, "--host")).ok_or("missing `--host`".to_string()).and_then(|h| clean_line(&h, 32)) {
                    Ok(h) => h,
                    Err(e) => return fail(2, e, "pass `--host <host>`"),
                };
                let status = match ctx.status.clone().or_else(|| flag_value(&ctx.args, "--status")).ok_or("missing `--status`".to_string()).and_then(|s| clean_line(&s, 240)) {
                    Ok(s) => s,
                    Err(e) => return fail(2, e, "pass `--status \"<update>\"`"),
                };
                (size_raw, host, status)
            };
            let work_key = work.to_lowercase();
            match with_lock(&lib.root, &project_id, Duration::from_secs(2), || {
                let mut b = read(&lib.root, &project_id)?;
                let table = if is_wip { &mut b.wip } else { &mut b.planned };
                if remove {
                    table.retain(|r| r.work.to_lowercase() != work_key);
                } else if let Some(existing) = table.iter_mut().find(|r| r.work.to_lowercase() == work_key) {
                    existing.size = size;
                    existing.host = host;
                    existing.status = status;
                } else {
                    table.push(SliceRow { work: work.clone(), size, host, status });
                }
                b.updated = now_iso();
                atomic_write(&status_path(&lib.root, &project_id), render(&b).as_bytes())
            }) {
                Ok(()) => Outcome { code: 0, verdict: format!("{} slice `{work}`", if remove { "removed" } else { "updated" }), next: "run `delphi spec review --dashboard`".into(), ..Default::default() },
                Err(e) => fail(2, e, "try again"),
            }
        }
        "digest" => {
            let Some(raw) = ctx.args.get(1) else {
                return fail(2, "usage: summary digest \"<text>\" [--kind <kind>] [--major]", "pass digest text");
            };
            let text = match clean_line(raw, 240) {
                Ok(t) => t,
                Err(e) => return fail(2, e, "keep digest single-line and under 240 chars"),
            };
            let kind = flag_value(&ctx.args, "--kind").unwrap_or_else(|| "note".into());
            if !KINDS.contains(&kind.as_str()) {
                return fail(2, format!("`--kind` must be one of {}", KINDS.join(", ")), "run `delphi summary --help`");
            }
            let major = has_flag(&ctx.args, "--major");
            match with_lock(&lib.root, &project_id, Duration::from_secs(2), || {
                let mut b = read(&lib.root, &project_id)?;
                b.digest.push(DigestEntry { epoch: b.prompt_epoch, major, kind, text: text.clone() });
                b.updated = now_iso();
                atomic_write(&status_path(&lib.root, &project_id), render(&b).as_bytes())
            }) {
                Ok(()) => Outcome { code: 0, verdict: format!("added {} digest entry", if major { "major" } else { "normal" }), next: "run `delphi spec review --dashboard`".into(), ..Default::default() },
                Err(e) => fail(2, e, "try again"),
            }
        }
        "checkpoint" => {
            let headline = match flag_value(&ctx.args, "--headline").ok_or("missing `--headline`".to_string()).and_then(|h| clean_line(&h, 200)) {
                Ok(h) => h,
                Err(e) => return fail(2, e, "pass `--headline \"<text>\"`"),
            };
            let body = match ctx.body_file.as_deref() {
                Some("-") => ctx.stdin.clone(),
                Some(path) => match fs::read_to_string(path) {
                    Ok(t) => t,
                    Err(e) => return fail(2, format!("{path}: {e}"), "pass a readable `--body-file <path|->`"),
                },
                None => ctx.stdin.clone(),
            };
            let major = has_flag(&ctx.args, "--major");
            let host = ctx.host.clone().unwrap_or_else(|| "local".into());
            let note = match write_summary_file(&lib.root, &project_id, "checkpoint", &host, major, &headline, &body) {
                Ok(n) => n,
                Err(e) => return fail(2, e, "check library permissions"),
            };
            if let Err(e) = with_lock(&lib.root, &project_id, Duration::from_secs(2), || {
                let mut b = read(&lib.root, &project_id)?;
                b.headline = headline.clone();
                b.headline_from = Some(note.id.clone());
                b.digest.push(DigestEntry { epoch: b.prompt_epoch, major, kind: "landed".into(), text: format!("{headline} (checkpoint {})", note.id) });
                b.updated = now_iso();
                atomic_write(&status_path(&lib.root, &project_id), render(&b).as_bytes())
            }) {
                return fail(2, e, "try again");
            }
            Outcome { code: 0, text: format!("Saved checkpoint {}\n", note.id), verdict: format!("checkpoint saved: {}", note.id), next: "run `delphi spec review --dashboard`".into(), data: json!({"id": note.id, "headline": note.headline, "major": major}), ..Default::default() }
        }
        "prune" => {
            let advance = has_flag(&ctx.args, "--advance-epoch");
            match with_lock(&lib.root, &project_id, Duration::from_secs(2), || {
                let mut b = read(&lib.root, &project_id)?;
                prune_board(&mut b, advance);
                atomic_write(&status_path(&lib.root, &project_id), render(&b).as_bytes())?;
                Ok((b.prompt_epoch, b.digest.len()))
            }) {
                Ok((epoch, left)) => Outcome { code: 0, verdict: format!("pruned status board (epoch {epoch}, {left} item(s) kept)"), next: "run `delphi summary show`".into(), ..Default::default() },
                Err(e) => fail(2, e, "try again"),
            }
        }
        _ => fail(2, "usage: summary show|headline|slice|digest|checkpoint|prune|site-check", "run `delphi summary --help`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev_5_status_md_round_trips_and_escapes_table_pipes() {
        let b = Board {
            project: "delphi-test".into(),
            prompt_epoch: 4,
            updated: "2026-12-30T10:00:00Z".into(),
            headline: "Working on D-110".into(),
            headline_from: Some("2026-12-30-d110".into()),
            workstream: Some("xenia".into()),
            wip: vec![SliceRow { work: "A | B".into(), size: "M".into(), host: "antigravity".into(), status: "in progress".into() }],
            planned: vec![SliceRow { work: "Cutover".into(), size: "S".into(), host: "github".into(), status: "held".into() }],
            digest: vec![DigestEntry { epoch: 4, major: true, kind: "design".into(), text: "Designed D-110".into() }],
        };
        let rendered = render(&b);
        let parsed = parse(&rendered, "delphi-test").unwrap();
        assert_eq!(parsed, b);
    }

    #[test]
    fn rev_5_prune_clears_normal_entries_and_keeps_last_3_major_regardless_of_age() {
        let mut b = Board {
            project: "p".into(),
            prompt_epoch: 4,
            digest: vec![
                DigestEntry { epoch: 1, major: true, kind: "decision".into(), text: "m1".into() },
                DigestEntry { epoch: 2, major: false, kind: "note".into(), text: "n1".into() },
                DigestEntry { epoch: 2, major: true, kind: "landed".into(), text: "m2".into() },
                DigestEntry { epoch: 3, major: true, kind: "design".into(), text: "m3".into() },
                DigestEntry { epoch: 4, major: false, kind: "finding".into(), text: "n2".into() },
                DigestEntry { epoch: 4, major: true, kind: "landed".into(), text: "m4".into() },
            ],
            ..Default::default()
        };
        prune_board(&mut b, true);
        assert_eq!(b.prompt_epoch, 5);
        let texts: Vec<&str> = b.digest.iter().map(|d| d.text.as_str()).collect();
        assert_eq!(texts, ["m2", "m3", "m4"]);
    }

    #[test]
    fn rev_5_summaries_list_newest_first_and_session_end_writes_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-1";
        let sp = status_path(dir.path(), pid);
        fs::create_dir_all(sp.parent().unwrap()).unwrap();
        fs::write(&sp, render(&Board { project: pid.into(), prompt_epoch: 1, ..Default::default() })).unwrap();
        write_session_end_receipt_quiet(dir.path(), pid, "claude-code", "s1", Some("wrapped up PR"));
        let notes = read_summaries(dir.path(), pid, 10);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].kind, "session-end");
        assert!(notes[0].headline.contains("wrapped up PR"));
    }

    #[test]
    fn rev_5_site_check_detects_and_updates_counts_without_touching_prose() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("roles/a")).unwrap();
        fs::write(dir.path().join("roles/a/AGENT.md"), "role").unwrap();
        fs::create_dir_all(dir.path().join("skills/s")).unwrap();
        fs::write(dir.path().join("skills/s/SKILL.md"), "skill").unwrap();
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        let html = dir.path().join("docs/index.html");
        fs::write(&html, "<span id=\"stat-roles\">99</span><span id=\"stat-skills\">88</span><p>benchmark caveat stays</p>").unwrap();
        let (drift, wrote) = site_check(dir.path(), &html, false).unwrap();
        assert_eq!(drift.len(), 2);
        assert!(!wrote);
        let (_, wrote2) = site_check(dir.path(), &html, true).unwrap();
        assert!(wrote2);
        let after = fs::read_to_string(&html).unwrap();
        assert!(after.contains("id=\"stat-roles\">1<") && after.contains("id=\"stat-skills\">1<") && after.contains("benchmark caveat stays"));
    }
}
