//! Load-aware build slots (spec 135 §23, amendment 135-A9, slice A9-L1, with erratum E1): `delphi forge slot take | renew |
//! release | status`, the band, and the per-root charge that `heavy start` shares.
//!
//! A slot is an entry of the heavy-work register (`<machine_dir>/heavy.json`, §19.4) with `slot: true` and an `owner`, the
//! session root found by walking up from this process to the nearest known host CLI or the Delphi daemon. Coordination, never
//! authority (§23.3): no command here starts cargo, prints anything for cargo to carry, or stops, signals or renices a process.
//! The agent runs literal bare `cargo …` itself, judged by its own host exactly as without Delphi. Each read under the lock takes
//! one same-user process snapshot (parents, start times, executable names; never arguments or environment) and charges each
//! root `max(entries, top-level cargo invocations)`.

use crate::forge_heavy::{self, Entry, File, Machine};
use crate::machine::Snapshot;
use crate::slice_claims::Out;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

/// The executable file names a session root may have (§23.2.3 item 3), completed by A9-L1's record of this machine's hosts (the
/// tracker entry `135/A9-L1.md`). Generic interpreter names (`node`, `python3`, `bun`, `deno`) are never added (AC-A9-39).
pub const HOST_CLIS: [&str; 4] = ["claude", "copilot", "agy", "codex"];
pub const MIN_EXPECT_MIN: u32 = 10;
pub const MAX_WAIT_SECS: u64 = 30 * 60;
pub const POLL_SECS: u64 = 10;
const WALK_MAX: usize = 256;

/// Who holds an entry (§23.2.3 item 3): a session root (`host` or `daemon`) or a finisher; `host` is the root's executable
/// name, for display and the attribution lookup only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    pub pid: i32,
    pub started: u64,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

pub type Key = (i32, u64);

impl Owner {
    pub fn key(&self) -> Key {
        (self.pid, self.started)
    }
}

/// A build process a read attributed to the entry's root (§23.2.3 item 4); `top` is sticky (item 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub pid: i32,
    pub start: u64,
    #[serde(default)]
    pub top: bool,
}

/// The finisher's running child, for display only (§23.2.5, A9-L2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Child {
    pub pid: i32,
    pub start: u64,
}

// ---------------------------------------------------------------------------------------------------------------- configuration

/// The `[forge]` keys of §23.2.1, each with whether it came from `"auto"` (true) or from configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub cores: usize,
    pub build_slots: (u32, bool),
    pub build_load: (f64, bool),
    pub host_only_load: (f64, bool),
    pub build_jobs: (u32, bool),
    pub slot_expect_min: (u32, bool),
    /// `[forge] legacy_slots_file`: the `BUILD-SLOTS.md` of the overlap (§23.2.7 item 7, E1 item 3); unset, no file is read.
    pub legacy_slots_file: Option<PathBuf>,
    pub notes: Vec<String>,
}

fn num(v: &toml::Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

/// A key's value: `None` for unset or `"auto"`, else the number; anything else is refused.
fn key(f: Option<&toml::Table>, k: &str) -> Result<Option<f64>, String> {
    match f.and_then(|f| f.get(k)) {
        None => Ok(None),
        Some(toml::Value::String(s)) if s == "auto" => Ok(None),
        Some(v) => num(v).map(Some).ok_or_else(|| format!("[forge] {}: a number or \"auto\"", k)),
    }
}

impl Config {
    /// All keys `"auto"` on `cores` logical cores.
    pub fn auto(cores: usize) -> Config {
        Config::from_table(None, cores).unwrap_or_else(|_| unreachable!("the defaults are valid"))
    }

    /// The keys of a workspace config's text; text that is not TOML gives the defaults (as the §19.4 thresholds do).
    pub fn from_text(text: &str, cores: usize) -> Result<Config, String> {
        let doc = text.parse::<toml::Table>().ok();
        Config::from_table(doc.as_ref().and_then(|d| d.get("forge")).and_then(|f| f.as_table()), cores)
    }

    fn from_table(f: Option<&toml::Table>, cores: usize) -> Result<Config, String> {
        let c = cores.max(1) as f64;
        let mut notes = Vec::new();
        let slots = match key(f, "build_slots")? {
            None => ((cores / 4).max(1) as u32, true),
            Some(v) if (1.0..=1024.0).contains(&v) && v.fract() == 0.0 => (v as u32, false),
            Some(_) => return Err("[forge] build_slots: a whole number, at least 1".into()),
        };
        let build_load = match key(f, "build_load")? {
            Some(v) => (v, false),
            None => match f.and_then(|f| f.get("heavy_start_load")).and_then(num) {
                Some(v) => {
                    notes.push("[forge] heavy_start_load is read as build_load (specs/135 §23.2.1); rename it to build_load".to_string());
                    (v, false)
                }
                None => (1.5 * c, true),
            },
        };
        let host_only_load = match key(f, "host_only_load")? {
            Some(v) => (v, false),
            None => (3.75 * c, true),
        };
        if !build_load.0.is_finite() || build_load.0 <= 0.0 || build_load.0 >= host_only_load.0 {
            return Err(format!("[forge] build_load ({}) must be above 0 and under host_only_load ({})", build_load.0, host_only_load.0));
        }
        let build_jobs = match key(f, "build_jobs")? {
            None => (((0.75 * c / slots.0 as f64).floor() as u32).max(1), true),
            Some(v) if (1.0..=1024.0).contains(&v) && v.fract() == 0.0 => (v as u32, false),
            Some(_) => return Err("[forge] build_jobs: a whole number, at least 1".into()),
        };
        let slot_expect_min = match f.and_then(|f| f.get("slot_expect")) {
            None => (30, true),
            Some(toml::Value::String(s)) if s == "auto" => (30, true),
            Some(toml::Value::String(s)) => (crate::run::parse_duration(s).map(|d| d.as_secs().div_ceil(60) as u32).map_err(|e| format!("[forge] slot_expect: {}", e))?, false),
            Some(v) => (num(v).filter(|x| x.fract() == 0.0 && *x >= 0.0).ok_or("[forge] slot_expect: a duration such as \"30m\", minutes, or \"auto\"")? as u32, false),
        };
        if !(MIN_EXPECT_MIN..=forge_heavy::MAX_EXPECT_MIN).contains(&slot_expect_min.0) {
            return Err("[forge] slot_expect: from 10m to 4h".into());
        }
        let legacy_slots_file = match f.and_then(|f| f.get("legacy_slots_file")) {
            None => None,
            Some(toml::Value::String(p)) if Path::new(p).is_absolute() => Some(PathBuf::from(p)),
            Some(_) => return Err("[forge] legacy_slots_file: an absolute path, as a string".into()),
        };
        Ok(Config { cores, build_slots: slots, build_load, host_only_load, build_jobs, slot_expect_min, legacy_slots_file, notes })
    }
}

/// A build line of the legacy `BUILD-SLOTS.md`: `<cli>: <slice> start HH:MM` (§23.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legacy {
    pub cli: String,
    pub slice: String,
}

