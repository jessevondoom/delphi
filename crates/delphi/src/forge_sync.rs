//! `delphi forge sync [<PR>] [--continue | --abort] [--push] [--json]` (spec 135 §15.3, 135-A1 P2): bring the author's own
//! branch up to date with `main`, in the author's own worktree, doing every part of it that is a rule.
//!
//! A merge of `origin/main` (never a rebase, never a force); each conflicted path settled by the first rule that matches (the
//! groups file by `merge::refresh::union_base_first`, `compiled/`, `docs/reference/` and the ecosystem files by `main`'s side
//! and then regenerated, this branch's own tracker file by its side, another slice's tracker file by `main`'s side); everything
//! else, a gate path above all, is a code conflict left in place for the author. The generated files are regenerated every time
//! and the branch's change outside them is checked unchanged (`merge::refresh::widened`). One merge commit; a push only with
//! `--push`, and a plain one. Every git and `gh` call goes through the finisher's one spawn site ([`Runner`],
//! `finisher_gates::SystemRunner`, class `operator-cli`) with hooks off and no prompt (OD-8); `spawn_sites.toml` is unchanged.
//! It shares `merge refresh`'s public rules rather than copying them, and adds its own (`docs/reference/`, the tracker files).

use crate::finisher_gates::{GateCmd, Runner};
use crate::forge_preflight::{arg_safe, Next};
use crate::merge::gates::{self, GATES_FILE};
use crate::merge::refresh::{self, Rule, MAX_CONFLICTS};
use crate::slice_claims::Out;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The file in the worktree's git directory that says a merge in progress is sync's own.
pub const MARKER: &str = "delphi-forge-sync";
const MAIN: &str = "main";
const BASE: &str = "origin/main";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Start,
    Continue,
    Abort,
}

pub struct Req<'a> {
    pub repo: &'a Path,
    pub home: &'a Path,
    pub pr: Option<&'a str>,
    pub mode: Mode,
    pub push: bool,
    pub now: i64,
}

/// How a conflicted path was settled (§15.3 step 3).
pub const UNION: &str = "both sides' lines, main's first";
pub const MAIN_REGEN: &str = "main's side, then regenerated";
pub const OWN_TRACKER: &str = "the branch's side (this branch's slice)";
pub const OTHER_TRACKER: &str = "main's side (another branch's slice: this branch changed it)";

/// Files this command regenerates besides `compiled/`: the finisher's reference (all under `docs/reference/`) and the ecosystem
/// files.
pub fn generated(path: &str) -> bool {
    path.starts_with("docs/reference/") || path.starts_with("ecosystem/") || path == ".claude-plugin/marketplace.json"
}

fn tracker_file(path: &str) -> bool {
    path.strip_prefix(crate::tracker::DIR).is_some_and(|r| r.starts_with('/') && r.ends_with(".md"))
}

/// The rule for one conflicted path, or `None` for a code conflict. A gate path is never settled.
pub fn rule_for(path: &str, own: &[String], gate_patterns: &[String]) -> Option<&'static str> {
    if !gates::hits(gate_patterns, &[path.to_string()]).is_empty() {
        return None;
    }
    match refresh::rule_for(path) {
        Some(Rule::UnionBaseFirst) => return Some(UNION),
        Some(Rule::TakeBase) => return Some(MAIN_REGEN),
        None => {}
    }
    if generated(path) {
        Some(MAIN_REGEN)
    } else if tracker_file(path) {
        Some(if own.iter().any(|o| o == path) { OWN_TRACKER } else { OTHER_TRACKER })
    } else {
        None
    }
}

/// Drop from a `git diff` the sections of the paths `drop` names, so `widened` compares the rest.
pub fn strip(diff: &str, drop: &dyn Fn(&str) -> bool) -> String {
    let mut out = String::new();
    let mut keep = true;
    for line in diff.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.trim_end().rsplit_once(" b/").map(|(_, b)| b.to_string()).unwrap_or_default();
            keep = !drop(&path);
        }
        if keep {
            out.push_str(line);
        }
    }
    out
}

