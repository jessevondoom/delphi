//! Library-root operator overview page (`<library>/index.html`) and Python-free `--text` fallback (`REV-8`, `LIB-3`, `SHARE-15`).

use crate::cli::{fail, Ctx, Outcome};
use crate::project::{self, atomic_write};
use crate::summary;
use crate::team_updates::{OverviewSeen, SeenEntry, UNCHECKED_NOTE_LABEL, UPDATES_DIR};
use delphi_layers::{Pins, TeamPin};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const INDEX_HTML: &str = "index.html";

/// Validate a project id per `REV-8`: `^[a-zA-Z0-9_-]{1,64}$`.
pub fn valid_overview_project_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Escape text safely for HTML body and attribute contexts (`REV-5`, `REV-8`).
pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Strip control characters and cap length for session-start / overview single-line interpolation (`MSG-9`, `REV-8`).
pub fn sanitize_line(s: &str, max_chars: usize) -> String {
    let cleaned: String = s.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.chars().count() <= max_chars {
        trimmed
    } else {
        trimmed.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…"
    }
}

/// Allowlist safe URL schemes for `pointers.md` links (`REV-8`): refuses `javascript:`, `data:`, `file://` traversal, and `.svg`.
pub fn safe_pointer_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.chars().any(char::is_control) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.ends_with(".svg") || lower.contains(".svg?") || lower.contains(".svg#") {
        return None;
    }
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(s.to_string());
    }
    None
}

/// Percent-encode a local path segment sequence for a `file://` href (`REV-5`, `REV-8`).
fn percent_encode_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut out = String::from("file://");
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub headline: String,
    pub workstream: Option<String>,
    pub wip: usize,
    pub planned: usize,
    pub teams: Vec<String>,
    pub dashboard_href: Option<String>,
    pub unpushed: bool,
}

#[derive(Debug, Clone)]
pub struct TeamCard {
    pub operator: String,
    pub project: String,
    pub headline: String,
    pub workstream: Option<String>,
    pub latest_checkpoint: Option<String>,
    pub pointer_count: usize,
    pub doc_links: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TeamRow {
    pub id: String,
    pub head: Option<String>,
    pub is_new: bool,
    pub cards: Vec<TeamCard>,
}

#[derive(Debug, Clone)]
pub struct OverviewData {
    pub library: String,
    pub projects: Vec<ProjectRow>,
    pub teams: Vec<TeamRow>,
    pub org_count: usize,
    pub overlaps: Vec<String>,
    pub unpushed_count: usize,
    pub new_team_count: usize,
}

fn read_frontmatter_value(text: &str, key: &str) -> Option<String> {
    let rest = text.strip_prefix("---\n")?;
    let (fm, _) = rest.split_once("\n---\n")?;
    for line in fm.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        if k.trim() == key {
            let val = v.trim().trim_matches('"').trim_matches('\'');
            return (!val.is_empty()).then(|| val.to_string());
        }
    }
    None
}

fn scan_team_cards(pin: &TeamPin) -> Vec<TeamCard> {
    let mut cards = Vec::new();
    let root = pin.dir.join(UPDATES_DIR);
    if !root.is_dir() {
        return cards;
    }
    let mut operators: Vec<_> = fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    operators.sort();
    for op_dir in operators {
        let Some(op_name) = op_dir.file_name().and_then(|n| n.to_str()) else { continue };
        if !delphi_xenia::is_slug(op_name, 32) {
            continue;
        }
        let mut projs: Vec<_> = fs::read_dir(&op_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        projs.sort();
        for proj_dir in projs {
            let Some(proj_id) = proj_dir.file_name().and_then(|n| n.to_str()) else { continue };
            if !valid_overview_project_id(proj_id) {
                continue;
            }
            let status_text = fs::read_to_string(proj_dir.join("status.md")).unwrap_or_default();
            let headline = read_frontmatter_value(&status_text, "headline").map(|s| sanitize_line(&s, 140)).unwrap_or_default();
            let workstream = read_frontmatter_value(&status_text, "workstream").filter(|s| delphi_xenia::is_slug(s, 64));
            let latest_checkpoint = fs::read_dir(proj_dir.join("summaries"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().to_str().map(String::from))
                .filter(|n| n.ends_with(".md"))
                .max();
            let pointer_count = fs::read_to_string(proj_dir.join("pointers.md"))
                .map(|t| t.lines().filter(|l| l.trim_start().starts_with("- ")).count())
                .unwrap_or(0);
            let mut doc_links = Vec::new();
            let docs_dir = proj_dir.join("docs");
            if docs_dir.is_dir() {
                let mut found: Vec<_> = walkdir::WalkDir::new(&docs_dir)
                    .into_iter()
                    .flatten()
                    .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "md"))
                    .filter_map(|e| e.path().strip_prefix(&docs_dir).ok().map(|p| p.to_string_lossy().replace('\\', "/")))
                    .collect();
                found.sort();
                doc_links = found;
            }
            cards.push(TeamCard { operator: op_name.to_string(), project: proj_id.to_string(), headline, workstream, latest_checkpoint, pointer_count, doc_links });
        }
    }
    // Neutral alphabetical ordering by <operator>/<project> (SHARE-15, D-120).
    cards.sort_by(|a, b| a.operator.cmp(&b.operator).then_with(|| a.project.cmp(&b.project)));
    cards
}

