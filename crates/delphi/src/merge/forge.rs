//! The forge: GitHub, reached only through the `gh` command (spec 094 §3.2).
//!
//! `delphi merge` decides from facts it reads here, never from what a label or a caller claims. The trait exists so the whole
//! flow can be tested against a fake forge with no network. `Gh` is the one real implementation; every process it starts goes
//! through `Gh::run` (one `Command::new`, listed in `crates/delphi/tests/spawn_sites.toml` as class `git`).

use serde_json::Value;
use std::process::Command;

/// What `delphi merge` needs to know about a pull request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrInfo {
    pub number: u64,
    pub title: String,
    /// `OPEN`, `MERGED` or `CLOSED`.
    pub state: String,
    pub is_draft: bool,
    /// `MERGEABLE`, `CONFLICTING` or `UNKNOWN` (GitHub has not finished computing it).
    pub mergeable: String,
    pub head_sha: String,
    pub head_ref: String,
    pub base_ref: String,
    pub base_sha: String,
    pub labels: Vec<String>,
    pub additions: u64,
    pub deletions: u64,
    pub body: String,
    /// Every commit's full message on the pull request, for the `Implements-Spec:` trailer.
    pub commit_messages: Vec<String>,
    pub created_at: String,
    /// The head branch lives in another repository (a fork). `merge refresh` pushes only to this repository's branches.
    pub cross_repo: bool,
}

/// One check run on the head commit. `bucket` is `gh`'s own classification: `pass`, `fail`, `pending`, `skipping` or `cancel`.
/// `workflow`, `event` and `run` say which workflow run reported it (spec 094 §18): `gh pr checks` lists a job of an older run of
/// the same workflow beside the newest run's when the two have different names, so the flow keeps only the newest run's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Check {
    pub name: String,
    pub bucket: String,
    /// The workflow's name (`ci`); empty for a check that no GitHub Actions workflow reported.
    pub workflow: String,
    /// The event that started the run (`pull_request`, `push`).
    pub event: String,
    /// The Actions run id, read from the check's link (`/actions/runs/<id>/job/<id>`); `None` for any other kind of check.
    pub run: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    /// `gh` is not installed or could not be started.
    Missing(String),
    /// `gh` ran and said no.
    Failed { what: String, detail: String },
    /// `gh` answered with something this build cannot read.
    Parse(String),
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ForgeError::Missing(m) => write!(f, "cannot run `gh`: {m} (install the GitHub CLI and run `gh auth login`)"),
            ForgeError::Failed { what, detail } => write!(f, "`gh` could not {what}: {detail}"),
            ForgeError::Parse(m) => write!(f, "could not read what `gh` returned: {m}"),
        }
    }
}

impl std::error::Error for ForgeError {}