fn is_hhmm(t: &str) -> bool {
    t.len() <= 5 && t.split_once(':').is_some_and(|(h, m)| h.len() <= 2 && m.len() == 2 && h.parse::<u8>().is_ok_and(|h| h < 24) && m.parse::<u8>().is_ok_and(|m| m < 60))
}

/// One build line: `[- ]<cli>: <slice> start HH:MM[ anything]`.
fn legacy_line(l: &str) -> Option<Legacy> {
    let l = l.strip_prefix("- ").unwrap_or(l);
    let (cli, rest) = l.split_once(": ")?;
    if cli.is_empty() || cli.len() > 40 || !cli.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        return None;
    }
    let idx: Vec<usize> = rest.match_indices(" start ").map(|(i, _)| i).collect();
    idx.into_iter().rev().find_map(|i| {
        let slice = rest[..i].trim();
        let ok = rest[i + 7..].split_whitespace().next().is_some_and(is_hhmm);
        (ok && !slice.is_empty()).then(|| Legacy { cli: cli.to_string(), slice: slice.to_string() })
    })
}

/// The build lines of a `BUILD-SLOTS.md` text, and how many other non-blank lines (headings `#` aside) could not be read.
pub fn legacy_lines(text: &str) -> (Vec<Legacy>, usize) {
    let mut v = Vec::new();
    let mut bad = 0;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match legacy_line(l) {
            Some(x) => v.push(x),
            None => bad += 1,
        }
    }
    (v, bad)
}

/// What admission and status need besides the register: the configuration, the daemons' records and the legacy lines.
#[derive(Debug, Clone)]
pub struct Setup {
    pub cfg: Config,
    pub legacy: Vec<Legacy>,
    /// Set when the configured `legacy_slots_file` cannot be read (its lines are then not counted).
    pub legacy_note: Option<String>,
    /// Non-blank lines of that file that are not build lines.
    pub legacy_unparsed: usize,
}

impl Setup {
    pub fn auto(cores: usize) -> Setup {
        Setup { cfg: Config::auto(cores), legacy: Vec::new(), legacy_note: None, legacy_unparsed: 0 }
    }
}

/// The setup of the workspace that serves `repo` (as the §19.4 thresholds are read), on this machine's cores.
pub fn setup(home: &Path, repo: &Path, cores: usize) -> Result<Setup, String> {
    let text = forge_heavy::config_text(home, repo).unwrap_or_default();
    let cfg = Config::from_text(&text, cores)?;
    let (mut legacy, mut legacy_unparsed, mut legacy_note) = (Vec::new(), 0, None);
    if let Some(p) = &cfg.legacy_slots_file {
        match std::fs::read_to_string(p) {
            Ok(t) => (legacy, legacy_unparsed) = legacy_lines(&t),
            Err(e) => legacy_note = Some(format!("note: [forge] legacy_slots_file {} cannot be read ({}); its build lines are not counted", p.display(), e)),
        }
    }
    Ok(Setup { cfg, legacy, legacy_note, legacy_unparsed })
}

// ------------------------------------------------------------------------------------------------------------------------- band

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Build,
    Api,
    HostOnly,
}

impl Band {
    pub fn key(self) -> &'static str {
        match self {
            Band::Build => "build",
            Band::Api => "api",
            Band::HostOnly => "host-only",
        }
    }
    /// The work this band leaves open (§23.2.2; E1 item 1: every fallback is band-dependent).
    pub fn work(self) -> &'static str {
        match self {
            Band::Build => "a slot and cargo, and the API queue",
            Band::Api => "the API queue only: reads, drafting, specs, preflight, merges through the lane, CI watching, daemon asks",
            Band::HostOnly => "drafting by host subagents from files already read only: no daemon asks, merges or cargo",
        }
    }
}

/// The band from the 1-minute load (§23.2.2); a load that cannot be read is `api` (no new cargo).
pub fn band(load: Option<[f64; 3]>, c: &Config) -> Band {
    match load {
        Some(l) if l[0] < c.build_load.0 => Band::Build,
        Some(l) if l[0] > c.host_only_load.0 => Band::HostOnly,
        _ => Band::Api,
    }
}

/// Taking a slot needs both the 1- and the 5-minute load under `build_load` (OD-A9-2).
pub fn admits(load: Option<[f64; 3]>, c: &Config) -> bool {
    load.is_some_and(|l| l[0] < c.build_load.0 && l[1] < c.build_load.0)
}

// ------------------------------------------------------------------------------------------------------------------------ roots

struct Roots<'a> {
    snap: &'a Snapshot,
    daemons: &'a [(i32, i64)],
    finishers: BTreeSet<Key>,
}

impl Roots<'_> {
    /// The kind of root `pid` is, if any: a live finisher entry's owner, a known host CLI, or this home's daemon.
    fn kind(&self, pid: i32) -> Option<&'static str> {
        let p = self.snap.procs.get(&pid)?;
        if self.finishers.contains(&(pid, p.start)) {
            Some("finisher")
        } else if HOST_CLIS.contains(&p.exe.as_str()) {
            Some("host")
        } else if self.daemons.iter().any(|(d, started)| *d == pid && p.start_unix.is_some_and(|s| s <= started + 2 && s >= started - 600)) {
            Some("daemon")
        } else {
            None
        }
    }

    /// The nearest strict ancestor of `pid` that is a root accepted by `accept`, with its kind. It fails on a step that cannot
    /// be read, a step that started after its child (a reused PID), or reaching PID 1 with no match (§23.2.3 item 3).
    fn walk(&self, pid: i32, accept: &dyn Fn(&str) -> bool) -> Result<(Key, &'static str), String> {
        let mut child = self.snap.procs.get(&pid).ok_or_else(|| format!("process {} cannot be read", pid))?;
        let mut cur = child.ppid;
        for _ in 0..WALK_MAX {
            if cur <= 1 {
                return Err("no known host CLI or daemon above this process".into());
            }
            let p = self.snap.procs.get(&cur).ok_or_else(|| format!("process {} cannot be read", cur))?;
            if p.start > child.start {
                return Err(format!("process {} started after its child (a reused PID)", cur));
            }
            if let Some(k) = self.kind(cur).filter(|k| accept(k)) {
                return Ok(((cur, p.start), k));
            }
            child = p;
            cur = p.ppid;
        }
        Err("the parent chain is too long".into())
    }

    fn root_of(&self, pid: i32) -> Option<Key> {
        self.walk(pid, &|_| true).ok().map(|(k, _)| k)
    }
}

