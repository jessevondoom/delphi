//! `delphi forge preflight <PR>` (spec 135 §15.2, 135-A1 P1): what stands between a pull request and a merge, and the next
//! command. Read-only: it calls the `merge` module's public functions (`check::evaluate`, `wait::reasons`, `record::spec_links`,
//! `record::spec_approval`, `gates::hits`) over the `merge::forge::Gh` they already use, and reads the few facts that trait does
//! not carry (`mergeStateStatus`, each commit's id, open pull requests by head or by path, the spec list on `main`) with `gh`
//! through the finisher's one spawn site ([`Runner`], `finisher_gates::SystemRunner`). It never labels, comments, merges or
//! writes a ledger row; no file under `merge/**` and no `spawn_sites.toml` line changes for it (§15.2 "Where it runs").

use crate::finisher_gates::{GateCmd, Runner};
use crate::merge::check::{self, CONFLICT_MARK, NO_CHECKS_MARK};
use crate::merge::forge::{Forge, ForgeError};
use crate::merge::gates::{self, GATES_FILE};
use crate::merge::record::{spec_approval, spec_links, SpecState};
use crate::slice_claims::Out;
use serde_json::{json, Value};
use std::path::Path;

/// The branch every judgement is made against: `origin/main`, never the pull request's base or head (§15.2 `spec-approved`).
pub const MAIN: &str = "main";

/// What to do next (§15.2 "Output"): one command or none, one sentence, and who does it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub run: Option<String>,
    pub say: String,
    /// `builder`, `operator` or `wait`.
    pub who: &'static str,
}

impl Next {
    pub fn builder(run: Option<String>, say: impl Into<String>) -> Next {
        Next { run, say: say.into(), who: "builder" }
    }
    pub fn operator(run: Option<String>, say: impl Into<String>) -> Next {
        Next { run, say: say.into(), who: "operator" }
    }
    pub fn wait(run: Option<String>, say: impl Into<String>) -> Next {
        Next { run, say: say.into(), who: "wait" }
    }
    pub fn json(&self) -> Value {
        json!({"run": self.run, "say": self.say, "who": self.who})
    }
    /// One line: the command when there is one, else the sentence.
    pub fn line(&self) -> String {
        match &self.run {
            Some(r) => format!("{} ({}; {})", r, self.say, self.who),
            None => format!("{} ({})", self.say, self.who),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ok,
    Fail,
    Wait,
    Note,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Fail => "fail",
            State::Wait => "wait",
            State::Note => "note",
        }
    }
    fn label(self) -> &'static str {
        match self {
            State::Fail => "FAIL",
            s => s.word(),
        }
    }
}

/// One check of the table, in its order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: &'static str,
    pub state: State,
    pub detail: String,
    pub next: Option<Next>,
}

fn row(id: &'static str, state: State, detail: impl Into<String>, next: Option<Next>) -> Row {
    Row { id, state, detail: detail.into(), next }
}

/// The ids of §15.2's table, in its order.
pub const IDS: [&str; 8] = ["spec-links", "spec-approved", "base", "gates", "merge-state", "ci-present", "ci-green", "dry-run"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub pr: u64,
    pub head: String,
    pub base: String,
    pub rows: Vec<Row>,
    /// The pull request is merged or closed: its `next` is the only one that matters, whatever the checks above it say.
    pub not_open: Option<Next>,
}

