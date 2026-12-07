//! The heavy-work register (spec 135 §19.4, slice A5-H1): `delphi forge heavy start|done`, kept in `<machine_dir>/heavy.json`
//! under a lock, so "who is building now" is a file every session on this machine reads, not a rumour.
//!
//! Coordination, never authority (§19.6): a refused `start` refuses only the session that asked, no field is read as approval,
//! and nothing here starts, stops, signals or renices a process. The session runs its heavy command itself and passes its PID
//! (no `heavy run` wrapper, OQ-A5-4). The announcement lines are printed for the session to relay; nothing is sent.

use crate::machine::{self, ProcInfo};
use crate::slice_claims::Out;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// `[forge] heavy_start_load`: refuse a `start` at a 5-minute load at or over it (agreed 2026-12-05 for this 8-core machine).
pub const DEFAULT_START_LOAD: f64 = 13.0;
/// `[forge] heavy_pause_load`: over it (1- and 5-minute load), a session holds new heavy starts and may pause its own build or
/// clippy between steps, never a running `cargo test` (its timed calls fail when stopped).
pub const DEFAULT_PAUSE_LOAD: f64 = 20.0;
pub const DEFAULT_EXPECT_MIN: u32 = 30;
pub const MAX_EXPECT_MIN: u32 = 240;
pub const WHAT_MAX: usize = 80;
/// The impact tiers of spec 135 §20.2 item 1, highest first: 1 a P0/P1 fix, 2 unblocks the operator, 3 unblocks another slice,
/// 4 fixes a measured problem, 5 new capability.
pub const TIERS: std::ops::RangeInclusive<u8> = 1..=5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// Agent text (§19.6): printed as such, never read as an instruction.
    pub what: String,
    pub by: String,
    pub pid: i32,
    pub pid_start: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    pub started: String,
    pub expect_min: u32,
    pub until: String,
    /// The impact tier the session gave its work (§20.5, agent text about its own work): shown and sorted by, never read to decide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct File {
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// The machine as the register sees it; a fake in tests (the load and the process table).
pub trait Machine {
    fn load(&self) -> Option<[f64; 3]>;
    fn proc_info(&self, pid: i32) -> Option<ProcInfo>;
    fn alive(&self, pid: i32, start: u64) -> bool;
    fn my_pid(&self) -> i32;
}

pub struct RealMachine;

impl Machine for RealMachine {
    fn load(&self) -> Option<[f64; 3]> {
        machine::loadavg()
    }
    fn proc_info(&self, pid: i32) -> Option<ProcInfo> {
        machine::proc_info(pid)
    }
    fn alive(&self, pid: i32, start: u64) -> bool {
        machine::pid_alive(pid, start)
    }
    fn my_pid(&self) -> i32 {
        std::process::id() as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub start: f64,
    pub pause: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds { start: DEFAULT_START_LOAD, pause: DEFAULT_PAUSE_LOAD }
    }
}

/// A threshold from config: a number from 1 to 1024; anything else keeps the default.
fn threshold(t: Option<&toml::Value>, default: f64) -> f64 {
    t.and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).filter(|x| (1.0..=1024.0).contains(x)).unwrap_or(default)
}

/// The thresholds of `[forge]` in a workspace config's text.
pub fn thresholds_from(config: &str) -> Thresholds {
    let Ok(doc) = config.parse::<toml::Table>() else { return Thresholds::default() };
    let f = doc.get("forge");
    Thresholds { start: threshold(f.and_then(|f| f.get("heavy_start_load")), DEFAULT_START_LOAD), pause: threshold(f.and_then(|f| f.get("heavy_pause_load")), DEFAULT_PAUSE_LOAD) }
}

/// The thresholds of the workspace that serves `repo` (else the default workspace), read from its `config.toml`; the defaults
/// when there is none.
pub fn thresholds(home: &Path, repo: &Path) -> Thresholds {
    use crate::home::Resolve;
    let default = || home.join("workspaces").join(crate::start::DEFAULT_WORKSPACE).join("config.toml").exists().then(|| crate::start::DEFAULT_WORKSPACE.to_string());
    let name = match crate::home::resolve_workspace(home, repo, None) {
        Resolve::Found(n) => Some(n),
        Resolve::NoneRegistered(_) | Resolve::NotInGitRepo => default(),
        Resolve::Ambiguous(_) | Resolve::NoSuchWorkspace(_) => None,
    };
    name.and_then(|n| std::fs::read_to_string(home.join("workspaces").join(n).join("config.toml")).ok()).map(|t| thresholds_from(&t)).unwrap_or_default()
}