/// The session root of the process `me` (§23.2.3 item 3): a host CLI or the daemon, never a finisher.
pub fn owner_walk(snap: &Snapshot, daemons: &[(i32, i64)], me: i32) -> Result<Owner, String> {
    let roots = Roots { snap, daemons, finishers: BTreeSet::new() };
    let ((pid, started), kind) = roots.walk(me, &|k| k != "finisher")?;
    let host = (kind == "host").then(|| snap.procs.get(&pid).map(|p| p.exe.clone())).flatten();
    Ok(Owner { pid, started, kind: kind.to_string(), host })
}

/// One read's attribution (§23.2.3 items 4 and 5): each build process and its root, and each root's top-level invocations.
#[derive(Debug, Default)]
pub struct Acct {
    pub owner_of: HashMap<i32, Key>,
    pub top: BTreeMap<Key, BTreeSet<i32>>,
    pub unreadable: Vec<(i32, String, String)>,
}

impl Acct {
    pub fn builds(&self, k: Key) -> Vec<i32> {
        let mut v: Vec<i32> = self.owner_of.iter().filter(|(_, r)| **r == k).map(|(p, _)| *p).collect();
        v.sort_unstable();
        v
    }
}

/// Attribute the snapshot's build processes to roots. Seeds are each `cargo` whose nearest root is a root, then each remembered
/// `seen` process that is alive (same start time), is not itself a root, and whose current root is none or its entry's root
/// (E1 item 2: a current inner root takes precedence). From each seed the walk goes down, stopping at any root.
pub fn account(snap: &Snapshot, file: &File, daemons: &[(i32, i64)]) -> Acct {
    let alive = |pid: i32, start: u64| snap.procs.get(&pid).is_some_and(|p| p.start == start);
    let finishers: BTreeSet<Key> = file.entries.iter().filter_map(|e| e.owner.as_ref()).filter(|o| o.kind == "finisher" && alive(o.pid, o.started)).map(Owner::key).collect();
    // The ancestors of each live finisher that owns an entry (A9-L2, Needs an erratum): a `cargo run … forge finish --gates`
    // launcher is not charged while the finisher it started lives, since the finisher's own slot carries its gates.
    let mut launchers: BTreeSet<i32> = BTreeSet::new();
    for (fpid, _) in &finishers {
        let mut cur = snap.procs.get(fpid).map(|p| p.ppid).unwrap_or(0);
        for _ in 0..WALK_MAX {
            if cur <= 1 || !launchers.insert(cur) {
                break;
            }
            match snap.procs.get(&cur) {
                Some(q) => cur = q.ppid,
                None => break,
            }
        }
    }
    let roots = Roots { snap, daemons, finishers };
    let mut pids: Vec<i32> = snap.procs.keys().copied().collect();
    pids.sort_unstable();
    let mut seeds: Vec<(i32, Key)> = Vec::new();
    for &pid in &pids {
        if snap.procs[&pid].exe == "cargo" && roots.kind(pid).is_none() {
            if let Some(r) = roots.root_of(pid) {
                seeds.push((pid, r));
            }
        }
    }
    let mut sticky = BTreeSet::new();
    for e in &file.entries {
        let Some(o) = &e.owner else { continue };
        for s in &e.seen {
            if !alive(s.pid, s.start) || roots.kind(s.pid).is_some() || roots.root_of(s.pid).is_some_and(|r| r != o.key()) {
                continue;
            }
            seeds.push((s.pid, o.key()));
            if s.top {
                sticky.insert((s.pid, s.start));
            }
        }
    }
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for &pid in &pids {
        children.entry(snap.procs[&pid].ppid).or_default().push(pid);
    }
    let mut owner_of: HashMap<i32, Key> = HashMap::new();
    for (seed, r) in seeds {
        let mut q = VecDeque::from([seed]);
        while let Some(p) = q.pop_front() {
            if owner_of.contains_key(&p) {
                continue;
            }
            owner_of.insert(p, r);
            for c in children.get(&p).into_iter().flatten() {
                if roots.kind(*c).is_none() {
                    q.push_back(*c);
                }
            }
        }
    }
    // A remembered process that cannot be read at this pass still counts for its entry's root (it is in `seen`), with its
    // recorded top-level mark; nothing below it can be walked.
    let mut top: BTreeMap<Key, BTreeSet<i32>> = BTreeMap::new();
    for e in &file.entries {
        let Some(o) = &e.owner else { continue };
        for s in e.seen.iter().filter(|s| snap.unreadable.iter().any(|u| u.0 == s.pid) && !snap.procs.contains_key(&s.pid)) {
            owner_of.entry(s.pid).or_insert(o.key());
            if s.top {
                top.entry(o.key()).or_default().insert(s.pid);
            }
        }
    }
    for (&pid, &r) in &owner_of {
        let Some(p) = snap.procs.get(&pid) else { continue };
        let nested = || {
            let mut cur = p.ppid;
            for _ in 0..WALK_MAX {
                if owner_of.get(&cur) == Some(&r) {
                    return true;
                }
                match snap.procs.get(&cur) {
                    Some(q) if cur > 1 => cur = q.ppid,
                    _ => return false,
                }
            }
            false
        };
        if launchers.contains(&pid) {
            continue;
        }
        if (p.exe == "cargo" && !nested()) || sticky.contains(&(pid, p.start)) {
            top.entry(r).or_default().insert(pid);
        }
    }
    Acct { owner_of, top, unreadable: snap.unreadable.clone() }
}

/// Why an entry is stale (§23.2.3 item 4), or `None` while it is live: an owned entry is kept while a build process of its root
/// lives, else dropped when its owner is dead or its `until` has passed; an anchor entry by §19.4's rule.
fn stale_reason(e: &Entry, acct: &Acct, now: i64, m: &dyn Machine) -> Option<String> {
    match &e.owner {
        Some(o) if !acct.builds(o.key()).is_empty() => None,
        Some(o) if !m.alive(o.pid, o.started) => Some(format!("owner {} {} not running", o.kind, o.pid)),
        Some(_) if delphi_core::time::parse_rfc3339(&e.until).is_none_or(|u| u <= now) => Some("past its expected time".into()),
        Some(_) => None,
        None => forge_heavy::stale_why(e, now, m),
    }
}

pub fn entry_is_stale(e: &Entry, acct: &Acct, now: i64, m: &dyn Machine) -> bool {
    stale_reason(e, acct, now, m).is_some()
}

