//! The stop check for builders (spec 135 §16.4, amendment 135-A2, T2): `delphi mcp --hook subagent-stop --host claude-code`, run
//! at Claude Code's `SubagentStop`.
//!
//! It checks a stopping subagent only when it is the release's builder worker (`delphi:builder`, or its name before 106 §13 A6) or
//! its folder is a checkout whose branch holds a live claim on this machine (OD-14). A main session's `Stop` is never checked
//! (OD-13). For the branch's claimed slices it asks what `forge finish` asks: the slice's tracker file past `not-built` and
//! `approved`, a commit since `origin/main` carrying the spec's `Implements-Spec` trailer, and a gate receipt of the `full` or
//! `docs` tier for `HEAD` (§16.5, OD-16). When something is missing it refuses the stop once, with fixed words and validated
//! identifiers, and records the refusal in `local/host-sessions/<tool>-<agent id>.stop`. The next stop of that subagent always
//! goes through, as does any stop whose input says a stop hook is already active; the stop allowed after a refusal, with
//! something still missing, is one row of `$DELPHI_HOME/forge/stops.jsonl`, with the subagent's `Blocked:` line as agent text.
//!
//! It fails open: bad input, no checkout, no claim and no builder, an unreadable file, a `git` that does not answer (the hook's
//! 2 s deadline), either switch off: nothing is printed and the stop goes on. It is a confirmation, not a boundary (the parity
//! posture of `specs/137`): no gate, merge or check reads a receipt, a marker or `stops.jsonl`. `git` runs through the
//! finisher's one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`), so `spawn_sites.toml` is unchanged.

use crate::finisher_gates::{GateCmd, Runner};
use crate::slice_claims::{self, Out};
use crate::tracker;
use delphi_engine::host_hooks::{self, Input};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The most of a subagent's transcript read for its last message.
const TRANSCRIPT_TAIL: u64 = 256 * 1024;
/// The longest `Blocked:` reason kept.
const MAX_REASON: usize = 200;
/// The newest rows `forge stops` prints.
const SHOWN_ROWS: usize = 50;

/// One thing a slice still lacks: a fixed key for the record and the words of the refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub key: &'static str,
    pub text: String,
}

/// A row of `stops.jsonl`: a stop allowed after a refusal with something still missing. `reason` is agent text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopRow {
    pub at: String,
    pub repo: String,
    pub branch: String,
    pub spec: Option<String>,
    pub slice: Option<String>,
    pub agent_id: String,
    pub missing: Vec<String>,
    pub reason: Option<String>,
}

