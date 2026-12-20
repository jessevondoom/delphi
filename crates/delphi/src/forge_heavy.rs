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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    /// A build slot (§23.2.3 item 1); absent on a plain `heavy start` entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<bool>,
    /// The session root (or finisher) that holds the entry (§23.2.3 item 3); absent on a §19.4 anchor entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<crate::forge_slots::Owner>,
    /// The finisher's running child, for display only (§23.2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<crate::forge_slots::Child>,
    /// Build processes reads attributed to this entry's root, remembered while they live (§23.2.3 item 4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<crate::forge_slots::Seen>,
    /// Written by A9-L1 and later on every entry it records; an entry without it is an older writer's (§23.2.3 item 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admitted: Option<bool>,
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
    /// The same-user process table at one moment (§23.2.3 item 4). An error when it cannot be read whole: a read then commits
    /// nothing and exits 4. The default (fakes that predate the slots) is an empty table.
    fn snapshot(&self) -> Result<machine::Snapshot, String> {
        Ok(machine::Snapshot::default())
    }
    /// The daemons of this home, as their presence records give them: PID and start time in Unix seconds.
    fn daemons(&self) -> Vec<(i32, i64)> {
        Vec::new()
    }
}

pub struct RealMachine;

/// The real machine with the daemons of one home (`<home>/run/*.json`, `delphi_core::presence`).
pub struct HostMachine {
    pub home: PathBuf,
}

impl Machine for HostMachine {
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
    fn snapshot(&self) -> Result<machine::Snapshot, String> {
        machine::snapshot()
    }
    fn daemons(&self) -> Vec<(i32, i64)> {
        let Ok(dir) = std::fs::read_dir(self.home.join("run")) else { return Vec::new() };
        dir.flatten()
            .filter(|d| d.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|d| delphi_core::presence::read(&d.path()))
            .filter_map(|p| delphi_core::time::parse_rfc3339(&p.started).map(|s| (p.pid as i32, s)))
            .collect()
    }
}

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
    fn snapshot(&self) -> Result<machine::Snapshot, String> {
        machine::snapshot()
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
    config_text(home, repo).map(|t| thresholds_from(&t)).unwrap_or_default()
}