impl Report {
    /// `ready`, `blocked` (a check failed) or `waiting` (nothing failed, something runs).
    pub fn verdict(&self) -> &'static str {
        if self.rows.iter().any(|r| r.state == State::Fail) {
            "blocked"
        } else if self.rows.iter().any(|r| r.state == State::Wait) {
            "waiting"
        } else {
            "ready"
        }
    }
    /// The first failing check's `next` in the table's order; else the first waiting one's; else ask the operator to merge.
    pub fn next(&self) -> Next {
        if let Some(n) = &self.not_open {
            return n.clone();
        }
        let first = |s: State| self.rows.iter().find(|r| r.state == s).and_then(|r| r.next.clone());
        first(State::Fail).or_else(|| first(State::Wait)).unwrap_or_else(|| Next::operator(None, format!("ready: ask the operator to merge (delphi merge {})", self.pr)))
    }
    /// §15.2 "Exit": 0 ready, 1 blocked, 3 waiting.
    pub fn code(&self) -> i32 {
        match self.verdict() {
            "blocked" => 1,
            "waiting" => 3,
            _ => 0,
        }
    }
    pub fn text(&self) -> String {
        let mut s = format!("preflight #{} (head {}, base {}): {}\n", self.pr, short(&self.head), self.base, self.verdict());
        for r in &self.rows {
            s.push_str(&format!("{:<4} {:<13} {}\n", r.state.label(), r.id, r.detail));
        }
        s.push_str(&format!("next: {}\n", self.next().line()));
        s
    }
    pub fn json(&self) -> Value {
        json!({
            "pr": self.pr,
            "head": self.head,
            "base": self.base,
            "verdict": self.verdict(),
            "checks": self.rows.iter().map(|r| json!({"id": r.id, "state": r.state.word(), "detail": r.detail, "next": r.next.as_ref().map(Next::json)})).collect::<Vec<_>>(),
            "next": self.next().json(),
        })
    }
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(12)]
}

/// What `gh pr view --json mergeStateStatus,commits` adds to [`crate::merge::forge::PrInfo`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrExtra {
    pub merge_state: String,
    /// `(commit id, full message)`, oldest first.
    pub commits: Vec<(String, String)>,
}

/// The facts preflight reads that the `Forge` trait does not carry. [`GhExtra`] is the real one.
pub trait Extra {
    fn pr_extra(&mut self, n: u64) -> Result<PrExtra, String>;
    /// The open pull request whose head is `branch`, if any (a stacked pull request's base, W-3).
    fn open_with_head(&mut self, branch: &str) -> Result<Option<u64>, String>;
    /// Open pull requests that change `path` (`gh pr list --search <path>`), so a slice can name the spec pull request it waits on.
    fn open_naming(&mut self, path: &str) -> Result<Vec<u64>, String>;
    /// Every path under `specs/` on `main`.
    fn specs_on_main(&mut self) -> Result<Vec<String>, String>;
}

/// `gh` through the finisher's spawn site (class `operator-cli`), read-only calls only.
pub struct GhExtra<'a> {
    pub repo: &'a Path,
    pub runner: &'a mut dyn Runner,
}

/// The JSON in `gh`'s output (the runner joins standard output and error).
fn json_part(s: &str, open: char, close: char) -> &str {
    match (s.find(open), s.rfind(close)) {
        (Some(a), Some(b)) if a <= b => &s[a..=b],
        _ => "",
    }
}

/// A branch or path that may be passed to `gh` as an argument: not an option, no control character.
pub fn arg_safe(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && !s.chars().any(|c| c.is_control()) && s.len() <= 300
}

impl GhExtra<'_> {
    fn call(&mut self, args: &[&str]) -> Result<String, String> {
        let r = self.runner.run(self.repo, &GateCmd { program: "gh".into(), args: args.iter().map(|a| a.to_string()).collect(), env: vec![("GH_PROMPT_DISABLED", "1")] });
        match (r.started, r.ok) {
            (true, true) => Ok(r.output),
            _ => Err(format!("gh {}: {}", args.first().copied().unwrap_or(""), r.output.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("failed").chars().filter(|c| !c.is_control()).take(200).collect::<String>())),
        }
    }
    fn numbers(out: &str) -> Result<Vec<u64>, String> {
        let v: Value = serde_json::from_str(json_part(out, '[', ']')).map_err(|e| format!("cannot read `gh pr list`: {e}"))?;
        Ok(v.as_array().into_iter().flatten().filter_map(|p| p["number"].as_u64()).collect())
    }
}