/// The sources the reference is generated from, as this binary was built from them. A tree whose copies differ would get the
/// reference of another program; sync then stops before committing and says to run the tree's own build.
const REFERENCE_SOURCES: [(&str, &str); 3] = [("crates/delphi/src/main.rs", include_str!("main.rs")), ("crates/delphi/src/docs_cmd.rs", include_str!("docs_cmd.rs")), ("crates/delphi/Cargo.toml", include_str!("../Cargo.toml"))];

/// `Ok` when this binary generates the tree's reference (or the tree has none of those sources); else the files that differ.
pub fn built_from(tree: &Path) -> Result<(), Vec<&'static str>> {
    let read: Vec<(&str, Option<String>, &str)> = REFERENCE_SOURCES.iter().map(|(p, mine)| (*p, std::fs::read_to_string(tree.join(p)).ok(), *mine)).collect();
    if read.iter().all(|(_, t, _)| t.is_none()) {
        return Ok(());
    }
    let differ: Vec<&str> = read.iter().filter(|(_, t, m)| t.as_deref() != Some(*m)).map(|(p, _, _)| *p).collect();
    if differ.is_empty() {
        Ok(())
    } else {
        Err(differ)
    }
}

/// The command that rebuilds delphi from the merged tree and finishes the sync.
pub const REBUILD_CONTINUE: &str = "cargo run -q -p delphi -- forge sync --continue";

/// What a run did, for the text and the JSON (§15.3 step 7).
#[derive(Debug, Default)]
pub struct Res {
    pub branch: String,
    pub merged: String,
    pub settled: Vec<(String, &'static str)>,
    pub regenerated: Vec<String>,
    /// `(path, the branch's last commit on it, main's last commit on it)`.
    pub conflicts: Vec<(String, String, String)>,
    pub committed: bool,
    pub pushed: bool,
    pub notes: Vec<String>,
    pub error: Option<String>,
    pub next: Option<Next>,
    pub code: i32,
}

impl Res {
    fn json(&self) -> Value {
        json!({
            "branch": self.branch,
            "merged": self.merged,
            "settled": self.settled.iter().map(|(p, r)| json!({"path": p, "rule": r})).collect::<Vec<_>>(),
            "regenerated": self.regenerated,
            "conflicts": self.conflicts.iter().map(|(p, o, t)| json!({"path": p, "branch": o, "main": t})).collect::<Vec<_>>(),
            "committed": self.committed,
            "pushed": self.pushed,
            "notes": self.notes,
            "error": self.error,
            "next": self.next.as_ref().map(Next::json),
        })
    }
    fn text(&self) -> String {
        let mut s = String::new();
        if !self.merged.is_empty() {
            s.push_str(&format!("sync {}: {} at {}\n", self.branch, BASE, &self.merged[..self.merged.len().min(12)]));
        }
        for (p, r) in &self.settled {
            s.push_str(&format!("settled     {p} ({r})\n"));
        }
        for p in &self.regenerated {
            s.push_str(&format!("regenerated {p}\n"));
        }
        for (p, o, t) in &self.conflicts {
            s.push_str(&format!("conflict    {p} (branch: {o}; main: {t})\n"));
        }
        for n in &self.notes {
            s.push_str(&format!("note: {n}\n"));
        }
        if self.committed {
            s.push_str(&format!("committed one merge commit{}\n", if self.pushed { ", pushed" } else { "; nothing pushed" }));
        }
        if let Some(n) = &self.next {
            s.push_str(&format!("next: {}\n", n.line()));
        }
        s
    }
    fn stop(mut self, code: i32, why: impl Into<String>, next: Next) -> Res {
        self.code = code;
        self.error = Some(why.into());
        self.next = Some(next);
        self
    }
}

struct G<'a> {
    dir: PathBuf,
    runner: &'a mut dyn Runner,
}