/// `[forge] stop_check` in the workspace's `config.toml`: on unless it is `false`. A config that cannot be read, or a value that is
/// not a boolean, is off: the check fails open.
pub fn switch_on(ws_dir: &Path) -> bool {
    let text = match std::fs::read_to_string(ws_dir.join("config.toml")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let Ok(doc) = text.parse::<toml::Table>() else { return false };
    match doc.get("forge").map(|f| f.get("stop_check")) {
        None | Some(None) => true,
        Some(Some(v)) => v.as_bool().unwrap_or(false),
    }
}

/// A spec stem a claim may name in a refusal: a spec number, then lowercase letters, digits and `-`.
fn valid_stem(s: &str) -> bool {
    (5..=200).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && tracker::spec_number(s).is_some()
}

/// The claimed slices of the branch at `top`, each `(spec stem, slice)`, validated; a claim that does not validate is left out.
fn claimed(top: &Path, home: &Path, now: i64) -> Vec<(String, String)> {
    slice_claims::claims_of_branch(top, home, now).into_iter().filter(|c| valid_stem(&c.spec) && tracker::valid_slice_id(&c.slice)).map(|c| (c.spec, c.slice)).collect()
}

fn git(args: &[&str]) -> GateCmd {
    GateCmd { program: "git".into(), args: args.iter().map(|s| s.to_string()).collect(), env: Vec::new() }
}

/// The tracker file of a slice (§14.10), when it is not past `not-built` and `approved`: what to say of it.
fn tracker_gap(top: &Path, stem: &str, slice: &str) -> Option<String> {
    let num = tracker::spec_number(stem)?;
    let rel = format!("{}/{}/{}.md", tracker::DIR, num, slice);
    let state = match std::fs::read_to_string(top.join(&rel)) {
        Err(_) => "missing".to_string(),
        Ok(text) => match tracker::parse_slice_file(&rel, &text) {
            Err(_) => "not a valid tracker file".to_string(),
            Ok(f) if matches!(f.state.as_str(), "not-built" | "approved") => format!("state is {}", f.state),
            Ok(_) => return None,
        },
    };
    Some(format!("the tracker file {} ({})", rel, state))
}

/// What the branch at `top` still lacks for `claims` (or, with none, for a builder: the trailer and the gates). `None` when git
/// does not answer: the check then fails open. The second value is `HEAD`.
pub fn missing(home: &Path, top: &Path, repo_id: &str, branch: &str, claims: &[(String, String)], runner: &mut dyn Runner) -> Option<(Vec<Missing>, String)> {
    let head = runner.run(top, &git(&["rev-parse", "HEAD"]));
    let sha = head.output.lines().map(str::trim).find(|l| (l.len() == 40 || l.len() == 64) && l.bytes().all(|b| b.is_ascii_hexdigit()))?.to_string();
    if !(head.started && head.ok) {
        return None;
    }
    let log = runner.run(top, &git(&["log", "--format=%B", "origin/main..HEAD"]));
    if !(log.started && log.ok) {
        return None;
    }
    let trailers: Vec<&str> = log.output.lines().map(str::trim).filter_map(|l| l.strip_prefix("Implements-Spec:")).map(str::trim).collect();
    let mut out = Vec::new();
    for (stem, slice) in claims {
        if let Some(t) = tracker_gap(top, stem, slice) {
            out.push(Missing { key: "tracker", text: t });
        }
    }
    let mut stems: Vec<&str> = claims.iter().map(|(s, _)| s.as_str()).collect();
    stems.sort_unstable();
    stems.dedup();
    for stem in &stems {
        let want = format!("specs/{}.md", stem);
        if !trailers.contains(&want.as_str()) {
            out.push(Missing { key: "trailer", text: format!("a commit with Implements-Spec: {}", want) });
        }
    }
    if claims.is_empty() && !trailers.iter().any(|t| t.starts_with("specs/")) {
        out.push(Missing { key: "trailer", text: "a commit with an Implements-Spec trailer".into() });
    }
    if !crate::finisher_gates::read_receipt(home, repo_id, branch).is_some_and(|r| r.counts_for(&sha)) {
        out.push(Missing { key: "gates", text: format!("a passing gate receipt for HEAD {} (run delphi forge finish --gates)", &sha[..7]) });
    }
    if claims.is_empty() {
        out.push(Missing { key: "claim", text: "no live claim: run delphi forge claim <spec> <slice>".into() });
    }
    Some((out, sha))
}

/// The refusal (§16.4 item 3): fixed words and validated identifiers only.
pub fn refusal(claims: &[(String, String)], missing: &[Missing]) -> String {
    let what = if claims.is_empty() {
        "the work on this branch".to_string()
    } else {
        claims.iter().map(|(stem, slice)| format!("{} {}", tracker::spec_number(stem).unwrap_or_default(), slice)).collect::<Vec<_>>().join(", ")
    };
    let verb = if claims.len() > 1 { "are" } else { "is" };
    let items = missing.iter().map(|m| m.text.as_str()).collect::<Vec<_>>().join("; ");
    format!("Delphi forge: {what} {verb} not finished. Missing: {items}. Finish these and stop again. If you cannot, stop again with one line starting \"Blocked:\" that says why; that stop is not refused. This check approves nothing and is not a permission.")
}

/// The first line of `text` that starts with `Blocked:`, flattened to one line of printable characters and cut to 200.
pub fn blocked_line(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim_start).find(|l| l.starts_with("Blocked:"))?;
    let flat: String = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    Some(flat.chars().take(MAX_REASON).collect())
}