impl Extra for GhExtra<'_> {
    fn pr_extra(&mut self, n: u64) -> Result<PrExtra, String> {
        let out = self.call(&["pr", "view", &n.to_string(), "--json", "mergeStateStatus,commits"])?;
        let v: Value = serde_json::from_str(json_part(&out, '{', '}')).map_err(|e| format!("cannot read `gh pr view`: {e}"))?;
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let commits = v["commits"].as_array().into_iter().flatten().map(|c| (s(c, "oid"), format!("{}\n\n{}", s(c, "messageHeadline"), s(c, "messageBody")))).collect();
        Ok(PrExtra { merge_state: s(&v, "mergeStateStatus"), commits })
    }
    fn open_with_head(&mut self, branch: &str) -> Result<Option<u64>, String> {
        if !arg_safe(branch) {
            return Err(format!("the branch name `{}` cannot be passed to gh", branch.escape_default()));
        }
        let out = self.call(&["pr", "list", "--state", "open", "--head", branch, "--json", "number", "--limit", "5"])?;
        Ok(Self::numbers(&out)?.first().copied())
    }
    fn open_naming(&mut self, path: &str) -> Result<Vec<u64>, String> {
        if !arg_safe(path) {
            return Err(format!("the path `{}` cannot be passed to gh", path.escape_default()));
        }
        let out = self.call(&["pr", "list", "--state", "open", "--search", path, "--json", "number", "--limit", "5"])?;
        Self::numbers(&out)
    }
    fn specs_on_main(&mut self) -> Result<Vec<String>, String> {
        let url = format!("repos/{{owner}}/{{repo}}/contents/specs?ref={MAIN}");
        let out = self.call(&["api", &url, "--jq", ".[].path"])?;
        Ok(out.lines().map(str::trim).filter(|l| l.starts_with("specs/") && l.ends_with(".md")).map(String::from).collect())
    }
}

/// The frontmatter `id:` of a spec.
pub fn front_id(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    lines.take_while(|l| l.trim_end() != "---").find_map(|l| l.strip_prefix("id:").map(|v| v.split('#').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'').to_string())).filter(|s| !s.is_empty())
}

/// What preflight needs to run besides the pull request number.
pub struct Ctx<'a> {
    pub forge: &'a dyn Forge,
    pub extra: &'a mut dyn Extra,
    /// The spec path this branch's claim names, for the hint when no trailer is given.
    pub claimed_spec: Option<String>,
}

/// Any `gh` failure stops the judgement (§15.2 "Exit" 4): nothing else is judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhFailed(pub String);

impl From<ForgeError> for GhFailed {
    fn from(e: ForgeError) -> Self {
        GhFailed(e.to_string())
    }
}

impl From<String> for GhFailed {
    fn from(e: String) -> Self {
        GhFailed(e)
    }
}

