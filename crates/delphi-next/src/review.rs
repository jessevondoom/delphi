//! `spec review` (REV-1, REV-2, REV-3, REV-5, REV-6, REV-7): the pages on which a person reviews the changes of a document, and the operator
//! dashboard over them. The Python scripts of the release's `dashboard/` folder make the pages, wait for Submit and file the
//! answers to a review; answers to questions go into the open list (`open.rs`). This finds the project's section, the scripts and a Python that can run them, and says how it went.

use crate::cli::{fail, Ctx, Outcome};
use crate::library::Library;
use crate::project::Place;
use crate::wait::{self, Bounds, End};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The scripts' folder in a release.
const SCRIPTS: &str = "dashboard";
const WITHOUT: &str = "Everything else in Delphi works without it. Show the changes in the session instead; an answer given there counts as much";
/// How long making pages or filing answers may take.
const LIMIT: Duration = Duration::from_secs(120);
const LONGEST_WAIT: f64 = 1440.0;

/// Apple's developer folder, when one is installed. Without it, starting `/usr/bin/python3` or `/usr/bin/git` opens an installer window;
/// asking `xcode-select` does not.
fn developer_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let o = Command::new("/usr/bin/xcode-select").arg("-p").output().ok().filter(|o| o.status.success())?;
        Some(PathBuf::from(String::from_utf8(o.stdout).ok()?.trim())).filter(|d| d.is_dir())
    })
    .as_deref()
}

/// Every program of this name on the PATH and in the two folders a host's PATH often lacks, in that order. Relative folders are left out,
/// so nothing in the current folder is started, and one of Apple's stand-ins gives way to the program it would start.
fn programs(name: &str) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let alone = cfg!(debug_assertions) && std::env::var_os("DELPHI_NEXT_TEST_PATH_ONLY").is_some();
    let more = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].iter().filter(|_| !alone).map(PathBuf::from);
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in std::env::split_paths(&path).chain(more).filter(|d| d.is_absolute()) {
        let Ok(real) = dir.join(name).canonicalize() else { continue };
        out.extend(startable(&dir.join(name), &real, name, developer_dir).filter(|p| !out.contains(p)));
    }
    out
}

/// The program to start for one that was found: itself, by the name it was found under, since a version manager looks at that; or for
/// Apple's stand-in the one in the developer folder, and none without that folder.
fn startable<'a>(found: &Path, real: &Path, name: &str, developer: impl Fn() -> Option<&'a Path>) -> Option<PathBuf> {
    if cfg!(target_os = "macos") && real.starts_with("/usr/bin") {
        return developer().map(|d| d.join("usr/bin").join(name)).filter(|p| p.is_file());
    }
    real.is_file().then(|| found.to_path_buf())
}

/// Python set so that nothing in the current folder, the person's own packages or their Python settings is loaded (`-I`, `-S`), and
/// nothing is written into the release (`-B`).
fn python_options(c: &mut Command) -> &mut Command {
    c.args(["-I", "-S", "-B", "-X", "utf8"])
}

/// A time that all of a command's own steps share, and what a limit or a stop of one of them leaves behind (WAIT: the progress line).
#[derive(Clone, Copy)]
pub(crate) struct Within {
    pub(crate) end: Instant,
    pub(crate) kept: &'static str,
}

impl Within {
    fn left(&self) -> Duration {
        self.end.saturating_duration_since(Instant::now())
    }
}

/// A Python that can run the scripts: 3.9 or later. With `within`, the look takes no longer than what is left of it.
fn python(within: Option<&Within>) -> Result<PathBuf, String> {
    let (mut old, mut mute) = (Vec::new(), false);
    for program in programs("python3") {
        let limit = within.map_or(Duration::from_secs(20), |w| w.left().min(Duration::from_secs(20)));
        if limit.is_zero() {
            mute = true;
            break;
        }
        let kept = within.map_or("", |w| w.kept);
        let Ok(o) = wait::output(python_options(&mut Command::new(&program)).args(["-c", "import sys; print('%d.%d' % sys.version_info[:2])"]), "looking for Python", limit, kept) else {
            mute = true;
            continue;
        };
        let version = String::from_utf8_lossy(&o.stdout).trim().to_string();
        match version.split_once('.').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))) {
            Some(v) if v >= (3, 9) => return Ok(program),
            Some(_) => old.push(version),
            None => {}
        }
    }
    Err(match (old.first(), mute) {
        (Some(v), _) => format!("spec review needs Python 3.9 or later; this computer has {v}. {WITHOUT}"),
        (None, true) => format!("spec review needs Python 3.9 or later, and the one on this computer did not answer in time. {WITHOUT}"),
        (None, false) => format!("spec review needs Python 3.9 or later, and this computer has none. {WITHOUT}"),
    })
}