/// Why removing entry `i` of root `me` must wait (§23.2.3 item 8): it would leave the root with no entry while a build process
/// lives, or with fewer entries than its top-level invocations.
pub fn release_blocker(file: &File, acct: &Acct, snap: &Snapshot, me: Key, i: usize) -> Option<String> {
    let left = file.entries.iter().filter(|e| e.owner.as_ref().is_some_and(|o| o.key() == me)).count().saturating_sub(1);
    let builds = acct.builds(me);
    let tops = acct.top.get(&me).map(|t| t.len()).unwrap_or(0);
    if (left == 0 && !builds.is_empty()) || left < tops {
        let p = acct.top.get(&me).and_then(|t| t.iter().next().copied()).or(builds.first().copied()).unwrap_or(0);
        let exe = snap.procs.get(&p).map(|x| x.exe.clone()).unwrap_or_default();
        return Some(format!("{} {}: process {} {} still runs under this session; wait for it to end and retry", if file.entries[i].slot == Some(true) { "slot" } else { "entry" }, file.entries[i].id, p, exe));
    }
    None
}

/// Housekeeping, committed on every read, refused or not (§23.2.3 item 4): drop stale entries (kept while a build process of
/// their root lives), prune dead `seen` records, and record each attributed build process in its root's newest entry. Returns
/// the `cleared` lines and whether anything changed. A refused command's own fields are never touched here.
pub fn housekeep(file: &mut File, acct: &Acct, snap: &Snapshot, now: i64, m: &dyn Machine) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut changed = false;
    file.entries.retain(|e| {
        let why = stale_reason(e, acct, now, m);
        match why {
            Some(why) => {
                lines.push(if e.slot == Some(true) { format!("cleared stale slot {} ({})", e.id, why) } else { format!("cleared stale heavy entry {} of {} ({})", e.id, e.by, why) });
                changed = true;
                false
            }
            None => true,
        }
    });
    // A record whose process cannot be read at this pass is kept, not pruned: it may still run.
    let alive = |pid: i32, start: u64| snap.procs.get(&pid).is_some_and(|p| p.start == start) || snap.unreadable.iter().any(|u| u.0 == pid);
    for e in file.entries.iter_mut() {
        let before = e.seen.len();
        e.seen.retain(|s| alive(s.pid, s.start));
        changed |= e.seen.len() != before;
    }
    let mut attributed: Vec<(&i32, &Key)> = acct.owner_of.iter().collect();
    attributed.sort_unstable();
    for (&pid, &r) in attributed {
        let Some(start) = snap.procs.get(&pid).map(|p| p.start) else { continue };
        let is_top = acct.top.get(&r).is_some_and(|t| t.contains(&pid));
        let of_root: Vec<usize> = file.entries.iter().enumerate().filter(|(_, e)| e.owner.as_ref().is_some_and(|o| o.key() == r)).map(|(i, _)| i).collect();
        let Some(&newest) = of_root.last() else { continue };
        let known = of_root.iter().find_map(|&i| file.entries[i].seen.iter().position(|s| s.pid == pid && s.start == start).map(|j| (i, j)));
        match known {
            Some((i, j)) if is_top && !file.entries[i].seen[j].top => {
                file.entries[i].seen[j].top = true;
                changed = true;
            }
            Some(_) => {}
            None => {
                file.entries[newest].seen.push(Seen { pid, start, top: is_top });
                changed = true;
            }
        }
    }
    (lines, changed)
}

// --------------------------------------------------------------------------------------------------------------------- capacity

/// The capacity in use (§23.2.3 item 5; AC-A9-38: one function for `take`, `heavy start`, `renew` and `status`).
#[derive(Debug, Clone, PartialEq)]
pub struct Capacity {
    pub used: u32,
    pub slots: u32,
    /// Roots running more top-level invocations than they hold entries: (root, kind, k, e).
    pub over: Vec<(Key, String, usize, usize)>,
    /// Roots with no entry running top-level invocations: (root, kind, k).
    pub unreserved: Vec<(Key, String, usize)>,
    /// `BUILD-SLOTS.md` build lines that no entry matches (E1 item 3).
    pub legacy_unmatched: Vec<Legacy>,
}

/// An entry matches a legacy line by session and slice: the entry's root has a known host name the line's CLI starts with
/// (`claude-code` and `claude`), and the line's slice text, at least 5 characters, is in the entry's `what`.
fn legacy_matches(l: &Legacy, e: &Entry) -> bool {
    l.slice.chars().count() >= 5 && e.owner.as_ref().and_then(|o| o.host.as_deref()).is_some_and(|h| l.cli.starts_with(h)) && e.what.to_lowercase().contains(&l.slice.to_lowercase())
}

pub fn capacity(file: &File, acct: &Acct, snap: &Snapshot, setup: &Setup) -> Capacity {
    let kind_of = |k: Key| file.entries.iter().filter_map(|e| e.owner.as_ref()).find(|o| o.key() == k).map(|o| o.kind.clone()).unwrap_or_else(|| snap.procs.get(&k.0).map(|p| if p.exe.is_empty() { "session".into() } else { p.exe.clone() }).unwrap_or_else(|| "session".into()));
    let mut groups: BTreeMap<Key, usize> = BTreeMap::new();
    let mut anchors = 0usize;
    for e in &file.entries {
        match &e.owner {
            Some(o) => *groups.entry(o.key()).or_default() += 1,
            None => anchors += 1,
        }
    }
    for k in acct.top.keys() {
        groups.entry(*k).or_insert(0);
    }
    let mut used = anchors;
    let (mut over, mut unreserved) = (Vec::new(), Vec::new());
    for (k, e) in &groups {
        let tops = acct.top.get(k).map(|t| t.len()).unwrap_or(0);
        used += (*e).max(tops);
        if *e == 0 && tops > 0 {
            unreserved.push((*k, kind_of(*k), tops));
        } else if tops > *e {
            over.push((*k, kind_of(*k), tops, *e));
        }
    }
    // One to one: an entry absorbs at most one line.
    let mut absorbed = vec![false; file.entries.len()];
    let legacy_unmatched: Vec<Legacy> = setup
        .legacy
        .iter()
        .filter(|l| match file.entries.iter().enumerate().position(|(i, e)| !absorbed[i] && legacy_matches(l, e)) {
            Some(i) => {
                absorbed[i] = true;
                false
            }
            None => true,
        })
        .cloned()
        .collect();
    used += legacy_unmatched.len();
    Capacity { used: used as u32, slots: setup.cfg.build_slots.0, over, unreserved, legacy_unmatched }
}

fn over_line(c: &Capacity, k: Key) -> Option<String> {
    c.over.iter().find(|o| o.0 == k).map(|(k, kind, n, e)| format!("over: session {} {} runs {} cargo invocations under {} slot(s)", kind, k.0, n, e))
}

// ------------------------------------------------------------------------------------------------------------ attribution record

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record {
    Passing,
    /// A host whose run did not attribute its cargo to its root; none is recorded on this machine yet.
    #[allow(dead_code)]
    Failing,
}

