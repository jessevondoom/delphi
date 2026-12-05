//! `delphi ci why <run | PR>` (spec 135 §15.4, 135-A1 P3): why a run is red or did not run, as one class of a fixed set, with
//! the evidence and one next command. Read-only on GitHub. The `gh` calls (`gh run view`, `gh api` for jobs and annotations,
//! `gh run download`, `gh run list`, `gh pr view`) go through the finisher's one spawn site ([`Runner`],
//! `finisher_gates::SystemRunner`, class `operator-cli`, OD-8); the only call that leaves GitHub is the status-page check
//! (OD-6), two plain GETs with nothing sent, skipped with `--offline`. The flake record is computed on demand from the runs'
//! `junit-*` artifacts and cached under `<home>/ci/junit/<run>/<attempt>/` (OD-7). Classes are tried in the table's order, so
//! a job that never got a runner is never called a test failure, and an outage is looked at before the code is blamed.

use crate::finisher_gates::{GateCmd, Runner};
use crate::forge_preflight::Next;
use crate::slice_claims::Out;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const STATUS_SUMMARY: &str = "https://www.githubstatus.com/api/v2/summary.json";
pub const STATUS_INCIDENTS: &str = "https://www.githubstatus.com/api/v2/incidents.json";
/// The status-page components whose trouble stops CI or a merge (§15.4 `outage`).
const WATCHED: [&str; 5] = ["Actions", "API Requests", "Git Operations", "Pull Requests", "Webhooks"];
pub const DEFAULT_RUNS: usize = 20;
/// A job queued this long has no runner (spec 125-A3: GitHub cancels it at about 15 minutes).
const QUEUED_TOO_LONG: i64 = 15 * 60;
const NOT_ACQUIRED: &str = "was not acquired by Runner";
const TIMED_OUT: &str = "exceeded the maximum execution time";
/// GitHub's own artifact and cache services failing a step (`actions/upload-artifact` timing out on `CreateArtifact`): not the
/// code. Found on the first live run of `ci why` on a red `main` (47525641489, spec 135 P7), where `next` said to read the log
/// against the diff.
const SERVICE_ERRORS: [&str; 3] = ["/twirp/github.actions.", "Failed to CreateArtifact", "Failed to FinalizeArtifact"];
/// Actions run ids are ten digits or more; no pull request here comes near this, so a number above it is a run.
const RUN_ID_MIN: u64 = 1_000_000;
/// Jobs whose failure only reports another job's (`ci-gate` fails when any job did).
const SUMMARY_JOBS: [&str; 1] = ["ci-gate"];

/// `gh`, given its arguments; standard output and error together on success.
pub trait Gh {
    fn gh(&mut self, args: &[String]) -> Result<String, String>;
}

/// The status page, by URL. [`StatusPage`] is the real one.
pub trait Http {
    fn get(&mut self, url: &str) -> Result<String, String>;
}

/// `gh` through the finisher's spawn site, with prompts off.
pub struct GhRunner<'a> {
    pub repo: &'a Path,
    pub runner: &'a mut dyn Runner,
}

impl Gh for GhRunner<'_> {
    fn gh(&mut self, args: &[String]) -> Result<String, String> {
        let r = self.runner.run(self.repo, &GateCmd { program: "gh".into(), args: args.to_vec(), env: vec![("GH_PROMPT_DISABLED", "1")] });
        match (r.started, r.ok) {
            (true, true) => Ok(r.output),
            _ => Err(format!("gh {}: {}", args.iter().take(2).cloned().collect::<Vec<_>>().join(" "), clean(r.output.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("failed"), 200))),
        }
    }
}

/// One GET of githubstatus.com: 10 s, no credentials, no cookies, no body, no redirect, a generic user agent.
pub struct StatusPage;

impl Http for StatusPage {
    fn get(&mut self, url: &str) -> Result<String, String> {
        if url != STATUS_SUMMARY && url != STATUS_INCIDENTS {
            return Err(format!("not a status-page address: {url}"));
        }
        let client = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none()).user_agent("delphi").build().map_err(|e| e.to_string())?;
        let resp = client.get(url).send().map_err(|e| e.without_url().to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        resp.text().map_err(|e| e.without_url().to_string())
    }
}

/// Text from outside, made safe to print: no control characters, at most `n` characters.
pub fn clean(s: &str, n: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > n {
        format!("{}…", t.chars().take(n).collect::<String>())
    } else {
        t
    }
}

