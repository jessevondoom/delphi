//! `delphi forge preflight` (spec 135 §15.7 AC-60, AC-61) against a fake forge and scripted `gh` answers. No network.
//!
//! `merge::fake` is private to the `merge` module, and making it visible would change `merge/**` (gate-changing), so this file
//! carries a small read-only fake of its own: any call that writes (merge, comment, label, open, close) panics, which is also the
//! proof that preflight only reads.

use super::*;
use crate::finisher_gates::Ran;
use crate::merge::forge::{Check, PrInfo};
use std::cell::RefCell;
use std::collections::BTreeMap;

const SPEC: &str = "specs/140-golden-set.md";
const APPROVED: &str = "---\nid: spec-140\nstatus: approved\napproved_by: operator (2026-12-01)\n---\n# 140\n";
const NO_BY: &str = "---\nid: spec-140\nstatus: approved\n---\n# 140\n";
const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

#[derive(Default)]
struct Fake {
    pr: RefCell<PrInfo>,
    paths: Vec<String>,
    checks: Vec<Check>,
    files: BTreeMap<(String, String), String>,
}

impl Forge for Fake {
    fn pr(&self, _n: u64) -> Result<PrInfo, ForgeError> {
        Ok(self.pr.borrow().clone())
    }
    fn changed_paths(&self, _n: u64) -> Result<Vec<String>, ForgeError> {
        Ok(self.paths.clone())
    }
    fn checks(&self, _n: u64) -> Result<Vec<Check>, ForgeError> {
        Ok(self.checks.clone())
    }
    fn run_head(&self, _run: u64) -> Result<String, ForgeError> {
        Ok(HEAD.into())
    }
    fn file_at(&self, r: &str, p: &str) -> Result<Option<String>, ForgeError> {
        Ok(self.files.get(&(r.to_string(), p.to_string())).cloned())
    }
    fn behind_by(&self, _b: &str, _h: &str) -> Result<u64, ForgeError> {
        Ok(0)
    }
    fn queued(&self, _l: &str) -> Result<Vec<u64>, ForgeError> {
        panic!("preflight lists no queue")
    }
    fn merge(&self, _n: u64, _h: &str) -> Result<(), ForgeError> {
        panic!("preflight never merges")
    }
    fn comment(&self, _n: u64, _b: &str) -> Result<(), ForgeError> {
        panic!("preflight never comments")
    }
    fn set_label(&self, _n: u64, _l: &str, _on: bool) -> Result<(), ForgeError> {
        panic!("preflight never labels")
    }
    fn open_bases(&self) -> Result<Vec<String>, ForgeError> {
        panic!("not read")
    }
    fn merged_branches(&self, _l: usize) -> Result<Vec<(u64, String)>, ForgeError> {
        panic!("not read")
    }
    fn open_pr(&self, _b: &str, _h: &str, _t: &str, _body: &str) -> Result<u64, ForgeError> {
        panic!("preflight never opens a pull request")
    }
    fn close(&self, _n: u64, _c: &str) -> Result<(), ForgeError> {
        panic!("preflight never closes a pull request")
    }
    fn spec_files(&self, _git_ref: &str) -> Result<Vec<String>, ForgeError> {
        Ok(Vec::new())
    }
    fn pr_comments(&self, _n: u64) -> Result<Vec<String>, ForgeError> {
        Ok(Vec::new())
    }
    fn is_ancestor(&self, _ancestor: &str, _head: &str) -> Result<bool, ForgeError> {
        Ok(false)
    }
    fn pr_file_stats(&self, _n: u64) -> Result<Vec<(String, u64)>, ForgeError> {
        Ok(Vec::new())
    }
    fn compare_diff_lines(&self, _base: &str, _head: &str) -> Result<u64, ForgeError> {
        Ok(0)
    }
}

/// A ready pull request #7: queued, mergeable, green, one slice commit naming an approved spec, a code path.
fn ready() -> Fake {
    let mut f = Fake {
        pr: RefCell::new(PrInfo {
            number: 7,
            state: "OPEN".into(),
            mergeable: "MERGEABLE".into(),
            head_sha: HEAD.into(),
            head_ref: "build/140-s1".into(),
            base_ref: "main".into(),
            labels: vec!["merge-queue".into()],
            additions: 400,
            commit_messages: vec![format!("S1\n\nImplements-Spec: {SPEC}")],
            ..PrInfo::default()
        }),
        paths: vec!["crates/delphi/src/x.rs".into()],
        checks: vec![Check { name: "ci-gate".into(), bucket: "pass".into(), workflow: "ci".into(), event: "pull_request".into(), run: Some(11) }],
        ..Fake::default()
    };
    f.files.insert(("main".into(), SPEC.into()), APPROVED.into());
    f.files.insert((HEAD.into(), SPEC.into()), APPROVED.into());
    f
}