pub trait Forge {
    fn pr(&self, n: u64) -> Result<PrInfo, ForgeError>;
    /// Every path the pull request touches, including the old name of a renamed file.
    fn changed_paths(&self, n: u64) -> Result<Vec<String>, ForgeError>;
    /// Every check `gh pr checks` lists for the pull request, with the workflow run each came from. The list can hold jobs of
    /// an older run beside the newest run's (spec 094 §18); `check::current_checks` sorts them.
    fn checks(&self, n: u64) -> Result<Vec<Check>, ForgeError>;
    /// The head commit an Actions run ran on (`head_sha`), so a check from a run on another commit never counts (§18).
    fn run_head(&self, run: u64) -> Result<String, ForgeError>;
    /// A file's content at a branch or commit; `None` when it does not exist there.
    fn file_at(&self, git_ref: &str, path: &str) -> Result<Option<String>, ForgeError>;
    /// Open pull requests carrying `label`, oldest first.
    fn queued(&self, label: &str) -> Result<Vec<u64>, ForgeError>;
    /// Merge with a merge commit, and only if the head is still `expect_head` (GitHub refuses otherwise).
    fn merge(&self, n: u64, expect_head: &str) -> Result<(), ForgeError>;
    fn comment(&self, n: u64, body: &str) -> Result<(), ForgeError>;
    fn set_label(&self, n: u64, label: &str, on: bool) -> Result<(), ForgeError>;
    /// The base branch of every open pull request (cleanup keeps a remote branch another open pull request is based on).
    fn open_bases(&self) -> Result<Vec<String>, ForgeError>;
    /// `(number, head branch)` of the most recently merged pull requests, at most `limit`.
    fn merged_branches(&self, limit: usize) -> Result<Vec<(u64, String)>, ForgeError>;
    /// How many commits of the base branch's tip the head does not contain (the compare API's `behind_by`, spec 094 §11.3.1).
    /// Not `mergeStateStatus`: GitHub reports `BEHIND` there only when branch protection requires an up-to-date branch. A
    /// failed compare is an error, never a zero.
    fn behind_by(&self, base_ref: &str, head_sha: &str) -> Result<u64, ForgeError>;
    /// Open a pull request from `head` (a branch already pushed) into `base`; its number. Only `repair-base` calls it (§11.3.4).
    fn open_pr(&self, base: &str, head: &str, title: &str, body: &str) -> Result<u64, ForgeError>;
    /// Close a pull request with a comment. Only a rollup's merge calls it, for a constituent GitHub did not mark merged although
    /// its approved head is in the base (spec 094 §13.2 step 7, OD-17).
    fn close(&self, n: u64, comment: &str) -> Result<(), ForgeError>;
    /// Top-level `specs/*.md` files on `git_ref` (spec 094 §22.2).
    fn spec_files(&self, git_ref: &str) -> Result<Vec<String>, ForgeError>;
    /// Issue comments on pull request `n` (spec 094 §22.4 item 3).
    fn pr_comments(&self, n: u64) -> Result<Vec<String>, ForgeError>;
    /// Whether `ancestor` is an ancestor of `head` (spec 094 §22.4 item 3).
    fn is_ancestor(&self, ancestor: &str, head: &str) -> Result<bool, ForgeError>;
    /// `(path, changed_lines)` for each file changed by pull request `n` (spec 094 OQ-38-4).
    fn pr_file_stats(&self, n: u64) -> Result<Vec<(String, u64)>, ForgeError>;
    /// Total changed lines between `base` and `head` (spec 094 §22.6).
    fn compare_diff_lines(&self, base: &str, head: &str) -> Result<u64, ForgeError>;
}

/// The pull request number at the end of the URL `gh pr create` prints.
fn parse_created(out: &str) -> Result<u64, ForgeError> {
    out.trim().rsplit('/').next().and_then(|n| n.parse::<u64>().ok()).filter(|n| *n > 0).ok_or_else(|| ForgeError::Parse(format!("pr create: `{}` does not end in a pull request number", out.trim())))
}

/// The compare API path for `base...head`. Both ends must be plain refs (`url_safe`); anything else is refused, not escaped.
fn compare_path(base_ref: &str, head_sha: &str) -> Result<String, ForgeError> {
    if !url_safe(base_ref) || !url_safe(head_sha) {
        return Err(ForgeError::Failed { what: "compare the branch with its base".into(), detail: format!("`{base_ref}...{head_sha}` has characters that are not allowed in a ref here") });
    }
    Ok(format!("repos/{{owner}}/{{repo}}/compare/{base_ref}...{head_sha}"))
}

/// The `behind_by` number out of `gh api ... --jq .behind_by`. `null` or anything else is a parse error, never a zero.
fn parse_behind(out: &str) -> Result<u64, ForgeError> {
    out.trim().parse::<u64>().map_err(|_| ForgeError::Parse(format!("compare: `behind_by` is `{}`, not a count", out.trim())))
}

/// The `gh pr merge` arguments. Always `--merge` (a merge commit): a squash or a rebase would collapse or rewrite the pull
/// request's per-slice commits, and with them each slice's `Implements-Spec:` trailer and tracker update.
fn merge_args(n: u64, expect_head: &str) -> Vec<String> {
    ["pr", "merge", &n.to_string(), "--merge", "--match-head-commit", expect_head].iter().map(|s| s.to_string()).collect()
}