/// A9-L1's attribution record (AC-A9-39): per host, the executable name and whether a real `slot take`, a bare `cargo check`
/// from its ordinary foreground shell tool and `slot status` attributed the cargo to that session's root. Only the recorded
/// foreground mode qualifies; a host with no row is not passing.
pub const ATTRIBUTION: &[(&str, &str, Record)] = &[("Claude Code", "claude", Record::Passing)];

/// The work open to an agent (AC-A9-32, AC-A9-39, E1 item 1): the band decides first (`host-only` is drafting only, `api` the
/// API queue); in `build`, building only when the reported host name has exactly one passing row and is the agent's own host
/// (`own`, when known). A name two rows share is ambiguous and never passing.
pub fn work(host: Option<&str>, own: Option<&str>, band: Band, record: &[(&str, &str, Record)]) -> &'static str {
    match band {
        Band::HostOnly => "drafting",
        Band::Api => "api",
        Band::Build => {
            let rows: Vec<_> = record.iter().filter(|r| Some(r.1) == host).collect();
            let passing = rows.len() == 1 && rows[0].2 == Record::Passing;
            if passing && own.is_none_or(|o| Some(o) == host) { "build" } else { "api" }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------- commands

fn hhmm(t: i64) -> String {
    let l = t + delphi_core::time::local_offset_secs(t);
    format!("{:02}:{:02}", l.rem_euclid(86_400) / 3600, l.rem_euclid(3600) / 60)
}

fn hhmmss(t: i64) -> String {
    let l = t + delphi_core::time::local_offset_secs(t);
    format!("{}:{:02}", hhmm(t), l.rem_euclid(60))
}

pub(crate) fn new_id(now: i64) -> String {
    let mut b = [0u8; 2];
    use std::io::Read;
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        b = (std::process::id() as u16 ^ now as u16).to_le_bytes();
    }
    let ts = delphi_core::time::format_unix_millis(now, 0);
    let digits: String = ts.chars().filter(|c| c.is_ascii_digit()).take(12).collect();
    format!("s-{}-{}-{:02x}{:02x}", &digits[..8.min(digits.len())], &digits[8.min(digits.len())..], b[0], b[1])
}

/// A slot id: `s-YYYYMMDD-HHMM-xxxx`.
pub fn valid_id(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20 && s.starts_with("s-") && b[10] == b'-' && b[15] == b'-' && b[2..10].iter().chain(&b[11..15]).all(u8::is_ascii_digit) && b[16..].iter().all(|c| c.is_ascii_hexdigit())
}

fn refused(code: i32, notes: &[String], why: &str) -> Out {
    Out { code, out: String::new(), err: format!("{}{}", notes.iter().map(|n| format!("{}\n", n)).collect::<String>(), why) }
}

fn live_list(file: &File, now: i64) -> String {
    if file.entries.is_empty() {
        return "\nno slot or heavy work is registered".into();
    }
    let mut s = String::from("\nlive:");
    for e in &file.entries {
        s.push_str(&format!("\n  {}", forge_heavy::describe(e, now)));
    }
    s
}

/// The admission of §23.2.3 item 2, shared by `slot take` and `heavy start` (AC-A9-20): the band with both loads, and the capacity
/// recomputed with the candidate included. The candidate is left in `file` when admitted (or forced), removed otherwise.
#[allow(clippy::too_many_arguments)]
pub fn admit(file: &mut File, acct: &Acct, snap: &Snapshot, setup: &Setup, load: Option<[f64; 3]>, cand: Entry, force: bool, now: i64, notes: &mut Vec<String>) -> Result<Capacity, String> {
    let b = band(load, &setup.cfg);
    let in_use = capacity(file, acct, snap, setup).used;
    file.entries.push(cand);
    let cap = capacity(file, acct, snap, setup);
    let loads = load.map(|l| format!("{:.1}/{:.1}", l[0], l[1])).unwrap_or_else(|| "unknown".into());
    let why = if !admits(load, &setup.cfg) {
        Some(format!("band {} (load {}; a slot needs the 1- and 5-minute load under build_load {}): {}", b.key(), loads, setup.cfg.build_load.0, b.work()))
    } else if cap.used > cap.slots {
        Some(format!("no build slot free: {} of {} in use, {} with this one (band {}, load {})", in_use, cap.slots, cap.used, b.key(), loads))
    } else {
        None
    };
    match why {
        Some(w) if force => {
            notes.push(format!("recorded over the slot admission with --force ({}); the skill never uses --force", w));
            Ok(cap)
        }
        Some(w) => {
            file.entries.pop();
            let mut msg = format!("refused: {}{}", w, live_list(file, now));
            for l in &cap.legacy_unmatched {
                msg.push_str(&format!("\n  BUILD-SLOTS.md: {}: {} (no matching entry)", l.cli, l.slice));
            }
            Err(msg)
        }
        None => Ok(cap),
    }
}

pub struct TakeReq<'a> {
    pub dir: &'a Path,
    pub what: &'a str,
    pub expect_min: Option<u32>,
    pub wait_secs: u64,
    pub tier: Option<u8>,
    pub by: String,
    pub repo: Option<String>,
    pub force: bool,
    pub json: bool,
    pub setup: &'a Setup,
    pub now: i64,
}

enum Refusal {
    NoRoot(String),
    Full(String),
}