fn opened(page: &str) -> bool {
    let name = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let Some(program) = on_path(name) else { return false };
    wait::output(Command::new(program).arg(page), "opening the page", Duration::from_secs(20), "").is_ok_and(|o| o.status.success())
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| p.is_file())
}

const USAGE: &str = "run `delphi help spec review`";
/// Where a project's section keeps the pages.
pub(crate) const FOLDER: &str = "reviews";
/// The longest text of answers.
const LONGEST: u64 = 1 << 20;

/// A script of the release, ready to start for the section of this place, and that section's folder of pages; or why not, and what to do.
fn script(ctx: &Ctx, library: &Library, place: &Place, name: &str, within: Option<&Within>) -> Result<(Command, PathBuf), (String, String)> {
    let scripts = crate::cli::release(ctx).map_err(|e| (e, "pass --release-dir <dir>".to_string()))?.dir.join(SCRIPTS);
    if !scripts.is_dir() {
        return Err((format!("this release has no {}", scripts.display()), "run `delphi setup --check`".into()));
    }
    let program = python(within).map_err(|e| (e, "ask the operator before installing Python (python.org, or `xcode-select --install` on a Mac)".to_string()))?;
    let id = place.section_id();
    let folder = library.root.join("projects").join(id).join(FOLDER);
    let keys = library.root.join(".local/reviews");
    let ready = if ctx.text { Ok(()) } else { crate::library_ignore::ensure(&library.root) };
    let make = |dir: &Path| if ctx.text { Ok(()) } else { std::fs::create_dir_all(dir) };
    ready
        .and_then(|_| make(&folder))
        .and_then(|_| make(&keys))
        .map_err(|e| (format!("cannot prepare {}: {e}", folder.display()), "check the library folder, then run the same command again".to_string()))?;
    let mut c = Command::new(&program);
    python_options(&mut c).arg(scripts.join(name));
    let git = programs("git").into_iter().next().unwrap_or_default();
    let project = if let Place::Known { name, .. } = place { name.as_str() } else { "No project" };
    for (key, value) in [("folder", folder.as_os_str()), ("keys", keys.join(format!("{id}.json")).as_os_str()), ("project", id.as_ref()), ("project-name", project.as_ref()), ("git", git.as_os_str())] {
        option(&mut c, key, value);
    }
    Ok((c, folder))
}

/// `--option=value`, so that a value that opens with a dash is not taken for an option.
fn option(c: &mut Command, name: &str, value: &std::ffi::OsStr) {
    let mut word = std::ffi::OsString::from(format!("--{name}="));
    word.push(value);
    c.arg(word);
}

/// Run a script to its end: what it printed, what it said was wrong, and its exit code. The open list is handed over for this run.
fn finish(ctx: &Ctx, library: &Library, place: &Place, mut c: Command, more: Value, limit: Duration) -> Result<(String, String, i32), String> {
    let (open_mark, list) = crate::open::page_data(library, place)?;
    let sites = crate::offered::page_data(library);
    let status = status_data(ctx, library, place);
    let mut input = json!({"mark": mark_with(&open_mark, &sites), "list": list, "sites": sites, "status": status});
    // A fault in the brand of the settings stops a page, never an answer from being filed: the scripts say it once that is done.
    let (key, value) = crate::brand::of_settings(ctx).map_or_else(|e| ("brand_fault", json!(e)), |b| ("brand", b));
    input[key] = value;
    if let (Some(all), Value::Object(more)) = (input.as_object_mut(), more) {
        all.extend(more);
    }
    let ran = wait::run(&mut c, &Bounds { input: input.to_string().as_bytes(), limit, max_bytes: 16 << 20, stop: Some(&ctx.stop), into: None }).map_err(|e| format!("Python could not be started: {e}"))?;
    match ran.end {
        End::Exited(status) => Ok((String::from_utf8_lossy(&ran.stdout).into_owned(), String::from_utf8_lossy(&ran.stderr).trim().to_string(), status.code().unwrap_or(2))),
        End::Stopped => Err("stopped".into()),
        _ => Err("the script did not end in time".into()),
    }
}

