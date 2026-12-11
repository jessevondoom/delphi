//! A fake forge for tests: a pull-request world in memory, with a log of everything that was done to it.

use super::forge::{Check, Forge, ForgeError, PrInfo};
use std::cell::RefCell;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct State {
    pub prs: BTreeMap<u64, PrInfo>,
    pub paths: BTreeMap<u64, Vec<String>>,
    pub checks: BTreeMap<u64, Vec<Check>>,
    /// `(ref or sha, path)` to content.
    pub files: BTreeMap<(String, String), String>,
    pub merged: Vec<(u64, String)>,
    pub comments: Vec<(u64, String)>,
    pub labels: Vec<(u64, String, bool)>,
    /// When set, every merge fails with this detail (as if the head moved).
    pub fail_merge: Option<String>,
    /// The first N reads of a pull request report `UNKNOWN` mergeability.
    pub unknown_reads: BTreeMap<u64, usize>,
    pub pr_reads: usize,
    /// After the next read of a pull request, its head moves to this commit (a push lands after the record was derived).
    pub push_after_read: Option<String>,
    /// After any merge, every other open pull request becomes `CONFLICTING` (the base moved under them).
    pub conflict_others_on_merge: bool,
    /// How far each head commit is behind its base (`behind_by`); a head not listed is current.
    pub behind: BTreeMap<String, u64>,
    /// When set, every compare fails with this detail.
    pub fail_compare: Option<String>,
    /// After any merge, every other open pull request's head is one commit behind (the base moved under them).
    pub behind_others_on_merge: bool,
    /// Pull requests opened (`repair-base`): `(base, head, title, body)`; the first gets number 900.
    pub opened: Vec<(String, String, String, String)>,
    /// A bare origin: an opened pull request's head is read from it, as GitHub reads the pushed branch (rollups, spec 094 §13).
    pub origin: Option<std::path::PathBuf>,
    /// The checks an opened pull request reports.
    pub checks_on_open: Vec<Check>,
    /// Pull requests GitHub marks merged when the key merges (an indirect merge, spec 094 §13.6).
    pub indirect: BTreeMap<u64, Vec<u64>>,
    /// A merge also moves the origin's base branch to the merged head, as GitHub's merge would (needs `origin`).
    pub land_on_merge: bool,
    /// Pull requests closed: `(number, comment)`.
    pub closed: Vec<(u64, String)>,
    /// CI as a function of a rollup's constituents (spec 094 §13.5): when set, an opened rollup's `ci-gate` fails if its manifest
    /// holds every pull request of any one of these sets, and passes otherwise.
    pub red_when: Vec<Vec<u64>>,
    /// With `red_when`: an opened rollup's `ci-gate` stays pending until `finish_ci` (CI that takes a poll; spec 094 S22).
    pub ci_later: bool,
    pub ci_running: BTreeMap<u64, Vec<Check>>,
    /// The head commit of each Actions run (spec 094 §18); a run not listed cannot be read.
    pub run_heads: BTreeMap<u64, String>,
    /// How many times a run's head was read.
    pub run_head_reads: usize,
    /// `(ancestor, head)` pairs where `ancestor` is an ancestor of `head` (spec 094 §22.4 item 3).
    pub ancestors: std::collections::BTreeSet<(String, String)>,
    /// Per-file line counts for OQ-38-4 (`pr -> vec[(path, changes)]`).
    pub file_changes: BTreeMap<u64, Vec<(String, u64)>>,
    /// Diff size between two commits (`(base, head) -> lines`, spec 094 §22.6).
    pub compare_changes: BTreeMap<(String, String), u64>,
}

#[derive(Default)]
pub struct FakeForge {
    pub st: RefCell<State>,
}

pub const APPROVED_SPEC: &str = "---\nid: spec-094\nstatus: approved\napproved_by: operator (2026-11-07)\n---\n# Spec\n";
pub const DRAFT_SPEC: &str = "---\nid: spec-094\nstatus: draft\n---\n# Spec\n";
pub const SPEC_PATH: &str = "specs/094-core-repo-merge-flow.md";

impl FakeForge {
    /// An open, queued, mergeable pull request with green checks, an approved spec on `main`, and these changed paths.
    pub fn with_ready_pr(&self, n: u64, head: &str, paths: &[&str]) {
        let mut s = self.st.borrow_mut();
        s.prs.insert(
            n,
            PrInfo {
                number: n,
                title: format!("PR {n}"),
                state: "OPEN".into(),
                is_draft: false,
                mergeable: "MERGEABLE".into(),
                head_sha: head.into(),
                head_ref: format!("branch-{n}"),
                base_ref: "main".into(),
                base_sha: "base0".into(),
                labels: vec!["merge-queue".into()],
                additions: 500,
                deletions: 10,
                body: String::new(),
                commit_messages: vec![format!("Do the thing\n\nImplements-Spec: {SPEC_PATH}\n\nCo-Authored-By: x")],
                created_at: format!("2026-11-07T10:{:02}:00Z", n % 60),
                cross_repo: false,
            },
        );
        s.paths.insert(n, paths.iter().map(|p| p.to_string()).collect());
        s.checks.insert(n, vec![Check { name: "test".into(), bucket: "pass".into(), ..Default::default() }, Check { name: "ui".into(), bucket: "pass".into(), ..Default::default() }]);
        s.files.insert(("main".into(), SPEC_PATH.into()), APPROVED_SPEC.into());
        s.files.insert((head.into(), SPEC_PATH.into()), APPROVED_SPEC.into());
    }