/// Run every check of §15.2's table, in order, never stopping early.
pub fn preflight(ctx: &mut Ctx, n: u64) -> Result<Report, GhFailed> {
    let v = check::evaluate(ctx.forge, n)?;
    let extra = ctx.extra.pr_extra(n)?;
    let pr = &v.pr;
    let p = n.to_string();
    let mut rows: Vec<Row> = Vec::new();

    // 1. spec-links.
    let commits: Vec<(String, String)> = if extra.commits.is_empty() { pr.commit_messages.iter().map(|m| (String::new(), m.clone())).collect() } else { extra.commits.clone() };
    let messages: Vec<String> = commits.iter().map(|(_, m)| m.clone()).collect();
    let links = spec_links(&messages, &pr.body);
    let links_ok = match links.len() {
        1 => {
            rows.push(row("spec-links", State::Ok, format!("one spec: {}", links[0]), None));
            true
        }
        0 if matches!(v.specs.as_slice(), [SpecState::Exempt] | [SpecState::MarkdownOnly]) => {
            let why = if matches!(v.specs.as_slice(), [SpecState::Exempt]) { "inside the bounded exemption" } else { "only Markdown" };
            rows.push(row("spec-links", State::Ok, format!("no `Implements-Spec:` trailer, and none is needed: the change is {why}"), None));
            true
        }
        0 => {
            let spec = ctx.claimed_spec.clone().unwrap_or_else(|| "specs/NNN-<name>.md".into());
            rows.push(row("spec-links", State::Fail, "no `Implements-Spec:` trailer, and the change is neither only Markdown nor inside the bounded exemption", Some(Next::builder(None, format!("add the trailer in a new commit: `Implements-Spec: {spec}` (never rewrite the pushed ones)")))));
            false
        }
        _ => {
            rows.push(spec_links_split(ctx, pr, &links, &commits)?);
            false
        }
    };

    // 2. spec-approved: each named spec as `main` has it.
    let mut approved_ok = true;
    if links.is_empty() {
        rows.push(row("spec-approved", State::Note, "no spec is named, so none is judged", None));
    } else {
        let mut fails: Vec<(String, Next)> = Vec::new();
        for link in &links {
            match ctx.forge.file_at(MAIN, link)? {
                None => {
                    let open: Vec<u64> = ctx.extra.open_naming(link)?.into_iter().filter(|k| *k != n).collect();
                    let next = match open.first() {
                        Some(k) => Next::wait(Some(format!("delphi forge preflight {k}")), format!("{link} is added by #{k}: this slice cannot merge before that pull request merges")),
                        None => Next::builder(None, format!("{link} is not on `{MAIN}` and no open pull request adds it: get the spec approved and merged first (a slice starts only once its spec is on `{MAIN}`)")),
                    };
                    fails.push((format!("{link} does not exist on `{MAIN}`"), next));
                }
                Some(text) => match spec_approval(&text) {
                    (true, true) => {}
                    (approved, _) => {
                        let what = if approved { "has `status: approved` but no `approved_by:` line" } else { "is not `status: approved`" };
                        fails.push((format!("{link} on `{MAIN}` {what}"), Next::operator(None, format!("the operator approves {link}; an agent never adds `approved_by:`"))));
                    }
                },
            }
        }
        if fails.is_empty() {
            rows.push(row("spec-approved", State::Ok, format!("approved on `{MAIN}` with `approved_by:`: {}", links.join(", ")), None));
        } else {
            approved_ok = false;
            let detail = fails.iter().map(|(d, _)| d.clone()).collect::<Vec<_>>().join("; ");
            rows.push(row("spec-approved", State::Fail, detail, Some(fails.swap_remove(0).1)));
        }
    }

    // 3. base.
    let base_ok = pr.base_ref == MAIN;
    if base_ok {
        rows.push(row("base", State::Ok, format!("based on `{MAIN}`"), None));
    } else {
        let edit = format!("gh pr edit {p} --base {MAIN}");
        let next = match ctx.extra.open_with_head(&pr.base_ref)? {
            Some(k) => Next::wait(None, format!("stacked on #{k}: wait for #{k} to merge, then `{edit}` and `delphi forge sync {p}`")),
            None => Next::builder(Some(edit), format!("then `delphi forge sync {p}`")),
        };
        rows.push(row("base", State::Fail, format!("based on `{}`, not `{MAIN}`: its checks ran against that branch, and a merge lands there", pr.base_ref), Some(next)));
    }

    // 4. gates, by the list on `main`.
    let patterns = match ctx.forge.file_at(MAIN, GATES_FILE)? {
        Some(t) => gates::parse(&t).unwrap_or_else(|_| gates::DEFAULT_GATES.iter().map(|s| s.to_string()).collect()),
        None => gates::DEFAULT_GATES.iter().map(|s| s.to_string()).collect(),
    };
    let hits = gates::hits(&patterns, &v.paths);
    let gate_only = !hits.is_empty() && v.paths.iter().all(|x| hits.contains(x) || x.to_lowercase().ends_with(".md"));
    if hits.is_empty() {
        rows.push(row("gates", State::Ok, "no gate path", None));
    } else if gate_only {
        rows.push(row("gates", State::Note, format!("gate paths only ({}): the operator merges this at a terminal", hits.join(", ")), None));
    } else {
        rows.push(row("gates", State::Fail, format!("gate paths mixed with code: {}", hits.join(", ")), Some(Next::builder(None, format!("move {} to their own pull request (AGENTS.md: no gate-changing paths mixed with code)", hits.join(", "))))));
    }

    // 5. merge-state.
    let sync = Some(format!("delphi forge sync {p}"));
    let dirty = extra.merge_state == "DIRTY";
    // A merged or closed pull request (found on the first live run of P7, #1010: merged between `gh pr list` and preflight,
    // it passed `merge-state` as `UNKNOWN` and `next` was the bare refusal "it is merged, not open").
    let not_open = match pr.state.as_str() {
        "OPEN" | "" => None,
        "MERGED" => Some(Next::operator(Some(format!("delphi merge cleanup {p}")), format!("#{p} is already merged: nothing stands between it and `{MAIN}`; what is left is removing its branch, worktree and claims"))),
        s => Some(Next::operator(None, format!("#{p} is {}, not merged: only the operator reopens it (`gh pr reopen {p}`) or it is replaced by a new pull request", s.to_lowercase()))),
    };
    match extra.merge_state.as_str() {
        _ if not_open.is_some() => rows.push(row("merge-state", State::Fail, format!("{}: it is not open, so nothing below decides anything", pr.state), not_open.clone())),
        "DIRTY" => rows.push(row("merge-state", State::Fail, format!("DIRTY: it conflicts with `{}`, and a conflicting pull request runs no CI", pr.base_ref), Some(Next::builder(sync.clone(), "merge main in, settle the generated files by rule, then push")))),
        "BEHIND" => rows.push(row("merge-state", State::Note, format!("BEHIND `{}` by {}: strict mode is off, so it merges on its own green CI (spec 094 §20)", pr.base_ref, v.behind_by), None)),
        "UNKNOWN" => rows.push(row("merge-state", State::Wait, "UNKNOWN: GitHub has not finished working out whether it merges", Some(Next::wait(Some(format!("delphi forge preflight {p}")), "run it again in a moment")))),
        s => rows.push(row("merge-state", State::Ok, if s.is_empty() { "unknown".to_string() } else { s.to_string() }, None)),
    }

    // 6. ci-present and 7. ci-green, over the checks of the newest run of each workflow on the head.
    let notes = if v.check_notes.is_empty() { String::new() } else { format!(" ({})", v.check_notes.join("; ")) };
    if v.checks.is_empty() {
        let next = if dirty {
            Next::builder(sync.clone(), "a conflicting pull request runs no CI")
        } else if pr.is_draft {
            Next::builder(Some(format!("delphi forge ready {p}")), "once it should leave draft; else push")
        } else {
            ci_next(&p, "no run reported on the head")
        };
        rows.push(row("ci-present", State::Fail, format!("no check reports on head {}{notes}", short(&pr.head_sha)), Some(next)));
        rows.push(row("ci-green", State::Note, "nothing to judge (see ci-present)", None));
    } else {
        rows.push(row("ci-present", State::Ok, format!("{} check(s) on head {}{notes}", v.checks.len(), short(&pr.head_sha)), None));
        let names = |want: &dyn Fn(&str) -> bool| v.checks.iter().filter(|c| want(&c.bucket)).map(|c| c.name.clone()).collect::<Vec<_>>();
        let failed = names(&|b| b == "fail" || b == "cancel");
        let running = names(&|b| !matches!(b, "pass" | "fail" | "cancel" | "skipping"));
        if !failed.is_empty() {
            rows.push(row("ci-green", State::Fail, format!("failed: {}", failed.join(", ")), Some(ci_next(&p, "find out why before touching the code"))));
        } else if !running.is_empty() {
            rows.push(row("ci-green", State::Wait, format!("still running: {}", running.join(", ")), Some(Next::wait(Some(format!("gh pr checks {p} --watch")), "CI is running"))));
        } else {
            rows.push(row("ci-green", State::Ok, "every check passed", None));
        }
    }

    // 8. dry-run: what `delphi merge <PR> --dry-run` would refuse, minus what a check above already said.
    let spec_reported = !links_ok || !approved_ok || !base_ok;
    let spec_reasons: Vec<&String> = v.specs.iter().filter_map(|s| if let SpecState::Missing(w) = s { Some(w) } else { None }).collect();
    let mut fail: Vec<(String, Next)> = Vec::new();
    let mut wait: Vec<(String, Next)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for r in crate::merge::wait::reasons(&v) {
        let already = r.starts_with(NO_CHECKS_MARK) || r.starts_with("checks failed") || r.starts_with("checks are still running") || (r.contains(CONFLICT_MARK) && dirty) || (spec_reported && spec_reasons.contains(&&r))
            || (not_open.is_some() && r.ends_with(", not open"))
            || (extra.merge_state == "UNKNOWN" && r.starts_with("GitHub has not finished"));
        if already {
            continue;
        }
        if r.starts_with("it is not queued") {
            // `delphi merge queue` refuses a pull request that is not ready, so queueing is the next step only once nothing above
            // fails or waits (found on the first live run, #964: CI still running, and `next` said to queue).
            if rows.iter().any(|x| matches!(x.state, State::Fail | State::Wait)) {
                notes.push(format!("not queued yet: once everything above passes, `delphi merge queue {p}`"));
                continue;
            }
            fail.push((r, Next::builder(Some(format!("delphi merge queue {p}")), "queue it; the operator merges it")));
        } else if r == "it is a draft" {
            fail.push((r, Next::builder(Some(format!("delphi forge ready {p}")), "mark it ready once its push's run registered")));
        } else if r.contains(CONFLICT_MARK) {
            fail.push((r, Next::builder(sync.clone(), "merge main in")));
        } else if r.starts_with("GitHub has not finished") {
            wait.push((r, Next::wait(Some(format!("delphi forge preflight {p}")), "run it again in a moment")));
        } else {
            fail.push((r.clone(), Next::builder(None, r)));
        }
    }
    if not_open.is_some() {
        rows.push(row("dry-run", State::Note, format!("not judged: #{p} is not open"), None));
    } else if let Some((_, next)) = fail.first() {
        let all: Vec<String> = fail.iter().chain(wait.iter()).map(|(r, _)| r.clone()).collect();
        rows.push(row("dry-run", State::Fail, all.join("; "), Some(next.clone())));
    } else if let Some((r, next)) = wait.first() {
        rows.push(row("dry-run", State::Wait, r.clone(), Some(next.clone())));
    } else if !notes.is_empty() {
        rows.push(row("dry-run", State::Note, notes.join("; "), None));
    } else if v.gate_changing() {
        rows.push(row("dry-run", State::Ok, "no other refusal; gate-changing, so it is never queued: the operator merges it at a terminal", None));
    } else {
        rows.push(row("dry-run", State::Ok, "`delphi merge --dry-run` would merge it", None));
    }

    debug_assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), IDS.to_vec(), "every check, in the table's order");
    Ok(Report { pr: n, head: pr.head_sha.clone(), base: pr.base_ref.clone(), rows, not_open })
}

