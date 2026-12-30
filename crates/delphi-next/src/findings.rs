//! `delphi finding save` (LIB-10, LIB-3, LIB-18 to LIB-22, GUARD-4):
//! write one checked finding file into the current project's section without overwriting.

use crate::check::{Finding, Level};
use crate::cli::{fail, Ctx, Outcome};
use crate::library::{Library, Record};
use crate::project::Place;
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

const USAGE_HINT: &str = "run `delphi finding save --question <text> --conclusion <text> --status confirmed|likely|ruled_out|open --evidence <pointer>`";
const MAX_SLUG_LEN: usize = 60;

/// Printed where work is about to be relied on (CHK-13): code finds a bad pointer, only a reader who did not write it finds a lost condition.
pub const OFFER: &str = "Before a decision or other people's work rests on it, start a worker that did not write it to check it against the whole source: `delphi skill show fresh-read`";

#[derive(Debug, Clone)]
pub struct SaveRequest<'a> {
    pub question: &'a str,
    pub conclusion: &'a str,
    pub status: &'a str,
    pub evidence: &'a [String],
    /// What backs up what stands already (LIB-27).
    pub corroborates: &'a [String],
    /// Each hypothesis ruled out, ending with the pointer to the evidence against it.
    pub ruled_out: &'a [String],
    pub title: Option<&'a str>,
    pub also_called: Option<&'a str>,
    /// The last day it holds, for what stops being true by itself (LIB-10).
    pub valid_until: Option<&'a str>,
    pub body: Option<&'a str>,
    /// The rules and project paths the finding concerns, by which recall finds it.
    pub rules: &'a [String],
    pub paths: &'a [String],
}

#[derive(Debug, Clone)]
pub struct Saved {
    pub path: PathBuf,
    pub status: String,
    pub conclusion: String,
    pub project: String,
    pub line: String,
    /// What the check failed or noted in a finding that was saved all the same.
    pub said: Vec<Finding>,
    /// The strict look at a finding that was to be confirmed (CHK-24).
    pub look: String,
    /// Whether it was to be confirmed, whatever status it then got (LIB-27).
    pub asked: bool,
    /// What it lacks for that.
    pub lacks: Vec<String>,
    /// What else there is to say of what it rests on, a line each.
    pub ground: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum SaveError {
    Invalid { detail: String, next: String },
    FailedCheck { findings: Vec<Finding> },
}

impl SaveError {
    fn invalid(detail: impl Into<String>, next: impl Into<String>) -> Self {
        Self::Invalid { detail: detail.into(), next: next.into() }
    }
}

fn check_frontmatter_value(name: &str, value: &str) -> Result<(), SaveError> {
    if value.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')) {
        return Err(SaveError::invalid(
            format!("`--{name}` cannot contain line breaks or control characters"),
            USAGE_HINT,
        ));
    }
    if value.trim().is_empty() {
        return Err(SaveError::invalid(format!("`--{name}` must not be empty"), USAGE_HINT));
    }
    Ok(())
}

fn quote_yaml(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Lowercase ASCII letters, digits and hyphens, at most 60 characters, cut at a word.
pub(crate) fn slug(raw: &str) -> String {
    let mut s = String::new();
    let mut prev_dash = false;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !s.is_empty() {
            s.push('-');
            prev_dash = true;
        }
    }
    let s = s.trim_end_matches('-');
    let cut = if s.len() <= MAX_SLUG_LEN {
        s
    } else if s.as_bytes()[MAX_SLUG_LEN] == b'-' {
        &s[..MAX_SLUG_LEN]
    } else {
        match s[..MAX_SLUG_LEN].rfind('-') {
            Some(pos) if pos > 0 => &s[..pos],
            _ => &s[..MAX_SLUG_LEN],
        }
    };
    if cut.is_empty() { "finding".to_string() } else { cut.to_string() }
}

/// Normalize one `--evidence` value into the bracketed form `check_finding` reads.
/// A pointer already in brackets is accepted as it is.
pub(crate) fn normalize_evidence(raw: &str) -> String {
    let trimmed = raw.trim();
    if !crate::check::evidence_pointers(trimmed).is_empty()
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        return trimmed.to_string();
    }
    if !trimmed.contains('[') && !trimmed.contains(']') {
        if trimmed.starts_with("s-") || trimmed.to_ascii_lowercase().starts_with("source:") {
            return format!("[{trimmed}]");
        }
        if crate::answer::pointer(trimmed).is_some() {
            return format!("[source: {trimmed}]");
        }
    }
    trimmed.to_string()
}

