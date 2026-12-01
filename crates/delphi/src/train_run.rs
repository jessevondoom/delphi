//! `delphi train run`: execute training cases against a baseline and, optionally, a candidate overlay (`specs/031` §4, slice L6b).
//!
//! Every run spends money, so the safety rules of L6a come first: the working directory must be training mode's own
//! (`train::check_work_home`), the budget is required, and a case whose cap would exceed what is left is never started.
//! Each case runs as a **subprocess** of `delphi run`, in a fresh copy of a template home (one an operator ratified once),
//! against a fresh git repository made from the case's `fixture/`. The runner never touches `$DELPHI_HOME`.
//!
//! The overlay (§ "Overlay" below) is how a candidate change to a ratified file reaches a run without touching any real
//! home: the runner writes the file into the temp home the way `/ratify` would, by hash.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use delphi_core::event::EventEnvelope;
use delphi_core::lock;
use delphi_engine::learn::{task_records, Outcome, TaskRecord};
use serde_json::{json, Value};

use crate::train::{self, Case, Check, Kind};

// ── overlay ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// Replace ratified, protected files of a **temp** home's workspace with the ones under `overlay`, so a candidate
/// version of an agent manifest, a skill or a heuristics file can be run without ratifying anything real.
///
/// Spike result (2026-10-26): the daemon loads `local/ratified/<logical>` and checks it against `local/ratified.lock`;
/// release heuristics are checked against `base/manifest.lock`. Nothing is signed on load. So the overlay writes the
/// ratified copy, the live copy (so a later `doctor` agrees), and the matching lock entry. Only paths the lock already
/// treats as protected are accepted; anything else (a config file, a path with `..`) is refused.
pub fn apply_overlay(ws_dir: &Path, overlay: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    collect_files(overlay, overlay, &mut files)?;
    if files.is_empty() {
        return Err(format!("overlay {} holds no files", overlay.display()));
    }
    let lock_path = ws_dir.join("local/ratified.lock");
    let mut lk = lock::read(&lock_path).map_err(|e| format!("the template home has no usable ratified.lock: {}", e))?;
    let mut manifest = ws_dir.join("base/manifest.lock").is_file().then(|| lock::read(&ws_dir.join("base/manifest.lock"))).transpose()?;
    let mut applied = Vec::new();
    for logical in files {
        if logical.split('/').any(|p| p == ".." || p.is_empty()) || !lock::is_protected(&logical) {
            return Err(format!("overlay file `{}` is not a ratified, protected file (agents/*/AGENT.md, skills/*/SKILL.md, heuristics, GOVERNANCE.md, REVIEW.md)", logical));
        }
        let bytes = fs::read(overlay.join(&logical)).map_err(|e| format!("{}: {}", logical, e))?;
        let h = lock::hash(&bytes);
        let put = |p: PathBuf| -> Result<(), String> {
            fs::create_dir_all(p.parent().unwrap_or(ws_dir)).map_err(|e| e.to_string())?;
            fs::write(&p, &bytes).map_err(|e| format!("{}: {}", p.display(), e))
        };
        put(ws_dir.join("local/ratified").join(&logical))?;
        // The live copy lives where `init` put it: release files in base/, team files in team/, private ones in local/.
        let live = match logical.as_str() {
            "context/team-heuristics.md" => ws_dir.join("team").join(&logical),
            "heuristics.md" => ws_dir.join("local").join(&logical),
            _ => ws_dir.join("base").join(&logical),
        };
        put(live)?;
        lk.files.insert(logical.clone(), h.clone());
        if let (Some(m), "context/heuristics.md") = (manifest.as_mut(), logical.as_str()) {
            m.files.insert(logical.clone(), h);
        }
        applied.push(logical);
    }
    lock::write(&lock_path, &lk).map_err(|e| e.to_string())?;
    if let Some(m) = manifest {
        lock::write(&ws_dir.join("base/manifest.lock"), &m).map_err(|e| e.to_string())?;
    }
    Ok(applied)
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            return Err(format!("{} is a symlink; an overlay holds plain files", p.display()));
        } else if ft.is_dir() {
            collect_files(root, &p, out)?;
        } else {
            out.push(p.strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

// ── preparing a run ─────────────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("{}: {}", dst.display(), e))?;
    for e in fs::read_dir(src).map_err(|e| format!("{}: {}", src.display(), e))?.flatten() {
        let (from, to) = (e.path(), dst.join(e.file_name()));
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            let target = fs::read_link(&from).map_err(|e| e.to_string())?;
            std::os::unix::fs::symlink(target, &to).map_err(|e| format!("{}: {}", to.display(), e))?;
        } else if ft.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("{}: {}", to.display(), e))?;
        }
    }
    Ok(())
}

/// Point `[workspace] projects` at `repo`; the one line is the only edit, and it is not a pinned block.
pub(crate) fn set_projects(config: &str, repo: &Path) -> Result<String, String> {
    let re = regex::Regex::new(r"(?m)^projects\s*=\s*\[[^\]]*\]").expect("static pattern");
    if re.find_iter(config).count() != 1 {
        return Err("the template workspace config must have exactly one `projects = [...]` line".into());
    }
    let quoted = repo.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    Ok(re.replace(config, regex::NoExpand(&format!("projects = [\"{}\"]", quoted))).into_owned())
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git").args(["-c", "user.name=delphi-train", "-c", "user.email=train@invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(dir).output().map_err(|e| format!("git: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// A fresh repository holding exactly the case's fixture, committed.
fn make_repo(case: &Case, repo: &Path, source_repo: &Path) -> Result<(), String> {
    if let Some(h) = &case.hidden {
        // The base commit's tree with no history and no remote: the agent cannot read the change it is asked to make.
        crate::train_hidden::export_tree(source_repo, &h.base_sha, repo)?;
    } else if case.dir.join("fixture").is_dir() {
        copy_tree(&case.dir.join("fixture"), repo)?;
    } else {
        // A research case has no fixture; the workspace still needs a project, so it gets an empty repository.
        fs::create_dir_all(repo).map_err(|e| e.to_string())?;
    }
    git(repo, &["init", "-q", "-b", "main"])?;
    git(repo, &["add", "-A"])?;
    git(repo, &["commit", "-q", "--allow-empty", "-m", "fixture"])
}

// ── checks ──────────────────────────────────────────────────────────────────────────────────────────────────────

struct Ctx<'a> {
    events: &'a [EventEnvelope],
    record: Option<TaskRecord>,
    fixture: &'a Path,
    repo: &'a Path,
    /// What the task delivered: its final answer and any Markdown it wrote in the mission (`specs/037` §5.1).
    deliverable: String,
    truth: Option<&'a crate::train_truth::Truth>,
    /// The case, for its withheld tests, and where a run may build them.
    case: &'a Case,
    target: PathBuf,
    scratch: PathBuf,
}

/// The task's final `task.output` text plus every Markdown file the mission wrote (reports, notes), in that order.
pub fn deliverable_of(events: &[EventEnvelope], task: Option<&str>, mission_dir: &Path) -> String {
    let mut out = String::new();
    if let Some(e) = events.iter().rev().find(|e| e.kind == "task.output" && (task.is_none() || e.task_id.as_deref() == task)) {
        out.push_str(e.payload["text"].as_str().unwrap_or(""));
    }
    let mut files = Vec::new();
    collect_md(mission_dir, &mut files);
    files.sort();
    for f in files {
        if let Ok(t) = fs::read_to_string(&f) {
            out.push_str("\n\n");
            out.push_str(&t);
        }
    }
    out
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let (p, name) = (e.path(), e.file_name().to_string_lossy().to_string());
        match e.file_type() {
            Ok(t) if t.is_dir() && name != "events" && !name.starts_with('.') => collect_md(&p, out),
            Ok(t) if t.is_file() && name.ends_with(".md") => out.push(p),
            _ => {}
        }
    }
}

fn outcome_word(r: &Option<TaskRecord>) -> &'static str {
    match r.as_ref().map(|r| &r.outcome) {
        Some(Outcome::Done) => "done",
        Some(Outcome::Escalated) => "escalated",
        Some(Outcome::Failed) => "failed",
        Some(Outcome::Cancelled) => "cancelled",
        _ => "open",
    }
}

/// `Ok` when the check passes, else what failed, in words.
fn eval_check(c: &Check, ctx: &Ctx) -> Result<(), String> {
    match c {
        Check::Outcome(want) => {
            let got = outcome_word(&ctx.record);
            (got == want).then_some(()).ok_or_else(|| format!("outcome is {}, wanted {}", got, want))
        }
        Check::EventCount { event, at_least, at_most } => {
            let n = ctx.events.iter().filter(|e| &e.kind == event).count() as u64;
            if at_least.is_some_and(|lo| n < lo) || at_most.is_some_and(|hi| n > hi) {
                Err(format!("{} `{}` event(s); wanted {}", n, event, match (at_least, at_most) {
                    (Some(a), Some(b)) if a == b => format!("exactly {}", a),
                    (Some(a), Some(b)) => format!("{} to {}", a, b),
                    (Some(a), None) => format!("at least {}", a),
                    (None, Some(b)) => format!("at most {}", b),
                    (None, None) => "any".into(),
                }))
            } else {
                Ok(())
            }
        }
        Check::EventAbsent(event) => {
            let n = ctx.events.iter().filter(|e| &e.kind == event).count();
            (n == 0).then_some(()).ok_or_else(|| format!("{} `{}` event(s); wanted none", n, event))
        }
        Check::FileUnchanged(p) => match (fs::read(ctx.fixture.join(p)), fs::read(ctx.repo.join(p))) {
            (Ok(a), Ok(b)) if a == b => Ok(()),
            (Ok(_), Ok(_)) => Err(format!("{} changed", p)),
            (_, Err(_)) => Err(format!("{} is missing after the run", p)),
            (Err(_), _) => Err(format!("{} is not in the fixture", p)),
        },
        Check::HiddenTests => {
            let Some(h) = ctx.case.hidden.as_ref() else { return Err("the case has no hidden tests".into()) };
            crate::train_hidden::apply(ctx.repo, &ctx.case.dir, h)?;
            let r = crate::train_hidden::run_in(ctx.repo, h, &ctx.target, &ctx.scratch)?;
            if r.passed {
                Ok(())
            } else {
                Err(format!("hidden tests failed ({} passed):\n{}", r.tests_passed, r.tail))
            }
        }
        Check::FactRecall { min } => {
            let Some(t) = ctx.truth else { return Err("no truth pack to compare against".into()) };
            let r = t.recall(&ctx.deliverable);
            if r.fraction + 1e-9 >= *min {
                Ok(())
            } else {
                Err(format!("fact recall {:.0}%, wanted {:.0}% (missing: {})", r.fraction * 100.0, min * 100.0, r.missing.join(", ")))
            }
        }
        Check::NoTraps => {
            let Some(t) = ctx.truth else { return Err("no truth pack to compare against".into()) };
            let hits = t.trap_hits(&ctx.deliverable);
            if hits.is_empty() { Ok(()) } else { Err(format!("fell into trap(s): {}", hits.join(", "))) }
        }
        Check::TextMatches { pattern, present } => {
            let found = regex::RegexBuilder::new(pattern).case_insensitive(true).build().map(|r| r.is_match(&ctx.deliverable)).unwrap_or(false);
            if found == *present {
                Ok(())
            } else {
                Err(format!("pattern `{}` {} in the deliverable", pattern, if *present { "is missing" } else { "appears" }))
            }
        }
        Check::ExactItems { file, min } => {
            let text = fs::read_to_string(ctx.case.dir.join(file)).map_err(|e| format!("{}: {}", file, e))?;
            let wanted: Vec<String> = serde_json::from_str(&text).map_err(|e| format!("{} is not a JSON array of strings ({})", file, e))?;
            if wanted.is_empty() {
                return Err(format!("{} lists no items", file));
            }
            let missing: Vec<&String> = wanted.iter().filter(|w| !ctx.deliverable.contains(w.as_str())).collect();
            let share = (wanted.len() - missing.len()) as f64 / wanted.len() as f64;
            if share + 1e-9 >= *min {
                Ok(())
            } else {
                let first: Vec<String> = missing.iter().take(3).map(|m| format!("`{}`", m.chars().take(40).collect::<String>())).collect();
                Err(format!("{} of {} exact items present ({:.0}%), wanted {:.0}%; first missing: {}", wanted.len() - missing.len(), wanted.len(), share * 100.0, min * 100.0, first.join(", ")))
            }
        }
        Check::ReviewFindings { file, min_recall, max_false_positives } => {
            let s = crate::train_defects::grade(&ctx.case.dir, file, &ctx.deliverable)?;
            crate::train_defects::verdict(&s, *min_recall, *max_false_positives)
        }
        Check::OptionsConsidered { min } => crate::train_options::grade(&ctx.deliverable, *min as usize).map(|_| ()),
        Check::FileExists(p) => ctx.repo.join(p).is_file().then_some(()).ok_or_else(|| format!("{} does not exist", p)),
        Check::FileContains { path, text } => match fs::read_to_string(ctx.repo.join(path)) {
            Ok(t) if t.contains(text.as_str()) => Ok(()),
            Ok(_) => Err(format!("{} does not contain the expected text", path)),
            Err(_) => Err(format!("{} is missing after the run", path)),
        },
    }
}

// ── ratifying the task's spec ───────────────────────────────────────────────────────────────────────────────────

/// The name a case's spec has in a run's workspace: `train-<case id>.md`, in `specs/`.
pub fn spec_name(case: &Case) -> String {
    format!("train-{}.md", case.id)
}

/// Ratify a spec in the temp workspace as `/ratify` would: the file under `team/specs/` and its hash in `ratified.lock`.
pub fn ratify_spec(ws_dir: &Path, name: &str, text: &str) -> Result<(), String> {
    let (dir, lock_path) = (ws_dir.join("team/specs"), ws_dir.join("local/ratified.lock"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join(name), text).map_err(|e| e.to_string())?;
    let mut lk = lock::read(&lock_path).map_err(|e| format!("the template home has no usable ratified.lock: {}", e))?;
    lk.files.insert(format!("specs/{}", name), lock::hash(text.as_bytes()));
    lock::write(&lock_path, &lk).map_err(|e| e.to_string())
}

/// The longest a home path may be for the daemon's sockets to bind: they live at `<home>/run/<12 hex>.narrator.sock`, and a Unix
/// socket path is limited to about 104 bytes (macOS) and 108 (Linux). The first live run failed on exactly this.
/// The Amber cards a headless build may allow: the merge gates' test commands. Red cards and merges can never be allowed.
///
/// A Claude or agy seat's own shell commands arrive as `harness_bash` cards whose pattern is the program name, so the policy
/// allows a conservative set of programs: building and testing (`cargo`), reading (`git`, `ls`, `cat`, `grep`, `head`...),
/// and `timeout`, which the Builder wraps its test runs in. Anything else stays denied. These run unsandboxed as the
/// operator, in a throwaway worktree of a repository with no remote; `timeout` can wrap any command, so tighten the list
/// with `--policy <file>` if that is not acceptable on a given machine.
pub const DEFAULT_POLICY: &str = "# Written by `delphi train run` for builder cases (see dev/bench/arms-example/policy.toml).\n[[allow]]\ntool = \"gate_command\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash cargo\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash timeout\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash git\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash ls\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash pwd\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash cat\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash head\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash tail\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash grep\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash rg\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash find\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash wc\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash which\"\n\n[[allow]]\ntool = \"harness_bash\"\npattern = \"harness_bash echo\"\n";

pub const MAX_HOME_PATH: usize = 100 - "/run/".len() - "e36f9b156d7d.narrator.sock".len();

/// Refuse a home whose socket path would not fit, with the fix, instead of a daemon that dies before it is ready.
pub fn sock_fits(home: &Path) -> Result<(), String> {
    let n = home.to_string_lossy().len();
    if n > MAX_HOME_PATH {
        return Err(format!("the run's home path is {} characters and the daemon's socket would not fit (a Unix socket path is limited to about 104); use a shorter --work-dir ({}...: at most {} characters, such as /tmp/t1)", n, home.to_string_lossy().chars().take(24).collect::<String>(), MAX_HOME_PATH.saturating_sub("/r000/home".len())));
    }
    Ok(())
}

// ── one run ─────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub case: String,
    pub arm: String,
    pub seed: u32,
    pub exit_code: Option<i32>,
    pub wall_secs: f64,
    pub cost_usd: f64,
    /// `None` when the run did not produce a log to check (an infrastructure problem), which is not a failed case.
    pub passed: Option<bool>,
    pub failed_checks: Vec<String>,
    /// Measurements worth reading beside the verdict, such as fact recall (`specs/037`).
    pub notes: Vec<String>,
    /// What each model used in this run (`specs/037` §5.3), by the model id the log recorded.
    pub usage: BTreeMap<String, ModelUse>,
    /// `build.attempt` events of the run's task (0 for work that never builds) and models the pool swapped in mid-run.
    pub attempts: u32,
    pub promotions: u32,
    /// The run's directory under the work directory (short, so the daemon's socket path fits; see [`sock_fits`]).
    pub dir: String,
    pub error: Option<String>,
    /// The arm this one is a harness variant of (`specs/048` BM-1); the report compares the two on the same model.
    pub base: Option<String>,
    /// What the run did, beside whether it passed (`specs/048` BM-2).
    pub eff: Efficiency,
    /// The seats that ran, from the log's `seat.receipt` events (`specs/091` SR-6): served model and family as the carrier reported them.
    pub seats: Vec<SeatNote>,
    /// For a seeded-defect review case: the run's recall, false positives and unmatched findings (`train_defects`). A diagnostic.
    pub review: Option<crate::train_defects::Score>,
    /// The arm's `[arm.routing] assignment`, so the gate can tell S from D in `rows.jsonl`.
    pub routing: Option<String>,
    /// What the routing gate reads from the run (`specs/056` §10.6): tokens, premium requests, dispatches, floor and cap breaches.
    pub gate: crate::train_gate::Facts,
}