/// The JSON in a `gh` answer (a warning may come before it).
fn json_of(out: &str) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str(out.trim()) {
        return Ok(v);
    }
    let start = out.find(['{', '[']).ok_or("gh gave no JSON")?;
    let end = out.rfind(['}', ']']).filter(|e| *e >= start).ok_or("gh gave no JSON")?;
    serde_json::from_str(&out[start..=end]).map_err(|e| format!("cannot read gh's JSON: {e}"))
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn secs(t: &str) -> Option<i64> {
    delphi_core::time::parse_rfc3339(t)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunInfo {
    pub id: u64,
    pub workflow: String,
    pub head: String,
    pub branch: String,
    pub attempt: u64,
    /// The run's latest attempt (`attempt` is lower when an earlier one is judged).
    pub latest: u64,
    pub status: String,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub runner: String,
    pub created: String,
    pub completed: String,
    /// `(name, conclusion)` in order.
    pub steps: Vec<(String, String)>,
}

impl Job {
    fn failed(&self) -> bool {
        matches!(self.conclusion.as_str(), "failure" | "cancelled" | "timed_out" | "startup_failure")
    }
    fn starved(&self) -> bool {
        self.conclusion == "cancelled" && self.steps.is_empty() && self.runner.is_empty()
    }
    fn summary(&self) -> bool {
        SUMMARY_JOBS.contains(&self.name.as_str())
    }
}

pub fn parse_run(v: &Value) -> RunInfo {
    RunInfo { id: v["databaseId"].as_u64().unwrap_or(0), workflow: s(v, "workflowName"), head: s(v, "headSha"), branch: s(v, "headBranch"), attempt: v["attempt"].as_u64().unwrap_or(1), latest: v["attempt"].as_u64().unwrap_or(1), status: s(v, "status"), created: s(v, "createdAt"), updated: s(v, "updatedAt") }
}

/// The jobs of `GET /repos/{owner}/{repo}/actions/runs/<run>/attempts/<n>/jobs`.
pub fn parse_jobs(v: &Value) -> Vec<Job> {
    v["jobs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|j| Job {
            id: j["id"].as_u64().unwrap_or(0),
            name: s(j, "name"),
            status: s(j, "status"),
            conclusion: s(j, "conclusion"),
            runner: s(j, "runner_name"),
            created: s(j, "created_at"),
            completed: s(j, "completed_at"),
            steps: j["steps"].as_array().into_iter().flatten().map(|st| (s(st, "name"), s(st, "conclusion"))).collect(),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Flaky,
    Failed,
}

/// One test case of a nextest JUnit report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// `<classname> <name>`, as `dev/flaky_record.py` names it.
    pub test: String,
    pub class: String,
    pub name: String,
    pub outcome: Outcome,
    /// The `message` of its `<failure>` and the first assertion line after the panic.
    pub assertion: String,
    /// The file the panic names, when it does.
    pub file: Option<String>,
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#10;", "\n").replace("&amp;", "&")
}

/// Every test case of a nextest JUnit report: `<failure>` or `<error>` is failed (it failed its retry too), `<flakyFailure>` or
/// `<flakyError>` alone is flaky, anything else passed (spec 125 R6, the rules of `dev/flaky_record.py`).
pub fn junit_cases(xml: &str) -> Vec<Case> {
    let case = regex::Regex::new(r#"(?s)<testcase\b([^>]*?)(?:/>|>(.*?)</testcase>)"#).unwrap();
    let attr = |attrs: &str, k: &str| regex::Regex::new(&format!(r#"\b{k}="([^"]*)""#)).unwrap().captures(attrs).map(|c| unescape(&c[1])).unwrap_or_default();
    let failure = regex::Regex::new(r#"(?s)<(failure|error)\b([^>]*?)(?:/>|>(.*?)</(?:failure|error)>)"#).unwrap();
    let file = regex::Regex::new(r"panicked at ([^\s:]+\.rs):\d+").unwrap();
    case.captures_iter(xml)
        .map(|c| {
            let attrs = c.get(1).map_or("", |m| m.as_str());
            let inner = c.get(2).map_or("", |m| m.as_str());
            let (class, name) = (attr(attrs, "classname"), attr(attrs, "name"));
            let (outcome, assertion, f) = match failure.captures(inner) {
                Some(fc) => {
                    let message = attr(fc.get(2).map_or("", |m| m.as_str()), "message");
                    let body = unescape(fc.get(3).map_or("", |m| m.as_str()));
                    let after = body.lines().skip_while(|l| !l.contains("panicked at")).skip(1).map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                    let first = if after.is_empty() { body.lines().map(str::trim).find(|l| l.contains("assertion")).unwrap_or("") } else { after };
                    let text = if first.is_empty() { message.clone() } else { format!("{message}: {first}") };
                    let f = file.captures(&message).or_else(|| file.captures(&body)).map(|m| m[1].to_string());
                    (Outcome::Failed, clean(&text, 400), f)
                }
                None if inner.contains("<flakyFailure") || inner.contains("<flakyError") => (Outcome::Flaky, String::new(), None),
                None => (Outcome::Passed, String::new(), None),
            };
            Case { test: format!("{class} {name}").trim().to_string(), class, name, outcome, assertion, file: f }
        })
        .collect()
}

/// The command that runs one test of a nextest JUnit report alone: `delphi::bin/delphi` is the `delphi` binary's tests,
/// `delphi::e2e` the integration test `e2e`, a bare crate name its library.
pub fn reproduce(c: &Case) -> String {
    let (krate, target) = c.class.split_once("::").unwrap_or((c.class.as_str(), ""));
    let which = match target.strip_prefix("bin/") {
        Some(b) => format!(" --bin {b}"),
        None if target.is_empty() => " --lib".to_string(),
        None => format!(" --test {target}"),
    };
    format!("cargo test -p {krate}{which} {} -- --exact", c.name)
}

/// What a command needs besides its argument.
pub struct Env<'a> {
    pub gh: &'a mut dyn Gh,
    pub http: &'a mut dyn Http,
    /// `--offline`: no request leaves for the status page.
    pub offline: bool,
    pub home: PathBuf,
    pub runs: usize,
    pub now: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirstFailure {
    pub job: String,
    pub step: Option<String>,
    pub test: Option<String>,
    pub assertion: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub run: Option<RunInfo>,
    /// `no-run`, `starvation`, `outage`, `flake`, `failure`, `green` or `pending`; `None` when no class fits.
    pub class: Option<&'static str>,
    pub evidence: Vec<String>,
    pub first_failure: Option<FirstFailure>,
    pub related_to_diff: Option<bool>,
    pub next: Next,
}

impl Verdict {
    fn new(run: &RunInfo, class: &'static str, evidence: Vec<String>, next: Next) -> Verdict {
        Verdict { run: Some(run.clone()), class: Some(class), evidence, first_failure: None, related_to_diff: None, next }
    }
    /// Which of several runs to report for a pull request: the one most in need of an action.
    fn rank(&self) -> usize {
        ["failure", "flake", "starvation", "outage", "pending", "green"].iter().position(|c| Some(*c) == self.class).unwrap_or(0)
    }
    pub fn json(&self) -> Value {
        let r = self.run.as_ref();
        json!({
            "run": r.map(|r| r.id),
            "workflow": r.map(|r| r.workflow.clone()),
            "head": r.map(|r| r.head.clone()),
            "attempt": r.map(|r| r.attempt),
            "class": self.class,
            "evidence": self.evidence,
            "first_failure": self.first_failure.as_ref().map(|f| json!({"job": f.job, "step": f.step, "test": f.test, "assertion": f.assertion})),
            "related_to_diff": self.related_to_diff,
            "next": self.next.json(),
        })
    }
    pub fn text(&self) -> String {
        let mut t = match &self.run {
            Some(r) => format!("ci why: run {} ({}, attempt {}, head {}): {}\n", r.id, r.workflow, r.attempt, &r.head[..r.head.len().min(12)], self.class.unwrap_or("no class fits")),
            None => format!("ci why: {}\n", self.class.unwrap_or("no class fits")),
        };
        for e in &self.evidence {
            t.push_str(&format!("  - {e}\n"));
        }
        if let Some(f) = &self.first_failure {
            let what = f.test.clone().or_else(|| f.step.clone().map(|s| format!("step {s}"))).unwrap_or_default();
            t.push_str(&format!("  first failure: {}, {}: {}\n", f.job, what, f.assertion));
        }
        if let Some(r) = self.related_to_diff {
            t.push_str(&format!("  related to the diff: {}\n", if r { "yes" } else { "no" }));
        }
        t.push_str(&format!("next: {}\n", self.next.line()));
        t
    }
}

/// The pull request around a run, when the argument was one.
pub struct PrCtx {
    pub number: u64,
    pub files: Vec<String>,
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

/// Judge one run (its latest attempt, or `attempt`), in the order of §15.4's table.
pub fn judge_run(env: &mut Env, id: u64, attempt: Option<u64>, pr: Option<&PrCtx>) -> Result<Verdict, String> {
    let mut v = judge_attempt(env, id, attempt, pr)?;
    // An earlier attempt was already rerun: a rerun, or a wait for one, is not the next step; the latest attempt is.
    let (a, latest) = v.run.as_ref().map_or((0, 0), |r| (r.attempt, r.latest));
    if a < latest && (v.class == Some("starvation") || v.next.run.as_deref().is_some_and(|r| r.starts_with("gh run rerun"))) {
        v.next = Next::builder(Some(format!("delphi ci why {id}")), format!("attempt {a} was already rerun (the latest is attempt {latest}): judge the latest"));
    }
    Ok(v)
}

fn judge_attempt(env: &mut Env, id: u64, attempt: Option<u64>, pr: Option<&PrCtx>) -> Result<Verdict, String> {
    let mut run = parse_run(&json_of(&env.gh.gh(&args(&["run", "view", &id.to_string(), "--json", "databaseId,workflowName,headSha,headBranch,event,attempt,status,conclusion,createdAt,updatedAt"]))?)?);
    let latest = run.attempt;
    if let Some(a) = attempt.filter(|a| *a != latest) {
        if a == 0 || a > latest {
            return Err(format!("run {id} has attempts 1 to {latest}, not {a}"));
        }
        run.attempt = a;
        run.status = "completed".into();
    }
    let mut evidence: Vec<String> = Vec::new();
    let jobs = parse_jobs(&json_of(&env.gh.gh(&args(&["api", &format!("repos/{{owner}}/{{repo}}/actions/runs/{id}/attempts/{}/jobs?per_page=100", run.attempt)]))?)?);
    let again = format!("delphi ci why {id}");
    let rerun = format!("gh run rerun {id} --failed");

    // 1. starvation: cancelled with no steps and no runner (and GitHub's "not acquired" note), or queued too long.
    let starved: Vec<&Job> = jobs.iter().filter(|j| j.starved()).collect();
    let others: Vec<&Job> = jobs.iter().filter(|j| j.failed() && !j.starved() && !j.summary()).collect();
    if !starved.is_empty() {
        let mut noted = true;
        for j in starved.iter().take(5) {
            let notes = annotations(env, j.id)?;
            let has = notes.iter().any(|n| n.contains(NOT_ACQUIRED));
            noted &= has;
            evidence.push(format!("{} ended cancelled with no steps and no runner{}", j.name, if has { ", with GitHub's note \"The job was not acquired by Runner\"" } else { "; GitHub's \"not acquired\" note is missing (spec 135 §15.11 item 2)" }));
        }
        for o in &others {
            evidence.push(format!("also not passed: {} ({}); judge it again after the rerun", o.name, o.conclusion));
        }
        let auto = run.attempt == 1 && run.workflow == "ci" && noted && others.is_empty() && starved.iter().all(|j| j.name.starts_with("macos"));
        let next = if auto { Next::wait(None, format!("the macos rerun workflow (spec 125-A3) reruns this run's failed jobs once, by itself; then `{again}`")) } else { Next::builder(Some(rerun.clone()), "a job never got a runner: GitHub's capacity, not the code; rerun the failed jobs once") };
        return Ok(Verdict::new(&run, "starvation", evidence, next));
    }
    let queued: Vec<(&Job, i64)> = jobs.iter().filter(|j| matches!(j.status.as_str(), "queued" | "waiting" | "pending")).filter_map(|j| secs(&j.created).map(|c| (j, env.now - c))).filter(|(_, w)| *w > QUEUED_TOO_LONG).collect();
    if let Some((j, w)) = queued.first() {
        evidence.push(format!("{} has been queued for {} minutes with no runner", j.name, w / 60));
        return Ok(Verdict::new(&run, "starvation", evidence, Next::wait(Some(format!("gh run watch {id}")), format!("a job is waiting for a runner GitHub does not have; once the run ends, `{again}`"))));
    }

    // 2. green or pending, when nothing failed.
    let failed: Vec<&Job> = {
        let mut f: Vec<&Job> = jobs.iter().filter(|j| j.failed()).collect();
        f.sort_by_key(|j| j.summary());
        f
    };
    if failed.is_empty() {
        if jobs.iter().any(|j| j.status != "completed") {
            return Ok(Verdict::new(&run, "pending", vec!["some jobs still run".into()], Next::wait(Some(format!("gh run watch {id}")), "CI is running")));
        }
        let next = match pr {
            Some(p) => Next::builder(Some(format!("delphi forge preflight {}", p.number)), "every job passed"),
            None => Next::builder(None, "every job passed: nothing to do"),
        };
        return Ok(Verdict::new(&run, "green", vec![format!("{} job(s), none failed", jobs.len())], next));
    }

    // 3. outage, before the code is blamed.
    let (start, end) = span(&run, &jobs);
    match outage(env, start, end) {
        Ok(found) if !found.is_empty() => {
            let say = format!("GitHub reports {}; do not push or rerun until it is resolved, then `{again}`", found.join("; "));
            evidence.extend(found.iter().map(|f| format!("status page: {f}")));
            return Ok(Verdict::new(&run, "outage", evidence, Next::wait(None, say)));
        }
        Ok(_) => evidence.push("status page: the components CI needs are operational, and no incident of theirs overlaps the run".into()),
        Err(e) => evidence.push(e),
    }

    // 4. flake and 5. failure, by the JUnit reports.
    let mut notes = Vec::new();
    // A run's artifacts are its latest attempt's, so an earlier attempt has no report of its own to read.
    let here = if run.attempt == latest { junit_of(env, &run, &mut notes) } else { Vec::new() };
    if run.attempt != latest {
        notes.push(format!("JUnit reports not read: the run's artifacts are attempt {latest}'s, not attempt {}'s", run.attempt));
    }
    evidence.append(&mut notes);
    if let Some(first) = here.iter().find(|c| c.outcome == Outcome::Failed) {
        let job = failed.iter().find(|j| j.name.contains("test")).or(failed.first()).map(|j| j.name.clone()).unwrap_or_default();
        let ff = FirstFailure { job, step: None, test: Some(first.test.clone()), assertion: first.assertion.clone() };
        let history = history(env, &run, &mut evidence)?;
        let flaky_in: Vec<u64> = history.iter().filter(|(_, _, t)| t.get(&first.test) == Some(&Outcome::Flaky)).map(|(r, _, _)| *r).collect();
        let related = pr.and_then(|p| first.file.as_ref().map(|f| p.files.iter().any(|x| x == f)));
        if !flaky_in.is_empty() {
            let ids = flaky_in.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", ");
            evidence.push(format!("{} failed both tries here and was flaky in run(s) {ids}", first.test));
            let owner = if flaky_in.len() >= 2 { format!("; it needs an owner (spec 125-A1 rule 3): open an issue naming runs {ids}") } else { String::new() };
            let mut v = Verdict::new(&run, "flake", evidence, Next::builder(Some(rerun), format!("a known flake under load: rerun the failed jobs once{owner}")));
            v.first_failure = Some(ff);
            v.related_to_diff = related;
            return Ok(v);
        }
        let on_main = history.iter().find(|(_, b, _)| b == "main").filter(|(r, _, t)| *r != run.id && t.get(&first.test) == Some(&Outcome::Failed)).map(|(r, _, _)| *r);
        let repro = reproduce(first);
        let next = match (on_main, related) {
            (Some(m), _) => Next::operator(None, format!("{} also fails in the newest ci run on main ({m}): not this pull request's; report it", first.test)),
            (None, Some(true)) => Next::builder(Some(repro), format!("{} is in this pull request's diff: reproduce it, then fix", first.file.clone().unwrap_or_default())),
            _ => Next::builder(Some(repro), "reproduce it, then read it against the diff"),
        };
        let mut v = Verdict::new(&run, "failure", evidence, next);
        v.first_failure = Some(ff);
        v.related_to_diff = related;
        return Ok(v);
    }
    let flaky_here: Vec<&Case> = here.iter().filter(|c| c.outcome == Outcome::Flaky).collect();
    if !flaky_here.is_empty() {
        evidence.push(format!("flaky here (passed on the retry, not a failure): {}", flaky_here.iter().map(|c| c.test.as_str()).collect::<Vec<_>>().join(", ")));
    }

    // 5. failure with no failing test: the first failing step, and its first error line (or GitHub's note on the job).
    let job = failed[0];
    let step = job.steps.iter().find(|(_, c)| c == "failure" || c == "cancelled").map(|(n, _)| n.clone());
    let notes = annotations(env, job.id)?;
    let mut ff = FirstFailure { job: job.name.clone(), step: step.clone(), test: None, assertion: String::new() };
    if let Some(t) = notes.iter().find(|n| n.contains(TIMED_OUT)) {
        ff.assertion = clean(t, 300);
        let mut v = Verdict::new(&run, "failure", evidence, Next::builder(Some(rerun), format!("{} ran past its timeout-minutes{}: a slow or stuck runner more often than the code; rerun once, and if it times out again read the step's log (`gh run view {id} --log-failed`) against the diff", job.name, step.map(|s| format!(" in step {s}")).unwrap_or_default())));
        v.first_failure = Some(ff);
        return Ok(v);
    }
    ff.assertion = if run.attempt == latest { first_error(&env.gh.gh(&args(&["run", "view", &id.to_string(), "--log-failed"]))?, &job.name) } else { None }.or_else(|| notes.first().map(|n| clean(n, 300))).unwrap_or_else(|| "no error line found".into());
    let at = ff.step.as_ref().map(|s| format!(" at step {s}")).unwrap_or_default();
    if service_error(&ff.assertion) || notes.iter().any(|n| service_error(n)) {
        evidence.push("the error is GitHub's own artifact or cache service not answering (`/twirp/github.actions.`), not the code".into());
        let say = format!("{} failed{at} because GitHub's artifact service did not answer: rerun the failed jobs once; if it fails the same way again it is GitHub's, so wait and run `delphi ci why {id}` again for the status page", job.name);
        let mut v = Verdict::new(&run, "failure", evidence, Next::builder(Some(rerun), say));
        v.first_failure = Some(ff);
        return Ok(v);
    }
    let mut v = Verdict::new(&run, "failure", evidence, Next::builder(Some(format!("gh run view {id} --log-failed")), format!("{} failed{at}: read it against the diff", job.name)));
    v.first_failure = Some(ff);
    Ok(v)
}

/// A line that is one of GitHub's own services failing ([`SERVICE_ERRORS`]).
pub fn service_error(line: &str) -> bool {
    SERVICE_ERRORS.iter().any(|m| line.contains(m))
}

/// The failure-level notes GitHub left on a job (`GET /repos/{owner}/{repo}/check-runs/<job>/annotations`).
fn annotations(env: &mut Env, job: u64) -> Result<Vec<String>, String> {
    let v = json_of(&env.gh.gh(&args(&["api", &format!("repos/{{owner}}/{{repo}}/check-runs/{job}/annotations")]))?)?;
    Ok(v.as_array().into_iter().flatten().filter(|a| s(a, "annotation_level") == "failure").map(|a| s(a, "message")).collect())
}

/// The first error line of `job` in `gh run view --log-failed` (lines `<job>\t<step>\t<time> <text>`): a compiler's or a
/// tool's `error:`/`error[...]` first, else GitHub's `##[error]`.
pub fn first_error(log: &str, job: &str) -> Option<String> {
    let texts: Vec<&str> = log.lines().filter_map(|l| l.split_once('\t').filter(|(j, _)| j.trim_start_matches('\u{feff}') == job).map(|(_, r)| r)).map(|r| r.split_once('\t').map_or(r, |(_, t)| t)).map(|t| t.split_once(' ').map_or(t, |(_, x)| x).trim()).collect();
    texts.iter().find(|t| t.starts_with("error:") || t.starts_with("error[")).or_else(|| texts.iter().find(|t| t.starts_with("##[error]"))).map(|t| clean(t, 300))
}

/// The run's start and end, from its jobs (the run's own times when a job has none).
fn span(run: &RunInfo, jobs: &[Job]) -> (i64, i64) {
    let start = jobs.iter().filter_map(|j| secs(&j.created)).min().or_else(|| secs(&run.created)).unwrap_or(0);
    let end = jobs.iter().filter_map(|j| secs(&j.completed)).max().or_else(|| secs(&run.updated)).unwrap_or(start);
    (start, end.max(start))
}

/// The status page's word on the components CI needs: each one not `operational` now, and, for a run that ended more than
/// ten minutes ago, each incident naming one of them whose time overlaps the run. `Err` is the evidence line when it could
/// not be read (or was not asked, `--offline`); classification goes on either way.
fn outage(env: &mut Env, start: i64, end: i64) -> Result<Vec<String>, String> {
    let now = env.now;
    if env.offline {
        return Err("outage: not checked (--offline)".into());
    }
    let http = &mut *env.http;
    let unknown = |e: String| format!("outage: unknown (the status page could not be read: {})", clean(&e, 120));
    let summary: Value = serde_json::from_str(&http.get(STATUS_SUMMARY).map_err(unknown)?).map_err(|e| unknown(e.to_string()))?;
    let mut found: Vec<String> = summary["components"].as_array().into_iter().flatten().filter(|c| WATCHED.contains(&s(c, "name").as_str()) && s(c, "status") != "operational").map(|c| format!("{}: {}", clean(&s(c, "name"), 40), clean(&s(c, "status"), 40))).collect();
    if !found.is_empty() {
        if let Some(i) = summary["incidents"].as_array().and_then(|a| a.first()) {
            found[0].push_str(&format!(" ({})", clean(&s(i, "name"), 120)));
        }
        return Ok(found);
    }
    if now - end > 10 * 60 {
        let inc: Value = serde_json::from_str(&http.get(STATUS_INCIDENTS).map_err(unknown)?).map_err(|e| unknown(e.to_string()))?;
        for i in inc["incidents"].as_array().into_iter().flatten() {
            let names: Vec<String> = i["components"].as_array().into_iter().flatten().map(|c| s(c, "name")).filter(|n| WATCHED.contains(&n.as_str())).collect();
            let (Some(from), to) = (secs(&s(i, "created_at")), secs(&s(i, "resolved_at")).unwrap_or(now)) else { continue };
            if !names.is_empty() && from <= end && to >= start {
                found.push(format!("{}: an incident during the run ({}, {})", names.join(", "), clean(&s(i, "name"), 120), clean(&s(i, "status"), 20)));
            }
        }
    }
    Ok(found)
}

/// A run's JUnit test cases, from the cache or by `gh run download` into it. A run whose artifacts are gone has none.
fn junit_of(env: &mut Env, run: &RunInfo, notes: &mut Vec<String>) -> Vec<Case> {
    let dir = env.home.join("ci").join("junit").join(run.id.to_string()).join(run.attempt.to_string());
    let done = dir.join(".done");
    if !done.exists() {
        let part = dir.with_extension("partial");
        let _ = std::fs::remove_dir_all(&part);
        if let Err(e) = std::fs::create_dir_all(&part) {
            notes.push(format!("cannot make the cache {}: {e}", part.display()));
            return Vec::new();
        }
        let got = env.gh.gh(&args(&["run", "download", &run.id.to_string(), "--pattern", "junit-*", "--dir", &part.to_string_lossy()]));
        let gone = matches!(&got, Err(e) if e.contains("no valid artifacts") || e.contains("no artifact"));
        if got.is_err() && !gone {
            notes.push(format!("JUnit reports of run {} not read: {}", run.id, got.err().unwrap_or_default()));
            let _ = std::fs::remove_dir_all(&part);
            return Vec::new();
        }
        // A finished attempt's reports never change; one still running is read again next time.
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::rename(&part, &dir).is_err() || (run.status == "completed" && std::fs::write(&done, if gone { "none" } else { "ok" }).is_err()) {
            notes.push(format!("cannot keep run {}'s reports in {}", run.id, dir.display()));
        }
    }
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(&dir).into_iter().flatten().map(|e| e.into_path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
    files.sort();
    files.iter().flat_map(|p| junit_cases(&std::fs::read_to_string(p).unwrap_or_default())).collect()
}

/// The last `env.runs` finished `ci` runs on `main` or this run's branch, other than this one, newest first: `(id, branch,
/// the worst outcome of each test in it)`.
type Seen = (u64, String, BTreeMap<String, Outcome>);

fn history(env: &mut Env, run: &RunInfo, evidence: &mut Vec<String>) -> Result<Vec<Seen>, String> {
    let limit = (env.runs * 3).clamp(1, 200).to_string();
    let listed = json_of(&env.gh.gh(&args(&["run", "list", "--workflow", "ci", "--limit", &limit, "--json", "databaseId,headBranch,status,attempt,createdAt"]))?)?;
    let mut out = Vec::new();
    let mut gone = 0;
    for r in listed.as_array().into_iter().flatten() {
        let other = RunInfo { id: r["databaseId"].as_u64().unwrap_or(0), branch: s(r, "headBranch"), attempt: r["attempt"].as_u64().unwrap_or(1), status: s(r, "status"), ..Default::default() };
        if other.id == run.id || other.status != "completed" || !(other.branch == "main" || other.branch == run.branch) {
            continue;
        }
        if out.len() >= env.runs {
            break;
        }
        let mut notes = Vec::new();
        let cases = junit_of(env, &other, &mut notes);
        if cases.is_empty() {
            gone += 1;
        }
        let mut worst: BTreeMap<String, Outcome> = BTreeMap::new();
        for c in cases {
            let w = worst.entry(c.test).or_insert(Outcome::Passed);
            if (c.outcome as u8) > (*w as u8) {
                *w = c.outcome;
            }
        }
        out.push((other.id, other.branch, worst));
    }
    evidence.push(format!("flake record: {} earlier ci run(s) on main or {} read ({} with no JUnit report)", out.len(), run.branch, gone));
    Ok(out)
}

/// A pull request: the newest run of each workflow on its head, each judged, the worst reported.
pub fn judge_pr(env: &mut Env, n: u64) -> Result<Verdict, String> {
    let v = json_of(&env.gh.gh(&args(&["pr", "view", &n.to_string(), "--json", "headRefOid,mergeStateStatus,files"]))?)?;
    let head = s(&v, "headRefOid");
    let files: Vec<String> = v["files"].as_array().into_iter().flatten().map(|f| s(f, "path")).collect();
    if !crate::forge_preflight::arg_safe(&head) {
        return Err(format!("pull request #{n} has no readable head commit"));
    }
    let runs = json_of(&env.gh.gh(&args(&["run", "list", "--commit", &head, "--limit", "30", "--json", "databaseId,workflowName,createdAt"]))?)?;
    let mut newest: BTreeMap<String, (String, u64)> = BTreeMap::new();
    for r in runs.as_array().into_iter().flatten() {
        let (w, c, id) = (s(r, "workflowName"), s(r, "createdAt"), r["databaseId"].as_u64().unwrap_or(0));
        if newest.get(&w).is_none_or(|(old, _)| c > *old) {
            newest.insert(w, (c, id));
        }
    }
    let short = &head[..head.len().min(12)];
    if newest.is_empty() {
        let state = s(&v, "mergeStateStatus");
        let evidence = vec![format!("no run on head {short}; mergeStateStatus {state}")];
        let (class, next) = if state == "DIRTY" {
            (Some("no-run"), Next::builder(Some(format!("delphi forge sync {n}")), "a conflicting pull request runs no CI: merge main in"))
        } else {
            (None, Next::operator(None, "no run on the head and no conflict: no class fits; look at the pull request's checks page"))
        };
        return Ok(Verdict { run: None, class, evidence, first_failure: None, related_to_diff: None, next });
    }
    let ctx = PrCtx { number: n, files };
    let mut all = Vec::new();
    for (_, (_, id)) in newest {
        all.push(judge_run(env, id, None, Some(&ctx))?);
    }
    let lines: Vec<String> = all.iter().filter_map(|x| x.run.as_ref().map(|r| format!("{} run {}: {}", r.workflow, r.id, x.class.unwrap_or("?")))).collect();
    all.sort_by_key(Verdict::rank);
    let mut worst = all.swap_remove(0);
    if lines.len() > 1 {
        worst.evidence.insert(0, format!("runs on head {short}: {}", lines.join("; ")));
    }
    Ok(worst)
}

/// `<run | PR>`: a run id or an Actions run link is a run; a pull request number (`#` allowed) or link is a pull request.
pub fn target(arg: &str) -> Option<(bool, u64)> {
    let tail = |key: &str| arg.split_once(key).map(|(_, t)| t.split(['/', '?', '#']).next().unwrap_or(""));
    let (run, num) = match (tail("/actions/runs/"), tail("/pull/")) {
        (Some(t), _) => (Some(true), t),
        (_, Some(t)) => (Some(false), t),
        _ => (None, arg.trim_start_matches('#')),
    };
    let n: u64 = num.parse().ok().filter(|n| *n > 0 && num.chars().all(|c| c.is_ascii_digit()))?;
    Some((run.unwrap_or(n >= RUN_ID_MIN), n))
}

/// `ci why <run | PR> [--attempt <n>] [--json]`, with the `gh` and the status page given (fakes in the tests).
pub fn run(env: &mut Env, arg: &str, attempt: Option<u64>, as_json: bool) -> Out {
    let Some((is_run, n)) = target(arg) else {
        return Out { code: 2, out: String::new(), err: format!("delphi ci why: `{}` is not a run id or a pull request number", clean(arg, 80)) };
    };
    if attempt.is_some() && !is_run {
        return Out { code: 2, out: String::new(), err: "delphi ci why: --attempt goes with a run, not a pull request".into() };
    }
    let judged = if is_run { judge_run(env, n, attempt, None) } else { judge_pr(env, n) };
    match judged {
        Ok(v) => Out { code: if v.class.is_some() { 0 } else { 1 }, out: if as_json { format!("{}\n", v.json()) } else { v.text() }, err: String::new() },
        Err(e) => {
            let line = format!("gh failed, so nothing was judged: {e}");
            let out = if as_json { format!("{}\n", json!({"run": null, "class": null, "evidence": [line], "first_failure": null, "related_to_diff": null, "next": Next::builder(Some("gh auth status".into()), "fix gh, then run ci why again").json()})) } else { String::new() };
            Out { code: 4, out, err: format!("delphi ci why: {line}") }
        }
    }
}

pub fn usage() -> &'static str {
    "usage: delphi ci why <run | PR> [--attempt <n>] [--json] [--runs <n>] [--offline] [--repo <dir>] [--home <dir>]"
}

/// `delphi ci <subcommand>`.
pub fn exec(a: &[String]) -> Out {
    let usage_err = |why: &str| Out { code: 2, out: String::new(), err: format!("delphi ci: {why}\n{}", usage()) };
    let rest = &a[1.min(a.len())..];
    let mut pos: Vec<&String> = Vec::new();
    let mut it = rest.iter();
    while let Some(x) = it.next() {
        if ["--runs", "--attempt", "--repo", "--home"].contains(&x.as_str()) {
            it.next();
        } else if !x.starts_with("--") {
            pos.push(x);
        }
    }
    if a.first().map(String::as_str) != Some("why") {
        return usage_err("name a subcommand (why)");
    }
    let [target] = &pos[..] else { return usage_err("why takes one run id or pull request number") };
    let num = |k: &str| crate::flag(rest, k).map(|v| v.parse::<u64>().ok().filter(|n| *n > 0).ok_or_else(|| format!("{k} takes a positive number")));
    let runs = match num("--runs") {
        None => DEFAULT_RUNS,
        Some(Ok(n)) => n.min(100) as usize,
        Some(Err(e)) => return usage_err(&e),
    };
    let attempt = match num("--attempt") {
        None => None,
        Some(Ok(n)) => Some(n),
        Some(Err(e)) => return usage_err(&e),
    };
    let repo = crate::flag(rest, "--repo").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let home = crate::home::delphi_home(crate::flag(rest, "--home").as_deref());
    let mut runner = crate::finisher_gates::SystemRunner;
    let mut gh = GhRunner { repo: &repo, runner: &mut runner };
    let mut page = StatusPage;
    let offline = rest.iter().any(|x| x == "--offline");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut env = Env { gh: &mut gh, http: &mut page, offline, home, runs, now };
    run(&mut env, target, attempt, rest.iter().any(|x| x == "--json"))
}

pub fn cli(a: &[String]) -> i32 {
    let o = exec(a);
    print!("{}", o.out);
    if !o.err.is_empty() {
        eprintln!("{}", o.err.trim_end());
    }
    o.code
}

#[cfg(test)]
#[path = "ci_why_tests.rs"]
mod tests;