/// The same, with a document of the project, a commit, an output of `test` or the id of a decision or an answer that is named without
/// brackets put into them, and a line of the operator's own words turned into its id (LIB-27).
pub(crate) fn bracketed(lib: &Library, repo: &Path, section: &str, raw: &str) -> String {
    let out = normalize_evidence(raw);
    let whole = !out.contains(['[', ']']) && (repo.join(out.trim_start_matches("./")).is_file() || crate::ground::commit_id(&out).is_some() || crate::operators_words::is_id(&out) || crate::check::names_a_whole(lib, repo, &out));
    crate::operators_words::by_id(lib, repo, section, &if whole { format!("[source: {out}]") } else { out })
}

/// The last word of a text, as it stands and without the signs around it. A word that names an existing file stays whole even when its
/// name holds a comma or a semicolon; only otherwise is it cut there.
fn last_word<'a>(text: &'a str, roots: &[&Path]) -> (&'a str, &'a str) {
    let trimmed = text.trim();
    let strip = |s: &'a str| s.trim_start_matches(['(', '"', '\'']).trim_end_matches(['.', ',', ';', ':', ')', '"', '\'', '!', '?']);
    let names_file = |w: &str| {
        crate::answer::pointer(w).is_some_and(|(p, ..)| {
            let rel = crate::answer::clean_path(&p);
            roots.iter().any(|r| r.join(&rel).is_file())
        })
    };
    let ws = trimmed.rfind(char::is_whitespace).map_or(0, |i| i + trimmed[i..].chars().next().map_or(0, char::len_utf8));
    let tail = &trimmed[ws..];
    if names_file(strip(tail)) {
        return (tail, strip(tail));
    }
    let base = tail.trim_end_matches([',', ';']);
    if let Some(at) = base.match_indices([',', ';']).map(|(i, c)| i + c.len()).find(|&at| names_file(strip(&tail[at..]))) {
        let last = &tail[at..];
        return (last, strip(last));
    }
    let start = base.rfind([',', ';']).map_or(0, |i| i + base[i..].chars().next().map_or(0, char::len_utf8));
    let last = &tail[start..];
    (last, strip(last))
}

/// One `--ruled-out` value as `check_finding` reads it: a last word that reads as a pointer gets its brackets, so that it is looked up
/// whatever stands before it, and so does each one before it that a comma, a semicolon, "and" or "&" joins to it. Any other word belongs
/// to the hypothesis. A time such as 12:30 is no pointer. Also returns the bare words that were bracketed here.
fn normalize_ruled_out(raw: &str, roots: &[&Path]) -> (String, Vec<String>) {
    let mut text = raw.trim().to_string();
    let mut added = Vec::new();
    let mut end = text.len();
    loop {
        let head = text[..end].trim_end();
        let (last, word) = last_word(head, roots);
        let at = head.len() - last.len();
        // One that has its brackets already is looked up as it is.
        let start = if let Some(open) = word.ends_with(']').then(|| head.rfind('[')).flatten() {
            open
        } else {
            let pointer = normalize_evidence(word);
            let time = word.starts_with(|c: char| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_digit() || c == ':');
            if time || pointer == word || crate::check::evidence_pointers(&pointer).is_empty() {
                return (text, added);
            }
            let from = at + last.find(word).unwrap_or(0);
            let to = from + word.len();
            // A bracket that opens and closes around this one alone is no end of the list.
            let start = if last.contains(')') { at } else { from };
            added.push(word.to_string());
            text.replace_range(from..to, &pointer);
            start
        };
        let before = text[..start].trim_end();
        let (joint, _) = last_word(before, &[]);
        end = match joint {
            _ if before.ends_with([',', ';']) => before.len(),
            "and" | "&" => before.len() - joint.len(),
            _ => return (text, added),
        };
    }
}