fn file_path(dir: &Path) -> PathBuf {
    dir.join("heavy.json")
}

fn lock_path(dir: &Path) -> PathBuf {
    dir.join("heavy.lock")
}

/// A missing file is empty; a malformed one is an error and is never overwritten (§19.4 item 7).
fn load(dir: &Path) -> Result<File, String> {
    let p = file_path(dir);
    match std::fs::read(&p) {
        Ok(b) => serde_json::from_slice::<File>(&b).map_err(|e| format!("{} is not a heavy-work register ({}); fix or remove it by hand", p.display(), e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File { version: 1, entries: vec![] }),
        Err(e) => Err(format!("cannot read {}: {}", p.display(), e)),
    }
}

/// Run `f` on the register under the lock, saving it when anything changed. Stale entries are dropped before `f` runs, or
/// after it when `clear_after` (so `done` can still name its own finished entry). Returns `f`'s value and the notes, the
/// `cleared stale` lines among them.
fn with_register<T>(dir: &Path, now: i64, m: &dyn Machine, clear_after: bool, f: impl FnOnce(&mut File, &mut Vec<String>) -> Result<(T, bool), String>) -> Result<(T, Vec<String>), String> {
    machine::ensure_dir(dir)?;
    machine::with_lock(&lock_path(dir), || {
        let mut file = load(dir)?;
        let mut notes = Vec::new();
        let mut cleared = if clear_after { Vec::new() } else { clear_stale(&mut file, now, m) };
        notes.extend(cleared.iter().cloned());
        let (out, changed) = f(&mut file, &mut notes)?;
        if clear_after {
            cleared = clear_stale(&mut file, now, m);
            notes.extend(cleared.iter().cloned());
        }
        if changed || !cleared.is_empty() {
            file.version = 1;
            let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
            machine::write_private(&file_path(dir), &bytes)?;
        }
        Ok((out, notes))
    })
    .map_err(|e| format!("cannot lock {}: {}", lock_path(dir).display(), e))?
}

fn stale_why(e: &Entry, now: i64, m: &dyn Machine) -> Option<String> {
    if !m.alive(e.pid, e.pid_start) {
        Some(format!("pid {} not running", e.pid))
    } else if delphi_core::time::parse_rfc3339(&e.until).is_none_or(|u| u <= now) {
        Some("past its expected time".into())
    } else {
        None
    }
}

/// Drop entries whose process is gone (start time included) or whose `until` has passed (§19.4 item 6).
fn clear_stale(f: &mut File, now: i64, m: &dyn Machine) -> Vec<String> {
    let mut lines = Vec::new();
    f.entries.retain(|e| match stale_why(e, now, m) {
        Some(why) => {
            lines.push(format!("cleared stale heavy entry {} of {} ({})", e.id, e.by, why));
            false
        }
        None => true,
    });
    lines
}

/// The live entries, stale ones cleared (and the `cleared stale` lines), for `forge status` (§19.5 item 4).
pub fn live(dir: &Path, now: i64, m: &dyn Machine) -> Result<(Vec<Entry>, Vec<String>), String> {
    if !file_path(dir).exists() {
        return Ok((Vec::new(), Vec::new()));
    }
    with_register(dir, now, m, false, |f, _| Ok((f.entries.clone(), false)))
}

/// `what` as agent text: one line, no control characters, no backticks (it is printed fenced), at most 80 characters.
pub fn clean_what(s: &str) -> String {
    let flat: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control()).map(|c| if c == '`' { '\'' } else { c }).collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(WHAT_MAX).collect()
}

/// A holder: a branch, `[A-Za-z0-9._/-]{1,80}` (§16.2 item 5).
pub fn valid_holder(s: &str) -> bool {
    (1..=80).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._/-".contains(&b))
}

fn mins_since(started: &str, now: i64) -> i64 {
    delphi_core::time::parse_rfc3339(started).map(|s| ((now - s).max(0)) / 60).unwrap_or(0)
}