fn repo_of(place: &Place) -> Option<&Path> {
    match place {
        Place::Known { folder, .. } | Place::Copy { folder, .. } | Place::Unknown { folder, .. } => Some(folder.as_path()),
        Place::None | Place::Unreadable { .. } => None,
    }
}

fn is_delphi_repo(repo: &Path) -> bool {
    repo.join("spec/CORE.md").is_file() && repo.join("crates/delphi-next/Cargo.toml").is_file()
}

fn short_commit(s: &str) -> &str {
    let end = s.char_indices().nth(12).map_or(s.len(), |(i, _)| i);
    &s[..end]
}

fn status_built(repo: Option<&Path>) -> String {
    let Some(repo) = repo else { return "unknown".into() };
    let mut parts: Vec<String> = Vec::new();
    let core = repo.join("spec/CORE.md");
    if let Ok(text) = std::fs::read_to_string(&core) {
        let ix = crate::spec::compile(&text, &[]);
        if !ix.rules.is_empty() {
            let in_build = ix.rules.iter().filter(|r| r.is(crate::spec::IN_BUILD)).count();
            let not_built = ix.rules.iter().filter(|r| r.is(crate::spec::TAG)).count();
            let guidance = ix.rules.iter().filter(|r| r.is(crate::spec::GUIDANCE)).count();
            let built = ix.rules.len().saturating_sub(in_build + not_built + guidance);
            parts.push(format!("{} rules: {built} built, {in_build} in build, {not_built} not built, {guidance} guidance", ix.rules.len()));
        }
    }
    if let Ok(m) = crate::release::read(repo) {
        parts.push(format!("RELEASE.json {} (build {})", m.version, short_commit(&m.build)));
    } else if let Ok(meta) = std::fs::metadata(repo.join("target/release/delphi"))
        && meta.is_file()
    {
        parts.push(format!("target/release/delphi ({} bytes)", meta.len()));
    }
    if parts.is_empty() { "unknown".into() } else { parts.join("; ") }
}

fn local_git(git: &Path, repo: &Path, args: &[&str]) -> Option<String> {
    let mut c = Command::new(git);
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            c.env_remove(k);
        }
    }
    c.env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0");
    let o = c.args(["-C"]).arg(repo).args(["-c", "protocol.allow=never"]).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

fn status_on_main(repo: Option<&Path>) -> String {
    let Some(repo) = repo else { return "unknown".into() };
    let Some(git) = programs("git").into_iter().next() else { return "unknown".into() };
    let (Some(head), Some(main)) = (local_git(&git, repo, &["rev-parse", "--short=12", "HEAD"]), local_git(&git, repo, &["rev-parse", "--short=12", "refs/heads/main"])) else {
        return "unknown".into();
    };
    let branch = local_git(&git, repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "HEAD".into());
    if head == main {
        return format!("{branch} matches local main ({main})");
    }
    match local_git(&git, repo, &["rev-list", "--left-right", "--count", "refs/heads/main...HEAD"]).and_then(|c| {
        let mut it = c.split_whitespace();
        Some((it.next()?.parse::<u64>().ok()?, it.next()?.parse::<u64>().ok()?))
    }) {
        Some((behind, ahead)) => format!("{branch} ({head}) vs local main ({main}): {ahead} ahead, {behind} behind"),
        None => format!("{branch} ({head}) vs local main ({main})"),
    }
}

fn status_installed(ctx: &Ctx, repo: Option<&Path>) -> String {
    let Some(_repo) = repo.filter(|r| is_delphi_repo(r)) else { return "unknown".into() };
    let home = ctx.home.clone().or_else(|| std::env::var_os("HOME").map(PathBuf::from));
    let Some(home) = home else { return "unknown".into() };
    let current = home.join(".local/share/delphi/current");
    match crate::release::read(&current) {
        Ok(m) => format!("{} (build {})", m.version, short_commit(&m.build)),
        Err(_) => "unknown".into(),
    }
}