fn render_markdown(
    title: &str,
    project_id: &str,
    date: &str,
    req: &SaveRequest<'_>,
    (evidence, read_in_part, lines_of): (&[String], &[String], &[String]),
    folder: Option<&Path>,
    body: &str,
) -> String {
    let status_val = if matches!(req.status, "confirmed" | "likely" | "ruled_out" | "open") {
        req.status.to_string()
    } else {
        quote_yaml(req.status)
    };
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", quote_yaml(title)));
    out.push_str(&format!("project: {}\n", quote_yaml(project_id)));
    out.push_str(&format!("status: {status_val}\n"));
    out.push_str(&format!("date: {date}\n"));
    out.push_str(&format!("question: {}\n", quote_yaml(req.question)));
    out.push_str(&format!("conclusion: {}\n", quote_yaml(req.conclusion)));
    if let Some(names) = req.also_called {
        out.push_str(&format!("also_called: {}\n", quote_yaml(names)));
    }
    if let Some(day) = req.valid_until {
        out.push_str(&format!("valid_until: {day}\n"));
    }
    if let Some(folder) = folder {
        out.push_str(&format!("folder: {}\n", quote_yaml(&folder.display().to_string())));
    }
    for (name, items) in [("evidence", evidence), ("corroborates", req.corroborates), ("read_in_part", read_in_part), (crate::ground::LINES_OF, lines_of), ("ruled_out", req.ruled_out), ("rules", req.rules), ("paths", req.paths)] {
        if !items.is_empty() {
            out.push_str(&format!("{name}:\n"));
            items.iter().for_each(|item| out.push_str(&format!("  - {}\n", quote_yaml(item))));
        }
    }
    out.push_str("---\n");
    out.push_str(body);
    out
}