/// Characters allowed in a ref or a path that goes into an API URL. Anything else is refused, not escaped.
fn url_safe(s: &str) -> bool {
    !s.is_empty() && s.len() <= 300 && !s.contains("..") && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'))
}

/// `gh pr edit --add-label x` on a repository without that label says `'x' not found`.
fn label_missing(detail: &str) -> bool {
    detail.contains("not found")
}

/// The colour and description a label created by this command gets.
fn label_look(label: &str) -> (&'static str, &'static str) {
    match label {
        "merge-queue" => ("0E8A16", "Ready to merge; `delphi merge --all` and `--auto` take these (spec 094)"),
        "needs-human-review" => ("D93F0B", "Changes a gate: a person merges it at a terminal (spec 094)"),
        _ => ("EDEDED", "Created by delphi merge"),
    }
}

fn failed(what: &str, code: i32, stderr: &str) -> ForgeError {
    let detail = stderr.trim().to_string();
    ForgeError::Failed { what: what.to_string(), detail: if detail.is_empty() { format!("exit code {code}") } else { detail } }
}

/// Read what `gh pr checks <n> --json name,bucket,workflow,event,link` answered (spec 094 §16.2). Exit 0, 1 (a check failed) and 8 (checks pending)
/// carry JSON. A head with no checks at all prints nothing: `gh` 2.103 exits 1 and says "no checks reported on the '<branch>'
/// branch" on standard error (seen on 2026-11-23, read-only, on pull requests #1 to #3). That is an empty list, "no checks yet",
/// which no caller takes for green. Empty output with any other message is the error it is, never an empty list.
fn read_checks(code: i32, stdout: &str, stderr: &str) -> Result<Vec<Check>, ForgeError> {
    const WHAT: &str = "read the checks";
    if stdout.trim().is_empty() {
        if stderr.contains("no checks reported") || (code == 8 && stderr.trim().is_empty()) {
            return Ok(vec![]);
        }
        return Err(failed(WHAT, code, stderr));
    }
    if !matches!(code, 0 | 1 | 8) {
        return Err(failed(WHAT, code, stderr));
    }
    let v: Value = serde_json::from_str(stdout).map_err(|e| ForgeError::Parse(format!("checks: {e}")))?;
    let rows = v.as_array().ok_or_else(|| ForgeError::Parse("checks: not a list".into()))?;
    Ok(rows.iter().map(|c| Check { name: s(c, "name"), bucket: s(c, "bucket"), workflow: s(c, "workflow"), event: s(c, "event"), run: run_of(&s(c, "link")) }).collect())
}

/// The Actions run id in a check's link (`https://github.com/o/r/actions/runs/<id>/job/<id>`); `None` for a link of any other
/// shape (a status from another service, a check run of another app), which is then judged as it is, never grouped.
fn run_of(link: &str) -> Option<u64> {
    let rest = link.split("/actions/runs/").nth(1)?;
    let id = rest.split('/').next()?;
    id.parse::<u64>().ok().filter(|n| *n > 0)
}

/// The head commit out of `gh api .../actions/runs/<id> --jq .head_sha`: forty hexadecimal digits, or a parse error.
fn parse_head_sha(out: &str) -> Result<String, ForgeError> {
    let t = out.trim();
    if t.len() == 40 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(t.to_string())
    } else {
        Err(ForgeError::Parse(format!("run: `head_sha` is `{t}`, not a commit")))
    }
}

pub struct Gh;

impl Gh {
    /// Run `gh` with these arguments. `ok_codes` are exit codes that still carry a usable answer (`gh pr checks` exits 8 while
    /// checks are pending and 1 when one failed, and still prints its JSON).
    fn run(&self, what: &str, args: &[&str], ok_codes: &[i32]) -> Result<String, ForgeError> {
        let (code, stdout, stderr) = self.exec(args)?;
        if code == 0 || ok_codes.contains(&code) {
            return Ok(stdout);
        }
        Err(failed(what, code, &stderr))
    }