fn parse_probes_shown(text: &str) -> Vec<(String, String)> {
    let mut cols: Option<(usize, usize, usize)> = None;
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            cols = None;
            continue;
        }
        let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
        if cells.iter().all(|c| !c.is_empty() && c.bytes().all(|b| matches!(b, b'-' | b':' | b' '))) {
            continue;
        }
        if cols.is_none() {
            let lower: Vec<String> = cells.iter().map(|c| c.to_ascii_lowercase()).collect();
            let pos = |name: &str| lower.iter().position(|c| c == name);
            cols = match (pos("host"), pos("state"), pos("record")) {
                (Some(h), Some(s), Some(r)) => Some((h, s, r)),
                _ => None,
            };
            continue;
        }
        let Some((h, s, r)) = cols else { continue };
        let (Some(host), Some(state), Some(record)) = (cells.get(h), cells.get(s), cells.get(r)) else { continue };
        if *state == "shown" && !host.is_empty() && !record.is_empty() {
            let clean_rec = record.trim_matches('`').trim();
            if !clean_rec.is_empty() {
                out.push((host.to_string(), clean_rec.to_string()));
            }
        }
    }
    out
}

fn status_tried_live(repo: Option<&Path>) -> String {
    let Some(repo) = repo else { return "unknown".into() };
    let Ok(text) = std::fs::read_to_string(repo.join("probes/README.md")) else { return "unknown".into() };
    let rows = parse_probes_shown(&text);
    if rows.is_empty() {
        return "unknown".into();
    }
    let mut by_host: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = std::collections::BTreeMap::new();
    for (host, rec) in rows {
        by_host.entry(host).or_default().insert(rec);
    }
    by_host.into_iter().map(|(h, recs)| format!("{h}: {}", recs.into_iter().collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join("; ")
}

/// Deterministic local-only snapshot facts for the Status page (REV-5, ARCH-2).
/// The hash covers the displayed facts only; the `Snapshot generated` timestamp is added later and excluded.
fn status_data(ctx: &Ctx, library: &Library, place: &Place) -> Value {
    let repo = repo_of(place);
    let project_id = place.section_id();
    let unread = if project_id == crate::project::UNFILED {
        json!({"state": "empty"})
    } else {
        crate::messaging::status_unread(&library.root, project_id)
    };
    let summary = crate::summary::status_json(&library.root, project_id);
    let facts = json!({
        "built": status_built(repo),
        "on_main": status_on_main(repo),
        "installed": status_installed(ctx, repo),
        "tried_live": status_tried_live(repo),
        "unread": unread,
        "board": summary["board"],
        "log": summary["log"],
        "log_total": summary["log_total"],
    });
    let hash = crate::library::sha256_hex(facts.to_string().as_bytes());
    let mut out = facts;
    out["hash"] = json!(hash);
    out
}

/// The mark of everything the dashboard is made from: the open list, the lists of sites, and the sites on offer from what the work cited.
fn mark_with(open_mark: &str, sites: &Value) -> String {
    crate::library::sha256_hex(json!([open_mark, sites]).to_string().as_bytes())[..16].into()
}

fn mark(library: &Library, place: &Place, sites: &Value) -> Result<String, String> {
    Ok(mark_with(&crate::open::page_mark(library, place)?, sites))
}

/// Make the dashboard again after a change of the open list or of the list of who the operator relies on; with `if_behind` only when it does not show the list as it stands. Its path, or
/// `None` where there is nothing to show yet.
pub(crate) fn refresh(ctx: &Ctx, library: &Library, place: &Place, if_behind: bool) -> Result<Option<PathBuf>, String> {
    if place.is_unsettled() {
        return Ok(None);
    }
    let section = library.root.join("projects").join(place.section_id());
    let index = section.join(FOLDER).join("index.html");
    if !index.exists() && !section.join(crate::open::FILE).exists() {
        return Ok(None);
    }
    if if_behind {
        let mark = format!("data-list=\"{}\"", mark(library, place, &crate::offered::page_data(library))?);
        if std::fs::read_to_string(&index).is_ok_and(|t| t.contains(&mark)) {
            return Ok(Some(index));
        }
    }
    make(ctx, library, place).map(Some)
}

/// Make the dashboard: its path, or why it was not made.
pub(crate) fn make(ctx: &Ctx, library: &Library, place: &Place) -> Result<PathBuf, String> {
    make_within(ctx, library, place, LIMIT, None)
}

/// How long `project start` gives the whole of the dashboard once the project stands (REV-5): the look for Python, the input and the
/// script together. A test may shorten it.
fn start_limit() -> Duration {
    let own = if cfg!(debug_assertions) { std::env::var("DELPHI_NEXT_TEST_DASHBOARD_SECS").ok().and_then(|s| s.parse().ok()) } else { None };
    Duration::from_secs(own.unwrap_or(30))
}

/// Why `project start` made no dashboard, in one line, and the one made earlier, where there is one.
pub(crate) struct NotMade {
    pub(crate) why: String,
    pub(crate) older: Option<PathBuf>,
}

/// The dashboard of a project that `project start` has just started or joined (REV-5): its path, or in one plain line why it was not made.
/// Nothing here can fail the start, whatever Python or the folder does.
pub(crate) fn made_by_start(ctx: &Ctx, library: &Library, place: &Place) -> Result<PathBuf, NotMade> {
    let within = Within { end: Instant::now() + start_limit(), kept: "The project is started; the dashboard is made by `delphi spec review --dashboard`." };
    make_within(ctx, library, place, start_limit(), Some(&within)).map_err(|why| {
        let first = why.split(". ").next().unwrap_or_default();
        let line = crate::status::clean(first.lines().find(|l| !l.trim().is_empty()).unwrap_or("the script failed").trim());
        let older = library.root.join("projects").join(place.section_id()).join(FOLDER).join("index.html");
        NotMade { why: crate::status::cut(line.trim_end_matches('.'), 240), older: older.is_file().then_some(older) }
    })
}

fn make_within(ctx: &Ctx, library: &Library, place: &Place, limit: Duration, within: Option<&Within>) -> Result<PathBuf, String> {
    crate::project::settle(&library.root, place)?;
    let (c, folder) = script(ctx, library, place, "review_index.py", within).map_err(|e| e.0)?;
    let limit = within.map_or(limit, Within::left);
    let step = wait::start("making the operator dashboard", Some(limit));
    let _step = if let Some(w) = within { step.kept(w.kept) } else { step };
    match finish(ctx, library, place, c, Value::Null, limit)? {
        (_, _, 0) => Ok(folder.join("index.html")),
        (_, why, _) => Err(why),
    }
}

/// CLI handler for `delphi spec review`.
pub fn run(ctx: &Ctx) -> Outcome {
    let document = ctx.args.get(1);
    let forms = [document.is_some(), ctx.dashboard, ctx.answers.is_some(), ctx.wait.is_some()];
    if ctx.args.len() > 2 || forms.iter().filter(|f| **f).count() != 1 {
        return fail(2, "give one of: a document, --dashboard, --answers <file>, --wait", USAGE);
    }
    if document.is_none() && (ctx.notes.is_some() || ctx.from.is_some() || ctx.to.is_some() || ctx.name.is_some() || ctx.brand.is_some() || ctx.out.is_some() || ctx.text) {
        return fail(2, "--notes, --from, --to, --name, --brand, --out and --text go with a document", USAGE);
    }
    if ctx.open && document.is_none() && !ctx.dashboard {
        return fail(2, "--open goes with a document or --dashboard", USAGE);
    }
    if ctx.text && (ctx.open || ctx.brand.is_some() || ctx.out.is_some()) {
        return fail(2, "--text makes no page, so --open, --brand and --out do not go with it", USAGE);
    }
    if document.is_some() && ctx.notes.is_none() {
        return fail(2, "no notes given: each changed item needs one", "run `delphi skill show operator-dashboard`, which says how to write them, then add --notes <file>");
    }
    if ctx.wait.is_some_and(|m| !(m > 0.0 && m <= LONGEST_WAIT)) {
        return fail(2, format!("--wait takes minutes, up to {LONGEST_WAIT}"), USAGE);
    }
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (library, place) = match crate::cli::library_and_place(ctx, &here) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }
    // Plain text writes nothing.
    if let Err(e) = if ctx.text { Ok(()) } else { crate::project::settle(&library.root, &place) } {
        return fail(2, e, "fix or restore `.local/projects.toml` in the library");
    }
    let done = match (document, &ctx.answers, ctx.wait) {
        (Some(document), _, _) => page(ctx, &library, &place, document),
        (_, Some(file), _) => file_answers(ctx, &library, &place, &here, file),
        (_, _, Some(minutes)) => wait_for_submit(ctx, &library, &place, &here, minutes),
        _ => dashboard(ctx, &library, &place),
    };
    done.unwrap_or_else(|(why, next)| fail(2, why, next))
}

type Done = Result<Outcome, (String, String)>;

fn again(why: String) -> (String, String) {
    (why, "run the same command again".into())
}

fn absolute(p: &str) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| PathBuf::from(p))
}