/// The text of the workspace config that serves `repo` (else the default workspace's), when there is one.
pub fn config_text(home: &Path, repo: &Path) -> Option<String> {
    use crate::home::Resolve;
    let default = || home.join("workspaces").join(crate::start::DEFAULT_WORKSPACE).join("config.toml").exists().then(|| crate::start::DEFAULT_WORKSPACE.to_string());
    let name = match crate::home::resolve_workspace(home, repo, None) {
        Resolve::Found(n) => Some(n),
        Resolve::NoneRegistered(_) | Resolve::NotInGitRepo => default(),
        Resolve::Ambiguous(_) | Resolve::NoSuchWorkspace(_) => None,
    };
    name.and_then(|n| std::fs::read_to_string(home.join("workspaces").join(n).join("config.toml")).ok())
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

thread_local! {
    /// How deep this thread is inside [`with_register`]'s lock, and how many times it has asked for that lock (a spy for the
    /// tests of spec 135 §25.4 AC-A11-3).
    static REGISTER_LOCK: std::cell::Cell<(u32, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// True while this thread holds (or waits for) the register lock: the legacy report asserts it is false (§25.2 item 4).
pub(crate) fn register_lock_held() -> bool {
    REGISTER_LOCK.with(|c| c.get().0 > 0)
}

/// How many times this thread has asked for the register lock.
#[cfg(test)]
pub(crate) fn register_lock_asks() -> u64 {
    REGISTER_LOCK.with(|c| c.get().1)
}

struct LockDepth;

impl LockDepth {
    fn enter() -> LockDepth {
        REGISTER_LOCK.with(|c| {
            let (d, n) = c.get();
            c.set((d + 1, n + 1));
        });
        LockDepth
    }
}

impl Drop for LockDepth {
    fn drop(&mut self) {
        REGISTER_LOCK.with(|c| {
            let (d, n) = c.get();
            c.set((d.saturating_sub(1), n));
        });
    }
}

/// Run `f` on the register under the lock, saving it when anything changed. Each run takes one process snapshot and attributes
/// build processes to roots (§23.2.3 item 4); housekeeping (stale entries, `seen`) runs before `f`, or after it when `clear_after`
/// (so `done` can still name its own finished entry), and is saved even when `f` refuses. Returns `f`'s value and the notes, the
/// `cleared stale` lines among them.
pub(crate) fn with_register<T>(dir: &Path, now: i64, m: &dyn Machine, clear_after: bool, f: impl FnOnce(&mut File, &crate::forge_slots::Acct, &machine::Snapshot, &mut Vec<String>) -> Result<(T, bool), String>) -> Result<(T, Vec<String>), String> {
    use crate::forge_slots as slots;
    machine::ensure_dir(dir)?;
    let _depth = LockDepth::enter();
    machine::with_lock(&lock_path(dir), || {
        let mut file = load(dir)?;
        let snap = m.snapshot().map_err(|e| format!("the process table could not be read, so nothing was changed: {}", e))?;
        let acct = slots::account(&snap, &file, &m.daemons());
        for (pid, exe, e) in &acct.unreadable {
            delphi_core::elog::warn("forge", "slot_liveness", &format!("slot liveness: process {} {} unreadable: {}", pid, exe, e), serde_json::json!({}));
        }
        let mut notes = Vec::new();
        let mut kept = false;
        if !clear_after {
            let (lines, c) = slots::housekeep(&mut file, &acct, &snap, now, m);
            notes.extend(lines);
            kept |= c;
        }
        let (out, changed) = f(&mut file, &acct, &snap, &mut notes)?;
        if clear_after {
            let (lines, c) = slots::housekeep(&mut file, &acct, &snap, now, m);
            notes.extend(lines);
            kept |= c;
        }
        if changed || kept {
            file.version = 1;
            let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
            machine::write_private(&file_path(dir), &bytes)?;
        }
        Ok((out, notes))
    })
    .map_err(|e| format!("cannot lock {}: {}", lock_path(dir).display(), e))?
}

pub(crate) fn stale_why(e: &Entry, now: i64, m: &dyn Machine) -> Option<String> {
    if !m.alive(e.pid, e.pid_start) {
        Some(format!("pid {} not running", e.pid))
    } else if delphi_core::time::parse_rfc3339(&e.until).is_none_or(|u| u <= now) {
        Some("past its expected time".into())
    } else {
        None
    }
}

/// The live entries, stale ones cleared (and the `cleared stale` lines), for `forge status` (§19.5 item 4).
pub fn live(dir: &Path, now: i64, m: &dyn Machine) -> Result<(Vec<Entry>, Vec<String>), String> {
    if !file_path(dir).exists() {
        return Ok((Vec::new(), Vec::new()));
    }
    with_register(dir, now, m, false, |f, _, _, _| Ok((f.entries.clone(), false)))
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
    /// The slot configuration and legacy lines (§23.2.1): `heavy start` runs the slot admission.
    pub setup: &'a crate::forge_slots::Setup,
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
    let load = m.load();
    let res = with_register(r.dir, r.now, m, false, |f, acct, snap, notes| {
        // The owner (§23.2.1): the session root when one resolves, else §19.4's anchor as before.
        let owner = crate::forge_slots::owner_walk(snap, &m.daemons(), m.my_pid()).ok();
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
            owner,
            admitted: Some(true),
            ..Entry::default()
        };
        // From A9-L1 the same admission as `slot take` (§23.2.1, AC-A9-20): the band with both loads, and the capacity.
        match crate::forge_slots::admit(f, acct, snap, r.setup, load, e.clone(), r.force, r.now, notes) {
            Ok(_) => {
                if r.force && load.is_some_and(|l| l[0] > r.thresholds.pause && l[1] > r.thresholds.pause) {
                    notes.push(format!("the load is over {} ([forge] heavy_pause_load): the agreement is to hold new heavy starts; pause only your own build or clippy between steps, never a running cargo test", r.thresholds.pause));
                }
                Ok((Ok(e), true))
            }
            Err(why) => Ok((Err(format!("{}\nThis refuses only this session's record; it is advice made visible, not a permission; wait rather than pass --force.", why)), false)),
        }
    });
    match res {
        Ok((Ok(e), notes)) => {
            let load = load.map(|l| format!("{:.1}", l[1])).unwrap_or_else(|| "unknown".into());
            let announce = format!("starting heavy: {}, ~{} min (pid {}, load {})", e.what, e.expect_min, e.pid, load);
            let mut all = r.setup.cfg.notes.clone();
            all.extend(notes);
            let (out, err) = print(r.json, Some(&e), Some(&announce), &all);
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
    let res = with_register(dir, now, m, true, |f, acct, snap, notes| {
        let me = crate::forge_slots::owner_walk(snap, &m.daemons(), m.my_pid()).ok().map(|o| o.key());
        let pos = match id {
            Some(id) => f.entries.iter().position(|e| e.id == id),
            // Without an id: the newest plain entry of this session (its root, or `by` on an anchor entry), never a slot.
            None => f.entries.iter().rposition(|e| e.slot != Some(true) && e.owner.as_ref().map_or(e.by == by, |o| Some(o.key()) == me)),
        };
        let Some(i) = pos else {
            notes.push(match id {
                Some(id) => format!("no heavy entry {}; nothing to remove", id),
                None => format!("no heavy entry of {}; nothing to remove", by),
            });
            return Ok((Ok(None), false));
        };
        let e = &f.entries[i];
        if e.slot == Some(true) {
            return Ok((Err(format!("{} is a build slot: release it with `delphi forge slot release {}` (heavy done never removes a slot)", e.id, e.id)), false));
        }
        match &e.owner {
            // An entry with an owner (§23.2.1): ownership is the session root, as `slot release` decides it; `by` plays no part.
            Some(o) => {
                if !crate::forge_slots::entry_is_stale(e, acct, now, m) {
                    if Some(o.key()) != me {
                        return Ok((Err(format!("not yours: {} (another session's live entry; --by plays no part)", describe(e, now))), false));
                    }
                    if let Some(why) = crate::forge_slots::release_blocker(f, acct, snap, o.key(), i) {
                        return Ok((Err(why), false));
                    }
                }
            }
            None => {
                if e.by != by && stale_why(e, now, m).is_none() {
                    return Ok((Err(format!("not yours: {} (a live entry of another holder; it clears itself when its process ends)", describe(e, now))), false));
                }
            }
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