/// The text of the last assistant message in a Claude Code transcript's last 256 KiB.
fn last_assistant_text(tail: &str) -> Option<String> {
    for line in tail.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if v["type"] != "assistant" {
            continue;
        }
        let c = &v["message"]["content"];
        let text = match c {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(items) => items.iter().filter(|i| i["type"] == "text").filter_map(|i| i["text"].as_str()).collect::<Vec<_>>().join("\n"),
            _ => String::new(),
        };
        if !text.trim().is_empty() {
            return Some(text);
        }
    }
    None
}

/// A subagent transcript the hook may read: a regular `.jsonl` file of this user, not a symlink, inside the host's transcript root.
fn read_transcript_tail(path: &Path, root: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(path).ok()?;
    // SAFETY: geteuid has no preconditions.
    if m.file_type().is_symlink() || !m.is_file() || m.uid() != unsafe { libc::geteuid() } || path.extension().is_none_or(|x| x != "jsonl") {
        return None;
    }
    let canon = std::fs::canonicalize(path).ok()?;
    if !canon.starts_with(std::fs::canonicalize(root).ok()?) {
        return None;
    }
    let mut f = std::fs::File::open(&canon).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TRANSCRIPT_TAIL))).ok()?;
    let mut buf = Vec::new();
    f.take(TRANSCRIPT_TAIL).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// The subagent's `Blocked:` line (§16.4 item 4): from the hook input's `last_assistant_message`, else from the subagent's
/// transcript (`agent_transcript_path`, inside `root`).
pub fn reason(input: &Input, root: Option<&Path>) -> Option<String> {
    if let Some(r) = input.last_assistant_message.as_deref().and_then(blocked_line) {
        return Some(r);
    }
    let tail = read_transcript_tail(input.agent_transcript_path.as_deref()?, root?)?;
    blocked_line(&last_assistant_text(&tail)?)
}

/// The marker of one subagent's refusal: `refused`, then `settled` once its next stop went through.
fn marker_path(ws_dir: &Path, tool: &str, id: &str) -> PathBuf {
    host_hooks::sessions_dir(ws_dir).join(format!("{tool}-{id}.stop"))
}

fn read_marker(p: &Path) -> Option<String> {
    let m = std::fs::symlink_metadata(p).ok()?;
    (m.is_file() && m.len() <= 64).then(|| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())).flatten()
}

fn write_private(p: &Path, bytes: &[u8]) -> bool {
    let Some(dir) = p.parent() else { return false };
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) || std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    if delphi_core::lock::write_atomic(p, bytes).is_err() {
        return false;
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).is_ok()
}

/// `$DELPHI_HOME/forge/stops.jsonl`.
pub fn stops_path(home: &Path) -> PathBuf {
    slice_claims::dir(home).join("stops.jsonl")
}