/// Scripted `gh` answers, by the start of the argument list; every call is recorded.
#[derive(Default)]
struct Script {
    answers: Vec<(&'static str, String)>,
    ran: Vec<String>,
}

impl Runner for Script {
    fn run(&mut self, _repo: &Path, cmd: &GateCmd) -> Ran {
        assert_eq!(cmd.program, Path::new("gh"));
        let a = cmd.args.join(" ");
        self.ran.push(a.clone());
        match self.answers.iter().find(|(k, _)| a.starts_with(k)) {
            Some((_, out)) => Ran { started: true, ok: true, output: out.clone() },
            None => Ran { started: true, ok: false, output: format!("no scripted answer for gh {a}") },
        }
    }
}

fn script(state: &str, commits: &[(&str, &str)]) -> Script {
    let c: Vec<Value> = commits.iter().map(|(oid, msg)| {
        let (h, b) = msg.split_once("\n\n").unwrap_or((msg, ""));
        json!({"oid": oid, "messageHeadline": h, "messageBody": b})
    }).collect();
    Script { answers: vec![("pr view 7 --json mergeStateStatus,commits", json!({"mergeStateStatus": state, "commits": c}).to_string())], ran: Vec::new() }
}

fn go(f: &Fake, s: &mut Script) -> Report {
    let mut extra = GhExtra { repo: Path::new("/r"), runner: s };
    preflight(&mut Ctx { forge: f, extra: &mut extra, claimed_spec: Some(SPEC.into()) }, 7).expect("judged")
}

fn get<'a>(r: &'a Report, id: &str) -> &'a Row {
    r.rows.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no row {id}"))
}

fn one_commit() -> Vec<(&'static str, &'static str)> {
    vec![("c1c1c1c1c1c1c1c1", "S1\n\nImplements-Spec: specs/140-golden-set.md")]
}

#[test]
fn ac61_all_passing_is_ready_exit_0_and_the_operator_merges() {
    let f = ready();
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    assert_eq!(r.rows.iter().map(|x| x.id).collect::<Vec<_>>(), IDS.to_vec(), "every check, in the table's order");
    assert!(r.rows.iter().all(|x| x.state == State::Ok), "{}", r.text());
    assert_eq!((r.verdict(), r.code()), ("ready", 0));
    let n = r.next();
    assert_eq!((n.run, n.who), (None, "operator"));
    assert!(n.say.contains("ask the operator to merge (delphi merge 7)"));
}

#[test]
fn ac60_two_trailer_paths_fail_spec_links_naming_the_commits() {
    let f = ready();
    f.pr.borrow_mut().commit_messages.push("S2\n\nImplements-Spec: specs/141-other.md".into());
    let mut s = script("CLEAN", &[("aaaaaaaaaaaaaaaa", "S1\n\nImplements-Spec: specs/140-golden-set.md"), ("bbbbbbbbbbbbbbbb", "S2\n\nImplements-Spec: specs/141-other.md")]);
    s.answers.push(("api repos/{owner}/{repo}/contents/specs?ref=main", "specs/140-golden-set.md\n".into()));
    s.answers.push(("pr list --state open --search", "[]".into()));
    let r = go(&f, &mut s);
    let row = get(&r, "spec-links");
    assert_eq!(row.state, State::Fail);
    assert!(row.detail.contains("specs/140-golden-set.md (aaaaaaaaaaaa)") && row.detail.contains("specs/141-other.md (bbbbbbbbbbbb)"), "{}", row.detail);
    assert!(row.next.as_ref().unwrap().say.contains("one spec only"));
    // The first failing check's next is the top-level next (AC-61), and the verdict is blocked.
    assert_eq!((r.verdict(), r.code()), ("blocked", 1));
    assert_eq!(r.next(), row.next.clone().unwrap());
}