/// One entry for a person: `h_3fa0abcd · build/x · cargo test --workspace · pid 51022 · 12 min of ~25`.
pub fn describe(e: &Entry, now: i64) -> String {
    format!("{} · {} · {} · pid {} · {} min of ~{}", e.id, e.by, e.what, e.pid, mins_since(&e.started, now), e.expect_min)
}

fn new_id() -> String {
    use std::io::Read;
    let mut b = [0u8; 4];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ std::process::id() as u128;
        b.copy_from_slice(&n.to_le_bytes()[..4]);
    }
    format!("h_{}", b.iter().map(|x| format!("{:02x}", x)).collect::<String>())
}

/// The holder of this invocation: `--by`, else the branch at `--repo`, else `pid-<n>` for the nearest non-shell ancestor (the
/// same for a `start` and a `done` run from one session's shell).
pub fn holder(by: Option<&str>, branch: Option<&str>, m: &dyn Machine) -> Result<String, String> {
    if let Some(b) = by {
        return if valid_holder(b) { Ok(b.to_string()) } else { Err(format!("`{}` is not a holder: up to 80 letters, digits and ._/-", b)) };
    }
    if let Some(b) = branch.filter(|b| valid_holder(b)) {
        return Ok(b.to_string());
    }
    let info = |p: i32| m.proc_info(p);
    machine::nearest_non_shell_ancestor(m.my_pid(), &info).map(|(p, _)| format!("pid-{}", p)).ok_or_else(|| "no branch is checked out here and the session's process cannot be read: name the holder with --by".into())
}

pub struct StartReq<'a> {
    pub dir: &'a Path,
    pub what: &'a str,
    pub expect_min: u32,
    pub pid: Option<i32>,
    pub by: String,
    pub repo: Option<String>,
    pub force: bool,
    pub json: bool,
    pub thresholds: Thresholds,
    pub now: i64,
    /// `--tier`: 1 to 5 (§20.5); anything else is refused, exit 2, before the register is read.
    pub tier: Option<u8>,
}

fn fmt_time(s: i64) -> String {
    delphi_core::time::format_unix_millis(s, 0)
}

fn print(json: bool, entry: Option<&Entry>, announce: Option<&str>, notes: &[String]) -> (String, String) {
    let notes_text: String = notes.iter().map(|n| format!("{}\n", n)).collect();
    if json {
        (format!("{}\n", serde_json::to_string_pretty(&serde_json::json!({"entry": entry, "announce": announce})).unwrap_or_default()), notes_text)
    } else {
        (format!("{}{}", notes_text, announce.map(|a| format!("{}\n", a)).unwrap_or_default()), String::new())
    }
}