/// What a page or the dashboard says when it was made, opened when that was asked.
fn made(ctx: &Ctx, mut text: String, what: &str) -> Outcome {
    let said = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).map(String::from);
    let (page, dashboard) = (said("page: "), said("dashboard: "));
    let open = ctx.open.then(|| page.as_ref().or(dashboard.as_ref()).is_some_and(|p| opened(p)));
    if open == Some(false) {
        text.push_str("it could not be opened here; give the operator the path\n");
    }
    let next = "run `delphi spec review --wait` in the background where your host can; else ask for the answers to be pasted";
    Outcome { verdict: what.into(), next: next.into(), data: json!({"page": page, "dashboard": dashboard, "opened": open}), text, ..Default::default() }
}

fn page(ctx: &Ctx, library: &Library, place: &Place, document: &str) -> Done {
    let own = ctx.brand.as_deref().map(|b| crate::brand::read(&absolute(b))).transpose().map_err(|e| (e, "correct the brand, then run the same command again".to_string()))?;
    let (mut c, _) = script(ctx, library, place, "spec_review.py", None)?;
    option(&mut c, "document", absolute(document).as_os_str());
    option(&mut c, "notes", absolute(ctx.notes.as_deref().unwrap_or_default()).as_os_str());
    option(&mut c, "root", place.folder().map(Path::as_os_str).unwrap_or_default());
    if let Some(out) = &ctx.out {
        option(&mut c, "out", absolute(out).as_os_str());
    }
    if ctx.text {
        c.arg("--text");
    }
    for (key, value) in [("from", &ctx.from), ("to", &ctx.to), ("name", &ctx.name)] {
        option(&mut c, key, value.as_deref().unwrap_or_default().as_ref());
    }
    let _step = wait::start("making the page", Some(LIMIT)).kept("Files already written are whole; run the same command again.");
    match finish(ctx, library, place, c, json!({"page_brand": own}), LIMIT).map_err(again)? {
        (text, _, 0) if ctx.text => Ok(Outcome { data: json!({"text": text}), text, verdict: "the items as text; no page was made".into(), next: "ask about at most five items at a time in the session; an answer given there counts as much".into(), ..Default::default() }),
        (text, _, 0) => Ok(made(ctx, text, "the page is made")),
        (_, why, 1) => Ok(Outcome { code: 1, text: why + "\n", verdict: "the notes do not fit the change; no page was made".into(), next: "correct the notes, then run the same command again".into(), ..Default::default() }),
        (_, why, _) => Err((why, USAGE.into())),
    }
}