#[test]
fn ac60_a_renamed_spec_prints_the_recovery_with_the_real_names() {
    let old = "specs/140-old-name.md";
    let mut f = ready();
    f.pr.borrow_mut().commit_messages = vec![format!("S1\n\nImplements-Spec: {old}"), format!("S2\n\nImplements-Spec: {SPEC}")];
    f.files.insert((HEAD.into(), old.into()), APPROVED.into());
    let mut s = script("CLEAN", &[("aaaaaaaaaaaaaaaa", "S1\n\nImplements-Spec: specs/140-old-name.md"), ("bbbbbbbbbbbbbbbb", "S2\n\nImplements-Spec: specs/140-golden-set.md")]);
    s.answers.push(("api repos/{owner}/{repo}/contents/specs?ref=main", "specs/139-x.md\nspecs/140-golden-set.md\n".into()));
    s.answers.push(("pr list --state open --search", "[]".into()));
    let r = go(&f, &mut s);
    let n = get(&r, "spec-links").next.clone().unwrap();
    assert_eq!(n.run.as_deref(), Some("git switch -c build/140-s1-r origin/main"));
    for want in ["renamed to specs/140-golden-set.md", "git cherry-pick -x -e", "aaaaaaaaaaaa bbbbbbbbbbbb", "Implements-Spec: specs/140-golden-set.md", "delphi forge finish --body", "replaces #7", "ask the operator to close #7"] {
        assert!(n.say.contains(want), "{want:?} in {}", n.say);
    }
    assert!(!s.ran.iter().any(|a| a.contains("push") || a.contains("--force")));
}