impl G<'_> {
    fn call(&mut self, program: &str, args: &[&str]) -> Result<String, String> {
        let mut a: Vec<String> = Vec::new();
        if program == "git" {
            a.extend(["-c", "core.hooksPath=/dev/null"].map(String::from));
        }
        a.extend(args.iter().map(|s| s.to_string()));
        let r = self.runner.run(&self.dir, &GateCmd { program: program.into(), args: a, env: vec![("GIT_TERMINAL_PROMPT", "0"), ("GH_PROMPT_DISABLED", "1")] });
        if r.started && r.ok {
            Ok(r.output)
        } else {
            Err(r.output.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("failed").chars().filter(|c| !c.is_control()).take(300).collect())
        }
    }
    fn git(&mut self, args: &[&str]) -> Result<String, String> {
        self.call("git", args)
    }
    fn lines(&mut self, args: &[&str]) -> Result<Vec<String>, String> {
        Ok(self.git(args)?.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
    }
    fn unmerged(&mut self) -> Result<Vec<String>, String> {
        self.lines(&["-c", "core.quotePath=false", "diff", "--name-only", "--diff-filter=U"])
    }
    fn merging(&mut self) -> bool {
        self.git(&["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok()
    }
    fn marker(&mut self) -> Result<PathBuf, String> {
        let p = PathBuf::from(self.git(&["rev-parse", "--git-path", MARKER])?.trim());
        Ok(if p.is_absolute() { p } else { self.dir.join(p) })
    }
    fn diff(&mut self, tail: &[&str]) -> Result<String, String> {
        let mut a = vec!["-c", "core.quotePath=false", "diff", "-U0", "--no-color", "--no-ext-diff", "--no-renames"];
        a.extend_from_slice(tail);
        self.git(&a)
    }
}

/// The record sync keeps of its own merge, in the git directory.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Marker {
    branch: String,
    merged: String,
    pr: Option<String>,
    before: String,
    settled: Vec<(String, String)>,
    conflicts: Vec<String>,
}

fn settle_name(r: &str) -> &'static str {
    [UNION, MAIN_REGEN, OWN_TRACKER, OTHER_TRACKER].into_iter().find(|x| *x == r).unwrap_or(MAIN_REGEN)
}

/// This branch's own tracker files: those of its live claims; with none, the slice files its own commits add or change since
/// the merge base (§15.3 step 3).
fn own_trackers(g: &mut G, top: &Path, home: &Path, now: i64, base: &str) -> Vec<String> {
    let claims = crate::slice_claims::claims_of_branch(top, home, now);
    if !claims.is_empty() {
        return claims.iter().filter_map(|c| crate::tracker::spec_number(&c.spec).map(|n| format!("{}/{}/{}.md", crate::tracker::DIR, n, c.slice))).collect();
    }
    let Ok(mb) = g.git(&["merge-base", "HEAD", base]) else { return Vec::new() };
    g.lines(&["-c", "core.quotePath=false", "diff", "--name-only", mb.trim(), "HEAD", "--", crate::tracker::DIR]).unwrap_or_default()
}

/// Regenerate the reference, the ecosystem files and the compiled specs in `top`. Returns what changed; a problem is an `Err`
/// line each (a generator that failed, or a binary built from other sources than the tree's).
fn regenerate(top: &Path) -> (Vec<String>, Vec<String>) {
    let (mut changed, mut problems) = (Vec::new(), Vec::new());
    match built_from(top) {
        Ok(()) => {
            let files: Vec<crate::finisher::Generated> = crate::finisher::reference(top).into_iter().filter(|g| top.join(g.path).exists()).collect();
            let s = crate::finisher::sync(top, files, false);
            changed.extend(s.changed);
            problems.extend(s.errors);
            if top.join(".claude-plugin/marketplace.json").exists() {
                let version = env!("CARGO_PKG_VERSION");
                if !delphi_engine::mcp_hosts::ecosystem_drift(top, version).is_empty() {
                    match delphi_engine::mcp_hosts::write_ecosystem(top, version) {
                        Ok(_) => changed.push("ecosystem/ and .claude-plugin/marketplace.json".into()),
                        Err(e) => problems.push(format!("ecosystem: {e}")),
                    }
                }
            }
        }
        Err(differ) => problems.push(format!("this delphi was built from other sources than the merged tree ({} differ), so it would write another program's reference; run `{REBUILD_CONTINUE}` to rebuild from the merged tree", differ.join(", "))),
    }
    if top.join(crate::spec_compile::GROUPS_FILE).exists() {
        match refresh::same_compiler(top, "the merged tree") {
            Err(e) => problems.push(format!("{e}; run `{REBUILD_CONTINUE}`")),
            Ok(()) => match crate::spec_compile::compile_in(top, true) {
                Ok(_) => {}
                Err((1, _)) => match crate::spec_compile::compile_in(top, false) {
                    Ok(_) => changed.push(format!("{}/", crate::spec_compile::TREE_DIR)),
                    Err((_, l)) => problems.extend(l),
                },
                Err((_, l)) => problems.extend(l),
            },
        }
    }
    (changed, problems)
}