    pub fn edit(&self, n: u64, f: impl FnOnce(&mut PrInfo)) {
        f(self.st.borrow_mut().prs.get_mut(&n).expect("pr"));
    }

    /// Every rollup CI is running on finishes, green or red by `red_when`.
    pub fn finish_ci(&self) {
        let mut s = self.st.borrow_mut();
        let done = std::mem::take(&mut s.ci_running);
        s.checks.extend(done);
    }
}

impl Forge for FakeForge {
    fn pr(&self, n: u64) -> Result<PrInfo, ForgeError> {
        let mut s = self.st.borrow_mut();
        s.pr_reads += 1;
        let left = s.unknown_reads.get(&n).copied().unwrap_or(0);
        let mut p = s.prs.get(&n).cloned().ok_or(ForgeError::Failed { what: "read the pull request".into(), detail: format!("no pull request #{n}") })?;
        if left > 0 {
            s.unknown_reads.insert(n, left - 1);
            p.mergeable = "UNKNOWN".into();
        }
        if let Some(new_head) = s.push_after_read.take() {
            if let Some(stored) = s.prs.get_mut(&n) {
                stored.head_sha = new_head;
            }
        }
        Ok(p)
    }
    fn changed_paths(&self, n: u64) -> Result<Vec<String>, ForgeError> {
        Ok(self.st.borrow().paths.get(&n).cloned().unwrap_or_default())
    }
    fn checks(&self, n: u64) -> Result<Vec<Check>, ForgeError> {
        Ok(self.st.borrow().checks.get(&n).cloned().unwrap_or_default())
    }
    fn run_head(&self, run: u64) -> Result<String, ForgeError> {
        let mut s = self.st.borrow_mut();
        s.run_head_reads += 1;
        s.run_heads.get(&run).cloned().ok_or(ForgeError::Failed { what: "read a workflow run".into(), detail: format!("HTTP 404: no run {run}") })
    }
    fn file_at(&self, git_ref: &str, path: &str) -> Result<Option<String>, ForgeError> {
        Ok(self.st.borrow().files.get(&(git_ref.to_string(), path.to_string())).cloned())
    }
    fn queued(&self, label: &str) -> Result<Vec<u64>, ForgeError> {
        let s = self.st.borrow();
        let mut rows: Vec<(String, u64)> = s.prs.values().filter(|p| p.state == "OPEN" && p.labels.iter().any(|l| l == label)).map(|p| (p.created_at.clone(), p.number)).collect();
        rows.sort();
        Ok(rows.into_iter().map(|(_, n)| n).collect())
    }
    fn merge(&self, n: u64, expect_head: &str) -> Result<(), ForgeError> {
        let mut s = self.st.borrow_mut();
        if let Some(d) = s.fail_merge.clone() {
            return Err(ForgeError::Failed { what: "merge".into(), detail: d });
        }
        let head = s.prs.get(&n).map(|p| p.head_sha.clone()).unwrap_or_default();
        if head != expect_head {
            return Err(ForgeError::Failed { what: "merge".into(), detail: "Head branch was modified. Review and try the merge again.".into() });
        }
        s.merged.push((n, expect_head.to_string()));
        for k in std::iter::once(n).chain(s.indirect.get(&n).cloned().unwrap_or_default()) {
            if let Some(p) = s.prs.get_mut(&k) {
                p.state = "MERGED".into();
            }
        }
        if let (true, Some(o), Some(p)) = (s.land_on_merge, &s.origin, s.prs.get(&n)) {
            super::refresh_tests::git(o, &["update-ref", &format!("refs/heads/{}", p.base_ref), expect_head]);
        }
        if s.conflict_others_on_merge {
            for (k, p) in s.prs.iter_mut() {
                if *k != n && p.state == "OPEN" {
                    p.mergeable = "CONFLICTING".into();
                }
            }
        }
        if s.behind_others_on_merge {
            let heads: Vec<String> = s.prs.iter().filter(|(k, p)| **k != n && p.state == "OPEN").map(|(_, p)| p.head_sha.clone()).collect();
            for h in heads {
                *s.behind.entry(h).or_insert(0) += 1;
            }
        }
        Ok(())
    }
    fn comment(&self, n: u64, body: &str) -> Result<(), ForgeError> {
        self.st.borrow_mut().comments.push((n, body.to_string()));
        Ok(())
    }
    fn set_label(&self, n: u64, label: &str, on: bool) -> Result<(), ForgeError> {
        let mut s = self.st.borrow_mut();
        s.labels.push((n, label.to_string(), on));
        if let Some(p) = s.prs.get_mut(&n) {
            p.labels.retain(|l| l != label);
            if on {
                p.labels.push(label.to_string());
            }
        }
        Ok(())
    }
    fn open_bases(&self) -> Result<Vec<String>, ForgeError> {
        Ok(self.st.borrow().prs.values().filter(|p| p.state == "OPEN").map(|p| p.base_ref.clone()).collect())
    }
    fn merged_branches(&self, limit: usize) -> Result<Vec<(u64, String)>, ForgeError> {
        Ok(self.st.borrow().prs.values().filter(|p| p.state == "MERGED").map(|p| (p.number, p.head_ref.clone())).take(limit).collect())
    }
    fn behind_by(&self, _base_ref: &str, head_sha: &str) -> Result<u64, ForgeError> {
        let s = self.st.borrow();
        if let Some(d) = s.fail_compare.clone() {
            return Err(ForgeError::Failed { what: "compare the branch with its base".into(), detail: d });
        }
        Ok(s.behind.get(head_sha).copied().unwrap_or(0))
    }
    fn open_pr(&self, base: &str, head: &str, title: &str, body: &str) -> Result<u64, ForgeError> {
        let mut s = self.st.borrow_mut();
        s.opened.push((base.into(), head.into(), title.into(), body.into()));
        let n = 899 + s.opened.len() as u64;
        let head_sha = s.origin.as_ref().map(|o| super::refresh_tests::git(o, &["rev-parse", &format!("refs/heads/{head}")])).unwrap_or_default();
        let info = PrInfo { number: n, title: title.into(), state: "OPEN".into(), mergeable: "MERGEABLE".into(), head_sha, head_ref: head.into(), base_ref: base.into(), body: body.into(), ..PrInfo::default() };
        s.prs.insert(n, info);
        let checks = match super::rollup::parse_manifest(body) {
            Ok(m) if !s.red_when.is_empty() => {
                let red = s.red_when.iter().any(|set| set.iter().all(|k| m.prs.iter().any(|p| p.0 == *k)));
                vec![Check { name: "test".into(), bucket: "pass".into(), ..Default::default() }, Check { name: "ci-gate".into(), bucket: if red { "fail" } else { "pass" }.into(), ..Default::default() }]
            }
            _ => s.checks_on_open.clone(),
        };
        let checks = if s.ci_later {
            s.ci_running.insert(n, checks);
            vec![Check { name: "ci-gate".into(), bucket: "pending".into(), ..Default::default() }]
        } else {
            checks
        };
        s.checks.insert(n, checks);
        Ok(n)
    }
    fn close(&self, n: u64, comment: &str) -> Result<(), ForgeError> {
        let mut s = self.st.borrow_mut();
        s.closed.push((n, comment.to_string()));
        if let Some(p) = s.prs.get_mut(&n) {
            p.state = "CLOSED".into();
        }
        Ok(())
    }
    fn spec_files(&self, git_ref: &str) -> Result<Vec<String>, ForgeError> {
        let s = self.st.borrow();
        let mut out: Vec<String> = s
            .files
            .keys()
            .filter(|(r, p)| r == git_ref && p.starts_with("specs/") && p.ends_with(".md") && !p["specs/".len()..].contains('/'))
            .map(|(_, p)| p.clone())
            .collect();
        out.sort();
        out.dedup();
        Ok(out)
    }
    fn pr_comments(&self, n: u64) -> Result<Vec<String>, ForgeError> {
        Ok(self.st.borrow().comments.iter().filter(|(pr, _)| *pr == n).map(|(_, b)| b.clone()).collect())
    }
    fn is_ancestor(&self, ancestor: &str, head: &str) -> Result<bool, ForgeError> {
        Ok(ancestor == head || self.st.borrow().ancestors.contains(&(ancestor.to_string(), head.to_string())))
    }
    fn pr_file_stats(&self, n: u64) -> Result<Vec<(String, u64)>, ForgeError> {
        let s = self.st.borrow();
        if let Some(stats) = s.file_changes.get(&n) {
            return Ok(stats.clone());
        }
        if let Some(p) = s.prs.get(&n) {
            return Ok(vec![("src/lib.rs".into(), p.additions + p.deletions)]);
        }
        Ok(Vec::new())
    }
    fn compare_diff_lines(&self, base: &str, head: &str) -> Result<u64, ForgeError> {
        Ok(self.st.borrow().compare_changes.get(&(base.to_string(), head.to_string())).copied().unwrap_or(0))
    }
}