fn dashboard(ctx: &Ctx, library: &Library, place: &Place) -> Done {
    let (c, _) = script(ctx, library, place, "review_index.py", None)?;
    let _step = wait::start("making the operator dashboard", Some(LIMIT)).kept("Files already written are whole; run the same command again.");
    match finish(ctx, library, place, c, Value::Null, LIMIT).map_err(again)? {
        (text, _, 0) => Ok(made(ctx, text, "the operator dashboard is made")),
        (_, why, 1) => Ok(fail(1, why, USAGE)),
        (_, why, _) => Err((why, USAGE.into())),
    }
}

/// File a text of answers, pasted or handed over by the waiting script: to questions in the open list, on sites in `relied-on.md`, to a spec
/// review beside its page.
fn file_answers(ctx: &Ctx, library: &Library, place: &Place, here: &Path, file: &str) -> Done {
    let bytes = if file == "-" { wait::input(LONGEST + 1) } else { std::fs::read(file) }.map_err(|e| (format!("cannot read the answers: {e}"), USAGE.to_string()))?;
    if bytes.len() as u64 > LONGEST {
        return Err(("the text is too long for answers from a page".into(), USAGE.into()));
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let has = |opening: &str| text.lines().any(|l| l.trim_end() == opening);
    let (decisions, sites) = (has(crate::question::OPENING), has(crate::offered::OPENING));
    if usize::from(decisions) + usize::from(sites) + usize::from(text.lines().any(|l| l.starts_with("Review: "))) > 1 {
        return Ok(fail(1, "the text holds answers of more than one kind: to questions, on sites or to a spec review; nothing was filed", "give them one at a time"));
    }
    if sites {
        let filed = crate::offered::file_text(library, place, &text);
        let page = refresh(ctx, library, place, filed.is_err());
        return Ok(match filed {
            Err((code, why)) => fail(code, format!("{why}; nothing was filed"), "run `delphi library relied-on --offered`, which makes the page again"),
            Ok(filed) => {
                let shown = filed.page();
                let mut said = filed.text;
                if let Err(e) = page {
                    said.push_str(&format!("the operator dashboard was not made: {e}\n"));
                }
                let verdict = if filed.written == 0 { "no changes: every site named was settled before" } else { "the picks are written into relied-on.md" };
                Outcome { data: json!({"for": "for the sites on the Decisions page", "text": said, "page": shown}), text: said, verdict: verdict.into(), next: "say in one line what is on the list now; for sites alone the wait is not started again".into(), ..Default::default() }
            }
        });
    }
    let next = "say what you do next: what is approved, what needs a change, or how you read an answer";
    if decisions {
        let filed = crate::open::file_text(library, place, here, &text);
        // Made again after a refusal too, so that a page told to reload shows the present words.
        let page = refresh(ctx, library, place, filed.is_err());
        return Ok(match filed {
            Err(refused) => *refused,
            Ok(mut said) => {
                if let Err(e) = page {
                    said.push_str(&format!("the operator dashboard was not made: {e}\n"));
                }
                Outcome { data: json!({"for": "for the Decisions page", "text": said}), text: said, verdict: "the answers from the Decisions page are filed".into(), next: next.into(), ..Default::default() }
            }
        });
    }
    let (mut c, _) = script(ctx, library, place, "review_index.py", None)?;
    c.arg("--file");
    let _step = wait::start("filing the answers", Some(LIMIT)).kept("Run the same command again; the text filed last holds.");
    match finish(ctx, library, place, c, json!({"text": text}), LIMIT).map_err(again)? {
        (text, _, 0) => Ok(Outcome { verdict: "the answers are filed".into(), next: next.into(), data: json!({"for": text.lines().next()}), text, ..Default::default() }),
        (_, why, 1) => Ok(fail(1, format!("{why}; nothing was filed"), "give the text as it was copied from the page")),
        (_, why, _) => Err((why, USAGE.into())),
    }
}

fn wait_for_submit(ctx: &Ctx, library: &Library, place: &Place, here: &Path, minutes: f64) -> Done {
    // What comes in is filed by this program, started anew by the script: `--answers -`, with the options this one was given.
    let mut file: Vec<String> = vec![std::env::current_exe().map_err(|e| again(format!("cannot locate the program: {e}")))?.display().to_string()];
    for (name, value) in [("--home", &ctx.home), ("--library", &ctx.library), ("--release-dir", &ctx.release), ("--repo", &Some(here.to_path_buf()))] {
        if let Some(value) = value {
            file.extend([name.to_string(), absolute(&value.display().to_string()).display().to_string()]);
        }
    }
    file.extend(["spec", "review", "--answers", "-", "--json"].map(String::from));
    let (mut c, _) = script(ctx, library, place, "review_receive.py", None)?;
    let time = Duration::from_secs_f64(minutes * 60.0);
    option(&mut c, "seconds", time.as_secs_f64().to_string().as_ref());
    let _step = wait::start("waiting for Submit", Some(time)).kept("An answer may have come in just before: look at the dashboard or `delphi open list`, then run `delphi spec review --wait` again.");
    match finish(ctx, library, place, c, json!({"file": file}), time + LIMIT).map_err(again)? {
        (text, _, 0) => Ok(Outcome {
            verdict: "answers came and are filed".into(),
            next: "if a review is still open or a question still waits, run `delphi spec review --wait` again first; then say what the answers approve or decide, and what you do next".into(),
            data: json!({"text": text}),
            text,
            ..Default::default()
        }),
        (_, _, 3) => Ok(Outcome { code: 3, verdict: "the time was up; no answers came".into(), next: "run it again once the operator is back in the session".into(), word: Some("noted"), ..Default::default() }),
        (_, why, _) => Err((if why.is_empty() { "the script failed and did not say why".into() } else { why }, USAGE.into())),
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn rev_1_apples_stand_in_that_would_open_an_installer_is_never_started() {
        let stub = Path::new("/usr/bin/python3");
        assert_eq!(startable(stub, stub, "python3", || None), None);
        let t = tempfile::tempdir().unwrap();
        assert_eq!(startable(stub, stub, "python3", || Some(t.path())), None, "developer tools without a Python");
        let real = t.path().join("usr/bin/python3");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "").unwrap();
        // A link to the stand-in is the stand-in.
        assert_eq!(startable(Path::new("/elsewhere/python3"), stub, "python3", || Some(t.path())), Some(real));
    }

    #[test]
    fn rev_5_tried_live_reads_only_shown_rows_from_probes_readme() {
        let sample = "\
| Host | Hook or part | State | Record | Its words |
| :-- | :-- | :-- | :-- | :-- |
| claude-code | MCP | shown | `q1.md` | works |
| claude-code | Hook | not proven | `q9.md` | nope |
| antigravity | Prompt | shown | `q5.md` | reached |

| No. | Rule | Host | What differs | Instead | Record |
| --: | :-- | :-- | :-- | :-- | :-- |
| 1 | ROLE-8 | copilot | differs | shown | `bug.md` |
";
        let rows = parse_probes_shown(sample);
        assert_eq!(rows, vec![("claude-code".into(), "q1.md".into()), ("antigravity".into(), "q5.md".into())]);
    }

    #[test]
    fn rev_5_status_fields_unknown_when_absent_and_installed_only_for_delphi_repo() {
        let t = tempfile::tempdir().unwrap();
        let repo = t.path().join("other-repo");
        let home = t.path().join("home");
        std::fs::create_dir_all(&repo).unwrap();
        let current = home.join(".local/share/delphi/current");
        std::fs::create_dir_all(&current).unwrap();
        std::fs::write(current.join("RELEASE.json"), r#"{"version":"0.8.0","build":"abcdef1234567890","date":"2026-12-29","files":{}}"#).unwrap();
        let ctx = Ctx { home: Some(home.clone()), ..Ctx::default() };

        assert_eq!(status_built(Some(&repo)), "unknown");
        assert_eq!(status_on_main(Some(&repo)), "unknown");
        assert_eq!(status_installed(&ctx, Some(&repo)), "unknown");
        assert_eq!(status_tried_live(Some(&repo)), "unknown");

        // Mark as Delphi's own repo -> installed reads active RELEASE.json.
        std::fs::create_dir_all(repo.join("spec")).unwrap();
        std::fs::write(repo.join("spec/CORE.md"), "**CHK-1 (v0) One.** Text.\n").unwrap();
        std::fs::create_dir_all(repo.join("crates/delphi-next")).unwrap();
        std::fs::write(repo.join("crates/delphi-next/Cargo.toml"), "[package]\nname = \"delphi-next\"\n").unwrap();
        assert_eq!(status_installed(&ctx, Some(&repo)), "0.8.0 (build abcdef123456)");
        assert_eq!(status_built(Some(&repo)), "1 rules: 1 built, 0 in build, 0 not built, 0 guidance");
        assert_eq!(short_commit("héllo-wörld-extra"), "héllo-wörld-");
        std::fs::write(
            repo.join("spec/CORE.md"),
            "**CHK-1 (v0) One.** Text.\n\n**CHK-2 (v0) Two.** Text. (in build)\n\n**CHK-3 (v0) Three.** Text. (not built)\n\n**CHK-4 (v0) Four.** Text. (guidance)\n",
        )
        .unwrap();
        assert_eq!(status_built(Some(&repo)), "4 rules: 1 built, 1 in build, 1 not built, 1 guidance");
    }

    #[test]
    fn rev_5_status_data_hash_excludes_generated_timestamp() {
        let t = tempfile::tempdir().unwrap();
        let lib = Library::new(t.path().join("lib"));
        let ctx = Ctx { home: Some(t.path().join("home")), ..Ctx::default() };
        let a = status_data(&ctx, &lib, &Place::None);
        let b = status_data(&ctx, &lib, &Place::None);
        assert_eq!(a["hash"], b["hash"]);
        assert_eq!(a["unread"]["state"], "empty");
        assert!(a.get("generated_at").is_none(), "timestamp must not be part of hashed facts");
    }
}