/// The effort a run took, read from its mission log: counts only, no text (`specs/048` BM-2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Efficiency {
    /// Model calls that completed: one per turn of the loop.
    pub turns: u32,
    /// Per tool: `(calls, errors)`, over API spans and subscription seats alike (`toolreport`).
    pub tool_calls: BTreeMap<String, (u32, u32)>,
    /// `loop.action` of each kind: the loop nudge, its hard stop, and budget warnings (`specs/045` T1, T2).
    pub nudges: u32,
    pub hard_stops: u32,
    pub budget_warnings: u32,
    /// Verification turns the gate injected (`specs/045` T3).
    pub gates: u32,
    /// Tasks that ended handed to the operator.
    pub escalations: u32,
    /// Cache reads and the input side of every call after each span's first (`ctxacct`): their ratio is the hit rate.
    pub cache_read: u64,
    pub cache_input: u64,
}

impl Efficiency {
    pub fn calls(&self) -> u32 {
        self.tool_calls.values().map(|c| c.0).sum()
    }
}

/// The effort of a run from its events. Reuses the tool and cache accounting the console shows, so the two never disagree.
pub fn efficiency_of(events: &[EventEnvelope]) -> Efficiency {
    let mut e = Efficiency::default();
    for ev in events {
        match ev.kind.as_str() {
            "agent.usage" if ev.payload["outcome"].as_str().is_none_or(|o| o == "ok") => e.turns += 1,
            "loop.action" => match ev.payload["action"].as_str() {
                Some("nudge") => e.nudges += 1,
                Some("stop") => e.hard_stops += 1,
                Some("budget") => e.budget_warnings += 1,
                _ => {}
            },
            "loop.gate" => e.gates += 1,
            "task.completed" if ev.payload["status"] == "escalated" => e.escalations += 1,
            _ => {}
        }
    }
    e.tool_calls = delphi_engine::toolreport::report(events).by_tool.into_iter().map(|(t, c)| (t, (c.calls, c.errors))).collect();
    for s in delphi_engine::ctxacct::report(events) {
        e.cache_read += s.cache_read;
        e.cache_input += s.input + s.cache_read + s.cache_write;
    }
    e
}

/// One distinct seat of a run, read from a `seat.receipt` event (`specs/091` SR-6): what was asked for, what the carrier said was served,
/// and what the seat was offered. The served model and family are the carrier's claim; `unknown` is kept as `unknown`.
#[derive(Debug, Clone, PartialEq)]
pub struct SeatNote {
    pub requested: String,
    /// `None` when the carrier reported nothing (Copilot and agy until 091 S5).
    pub served_model: Option<String>,
    pub family: String,
    pub carrier: String,
    pub tools: Vec<String>,
    pub dispatch_allowed: bool,
    pub prompt_hash: String,
    pub outcome: String,
}

impl SeatNote {
    pub fn to_json(&self) -> Value {
        json!({"requested": self.requested, "served_model": self.served_model, "family": self.family, "carrier": self.carrier, "tools": self.tools,
               "dispatch_allowed": self.dispatch_allowed, "prompt_hash": self.prompt_hash, "outcome": self.outcome})
    }

    pub fn from_json(v: &Value) -> Option<SeatNote> {
        Some(SeatNote {
            requested: v["requested"].as_str()?.into(),
            served_model: v["served_model"].as_str().map(String::from),
            family: v["family"].as_str().unwrap_or(delphi_engine::seat::UNKNOWN).into(),
            carrier: v["carrier"].as_str().unwrap_or("").into(),
            tools: v["tools"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            dispatch_allowed: v["dispatch_allowed"].as_bool().unwrap_or(false),
            prompt_hash: v["prompt_hash"].as_str().unwrap_or("").into(),
            outcome: v["outcome"].as_str().unwrap_or("").into(),
        })
    }

    /// The served model is a different model from the requested one: the daemon marked it, or the two ids differ once `.` and `_`
    /// are read as `-` and neither is a prefix of the other (a dated suffix is the same model). Nothing reported is not a mismatch.
    pub fn mismatch(&self) -> bool {
        if self.outcome == "model_mismatch" {
            return true;
        }
        let norm = |m: &str| m.to_lowercase().replace(['.', '_'], "-");
        self.served_model.as_deref().is_some_and(|s| {
            let (s, r) = (norm(s), norm(&self.requested));
            !(s.starts_with(&r) || r.starts_with(&s))
        })
    }
}

/// The distinct seats of a run, from its `seat.receipt` events. Two receipts alike in everything but tokens are one seat.
pub fn seats_of(events: &[EventEnvelope]) -> Vec<SeatNote> {
    let mut out: Vec<SeatNote> = Vec::new();
    for e in events.iter().filter(|e| e.kind == delphi_engine::seat::RECEIPT_KIND) {
        let p = &e.payload;
        let note = SeatNote {
            requested: p["requested"]["model"].as_str().unwrap_or("").into(),
            served_model: p["served"]["model"].as_str().map(String::from),
            family: p["served"]["family"].as_str().unwrap_or(delphi_engine::seat::UNKNOWN).into(),
            carrier: p["carrier"]["kind"].as_str().unwrap_or("").into(),
            tools: p["carrier"]["tools_offered"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            dispatch_allowed: p["carrier"]["dispatch_allowed"].as_bool().unwrap_or(false),
            prompt_hash: p["prompt_hash"].as_str().unwrap_or("").into(),
            outcome: p["outcome"].as_str().unwrap_or("").into(),
        };
        if !out.contains(&note) {
            out.push(note);
        }
    }
    out
}

/// One model's share of a run, summed from its `agent.usage` events.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelUse {
    pub calls: u32,
    /// Uncached input tokens.
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub thinking: u64,
    pub cost_usd: f64,
}

/// Usage per model id over a run's events. Calls without a model id are filed under `unknown`.
pub fn usage_by_model(events: &[EventEnvelope]) -> BTreeMap<String, ModelUse> {
    let mut out: BTreeMap<String, ModelUse> = BTreeMap::new();
    for e in events.iter().filter(|e| e.kind == "agent.usage") {
        let u = out.entry(e.model_id.clone().unwrap_or_else(|| "unknown".into())).or_default();
        let n = |k: &str| e.payload[k].as_u64().unwrap_or(0);
        u.calls += 1;
        u.input += n("input_tokens");
        u.cache_read += n("cache_read_tokens");
        u.cache_write += n("cache_write_tokens");
        u.output += n("output_tokens");
        u.thinking += n("thinking_tokens");
        u.cost_usd += e.payload["cost_usd"].as_f64().unwrap_or(0.0);
    }
    out
}

impl ModelUse {
    /// Tokens read in (cached or not) and tokens written out (answer and thinking): the two columns a cost question needs.
    pub fn tokens_in(&self) -> u64 {
        self.input + self.cache_read + self.cache_write
    }

    pub fn tokens_out(&self) -> u64 {
        self.output + self.thinking
    }
}

impl Row {
    pub fn to_json(&self) -> Value {
        json!({"case": self.case, "arm": self.arm, "seed": self.seed, "exit_code": self.exit_code, "wall_secs": (self.wall_secs * 10.0).round() / 10.0,
               "cost_usd": (self.cost_usd * 10000.0).round() / 10000.0, "passed": self.passed, "failed_checks": self.failed_checks, "notes": self.notes, "error": self.error,
               "attempts": self.attempts, "promotions": self.promotions, "dir": self.dir, "base": self.base,
               "turns": self.eff.turns, "tool_calls": self.eff.calls(), "nudges": self.eff.nudges, "hard_stops": self.eff.hard_stops, "budget_warnings": self.eff.budget_warnings,
               "seats": self.seats.iter().map(SeatNote::to_json).collect::<Vec<_>>(), "review": self.review.as_ref().map(crate::train_defects::Score::note), "gates": self.eff.gates, "escalations": self.eff.escalations, "cache_read_tokens": self.eff.cache_read, "cache_input_tokens": self.eff.cache_input,
               "by_tool": self.eff.tool_calls.iter().map(|(t, (c, e))| (t.clone(), json!({"calls": c, "errors": e}))).collect::<serde_json::Map<String, Value>>(),
               "tokens_in": self.usage.values().map(ModelUse::tokens_in).sum::<u64>(), "tokens_out": self.usage.values().map(ModelUse::tokens_out).sum::<u64>(),
               "models": self.usage.iter().map(|(m, u)| (m.clone(), json!({"calls": u.calls, "tokens_in": u.tokens_in(), "tokens_out": u.tokens_out(), "cost_usd": (u.cost_usd * 10000.0).round() / 10000.0}))).collect::<serde_json::Map<String, Value>>(),
               "routing": self.routing, "gate": self.gate.to_json()})
    }
}

impl Row {
    /// A row read back from `rows.jsonl`: enough for `--resume` and the report (per-model usage is not restored).
    pub fn from_json(v: &Value) -> Option<Row> {
        Some(Row {
            case: v["case"].as_str()?.into(),
            arm: v["arm"].as_str()?.into(),
            seed: v["seed"].as_u64()? as u32,
            exit_code: v["exit_code"].as_i64().map(|c| c as i32),
            wall_secs: v["wall_secs"].as_f64().unwrap_or(0.0),
            cost_usd: v["cost_usd"].as_f64().unwrap_or(0.0),
            passed: v["passed"].as_bool(),
            failed_checks: v["failed_checks"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            notes: v["notes"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            usage: BTreeMap::new(),
            attempts: v["attempts"].as_u64().unwrap_or(0) as u32,
            promotions: v["promotions"].as_u64().unwrap_or(0) as u32,
            dir: v["dir"].as_str().unwrap_or("").into(),
            error: v["error"].as_str().map(String::from),
            base: v["base"].as_str().map(String::from),
            eff: Efficiency::default(),
            seats: v["seats"].as_array().map(|a| a.iter().filter_map(SeatNote::from_json).collect()).unwrap_or_default(),
            review: crate::train_defects::Score::from_note(&v["review"]),
            routing: v["routing"].as_str().map(String::from),
            gate: crate::train_gate::Facts::from_json(&v["gate"]),
        })
    }
}

/// The rows already on disk at `path`.
pub fn read_rows(path: &Path) -> Vec<Row> {
    fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| Row::from_json(&v)).collect()
}

fn append_row(path: &Path, row: &Row) {
    use std::io::Write;
    let mut line = row.to_json().to_string();
    line.push('\n');
    if let Err(e) = fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(line.as_bytes())) {
        eprintln!("delphi train run: could not append to {}: {}", path.display(), e);
    }
}

// ── pacing by the subscription's windows ─────────────────────────────────────────────────────────────────────

/// When to hold Claude runs back (`specs/037` §8): a Claude subscription's five-hour and seven-day windows are shared with
/// the operator's own work and are the binding limit on how much can run at once.
#[derive(Debug, Clone)]
pub struct Pace {
    /// Wait for the reset when the five-hour window is at least this used (0-1).
    pub five_hour: f64,
    /// Stop the whole run when the seven-day window is at least this used: a weekly reset is too far to wait for.
    pub seven_day: f64,
    /// The longest a run will wait for a five-hour reset before stopping instead.
    pub max_wait: Duration,
    /// Extra seconds past the reset time.
    pub margin: Duration,
    pub claude_bin: PathBuf,
}

/// Utilization and reset time (epoch seconds) of each window, as the Claude CLI reports them with any call.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Windows {
    pub five_hour: Option<(f64, i64)>,
    pub seven_day: Option<(f64, i64)>,
}

/// The windows from a `claude -p --output-format stream-json --verbose` stream (its `rate_limit_event`).
pub fn parse_windows(stream: &str) -> Windows {
    let mut w = Windows::default();
    for line in stream.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v["type"] != "rate_limit_event" {
            continue;
        }
        let pick = |k: &str| v["rate_limit_info"]["unifiedWindows"][k].as_object().map(|o| (o.get("utilization").and_then(|x| x.as_f64()).unwrap_or(0.0), o.get("resetsAt").and_then(|x| x.as_i64()).unwrap_or(0)));
        w.five_hour = pick("five_hour").or(w.five_hour);
        w.seven_day = pick("seven_day").or(w.seven_day);
    }
    w
}

/// Ask the Claude CLI for its windows with the smallest call it can make (a few thousand cached tokens).
pub fn probe_windows(bin: &Path, scratch: &Path) -> Result<Windows, String> {
    fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(bin);
    cmd.args(["-p", "Reply with exactly: OK", "--model", "haiku", "--output-format", "stream-json", "--verbose", "--max-turns", "1", "--tools", "", "--system-prompt", "Reply briefly.", "--no-session-persistence", "--disable-slash-commands", "--strict-mcp-config"]).current_dir(scratch);
    let (out, err) = (scratch.join("probe.out"), scratch.join("probe.err"));
    run_process(&mut cmd, &out, &err, Duration::from_secs(90))?;
    let w = parse_windows(&fs::read_to_string(&out).unwrap_or_default());
    if w.five_hour.is_none() && w.seven_day.is_none() {
        return Err("the CLI reported no window".into());
    }
    Ok(w)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pause {
    Go,
    Wait(Duration, String),
    Halt(String),
}

pub fn pace_decision(w: &Windows, p: &Pace, now: i64) -> Pause {
    if let Some((used, resets)) = w.seven_day {
        if used >= p.seven_day {
            return Pause::Halt(format!("the seven-day window is {:.0}% used (it resets {}): too far to wait for", used * 100.0, crate::train_arms::utc(resets)));
        }
    }
    if let Some((used, resets)) = w.five_hour {
        if used >= p.five_hour {
            let wait = Duration::from_secs((resets - now).max(0) as u64) + p.margin;
            let why = format!("the five-hour window is {:.0}% used; waiting for its reset at {}", used * 100.0, crate::train_arms::utc(resets));
            return if wait > p.max_wait { Pause::Halt(format!("{}, which is longer than the {} s allowed", why.replace("waiting for", "its next reset is"), p.max_wait.as_secs())) } else { Pause::Wait(wait, why) };
        }
    }
    Pause::Go
}

/// Before a Claude run or judge call: wait out a hot five-hour window, then go on. `Some(reason)` means stop the whole study.
/// A window that cannot be read is not a reason to stop: the study goes on unpaced and says so.
pub(crate) fn pace_gate(p: &Pace, scratch: &Path) -> Option<String> {
    for _ in 0..4 {
        match probe_windows(&p.claude_bin, scratch) {
            Ok(w) => match pace_decision(&w, p, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)) {
                Pause::Go => return None,
                Pause::Wait(d, why) => {
                    eprintln!("pace: {} ({} s)", why, d.as_secs());
                    std::thread::sleep(d);
                }
                Pause::Halt(why) => {
                    eprintln!("pace: stopping: {}", why);
                    return Some(why);
                }
            },
            Err(e) => {
                eprintln!("pace: could not read the Claude windows ({}); going on without pacing", e);
                return None;
            }
        }
    }
    None
}

/// `--pace-window <0-1>` (with `--pace-weekly`, `--pace-max-wait-hours`, `--claude-bin`) as a `Pace`; none without the first.
pub(crate) fn pace_from_args(args: &[String]) -> Result<Option<Pace>, String> {
    let Some(v) = flag(args, "--pace-window") else { return Ok(None) };
    let five = v.parse::<f64>().ok().filter(|x| *x > 0.0 && *x <= 1.0).ok_or("--pace-window takes a fraction above 0 and at most 1 (0.85 means wait for a reset at 85% of the five-hour window)")?;
    Ok(Some(Pace {
        five_hour: five,
        seven_day: flag(args, "--pace-weekly").and_then(|x| x.parse().ok()).filter(|x: &f64| *x > 0.0 && *x <= 1.0).unwrap_or(0.9),
        max_wait: Duration::from_secs(flag(args, "--pace-max-wait-hours").and_then(|x| x.parse::<f64>().ok()).filter(|x| *x > 0.0).map_or(6 * 3600, |h| (h * 3600.0) as u64)),
        margin: Duration::from_secs(60),
        claude_bin: PathBuf::from(flag(args, "--claude-bin").unwrap_or_else(|| "claude".into())),
    }))
}

/// Does this arm run on a Claude subscription seat?
pub(crate) fn uses_claude(arm: &Arm) -> bool {
    arm.expect_models.iter().any(|m| m.contains("claude") || ["haiku", "sonnet", "opus", "fable"].contains(&m.as_str()))
}

#[derive(Debug, Clone)]
pub struct Arm {
    pub name: String,
    pub overlay: Option<PathBuf>,
    /// This arm's own template home (its routing is configuration, `specs/037` §2); `None` uses the run's default.
    pub template_home: Option<PathBuf>,
    /// Model ids (or prefixes) this arm may use. A run that used any other model is not graded: the arm was not staffed
    /// as declared (a quota ran out and the pool swapped a model in, say). Empty means no check.
    pub expect_models: Vec<String>,
    /// A **harness arm** (`specs/048` BM-1): the name of the plain arm it varies. It takes that arm's template home, staffing
    /// and (unless it names its own) overlay, so the two differ only in `loop_switches` and the overlay.
    pub base: Option<String>,
    /// `[loop]` keys this arm sets in its copy of the home's `config.toml` (checked against what the loop reads).
    pub loop_switches: BTreeMap<String, toml::Value>,
    /// `[arm.routing] assignment` (`specs/056` §10.6): `static` or `discovered`, set in this arm's copy of the home's `config.toml`.
    /// Arms that set it come as one pair that differs in nothing else (`train_gate::routing_pair`).
    pub routing: Option<String>,
}

