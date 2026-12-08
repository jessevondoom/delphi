//! The machine-wide merge lane (spec 135 §19.3, slice A5-L1): one `delphi merge` merges at a time on this machine.
//!
//! An exclusive `flock` on `<machine_dir>/merge-lane.lock` (taken without waiting, `machine::try_lock`) plus a record,
//! `<machine_dir>/merge-lane.json`, naming the holder, its PID and start time, the pull requests and the start. The record is
//! written after the lock is taken and removed before it is released. The kernel releases a `flock` when its process dies, so the
//! lock itself never goes stale; only the record can, and the next process that takes the lock replaces it. A lock still held is
//! never broken.
//!
//! Held per pull request, from its final derivation through the merge and its cleanup; a wait for CI pauses it (`pause`, then
//! `resume` before the next derivation). A second merge waits up to `--lane-wait` (3 minutes by default), then is refused, naming
//! the holder.
//!
//! **Coordination, never authority** (§19.6): holding the lane lets nothing merge. Every rule of spec 094 (the operator's words,
//! the queue label, CI, gate paths) is checked as before; no code reads approval, an instruction or a priority out of the record.
//! The record's fields are identifiers, times and agent text, printed only when they pass their patterns.

use super::auto::Clock;
use crate::forge_heavy::valid_holder;
use crate::machine;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const LOCK_FILE: &str = "merge-lane.lock";
pub const RECORD_FILE: &str = "merge-lane.json";
/// How long a second merge waits for the lane by default (OQ-A5-2).
pub const DEFAULT_WAIT: Duration = Duration::from_secs(180);
/// How often a waiting merge looks again.
pub const POLL: Duration = Duration::from_secs(5);
/// How a refusal for the lane begins, so `--auto` tells it from a refusal of the pull request.
pub const REFUSED_MARK: &str = "the merge lane ";
/// The modes a record names (§19.3 item 1).
pub const MODES: [&str; 4] = ["pr", "all", "auto", "slices"];
/// The longest `--lane-wait`.
pub const MAX_WAIT: Duration = Duration::from_secs(3600);

/// `<machine_dir>/merge-lane.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub version: u32,
    pub pid: i32,
    pub pid_start: u64,
    /// The branch checked out where `delphi merge` runs, or the session's process: agent text.
    pub by: String,
    /// The repository's common git directory.
    pub repo: String,
    pub prs: Vec<u64>,
    /// `pr`, `all`, `auto` or `slices`.
    pub mode: String,
    pub started: String,
}

impl Record {
    /// `<by> (pid <pid>, merging #<prs>, since <time>)`, each field printed only when it passes its pattern.
    pub fn holder(&self) -> String {
        format!("{} (pid {}, merging {}, since {})", self.by_shown(), self.pid, prs_text(&self.prs), self.since_shown())
    }
    pub fn by_shown(&self) -> &str {
        if valid_holder(&self.by) {
            &self.by
        } else {
            "an unreadable holder"
        }
    }
    pub fn since_shown(&self) -> &str {
        if delphi_core::time::parse_rfc3339(&self.started).is_some() {
            &self.started
        } else {
            "an unreadable time"
        }
    }
}

fn prs_text(prs: &[u64]) -> String {
    if prs.is_empty() {
        return "nothing yet".into();
    }
    prs.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")
}

/// What the lane looks like from outside (`forge status`, and a merge that finds it held).
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Free,
    /// The lock is free and a record remains: its holder died between writing and removing it.
    Stale(Record),
    Held(Record),
    /// The lock is held, and its record is missing or names a process that is not running.
    HeldNoRecord,
    /// The record cannot be parsed; `held` says whether the lock is.
    Unreadable { held: bool },
}

impl State {
    /// The words after `held by` / `merge lane:`.
    pub fn words(&self) -> String {
        match self {
            State::Free => "free".into(),
            State::Stale(r) => format!("free (stale record of {}, pid {} not running)", r.by_shown(), r.pid),
            State::Held(r) => format!("held by {}", r.holder()),
            State::HeldNoRecord => "held by a process that left no live record".into(),
            State::Unreadable { held: true } => "held (its record is unreadable)".into(),
            State::Unreadable { held: false } => "free (an unreadable record remains)".into(),
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            State::Free => "free",
            State::Stale(_) => "stale",
            State::Held(_) => "held",
            State::HeldNoRecord => "held-no-record",
            State::Unreadable { .. } => "unreadable",
        }
    }
}

/// The most a record may hold; a longer file is unreadable.
pub const MAX_RECORD_BYTES: u64 = 4096;