/// For red or missing CI (§15.2 `ci-present`, `ci-green`): `delphi ci why <PR>` (§15.4, P3) says which job failed or never
/// started and why, as a class with its own next command.
pub fn ci_next(p: &str, say: &str) -> Next {
    Next::builder(Some(format!("delphi ci why {p}")), format!("{say}: act on its class and next (starvation and outage are never debugged; a flake is rerun once)"))
}

/// `spec-links` with two or more paths (W-1): which commits carry each, and when one is absent on `main` while a spec there has
/// the same `id:` (a rename), the recovery of §15.2.1 with the real names filled in.
fn spec_links_split(ctx: &mut Ctx, pr: &crate::merge::forge::PrInfo, links: &[String], commits: &[(String, String)]) -> Result<Row, GhFailed> {
    let carriers = |link: &str| -> Vec<String> {
        commits.iter().filter(|(_, m)| spec_links(std::slice::from_ref(m), "").iter().any(|l| l == link)).map(|(id, m)| if id.is_empty() { m.lines().next().unwrap_or("").to_string() } else { short(id).to_string() }).collect()
    };
    let mut parts: Vec<String> = Vec::new();
    for l in links {
        let c = carriers(l);
        let c = if c.is_empty() { "the pull request body".to_string() } else { c.join(", ") };
        parts.push(format!("{l} ({c})"));
    }
    let detail = format!("{} spec paths: {}", links.len(), parts.join("; "));
    // A rename: one path absent on `main`, another spec there with the same frontmatter `id:`.
    let mut renamed: Option<(String, String)> = None;
    let mut listing: Option<Vec<String>> = None;
    for l in links {
        if ctx.forge.file_at(MAIN, l)?.is_some() {
            continue;
        }
        let Some(id) = ctx.forge.file_at(&pr.head_sha, l)?.as_deref().and_then(front_id) else { continue };
        if listing.is_none() {
            listing = Some(ctx.extra.specs_on_main()?);
        }
        let number = l.trim_start_matches("specs/").split('-').next().unwrap_or("").to_string();
        for cand in listing.iter().flatten().filter(|c| *c != l && c.trim_start_matches("specs/").starts_with(&format!("{number}-"))) {
            if ctx.forge.file_at(MAIN, cand)?.as_deref().and_then(front_id).as_deref() == Some(id.as_str()) {
                renamed = Some((l.clone(), cand.clone()));
                break;
            }
        }
        if renamed.is_some() {
            break;
        }
    }
    let next = match renamed {
        Some((old, new)) => {
            let branch = if arg_safe(&pr.head_ref) { pr.head_ref.clone() } else { "<branch>".into() };
            let picks: Vec<String> = commits.iter().filter(|(id, m)| !id.is_empty() && !spec_links(std::slice::from_ref(m), "").is_empty()).map(|(id, _)| short(id).to_string()).collect();
            let picks = if picks.is_empty() { "<each slice commit>".to_string() } else { picks.join(" ") };
            Next::builder(
                Some(format!("git switch -c {branch}-r origin/{MAIN}")),
                format!(
                    "{old} was renamed to {new} on `{MAIN}` under the slice commits, and history is never rewritten: on a new branch from origin/{MAIN}, `git cherry-pick -x -e` each slice commit ({picks}) editing its trailer to `Implements-Spec: {new}`; `delphi forge finish --body`; open a new pull request whose body says it replaces #{n}; then ask the operator to close #{n}",
                    n = pr.number
                ),
            )
        }
        None => Next::builder(None, "a pull request carries slices of one spec only: split it into one pull request per spec (`delphi merge` refuses a cross-spec bundle)"),
    };
    Ok(row("spec-links", State::Fail, detail, Some(next)))
}