/// `forge heavy start` (§19.4 items 1 to 4).
pub fn start(r: &StartReq, m: &dyn Machine) -> Out {
    let what = clean_what(r.what);
    if what.is_empty() {
        return Out { code: 2, out: String::new(), err: "delphi forge heavy start: name the work (`<what>`, up to 80 characters)".into() };
    }
    if r.expect_min == 0 || r.expect_min > MAX_EXPECT_MIN {
        return Out { code: 2, out: String::new(), err: format!("delphi forge heavy start: --expect is at most {} min (4h)", MAX_EXPECT_MIN) };
    }
    if r.tier.is_some_and(|t| !TIERS.contains(&t)) {
        return Out { code: 2, out: String::new(), err: "delphi forge heavy start: --tier is 1 to 5 (spec 135 §20.2: 1 a P0/P1 fix ... 5 new capability)".into() };
    }
    // Whose PID (§19.4 item 2): the heavy process itself, or the session's own long-lived process.
    let (pid, pid_start) = match r.pid {
        Some(p) => match m.proc_info(p) {
            Some(i) => (p, i.start),
            None => return Out { code: 2, out: String::new(), err: format!("delphi forge heavy start: pid {} is not running", p) },
        },
        None => {
            let info = |p: i32| m.proc_info(p);
            match machine::nearest_non_shell_ancestor(m.my_pid(), &info) {
                Some(x) => x,
                None => return Out { code: 4, out: String::new(), err: "delphi forge heavy start: cannot read this session's process; pass --pid".into() },
            }
        }
    };
    let load5 = m.load().map(|l| l[1]);
    let res = with_register(r.dir, r.now, m, false, |f, notes| {
        if let Some(l) = load5.filter(|l| *l >= r.thresholds.start) {
            if !r.force {
                let mut why = format!(
                    "refused: the 5-minute load is {:.1}, at or over {} ([forge] heavy_start_load, the sessions' agreement); wait for it to fall rather than pass --force. This refuses only this session's record; it is advice made visible, not a permission.",
                    l, r.thresholds.start
                );
                if f.entries.is_empty() {
                    why.push_str("\nno heavy work is registered: the load is someone else's, or unregistered");
                } else {
                    why.push_str("\nlive heavy work:");
                    for e in &f.entries {
                        why.push_str(&format!("\n  {}", describe(e, r.now)));
                    }
                }
                return Ok((Err(why), false));
            }
            notes.push(format!("started over the load agreement (load {:.1} ≥ {})", l, r.thresholds.start));
            if l > r.thresholds.pause {
                notes.push(format!("the load is over {} ([forge] heavy_pause_load): the agreement is to hold new heavy starts; pause only your own build or clippy between steps, never a running cargo test", r.thresholds.pause));
            }
        }
        let e = Entry {
            id: new_id(),
            what: what.clone(),
            by: r.by.clone(),
            pid,
            pid_start,
            repo: r.repo.clone(),
            started: fmt_time(r.now),
            expect_min: r.expect_min,
            until: fmt_time(r.now + 2 * 60 * r.expect_min as i64),
            tier: r.tier,
        };
        f.entries.push(e.clone());
        Ok((Ok(e), true))
    });
    match res {
        Ok((Ok(e), notes)) => {
            let load = load5.map(|l| format!("{:.1}", l)).unwrap_or_else(|| "unknown".into());
            let announce = format!("starting heavy: {}, ~{} min (pid {}, load {})", e.what, e.expect_min, e.pid, load);
            let (out, err) = print(r.json, Some(&e), Some(&announce), &notes);
            Out { code: 0, out, err }
        }
        Ok((Err(why), notes)) => Out { code: 1, out: String::new(), err: format!("{}{}", notes.iter().map(|n| format!("{}\n", n)).collect::<String>(), why) },
        Err(e) => Out { code: 4, out: String::new(), err: format!("delphi forge heavy start: {}", e) },
    }
}

/// `forge heavy done [<id>]` (§19.4 item 5): removes the named entry, or the holder's newest, before stale entries are cleared,
/// so the usual pattern (`wait` for the heavy process, then `done`) still prints its `done heavy` line.
pub fn done(dir: &Path, id: Option<&str>, by: &str, json: bool, now: i64, m: &dyn Machine) -> Out {
    if !file_path(dir).exists() {
        let (out, err) = print(json, None, None, &["no heavy work registered; nothing to remove".to_string()]);
        return Out { code: 0, out, err };
    }
    let res = with_register(dir, now, m, true, |f, notes| {
        let pos = match id {
            Some(id) => f.entries.iter().position(|e| e.id == id),
            None => f.entries.iter().rposition(|e| e.by == by),
        };
        let Some(i) = pos else {
            notes.push(match id {
                Some(id) => format!("no heavy entry {}; nothing to remove", id),
                None => format!("no heavy entry of {}; nothing to remove", by),
            });
            return Ok((Ok(None), false));
        };
        let e = &f.entries[i];
        if e.by != by && stale_why(e, now, m).is_none() {
            return Ok((Err(format!("not yours: {} (a live entry of another holder; it clears itself when its process ends)", describe(e, now))), false));
        }
        Ok((Ok(Some(f.entries.remove(i))), true))
    });
    match res {
        Ok((Ok(e), notes)) => {
            let announce = e.as_ref().map(|e| format!("done heavy: {} ({} min)", e.what, mins_since(&e.started, now)));
            let (out, err) = print(json, e.as_ref(), announce.as_deref(), &notes);
            Out { code: 0, out, err }
        }
        Ok((Err(why), _)) => Out { code: 1, out: String::new(), err: why },
        Err(e) => Out { code: 4, out: String::new(), err: format!("delphi forge heavy done: {}", e) },
    }
}

#[cfg(test)]
#[path = "forge_heavy_tests.rs"]
pub(crate) mod tests;