/// `None`: no record; `Some(Err)`: there is one, and it cannot be used. The file is opened without following a symlink and
/// without blocking (a FIFO planted there never stalls a merge), must be a regular file, and is read up to `MAX_RECORD_BYTES`.
/// A record whose pull requests are not all positive numbers is unreadable too.
fn read_record(dir: &Path) -> Option<Result<Record, ()>> {
    use std::io::Read;
    let path = dir.join(RECORD_FILE);
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    let file = match o.open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(Err(())),
    };
    if !file.metadata().is_ok_and(|m| m.file_type().is_file()) {
        return Some(Err(()));
    }
    let mut bytes = Vec::new();
    if file.take(MAX_RECORD_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_RECORD_BYTES {
        return Some(Err(()));
    }
    Some(serde_json::from_slice::<Record>(&bytes).ok().filter(|r| r.prs.iter().all(|n| *n >= 1)).ok_or(()))
}

fn held_state(dir: &Path, alive: &dyn Fn(i32, u64) -> bool) -> State {
    match read_record(dir) {
        Some(Ok(r)) if alive(r.pid, r.pid_start) => State::Held(r),
        Some(Ok(_)) | None => State::HeldNoRecord,
        Some(Err(())) => State::Unreadable { held: true },
    }
}

/// The lane as it is, for `forge status`. Holds the lock for one read at most, and creates nothing when there is no lane yet.
pub fn look(dir: &Path, alive: &dyn Fn(i32, u64) -> bool) -> std::io::Result<State> {
    if !dir.join(LOCK_FILE).exists() {
        return Ok(State::Free);
    }
    match machine::try_lock(&dir.join(LOCK_FILE))? {
        None => Ok(held_state(dir, alive)),
        Some(f) => {
            let s = match read_record(dir) {
                None => State::Free,
                Some(Ok(r)) => State::Stale(r),
                Some(Err(())) => State::Unreadable { held: false },
            };
            drop(f);
            Ok(s)
        }
    }
}

/// The lane, held: the record is removed, then the lock released, when this is dropped (also when a panic unwinds).
pub struct Guard {
    // Dropped after `drop` below has removed the record: the `flock` goes with the descriptor.
    _file: std::fs::File,
    record: PathBuf,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.record);
    }
}

/// One attempt, without waiting: the lane and a line about a record it replaced, or the state that holds it.
pub fn try_take(dir: &Path, rec: &Record, alive: &dyn Fn(i32, u64) -> bool) -> std::io::Result<Result<(Guard, Option<String>), State>> {
    let Some(file) = machine::try_lock(&dir.join(LOCK_FILE))? else {
        return Ok(Err(held_state(dir, alive)));
    };
    let note = match read_record(dir) {
        None => None,
        Some(Ok(old)) => Some(format!(
            "replaced a stale merge-lane record of {} (pid {}, {})",
            old.by_shown(),
            old.pid,
            if alive(old.pid, old.pid_start) { "running, but no longer holding the lane" } else { "not running" }
        )),
        Some(Err(())) => Some("replaced an unreadable merge-lane record".into()),
    };
    let bytes = serde_json::to_vec_pretty(rec).map_err(std::io::Error::other)?;
    machine::write_private(&dir.join(RECORD_FILE), &bytes).map_err(std::io::Error::other)?;
    Ok(Ok((Guard { _file: file, record: dir.join(RECORD_FILE) }, note)))
}

struct St {
    guard: Option<Guard>,
    depth: u32,
    prs: Vec<u64>,
    paused: bool,
}

/// The lane one `delphi merge` invocation takes per pull request. Re-entrant: an inner take (a rollup's merge inside a
/// `delphi merge <PR>`) only counts, and the lane is released when the outermost take is.
pub struct Lane<'a> {
    pub dir: PathBuf,
    pub by: String,
    pub repo: String,
    pub mode: &'static str,
    /// How long to wait when it is held; zero refuses at once (`--auto`: that pull request is tried at the next poll).
    pub wait: Duration,
    pub poll: Duration,
    pub clock: &'a dyn Clock,
    pub pid: i32,
    pub pid_start: u64,
    pub alive: fn(i32, u64) -> bool,
    pub now: fn() -> String,
    /// Print each line as it is said (the command line); tests read `lines()` instead.
    pub echo: bool,
    st: RefCell<St>,
    lines: RefCell<Vec<String>>,
}

impl<'a> Lane<'a> {
    pub fn new(dir: PathBuf, by: String, repo: String, mode: &'static str, wait: Duration, clock: &'a dyn Clock) -> Self {
        let pid = std::process::id() as i32;
        let pid_start = machine::proc_info(pid).map(|p| p.start).unwrap_or(0);
        Lane {
            dir,
            by,
            repo,
            mode,
            wait,
            poll: POLL,
            clock,
            pid,
            pid_start,
            alive: machine::pid_alive,
            now: delphi_core::time::now_rfc3339,
            echo: false,
            st: RefCell::new(St { guard: None, depth: 0, prs: Vec::new(), paused: false }),
            lines: RefCell::new(Vec::new()),
        }
    }

    fn say(&self, line: String) {
        if self.echo {
            println!("{line}");
        }
        self.lines.borrow_mut().push(line);
    }