    /// Run `gh` and return its exit code, standard output and standard error, whatever the code.
    fn exec(&self, args: &[&str]) -> Result<(i32, String, String), ForgeError> {
        let out = Command::new("gh").args(args).stdin(std::process::Stdio::null()).output().map_err(|e| ForgeError::Missing(e.to_string()))?;
        Ok((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string()))
    }

    fn json(&self, what: &str, args: &[&str], ok_codes: &[i32]) -> Result<Value, ForgeError> {
        serde_json::from_str(&self.run(what, args, ok_codes)?).map_err(|e| ForgeError::Parse(format!("{what}: {e}")))
    }
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

impl Forge for Gh {
    fn pr(&self, n: u64) -> Result<PrInfo, ForgeError> {
        let num = n.to_string();
        let v = self.json(
            "read the pull request",
            &["pr", "view", &num, "--json", "number,title,state,isDraft,mergeable,headRefOid,headRefName,baseRefName,baseRefOid,labels,additions,deletions,body,commits,createdAt,isCrossRepository"],
            &[],
        )?;
        Ok(PrInfo {
            number: v["number"].as_u64().unwrap_or(n),
            title: s(&v, "title"),
            state: s(&v, "state"),
            is_draft: v["isDraft"].as_bool().unwrap_or(false),
            mergeable: s(&v, "mergeable"),
            head_sha: s(&v, "headRefOid"),
            head_ref: s(&v, "headRefName"),
            base_ref: s(&v, "baseRefName"),
            base_sha: s(&v, "baseRefOid"),
            labels: v["labels"].as_array().into_iter().flatten().map(|l| s(l, "name")).collect(),
            additions: v["additions"].as_u64().unwrap_or(0),
            deletions: v["deletions"].as_u64().unwrap_or(0),
            body: s(&v, "body"),
            commit_messages: v["commits"].as_array().into_iter().flatten().map(|c| format!("{}\n\n{}", s(c, "messageHeadline"), s(c, "messageBody"))).collect(),
            created_at: s(&v, "createdAt"),
            // Unknown is treated as a fork: refresh refuses rather than pushing somewhere it cannot see.
            cross_repo: v["isCrossRepository"].as_bool().unwrap_or(true),
        })
    }