/// Collect deterministic overview data strictly omitting `separate` projects (`LIB-3`, `REV-8`).
pub fn collect(library: &Path) -> Result<OverviewData, String> {
    let pins = Pins::load(library).unwrap_or_default();
    let seen = OverviewSeen::load(library).unwrap_or_default();
    let reg = project::load_registry(library).unwrap_or(project::Registry { library: library.display().to_string(), projects: BTreeMap::new() });

    let mut projects = Vec::new();
    let mut local_workstreams: BTreeSet<String> = BTreeSet::new();
    for (id, entry) in &reg.projects {
        if !valid_overview_project_id(id) {
            continue;
        }
        // Omit `separate` projects completely by default (LIB-3, REV-8).
        if project::is_separate(library, id).unwrap_or(true) {
            continue;
        }
        let board = summary::read(library, id).unwrap_or_default();
        if let Some(ws) = &board.workstream {
            local_workstreams.insert(ws.clone());
        }
        let pf = entry.folders.first().and_then(|f| project::read_project_file(&f.join(project::FILE)).ok());
        let teams = pf.as_ref().map(|p| p.share_teams.clone()).unwrap_or_default();
        let dash = library.join("projects").join(id).join("reviews").join("index.html");
        let dashboard_href = dash.is_file().then(|| percent_encode_path(&dash));
        projects.push(ProjectRow {
            id: id.clone(),
            name: sanitize_line(&entry.name, 80),
            headline: sanitize_line(&board.headline, 140),
            workstream: board.workstream,
            wip: board.wip.len(),
            planned: board.planned.len(),
            teams,
            dashboard_href,
            unpushed: false,
        });
    }

    let mut teams = Vec::new();
    let mut overlaps = Vec::new();
    let mut new_team_count = 0;
    for pin in pins.all_teams() {
        let head = pin.accepted_head.clone();
        let is_new = seen.is_new(&pin.id, head.as_deref());
        if is_new {
            new_team_count += 1;
        }
        let cards = scan_team_cards(pin);
        for c in &cards {
            if let Some(ws) = &c.workstream {
                if local_workstreams.contains(ws) {
                    overlaps.push(format!("Possible shared ground on `{ws}`: {}/{} ({})", c.operator, c.project, pin.id));
                }
            }
        }
        teams.push(TeamRow { id: pin.id.clone(), head, is_new, cards });
    }
    overlaps.sort();
    overlaps.dedup();
    let unpushed_count = projects.iter().filter(|p| p.unpushed).count();
    let org_count = pins.organisations().count();

    Ok(OverviewData {
        library: library.display().to_string(),
        projects,
        teams,
        org_count,
        overlaps,
        unpushed_count,
        new_team_count,
    })
}

/// One quiet conditional line for session start (`MSG-9` sanitized). Returns `None` when nothing is new.
pub fn session_start_line(library: &Path) -> Option<String> {
    let data = collect(library).ok()?;
    if data.new_team_count == 0 && data.unpushed_count == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if data.new_team_count > 0 {
        parts.push(format!("{} new team update{}", data.new_team_count, if data.new_team_count == 1 { "" } else { "s" }));
    }
    if data.unpushed_count > 0 {
        parts.push(format!("{} unpushed", data.unpushed_count));
    }
    if let Some(ov) = data.overlaps.first() {
        parts.push(sanitize_line(ov, 80));
    }
    Some(sanitize_line(&format!("{} — say 'catch me up' or run `delphi overview`.", parts.join(" · ")), 200))
}