fn has_markers(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("<<<<<<< ") || l == "<<<<<<<" || l.starts_with(">>>>>>> ") || l == ">>>>>>>")
}

/// `forge sync` with the process start given (the real git and a scripted `gh` in the tests).
pub fn sync(r: &Req, runner: &mut dyn Runner) -> Res {
    let mut res = Res::default();
    let facts = match crate::slice_claims::git_facts(r.repo) {
        Ok(f) => f,
        Err(e) => return res.stop(1, e, Next::builder(None, "run it inside your own worktree")),
    };
    let top = facts.top.clone();
    let mut g = G { dir: top.clone(), runner };
    let Some(branch) = facts.branch.clone() else {
        return res.stop(1, "a detached head: sync works on a branch checked out in your own worktree", Next::builder(None, "check out your branch (`git switch <branch>`)"));
    };
    res.branch = branch.clone();
    if !arg_safe(&branch) {
        return res.stop(1, format!("the branch name `{}` cannot be passed to git", branch.escape_default()), Next::builder(None, "rename the branch"));
    }
    let marker_path = match g.marker() {
        Ok(p) => p,
        Err(e) => return res.stop(4, format!("git failed: {e}"), Next::builder(None, "check the checkout")),
    };
    let marker: Option<Marker> = std::fs::read_to_string(&marker_path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let merging = g.merging();
    let pr_label = r.pr.map(String::from).or_else(|| marker.as_ref().and_then(|m| m.pr.clone()));
    let preflight = format!("delphi forge preflight {}", pr_label.clone().unwrap_or_else(|| "<PR>".into()));
    match r.mode {
        Mode::Abort => {
            return match (&marker, merging) {
                (Some(_), true) => match g.git(&["merge", "--abort"]) {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&marker_path);
                        res.code = 0;
                        res.next = Some(Next::builder(None, "the merge sync started was aborted; the branch is as it was"));
                        res
                    }
                    Err(e) => res.stop(4, format!("git merge --abort failed: {e}"), Next::operator(None, "report needs-human")),
                },
                (Some(_), false) => {
                    let _ = std::fs::remove_file(&marker_path);
                    res.stop(1, "no merge is in progress (sync's record of one was stale and is removed)", Next::builder(None, "nothing to abort"))
                }
                (None, _) => res.stop(1, "no merge that sync started is in progress; it aborts only its own", Next::builder(None, "nothing to abort")),
            };
        }
        Mode::Continue => {
            let Some(m) = marker.filter(|_| merging) else {
                return res.stop(1, "no merge that sync started is in progress", Next::builder(Some(format!("delphi forge sync{}", r.pr.map(|p| format!(" {p}")).unwrap_or_default())), "start one"));
            };
            return finish_continue(r, &mut g, res, m, &marker_path, &preflight);
        }
        Mode::Start => {}
    }

    // 1. What it works on.
    let mut bases = vec![MAIN.to_string(), "master".to_string()];
    if let Some(p) = r.pr {
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) {
            return res.stop(2, format!("`{p}` is not a pull request number"), Next::builder(None, "pass a pull request number"));
        }
        let out = match g.call("gh", &["pr", "view", p, "--json", "headRefName,baseRefName"]) {
            Ok(o) => o,
            Err(e) => return res.stop(4, format!("gh pr view {p} failed: {e}"), Next::builder(Some("gh auth status".into()), "fix gh, then run sync again")),
        };
        let v: Value = serde_json::from_str(out.get(out.find('{').unwrap_or(0)..out.rfind('}').map(|i| i + 1).unwrap_or(0)).unwrap_or("")).unwrap_or(Value::Null);
        let head = v["headRefName"].as_str().unwrap_or("").to_string();
        bases.push(v["baseRefName"].as_str().unwrap_or("").to_string());
        if head != branch {
            return res.stop(1, format!("#{p}'s head is `{head}`, but `{branch}` is checked out here; sync never checks out another branch or touches another worktree"), Next::builder(None, format!("run it in the worktree that has `{head}` checked out")));
        }
    }
    if bases.contains(&branch) {
        return res.stop(1, format!("`{branch}` is a base branch: sync updates a pull request's own branch, never `{MAIN}`"), Next::builder(None, "check out your pull request's branch"));
    }
    if merging {
        let why = if marker.is_some() { "a sync is already in progress" } else { "a merge is already in progress that sync did not start" };
        let next = if marker.is_some() { Next::builder(Some("delphi forge sync --continue".into()), "resolve what it listed, then continue (or `delphi forge sync --abort`)") } else { Next::builder(None, "finish or abort that merge yourself (`git merge --abort`)") };
        return res.stop(1, why, next);
    }
    let _ = std::fs::remove_file(&marker_path);
    match g.lines(&["status", "--porcelain", "--untracked-files=no"]) {
        Ok(dirty) if !dirty.is_empty() => return res.stop(1, format!("uncommitted changes: {}", dirty.join(", ")), Next::builder(None, "commit them (or set them aside) first")),
        Ok(_) => {}
        Err(e) => return res.stop(4, format!("git status failed: {e}"), Next::builder(None, "check the checkout")),
    }

    // 2. The merge.
    if let Err(e) = g.git(&["fetch", "-q", "origin", MAIN]) {
        return res.stop(4, format!("git fetch origin {MAIN} failed: {e}"), Next::builder(Some(format!("git fetch origin {MAIN}")), "fix the remote, then run sync again"));
    }
    res.merged = match g.git(&["rev-parse", "--verify", "-q", &format!("refs/remotes/{BASE}")]) {
        Ok(s) => s.trim().to_string(),
        Err(e) => return res.stop(4, format!("no {BASE} after the fetch: {e}"), Next::builder(None, "check the remote")),
    };
    // From here on the commit just fetched, never the name: `origin/main` can move while a sync is in progress (a fetch in
    // another shell), and the widened check must compare against the parent this sync actually merged.
    let base = res.merged.clone();
    if g.git(&["merge-base", "--is-ancestor", &base, "HEAD"]).is_ok() {
        res.code = 0;
        res.notes.push(format!("already current: {BASE} is in `{branch}`"));
        res.next = Some(Next::builder(Some(preflight), "nothing to merge"));
        return res;
    }
    let before = match g.diff(&[&format!("{base}...HEAD")]) {
        Ok(d) => d,
        Err(e) => return res.stop(4, format!("git diff failed: {e}"), Next::builder(None, "check the checkout")),
    };
    let own = own_trackers(&mut g, &top, r.home, r.now, &base);
    let patterns = match g.git(&["show", &format!("{base}:{GATES_FILE}")]) {
        Ok(t) => gates::parse(&t).unwrap_or_else(|_| gates::DEFAULT_GATES.iter().map(|s| s.to_string()).collect()),
        Err(_) => gates::DEFAULT_GATES.iter().map(|s| s.to_string()).collect(),
    };
    let mut m = Marker { branch: branch.clone(), merged: res.merged.clone(), pr: r.pr.map(String::from), before, ..Marker::default() };
    let write_marker = |m: &Marker| std::fs::write(&marker_path, serde_json::to_string(m).unwrap_or_default());
    if let Err(e) = write_marker(&m) {
        return res.stop(4, format!("cannot write {}: {e}", marker_path.display()), Next::builder(None, "check the checkout"));
    }
    let clean = g.git(&["-c", "merge.conflictStyle=merge", "merge", "-q", "--no-ff", "--no-commit", &base]).is_ok();
    let conflicts = match g.unmerged() {
        Ok(c) => c,
        Err(e) => return res.stop(4, format!("git diff failed: {e}"), Next::builder(Some("delphi forge sync --abort".into()), "abort, then report it")),
    };
    if !clean && conflicts.is_empty() && !g.merging() {
        let _ = std::fs::remove_file(&marker_path);
        return res.stop(4, format!("`git merge {BASE}` failed with nothing to settle"), Next::operator(None, "report needs-human"));
    }

    // 3. Settle by rule.
    let mut code: Vec<String> = Vec::new();
    for p in &conflicts {
        let Some(rule) = rule_for(p, &own, &patterns) else {
            code.push(p.clone());
            continue;
        };
        let file = top.join(p);
        let ok = match rule {
            UNION => std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| refresh::union_base_first(&t)).and_then(|t| std::fs::write(&file, t).map_err(|e| e.to_string())).is_ok(),
            other => {
                let side = if other == OWN_TRACKER { "--ours" } else { "--theirs" };
                if g.git(&["checkout", side, "--", p]).is_err() {
                    // That side removed it: so does the settlement.
                    let _ = std::fs::remove_file(&file);
                }
                true
            }
        };
        if ok && g.git(&["add", "-A", "--", p]).is_ok() {
            res.settled.push((p.clone(), rule));
            if rule == OTHER_TRACKER {
                res.notes.push(format!("{p} is another slice's tracker file and this branch changed it: main's side was kept"));
            }
        } else {
            code.push(p.clone());
        }
    }
    m.settled = res.settled.iter().map(|(p, r)| (p.clone(), r.to_string())).collect();
    m.conflicts = code.clone();
    let _ = write_marker(&m);

    // 4. Regenerate, always.
    let (changed, problems) = regenerate(&top);
    stage(&mut g, &changed);
    res.regenerated = changed;

    // 5. Code conflicts stop it, with the work kept.
    if !code.is_empty() {
        res.notes.extend(problems.into_iter().map(|p| format!("regeneration is repeated by --continue: {p}")));
        for p in &code {
            let side = |g: &mut G, rev: &str| g.git(&["log", "-1", "--format=%h %s", rev, "--", p]).map(|s| s.trim().to_string()).unwrap_or_default();
            let (o, t) = (side(&mut g, "HEAD"), side(&mut g, "MERGE_HEAD"));
            res.conflicts.push((p.clone(), o, t));
        }
        let gate: Vec<String> = gates::hits(&patterns, &code);
        let next = if code.len() > MAX_CONFLICTS || !gate.is_empty() {
            let why = if gate.is_empty() { format!("{} code conflicts, more than {MAX_CONFLICTS}", code.len()) } else { format!("a gate path conflicts ({})", gate.join(", ")) };
            res.notes.push(format!("{why}: a hard stop of the git-merge-and-conflict-resolution skill"));
            Next::operator(Some("delphi forge sync --abort".into()), "abort it, then report needs-human")
        } else {
            Next::builder(Some("delphi forge sync --continue".into()), "resolve these by the git-merge-and-conflict-resolution skill, then continue")
        };
        res.code = 1;
        res.next = Some(next);
        return res;
    }
    commit_and_push(r, &mut g, res, &m, &marker_path, problems, false, &preflight)
}