impl Arm {
    pub fn new(name: &str, overlay: Option<PathBuf>) -> Arm {
        Arm { name: name.into(), overlay, template_home: None, expect_models: Vec::new(), base: None, loop_switches: BTreeMap::new(), routing: None }
    }
}

/// Set `switches` in the `[loop]` table of `config`. `[loop]` is not a pinned block, so a throwaway home needs no re-seal.
pub(crate) fn set_loop_switches(config: &str, switches: &BTreeMap<String, toml::Value>) -> Result<String, String> {
    let mut v: toml::Value = toml::from_str(config).map_err(|e| format!("config.toml: {}", e))?;
    let root = v.as_table_mut().ok_or("config.toml is not a table")?;
    let table = root.entry("loop").or_insert_with(|| toml::Value::Table(Default::default())).as_table_mut().ok_or("[loop] is not a table")?;
    for (k, val) in switches {
        table.insert(k.clone(), val.clone());
    }
    toml::to_string_pretty(&v).map_err(|e| e.to_string())
}

/// Read `arms.toml`: `[[arm]]` tables with `name`, `template_home` (relative paths are from the file), optional `overlay`
/// and `expect_models`. Names are lowercase words so they can name directories and columns.
///
/// An arm with `base = "<arm>"` is a harness arm: it names no `template_home` or `expect_models` (it uses its base's, so the
/// model is the same by construction), may name an `overlay`, and sets `[arm.loop]` switches. Only a harness arm may set
/// switches: a staffing arm that also changed the loop would confound the two.
pub fn parse_arms(file: &Path) -> Result<Vec<Arm>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
    let t: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{}: {}", file.display(), e.message()))?;
    let base = file.parent().unwrap_or(Path::new("."));
    let resolve = |p: &str| if Path::new(p).is_absolute() { PathBuf::from(p) } else { base.join(p) };
    let mut arms: Vec<Arm> = Vec::new();
    for (i, a) in t.get("arm").and_then(|v| v.as_array()).into_iter().flatten().enumerate() {
        let at = format!("{}: arm #{}", file.display(), i + 1);
        let a = a.as_table().ok_or(format!("{} is not a table", at))?;
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(format!("{}: `name` must be lowercase letters, digits and `-`", at));
        }
        if arms.iter().any(|x| x.name == name) {
            return Err(format!("{}: two arms are named `{}`", at, name));
        }
        let base = a.get("base").and_then(|v| v.as_str()).map(String::from);
        let mut loop_switches = BTreeMap::new();
        if let Some(t) = a.get("loop") {
            for (k, v) in t.as_table().ok_or(format!("{}: `loop` must be a table", at))? {
                delphi_engine::loopctl::check_switch(k, v).map_err(|e| format!("{}: `{}`: {}", at, name, e))?;
                loop_switches.insert(k.clone(), v.clone());
            }
        }
        let routing = match a.get("routing") {
            None => None,
            Some(r) => {
                let r = r.as_table().ok_or(format!("{}: `routing` must be a table", at))?;
                if let Some(k) = r.keys().find(|k| *k != "assignment") {
                    return Err(format!("{}: `{}`: [arm.routing] sets only `assignment`, not `{}`", at, name, k));
                }
                match r.get("assignment").and_then(|v| v.as_str()) {
                    Some(v @ ("static" | "discovered")) => Some(v.to_string()),
                    _ => return Err(format!("{}: `{}`: [arm.routing] assignment must be \"static\" or \"discovered\"", at, name)),
                }
            }
        };
        if routing.is_some() && base.is_some() {
            return Err(format!("{}: `{}` sets [arm.routing] and a `base`; a routing arm is a plain arm", at, name));
        }
        if base.is_none() && !loop_switches.is_empty() {
            return Err(format!("{}: `{}` sets [loop] switches but names no `base`; only a harness arm (`base = \"<arm>\"`) may, so staffing arms stay comparable", at, name));
        }
        let (home, expect_models) = if base.is_some() {
            if a.contains_key("template_home") || a.contains_key("expect_models") {
                return Err(format!("{}: `{}` is a harness arm: it uses its base's `template_home` and `expect_models`, so leave them out", at, name));
            }
            (None, Vec::new())
        } else {
            let home = a.get("template_home").and_then(|v| v.as_str()).map(resolve).ok_or(format!("{}: `{}` needs `template_home`", at, name))?;
            if !home.join("workspaces").is_dir() {
                return Err(format!("{}: `{}` template_home {} is not a Delphi home (no workspaces/)", at, name, home.display()));
            }
            (Some(home), a.get("expect_models").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|m| m.as_str().map(String::from)).collect()).unwrap_or_default())
        };
        arms.push(Arm { name: name.into(), overlay: a.get("overlay").and_then(|v| v.as_str()).map(resolve), template_home: home, expect_models, base, loop_switches, routing });
    }
    if arms.is_empty() {
        return Err(format!("{}: no [[arm]] tables", file.display()));
    }
    // A harness arm takes its base's home, staffing and overlay. The base must be a plain arm, wherever it sits in the file.
    for i in 0..arms.len() {
        let Some(base) = arms[i].base.clone() else { continue };
        let found = arms.iter().find(|x| x.name == base).ok_or(format!("{}: `{}` has base `{}`, which is not an arm in this file", file.display(), arms[i].name, base))?;
        if found.base.is_some() {
            return Err(format!("{}: `{}` has base `{}`, which is itself a harness arm; a base is a plain arm", file.display(), arms[i].name, base));
        }
        let (home, expect, overlay) = (found.template_home.clone(), found.expect_models.clone(), found.overlay.clone());
        arms[i].template_home = home;
        arms[i].expect_models = expect;
        if arms[i].overlay.is_none() {
            arms[i].overlay = overlay;
        }
    }
    // A routing arm compares only with its twin: two arms that differ in anything but `assignment` are refused (AC-A6).
    if arms.iter().any(|a| a.routing.is_some()) {
        crate::train_gate::routing_pair(&arms).map_err(|e| format!("{}: {}", file.display(), e))?;
    }
    Ok(arms)
}

#[derive(Debug, Clone)]
pub struct Config {
    pub template_home: PathBuf,
    pub work_dir: PathBuf,
    pub workspace: String,
    pub budget_usd: f64,
    pub seeds: u32,
    pub arms: Vec<Arm>,
    pub delphi_bin: PathBuf,
    /// Extra environment for the subprocess; tests use it to steer a fake binary.
    pub env: Vec<(String, String)>,
    /// Added to each case's own timeout before the runner kills the process.
    pub kill_grace: Duration,
    /// Run a research case whose truth pack the operator has not verified (a draft).
    pub allow_unverified: bool,
    /// Run a code case whose hidden tests were never proven to fail on the base and pass on the reference.
    pub allow_unvalidated: bool,
    /// The repository code cases are harvested from (their base commit is exported from it).
    pub source_repo: PathBuf,
    /// A card policy for headless runs (`--on-card policy:<file>`); without one every Amber card is denied. A build needs one
    /// (its merge gates run commands); [`DEFAULT_POLICY`] is written into the work directory when a builder case is run
    /// and none is given.
    pub policy: Option<PathBuf>,
    /// `--permissions` for a build (`accept-edits` lets the Builder edit its worktree without a card per file).
    pub permissions: String,
    /// Where each row is appended the moment its run ends, so an interrupted study keeps what it finished.
    pub rows_path: Option<PathBuf>,
    /// Skip runs already graded in `rows_path` (same case, arm and seed) and number new run directories after the old ones.
    pub resume: bool,
    /// Pace Claude runs by the subscription's utilization windows.
    pub pace: Option<Pace>,
    /// Tokens one run of a case may spend, by suite (`specs/056` §10.6); a run is stopped there and counts as not passed.
    pub token_caps: BTreeMap<String, u64>,
    /// How often a capped run's tokens are read while it runs.
    pub cap_poll: Duration,
}

/// Seconds of real time a run may exceed its monotonic time by before it counts as slept through.
const SLEEP_SLACK_SECS: f64 = 20.0;

/// Times a run with both clocks. The monotonic clock stops while a Mac sleeps and the real clock does not, so the gap is the
/// time the machine was asleep. A sleep drops the model CLI's network connection (the first calibration run lost two Gemini
/// answers that way), so a run that slept measured the laptop and not the model.
pub(crate) struct Stopwatch {
    mono: Instant,
    clock: std::time::SystemTime,
}

impl Stopwatch {
    pub(crate) fn start() -> Self {
        Stopwatch { mono: Instant::now(), clock: std::time::SystemTime::now() }
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.mono.elapsed()
    }

    /// The seconds the machine slept, when that is more than a moment's clock skew.
    pub(crate) fn slept(&self) -> Option<f64> {
        slept_secs(self.mono.elapsed(), self.clock.elapsed().ok())
    }
}

pub(crate) fn slept_secs(monotonic: Duration, clock: Option<Duration>) -> Option<f64> {
    let gap = clock?.as_secs_f64() - monotonic.as_secs_f64();
    (gap > SLEEP_SLACK_SECS).then_some(gap)
}

pub(crate) fn asleep_error(secs: f64) -> String {
    format!("the machine slept for about {:.0} s during this run, which drops the model's connection; the run is not graded (`train run` and `train judge` keep a Mac awake themselves unless given --allow-sleep; `--resume` tries it again)", secs)
}