/// Render the Python-free terminal overview (`REV-8`).
pub fn render_text(d: &OverviewData) -> String {
    let mut out = String::new();
    out.push_str(&format!("Delphi overview — {}\n", d.library));
    out.push_str(&format!("Badges: [! {} unpushed]  [· {} new]\n\n", d.unpushed_count, d.new_team_count));
    out.push_str("Pulse\n");
    if d.overlaps.is_empty() && d.new_team_count == 0 && d.unpushed_count == 0 {
        out.push_str("  No team updates yet.\n");
    } else {
        for o in d.overlaps.iter().take(5) {
            out.push_str(&format!("  - {}\n", sanitize_line(o, 140)));
        }
    }
    out.push_str("\nProjects\n");
    if d.projects.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for p in &d.projects {
            let team_note = if p.teams.is_empty() { String::new() } else { format!(" · teams: {}", p.teams.join(", ")) };
            let hl = if p.headline.is_empty() { String::new() } else { format!(" — {}", p.headline) };
            out.push_str(&format!("  - {} ({} WIP, {} planned){team_note}{hl}\n", p.name, p.wip, p.planned));
        }
    }
    out.push_str("\nTeams\n");
    if d.teams.is_empty() {
        out.push_str("  No teams joined yet. Join with: delphi share pull <repo> <team-id> --fingerprint <hex>\n");
    } else {
        for t in &d.teams {
            let badge = if t.is_new { "[· new]" } else { "[seen]" };
            out.push_str(&format!("  - {} {badge} ({} updates)\n", t.id, t.cards.len()));
            for c in &t.cards {
                let doc_note = if c.doc_links.is_empty() { String::new() } else { format!(" · {} docs {UNCHECKED_NOTE_LABEL}", c.doc_links.len()) };
                let hl = if c.headline.is_empty() { String::new() } else { format!(" — {}", c.headline) };
                out.push_str(&format!("      {}/{}{doc_note}{hl}\n", c.operator, c.project));
            }
        }
    }
    out.push_str(&format!("\nSettings: {} org bundles · {} joined teams · Signed by: your key · Team sync: session start\n", d.org_count, d.teams.len()));
    out.push_str("Read state stays on this machine. Clear badges with: delphi overview --mark-seen\n");
    out
}