fn stage(g: &mut G, changed: &[String]) {
    for c in changed {
        if c.starts_with("ecosystem/ and") {
            let _ = g.git(&["add", "-A", "--", "ecosystem", ".claude-plugin"]);
        } else {
            let _ = g.git(&["add", "-A", "--", c.trim_end_matches('/')]);
        }
    }
}

fn finish_continue(r: &Req, g: &mut G, mut res: Res, m: Marker, marker_path: &Path, preflight: &str) -> Res {
    res.merged = m.merged.clone();
    res.settled = m.settled.iter().map(|(p, x)| (p.clone(), settle_name(x))).collect();
    let mut files = m.conflicts.clone();
    for u in g.unmerged().unwrap_or_default() {
        if !files.contains(&u) {
            files.push(u);
        }
    }
    let marked: Vec<String> = files.iter().filter(|p| std::fs::read_to_string(g.dir.join(p)).map(|t| has_markers(&t)).unwrap_or(false)).cloned().collect();
    if !marked.is_empty() {
        return res.stop(1, format!("conflict markers remain in: {}", marked.join(", ")), Next::builder(Some("delphi forge sync --continue".into()), "resolve them, then continue"));
    }
    for p in &files {
        if let Err(e) = g.git(&["add", "-A", "--", p]) {
            return res.stop(4, format!("git add {p} failed: {e}"), Next::builder(None, "check the checkout"));
        }
    }
    let top = g.dir.clone();
    let (changed, problems) = regenerate(&top);
    stage(g, &changed);
    res.regenerated = changed;
    commit_and_push(r, g, res, &m, marker_path, problems, true, preflight)
}