    #[cfg(test)]
    /// What this lane said: the announcements, the waiting line, a refusal.
    pub fn lines(&self) -> Vec<String> {
        self.lines.borrow().clone()
    }

    #[cfg(test)]
    /// True while this invocation holds the lane (not paused).
    pub fn held(&self) -> bool {
        self.st.borrow().guard.is_some()
    }

    fn record(&self, prs: &[u64]) -> Record {
        Record { version: 1, pid: self.pid, pid_start: self.pid_start, by: self.by.clone(), repo: self.repo.clone(), prs: prs.to_vec(), mode: self.mode.into(), started: (self.now)() }
    }

    /// Take the lane, waiting up to `wait`. `Err` is the reason a merge is refused, naming the holder.
    fn acquire(&self, prs: &[u64]) -> Result<Guard, String> {
        let rec = self.record(prs);
        let start = self.clock.now_secs();
        let mut said = false;
        loop {
            let state = match try_take(&self.dir, &rec, &|p, s| (self.alive)(p, s)) {
                Ok(Ok((g, note))) => {
                    if let Some(n) = note {
                        self.say(n);
                    }
                    return Ok(g);
                }
                Ok(Err(state)) => state,
                Err(e) => {
                    let why = format!("the merge lane in {} could not be taken ({e}); nothing was merged", self.dir.display());
                    self.say(format!("refused: {why}"));
                    return Err(why);
                }
            };
            let waited = self.clock.now_secs().saturating_sub(start);
            if waited >= self.wait.as_secs() {
                let why = format!("the merge lane is {}; try again when it is done, or pass --lane-wait", state.words());
                self.say(format!("refused: {why}"));
                return Err(why);
            }
            if !said {
                said = true;
                self.say(format!("merge lane {}; waiting up to {}", state.words(), minutes(self.wait)));
            }
            self.clock.sleep(self.poll.min(Duration::from_secs(self.wait.as_secs() - waited)).max(Duration::from_millis(1)));
        }
    }

    #[cfg(test)]
    /// Take the lane for `prs` and say `starting merge #N`; an inner take only counts.
    pub fn take(&self, prs: &[u64]) -> Result<(), String> {
        self.take_fresh(prs).map(|_| ())
    }

    /// `take`, saying whether this take acquired the lane (`true`) or only counted under a caller that holds it (`false`): a
    /// caller that judged before the lane was taken judges again under it.
    pub fn take_fresh(&self, prs: &[u64]) -> Result<bool, String> {
        if self.st.borrow().depth > 0 {
            self.st.borrow_mut().depth += 1;
            return Ok(false);
        }
        let g = self.acquire(prs)?;
        let mut st = self.st.borrow_mut();
        *st = St { guard: Some(g), depth: 1, prs: prs.to_vec(), paused: false };
        drop(st);
        self.say(format!("starting merge {}", prs_text(prs)));
        Ok(true)
    }

    /// Release one take; the outermost removes the record, frees the lock and says `done merge #N: <how>`.
    pub fn release(&self, how: &str) {
        let mut st = self.st.borrow_mut();
        if st.depth == 0 {
            return;
        }
        st.depth -= 1;
        if st.depth > 0 {
            return;
        }
        st.guard = None;
        st.paused = false;
        let prs = std::mem::take(&mut st.prs);
        drop(st);
        self.say(format!("done merge {}: {how}", prs_text(&prs)));
    }

    /// Let go while waiting for CI (§19.3 item 2: waits happen outside the lane). `resume` takes it again.
    pub fn pause(&self) {
        let mut st = self.st.borrow_mut();
        if st.guard.is_some() {
            st.guard = None;
            st.paused = true;
        }
    }

    /// Take the lane again after `pause`, before the next derivation; a no-op when it was not paused.
    pub fn resume(&self) -> Result<(), String> {
        let prs = {
            let st = self.st.borrow();
            if !st.paused {
                return Ok(());
            }
            st.prs.clone()
        };
        let g = self.acquire(&prs)?;
        let mut st = self.st.borrow_mut();
        st.guard = Some(g);
        st.paused = false;
        Ok(())
    }
}

fn minutes(d: Duration) -> String {
    let s = d.as_secs();
    if s % 60 == 0 {
        format!("{}m", s / 60)
    } else {
        format!("{s}s")
    }
}

/// `--lane-wait <dur>`: `0` refuses at once; otherwise `90s`, `3m`, at most an hour.
pub fn parse_wait(s: &str) -> Result<Duration, String> {
    let t = s.trim();
    if matches!(t, "0" | "0s" | "0m" | "0h") {
        return Ok(Duration::ZERO);
    }
    let d = super::auto::parse_duration(t)?;
    if d > MAX_WAIT {
        return Err("--lane-wait must be at most 1 hour".into());
    }
    Ok(d)
}

#[cfg(test)]
#[path = "lane_tests.rs"]
mod tests;