/// Render the static offline `<library>/index.html` (`REV-8`, zero network calls, zero inline script execution).
pub fn render_html(d: &OverviewData) -> String {
    let mut html = String::from(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>Delphi Overview</title>\n\
        <link rel=\"icon\" type=\"image/svg+xml\" href=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 36 36'%3E%3Cdefs%3E%3CclipPath id='t'%3E%3Ccircle cx='18' cy='12' r='9.5'/%3E%3C/clipPath%3E%3CclipPath id='b'%3E%3Ccircle cx='12.5' cy='22' r='9.5'/%3E%3C/clipPath%3E%3C/defs%3E%3Ccircle cx='18' cy='12' r='9.5' fill='%2300AEEF'/%3E%3Ccircle cx='12.5' cy='22' r='9.5' fill='%23EC008C'/%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%23FFF200'/%3E%3Cg clip-path='url(%23t)'%3E%3Ccircle cx='12.5' cy='22' r='9.5' fill='%235B3EFF'/%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%2300C853'/%3E%3C/g%3E%3Cg clip-path='url(%23b)'%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%23FF5C1A'/%3E%3C/g%3E%3Cg clip-path='url(%23t)'%3E%3Cg clip-path='url(%23b)'%3E%3Ccircle cx='23.5' cy='22' r='9.5' fill='%236D28D9'/%3E%3C/g%3E%3C/g%3E%3C/svg%3E\">\n<style>\n\
        :root{color-scheme:light dark;--bg:#f7f7f5;--card:#fff;--text:#18181b;--muted:#52525b;--border:#e4e4e7;--warn:#9a3412;--warn-bg:#ffedd5;--info:#1e40af;--info-bg:#dbeafe}\n\
        @media(prefers-color-scheme:dark){:root{--bg:#111113;--card:#19191c;--text:#f4f4f5;--muted:#a1a1aa;--border:#27272a;--warn:#fdba74;--warn-bg:#431407;--info:#93c5fd;--info-bg:#172554}}\n\
        *{box-sizing:border-box}body{margin:0;padding:1.5rem 1rem 3rem;background:var(--bg);color:var(--text);font:15px/1.5 system-ui,-apple-system,sans-serif}\n\
        main{max-width:960px;margin:0 auto}h1{font-size:1.35rem;margin:0 0 .25rem}h2{font-size:1.05rem;margin:1.6rem 0 .6rem}\n\
        .badges{display:flex;gap:.5rem;flex-wrap:wrap;margin:.4rem 0 1rem}.badge{display:inline-block;padding:.18rem .55rem;border-radius:999px;font-size:.82rem;font-weight:600;border:1px solid var(--border)}\n\
        .badge.warn{color:var(--warn);background:var(--warn-bg);border-color:transparent}.badge.info{color:var(--info);background:var(--info-bg);border-color:transparent}\n\
        .card{background:var(--card);border:1px solid var(--border);border-radius:10px;padding:.9rem 1rem;margin-bottom:.65rem}\n\
        table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:.48rem .5rem;border-bottom:1px solid var(--border);vertical-align:top}th{color:var(--muted);font-size:.82rem}\n\
        tr:last-child td{border-bottom:0}a{color:inherit;text-decoration:underline;text-underline-offset:2px}code{font-family:ui-monospace,monospace;font-size:.85em}\n\
        details{border:1px solid var(--border);border-radius:8px;padding:.55rem .75rem;margin-top:.5rem}summary{cursor:pointer;font-weight:600}.muted{color:var(--muted);font-size:.88rem}\n\
        @media(max-width:640px){th,td{padding:.4rem .3rem;font-size:.9rem}}\n\
        </style>\n</head>\n<body>\n<main>\n",
    );
    html.push_str(&format!(
        "<h1>Delphi overview</h1>\n<p class=\"muted\">{}</p>\n<div class=\"badges\"><span class=\"badge warn\">[! {} unpushed]</span><span class=\"badge info\">[· {} new]</span></div>\n",
        escape_html(&d.library),
        d.unpushed_count,
        d.new_team_count
    ));

    // Band 1: Pulse
    html.push_str("<h2>Pulse</h2>\n<div class=\"card\">");
    if d.overlaps.is_empty() && d.new_team_count == 0 && d.unpushed_count == 0 {
        html.push_str("<p class=\"muted\" style=\"margin:0\">No team updates yet.</p>");
    } else {
        html.push_str("<ul style=\"margin:0;padding-left:1.2rem\">");
        for o in d.overlaps.iter().take(5) {
            html.push_str(&format!("<li>{}</li>", escape_html(o)));
        }
        if d.new_team_count > 0 {
            html.push_str(&format!("<li>{} team{} with new updates.</li>", d.new_team_count, if d.new_team_count == 1 { "" } else { "s" }));
        }
        html.push_str("</ul>");
    }
    html.push_str("</div>\n");

    // Band 2: Projects & Teams
    html.push_str("<h2>Projects</h2>\n<div class=\"card\">");
    if d.projects.is_empty() {
        html.push_str("<p class=\"muted\" style=\"margin:0\">No projects registered yet.</p>");
    } else {
        html.push_str("<table><thead><tr><th>Project</th><th>Headline</th><th>Slices</th><th>Teams</th></tr></thead><tbody>");
        for p in &d.projects {
            let link = match &p.dashboard_href {
                Some(href) => format!("<a href=\"{}\">{}</a>", escape_html(href), escape_html(&p.name)),
                None => escape_html(&p.name),
            };
            let teams = if p.teams.is_empty() { "—".into() } else { escape_html(&p.teams.join(", ")) };
            html.push_str(&format!(
                "<tr><td>{link}</td><td>{}</td><td>{} WIP / {} planned</td><td>{teams}</td></tr>",
                escape_html(&p.headline),
                p.wip,
                p.planned
            ));
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("</div>\n");

    html.push_str("<h2>Teams</h2>\n");
    if d.teams.is_empty() {
        html.push_str("<div class=\"card\"><p style=\"margin:0 0 .4rem\">No teams joined yet. Teams share voluntary project checkpoints and knowledge pointers via git.</p><code>delphi share pull &lt;repo&gt; &lt;team-id&gt; --fingerprint &lt;hex&gt;</code></div>\n");
    } else {
        for t in &d.teams {
            let badge = if t.is_new { "<span class=\"badge info\">[· new]</span>" } else { "<span class=\"muted\">[seen]</span>" };
            html.push_str(&format!("<div class=\"card\"><details><summary>{} {badge} <span class=\"muted\">({} updates)</span></summary>", escape_html(&t.id), t.cards.len()));
            for c in &t.cards {
                html.push_str(&format!("<div style=\"margin-top:.6rem\"><strong>{}/{}</strong>", escape_html(&c.operator), escape_html(&c.project)));
                if !c.headline.is_empty() {
                    html.push_str(&format!(" — {}", escape_html(&c.headline)));
                }
                if !c.doc_links.is_empty() {
                    html.push_str(&format!(" <span class=\"muted\">({} docs {})</span>", c.doc_links.len(), UNCHECKED_NOTE_LABEL));
                }
                html.push_str("</div>");
            }
            html.push_str("</details></div>\n");
        }
    }

    // Band 3: Settings & Health (plain language; no internal crypto/transport jargon)
    html.push_str(&format!(
        "<h2>Settings &amp; Health</h2>\n<div class=\"card\"><p style=\"margin:0 0 .4rem\">{} org bundles · {} joined teams · Signed by: your key · Team sync: session start</p>\
        <p class=\"muted\" style=\"margin:0 0 .4rem\">Read state stays on this machine.</p>\
        <code>delphi share pull --all</code> · <code>delphi share publish --all</code> · <code>delphi overview --mark-seen</code></div>\n",
        d.org_count,
        d.teams.len()
    ));

    html.push_str("</main>\n</body>\n</html>\n");
    html
}

/// Write `<library>/index.html` atomically and return its path.
pub fn write_index(library: &Path) -> Result<(std::path::PathBuf, OverviewData), String> {
    let data = collect(library)?;
    let html = render_html(&data);
    let path = library.join(INDEX_HTML);
    atomic_write(&path, html.as_bytes())?;
    Ok((path, data))
}

/// Mark all currently joined teams as seen in `.local/overview-seen.toml` (`0600`).
pub fn mark_seen(library: &Path) -> Result<usize, String> {
    let pins = Pins::load(library)?;
    let mut seen = OverviewSeen::load(library).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let at = delphi_xenia::time::format_utc(now);
    let mut count = 0;
    for pin in pins.all_teams() {
        let head = pin.accepted_head.clone().unwrap_or_default();
        seen.teams.insert(pin.id.clone(), SeenEntry { seen_head: head, seen_at: at.clone() });
        count += 1;
    }
    seen.save(library)?;
    Ok(count)
}

/// CLI entrypoint for `delphi overview [--mark-seen] [--text]`.
pub fn command(ctx: &Ctx) -> Outcome {
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let mark = ctx.args.iter().any(|a| a == "--mark-seen");
    let text_only = ctx.text || ctx.args.iter().any(|a| a == "--text");
    if mark {
        if let Err(e) = mark_seen(&lib.root) {
            return fail(1, e, "check .local permissions");
        }
    }
    let data = match if text_only { collect(&lib.root) } else { write_index(&lib.root).map(|(_, d)| d) } {
        Ok(d) => d,
        Err(e) => return fail(1, e, "check library permissions"),
    };
    let text = render_text(&data);
    let page = lib.root.join(INDEX_HTML);
    Outcome {
        code: 0,
        verdict: format!("overview: {} projects, {} teams ({} unpushed, {} new)", data.projects.len(), data.teams.len(), data.unpushed_count, data.new_team_count),
        text,
        next: if mark { "read state updated in .local/overview-seen.toml".into() } else { format!("open {}", page.display()) },
        data: json!({
            "page": (!text_only).then(|| page.display().to_string()),
            "unpushed": data.unpushed_count,
            "new": data.new_team_count,
            "projects": data.projects.len(),
            "teams": data.teams.len(),
        }),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev_8_escapes_html_and_refuses_bad_schemes() {
        assert_eq!(escape_html("<script>alert(\"x\")</script>"), "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;");
        assert!(safe_pointer_url("javascript:alert(1)").is_none());
        assert!(safe_pointer_url("data:text/html,hi").is_none());
        assert!(safe_pointer_url("file:///etc/passwd").is_none());
        assert!(safe_pointer_url("https://example.com/a.svg").is_none());
        assert_eq!(safe_pointer_url("https://example.com/doc").as_deref(), Some("https://example.com/doc"));
    }

    #[test]
    fn rev_8_text_and_html_parity_and_zero_team_calm_state() {
        let tmp = tempfile::tempdir().unwrap();
        let (path, data) = write_index(tmp.path()).unwrap();
        assert!(path.is_file());
        let html = fs::read_to_string(&path).unwrap();
        let text = render_text(&data);
        assert!(html.contains("[! 0 unpushed]"));
        assert!(html.contains("[· 0 new]"));
        assert!(text.contains("[! 0 unpushed]"));
        assert!(text.contains("[· 0 new]"));
        assert!(html.contains("No teams joined yet."));
        assert!(html.contains("Read state stays on this machine."));
    }
}