fn append_row(home: &Path, row: &StopRow) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let p = stops_path(home);
    if std::fs::create_dir_all(slice_claims::dir(home)).is_err() {
        return;
    }
    let Ok(line) = serde_json::to_string(row) else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&p) {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// What the hook answers for a Claude Code subagent that stops: Claude Code's block, or `None` to let it stop (§16.4). `cwd` is the
/// subagent's folder; `root` is the host's transcript root, for the `Blocked:` line. Claude Code is the one host asked.
pub fn check(home: &Path, ws_dir: &Path, input: &Input, cwd: &Path, root: Option<&Path>, runner: &mut dyn Runner, now: i64) -> Option<String> {
    if !switch_on(ws_dir) {
        return None;
    }
    let id = host_hooks::session_id(input.agent_id.as_deref()?)?;
    let tool = "claude-code";
    let marker = marker_path(ws_dir, tool, id);
    let state = read_marker(&marker);
    if state.as_deref() == Some("settled") {
        return None;
    }
    let refused = state.as_deref() == Some("refused");
    // A stop hook already active and no refusal of ours: let it stop, record nothing (§16.4 item 4).
    if !refused && input.stop_hook_active == Some(true) {
        return None;
    }
    let builder = input.agent_type.as_deref().and_then(host_hooks::worker_role) == Some("builder");
    let facts = slice_claims::git_facts(cwd).ok()?;
    let branch = facts.branch.clone().filter(|b| crate::finisher_gates::receipt_branch(b))?;
    let repo_id = facts.common.display().to_string();
    let claims = claimed(&facts.top, home, now);
    if claims.is_empty() && !builder {
        return None;
    }
    let (gaps, _head) = missing(home, &facts.top, &repo_id, &branch, &claims, runner)?;
    if refused {
        // The stop after a refusal always goes through; with something still missing it is recorded.
        if !gaps.is_empty() {
            let (spec, slice) = claims.first().map(|(a, b)| (Some(a.clone()), Some(b.clone()))).unwrap_or((None, None));
            let mut keys: Vec<String> = gaps.iter().map(|m| m.key.to_string()).collect();
            keys.dedup();
            let row = StopRow { at: delphi_core::time::format_unix_millis(now, 0), repo: repo_id, branch, spec, slice, agent_id: id.to_string(), missing: keys, reason: reason(input, root) };
            append_row(home, &row);
        }
        write_private(&marker, b"settled\n");
        return None;
    }
    if gaps.is_empty() {
        return None;
    }
    // Refuse only when the refusal is on record, so the next stop is sure to go through.
    if !write_private(&marker, b"refused\n") {
        return None;
    }
    Some(serde_json::json!({"decision": "block", "reason": refusal(&claims, &gaps)}).to_string())
}

/// `delphi forge stops [--all] [--json]`: the stops allowed after a refusal, for this repository (or every one), newest last.
pub fn list(repo: &Path, home: &Path, all: bool, json: bool) -> Out {
    let repo_id = slice_claims::git_facts(repo).ok().map(|f| f.common.display().to_string());
    let text = std::fs::read_to_string(stops_path(home)).unwrap_or_default();
    let rows: Vec<StopRow> = text.lines().filter_map(|l| serde_json::from_str::<StopRow>(l).ok()).filter(|r| all || Some(&r.repo) == repo_id.as_ref()).collect();
    let rows = &rows[rows.len().saturating_sub(SHOWN_ROWS)..];
    if json {
        return Out { code: 0, out: format!("{}\n", serde_json::to_string_pretty(rows).unwrap_or_else(|_| "[]".into())), err: String::new() };
    }
    if rows.is_empty() {
        return Out { code: 0, out: "no unfinished stops recorded\n".into(), err: String::new() };
    }
    let nonce = host_hooks::nonce();
    let mut out = String::new();
    for r in rows {
        let slice = match (&r.spec, &r.slice) {
            (Some(s), Some(sl)) => format!("{} {}", tracker::spec_number(s).unwrap_or_else(|| s.clone()), sl),
            _ => "no claim".into(),
        };
        out.push_str(&format!("{}  {}  {}  agent {}  missing: {}\n", r.at, slice, r.branch, r.agent_id, r.missing.join(", ")));
        match &r.reason {
            Some(reason) => {
                out.push_str("  agent text (unverified):\n");
                for l in host_hooks::fenced(&nonce, &[host_hooks::flatten(reason, MAX_REASON, &nonce)]) {
                    out.push_str(&format!("  {l}\n"));
                }
            }
            None => out.push_str("  no Blocked: line\n"),
        }
    }
    Out { code: 0, out, err: String::new() }
}

#[cfg(test)]
#[path = "stop_check_tests.rs"]
mod tests;