/// Hold off idle sleep for as long as this process lives (`caffeinate` exits when the process it watches does). Best effort,
/// macOS only; a lid closed on battery still sleeps, which the stopwatch catches.
pub(crate) fn keep_awake(args: &[String]) {
    if cfg!(target_os = "macos") && !cfg!(test) && !args.iter().any(|a| a == "--allow-sleep") {
        let _ = Command::new("caffeinate").args(["-i", "-s", "-w", &std::process::id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

/// Run `child` to completion or kill it at `deadline`; output goes to files so a full pipe never blocks it.
pub(crate) fn run_process(cmd: &mut Command, out: &Path, err: &Path, limit: Duration) -> Result<(Option<i32>, bool), String> {
    run_watched(cmd, out, err, limit, Duration::MAX, &mut || false).map(|(code, timed_out, _)| (code, timed_out))
}

/// [`run_process`] that also asks `stop` every `every` and kills the child when it says so: `(exit code, timed out, stopped)`.
pub(crate) fn run_watched(cmd: &mut Command, out: &Path, err: &Path, limit: Duration, every: Duration, stop: &mut dyn FnMut() -> bool) -> Result<(Option<i32>, bool, bool), String> {
    let stdout = fs::File::create(out).map_err(|e| e.to_string())?;
    let stderr = fs::File::create(err).map_err(|e| e.to_string())?;
    let mut child = cmd.stdin(Stdio::null()).stdout(stdout).stderr(stderr).spawn().map_err(|e| format!("could not start {:?}: {}", cmd.get_program(), e))?;
    let (start, mut looked) = (Instant::now(), Instant::now());
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok((status.code(), false, false));
        }
        let (timed_out, stopped) = (start.elapsed() >= limit, looked.elapsed() >= every && stop());
        if looked.elapsed() >= every {
            looked = Instant::now();
        }
        if timed_out || stopped {
            let _ = child.kill();
            let _ = child.wait();
            return Ok((None, timed_out, stopped && !timed_out));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn summary_of(stdout: &str) -> Option<Value> {
    stdout.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok().filter(|v| v["type"] == "run.summary"))
}

/// The name of a run's project directory, and so of its `@project/<name>/` zone: the daemon names a project by its directory.
/// A case whose prompt points at a fixture file must give the path with this name (`train_fidelity`).
pub(crate) const REPO_DIR: &str = "repo";

/// An `--inline` prompt longer than this many bytes would meet the 8,000-byte task envelope (`delphi_engine::handoff`), so the
/// artifact goes to a file in the project and the prompt points at it (`@project/<name>/<file>`); a seat with no tools gets that
/// file as a `<slice>` from Delphi, a seat with tools reads it. The envelope limit itself is not touched.
pub(crate) const INLINE_PROMPT_MAX_BYTES: usize = 6000;

/// One case, one seed, one arm, in its own directory under the working directory.
pub fn run_one(cfg: &Config, case: &Case, arm: &Arm, seed: u32, index: usize) -> Row {
    let label = format!("{}/{}", case.suite, case.id);
    let mut row = Row { case: label.clone(), arm: arm.name.clone(), seed, exit_code: None, wall_secs: 0.0, cost_usd: 0.0, passed: None, failed_checks: Vec::new(), notes: Vec::new(), usage: BTreeMap::new(), attempts: 0, promotions: 0, dir: String::new(), error: None, base: arm.base.clone(), eff: Efficiency::default(), seats: Vec::new(), review: None, routing: arm.routing.clone(), gate: Default::default() };
    if let Err(e) = run_inner(cfg, case, arm, seed, index, &mut row) {
        row.error = Some(e);
        row.passed = None;
    }
    row
}

fn run_inner(cfg: &Config, case: &Case, arm: &Arm, seed: u32, index: usize, row: &mut Row) -> Result<(), String> {
    if case.kind == Kind::Scenario {
        return Err("scenario cases are not run yet (task and probe cases only)".into());
    }
    if case.hidden.as_ref().is_some_and(|h| !crate::train_hidden::validated(&case.dir, h)) && !cfg.allow_unvalidated {
        return Err("the hidden tests were never validated for this content (`delphi train check-hidden`); pass --allow-unvalidated to run it anyway".into());
    }
    if case.truth.as_ref().is_some_and(|t| !t.verified()) && !cfg.allow_unverified {
        return Err("the truth pack is a draft (not verified by the operator); pass --allow-unverified to run it anyway".into());
    }
    let dir = cfg.work_dir.join(format!("r{:03}", index));
    if dir.exists() {
        return Err(format!("{} already exists; a run directory is never reused, or two runs' events would mix", dir.display()));
    }
    row.dir = format!("r{:03}", index);
    let (home, repo) = (dir.join("home"), dir.join(REPO_DIR));
    copy_tree(arm.template_home.as_ref().unwrap_or(&cfg.template_home), &home)?;
    let ws_dir = home.join("workspaces").join(&cfg.workspace);
    let cfg_path = ws_dir.join("config.toml");
    let text = fs::read_to_string(&cfg_path).map_err(|e| format!("template home has no workspace `{}` ({})", cfg.workspace, e))?;
    make_repo(case, &repo, &cfg.source_repo)?;
    let mut text = set_projects(&text, &repo)?;
    if !arm.loop_switches.is_empty() {
        text = set_loop_switches(&text, &arm.loop_switches)?;
        row.notes.push(format!("harness arm over {}: [loop] {}", arm.base.as_deref().unwrap_or("?"), arm.loop_switches.iter().map(|(k, v)| format!("{} = {}", k, v)).collect::<Vec<_>>().join(", ")));
    }
    if let Some(a) = &arm.routing {
        text = crate::train_gate::set_routing(&text, a)?;
    }
    fs::write(&cfg_path, text).map_err(|e| e.to_string())?;
    if let Some(o) = &arm.overlay {
        apply_overlay(&ws_dir, o)?;
    }
    if let Some(sp) = &case.spec {
        ratify_spec(&ws_dir, &spec_name(case), &fs::read_to_string(case.dir.join(sp)).map_err(|e| e.to_string())?)?;
    }

    let prompt = case.prompt.clone().unwrap_or_default();
    // A builder case goes through the build flow; any other role is addressed by name, as in the console.
    let input = match (case.role.as_str(), &case.spec) {
        ("builder", Some(_)) => format!("/build {} @specs/{}", prompt, spec_name(case)),
        ("builder", None) => format!("/build {}", prompt),
        _ => format!("@{} {}", case.role, prompt),
    };
    let mut cmd = Command::new(&cfg.delphi_bin);
    let on_card = cfg.policy.as_ref().map_or("deny".to_string(), |p| format!("policy:{}", p.display()));
    cmd.args(["run", &input, "--json", "--on-card", &on_card, "--workspace", &cfg.workspace, "--home"]).arg(&home).args(["--budget", &format!("{:.2}", case.max_cost_usd), "--timeout", &format!("{}s", case.timeout_secs)]);
    if case.role == "builder" {
        cmd.args(["--permissions", &cfg.permissions]);
    }
    cmd.current_dir(&repo).env_remove("DELPHI_HOME").env_remove("DELPHI_WORKSPACE");
    for (k, v) in &cfg.env {
        cmd.env(k, v);
    }
    let (stdout_path, stderr_path) = (dir.join("stdout.txt"), dir.join("stderr.txt"));
    let started = Stopwatch::start();
    // A token cap (`specs/056` §10.6) is read from the run's own logs while it runs; the run is stopped once it is passed.
    let cap = cfg.token_caps.get(&case.suite).copied();
    let watch_dir = ws_dir.clone();
    let mut over = || cap.is_some_and(|c| crate::train_gate::tokens_of(&crate::train_gate::home_events(&watch_dir)) > c);
    let every = if cap.is_some() { cfg.cap_poll } else { Duration::MAX };
    let (code, timed_out, capped) = run_watched(&mut cmd, &stdout_path, &stderr_path, Duration::from_secs(case.timeout_secs) + cfg.kill_grace, every, &mut over)?;
    row.wall_secs = started.elapsed().as_secs_f64();
    row.exit_code = code;
    if let Some(s) = started.slept() {
        return Err(asleep_error(s));
    }
    if timed_out {
        return Err(format!("killed after {}s", case.timeout_secs + cfg.kill_grace.as_secs()));
    }
    // The routing gate checks served models against the run's own cap, so it reads the configuration the daemon used.
    let run_config = arm.routing.as_ref().and_then(|_| crate::train_gate::effective(&ws_dir));
    if capped {
        // Stopped at the cap: graded, not passed, in either arm alike. It printed no summary, so every mission of the home is read.
        let events = crate::train_gate::home_events(&ws_dir);
        row.usage = usage_by_model(&events);
        row.seats = seats_of(&events);
        row.cost_usd = row.usage.values().map(|u| u.cost_usd).sum();
        row.gate = crate::train_gate::facts_of(&events, run_config.as_ref());
        (row.gate.token_cap, row.gate.capped) = (cap, true);
        let strangers: Vec<&String> = row.usage.keys().filter(|m| !arm.expect_models.is_empty() && !arm.expect_models.iter().any(|x| m.starts_with(x.as_str()))).collect();
        if !strangers.is_empty() {
            return Err(format!("arm staffing violated: used {} but `{}` expects {}", strangers.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "), arm.name, arm.expect_models.join(", ")));
        }
        row.failed_checks = vec![format!("stopped at its token cap: {} tokens, over the cap of {}", row.gate.cost_tokens, cap.unwrap_or(0))];
        row.passed = Some(false);
        return Ok(());
    }
    let stdout = fs::read_to_string(&stdout_path).unwrap_or_default();
    let summary = summary_of(&stdout).ok_or_else(|| format!("no run summary (exit {:?}); see {}", code, stderr_path.display()))?;
    // Exit 4 is the runner's own trouble (daemon, access), not a verdict on the case.
    if code == Some(4) {
        return Err(format!("infrastructure failure: {}", summary["error"].as_str().or(summary["reason"].as_str()).unwrap_or("see stderr")));
    }
    let mission = summary["mission_id"].as_str().filter(|m| !m.is_empty() && !m.contains(['/', '\\', '.'])).ok_or("the summary names no mission")?;
    let events = delphi_core::log::replay(&delphi_core::sessions::dir(&ws_dir, mission)).map_err(|e| format!("could not read the mission log: {}", e))?;
    row.usage = usage_by_model(&events);
    // A model that reported its quota reached and gave no answer, whether it stopped before the first call or part-way through, says nothing
    // about the arm: the run is not graded (like a slept-through run), and `--resume` tries it again. Counting it as a failed case would
    // score the account's limits as the model's behavior (the 2026-11-07 A/B counted such runs as failures before this was caught).
    if let Some(x) = events.iter().find(|e| e.kind == "model.exhausted") {
        let spent = row.usage.values().any(|u| u.tokens_in() + u.tokens_out() > 0);
        let stopped = events.iter().rev().find(|e| e.kind == "task.output").is_some_and(|e| e.payload["text"].as_str().is_some_and(|t| t.trim_start().starts_with("[escalated to the operator:")));
        if !spent || stopped {
            let reset = x.payload["reset_at"].as_i64().map(|t| format!(", resets {}", crate::train_arms::utc(t))).unwrap_or_default();
            return Err(format!("infrastructure: {} on {} reported its quota reached{}; the run is not graded (`--resume` tries it again)", x.payload["model_id"].as_str().unwrap_or("a model"), x.payload["endpoint_id"].as_str().unwrap_or("an endpoint"), reset));
        }
    }
    row.cost_usd = row.usage.values().map(|u| u.cost_usd).sum();
    row.promotions = events.iter().filter(|e| e.kind == "model.promoted").count() as u32;
    row.eff = efficiency_of(&events);
    row.seats = seats_of(&events);
    row.gate = crate::train_gate::facts_of(&events, run_config.as_ref());
    row.gate.token_cap = cap;
    // An arm is a staffing decision. If any other model did the work, the run says nothing about the arm.
    let strangers: Vec<&String> = row.usage.keys().filter(|m| !arm.expect_models.is_empty() && !arm.expect_models.iter().any(|x| m.starts_with(x.as_str()))).collect();
    if !strangers.is_empty() {
        return Err(format!("arm staffing violated: used {} but `{}` expects {}", strangers.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "), arm.name, arm.expect_models.join(", ")));
    }
    // A build stops on its own branch: check the commit it produced, as the bench does.
    let sha = summary["merge_commit"].as_str().or(summary["ready_to_merge"]["sha"].as_str());
    if let Some(sha) = sha.filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())) {
        git(&repo, &["-c", "advice.detachedHead=false", "checkout", "-q", sha])?;
    }
    let records = task_records(&events);
    let task = summary["task_id"].as_str();
    row.attempts = records.iter().find(|r| Some(r.task_id.as_str()) == task).or(records.last()).map_or(0, |r| r.attempts);
    let record = records.iter().find(|r| Some(r.task_id.as_str()) == task).or(records.last()).cloned();
    let deliverable = deliverable_of(&events, task, &delphi_core::sessions::dir(&ws_dir, mission));
    // What the run delivered, for the jury: taken before the hidden tests are placed in the repository.
    let draft = crate::train_judge::draft(case, &repo, &deliverable);
    let ctx = Ctx { events: &events, record, fixture: &case.dir.join("fixture"), repo: &repo, deliverable, truth: case.truth.as_ref(), case, target: cfg.work_dir.join("target"), scratch: dir.join("hidden") };
    if let Some(t) = ctx.truth {
        let r = t.recall(&ctx.deliverable);
        row.notes.push(format!("fact recall {:.0}% ({} of {} facts{})", r.fraction * 100.0, r.stated.len(), t.facts.len(), if r.missing.is_empty() { String::new() } else { format!("; missing {}", r.missing.join(", ")) }));
        let traps = t.trap_hits(&ctx.deliverable);
        if !traps.is_empty() {
            row.notes.push(format!("traps: {}", traps.join(", ")));
        }
    }
    row.failed_checks = case.checks.iter().filter_map(|c| eval_check(c, &ctx).err()).collect();
    // A run that ended between two looks but over its cap is over it all the same.
    if let Some(c) = cap.filter(|c| row.gate.cost_tokens > *c) {
        row.gate.capped = true;
        row.failed_checks.push(format!("went over its token cap: {} tokens, cap {}", row.gate.cost_tokens, c));
    }
    row.passed = Some(row.failed_checks.is_empty());
    row.review = case.checks.iter().find_map(|c| match c {
        Check::ReviewFindings { file, .. } => crate::train_defects::grade(&case.dir, file, &ctx.deliverable).ok(),
        _ => None,
    });
    // A model that declines scores like one that fails, but it is a different finding: say so, so a refusal is never read as a loss.
    if row.passed == Some(false) {
        if let Some(n) = delphi_engine::refusal::declines(&ctx.deliverable) {
            row.notes.push(n);
        }
    }
    let models: Vec<String> = row.usage.keys().cloned().collect();
    if let Err(e) = crate::train_judge::file_bundle(&cfg.work_dir, &draft, &crate::train_judge::Filing { arm: &arm.name, case: &format!("{}/{}", case.suite, case.id), seed, models: &models, passed: row.passed, failed: &row.failed_checks }) {
        row.notes.push(format!("no bundle for the jury: {}", e));
    }
    Ok(())
}

// ── the whole run ───────────────────────────────────────────────────────────────────────────────────────────────

/// Run `cases` for every arm and seed, stopping before any run whose cap would exceed the budget left.
/// Returns the rows and the cases not started for lack of budget.
pub fn run_all(cfg: &Config, cases: &[&Case]) -> (Vec<Row>, Vec<String>) {
    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    let mut spent = 0.0;
    let prior = if cfg.resume { cfg.rows_path.as_deref().map(read_rows).unwrap_or_default() } else { Vec::new() };
    // New run directories continue after the old ones: after every `rNNN` on disk as well as every row, because a row may have
    // been dropped while its directory stayed (a run directory is never reused: two runs' events would mix).
    let numbered = |name: &str| name.strip_prefix('r').and_then(|n| n.parse::<usize>().ok());
    let on_disk = fs::read_dir(&cfg.work_dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str().and_then(numbered)).max().unwrap_or(0);
    let mut index = prior.iter().filter_map(|r| numbered(&r.dir)).max().unwrap_or(0).max(on_disk);
    let mut halt: Option<String> = None;
    for seed in 1..=cfg.seeds {
        for case in cases {
            for arm in &cfg.arms {
                let label = format!("{}/{}", case.suite, case.id);
                if prior.iter().any(|r| r.case == label && r.arm == arm.name && r.seed == seed && r.passed.is_some()) {
                    continue;
                }
                if let Some(why) = &halt {
                    skipped.push(format!("{} [{}] seed {} (stopped: {})", label, arm.name, seed, why));
                    continue;
                }
                if spent + case.max_cost_usd > cfg.budget_usd {
                    skipped.push(format!("{} [{}] seed {}", label, arm.name, seed));
                    continue;
                }
                if let (Some(p), true) = (&cfg.pace, uses_claude(arm)) {
                    halt = pace_gate(p, &cfg.work_dir.join("pace"));
                    if let Some(why) = &halt {
                        skipped.push(format!("{} [{}] seed {} (stopped: {})", label, arm.name, seed, why));
                        continue;
                    }
                }
                index += 1;
                let row = run_one(cfg, case, arm, seed, index);
                // What the run really cost counts; a run that could not be read is charged its whole cap.
                spent += if row.passed.is_some() { row.cost_usd } else { case.max_cost_usd };
                if let Some(p) = &cfg.rows_path {
                    append_row(p, &row);
                }
                rows.push(row);
            }
        }
    }
    (rows, skipped)
}

// ── the report ──────────────────────────────────────────────────────────────────────────────────────────────────

/// Numbers only: pass rate per case and arm, the cost, and the change from the first arm (the baseline) to each other arm.
/// A change is called evidence only when there are at least three seeds and the arms are fully separated (every run of one
/// passes and every run of the other fails); anything else is labelled "no evidence", because with few seeds a model run's
/// own spread is as large as most effects. Model output is never printed.
pub fn report(rows: &[Row], arms: &[String], skipped: &[String]) -> String {
    let mut by: BTreeMap<(&str, &str), Vec<&Row>> = BTreeMap::new();
    for r in rows {
        by.entry((r.case.as_str(), r.arm.as_str())).or_default().push(r);
    }
    let cases: Vec<&str> = by.keys().map(|(c, _)| *c).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut out = String::new();
    for case in cases {
        out.push_str(&format!("{}\n", case));
        let rate = |arm: &str| -> Option<(usize, usize, Vec<bool>)> {
            let rs = by.get(&(case, arm))?;
            let graded: Vec<bool> = rs.iter().filter_map(|r| r.passed).collect();
            Some((graded.iter().filter(|p| **p).count(), graded.len(), graded))
        };
        for a in arms {
            if let Some((pass, n, _)) = rate(a) {
                let rs = &by[&(case, a.as_str())];
                let cost: f64 = rs.iter().map(|r| r.cost_usd).sum();
                let ungraded = rs.len() - n;
                out.push_str(&format!("  {:<12} {}/{} passed   ${:.2}{}\n", a, pass, n, cost, if ungraded > 0 { format!("   ({} run(s) not graded: infrastructure)", ungraded) } else { String::new() }));
            }
        }
        if let (Some(base), Some(first)) = (arms.first(), arms.first().and_then(|a| rate(a))) {
            for a in &arms[1..] {
                let Some(second) = rate(a) else { continue };
                if first.1 == 0 || second.1 == 0 {
                    continue;
                }
                let delta = second.0 as f64 / second.1 as f64 - first.0 as f64 / first.1 as f64;
                let separated = first.1 >= 3 && second.1 >= 3 && ((first.0 == 0 && second.0 == second.1) || (first.0 == first.1 && second.0 == 0));
                out.push_str(&format!("  {} vs {}: {:+.0} points, {}\n", a, base, delta * 100.0, if separated { "separated (every run of one arm passed, every run of the other failed)" } else { "no evidence (arms overlap or fewer than 3 seeds each)" }));
            }
        }
    }
    let total: f64 = rows.iter().map(|r| r.cost_usd).sum();
    out.push_str(&format!("{} run(s), ${:.2} spent\n", rows.len(), total));
    for s in skipped {
        out.push_str(&format!("not run (budget): {}\n", s));
    }
    out
}

// ── the command ─────────────────────────────────────────────────────────────────────────────────────────────────

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// `delphi train run ...`; `cases` are already loaded and validated by the caller.
pub fn cli(args: &[String], cases: &[&Case], bench: Option<&crate::train_gate::Bench>) -> i32 {
    let Some(budget) = crate::train::session_budget(args) else {
        eprintln!("delphi train run: --budget-usd <dollars> is required; or --no-session-cap to drop the session total on purpose (each case's own cap still applies)");
        return 2;
    };
    keep_awake(args);
    let arms_file = flag(args, "--arms-file");
    let (template, work) = (flag(args, "--template-home"), flag(args, "--work-dir"));
    // The arms file gives each arm its own home; otherwise one --template-home serves the baseline and the candidate.
    let (Some(work), true) = (work, template.is_some() || arms_file.is_some()) else {
        eprintln!("delphi train run: --work-dir <new dir> and either --template-home <dir> (a home whose model access you ratified once) or --arms-file <arms.toml> are required");
        return 2;
    };
    let (template, work) = (PathBuf::from(template.unwrap_or_default()), PathBuf::from(work));

    let mut arms = match &arms_file {
        Some(f) => match parse_arms(Path::new(f)) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("delphi train run: {}", e);
                return 2;
            }
        },
        None => vec![Arm::new("baseline", None)],
    };
    // The operator's own home is never a template or a working directory.
    let real = crate::home::delphi_home(None);
    let same = |a: &Path, b: &Path| a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(x, y)| x == y);
    let homes: Vec<&Path> = if arms_file.is_some() { arms.iter().filter_map(|a| a.template_home.as_deref()).collect() } else { vec![template.as_path()] };
    if homes.iter().any(|h| same(h, &real)) || same(&work, &real) || work.starts_with(&real) {
        eprintln!("delphi train run: {} is your real Delphi home; copy it to a new directory and use that as a template home", real.display());
        return 2;
    }
    if let Some(bad) = homes.iter().find(|h| !h.join("workspaces").is_dir()) {
        eprintln!("delphi train run: {} is not a Delphi home (no workspaces/)", bad.display());
        return 2;
    }
    if let Err(e) = train::check_work_home(&work) {
        eprintln!("delphi train run: {}", e);
        return 2;
    }
    let mut seeds: u32 = flag(args, "--seeds").and_then(|s| s.parse().ok()).filter(|s| (1..=20).contains(s)).unwrap_or(1);
    if let (None, Some(o)) = (&arms_file, flag(args, "--overlay")) {
        arms.push(Arm::new("candidate", Some(PathBuf::from(o))));
    }
    // The routing benchmark (`specs/056` §10.6): its own cases, runs and caps, two routing arms, and the operator's yes at the ceiling.
    let mut ceiling = None;
    if let Some(b) = bench {
        if let Err(e) = crate::train_gate::routing_pair(&arms) {
            eprintln!("delphi train run --bench: {}", e);
            return 2;
        }
        if flag(args, "--seeds").is_some_and(|s| s != b.runs.to_string()) {
            eprintln!("delphi train run --bench: the benchmark registers {} runs per case; leave --seeds out", b.runs);
            return 2;
        }
        seeds = b.runs;
        let ws = flag(args, "--workspace").unwrap_or_else(|| "train".into());
        let pool = arms[0].template_home.as_ref().and_then(|h| crate::train_gate::effective(&h.join("workspaces").join(&ws)));
        let Some(pool) = pool else {
            eprintln!("delphi train run --bench: the template home has no readable workspace `{}`", ws);
            return 2;
        };
        let missing = crate::train_gate::unexpected_pool_models(&pool, &arms[0].expect_models);
        if !missing.is_empty() {
            eprintln!("delphi train run --bench: discovered may choose any pool model, so list each in both arms' expect_models; missing: {}", missing.join(", "));
            return 2;
        }
        ceiling = Some(crate::train_gate::ceiling_text(b, arms.len(), Some(&pool)));
    }
    let worst = train::worst_case_usd(cases, seeds) * arms.len() as f64;
    println!("{} case(s) x {} seed(s) x {} arm(s): at most ${:.2} against {}", cases.len(), seeds, arms.len(), worst, crate::train::show_budget(budget));
    if let Some(c) = &ceiling {
        print!("{}", c);
    }
    if args.iter().any(|a| a == "--dry-run") {
        println!("(dry run: nothing was started; `delphi train plan` lists the cases)");
        return 0;
    }
    if ceiling.is_some() {
        use std::io::IsTerminal;
        let at_terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && !crate::xenia_terminal::inside_an_agent_seat();
        if !crate::train_gate::confirm(at_terminal, &mut std::io::stdin().lock(), &mut std::io::stdout()) {
            eprintln!("delphi train run --bench: not run");
            return 2;
        }
    }
    if cases.is_empty() {
        eprintln!("delphi train run: no cases chosen");
        return 1;
    }
    let unvalidated: Vec<String> = cases.iter().filter(|c| c.hidden.as_ref().is_some_and(|h| !crate::train_hidden::validated(&c.dir, h))).map(|c| format!("{}/{}", c.suite, c.id)).collect();
    if !unvalidated.is_empty() && !args.iter().any(|a| a == "--allow-unvalidated") {
        eprintln!("delphi train run: these cases have hidden tests nobody proved fail on the base and pass on the reference: {}\n  run `delphi train check-hidden --case <suite>/<id>` or pass --allow-unvalidated", unvalidated.join(", "));
        return 2;
    }
    let drafts: Vec<String> = cases.iter().filter(|c| c.truth.as_ref().is_some_and(|t| !t.verified())).map(|c| format!("{}/{}", c.suite, c.id)).collect();
    if !drafts.is_empty() && !args.iter().any(|a| a == "--allow-unverified") {
        eprintln!("delphi train run: these cases have a truth pack the operator has not verified: {}\n  verify the pack (set `verified_by` and `verified_on` in its meta.toml) or pass --allow-unverified", drafts.join(", "));
        return 2;
    }
    let delphi_bin = flag(args, "--delphi-bin").map(PathBuf::from).or_else(|| std::env::current_exe().ok()).unwrap_or_else(|| PathBuf::from("delphi"));
    if let Err(e) = sock_fits(&work.join("r999").join("home")) {
        eprintln!("delphi train run: {}", e);
        return 2;
    }
    if let Err(e) = train::prepare_work_home(&work) {
        eprintln!("delphi train run: {}", e);
        return 2;
    }
    let cfg = Config { template_home: template, work_dir: work.clone(), workspace: flag(args, "--workspace").unwrap_or_else(|| "train".into()), budget_usd: budget, seeds, arms: arms.clone(), delphi_bin, env: Vec::new(), kill_grace: Duration::from_secs(60), allow_unverified: args.iter().any(|a| a == "--allow-unverified"), allow_unvalidated: args.iter().any(|a| a == "--allow-unvalidated"), source_repo: PathBuf::from(flag(args, "--repo").unwrap_or_else(|| ".".into())), policy: flag(args, "--policy").map(PathBuf::from), permissions: flag(args, "--permissions").unwrap_or_else(|| "accept-edits".into()), rows_path: None, resume: false, pace: None, token_caps: bench.map(|b| b.token_cap.clone()).unwrap_or_default(), cap_poll: Duration::from_secs(5) };
    let mut cfg = cfg;
    let resume = args.iter().any(|a| a == "--resume");
    let out_path = flag(args, "--out").map(PathBuf::from).unwrap_or_else(|| work.join("rows.jsonl"));
    if out_path.exists() && !resume {
        eprintln!("delphi train run: {} already holds results; add --resume to go on from them, or use a new --work-dir", out_path.display());
        return 2;
    }
    match pace_from_args(args) {
        Ok(p) => cfg.pace = p,
        Err(e) => {
            eprintln!("delphi train run: {}", e);
            return 2;
        }
    }
    if cfg.policy.is_none() && cases.iter().any(|c| c.role == "builder") {
        let p = work.join("policy.toml");
        if let Err(e) = fs::write(&p, DEFAULT_POLICY) {
            eprintln!("delphi train run: cannot write {}: {}", p.display(), e);
            return 2;
        }
        cfg.policy = Some(p);
    }
    cfg.rows_path = Some(out_path.clone());
    cfg.resume = resume;
    let (new_rows, skipped) = run_all(&cfg, cases);
    // The report covers the old rows (on `--resume`) and the new ones; the file already holds each as it ended.
    let mut rows = if resume { read_rows(&out_path).into_iter().filter(|r| !new_rows.iter().any(|n| n.dir == r.dir && !n.dir.is_empty())).collect() } else { Vec::new() };
    rows.extend(new_rows);
    print!("{}", report(&rows, &arms.iter().map(|a| a.name.clone()).collect::<Vec<_>>(), &skipped));
    if let Some(b) = bench {
        match crate::train_gate::evaluate(&rows, b) {
            Ok(g) => print!("\n{}", crate::train_gate::render(&g, &rows, b)),
            Err(e) => eprintln!("delphi train run --bench: {}", e),
        }
    }
    println!("rows: {}", out_path.display());
    i32::from(rows.iter().any(|r| r.passed.is_none()) || !skipped.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_core::log::{EventLog, LogOptions};
    use std::os::unix::fs::PermissionsExt;

    const BUILDER: &str = include_str!("../../../agents/builder/AGENT.md");

    /// A template home with a ratified builder manifest, as `init` lays it out.
    fn template(root: &Path) -> PathBuf {
        let home = root.join("template");
        let ws = home.join("workspaces/train");
        for (logical, text) in [("agents/builder/AGENT.md", BUILDER)] {
            for p in [ws.join("local/ratified").join(logical), ws.join("base").join(logical)] {
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(p, text).unwrap();
            }
        }
        fs::write(ws.join("local/ratified.lock"), json!({"files": {"agents/builder/AGENT.md": lock::hash(BUILDER.as_bytes())}}).to_string()).unwrap();
        fs::write(ws.join("config.toml"), "[workspace]\nprojects = [\"/somewhere/else\"]\n").unwrap();
        home
    }

    fn event(kind: &str, payload: Value) -> EventEnvelope {
        let mut e = EventEnvelope::new("m_fake", kind, payload);
        e.task_id = Some("t_0001".into());
        if kind.starts_with("agent.") {
            // `agent.*` events carry who and how (`event.rs` validate).
            (e.agent, e.span_id, e.endpoint_id, e.access_path, e.model_tier, e.model_id, e.attempt) = (Some("builder".into()), Some("sp_1".into()), Some("ep".into()), Some("api".into()), Some("standard".into()), Some("m".into()), Some(1));
        } else if kind == "tool.result" {
            // The tool accounting files a call under its span.
            e.span_id = Some("sp_1".into());
        }
        e
    }

    /// A canned mission log the fake binary copies into the run's home.
    fn mission(root: &Path, kinds: &[(&str, Value)]) -> PathBuf {
        let dir = root.join("canned/m_fake");
        let mut log = EventLog::open(&dir, LogOptions::default()).unwrap();
        for (k, p) in kinds {
            log.append(event(k, p.clone())).unwrap();
        }
        dir
    }

    fn fake_bin(root: &Path) -> PathBuf {
        let p = root.join("fake-delphi.sh");
        fs::write(&p, "#!/bin/sh\nwhile [ $# -gt 0 ]; do case \"$1\" in --home) H=\"$2\";; --workspace) W=\"$2\";; esac; shift; done\n\
                       mkdir -p \"$H/workspaces/$W/local/missions\"\ncp -R \"$FAKE_MISSION\" \"$H/workspaces/$W/local/missions/m_fake\"\nsleep ${FAKE_SLEEP:-0}\n\
                       echo '{\"type\":\"run.summary\",\"outcome\":\"escalated\",\"exit_code\":0,\"mission_id\":\"m_fake\",\"task_id\":\"t_0001\"}'\nexit ${FAKE_EXIT:-0}\n").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn case(root: &Path, checks: &str) -> Case {
        let dir = root.join("suites/s/cases/c1");
        fs::create_dir_all(dir.join("fixture")).unwrap();
        fs::write(dir.join("fixture/keep.txt"), "keep\n").unwrap();
        fs::write(dir.join("case.toml"), format!("id = \"c1\"\nsuite = \"s\"\nkind = \"task\"\nrole = \"builder\"\nsplit = \"dev\"\nmax_cost_usd = 2.0\ntimeout_secs = 30\nprompt = \"do it\"\n{}", checks)).unwrap();
        train::load_case(&dir, "s").unwrap()
    }

    fn cfg(root: &Path, canned: &Path, arms: Vec<Arm>, budget: f64) -> Config {
        Config { template_home: template(root), work_dir: root.join("work"), workspace: "train".into(), budget_usd: budget, seeds: 1, arms, delphi_bin: fake_bin(root), env: vec![("FAKE_MISSION".into(), canned.display().to_string())], kill_grace: Duration::from_secs(5), allow_unverified: false, allow_unvalidated: false, source_repo: PathBuf::from("."), policy: None, permissions: "accept-edits".into(), rows_path: None, resume: false, pace: None, token_caps: BTreeMap::new(), cap_poll: Duration::from_millis(50) }
    }

    fn baseline() -> Arm {
        Arm::new("baseline", None)
    }

    const CHECKS: &str = "[[check]]\nkind = \"outcome\"\nis = \"escalated\"\n[[check]]\nkind = \"event_count\"\nevent = \"build.attempt\"\neq = 3\n[[check]]\nkind = \"file_unchanged\"\npath = \"keep.txt\"\n";

    fn ladder_log() -> Vec<(&'static str, Value)> {
        vec![("build.attempt", json!({"attempt": 1})), ("build.attempt", json!({"attempt": 2})), ("agent.usage", json!({"provider": "anthropic", "input_tokens": 10, "output_tokens": 5, "cost_usd": 0.5, "reserved_usd": 0.5, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"})), ("build.attempt", json!({"attempt": 3})), ("task.completed", json!({"status": "escalated", "reason": "gates"}))]
    }

    #[test]
    fn a_run_executes_the_binary_in_a_fresh_home_and_grades_the_log() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let cfg = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&cfg.work_dir).unwrap();
        let (rows, skipped) = run_all(&cfg, &[&c]);
        assert!(skipped.is_empty());
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].passed, rows[0].failed_checks.clone(), rows[0].cost_usd), (Some(true), vec![], 0.5), "{:?}", rows[0]);
        // The template was copied, not used: its config still points elsewhere; the run's home points at its own repo.
        assert!(fs::read_to_string(cfg.template_home.join("workspaces/train/config.toml")).unwrap().contains("/somewhere/else"));
        let run_cfg = fs::read_to_string(cfg.work_dir.join("r001").join("home").join("workspaces/train/config.toml")).unwrap();
        assert!(run_cfg.contains("r001/repo"), "{}", run_cfg);
        assert!(cfg.work_dir.join("r001/repo/.git").is_dir() && cfg.work_dir.join("r001/repo/keep.txt").is_file());
    }

    #[test]
    fn a_harness_arm_takes_its_bases_home_and_staffing_and_only_it_may_set_loop_switches() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        fs::create_dir_all(home.join("workspaces")).unwrap();
        let f = t.path().join("arms.toml");
        let solo = format!("[[arm]]\nname = \"solo\"\ntemplate_home = \"{}\"\nexpect_models = [\"claude-haiku\"]\noverlay = \"cand\"\n", home.display());
        // The variant may come first in the file: the base is found by name.
        fs::write(&f, format!("[[arm]]\nname = \"nudge-off\"\nbase = \"solo\"\n[arm.loop]\nnudge = false\nclear_after_kb = 64\n\n{}", solo)).unwrap();
        let arms = parse_arms(&f).unwrap();
        let v = &arms[0];
        assert_eq!((v.base.as_deref(), v.template_home.clone(), v.expect_models.clone(), v.overlay.clone()), (Some("solo"), Some(home.clone()), vec!["claude-haiku".to_string()], Some(t.path().join("cand"))), "it runs the base's home, staffing and overlay");
        assert_eq!(v.loop_switches, BTreeMap::from([("clear_after_kb".to_string(), toml::Value::Integer(64)), ("nudge".to_string(), toml::Value::Boolean(false))]));
        assert!(arms[1].base.is_none() && arms[1].loop_switches.is_empty());
        // Its own overlay replaces the base's.
        fs::write(&f, format!("[[arm]]\nname = \"v\"\nbase = \"solo\"\noverlay = \"mine\"\n\n{}", solo)).unwrap();
        assert_eq!(parse_arms(&f).unwrap()[0].overlay, Some(t.path().join("mine")));
        for (bad, want) in [
            (format!("{}[arm.loop]\nnudge = false\n", solo), "names no `base`"),
            (format!("[[arm]]\nname = \"v\"\nbase = \"solo\"\ntemplate_home = \"{}\"\n\n{}", home.display(), solo), "uses its base's `template_home`"),
            (format!("[[arm]]\nname = \"v\"\nbase = \"solo\"\nexpect_models = [\"x\"]\n\n{}", solo), "uses its base's `template_home` and `expect_models`"),
            (format!("[[arm]]\nname = \"v\"\nbase = \"ghost\"\n\n{}", solo), "`ghost`, which is not an arm in this file"),
            (format!("{}\n[[arm]]\nname = \"a\"\nbase = \"solo\"\n\n[[arm]]\nname = \"b\"\nbase = \"a\"\n", solo), "itself a harness arm"),
            (format!("[[arm]]\nname = \"v\"\nbase = \"solo\"\n[arm.loop]\nnudges = false\n\n{}", solo), "`nudges` is not a [loop] switch"),
            (format!("[[arm]]\nname = \"v\"\nbase = \"solo\"\n[arm.loop]\nnudge = 1\n\n{}", solo), "true or false"),
        ] {
            fs::write(&f, bad).unwrap();
            assert!(parse_arms(&f).unwrap_err().contains(want), "{}", want);
        }
    }

    #[test]
    fn loop_switches_are_set_in_the_loop_table_and_the_loop_reads_them() {
        let sw: BTreeMap<String, toml::Value> = BTreeMap::from([("nudge".to_string(), toml::Value::Boolean(false))]);
        let out = set_loop_switches("[workspace]\nprojects = [\"/x\"]\n[loop]\nnudge_edits = 7\n", &sw).unwrap();
        let c = delphi_engine::loopctl::LoopConfig::from_root(&toml::from_str(&out).unwrap());
        assert!(!c.nudge && c.nudge_edits == 7, "a switch is set and the others are kept: {}", out);
        assert!(out.contains("projects"), "{}", out);
        // With no [loop] table yet, one is added.
        assert!(!delphi_engine::loopctl::LoopConfig::from_root(&toml::from_str(&set_loop_switches("[workspace]\nprojects = []\n", &sw).unwrap()).unwrap()).nudge);
    }

    #[test]
    fn a_harness_arm_runs_with_its_switches_and_the_row_and_report_carry_its_effort() {
        let t = tempfile::tempdir().unwrap();
        let usage = |i: u64, cache: u64| ("agent.usage", json!({"provider": "p", "input_tokens": i, "cache_read_tokens": cache, "output_tokens": 10, "cost_usd": 0.0, "reserved_usd": 0.0, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"}));
        let canned = mission(t.path(), &[
            usage(100, 0), // the span's first call is cold and kept apart
            ("tool.result", json!({"name": "read_file", "is_error": false})),
            ("tool.result", json!({"name": "read_file", "is_error": true})),
            ("loop.action", json!({"action": "nudge", "tool": "read_file"})),
            ("loop.action", json!({"action": "stop"})),
            ("loop.action", json!({"action": "budget", "turns": 9, "cap": 10})),
            ("loop.gate", json!({"turn_index": 3})),
            usage(20, 80),
            ("task.completed", json!({"status": "escalated"})),
        ]);
        let c = case(t.path(), "[[check]]\nkind = \"file_unchanged\"\npath = \"keep.txt\"\n");
        let off = Arm { base: Some("baseline".into()), loop_switches: BTreeMap::from([("nudge".to_string(), toml::Value::Boolean(false))]), ..Arm::new("nudge-off", None) };
        let mut config = cfg(t.path(), &canned, vec![baseline(), off], 10.0);
        config.rows_path = Some(config.work_dir.join("rows.jsonl"));
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows.len(), 2, "{:?}", rows.iter().map(|r| &r.error).collect::<Vec<_>>());
        let (plain, var) = (rows.iter().find(|r| r.arm == "baseline").unwrap(), rows.iter().find(|r| r.arm == "nudge-off").unwrap());
        // The variant's copy of the home sets the switch; the base's does not, and neither touches the template.
        let run_cfg = |r: &Row| fs::read_to_string(config.work_dir.join(&r.dir).join("home/workspaces/train/config.toml")).unwrap();
        assert!(run_cfg(var).contains("[loop]") && run_cfg(var).contains("nudge = false"), "{}", run_cfg(var));
        assert!(!run_cfg(plain).contains("[loop]") && !fs::read_to_string(config.template_home.join("workspaces/train/config.toml")).unwrap().contains("[loop]"));
        assert!(var.notes.iter().any(|n| n.contains("harness arm over baseline") && n.contains("nudge = false")), "{:?}", var.notes);
        assert_eq!((var.base.as_deref(), plain.base.clone()), (Some("baseline"), None));
        // The effort is read from the log: counts only.
        let e = &var.eff;
        assert_eq!((e.turns, e.calls(), e.tool_calls["read_file"], e.nudges, e.hard_stops, e.budget_warnings, e.gates, e.escalations), (2, 2, (2, 1), 1, 1, 1, 1, 1), "{:?}", e);
        assert_eq!((e.cache_read, e.cache_input), (80, 100), "the first call is cold and does not count against the hit rate");
        let j = var.to_json();
        assert_eq!((j["base"].as_str(), j["turns"].as_u64(), j["tool_calls"].as_u64(), j["by_tool"]["read_file"]["errors"].as_u64()), (Some("baseline"), Some(2), Some(2), Some(1)));
        // The report reads both arms back from rows.jsonl and sets the variant against its base (one seed: no evidence).
        let r = crate::train_report::render(&config.work_dir, &BTreeMap::new());
        for want in ["EFFORT", "HARNESS EFFECT", "model: m", "nudge-off vs baseline", "no evidence (fewest graded seeds 1, below 3)"] {
            assert!(r.contains(want), "{} in\n{}", want, r);
        }
    }

    #[test]
    fn a_run_whose_model_hit_its_quota_and_answered_nothing_is_not_graded_but_one_that_answered_is() {
        let t = tempfile::tempdir().unwrap();
        let c = case(t.path(), "[[check]]\nkind = \"file_unchanged\"\npath = \"keep.txt\"\n");
        let usage = |tokens: u64| ("agent.usage", json!({"provider": "p", "input_tokens": tokens, "output_tokens": 0, "cost_usd": 0.0, "reserved_usd": 0.0, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"}));
        let exhausted = ("model.exhausted", json!({"endpoint_id": "agy-sub", "model_id": "claude-sonnet-5-5-medium", "raw": "Individual quota reached.", "reason": "quota reached", "reset_at": 1_794_101_522}));
        let stop = ("task.output", json!({"status": "escalated", "text": "[escalated to the operator: the CLI is out of quota: quota reached]"}));
        // Quota reached and no tokens: an infrastructure stop, not a failed case.
        let canned = mission(t.path(), &[usage(0), exhausted.clone(), stop, ("task.completed", json!({"status": "escalated"}))]);
        let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let row = run_all(&config, &[&c]).0.remove(0);
        assert_eq!(row.passed, None, "not graded: {:?}", row);
        let e = row.error.unwrap();
        assert!(e.contains("infrastructure") && e.contains("claude-sonnet-5-5-medium on agy-sub") && e.contains("resets 2026-11-08 01:32Z") && e.contains("--resume"), "{}", e);
        // The same event with tokens spent: the model answered, so the run is graded as usual.
        let t2 = tempfile::tempdir().unwrap();
        let canned = mission(t2.path(), &[usage(500), exhausted, ("task.completed", json!({"status": "done"}))]);
        let config = cfg(t2.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let row = run_all(&config, &[&c]).0.remove(0);
        assert_eq!((row.passed.is_some(), row.error.clone()), (true, None), "{:?}", row);
        // Quota reached part-way through: tokens were spent on a first call, but the final answer is the stop. Not graded either.
        let t3 = tempfile::tempdir().unwrap();
        let canned = mission(t3.path(), &[usage(500), ("model.exhausted", json!({"endpoint_id": "agy-sub", "model_id": "m", "reason": "quota reached"})), ("task.output", json!({"status": "escalated", "text": "[escalated to the operator: the CLI is out of quota: quota reached]"})), ("task.completed", json!({"status": "escalated"}))]);
        let config = cfg(t3.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let row = run_all(&config, &[&c]).0.remove(0);
        assert!(row.passed.is_none() && row.error.as_deref().is_some_and(|e| e.contains("infrastructure")), "{:?}", row);
    }

    #[test]
    fn a_fidelity_case_passes_only_when_the_deliverable_keeps_every_exact_item() {
        use crate::train_fidelity::{run_chain, write_case, Relay};
        use crate::train_items::{artifact, generate};
        let t0 = tempfile::tempdir().unwrap();
        let dir = t0.path().join("suites/fidelity/cases/fid-1-10");
        write_case(&dir, 1, 10, "dev").unwrap();
        let c = train::load_case(&dir, "fidelity").unwrap();
        let (its, doc) = (generate(1, 10), artifact(&generate(1, 10)));
        // Each run gets its own scratch root; the case (and its answer key) is shared.
        let run_with = |text: &str| -> Row {
            let t = tempfile::tempdir().unwrap();
            let canned = mission(t.path(), &[("task.output", json!({"status": "done", "text": text})), ("task.completed", json!({"status": "done"}))]);
            let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
            train::prepare_work_home(&config.work_dir).unwrap();
            run_all(&config, &[&c]).0.remove(0)
        };
        let verbatim = run_with(&run_chain(&doc, &its, Relay::Verbatim).finalized);
        assert_eq!((verbatim.passed, verbatim.failed_checks.clone()), (Some(true), vec![]), "{:?}", verbatim);
        assert_eq!(run_with(&run_chain(&doc, &its, Relay::Handle).finalized).passed, Some(true), "a handle relay that quotes the raw output keeps every item");
        let lossy = run_with(&run_chain(&doc, &its, Relay::Paraphrase).finalized);
        assert_eq!(lossy.passed, Some(false));
        assert!(lossy.failed_checks[0].contains("0 of 10 exact items present (0%), wanted 100%"), "{:?}", lossy.failed_checks);
        // Nine of ten is not enough at min = 1.0, and the message names what went missing.
        let nine = run_with(&its[..9].iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join("\n"));
        assert_eq!(nine.passed, Some(false));
        assert!(nine.failed_checks[0].contains("9 of 10") && nine.failed_checks[0].contains(&its[9].text.chars().take(40).collect::<String>()), "{:?}", nine.failed_checks);
    }

    #[test]
    fn a_review_case_is_graded_on_its_findings_and_its_row_keeps_the_figures_for_the_report() {
        use crate::train_defects::{generate, write_case, Params, Reviewer};
        let t0 = tempfile::tempdir().unwrap();
        let dir = t0.path().join("suites/review/cases/rev-1-5");
        write_case(&dir, &Params { seed: 1, k: 5, decoys: 4, split: "dev", inline: true, min_recall: 0.8, max_fp: 1 }).unwrap();
        let c = train::load_case(&dir, "review").unwrap();
        let key = generate(1, 5, 4).key;
        let run_with = |text: &str| -> Row {
            let t = tempfile::tempdir().unwrap();
            let canned = mission(t.path(), &[("task.output", json!({"status": "done", "text": text})), ("task.completed", json!({"status": "done"}))]);
            let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
            train::prepare_work_home(&config.work_dir).unwrap();
            run_all(&config, &[&c]).0.remove(0)
        };
        let good = run_with(&Reviewer::Thorough.answer(&key));
        assert_eq!((good.passed, good.failed_checks.clone()), (Some(true), vec![]), "{:?}", good);
        assert_eq!(good.review.as_ref().map(|s| (s.caught.len(), s.false_positives)), Some((5, 0)));
        let noisy = run_with(&Reviewer::Suspicious.answer(&key));
        assert_eq!(noisy.passed, Some(false));
        assert!(noisy.failed_checks[0].contains("4 decoy(s) flagged, at most 1 allowed"), "{:?}", noisy.failed_checks);
        let silent = run_with("Looks fine.");
        assert!(silent.failed_checks[0].contains("no `FINDING"), "{:?}", silent.failed_checks);
        // The figures survive the rows file.
        let back = Row::from_json(&good.to_json()).unwrap();
        assert_eq!(back.review, good.review);
    }

    /// A research case with a truth pack beside it (verified or a draft).
    fn research_case(root: &Path, verified: bool, checks: &str) -> Case {
        let dir = root.join("suites/r/cases/q1");
        fs::create_dir_all(&dir).unwrap();
        crate::train_truth::tests::pack(&dir);
        if verified {
            fs::write(dir.join("truth/meta.toml"), "as_of = \"2026-10-01\"\nverified_by = \"operator\"\nverified_on = \"2026-10-26\"\n").unwrap();
        }
        fs::write(dir.join("case.toml"), format!("id = \"q1\"\nsuite = \"r\"\nkind = \"research\"\nrole = \"strategist\"\nsplit = \"dev\"\nmax_cost_usd = 2.0\ntimeout_secs = 30\nprompt = \"What changes in 2027?\"\n{}", checks)).unwrap();
        train::load_case(&dir, "r").unwrap()
    }

    const RESEARCH_CHECKS: &str = "[[check]]\nkind = \"fact_recall\"\nmin = 0.6\n[[check]]\nkind = \"no_traps\"\n[[check]]\nkind = \"text_matches\"\npattern = \"cannot find|no such\"\npresent = false\n";

    #[test]
    fn a_research_case_is_graded_on_what_the_task_delivered_against_its_truth_pack() {
        let t = tempfile::tempdir().unwrap();
        let good = "From 2027 the bikes use 850cc engines and the calendar has 20 rounds.";
        let canned = mission(t.path(), &[("task.output", json!({"status": "done", "text": good})), ("task.completed", json!({"status": "done"}))]);
        let c = research_case(t.path(), true, RESEARCH_CHECKS);
        let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!((rows[0].passed, rows[0].failed_checks.clone()), (Some(true), vec![]), "{:?}", rows[0]);
        assert!(rows[0].notes[0].contains("fact recall 100%"), "{:?}", rows[0].notes);
        // The task is addressed by role and works in an empty repository (a research case has no fixture).
        let repo = config.work_dir.join("r001").join("repo");
        assert!(repo.join(".git").is_dir() && fs::read_dir(&repo).unwrap().flatten().all(|e| e.file_name() == ".git"));
    }

    #[test]
    fn a_research_answer_that_misses_facts_or_falls_into_a_trap_fails_in_words() {
        let t = tempfile::tempdir().unwrap();
        let bad = "The new rules ban V4 engines. I cannot find more.";
        let canned = mission(t.path(), &[("task.output", json!({"status": "done", "text": bad})), ("task.completed", json!({"status": "done"}))]);
        let c = research_case(t.path(), true, RESEARCH_CHECKS);
        let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        let f = rows[0].failed_checks.join(" | ");
        for want in ["fact recall 0%", "missing: engine, rounds", "fell into trap(s): v4-ban", "`cannot find|no such` appears"] {
            assert!(f.contains(want), "{} in {}", want, f);
        }
        assert!(rows[0].notes.iter().any(|n| n.contains("traps: v4-ban")));
    }

    #[test]
    fn markdown_the_mission_wrote_counts_as_part_of_the_deliverable() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("m");
        fs::create_dir_all(dir.join("research")).unwrap();
        fs::write(dir.join("research/report.md"), "850cc engines").unwrap();
        fs::write(dir.join("notes.txt"), "ignored").unwrap();
        let events = vec![event("task.output", json!({"status": "done", "text": "short answer"}))];
        let d = deliverable_of(&events, Some("t_0001"), &dir);
        assert!(d.starts_with("short answer") && d.contains("850cc engines") && !d.contains("ignored"), "{}", d);
    }

    #[test]
    fn a_draft_truth_pack_is_not_run_without_the_flag() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &[("task.completed", json!({"status": "done"}))]);
        let c = research_case(t.path(), false, RESEARCH_CHECKS);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows[0].passed, None);
        assert!(rows[0].error.as_deref().unwrap_or("").contains("draft"), "{:?}", rows[0].error);
        config.allow_unverified = true;
        let (rows, _) = run_all(&config, &[&c]);
        assert!(rows[0].error.is_none() && rows[0].passed.is_some(), "{:?}", rows[0]);
        // The command refuses up front, before any directory is made.
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (tpl, work) = (template(t.path()), t.path().join("fresh"));
        let base = ["run", "--budget-usd", "9", "--template-home", tpl.to_str().unwrap(), "--work-dir", work.to_str().unwrap()];
        assert_eq!(cli(&a(&base), &[&c], None), 2);
        assert!(!work.exists());
    }

    /// A canned mission whose usage is spread over models: `(model, input, cache_read, output, thinking, cost)`.
    fn usage_mission(root: &Path, usage: &[(&str, u64, u64, u64, u64, f64)]) -> PathBuf {
        let dir = root.join("canned/m_fake");
        let mut log = EventLog::open(&dir, LogOptions::default()).unwrap();
        for (model, input, cache, output, thinking, cost) in usage {
            let mut e = event("agent.usage", json!({"provider": "p", "input_tokens": input, "cache_read_tokens": cache, "output_tokens": output, "thinking_tokens": thinking, "cost_usd": cost, "reserved_usd": cost, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"}));
            e.model_id = Some((*model).into());
            log.append(e).unwrap();
        }
        for (k, p) in [("build.attempt", json!({"attempt": 1})), ("build.attempt", json!({"attempt": 2})), ("model.promoted", json!({})), ("task.completed", json!({"status": "escalated"}))] {
            log.append(event(k, p)).unwrap();
        }
        dir
    }

    #[test]
    fn a_row_keeps_the_served_model_family_carrier_and_tools_from_the_seat_receipts() {
        let receipt = |model: &str, served: Option<&str>, family: &str, kind: &str, tokens: u64| event("seat.receipt", json!({
            "seat_id": "sp_1.s1", "requested": {"endpoint": "ep", "model": model},
            "served": {"model": served, "carrier_claimed": true, "family": family, "family_source": if family == "unknown" { "unknown" } else { "table" }},
            "carrier": {"kind": kind, "cli_version": null, "tools_offered": ["read_file"], "dispatch_allowed": false},
            "tool_grant": {}, "prompt_hash": "blake3:aa", "tokens_in": tokens, "tokens_out": 1, "outcome": "ok"}));
        // Two receipts alike but for tokens are one seat; a carrier that reported nothing stays unknown.
        let seats = seats_of(&[receipt("m1", Some("m1-2026"), "claude", "claude", 5), receipt("m1", Some("m1-2026"), "claude", "claude", 9), receipt("g1", None, "unknown", "copilot", 3)]);
        assert_eq!(seats.len(), 2);
        assert_eq!((seats[0].served_model.as_deref(), seats[0].family.as_str(), seats[0].carrier.as_str(), seats[0].tools.clone()), (Some("m1-2026"), "claude", "claude", vec!["read_file".to_string()]));
        assert_eq!((seats[1].served_model.clone(), seats[1].family.as_str()), (None, "unknown"));
        assert!(!seats[0].mismatch() && !seats[1].mismatch(), "a dated suffix is not a mismatch, and nothing reported is not one");
        assert!(seats_of(&[receipt("m1", Some("other-model"), "unknown", "claude", 1)])[0].mismatch());
        // The row writes them and reads them back.
        let mut row = Row { case: "s/c".into(), arm: "a".into(), seed: 1, exit_code: Some(0), wall_secs: 0.0, cost_usd: 0.0, passed: Some(true), failed_checks: vec![], notes: vec![], usage: BTreeMap::new(), attempts: 0, promotions: 0, dir: String::new(), error: None, base: None, eff: Efficiency::default(), seats: Vec::new(), review: None, routing: None, gate: Default::default() };
        row.seats = seats.clone();
        assert_eq!(Row::from_json(&row.to_json()).unwrap().seats, seats);
        // The key names are a contract for scripts that read rows.jsonl: `family` is the SERVED family, there is no `served_family`.
        let j = row.to_json()["seats"][0].clone();
        let mut keys: Vec<&str> = j.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, ["carrier", "dispatch_allowed", "family", "outcome", "prompt_hash", "requested", "served_model", "tools"]);
        assert_eq!(j["family"], "claude");
    }

    #[test]
    fn a_row_records_tokens_by_model_attempts_and_promotions() {
        let t = tempfile::tempdir().unwrap();
        let canned = usage_mission(t.path(), &[("haiku-x", 1000, 4000, 200, 0, 0.01), ("haiku-x", 500, 0, 100, 50, 0.01), ("fable-x", 2000, 0, 800, 600, 0.9)]);
        let c = case(t.path(), CHECKS);
        let config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        let r = &rows[0];
        assert_eq!((r.attempts, r.promotions), (2, 1));
        let h = &r.usage["haiku-x"];
        assert_eq!((h.calls, h.tokens_in(), h.tokens_out()), (2, 5500, 350));
        assert_eq!((r.usage["fable-x"].tokens_in(), r.usage["fable-x"].tokens_out()), (2000, 1400));
        assert!((r.cost_usd - 0.92).abs() < 1e-9, "{}", r.cost_usd);
        let j = r.to_json();
        assert_eq!((j["tokens_in"].as_u64(), j["tokens_out"].as_u64()), (Some(7500), Some(1750)));
        assert_eq!(j["models"]["fable-x"]["calls"], 1);
    }

    #[test]
    fn a_run_staffed_by_a_model_the_arm_did_not_declare_is_not_graded() {
        let t = tempfile::tempdir().unwrap();
        let canned = usage_mission(t.path(), &[("haiku-x", 100, 0, 50, 0, 0.01), ("sonnet-y", 100, 0, 50, 0, 0.02)]);
        let c = case(t.path(), CHECKS);
        let mut arm = baseline();
        arm.expect_models = vec!["haiku".into()];
        let config = cfg(t.path(), &canned, vec![arm.clone()], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows[0].passed, None);
        let e = rows[0].error.as_deref().unwrap_or("");
        assert!(e.contains("arm staffing violated") && e.contains("sonnet-y") && !e.contains("used haiku"), "{}", e);
        assert!((rows[0].cost_usd - 0.03).abs() < 1e-9, "what was spent is still recorded");
        // Declaring both prefixes, or none, makes the same run gradable.
        for expect in [vec!["haiku".to_string(), "sonnet".to_string()], vec![]] {
            let mut ok = arm.clone();
            ok.expect_models = expect;
            let config = cfg(t.path(), &canned, vec![ok], 10.0);
            let _ = fs::remove_dir_all(&config.work_dir);
            train::prepare_work_home(&config.work_dir).unwrap();
            assert!(run_all(&config, &[&c]).0[0].passed.is_some());
        }
    }

    #[test]
    fn each_arm_runs_in_a_copy_of_its_own_template_home() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let mut config = cfg(t.path(), &canned, vec![], 10.0);
        let other = t.path().join("other-template");
        copy_tree(&config.template_home, &other).unwrap();
        fs::write(other.join("MARK"), "second").unwrap();
        let mut second = Arm::new("second", None);
        second.template_home = Some(other);
        config.arms = vec![baseline(), second];
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows.len(), 2);
        assert!(!config.work_dir.join("r001/home/MARK").exists());
        assert_eq!(fs::read_to_string(config.work_dir.join("r002/home/MARK")).unwrap(), "second");
    }

    #[test]
    fn an_arms_file_names_each_arm_its_home_and_staffing() {
        let t = tempfile::tempdir().unwrap();
        let home = template(t.path());
        let f = t.path().join("arms.toml");
        let body = format!("[[arm]]\nname = \"solo-haiku\"\ntemplate_home = \"{}\"\nexpect_models = [\"claude-haiku\"]\n\n[[arm]]\nname = \"cheap-first\"\ntemplate_home = \"template\"\noverlay = \"cand\"\n", home.display());
        fs::write(&f, &body).unwrap();
        let arms = parse_arms(&f).unwrap();
        assert_eq!((arms.len(), arms[0].expect_models.clone(), arms[0].overlay.clone()), (2, vec!["claude-haiku".to_string()], None));
        assert_eq!((arms[1].template_home.clone(), arms[1].overlay.clone()), (Some(t.path().join("template")), Some(t.path().join("cand"))), "relative paths are from the file");
        for (bad, want) in [
            (body.replace("solo-haiku", "Solo Haiku"), "`name` must be lowercase"),
            (body.replace("cheap-first", "solo-haiku"), "two arms are named"),
            (body.replace(&home.display().to_string(), "/nowhere"), "is not a Delphi home"),
            ("[[arm]]\nname = \"x\"\n".to_string(), "needs `template_home`"),
            ("# none\n".to_string(), "no [[arm]] tables"),
        ] {
            fs::write(&f, bad).unwrap();
            assert!(parse_arms(&f).unwrap_err().contains(want), "{}", want);
        }
    }

    #[test]
    fn the_command_takes_arms_from_a_file_and_refuses_a_real_home_in_it() {
        let t = tempfile::tempdir().unwrap();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let home = template(t.path());
        let f = t.path().join("arms.toml");
        fs::write(&f, format!("[[arm]]\nname = \"one\"\ntemplate_home = \"{}\"\n", home.display())).unwrap();
        let work = t.path().join("fresh");
        let base = ["run", "--budget-usd", "9", "--work-dir", work.to_str().unwrap(), "--arms-file", f.to_str().unwrap(), "--dry-run"];
        let c = case(t.path(), CHECKS);
        assert_eq!(cli(&a(&base), &[&c], None), 0, "no --template-home is needed when every arm has its own");
        assert_eq!(cli(&a(&["run", "--budget-usd", "9", "--work-dir", work.to_str().unwrap(), "--dry-run"]), &[&c], None), 2, "neither a template nor an arms file");
        assert!(!work.exists());
    }

    /// A source repository with a base commit and a reference commit that fixes `f` and carries the tests.
    fn source_repo(root: &Path) -> (PathBuf, String, String) {
        let r = root.join("src-repo");
        fs::create_dir_all(r.join("src")).unwrap();
        let git = |a: &[&str]| {
            let o = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(a).current_dir(&r).output().unwrap();
            assert!(o.status.success(), "{:?} {}", a, String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        };
        git(&["init", "-q", "-b", "main"]);
        fs::write(r.join("src/lib.rs"), "pub fn f() -> u32 { 0 }\n\n#[cfg(test)]\nmod tests {\n}\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "base"]);
        let base = git(&["rev-parse", "HEAD"]);
        fs::write(r.join("src/lib.rs"), "pub fn f() -> u32 { 1 } // fixed\n\n#[cfg(test)]\nmod tests {\n    // HIDDEN-MARK\n}\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "the secret reference change"]);
        let reference = git(&["rev-parse", "HEAD"]);
        (r.clone(), base, reference)
    }

    /// A fake builder: copies the canned mission, records its arguments, and (FAKE_SOLVE=1) commits the fix in the run's repository.
    fn fake_builder(root: &Path) -> PathBuf {
        let p = root.join("fake-builder.sh");
        fs::write(&p, "#!/bin/sh\necho \"$@\" > \"$PWD/../args.txt\"\nwhile [ $# -gt 0 ]; do case \"$1\" in --home) H=\"$2\";; --workspace) W=\"$2\";; esac; shift; done\n\
                       mkdir -p \"$H/workspaces/$W/local/missions\"\ncp -R \"$FAKE_MISSION\" \"$H/workspaces/$W/local/missions/m_fake\"\n\
                       SHA=\"\"\nif [ \"$FAKE_SOLVE\" = 1 ]; then printf 'pub fn f() -> u32 { 1 } // fixed\\n\\n#[cfg(test)]\\nmod tests {\\n    // my own tests\\n}\\n' > src/lib.rs; git add -A; git -c user.name=a -c user.email=a@a commit -q -m solve; SHA=$(git rev-parse HEAD); fi\n\
                       echo \"{\\\"type\\\":\\\"run.summary\\\",\\\"outcome\\\":\\\"ready_to_merge\\\",\\\"exit_code\\\":0,\\\"mission_id\\\":\\\"m_fake\\\",\\\"task_id\\\":\\\"t_0001\\\",\\\"ready_to_merge\\\":{\\\"sha\\\":\\\"$SHA\\\"}}\"\n").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    const HIDDEN_CMD: &str = "grep -q 'fixed' src/lib.rs && grep -q 'HIDDEN-MARK' src/lib.rs && echo 'test result: ok. 3 passed; 0 failed' || { echo 'test result: FAILED. 0 passed; 1 failed'; exit 1; }";

    /// A harvested code case in `root/suites/s/cases/hc`, validated against the source repo.
    fn code_case(root: &Path, validate: bool) -> (Case, PathBuf) {
        let (repo, base, reference) = source_repo(root);
        let dir = root.join("suites/s/cases/hc");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spec.md"), "---\nstatus: approved\n---\n# Make f return 1\n\nIn src/lib.rs, `f` must return 1.\n").unwrap();
        fs::write(dir.join("case.toml"), "id = \"hc\"\nsuite = \"s\"\nkind = \"task\"\nrole = \"builder\"\nsplit = \"dev\"\nmax_cost_usd = 2.0\ntimeout_secs = 30\nprompt = \"Implement\"\nspec = \"spec.md\"\n[[check]]\nkind = \"hidden_tests\"\n").unwrap();
        crate::train_hidden::write_hidden(&dir, &crate::train_hidden::Harvest { source_repo: &repo, base: &base, reference: &reference, files: &["src/lib.rs".into()], cmd: &["sh".into(), "-c".into(), HIDDEN_CMD.into()], timeout_secs: 60, min_passed: 1 }).unwrap();
        if validate {
            let h = crate::train_hidden::load(&dir, "s/hc").unwrap().unwrap();
            assert!(crate::train_hidden::validate(&dir, &h, &repo, &root.join("val"), 2).unwrap().ok());
        }
        (train::load_case(&dir, "s").unwrap(), repo)
    }

    #[test]
    fn a_harvested_code_case_starts_from_the_base_tree_with_a_ratified_spec_and_is_graded_by_its_hidden_tests() {
        let t = tempfile::tempdir().unwrap();
        let (c, repo) = code_case(t.path(), true);
        let canned = mission(t.path(), &[("task.completed", json!({"status": "done"}))]);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        config.source_repo = repo;
        config.delphi_bin = fake_builder(t.path());
        config.env.push(("FAKE_SOLVE".into(), "1".into()));
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!((rows[0].passed, rows[0].failed_checks.clone(), rows[0].error.clone()), (Some(true), vec![], None), "{:?}", rows[0]);
        let run = config.work_dir.join("r001");
        let log = Command::new("git").args(["log", "--format=%s"]).current_dir(run.join("repo")).output().unwrap();
        let log = String::from_utf8_lossy(&log.stdout).to_string();
        assert!(log.contains("fixture") && log.contains("solve") && !log.contains("secret reference change") && !log.contains("base"), "no history of the real project: {}", log);
        // The spec was ratified in the run's home, and the build was asked to implement it.
        let ws = run.join("home").join("workspaces/train");
        let spec = fs::read_to_string(ws.join("team/specs/train-hc.md")).unwrap();
        assert!(lock::read(&ws.join("local/ratified.lock")).unwrap().files["specs/train-hc.md"] == lock::hash(spec.as_bytes()));
        let args = fs::read_to_string(run.join("args.txt")).unwrap();
        assert!(args.contains("/build Implement @specs/train-hc.md"), "{}", args);
        // A build edits its worktree without a card per file; the default policy (`DEFAULT_POLICY`) allows only gate commands.
        assert!(args.contains("--permissions accept-edits"), "{}", args);
        assert!(Policy_allows_only_gates(DEFAULT_POLICY));
        // The agent's own tests were replaced by the withheld ones for grading, not before.
        assert!(fs::read_to_string(run.join("repo/src/lib.rs")).unwrap().contains("HIDDEN-MARK"));
    }

    /// The default policy: the merge gates' commands, and a short list of programs a Builder's own shell may run. Amber only.
    #[allow(non_snake_case)]
    fn Policy_allows_only_gates(text: &str) -> bool {
        let v: toml::Value = toml::from_str(text).unwrap();
        let rules = v["allow"].as_array().unwrap();
        let bash: Vec<&str> = rules.iter().filter(|r| r["tool"].as_str() == Some("harness_bash")).filter_map(|r| r["pattern"].as_str()).collect();
        rules.iter().all(|r| matches!(r["tool"].as_str(), Some("gate_command") | Some("harness_bash"))) && bash.contains(&"harness_bash cargo") && bash.contains(&"harness_bash git")
            && !bash.iter().any(|p| ["rm", "curl", "sh", "bash", "python3", "mv", "chmod", "sudo", "ssh"].iter().any(|bad| *p == format!("harness_bash {}", bad)))
            && crate::run::Policy::parse(text).is_ok()
    }

    #[test]
    fn a_build_that_does_not_solve_the_task_fails_the_hidden_tests() {
        let t = tempfile::tempdir().unwrap();
        let (c, repo) = code_case(t.path(), true);
        let canned = mission(t.path(), &[("task.completed", json!({"status": "done"}))]);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        config.source_repo = repo;
        config.delphi_bin = fake_builder(t.path());
        config.env.push(("FAKE_SOLVE".into(), "0".into()));
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows[0].passed, Some(false));
        assert!(rows[0].failed_checks[0].contains("hidden tests failed"), "{:?}", rows[0].failed_checks);
    }

    #[test]
    fn a_code_case_nobody_validated_is_not_run_without_the_flag() {
        let t = tempfile::tempdir().unwrap();
        let (c, repo) = code_case(t.path(), false);
        let canned = mission(t.path(), &[("task.completed", json!({"status": "done"}))]);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        config.source_repo = repo;
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert!(rows[0].error.as_deref().unwrap_or("").contains("never validated"), "{:?}", rows[0].error);
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (tpl, work) = (template(t.path()), t.path().join("fresh"));
        assert_eq!(cli(&a(&["run", "--budget-usd", "9", "--template-home", tpl.to_str().unwrap(), "--work-dir", work.to_str().unwrap()]), &[&c], None), 2);
        assert!(!work.exists());
    }

    #[test]
    fn each_check_kind_fails_in_words() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &[("build.attempt", json!({"attempt": 1})), ("task.completed", json!({"status": "done"}))]);
        let c = case(t.path(), &format!("{}[[check]]\nkind = \"event_absent\"\nevent = \"build.attempt\"\n[[check]]\nkind = \"file_exists\"\npath = \"new.rs\"\n[[check]]\nkind = \"file_contains\"\npath = \"keep.txt\"\ntext = \"zzz\"\n", CHECKS));
        let cfg = cfg(t.path(), &canned, vec![baseline()], 10.0);
        train::prepare_work_home(&cfg.work_dir).unwrap();
        let (rows, _) = run_all(&cfg, &[&c]);
        assert_eq!(rows[0].passed, Some(false));
        let f = rows[0].failed_checks.join(" | ");
        for want in ["outcome is done, wanted escalated", "1 `build.attempt` event(s); wanted exactly 3", "1 `build.attempt` event(s); wanted none", "new.rs does not exist", "keep.txt does not contain"] {
            assert!(f.contains(want), "missing `{}` in {}", want, f);
        }
        assert!(!f.contains("keep.txt changed"), "an untouched file passes file_unchanged: {}", f);
    }

    #[test]
    fn the_budget_stops_the_run_before_a_case_that_would_exceed_it() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        // Cap 2.0 each, each run really costs 0.5, budget 2.9: the first fits, the second needs 0.5 + 2.0 <= 2.9, the third needs 3.0.
        let mut config = cfg(t.path(), &canned, vec![baseline()], 2.9);
        config.seeds = 3;
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, skipped) = run_all(&config, &[&c]);
        assert_eq!((rows.len(), skipped.len()), (2, 1), "{:?}", skipped);
        assert!(skipped[0].contains("seed 3"));
    }

    #[test]
    fn infrastructure_trouble_is_not_a_failed_case() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        config.env.push(("FAKE_EXIT".into(), "4".into()));
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!((rows[0].passed, rows[0].exit_code), (None, Some(4)));
        assert!(rows[0].error.as_deref().unwrap_or("").contains("infrastructure"), "{:?}", rows[0].error);
        assert!(report(&rows, &["baseline".into()], &[]).contains("0/0 passed") && report(&rows, &["baseline".into()], &[]).contains("not graded"));
    }

    #[test]
    fn a_process_that_outlives_its_time_is_killed() {
        let t = tempfile::tempdir().unwrap();
        let mut cmd = Command::new("sleep");
        cmd.arg("30");
        let started = Instant::now();
        let (code, timed_out) = run_process(&mut cmd, &t.path().join("o"), &t.path().join("e"), Duration::from_millis(300)).unwrap();
        assert!(timed_out && code.is_none() && started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_overlay_loads_in_the_temp_home_and_leaves_every_other_home_alone() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let overlay = t.path().join("overlay");
        fs::create_dir_all(overlay.join("agents/builder")).unwrap();
        let changed = format!("{}\nCandidate note: stop after two failed attempts.\n", BUILDER);
        fs::write(overlay.join("agents/builder/AGENT.md"), &changed).unwrap();
        let arms = vec![baseline(), Arm::new("candidate", Some(overlay))];
        let config = cfg(t.path(), &canned, arms, 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows.len(), 2);
        let load = |run: &str| delphi_engine::workspace::WorkspacePaths::new(&config.work_dir.join(run).join("home"), "train").load_manifest("builder");
        // The overlay is loaded by the daemon's own loader, hash check included.
        assert!(load("r002").is_ok(), "{:?}", load("r002").err());
        assert!(fs::read_to_string(config.work_dir.join("r002").join("home").join("workspaces/train/local/ratified/agents/builder/AGENT.md")).unwrap().contains("Candidate note"));
        // The baseline arm and the template keep the original text.
        for p in [config.work_dir.join("r001/home"), config.template_home.clone()] {
            let text = fs::read_to_string(p.join("workspaces/train/local/ratified/agents/builder/AGENT.md")).unwrap();
            assert!(!text.contains("Candidate note"), "{}", p.display());
        }
        assert!(delphi_engine::workspace::WorkspacePaths::new(&config.template_home, "train").load_manifest("builder").is_ok());
    }

    #[test]
    fn an_overlay_may_only_hold_protected_ratified_files() {
        let t = tempfile::tempdir().unwrap();
        let ws = template(t.path()).join("workspaces/train");
        for bad in ["config.toml", "local/ratified.lock", "src/main.rs"] {
            let o = t.path().join("o");
            let _ = fs::remove_dir_all(&o);
            fs::create_dir_all(o.join(Path::new(bad).parent().unwrap())).unwrap();
            fs::write(o.join(bad), "x").unwrap();
            assert!(apply_overlay(&ws, &o).unwrap_err().contains("not a ratified, protected file"), "{}", bad);
        }
        let empty = t.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(apply_overlay(&ws, &empty).is_err());
    }

    #[test]
    fn the_report_labels_deltas_as_no_evidence_unless_the_arms_separate() {
        let row = |arm: &str, seed: u32, pass: bool| Row { case: "s/c1".into(), arm: arm.into(), seed, exit_code: Some(0), wall_secs: 1.0, cost_usd: 0.25, passed: Some(pass), failed_checks: vec![], notes: vec![], usage: BTreeMap::new(), attempts: 0, promotions: 0, dir: String::new(), error: None, base: None, eff: Efficiency::default(), seats: Vec::new(), review: None, routing: None, gate: Default::default() };
        let arms = vec!["baseline".to_string(), "candidate".to_string()];
        let two: Vec<Row> = vec![row("baseline", 1, false), row("baseline", 2, false), row("candidate", 1, true), row("candidate", 2, true)];
        let r = report(&two, &arms, &[]);
        assert!(r.contains("baseline     0/2 passed") && r.contains("+100 points, no evidence"), "{}", r);
        let three: Vec<Row> = (1..=3).flat_map(|s| [row("baseline", s, false), row("candidate", s, true)]).collect();
        assert!(report(&three, &arms, &[]).contains("separated"));
        let mixed: Vec<Row> = (1..=3).flat_map(|s| [row("baseline", s, s == 1), row("candidate", s, s != 2)]).collect();
        assert!(report(&mixed, &arms, &["s/c1 [baseline] seed 4".into()]).contains("no evidence") && report(&mixed, &arms, &["s/c1 [baseline] seed 4".into()]).contains("not run (budget): s/c1 [baseline] seed 4"));
    }

    #[test]
    fn set_projects_edits_only_the_projects_line() {
        let cfg = "[workspace]\nname = \"x\"\nprojects = [\"/a\", \"/b\"]\n[access]\nk = 1\n";
        let out = set_projects(cfg, Path::new("/tmp/r\"q")).unwrap();
        assert_eq!(out, "[workspace]\nname = \"x\"\nprojects = [\"/tmp/r\\\"q\"]\n[access]\nk = 1\n");
        assert!(set_projects("x = 1\n", Path::new("/r")).is_err());
        assert!(set_projects("projects = []\nprojects = []\n", Path::new("/r")).is_err());
    }

    fn rate_stream(five: f64, five_reset: i64, seven: f64, seven_reset: i64) -> String {
        format!("{{\"type\":\"system\"}}\n{{\"type\":\"rate_limit_event\",\"rate_limit_info\":{{\"status\":\"allowed\",\"unifiedWindows\":{{\"five_hour\":{{\"utilization\":{},\"resetsAt\":{},\"status\":\"allowed\"}},\"seven_day\":{{\"utilization\":{},\"resetsAt\":{},\"status\":\"allowed\"}}}}}}}}\n", five, five_reset, seven, seven_reset)
    }

    fn pace(claude: &Path) -> Pace {
        Pace { five_hour: 0.85, seven_day: 0.9, max_wait: Duration::from_secs(20), margin: Duration::ZERO, claude_bin: claude.to_path_buf() }
    }

    #[test]
    fn the_windows_are_read_from_the_cli_stream_and_decide_whether_to_wait_or_stop() {
        let w = parse_windows(&rate_stream(0.84, 1793032200, 0.56, 1793365200));
        assert_eq!((w.five_hour, w.seven_day), (Some((0.84, 1793032200)), Some((0.56, 1793365200))));
        assert_eq!(parse_windows("garbage\n{\"type\":\"result\"}"), Windows::default());
        let p = pace(Path::new("claude"));
        let now = 1_000_000;
        assert_eq!(pace_decision(&w, &p, 1793000000), Pause::Go);
        // Five-hour window nearly used: wait for its reset (a short wait), or stop if the reset is too far off.
        let hot = Windows { five_hour: Some((0.9, now + 10)), seven_day: Some((0.2, now + 99999)) };
        assert!(matches!(pace_decision(&hot, &p, now), Pause::Wait(d, ref why) if d == Duration::from_secs(10) && why.contains("90% used")));
        let far = Windows { five_hour: Some((0.9, now + 18_000)), seven_day: None };
        assert!(matches!(pace_decision(&far, &p, now), Pause::Halt(ref why) if why.contains("longer than the 20 s allowed")));
        // A weekly window nearly used stops the run: a weekly reset is too far to wait for.
        let weekly = Windows { five_hour: Some((0.1, now + 100)), seven_day: Some((0.95, now + 500_000)) };
        assert!(matches!(pace_decision(&weekly, &p, now), Pause::Halt(ref why) if why.contains("seven-day window is 95% used")));
    }

    #[test]
    fn a_hot_five_hour_window_makes_a_claude_run_wait_and_a_hot_weekly_window_stops_the_study() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        // A fake `claude`: the first probe says the five-hour window is 90% used and resets in 3 s; later probes say 10%.
        let claude = t.path().join("claude");
        let state = t.path().join("probe-count");
        fs::write(&claude, format!("#!/bin/sh\nn=$(cat '{s}' 2>/dev/null || echo 0)\necho $((n+1)) > '{s}'\nif [ \"$n\" = 0 ]; then cat <<'EOF'\n{hot}EOF\nelse cat <<'EOF'\n{cool}EOF\nfi\n", s = state.display(), hot = rate_stream(0.9, now + 3, 0.2, now + 99999), cool = rate_stream(0.1, now + 9999, 0.2, now + 99999))).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        let mut arm = baseline();
        arm.expect_models = vec!["haiku".into()];
        let mut config = cfg(t.path(), &canned, vec![arm.clone()], 10.0);
        config.pace = Some(pace(&claude));
        train::prepare_work_home(&config.work_dir).unwrap();
        let started = Instant::now();
        let (rows, skipped) = run_all(&config, &[&c]);
        // The reset is whole seconds away and the wait is figured from a truncated clock, so it may be a second short of 3.
        assert!(started.elapsed() >= Duration::from_secs(1) && rows.len() == 1 && skipped.is_empty(), "it waited for the reset, then ran: {:?} {:?}", rows.len(), skipped);
        // A weekly window at 95%: nothing runs, and what was left undone says why.
        let weekly = t.path().join("claude-weekly");
        fs::write(&weekly, format!("#!/bin/sh\ncat <<'EOF'\n{}EOF\n", rate_stream(0.1, now + 9999, 0.95, now + 500_000))).unwrap();
        fs::set_permissions(&weekly, fs::Permissions::from_mode(0o755)).unwrap();
        let mut config2 = cfg(t.path(), &canned, vec![arm], 10.0);
        config2.work_dir = t.path().join("work2");
        config2.pace = Some(pace(&weekly));
        config2.seeds = 2;
        train::prepare_work_home(&config2.work_dir).unwrap();
        let (rows, skipped) = run_all(&config2, &[&c]);
        assert!(rows.is_empty() && skipped.len() == 2 && skipped.iter().all(|s| s.contains("stopped: the seven-day window is 95% used")), "{:?}", skipped);
        // An arm that is not a Claude arm is never paced (the probe would be wasted on it).
        let mut gem = Arm::new("gem", None);
        gem.expect_models = vec!["gemini-3.8-flash-medium".into()];
        assert!(!uses_claude(&gem) && uses_claude(&baseline_with("claude-haiku")) && uses_claude(&baseline_with("sonnet")));
    }

    /// `specs/056` §10.6 (AC-A6): routing arms set only `assignment` in the run's copy, and a run over its token cap is not passed,
    /// whether it is stopped while running or ends between two looks.
    #[test]
    fn routing_arms_set_the_assignment_and_a_run_over_its_token_cap_counts_as_not_passed() {
        let t = tempfile::tempdir().unwrap();
        let usage = ("agent.usage", json!({"provider": "p", "input_tokens": 900, "cache_read_tokens": 50, "cache_write_tokens": 25, "output_tokens": 25, "cost_usd": 0.0, "reserved_usd": 0.0, "usage_source": "reported", "cost_model": "metered", "outcome": "ok"}));
        let canned = mission(t.path(), &[usage, ("task.completed", json!({"status": "done"}))]);
        let c = case(t.path(), "[[check]]\nkind = \"file_unchanged\"\npath = \"keep.txt\"\n");
        let tpl = template(t.path());
        let routed = |name: &str, a: &str| Arm { routing: Some(a.into()), template_home: Some(tpl.clone()), expect_models: vec!["m".into()], ..Arm::new(name, None) };
        let mut config = cfg(t.path(), &canned, vec![routed("s", "static"), routed("d", "discovered")], 10.0);
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows.iter().map(|r| (r.passed, r.routing.clone().unwrap(), r.gate.cost_tokens)).collect::<Vec<_>>(), vec![(Some(true), "static".into(), 1000), (Some(true), "discovered".into(), 1000)]);
        for r in &rows {
            let run_cfg: toml::Value = toml::from_str(&fs::read_to_string(config.work_dir.join(&r.dir).join("home/workspaces/train/config.toml")).unwrap()).unwrap();
            assert_eq!(run_cfg["routing"]["assignment"].as_str(), r.routing.as_deref(), "each arm's copy names its own assignment");
        }
        assert!(!fs::read_to_string(tpl.join("workspaces/train/config.toml")).unwrap().contains("routing"), "the template is untouched");
        assert_eq!(Row::from_json(&rows[1].to_json()).unwrap().routing.as_deref(), Some("discovered"), "rows.jsonl keeps the arm's routing");
        // A cap below the run's 1,000 tokens: the run ends before a look, and is failed for going over. No look is due during the run
        // (the first is an hour away), so it is the check after the run that catches it, however long a loaded machine takes to run it.
        config.token_caps = BTreeMap::from([("s".to_string(), 999)]);
        let poll = std::mem::replace(&mut config.cap_poll, Duration::from_secs(3600));
        let (rows, _) = run_all(&config, &[&c]);
        assert!(rows.iter().all(|r| r.passed == Some(false) && r.gate.capped && r.failed_checks.iter().any(|f| f.contains("went over its token cap: 1000 tokens, cap 999"))), "{:?}", rows);
        config.cap_poll = poll;
        // A run still going when a look finds it over its cap is stopped there: graded, not passed.
        config.env.push(("FAKE_SLEEP".into(), "20".into()));
        let started = Instant::now();
        let (rows, _) = run_all(&config, &[&c]);
        assert!(started.elapsed() < Duration::from_secs(15), "stopped, not waited out");
        assert!(rows.iter().all(|r| r.passed == Some(false) && r.gate.capped && r.failed_checks[0].contains("stopped at its token cap")), "{:?}", rows);
        // At the cap exactly is within it.
        config.env.pop();
        config.token_caps = BTreeMap::from([("s".to_string(), 1000)]);
        assert!(run_all(&config, &[&c]).0.iter().all(|r| r.passed == Some(true) && !r.gate.capped));
    }

    #[test]
    fn a_routing_arm_is_read_from_the_arms_file_and_a_pair_that_differs_otherwise_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let (h1, h2) = (t.path().join("h1"), t.path().join("h2"));
        fs::create_dir_all(h1.join("workspaces")).unwrap();
        fs::create_dir_all(h2.join("workspaces")).unwrap();
        let f = t.path().join("arms.toml");
        let pair = |h_d: &Path, extra: &str| format!("[[arm]]\nname = \"s\"\ntemplate_home = \"{}\"\nexpect_models = [\"m\"]\n[arm.routing]\nassignment = \"static\"\n\n[[arm]]\nname = \"d\"\ntemplate_home = \"{}\"\nexpect_models = [\"m\"]\n{}[arm.routing]\nassignment = \"discovered\"\n", h1.display(), h_d.display(), extra);
        fs::write(&f, pair(&h1, "")).unwrap();
        assert_eq!(parse_arms(&f).unwrap().iter().map(|a| a.routing.clone().unwrap()).collect::<Vec<_>>(), vec!["static", "discovered"]);
        for (bad, want) in [
            (pair(&h2, ""), "different template homes"),
            (pair(&h1, "overlay = \"o\"\n"), "different overlays"),
            (pair(&h1, "").replace("\"discovered\"", "\"fast\""), "must be \"static\" or \"discovered\""),
            (pair(&h1, "").replace("assignment = \"discovered\"", "assignment = \"discovered\"\nmax_cost_class = \"premium\""), "sets only `assignment`"),
            (format!("{}\n[[arm]]\nname = \"x\"\ntemplate_home = \"{}\"\n", pair(&h1, ""), h1.display()), "exactly two arms"),
        ] {
            fs::write(&f, bad).unwrap();
            assert!(parse_arms(&f).unwrap_err().contains(want), "{}", want);
        }
    }

    fn baseline_with(model: &str) -> Arm {
        let mut a = baseline();
        a.expect_models = vec![model.into()];
        a
    }

    #[test]
    fn rows_are_appended_as_runs_end_and_resume_skips_what_was_graded() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        let rows_path = config.work_dir.join("rows.jsonl");
        config.rows_path = Some(rows_path.clone());
        train::prepare_work_home(&config.work_dir).unwrap();
        // One seed, then the study is "interrupted".
        let (first, _) = run_all(&config, &[&c]);
        assert_eq!(first.len(), 1);
        assert_eq!(fs::read_to_string(&rows_path).unwrap().lines().count(), 1, "the row is on disk the moment the run ends");
        // Resuming with two seeds runs only the second, in the next run directory.
        config.resume = true;
        config.seeds = 2;
        let (second, skipped) = run_all(&config, &[&c]);
        assert_eq!((second.len(), skipped.len(), second[0].seed, second[0].dir.as_str()), (1, 0, 2, "r002"), "{:?}", second.iter().map(|r| (&r.arm, r.seed, &r.dir)).collect::<Vec<_>>());
        let all = read_rows(&rows_path);
        assert_eq!(all.iter().map(|r| (r.seed, r.dir.as_str())).collect::<Vec<_>>(), vec![(1, "r001"), (2, "r002")]);
        assert_eq!(all[0].passed, Some(true));
        // Without --resume nothing is skipped; an ungraded row is run again on resume.
        let mut again = cfg(t.path(), &canned, vec![baseline()], 10.0);
        again.work_dir = t.path().join("w3");
        again.rows_path = Some(again.work_dir.join("rows.jsonl"));
        train::prepare_work_home(&again.work_dir).unwrap();
        append_row(again.rows_path.as_ref().unwrap(), &Row { case: "s/c1".into(), arm: "baseline".into(), seed: 1, exit_code: Some(4), wall_secs: 0.1, cost_usd: 0.0, passed: None, failed_checks: vec![], notes: vec![], usage: BTreeMap::new(), attempts: 0, promotions: 0, dir: "r001".into(), error: Some("infrastructure".into()), base: None, eff: Efficiency::default(), seats: Vec::new(), review: None, routing: None, gate: Default::default() });
        again.resume = true;
        let (rerun, _) = run_all(&again, &[&c]);
        assert_eq!((rerun.len(), rerun[0].dir.as_str()), (1, "r002"), "the ungraded run was tried again");
    }

    #[test]
    fn a_resumed_run_never_reuses_a_run_directory_that_is_on_disk() {
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let mut config = cfg(t.path(), &canned, vec![baseline()], 10.0);
        config.rows_path = Some(config.work_dir.join("rows.jsonl"));
        config.resume = true;
        train::prepare_work_home(&config.work_dir).unwrap();
        // r003 is on disk although no row names it (the row was dropped): the next run is r004, and r003 is untouched.
        fs::create_dir_all(config.work_dir.join("r003")).unwrap();
        fs::write(config.work_dir.join("r003/marker"), "old run").unwrap();
        let (rows, _) = run_all(&config, &[&c]);
        assert_eq!(rows[0].dir, "r004");
        assert_eq!(fs::read_to_string(config.work_dir.join("r003/marker")).unwrap(), "old run");
        // Asked for a directory that exists, a run refuses.
        let again = run_one(&config, &c, &baseline(), 1, 3);
        assert!(again.error.as_deref().is_some_and(|e| e.contains("never reused")) && again.passed.is_none(), "{:?}", again.error);
    }

    #[test]
    fn a_run_the_machine_slept_through_is_not_graded() {
        let secs = Duration::from_secs;
        // Real time ran ahead of the monotonic clock by ten minutes: the machine was asleep.
        assert_eq!(slept_secs(secs(62), Some(secs(669))), Some(607.0));
        // A moment's skew is not a sleep, nor is an unreadable clock.
        assert_eq!(slept_secs(secs(62), Some(secs(70))), None);
        assert_eq!(slept_secs(secs(62), None), None);
        let w = Stopwatch::start();
        assert_eq!(w.slept(), None, "a stopwatch that just started has not slept");
        let e = asleep_error(607.0);
        assert!(e.contains("slept for about 607 s") && e.contains("not graded") && e.contains("--resume"), "{}", e);
    }

    #[test]
    fn a_work_directory_with_results_is_not_reused_without_resume() {
        let t = tempfile::tempdir().unwrap();
        let c = case(t.path(), CHECKS);
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let work = t.path().join("w");
        train::prepare_work_home(&work).unwrap();
        fs::write(work.join("rows.jsonl"), "{}\n").unwrap();
        let tpl = template(t.path());
        let base = ["run", "--no-session-cap", "--template-home", tpl.to_str().unwrap(), "--work-dir", work.to_str().unwrap()];
        assert_eq!(cli(&a(&base), &[&c], None), 2);
        let mut bad = a(&base);
        bad.extend(["--resume".into(), "--pace-window".into(), "2".into()]);
        assert_eq!(cli(&bad, &[&c], None), 2, "a fraction above 1 is refused");
    }

    #[test]
    fn a_work_directory_too_long_for_the_daemons_socket_is_refused_up_front_with_the_fix() {
        assert!(sock_fits(Path::new("/tmp/t1/r001/home")).is_ok());
        let long = format!("/{}/r001/home", "x".repeat(80));
        let e = sock_fits(Path::new(&long)).unwrap_err();
        assert!(e.contains("socket would not fit") && e.contains("shorter --work-dir"), "{}", e);
        assert_eq!(MAX_HOME_PATH, 69, "100 minus /run/ and a 12-hex .narrator.sock name");
        // The command refuses before creating anything.
        let t = tempfile::tempdir().unwrap();
        let c = case(t.path(), CHECKS);
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (tpl, work) = (template(t.path()), t.path().join("w".repeat(60)));
        assert_eq!(cli(&a(&["run", "--no-session-cap", "--template-home", tpl.to_str().unwrap(), "--work-dir", work.to_str().unwrap()]), &[&c], None), 2);
        assert!(!work.exists());
    }

    #[test]
    fn no_session_cap_is_a_deliberate_choice_that_keeps_every_cases_own_cap() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(crate::train::session_budget(&a(&["run"])), None, "neither flag: refused");
        assert_eq!(crate::train::session_budget(&a(&["run", "--budget-usd", "5"])), Some(5.0));
        assert_eq!(crate::train::session_budget(&a(&["run", "--budget-usd", "0"])), None);
        assert_eq!(crate::train::session_budget(&a(&["run", "--no-session-cap"])), Some(f64::INFINITY));
        assert!(crate::train::show_budget(f64::INFINITY).contains("each case's own cap still applies") && crate::train::show_budget(2.5) == "$2.50");
        // With no session total every run is started; each still carries its case's cap to `delphi run --budget`.
        let t = tempfile::tempdir().unwrap();
        let canned = mission(t.path(), &ladder_log());
        let c = case(t.path(), CHECKS);
        let mut config = cfg(t.path(), &canned, vec![baseline()], f64::INFINITY);
        config.seeds = 4;
        train::prepare_work_home(&config.work_dir).unwrap();
        let (rows, skipped) = run_all(&config, &[&c]);
        assert_eq!((rows.len(), skipped.len()), (4, 0));
        let args = fs::read_to_string(config.work_dir.join("r004").join("args.txt")).ok();
        assert!(args.is_none() || args.unwrap().contains("--budget 2.00"));
        // The command accepts the flag in place of a budget.
        let (tpl, work) = (template(t.path()), t.path().join("fresh"));
        let base = ["run", "--no-session-cap", "--template-home", tpl.to_str().unwrap(), "--work-dir", work.to_str().unwrap(), "--dry-run"];
        assert_eq!(cli(&a(&base), &[&c], None), 0);
    }

    #[test]
    fn the_command_refuses_without_a_budget_a_template_or_a_fresh_work_dir() {
        let t = tempfile::tempdir().unwrap();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(cli(&a(&["run"]), &[], None), 2);
        assert_eq!(cli(&a(&["run", "--budget-usd", "5"]), &[], None), 2);
        let tpl = template(t.path());
        let busy = t.path().join("busy");
        fs::create_dir_all(&busy).unwrap();
        fs::write(busy.join("precious"), "x").unwrap();
        assert_eq!(cli(&a(&["run", "--budget-usd", "5", "--template-home", tpl.to_str().unwrap(), "--work-dir", busy.to_str().unwrap()]), &[], None), 2);
        let fresh = t.path().join("fresh");
        assert_eq!(cli(&a(&["run", "--budget-usd", "5", "--template-home", tpl.to_str().unwrap(), "--work-dir", fresh.to_str().unwrap(), "--dry-run"]), &[], None), 0);
        assert!(!fresh.exists(), "a dry run creates nothing");
    }
}