/// Atomically create a new file `<dir>/<base_stem>.md` (or `-2.md`, `-3.md`, ...) without ever overwriting.
fn write_new_atomic(dir: &Path, base_stem: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let nonce = crate::messaging::random_hex(6)?;
    let tmp = dir.join(format!(".{base_stem}.{}.{}.tmp", std::process::id(), nonce));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    let write_res = f.write_all(bytes).and_then(|()| f.sync_all());
    drop(f);
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", tmp.display()));
    }
    for n in 1..=10_000usize {
        let name = if n == 1 { format!("{base_stem}.md") } else { format!("{base_stem}-{n}.md") };
        let candidate = dir.join(&name);
        match std::fs::hard_link(&tmp, &candidate) {
            Ok(()) => {
                let _ = std::fs::remove_file(&tmp);
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("cannot install {}: {e}", candidate.display()));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(format!("too many findings already exist for `{base_stem}`"))
}

/// The folder a saved finding's file pointers are read from: its project's own (LIB-10), or the one an `unfiled` finding names. Where
/// neither is known, the folder given or the one this runs in.
pub(crate) fn folder_of(ctx: &Ctx, lib: &Library, rel: &str) -> PathBuf {
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let section = crate::library::section_of(rel).unwrap_or(crate::project::UNFILED);
    let place = crate::cli::library_and_place(ctx, &here).map_or(Place::None, |(_, place)| place);
    match &place {
        Place::Known { id, folder, .. } if id == section => return folder.clone(),
        _ if ctx.repo.is_some() => return here,
        _ => {}
    }
    let named = lib.read(rel).and_then(|r| r.front.text("folder").map(PathBuf::from)).filter(|f| section == crate::project::UNFILED && f.is_dir());
    let registered = || crate::recall::lesson_folder(&crate::project::load_registry(&lib.root).ok()?, section, &place);
    named.or_else(registered).unwrap_or(here)
}

/// A path as recall compares it: from the project's folder, with no `./` before it and no `/` after it.
fn project_path(repo: &Path, path: &str) -> Option<String> {
    let root = repo.canonicalize().ok()?;
    let real = root.join(path).canonicalize().ok()?;
    let rel = real.strip_prefix(&root).ok()?.to_str()?;
    (!rel.is_empty()).then(|| rel.to_string())
}

/// LIB-27: a source on which at least two findings rest already, and that nobody read in full, should be read whole. It stops nothing.
fn much_on_one(lib: &Library, project_id: &str, repo: &Path, ends: &[crate::ground::Line]) -> Vec<String> {
    let short = crate::ground::not_in_full(ends);
    if short.is_empty() {
        return Vec::new();
    }
    // One that keeps nothing: what other findings name is neither saved nor spoken of here.
    let ground = crate::ground::Ground::new(lib, project_id, Some(repo));
    let findings = lib.files().into_iter().filter(|f| crate::library::kind_of(f) == Some("findings")).filter_map(|f| lib.read(&f));
    let others: Vec<Vec<(String, String)>> = findings.map(|rec| crate::ground::not_in_full(&ground.of_any(&rec))).collect();
    let nth = |n: usize| format!("{n}{}", match (n % 10, n % 100) { (1, m) if m != 11 => "st", (2, m) if m != 12 => "nd", (3, m) if m != 13 => "rd", _ => "th" });
    let asks = |(id, name): &(String, String)| {
        let n = 1 + others.iter().filter(|o| o.iter().any(|(other, _)| other == id)).count();
        (n > 2).then(|| format!("This is the {} finding here that rests on {name}, which was not read in full: read all of it, `delphi library read {}`", nth(n), if name.starts_with("s-") { name.clone() } else { crate::capture::shell_quote(name) }))
    };
    short.iter().filter_map(asks).collect()
}

/// Validate, run `check_finding` on, and atomically write one finding into `projects/<project_id>/findings/`.
pub fn save(
    lib: &Library,
    repo: &Path,
    project_id: &str,
    project_name: &str,
    req: &SaveRequest<'_>,
) -> Result<Saved, SaveError> {
    if req.valid_until.is_some_and(|day| !crate::decisions::is_real_date(day) || *day < *crate::decisions::today()) {
        return Err(SaveError::invalid("`--valid-until` takes the last day it holds, as YYYY-MM-DD, no earlier than today", "take the day from the source or the operator; with none known, leave it out and say \"as of\" with a date in the conclusion"));
    }
    check_frontmatter_value("question", req.question)?;
    check_frontmatter_value("conclusion", req.conclusion)?;
    check_frontmatter_value("status", req.status)?;
    if let Some(t) = req.title {
        check_frontmatter_value("title", t)?;
    }
    let names = req.also_called.map(crate::decisions::normalize_names).transpose().map_err(|e| SaveError::invalid(e, USAGE_HINT))?;
    let req = &SaveRequest { also_called: names.as_deref(), ..req.clone() };
    if req.evidence.is_empty() {
        return Err(SaveError::invalid("finding save needs at least one --evidence <pointer>", USAGE_HINT));
    }
    let mut evidence = Vec::with_capacity(req.evidence.len());
    for raw in req.evidence {
        check_frontmatter_value("evidence", raw)?;
        evidence.push(bracketed(lib, repo, project_id, raw));
    }

    let mut backed = Vec::with_capacity(req.corroborates.len());
    for raw in req.corroborates {
        check_frontmatter_value("corroborates", raw)?;
        backed.push(bracketed(lib, repo, project_id, raw));
    }
    let mut ruled_out = Vec::with_capacity(req.ruled_out.len());
    let mut auto_ruled_out = Vec::new();
    for raw in req.ruled_out {
        check_frontmatter_value("ruled-out", raw)?;
        let (norm, added) = normalize_ruled_out(raw, &[repo, &lib.root]);
        ruled_out.push(norm);
        auto_ruled_out.extend(added);
    }

    for rule in req.rules {
        check_frontmatter_value("rule", rule)?;
    }
    let mut paths = Vec::with_capacity(req.paths.len());
    for path in req.paths {
        check_frontmatter_value("path", path)?;
        paths.push(project_path(repo, path).ok_or_else(|| SaveError::invalid(format!("the project has no `{path}`"), "give each --path as it is from the project's folder"))?);
    }
    let req = &SaveRequest { paths: &paths, corroborates: &backed, ruled_out: &ruled_out, ..req.clone() };

    let title = req.title.unwrap_or(req.conclusion);
    let date = crate::decisions::today();
    let stem = format!("{date}-{}", slug(title));
    let body = match req.body {
        Some(raw) => {
            if raw.is_empty() || raw.ends_with('\n') {
                raw.to_string()
            } else {
                format!("{raw}\n")
            }
        }
        None => format!("# {title}\n\n{}\n", req.conclusion),
    };
    // `unfiled` has no folder of its own, so the finding says which one its file pointers are read from.
    let folder = (project_id == crate::project::UNFILED).then(|| repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf()));
    let content = render_markdown(title, project_id, &date, req, (&evidence, &[], &[]), folder.as_deref(), &body);

    let check_rel = format!("projects/{project_id}/findings/{stem}.md");
    let (front, body_part) = crate::frontmatter::split(&content);
    let rec = Record { rel: check_rel.clone(), front, body: body_part.to_string() };
    let (strict, checked): (Vec<Finding>, Vec<Finding>) = crate::check::check_finding(lib, repo, &check_rel, &rec).into_iter().partition(|f| f.rule == crate::numbers::STRICT);
    // What its own words fail stops only a finding that would be called confirmed: the others are saved, and the check goes on saying it.
    let (failed, said): (Vec<Finding>, Vec<Finding>) =
        checked.into_iter().filter(|f| f.level != Level::Checked).partition(|f| f.level == Level::Failed && (f.rule == "LIB-10" || req.status == "confirmed"));
    if !failed.is_empty() {
        // A bare word at the end of `--ruled-out`, or joined to its evidence by `,`, `;`, `and` or `&`, was read as a pointer.
        let why = |f: Finding| {
            if auto_ruled_out.iter().any(|w| w.starts_with("s-") && f.reason.starts_with(&format!("`{w}` names no source"))) {
                Finding { reason: f.reason + ". A last word of `--ruled-out` that opens with `s-` is read as a source id", ..f }
            } else if auto_ruled_out.iter().any(|w| f.reason.starts_with(&format!("`{w}` does not resolve"))) {
                Finding { reason: f.reason + ". A word at the end of `--ruled-out`, or before a comma, semicolon, `and` or `&` ahead of it, is read as a pointer", ..f }
            } else {
                f
            }
        };
        let failed: Vec<Finding> = failed.into_iter().map(why).collect();
        return Err(SaveError::FailedCheck { findings: failed.into_iter().chain(said).collect() });
    }

    crate::library_ignore::ensure(&lib.root).map_err(|e| {
        SaveError::invalid(
            format!("cannot prepare library {}: {e}", lib.root.display()),
            "check the library folder's permissions",
        )
    })?;
    let findings_dir = lib.root.join("projects").join(project_id).join("findings");
    std::fs::create_dir_all(&findings_dir).map_err(|e| {
        SaveError::invalid(
            format!("cannot create {}: {e}", findings_dir.display()),
            "check the library folder's permissions",
        )
    })?;
    // LIB-27: what it rests on, followed to its end. Only now, so that a finding that is refused leaves nothing behind.
    let ground = crate::ground::Ground::new(lib, project_id, Some(repo)).keeping();
    let ends = ground.of(&rec);
    let lacks = if req.status == "confirmed" { crate::ground::lacks(&ends) } else { Vec::new() };
    let mut about: Vec<String> = if lacks.is_empty() { Vec::new() } else { vec![format!("Saved as likely, not as confirmed. What it lacks:\n- {}", lacks.join("\n- "))] };
    about.extend(crate::ground::counted(&ends));
    about.extend(crate::ground::counted_in_part(&ends));
    about.extend(crate::ground::nothing_outside(&ends));
    about.extend(much_on_one(lib, project_id, repo, &ends));
    if crate::ground::only_lines(&ends) {
        about.push(crate::ground::LINES_SHOW.into());
    }
    about.extend(crate::ground::about_words(&ends));
    about.extend(ground.taken().iter().map(|path| format!("{}: {}", crate::status::clean(path), crate::ground::NOT_KNOWN_TO_BE_MADE)));
    // A file that was renamed and then changed is known by neither path nor text: the listed files that are gone may be it.
    if !ground.taken().is_empty() {
        let gone = crate::made::gone(lib, project_id, repo);
        if !gone.is_empty() {
            about.push(format!("Listed files that are gone: {}", gone.iter().map(|g| crate::status::clean(g)).collect::<Vec<_>>().join(", ")));
        }
    }
    let status = if lacks.is_empty() { req.status } else { "likely" };
    let in_part = if status == "confirmed" { crate::ground::long_in_part(&ends) } else { Vec::new() };
    let content = render_markdown(title, project_id, &date, &SaveRequest { status, ..req.clone() }, (&evidence, &in_part, &ground.texts_of_lines(&rec)), folder.as_deref(), &body);
    let path = write_new_atomic(&findings_dir, &stem, content.as_bytes())
        .map_err(|e| SaveError::invalid(e, "check the library folder's permissions"))?;

    let look = if req.status == "confirmed" { crate::numbers::look(&[crate::numbers::Looked { file: path.display().to_string(), answer: false, findings: strict }]) } else { String::new() };
    let line = format!(
        "Saved finding: \"{}\" ({}, project {}{})",
        req.conclusion,
        status,
        crate::status::clean(project_name),
        req.valid_until.map_or(String::new(), |day| format!(", valid until {day}"))
    );
    Ok(Saved {
        path,
        status: status.to_string(),
        conclusion: req.conclusion.to_string(),
        project: project_id.to_string(),
        line,
        said,
        look,
        asked: req.status == "confirmed",
        lacks,
        ground: about,
    })
}