/// `forge slot take` (§23.2.3 items 2 and 3; §23.2.4 step 1). `sleep` waits between polls (a fake in tests).
pub fn take(r: &TakeReq, m: &dyn Machine, sleep: &mut dyn FnMut(&dyn Machine, u64)) -> Out {
    let what = forge_heavy::clean_what(r.what);
    if what.is_empty() {
        return refused(2, &[], "delphi forge slot take: name the work (`<what>`, up to 80 characters)");
    }
    let expect = r.expect_min.unwrap_or(r.setup.cfg.slot_expect_min.0);
    if !(MIN_EXPECT_MIN..=forge_heavy::MAX_EXPECT_MIN).contains(&expect) {
        return refused(2, &[], "delphi forge slot take: --expect is from 10m to 4h");
    }
    if r.wait_secs > MAX_WAIT_SECS {
        return refused(2, &[], "delphi forge slot take: --wait is at most 30m");
    }
    if r.tier.is_some_and(|t| !forge_heavy::TIERS.contains(&t)) {
        return refused(2, &[], "delphi forge slot take: --tier is 1 to 5 (spec 135 §20.2)");
    }
    let mut waited = 0u64;
    let mut said_waiting = false;
    let mut err_pre = String::new();
    loop {
        let now = r.now + waited as i64;
        let load = m.load();
        let res = forge_heavy::with_register(r.dir, now, m, false, |file, acct, snap, notes| {
            let owner = match owner_walk(snap, &m.daemons(), m.my_pid()) {
                Ok(o) => o,
                Err(why) => return Ok((Err(Refusal::NoRoot(why)), false)),
            };
            let mut id = new_id(now);
            for _ in 0..16 {
                if !file.entries.iter().any(|e| e.id == id) {
                    break;
                }
                id = new_id(now);
            }
            if file.entries.iter().any(|e| e.id == id) {
                return Err(format!("no free slot id after 16 tries ({} is taken)", id));
            }
            let cand = Entry {
                id,
                what: what.clone(),
                by: r.by.clone(),
                pid: owner.pid,
                pid_start: owner.started,
                repo: r.repo.clone(),
                started: delphi_core::time::format_unix_millis(now, 0),
                expect_min: expect,
                until: delphi_core::time::format_unix_millis(now + 2 * 60 * expect as i64, 0),
                tier: r.tier,
                slot: Some(true),
                owner: Some(owner),
                admitted: Some(true),
                ..Entry::default()
            };
            match admit(file, acct, snap, r.setup, load, cand.clone(), r.force, now, notes) {
                Ok(_) => Ok((Ok(cand), true)),
                Err(why) => Ok((Err(Refusal::Full(why)), false)),
            }
        });
        match res {
            Ok((Ok(e), notes)) => {
                let o = e.owner.clone().unwrap_or_else(|| unreachable!("a slot has an owner"));
                let renew_by = now + 30 * expect as i64;
                let loads = load.map(|l| format!("{:.1}/{:.1}", l[0], l[1])).unwrap_or_else(|| "unknown".into());
                let b = band(load, &r.setup.cfg);
                let host = o.host.clone();
                let eligible = work(host.as_deref(), None, b, ATTRIBUTION);
                let mut err = err_pre.clone();
                err.extend(r.setup.cfg.notes.iter().chain(r.setup.legacy_note.iter()).chain(notes.iter()).map(|n| format!("{}\n", n)));
                if eligible != "build" {
                    err.push_str(&format!("under the load-aware-scheduling skill this host builds no cargo here ({}): {}\n", host.as_deref().map(|h| format!("host {} has no passing attribution record", h)).unwrap_or_else(|| "no host CLI root".into()), b.work()));
                }
                let out = if r.json {
                    let doc = json!({"id": e.id, "what": e.what, "until": e.until, "renew_by": delphi_core::time::format_unix_millis(renew_by, 0), "owner": {"pid": o.pid, "started": o.started, "kind": o.kind}, "host": host, "band": b.key(), "work": eligible});
                    format!("{}\n", serde_json::to_string_pretty(&doc).unwrap_or_default())
                } else {
                    format!("slot {} taken: {}, ~{} min, renew by {} (owner {} {}, load {}), host {}\n", e.id, e.what, expect, hhmm(renew_by), o.kind, o.pid, loads, host.as_deref().unwrap_or("none"))
                };
                return Out { code: 0, out, err };
            }
            Ok((Err(Refusal::NoRoot(why)), notes)) => {
                let b = band(load, &r.setup.cfg);
                return refused(1, &notes, &format!("{}delphi forge slot take: no session root: {}. Nothing is recorded. Run no build under the skill until this host's layout is supported (an erratum adds its executable name); band {}: {}", err_pre, why, b.key(), b.work()));
            }
            Ok((Err(Refusal::Full(why)), notes)) => {
                if waited + POLL_SECS > r.wait_secs {
                    return refused(1, &notes, &format!("{}{}", err_pre, why));
                }
                if !said_waiting {
                    err_pre.push_str(&format!("waiting for a build slot (up to {} min)\n", r.wait_secs.div_ceil(60)));
                    said_waiting = true;
                }
                sleep(m, POLL_SECS);
                waited += POLL_SECS;
            }
            Err(e) => return refused(4, &[], &format!("delphi forge slot take: {}", e)),
        }
    }
}

/// `forge slot renew [<id>]` (§23.2.3 item 7, E1 item 1): moves `until` of the caller's own live entry; exit 3, with the slot
/// still renewed, when the band is not `build` (start no cargo).
pub fn renew(dir: &Path, id: Option<&str>, expect_min: Option<u32>, json: bool, setup: &Setup, now: i64, m: &dyn Machine) -> Out {
    if expect_min.is_some_and(|x| !(MIN_EXPECT_MIN..=forge_heavy::MAX_EXPECT_MIN).contains(&x)) {
        return refused(2, &[], "delphi forge slot renew: --expect is from 10m to 4h");
    }
    let load = m.load();
    let res = forge_heavy::with_register(dir, now, m, false, |file, acct, snap, _| {
        let me = match owner_walk(snap, &m.daemons(), m.my_pid()) {
            Ok(o) => o.key(),
            Err(why) => return Ok((Err(format!("no session root: {}", why)), false)),
        };
        let pos = match id {
            Some(id) => file.entries.iter().position(|e| e.id == id),
            None => file.entries.iter().rposition(|e| e.owner.as_ref().is_some_and(|o| o.key() == me)),
        };
        let Some(i) = pos else { return Ok((Err(format!("{}: take a slot again before the next cargo", id.map(|i| format!("no live slot {}", i)).unwrap_or_else(|| "this session holds no live slot".into()))), false)) };
        if file.entries[i].owner.as_ref().is_none_or(|o| o.key() != me) {
            return Ok((Err(format!("not yours: {} (another session's live entry; --by plays no part)", forge_heavy::describe(&file.entries[i], now))), false));
        }
        let e = &mut file.entries[i];
        if let Some(x) = expect_min {
            e.expect_min = x;
        }
        e.until = delphi_core::time::format_unix_millis(now + 2 * 60 * e.expect_min as i64, 0);
        let (eid, exp, until) = (e.id.clone(), e.expect_min, e.until.clone());
        let cap = capacity(file, acct, snap, setup);
        Ok((Ok((eid, exp, until, over_line(&cap, me))), true))
    });
    let b = band(load, &setup.cfg);
    match res {
        Ok((Ok((eid, exp, until, over)), notes)) => {
            let renew_by = now + 30 * exp as i64;
            let mut err: String = notes.iter().chain(over.iter()).map(|n| format!("{}\n", n)).collect();
            let code = if b == Band::Build { 0 } else { 3 };
            if code == 3 {
                err.push_str(&format!("band {}: start no cargo (the slot is kept; work only what the band allows: {})\n", b.key(), b.work()));
            }
            let out = if json {
                format!("{}\n", serde_json::to_string_pretty(&json!({"id": eid, "until": until, "renew_by": delphi_core::time::format_unix_millis(renew_by, 0), "band": b.key()})).unwrap_or_default())
            } else {
                format!("slot {} renewed: renew by {}, band {}\n", eid, hhmm(renew_by), b.key())
            };
            Out { code, out, err }
        }
        Ok((Err(why), notes)) => refused(1, &notes, &format!("delphi forge slot renew: refused: {}; band {}: {}", why, b.key(), b.work())),
        Err(e) => refused(4, &[], &format!("delphi forge slot renew: {}", e)),
    }
}