    fn changed_paths(&self, n: u64) -> Result<Vec<String>, ForgeError> {
        let path = format!("repos/{{owner}}/{{repo}}/pulls/{n}/files");
        let out = self.run("list the changed files", &["api", &path, "--paginate", "--jq", ".[] | .filename, (.previous_filename // empty)"], &[])?;
        Ok(out.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
    }

    fn checks(&self, n: u64) -> Result<Vec<Check>, ForgeError> {
        let (code, out, err) = self.exec(&["pr", "checks", &n.to_string(), "--json", "name,bucket,workflow,event,link"])?;
        read_checks(code, &out, &err)
    }

    fn run_head(&self, run: u64) -> Result<String, ForgeError> {
        let path = format!("repos/{{owner}}/{{repo}}/actions/runs/{run}");
        parse_head_sha(&self.run("read a workflow run", &["api", &path, "--jq", ".head_sha"], &[])?)
    }

    fn file_at(&self, git_ref: &str, path: &str) -> Result<Option<String>, ForgeError> {
        if !url_safe(git_ref) || !url_safe(path) {
            return Err(ForgeError::Failed { what: "read a file".into(), detail: format!("`{git_ref}:{path}` has characters that are not allowed in a ref or path here") });
        }
        let url = format!("repos/{{owner}}/{{repo}}/contents/{path}?ref={git_ref}");
        match self.run("read a file", &["api", &url, "-H", "Accept: application/vnd.github.raw+json"], &[]) {
            Ok(text) => Ok(Some(text)),
            Err(ForgeError::Failed { detail, .. }) if detail.contains("404") || detail.contains("Not Found") => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn queued(&self, label: &str) -> Result<Vec<u64>, ForgeError> {
        let v = self.json("list queued pull requests", &["pr", "list", "--label", label, "--state", "open", "--limit", "100", "--json", "number,createdAt"], &[])?;
        let mut rows: Vec<(String, u64)> = v.as_array().into_iter().flatten().filter_map(|p| Some((s(p, "createdAt"), p["number"].as_u64()?))).collect();
        rows.sort();
        Ok(rows.into_iter().map(|(_, n)| n).collect())
    }

    fn merge(&self, n: u64, expect_head: &str) -> Result<(), ForgeError> {
        let args = merge_args(n, expect_head);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run("merge", &args, &[]).map(|_| ())
    }

    fn comment(&self, n: u64, body: &str) -> Result<(), ForgeError> {
        self.run("comment", &["pr", "comment", &n.to_string(), "--body", body], &[]).map(|_| ())
    }

    fn set_label(&self, n: u64, label: &str, on: bool) -> Result<(), ForgeError> {
        let flag = if on { "--add-label" } else { "--remove-label" };
        let args = ["pr", "edit", &n.to_string(), flag, label];
        match self.run("change a label", &args, &[]) {
            // A repository that has never used the label does not have it yet: create it once and try again. Only when adding;
            // removing a label that does not exist is already the wanted state, but `gh` calls it an error, so say nothing.
            Err(ForgeError::Failed { detail, .. }) if on && label_missing(&detail) => {
                let (color, about) = label_look(label);
                self.run("create a label", &["label", "create", label, "--color", color, "--description", about], &[])?;
                self.run("change a label", &args, &[]).map(|_| ())
            }
            Err(ForgeError::Failed { detail, .. }) if !on && label_missing(&detail) => Ok(()),
            other => other.map(|_| ()),
        }
    }

    fn open_bases(&self) -> Result<Vec<String>, ForgeError> {
        let v = self.json("list open pull requests", &["pr", "list", "--state", "open", "--limit", "200", "--json", "baseRefName"], &[])?;
        Ok(v.as_array().into_iter().flatten().map(|p| s(p, "baseRefName")).collect())
    }

    fn merged_branches(&self, limit: usize) -> Result<Vec<(u64, String)>, ForgeError> {
        let lim = limit.to_string();
        let v = self.json("list merged pull requests", &["pr", "list", "--state", "merged", "--limit", &lim, "--json", "number,headRefName"], &[])?;
        Ok(v.as_array().into_iter().flatten().filter_map(|p| Some((p["number"].as_u64()?, s(p, "headRefName")))).collect())
    }

    fn behind_by(&self, base_ref: &str, head_sha: &str) -> Result<u64, ForgeError> {
        let path = compare_path(base_ref, head_sha)?;
        parse_behind(&self.run("compare the branch with its base", &["api", &path, "--jq", ".behind_by"], &[])?)
    }

    fn open_pr(&self, base: &str, head: &str, title: &str, body: &str) -> Result<u64, ForgeError> {
        if !url_safe(base) || !url_safe(head) || base.starts_with('-') || head.starts_with('-') {
            return Err(ForgeError::Failed { what: "open a pull request".into(), detail: format!("`{head}` into `{base}` has characters that are not allowed in a ref here") });
        }
        parse_created(&self.run("open a pull request", &["pr", "create", "--base", base, "--head", head, "--title", title, "--body", body], &[])?)
    }

    fn close(&self, n: u64, comment: &str) -> Result<(), ForgeError> {
        self.run("close a pull request", &["pr", "close", &n.to_string(), "--comment", comment], &[]).map(|_| ())
    }

    fn spec_files(&self, git_ref: &str) -> Result<Vec<String>, ForgeError> {
        if !url_safe(git_ref) {
            return Err(ForgeError::Failed { what: "list specs".into(), detail: format!("`{git_ref}` has characters that are not allowed in a ref here") });
        }
        let url = format!("repos/{{owner}}/{{repo}}/contents/specs?ref={git_ref}");
        let out = self.run("list specs", &["api", &url, "--jq", ".[] | select(.type == \"file\") | .path"], &[])?;
        Ok(out.lines().map(str::trim).filter(|l| l.ends_with(".md")).map(String::from).collect())
    }

    fn pr_comments(&self, n: u64) -> Result<Vec<String>, ForgeError> {
        let v = self.json("read pull request comments", &["pr", "view", &n.to_string(), "--json", "comments"], &[])?;
        Ok(v["comments"].as_array().into_iter().flatten().map(|c| s(c, "body")).collect())
    }

    fn is_ancestor(&self, ancestor: &str, head: &str) -> Result<bool, ForgeError> {
        if ancestor == head {
            return Ok(true);
        }
        let path = compare_path(ancestor, head)?;
        match self.run("check commit ancestry", &["api", &path, "--jq", ".status"], &[]) {
            Ok(status) => Ok(matches!(status.trim(), "ahead" | "identical")),
            Err(ForgeError::Failed { detail, .. }) if detail.contains("404") || detail.contains("Not Found") => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn pr_file_stats(&self, n: u64) -> Result<Vec<(String, u64)>, ForgeError> {
        let path = format!("repos/{{owner}}/{{repo}}/pulls/{n}/files");
        let out = self.run("read pull request diff stats", &["api", &path, "--paginate", "--jq", ".[] | [.filename, (.changes | tostring)] | @tsv"], &[])?;
        let mut stats = Vec::new();
        for line in out.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some((file, ch)) = line.split_once('\t') {
                let changes = ch.trim().parse::<u64>().unwrap_or(0);
                stats.push((file.to_string(), changes));
            }
        }
        Ok(stats)
    }

    fn compare_diff_lines(&self, base: &str, head: &str) -> Result<u64, ForgeError> {
        if base == head {
            return Ok(0);
        }
        let path = compare_path(base, head)?;
        let out = self.run("compare diff size", &["api", &path, "--jq", "[.files[]?.changes // 0] | add // 0"], &[])?;
        Ok(out.trim().parse::<u64>().unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn merges_are_always_merge_commits_so_per_slice_commits_survive() {
        let a = super::merge_args(7, "abc");
        assert!(a.contains(&"--merge".to_string()) && !a.iter().any(|x| x == "--squash" || x == "--rebase"), "{a:?}");
        assert!(a.windows(2).any(|w| w[0] == "--match-head-commit" && w[1] == "abc"));
    }

    use super::*;

    #[test]
    fn a_missing_label_is_recognised_and_the_two_labels_get_their_own_look() {
        assert!(label_missing("could not add label: 'merge-queue' not found"));
        assert!(!label_missing("HTTP 401: Bad credentials"));
        assert_eq!(label_look("merge-queue").0, "0E8A16");
        assert_eq!(label_look("needs-human-review").0, "D93F0B");
        assert_eq!(label_look("anything-else").0, "EDEDED");
    }

    #[test]
    fn only_plain_refs_and_paths_reach_a_url() {
        assert!(url_safe("main") && url_safe("worktree-spec-094/x") && url_safe("specs/094-core-repo-merge-flow.md"));
        for bad in ["", "a..b", "a b", "a?b=c", "a#b", "a%2e", "$(x)", "a;b", "\u{0}"] {
            assert!(!url_safe(bad), "{bad:?}");
        }
        assert!(!url_safe(&"a".repeat(301)));
    }

    #[test]
    fn the_compare_is_read_as_a_count_and_anything_else_is_an_error_not_a_zero() {
        assert_eq!(compare_path("main", "abc123").unwrap(), "repos/{owner}/{repo}/compare/main...abc123");
        assert!(compare_path("main?x=1", "abc").is_err() && compare_path("main", "a b").is_err());
        assert!(matches!(Gh.behind_by("ma in", "abc"), Err(ForgeError::Failed { .. })), "refused before running anything");
        assert_eq!(parse_behind("3\n").unwrap(), 3);
        assert_eq!(parse_behind("0").unwrap(), 0);
        for bad in ["", "null", "-1", "two"] {
            assert!(matches!(parse_behind(bad), Err(ForgeError::Parse(_))), "{bad:?}");
        }
    }

    #[test]
    fn a_created_pull_request_is_read_from_its_url_and_an_unsafe_branch_is_refused_first() {
        assert_eq!(parse_created("https://github.com/o/r/pull/812\n").unwrap(), 812);
        assert!(parse_created("").is_err() && parse_created("https://github.com/o/r/pull/x").is_err());
        assert!(matches!(Gh.open_pr("main", "-x", "t", "b"), Err(ForgeError::Failed { .. })), "refused before running anything");
    }

    #[test]
    fn no_checks_on_a_head_is_an_empty_list_and_any_other_empty_answer_is_an_error() {
        // What `gh` 2.103 does on a head with no checks (2026-11-23): exit 1, nothing on stdout, this on stderr.
        assert_eq!(read_checks(1, "", "no checks reported on the 'spec-094-x' branch\n").unwrap(), vec![]);
        assert_eq!(read_checks(8, "", "").unwrap(), vec![]);
        assert_eq!(read_checks(0, "[]\n", "").unwrap(), vec![]);
        let one = read_checks(8, "[{\"name\":\"ci-gate\",\"bucket\":\"pending\"}]", "").unwrap();
        assert_eq!(one, vec![Check { name: "ci-gate".into(), bucket: "pending".into(), ..Default::default() }]);
        assert_eq!(read_checks(1, "[{\"name\":\"t\",\"bucket\":\"fail\"}]", "").unwrap()[0].bucket, "fail");
        for (code, err) in [(1, "HTTP 401: Bad credentials"), (1, "no pull requests found for branch \"x\""), (1, ""), (4, "auth")] {
            assert!(matches!(read_checks(code, "", err), Err(ForgeError::Failed { .. })), "{code} {err:?}");
        }
        assert!(matches!(read_checks(2, "[]", "boom"), Err(ForgeError::Failed { .. })));
        assert!(matches!(read_checks(0, "{\"x\":1}", ""), Err(ForgeError::Parse(_))));
        assert!(matches!(read_checks(0, "[{", ""), Err(ForgeError::Parse(_))));
    }

    #[test]
    fn a_check_carries_its_workflow_and_run_and_a_link_that_is_not_an_actions_run_has_none() {
        // The shape `gh` 2.103 printed for #909 on 2026-11-24 (trimmed).
        let out = r#"[{"bucket":"pass","event":"pull_request","link":"https://github.com/o/r/actions/runs/45431007078/job/138599297659","name":"ci-gate","state":"SUCCESS","workflow":"ci"},
                     {"bucket":"cancel","event":"pull_request","link":"https://github.com/o/r/actions/runs/45430975730/job/138576001514","name":"macos tests","state":"CANCELLED","workflow":"ci"},
                     {"bucket":"pass","event":"","link":"https://example.com/status/1","name":"external","state":"SUCCESS","workflow":""}]"#;
        let c = read_checks(0, out, "").unwrap();
        assert_eq!((c[0].workflow.as_str(), c[0].event.as_str(), c[0].run), ("ci", "pull_request", Some(45431007078)));
        assert_eq!(c[1].run, Some(45430975730));
        assert_eq!(c[2].run, None);
        assert_eq!(run_of("https://github.com/o/r/runs/12"), None, "a check run of another app is not an Actions run");
        assert_eq!(run_of("https://github.com/o/r/actions/runs/x/job/1"), None);
        assert_eq!(parse_head_sha("80d98f483fafb87bb8cf9e4cea0b7acf76ac3463\n").unwrap(), "80d98f483fafb87bb8cf9e4cea0b7acf76ac3463");
        for bad in ["", "null", "80d98f48", "zzd98f483fafb87bb8cf9e4cea0b7acf76ac3463"] {
            assert!(matches!(parse_head_sha(bad), Err(ForgeError::Parse(_))), "{bad:?}");
        }
    }

    #[test]
    fn file_at_refuses_an_unsafe_ref_before_running_anything() {
        let r = Gh.file_at("main?x=1", "specs/094.md");
        assert!(matches!(r, Err(ForgeError::Failed { .. })), "{r:?}");
    }
}