#[test]
fn ac60_spec_approved_reads_main_never_the_base_branch() {
    // Approved on the base branch (`spec/140`) but absent on main: fails, and names the open pull request that adds it.
    let mut f = ready();
    f.files.remove(&("main".to_string(), SPEC.to_string()));
    f.pr.borrow_mut().base_ref = "spec/140".into();
    f.files.insert(("spec/140".into(), SPEC.into()), APPROVED.into());
    let mut s = script("CLEAN", &one_commit());
    s.answers.push(("pr list --state open --search specs/140-golden-set.md", r#"[{"number":6}]"#.into()));
    s.answers.push(("pr list --state open --head spec/140", r#"[{"number":6}]"#.into()));
    let r = go(&f, &mut s);
    let row = get(&r, "spec-approved");
    assert_eq!(row.state, State::Fail);
    assert!(row.next.as_ref().unwrap().say.contains("added by #6: this slice cannot merge before that pull request merges"));
    // And the base check names the stack.
    let base = get(&r, "base");
    assert_eq!(base.state, State::Fail);
    let bn = base.next.as_ref().unwrap();
    assert!(bn.say.contains("stacked on #6: wait for #6 to merge, then `gh pr edit 7 --base main` and `delphi forge sync 7`"), "{}", bn.say);
    assert_eq!(bn.who, "wait");
}

#[test]
fn ac60_a_spec_without_approved_by_fails_for_the_operator() {
    let mut f = ready();
    f.files.insert(("main".into(), SPEC.into()), NO_BY.into());
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    let row = get(&r, "spec-approved");
    assert_eq!(row.state, State::Fail);
    assert!(row.detail.contains("no `approved_by:`"));
    let n = row.next.as_ref().unwrap();
    assert_eq!(n.who, "operator");
    assert!(n.say.contains("an agent never adds `approved_by:`"));
}

#[test]
fn ac60_a_base_branch_without_an_open_pull_request_is_retargeted() {
    let f = ready();
    f.pr.borrow_mut().base_ref = "spec/x".into();
    let mut s = script("CLEAN", &one_commit());
    s.answers.push(("pr list --state open --head spec/x", "[]".into()));
    let r = go(&f, &mut s);
    let n = get(&r, "base").next.clone().unwrap();
    assert_eq!((n.run.as_deref(), n.who), (Some("gh pr edit 7 --base main"), "builder"));
}

#[test]
fn ac60_gate_paths_with_code_fail_and_gate_paths_alone_pass_with_the_note() {
    let mut f = ready();
    f.paths = vec!["crates/delphi/src/merge/check.rs".into(), "crates/delphi/src/x.rs".into()];
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    let g = get(&r, "gates");
    assert_eq!(g.state, State::Fail);
    assert!(g.next.as_ref().unwrap().say.contains("own pull request"));
    f.paths = vec!["crates/delphi/src/merge/check.rs".into(), "docs/guides/merging-core-changes.md".into()];
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    let g = get(&r, "gates");
    assert_eq!(g.state, State::Note);
    assert!(g.detail.contains("the operator merges this at a terminal"));
    // Gate-changing is never queued, so the missing queue label is no refusal, and the verdict is ready.
    assert_eq!(r.verdict(), "ready", "{}", r.text());
}

#[test]
fn ac60_dirty_fails_with_sync_and_behind_passes_with_the_note() {
    let f = ready();
    f.pr.borrow_mut().mergeable = "CONFLICTING".into();
    let r = go(&f, &mut script("DIRTY", &one_commit()));
    let m = get(&r, "merge-state");
    assert_eq!(m.state, State::Fail);
    assert_eq!(m.next.as_ref().unwrap().run.as_deref(), Some("delphi forge sync 7"));
    // The conflict refusal is not repeated by dry-run.
    assert!(!get(&r, "dry-run").detail.contains("conflicts with"), "{}", r.text());
    assert_eq!(r.next().run.as_deref(), Some("delphi forge sync 7"));

    let f = ready();
    let r = go(&f, &mut script("BEHIND", &one_commit()));
    let m = get(&r, "merge-state");
    assert_eq!(m.state, State::Note);
    assert!(m.detail.contains("strict mode is off"));
    assert_eq!(r.verdict(), "ready");
}

#[test]
fn p7_a_merged_or_closed_pull_request_says_so_and_unknown_waits() {
    // Found on P7's first live run: #1010 merged between `gh pr list` and preflight; `merge-state` passed as `UNKNOWN` and the
    // top-level next was the bare refusal "it is merged, not open (builder)", which names no command.
    let f = ready();
    f.pr.borrow_mut().state = "MERGED".into();
    f.pr.borrow_mut().labels.clear();
    let r = go(&f, &mut script("UNKNOWN", &one_commit()));
    let m = get(&r, "merge-state");
    assert_eq!(m.state, State::Fail, "{}", r.text());
    let n = r.next();
    assert_eq!((n.run.as_deref(), n.who), (Some("delphi merge cleanup 7"), "operator"), "a next naming `delphi merge` is the operator's");
    assert!(n.say.contains("already merged"));
    let d = get(&r, "dry-run");
    assert_eq!((d.state, d.detail.as_str()), (State::Note, "not judged: #7 is not open"), "never `would merge it`: {}", r.text());
    assert_eq!((r.verdict(), r.code()), ("blocked", 1));
    // Even when an earlier check fails, a merged pull request's next is that it is merged.
    f.pr.borrow_mut().base_ref = "spec/x".into();
    let mut s = script("UNKNOWN", &one_commit());
    s.answers.push(("pr list --state open --head spec/x", "[]".into()));
    assert!(go(&f, &mut s).next().say.contains("already merged"));

    let f = ready();
    f.pr.borrow_mut().state = "CLOSED".into();
    let r = go(&f, &mut script("UNKNOWN", &one_commit()));
    let n = r.next();
    assert_eq!((n.run, n.who), (None, "operator"));
    assert!(n.say.contains("is closed, not merged") && n.say.contains("gh pr reopen 7"), "{}", n.say);

    // Open and `UNKNOWN`: a wait to run preflight again, said once (not again by dry-run), never `ok`.
    let f = ready();
    f.pr.borrow_mut().mergeable = "UNKNOWN".into();
    let r = go(&f, &mut script("UNKNOWN", &one_commit()));
    assert_eq!(get(&r, "merge-state").state, State::Wait, "{}", r.text());
    assert_eq!(get(&r, "dry-run").state, State::Ok, "{}", r.text());
    assert_eq!((r.verdict(), r.code(), r.next().run.as_deref()), ("waiting", 3, Some("delphi forge preflight 7")));
}

#[test]
fn ac60_no_checks_on_a_dirty_head_sends_to_sync_and_on_a_draft_to_ready() {
    let mut f = ready();
    f.checks.clear();
    let r = go(&f, &mut script("DIRTY", &one_commit()));
    assert_eq!(get(&r, "ci-present").next.as_ref().unwrap().run.as_deref(), Some("delphi forge sync 7"));
    f.pr.borrow_mut().is_draft = true;
    let r = go(&f, &mut script("DRAFT", &one_commit()));
    assert_eq!(get(&r, "ci-present").next.as_ref().unwrap().run.as_deref(), Some("delphi forge ready 7"));
    // The draft refusal of the dry run names `forge ready` too, and "no checks" is not repeated there.
    let d = get(&r, "dry-run");
    assert!(d.detail.contains("it is a draft") && !d.detail.contains(NO_CHECKS_MARK), "{}", d.detail);
    f.pr.borrow_mut().is_draft = false;
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    assert_eq!(get(&r, "ci-present").next.as_ref().unwrap().run.as_deref(), Some("delphi ci why 7"));
}

#[test]
fn ac61_waiting_is_exit_3_and_failing_ci_points_at_ci_why() {
    let mut f = ready();
    f.checks[0].bucket = "pending".into();
    let r = go(&f, &mut script("BLOCKED", &one_commit()));
    assert_eq!((r.verdict(), r.code()), ("waiting", 3), "{}", r.text());
    let n = r.next();
    assert_eq!((n.run.as_deref(), n.who), (Some("gh pr checks 7 --watch"), "wait"));
    f.checks[0].bucket = "fail".into();
    let r = go(&f, &mut script("BLOCKED", &one_commit()));
    assert_eq!(r.code(), 1);
    assert_eq!(get(&r, "ci-green").next.as_ref().unwrap().run.as_deref(), Some("delphi ci why 7"));
}

#[test]
fn ac61_a_failing_check_wins_over_a_later_one_and_over_waiting() {
    // Unqueued (dry-run fails) and checks running (ci-green waits) and a missing approval (spec-approved fails): the first fail.
    let mut f = ready();
    f.pr.borrow_mut().labels.clear();
    f.checks[0].bucket = "pending".into();
    f.files.insert(("main".into(), SPEC.into()), NO_BY.into());
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    assert_eq!(r.next().who, "operator");
    f.files.insert(("main".into(), SPEC.into()), APPROVED.into());
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    // While CI runs, `delphi merge queue` would refuse it, so queueing is only a note and the next is to wait (seen live on #964).
    assert_eq!(r.next().run.as_deref(), Some("gh pr checks 7 --watch"), "{}", r.text());
    assert_eq!(get(&r, "dry-run").state, State::Note);
    assert!(get(&r, "dry-run").detail.contains("once everything above passes, `delphi merge queue 7`"));
    assert_eq!(r.code(), 3);
    // With CI green, the missing label is what blocks, and queueing is next.
    f.checks[0].bucket = "pass".into();
    let r = go(&f, &mut script("CLEAN", &one_commit()));
    assert_eq!(r.next().run.as_deref(), Some("delphi merge queue 7"), "{}", r.text());
    assert_eq!(r.code(), 1);
}

#[test]
fn ac60_no_trailer_names_the_claimed_spec() {
    let f = ready();
    f.pr.borrow_mut().commit_messages = vec!["S1 with no trailer".into()];
    let r = go(&f, &mut script("CLEAN", &[("c1c1c1c1c1c1c1c1", "S1 with no trailer")]));
    let row = get(&r, "spec-links");
    assert_eq!(row.state, State::Fail);
    assert!(row.next.as_ref().unwrap().say.contains("add the trailer in a new commit: `Implements-Spec: specs/140-golden-set.md`"));
    assert_eq!(get(&r, "spec-approved").state, State::Note);
}

#[test]
fn ac61_the_json_validates_against_the_schema_and_carries_next_everywhere_it_fails() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(root.join("schemas/forge-preflight.schema.json")).unwrap()).unwrap();
    let v = jsonschema::validator_for(&schema).expect("the schema compiles");
    let mut f = ready();
    for (state, edit) in [("CLEAN", 0), ("DIRTY", 1), ("BLOCKED", 2)] {
        if edit == 2 {
            f.checks[0].bucket = "pending".into();
        }
        let j = go(&f, &mut script(state, &one_commit())).json();
        let errs: Vec<String> = v.iter_errors(&j).map(|e| e.to_string()).collect();
        assert!(errs.is_empty(), "{state}: {errs:?}\n{j}");
        for c in j["checks"].as_array().unwrap() {
            assert_eq!(c["state"] == "fail" || c["state"] == "wait", !c["next"].is_null(), "{c}");
        }
    }
    f.paths.clear();
    // The error shape (exit 4) validates too.
    struct Down;
    impl Runner for Down {
        fn run(&mut self, _r: &Path, _c: &GateCmd) -> Ran {
            Ran { started: false, ok: false, output: "gh: not found".into() }
        }
    }
    let mut d = Down;
    let mut extra = GhExtra { repo: Path::new("/r"), runner: &mut d };
    let o = super::run(&mut Ctx { forge: &f, extra: &mut extra, claimed_spec: None }, "7", true);
    assert_eq!(o.code, 4);
    let j: Value = serde_json::from_str(&o.out).unwrap();
    assert!(v.iter_errors(&j).next().is_none(), "{j}");
    assert!(o.err.contains("nothing was judged"));
}

#[test]
fn usage_is_exit_2_and_unsafe_names_never_reach_gh() {
    let f = ready();
    let mut s = Script::default();
    let mut extra = GhExtra { repo: Path::new("/r"), runner: &mut s };
    for bad in ["", "x7", "-7", "0"] {
        assert_eq!(super::run(&mut Ctx { forge: &f, extra: &mut extra, claimed_spec: None }, bad, false).code, 2, "{bad:?}");
    }
    assert!(extra.open_with_head("--upload-pack=x").is_err());
    assert!(extra.open_naming("a\u{7}b").is_err());
    assert!(s.ran.is_empty());
    assert_eq!(front_id("---\nid: spec-140 # x\nstatus: draft\n---\n"), Some("spec-140".into()));
    assert_eq!(front_id("# no frontmatter\nid: x\n"), None);
}

/// The source of each module of spec 135-A1 that must stay outside the merge flow's authority (§15.2 "Where it runs", §15.10).
const A1_MODULES: &[(&str, &str)] = &[("forge_preflight.rs", include_str!("forge_preflight.rs")), ("forge_sync.rs", include_str!("forge_sync.rs")), ("ci_why.rs", include_str!("ci_why.rs"))];

/// A module's code with comments and its `#[cfg(test)] mod` (always last) left out.
fn code_of(src: &str) -> String {
    let body = src.split("#[cfg(test)]\n#[path").next().unwrap_or(src);
    body.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

#[test]
fn ac61_the_a1_modules_start_no_process_and_call_no_merge_write() {
    // AC-61's property, judged from the source so that it holds the same on any branch and in any checkout (an earlier diff
    // against origin/main passed only where that ref was missing, and failed every branch that rightly changes the list).
    // Each module lives outside `merge/**`, starts no process of its own (only `GateCmd`s through `finisher_gates`' one
    // `operator-cli` site), is not a site in `spawn_sites.toml`, and reaches into `merge` only through its read-only parts.
    let sites = include_str!("../tests/spawn_sites.toml");
    let spawn = regex::Regex::new(r"Command::new\(|Command::from\(|CommandBuilder::new\(|\bopenpty\(|\bnative_pty_system\(|\bforkpty\(").unwrap();
    let merge_use = regex::Regex::new(r"merge::([a-z_]+)(?:::\{?([A-Za-z_]+))?").unwrap();
    // Modules of `merge` whose public items only read or compute; `refresh` only for its pure rules, never `refresh::refresh`.
    let read_only = ["check", "forge", "gates", "record", "refresh", "wait"];
    let writes = [".merge(", ".comment(", ".set_label(", ".open_pr(", ".close(", "refresh::refresh(", "refresh(&"];
    for (file, src) in A1_MODULES {
        let code = code_of(src);
        assert!(spawn.find(&code).is_none(), "{file} starts a process of its own");
        assert!(!sites.contains(&format!("\"crates/delphi/src/{file}\"")), "{file} is listed as a spawn site");
        for c in merge_use.captures_iter(&code) {
            assert!(read_only.contains(&&c[1]), "{file} uses merge::{}", &c[1]);
            assert_ne!(c.get(2).map(|m| m.as_str()), Some("refresh"), "{file} calls merge::refresh::refresh");
        }
        for w in writes {
            assert!(!code.contains(w), "{file} calls `{w}`");
        }
    }
    // The scan sees what it looks for.
    assert!(spawn.is_match(concat!("std::process::", "Command::new(\"gh\")")));
    assert!(code_of("let a = 1; // Command::new(\n#[cfg(test)]\n#[path = \"x\"]\nmod t;\nCommand::new(").find("Command").is_none());
}