/// `forge slot release [<id>]` (§23.2.3 item 8): removes the caller's own entry, refused while it would leave the session's
/// build processes with fewer entries than they need.
pub fn release(dir: &Path, id: Option<&str>, json: bool, now: i64, m: &dyn Machine) -> Out {
    let res = forge_heavy::with_register(dir, now, m, false, |file, acct, snap, _| {
        let me = match owner_walk(snap, &m.daemons(), m.my_pid()) {
            Ok(o) => o.key(),
            Err(why) => return Ok((Err(format!("no session root: {}", why)), false)),
        };
        let pos = match id {
            Some(id) => file.entries.iter().position(|e| e.id == id),
            None => file.entries.iter().rposition(|e| e.owner.as_ref().is_some_and(|o| o.key() == me)),
        };
        let Some(i) = pos else { return Ok((Ok(None), false)) };
        if file.entries[i].owner.as_ref().is_none_or(|o| o.key() != me) {
            return Ok((Err(format!("not yours: {} (another session's live entry; it clears itself once its owner and its build processes have ended)", forge_heavy::describe(&file.entries[i], now))), false));
        }
        if let Some(why) = release_blocker(file, acct, snap, me, i) {
            return Ok((Err(why), false));
        }
        Ok((Ok(Some(file.entries.remove(i))), true))
    });
    match res {
        Ok((Ok(e), notes)) => {
            let line = match &e {
                Some(e) => format!("slot {} released: {} ({} min)", e.id, e.what, delphi_core::time::parse_rfc3339(&e.started).map(|s| (now - s).max(0) / 60).unwrap_or(0)),
                None => format!("{}; nothing to release", id.map(|i| format!("no slot {}", i)).unwrap_or_else(|| "this session holds no slot".into())),
            };
            let err: String = notes.iter().map(|n| format!("{}\n", n)).collect();
            let out = if json { format!("{}\n", serde_json::to_string_pretty(&json!({"released": e.as_ref().map(|e| &e.id), "line": line})).unwrap_or_default()) } else { format!("{}\n", line) };
            Out { code: 0, out, err }
        }
        Ok((Err(why), notes)) => refused(1, &notes, &format!("delphi forge slot release: refused: {}", why)),
        Err(e) => refused(4, &[], &format!("delphi forge slot release: {}", e)),
    }
}

// --------------------------------------------------------------------------------------------------------------- cargo config

/// What cargo's own configuration says (§23.2.1, a partial diagnostic): `build.jobs`, `build.incremental` and
/// `profile.dev.debug`, from `CARGO_BUILD_JOBS`, then `.cargo/config.toml` in `repo` and its parents, then
/// `<cargo_home>/config.toml`. Read only; nothing is written, created or locked.
#[derive(Debug, Default, PartialEq)]
pub struct CargoCfg {
    pub jobs: Option<i64>,
    pub incremental: Option<bool>,
    pub debug: Option<String>,
}

pub fn cargo_cfg(repo: &Path, cargo_home: &Path, env_jobs: Option<&str>) -> CargoCfg {
    let mut files: Vec<PathBuf> = repo.ancestors().map(|d| d.join(".cargo").join("config.toml")).collect();
    files.push(cargo_home.join("config.toml"));
    let mut c = CargoCfg { jobs: env_jobs.and_then(|v| v.trim().parse().ok()), ..CargoCfg::default() };
    for f in files {
        let Some(t) = std::fs::read_to_string(&f).ok().and_then(|s| s.parse::<toml::Table>().ok()) else { continue };
        let build = t.get("build").and_then(|b| b.as_table());
        if c.jobs.is_none() {
            c.jobs = build.and_then(|b| b.get("jobs")).and_then(|v| v.as_integer());
        }
        if c.incremental.is_none() {
            c.incremental = build.and_then(|b| b.get("incremental")).and_then(|v| v.as_bool());
        }
        if c.debug.is_none() {
            c.debug = t.get("profile").and_then(|p| p.get("dev")).and_then(|d| d.get("debug")).map(|v| v.to_string());
        }
    }
    c
}

/// The hint of §23.2.1 for `build.jobs`, or `None` when cargo's value is `build_jobs`.
pub fn jobs_hint(c: &CargoCfg, build_jobs: u32) -> Option<String> {
    match c.jobs {
        None => Some(format!("hint: cargo's build.jobs is unset; the operator may set [build] jobs = {} in ~/.cargo/config.toml (Delphi does not write it)", build_jobs)),
        Some(j) if j == build_jobs as i64 => None,
        Some(j) => Some(format!("hint: cargo's build.jobs is {}, and build_jobs is {}; the operator may set [build] jobs = {} in ~/.cargo/config.toml (Delphi does not write it)", j, build_jobs, build_jobs)),
    }
}

// --------------------------------------------------------------------------------------------------------------------- status

pub struct StatusReq<'a> {
    pub dir: &'a Path,
    pub repo: &'a Path,
    pub cargo_home: PathBuf,
    pub env_jobs: Option<String>,
    pub setup: &'a Setup,
    pub json: bool,
    pub now: i64,
}

fn src(auto: bool) -> &'static str {
    if auto { "auto" } else { "config" }
}