/// CLI handler for `delphi finding save`.
pub fn run(ctx: &Ctx) -> Outcome {
    match ctx.args.first().map(String::as_str) {
        Some("save") => run_save(ctx),
        _ => fail(2, "unknown finding command", USAGE_HINT),
    }
}

fn run_save(ctx: &Ctx) -> Outcome {
    let from_stdin = match ctx.args.as_slice() {
        [_] => false,
        [_, dash] if dash == "-" => true,
        _ => {
            return fail(
                2,
                "finding save takes no positional arguments except an optional `-` for standard input",
                USAGE_HINT,
            );
        }
    };
    let Some(question) = ctx.question.as_deref() else {
        return fail(2, "finding save needs --question <text>", USAGE_HINT);
    };
    let Some(conclusion) = ctx.conclusion.as_deref() else {
        return fail(2, "finding save needs --conclusion <text>", USAGE_HINT);
    };
    let Some(status) = ctx.status.as_deref() else {
        return fail(2, "finding save needs --status confirmed|likely|ruled_out|open", USAGE_HINT);
    };
    if ctx.evidence.is_empty() {
        return fail(2, "finding save needs at least one --evidence <pointer>", USAGE_HINT);
    }

    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match crate::cli::library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    // What is learned in a folder with no project is kept, as a capture is (LIB-18); every search reads `unfiled`.
    let (project_id, project_name) = match &place {
        Place::Known { id, name, .. } => (id.as_str(), name.as_str()),
        Place::None => (crate::project::UNFILED, crate::project::UNFILED),
        _ => return fail(2, place.status_line(), place.next()),
    };

    let folder = match &place {
        Place::Known { folder, .. } => folder.clone(),
        _ => folder,
    };

    let stdin_body = if from_stdin {
        match crate::decisions::read_stdin_bounded("finding") {
            Ok(body) => Some(body),
            Err(e) => return fail(2, e, "pass UTF-8 body text on standard input"),
        }
    } else {
        None
    };

    let req = SaveRequest {
        question,
        conclusion,
        status,
        evidence: &ctx.evidence,
        corroborates: &ctx.corroborates,
        ruled_out: &ctx.ruled_out,
        title: ctx.title.as_deref(),
        also_called: ctx.also_called.as_deref(),
        valid_until: ctx.valid_until.as_deref(),
        body: stdin_body.as_deref(),
        rules: &ctx.rules,
        paths: &ctx.paths,
    };

    match save(&lib, &folder, project_id, project_name, &req) {
        Ok(saved) => {
            if let Err(e) = crate::project::settle(&lib.root, &place) {
                return fail(2, e, "fix or restore `.local/projects.toml` in the library");
            }
            let mut text = format!("{}\n{}\n", saved.line, saved.path.display());
            text.extend(saved.ground.iter().map(|l| format!("{l}\n")));
            text.extend(saved.said.iter().map(|f| f.line_text() + "\n"));
            if saved.asked {
                text.push_str(&crate::final_check::on_a_conclusion(&lib, &saved));
            }
            text.push_str(&saved.look);
            if let Some(note) = crate::index_note::refresh_note(&lib, &place) {
                text.push_str(&note);
                text.push('\n');
            }
            Outcome {
                code: 0,
                text,
                verdict: format!("saved finding ({})", saved.status),
                next: if saved.status == "confirmed" { format!("tell the operator that line. {OFFER}") } else if saved.asked { "tell the operator that line; do what is named above, then save it again as confirmed: that makes a new finding, and this one stays".into() } else { "tell the operator that line".into() },
                data: json!({
                    "path": saved.path,
                    "status": saved.status,
                    "conclusion": saved.conclusion,
                    "project": saved.project,
                    "valid_until": ctx.valid_until,
                    "findings": saved.said.iter().map(Finding::to_json).collect::<Vec<_>>(),
                    "strict": saved.look,
                    "lacks_for_confirmed": saved.lacks,
                    "ground": saved.ground,
                }),
                word: None,
                exact: false,
            }
        }
        Err(SaveError::Invalid { detail, next }) => fail(2, detail, next),
        Err(SaveError::FailedCheck { findings }) => {
            let text: String = findings.iter().map(|f| format!("{}\n", f.line_text())).collect();
            let failed: Vec<&Finding> = findings.iter().filter(|f| f.level == Level::Failed).collect();
            let reasons: Vec<&str> = failed.iter().map(|f| f.reason.as_str()).collect();
            Outcome {
                code: 1,
                text,
                verdict: format!("finding failed check: {}; nothing written", reasons.join("; ")),
                next: if failed.iter().all(|f| f.rule != "LIB-10") { "mend each, or save it with `--status likely`".into() } else { "fix the failed fields or evidence pointers, then run `delphi finding save` again".into() },
                data: json!({
                    "findings": findings.iter().map(Finding::to_json).collect::<Vec<_>>(),
                }),
                word: Some("failed"),
                exact: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_10_slug_lowercases_cuts_at_word_and_falls_back() {
        assert_eq!(slug("Estuary Tide Lag: 62m!"), "estuary-tide-lag-62m");
        assert_eq!(slug("  ---!!!---  "), "finding");

        let exact_boundary = format!("{} extra", "a".repeat(60));
        assert_eq!(slug(&exact_boundary), "a".repeat(60));

        let word_cut = "harbour wall measurements confirm a consistent sixty two minute tidal lag across spring";
        let cut = slug(word_cut);
        assert!(cut.len() <= 60, "{cut} ({})", cut.len());
        assert_eq!(cut, "harbour-wall-measurements-confirm-a-consistent-sixty-two");

        let single_long = "x".repeat(75);
        assert_eq!(slug(&single_long), "x".repeat(60));
    }

    #[test]
    fn lib_10_normalize_evidence_brackets_bare_pointers_and_keeps_bracketed() {
        assert_eq!(normalize_evidence("s-tide-1"), "[s-tide-1]");
        assert_eq!(normalize_evidence("[s-tide-1]"), "[s-tide-1]");
        assert_eq!(normalize_evidence("src/tide.rs#L1"), "[source: src/tide.rs#L1]");
        assert_eq!(normalize_evidence("src/tide.rs#L1-L5"), "[source: src/tide.rs#L1-L5]");
        assert_eq!(normalize_evidence("[source: src/tide.rs#L1-L5]"), "[source: src/tide.rs#L1-L5]");
        assert_eq!(normalize_evidence("Harbour table [s-tide-1]"), "Harbour table [s-tide-1]");
    }

    #[test]
    fn lib_10_frontmatter_quotes_hard_characters_for_round_trip() {
        let req = SaveRequest {
            question: "- Why: \"a\" \\ b?",
            conclusion: "- Found: \"x:y\" at C:\\tmp\\z\\",
            status: "confirmed",
            corroborates: &[],
            evidence: &[],
            ruled_out: &[],
            valid_until: None,
            also_called: Some("live socket, WebSocket"),
            title: Some("- Title: \"quoted\" \\ C:\\path"),
            body: None,
            rules: &[],
            paths: &[],
        };
        let evidence = vec!["[s-tide-1]".to_string(), "[source: src/tide.rs#L1-L2]".to_string()];
        let md = render_markdown(req.title.unwrap(), "alpha-123456", "2026-12-26", &req, (&evidence, &[], &[]), None, "# Heading\n");
        let (front, body) = crate::frontmatter::split(&md);
        assert_eq!(front.text("title"), Some("- Title: \"quoted\" \\ C:\\path"));
        assert_eq!(front.text("project"), Some("alpha-123456"));
        assert_eq!(front.text("status"), Some("confirmed"));
        assert_eq!(front.text("date"), Some("2026-12-26"));
        assert_eq!(front.text("question"), Some("- Why: \"a\" \\ b?"));
        assert_eq!(front.text("conclusion"), Some("- Found: \"x:y\" at C:\\tmp\\z\\"));
        assert_eq!(front.list("evidence"), evidence);
        assert_eq!(front.text("also_called"), Some("live socket, WebSocket"));
        assert_eq!(body, "# Heading\n");
    }
}