/// Steps 4 (the widened check) and 6 (commit, push).
#[allow(clippy::too_many_arguments)]
fn commit_and_push(r: &Req, g: &mut G, mut res: Res, m: &Marker, marker_path: &Path, problems: Vec<String>, resolved: bool, preflight: &str) -> Res {
    if !problems.is_empty() {
        let rebuild = problems.iter().any(|p| p.contains(REBUILD_CONTINUE));
        let next = if rebuild { Next::builder(Some(REBUILD_CONTINUE.into()), "the merge is kept; rebuild from the merged tree to regenerate") } else { Next::builder(Some("delphi forge sync --continue".into()), "fix what the regeneration names, then continue (or `delphi forge sync --abort`)") };
        return res.stop(1, format!("not committed: {}", problems.join("; ")), next);
    }
    if let Ok(left) = g.unmerged() {
        if !left.is_empty() {
            return res.stop(1, format!("still unmerged: {}", left.join(", ")), Next::builder(Some("delphi forge sync --continue".into()), "resolve them, then continue"));
        }
    }
    let settled: Vec<String> = res.settled.iter().map(|(p, _)| p.clone()).collect();
    let drop = |p: &str| generated(p) || settled.iter().any(|s| s == p);
    // Against the parent this sync merged (kept in its marker), never `origin/main` as it is now: once main has moved, the
    // name would count main's newer changes as the branch's (the false "resolution changed" notes of #965, #969, #985, #987).
    let parent = if m.merged.is_empty() { "MERGE_HEAD" } else { m.merged.as_str() };
    let after = match g.diff(&["--cached", parent]) {
        Ok(d) => d,
        Err(e) => return res.stop(4, format!("git diff failed: {e}"), Next::builder(None, "check the checkout")),
    };
    let wide = refresh::widened(&strip(&m.before, &drop), &strip(&after, &drop));
    if !wide.is_empty() {
        if resolved {
            // A resolution may change code: said, not refused (§15.3 step 5).
            res.notes.push(format!("the resolution changed what the branch changes: {}", wide.join(", ")));
        } else {
            let _ = g.git(&["merge", "--abort"]);
            let _ = std::fs::remove_file(marker_path);
            return res.stop(1, format!("the merge would change what this branch changes outside the generated files: {}; the merge was aborted and nothing was committed", wide.join(", ")), Next::operator(None, "report needs-human: the change is not a mechanical update"));
        }
    }
    let mut body = String::from("Settled by rule:\n");
    if res.settled.is_empty() {
        body.push_str("- nothing conflicted\n");
    }
    for (p, rule) in &res.settled {
        body.push_str(&format!("- {p}: {rule}\n"));
    }
    if !res.regenerated.is_empty() {
        body.push_str(&format!("\nRegenerated: {}\n", res.regenerated.join(", ")));
    }
    let subject = format!("Merge {BASE} into {} (delphi forge sync)", m.branch);
    if let Err(e) = g.git(&["commit", "-q", "-m", &subject, "-m", body.trim_end()]) {
        return res.stop(4, format!("git commit failed: {e}"), Next::builder(Some("delphi forge sync --continue".into()), "fix what git names, then continue"));
    }
    let _ = std::fs::remove_file(marker_path);
    res.committed = true;
    if r.push {
        match g.git(&["push", "-q", "origin", &format!("HEAD:refs/heads/{}", m.branch)]) {
            Ok(_) => res.pushed = true,
            Err(e) => return res.stop(1, format!("the push was rejected (did the branch move meanwhile?): {e}"), Next::builder(Some(format!("git pull --no-rebase origin {}", m.branch)), "take the remote's commits, then run `delphi forge sync --push` again; never force")),
        }
    }
    res.code = 0;
    res.next = Some(if res.pushed { Next::builder(Some(preflight.to_string()), "pushed: see what still stands before a merge") } else { Next::builder(Some("git push".into()), "the merge commit is made; push it (or rerun with --push)") });
    res
}

/// The real entry.
pub fn cli(r: &Req, as_json: bool) -> Out {
    let res = sync(r, &mut crate::finisher_gates::SystemRunner);
    let mut err = String::new();
    if let Some(e) = &res.error {
        err = format!("delphi forge sync: {e}");
    }
    let out = if as_json { format!("{}\n", res.json()) } else { res.text() };
    Out { code: res.code, out, err }
}

#[cfg(test)]
#[path = "forge_sync_tests.rs"]
mod tests;