/// `forge slot status` (§23.2.2, §23.2.3): the band, the loads, the configuration, the capacity (a snapshot), the entries and the
/// cargo-configuration hint. Writes only the register's housekeeping.
pub fn status(r: &StatusReq, m: &dyn Machine) -> Out {
    let load = m.load();
    let c = &r.setup.cfg;
    let b = band(load, c);
    let res = forge_heavy::with_register(r.dir, r.now, m, false, |file, acct, snap, _| {
        let cap = capacity(file, acct, snap, r.setup);
        let rows: Vec<(Entry, bool, usize, usize)> = file
            .entries
            .iter()
            .map(|e| {
                let (n, k) = e.owner.as_ref().map(|o| (acct.builds(o.key()).len(), acct.top.get(&o.key()).map(|t| t.len()).unwrap_or(0))).unwrap_or((0, 0));
                (e.clone(), n > 0 && delphi_core::time::parse_rfc3339(&e.until).is_none_or(|u| u <= r.now), n, k)
            })
            .collect();
        Ok(((cap, rows, acct.unreadable.len()), false))
    });
    let ((cap, rows, unreadable), notes) = match res {
        Ok(x) => x,
        Err(e) => return refused(4, &[], &format!("delphi forge slot status: {}", e)),
    };
    let cc = cargo_cfg(r.repo, &r.cargo_home, r.env_jobs.as_deref());
    let hint = jobs_hint(&cc, c.build_jobs.0);
    let other_hint = (cc.incremental.is_none() || cc.debug.is_none()).then(|| "hint: [build] incremental = false and [profile.dev] debug = 0 in cargo's configuration match AGENTS.md's CARGO_INCREMENTAL=0 and CARGO_PROFILE_DEV_DEBUG=0 (the operator's to set; Delphi does not write it)".to_string());
    let advisory = rows.iter().any(|(e, ..)| e.admitted != Some(true));
    // Printed fields pass their patterns, as forge status's rows do (§16.2 item 5); a row that fails is dropped and counted.
    let shown = |e: &Entry| crate::forge_status::valid_id(&e.id) && forge_heavy::valid_holder(&e.by) && e.pid > 0 && delphi_core::time::parse_rfc3339(&e.started).is_some() && delphi_core::time::parse_rfc3339(&e.until).is_some() && (1..=forge_heavy::MAX_EXPECT_MIN).contains(&e.expect_min);
    let dropped = rows.iter().filter(|(e, ..)| !shown(e)).count();
    let rows: Vec<_> = rows.into_iter().filter(|(e, ..)| shown(e)).collect();
    let err: String = c.notes.iter().chain(r.setup.legacy_note.iter()).chain(notes.iter()).map(|n| format!("{}\n", n)).collect();
    let at = hhmmss(r.now);
    if r.json {
        let l = |i: usize| load.map(|l| json!((l[i] * 100.0).round() / 100.0)).unwrap_or(Value::Null);
        let kv = |v: Value, a: bool| json!({"value": v, "source": src(a)});
        let doc = json!({
            "at": delphi_core::time::format_unix_millis(r.now, 0),
            "band": b.key(),
            "load": {"one": l(0), "five": l(1), "fifteen": l(2)},
            "cores": c.cores,
            "config": {"build_slots": kv(json!(c.build_slots.0), c.build_slots.1), "build_load": kv(json!(c.build_load.0), c.build_load.1), "host_only_load": kv(json!(c.host_only_load.0), c.host_only_load.1), "build_jobs": kv(json!(c.build_jobs.0), c.build_jobs.1), "slot_expect_min": kv(json!(c.slot_expect_min.0), c.slot_expect_min.1)},
            "capacity": {"used": cap.used, "slots": cap.slots, "at": at, "snapshot": true},
            "entries": rows.iter().map(|(e, x, n, k)| json!({"id": e.id, "slot": e.slot == Some(true), "by": e.by, "what": forge_heavy::clean_what(&e.what), "owner": e.owner, "until": e.until, "expect_min": e.expect_min, "expired_still_running": x, "admitted": e.admitted == Some(true), "build_processes": n, "invocations": k})).collect::<Vec<_>>(),
            "over": cap.over.iter().map(|(k, kind, n, e)| json!({"kind": kind, "pid": k.0, "invocations": n, "entries": e})).collect::<Vec<_>>(),
            "unreserved": cap.unreserved.iter().map(|(k, kind, n)| json!({"kind": kind, "pid": k.0, "invocations": n})).collect::<Vec<_>>(),
            "legacy_unmatched": cap.legacy_unmatched.iter().map(|l| json!({"cli": l.cli, "slice": l.slice})).collect::<Vec<_>>(),
            "unreadable": unreadable,
            "cap_advisory": advisory,
            "legacy_unparsed": r.setup.legacy_unparsed,
            "legacy_note": r.setup.legacy_note,
            "dropped": dropped,
            "cargo_jobs": cc.jobs,
            "cargo_jobs_hint": hint,
        });
        return Out { code: 0, out: format!("{}\n", serde_json::to_string_pretty(&doc).unwrap_or_default()), err };
    }
    let mut out = format!("Delphi build slots on this machine. {}\n", crate::forge_status::HEADER);
    match load {
        Some([a, b5, c15]) => out.push_str(&format!("band {}: load {:.2} {:.2} {:.2} (1, 5, 15 min) on {} cores; {}\n", b.key(), a, b5, c15, c.cores, b.work())),
        None => out.push_str(&format!("band {}: the load cannot be read ({} cores)\n", b.key(), c.cores)),
    }
    out.push_str(&format!(
        "config: build_slots {} ({}), build_load {} ({}), host_only_load {} ({}), build_jobs {} ({}), slot_expect {}m ({})\n",
        c.build_slots.0, src(c.build_slots.1), c.build_load.0, src(c.build_load.1), c.host_only_load.0, src(c.host_only_load.1), c.build_jobs.0, src(c.build_jobs.1), c.slot_expect_min.0, src(c.slot_expect_min.1)
    ));
    out.push_str(&format!("capacity {}/{} at {}, a snapshot\n", cap.used, cap.slots, at));
    for (e, x, n, k) in &rows {
        let kind = if e.slot == Some(true) { "slot" } else { "heavy" };
        let owner = e.owner.as_ref().map(|o| format!("owner {} {}{}", o.kind, o.pid, o.host.as_ref().map(|h| format!(" ({})", h)).unwrap_or_default())).unwrap_or_else(|| format!("pid {}", e.pid));
        let state = if *x { "expired, still running".to_string() } else { format!("until {}", e.until) };
        let running = if *n > 0 { format!(" · its root runs {} cargo invocation(s), {} build process(es)", k, n) } else { String::new() };
        out.push_str(&format!("  {} {} · {} · {}{} · agent text (unverified): `{}` [agent · {}]\n", kind, e.id, owner, state, running, forge_heavy::clean_what(&e.what), e.by));
    }
    for (k, kind, n, e) in &cap.over {
        out.push_str(&format!("over: session {} {} runs {} cargo invocations under {} slot(s)\n", kind, k.0, n, e));
    }
    for (k, kind, n) in &cap.unreserved {
        out.push_str(&format!("unreserved: session {} {} runs {} cargo invocations with no slot\n", kind, k.0, n));
    }
    for l in &cap.legacy_unmatched {
        out.push_str(&format!("BUILD-SLOTS.md: {}: {} (no matching entry; counted)\n", l.cli, l.slice));
    }
    if r.setup.legacy_unparsed > 0 {
        out.push_str(&format!("BUILD-SLOTS.md: {} non-blank lines could not be read as `<cli>: <slice> start HH:MM` (not counted)\n", r.setup.legacy_unparsed));
    }
    if let Some(n) = &r.setup.legacy_note {
        out.push_str(&format!("{}\n", n));
    }
    if dropped > 0 {
        out.push_str(&format!("({} lines dropped: unreadable)\n", dropped));
    }
    if unreadable > 0 {
        out.push_str(&format!("{} processes could not be read (counted toward no slot)\n", unreadable));
    }
    if advisory {
        out.push_str("cap advisory: an older writer was seen\n");
    }
    for h in hint.iter().chain(other_hint.iter()) {
        out.push_str(&format!("{}\n", h));
    }
    Out { code: 0, out, err }
}

#[cfg(test)]
#[path = "forge_slots_tests.rs"]
mod tests;