/// `forge preflight <PR> [--json]` with a forge and the extra reads given (fakes in the tests).
pub fn run(ctx: &mut Ctx, pr: &str, as_json: bool) -> Out {
    let Some(n) = pr.parse::<u64>().ok().filter(|n| *n > 0 && pr.chars().all(|c| c.is_ascii_digit())) else {
        return Out { code: 2, out: String::new(), err: format!("delphi forge preflight: `{}` is not a pull request number", pr) };
    };
    match preflight(ctx, n) {
        Ok(r) => Out { code: r.code(), out: if as_json { format!("{}\n", r.json()) } else { r.text() }, err: String::new() },
        Err(GhFailed(e)) => {
            let line = format!("gh failed, so nothing was judged: {e}");
            let out = if as_json { format!("{}\n", json!({"pr": n, "verdict": "error", "error": line, "checks": [], "next": Next::builder(Some("gh auth status".into()), "fix gh, then run preflight again").json()})) } else { String::new() };
            Out { code: 4, out, err: format!("delphi forge preflight: {line}") }
        }
    }
}

/// The real entry: `merge::forge::Gh` for the merge module's reads, `gh` through the finisher's spawn site for the rest.
pub fn cli(repo: &Path, home: &Path, pr: &str, as_json: bool, now: i64) -> Out {
    let claimed_spec = crate::slice_claims::claim_of_branch(repo, home, now).map(|c| format!("specs/{}.md", c.spec));
    let mut runner = crate::finisher_gates::SystemRunner;
    let mut extra = GhExtra { repo, runner: &mut runner };
    let forge = crate::merge::forge::Gh;
    run(&mut Ctx { forge: &forge, extra: &mut extra, claimed_spec }, pr, as_json)
}

#[cfg(test)]
#[path = "forge_preflight_tests.rs"]
mod tests;
