//! The home's live unsandboxed-launch record (`specs/058` §28, A16).
//!
//! While a process group that a daemon of this home launched outside the sandbox is alive, or such a launch is in flight (decided, its
//! group not yet recorded), the terminal "yes" is refused (`sandbox_off`). Nothing is sticky: once every recorded group has exited the
//! "yes" works again, with no reboot and no clear.
//!
//! One home-wide lock (`flock` on `run/unsandboxed-taint.lock`) is taken by deciding a launch ([`Taint::begin_launch`]), recording its
//! group ([`LaunchGuard::track`]) and deciding a terminal allow ([`Taint::decide`], which the broker holds across its allow step), so an
//! allow is decided wholly before a launch's record or wholly after it. The record (`run/unsandboxed-taint.json`: the groups, each with
//! its leader's start time, and the launches in flight) is written and fsynced before the child runs; if it cannot be, there is no launch.
//!
//! Each launch also appends to a ledger (`ledger/unsandboxed-launches.jsonl`): a `launch` line, then a `group` line (or an `abandoned`
//! one when nothing started). A record that is missing, unreadable or malformed is rebuilt from it: a group it names that is alive, or a
//! launch with neither line, refuses; a ledger that cannot be read refuses. It does not bind a same-user process outside the sandbox,
//! which can rewrite any file of the home (§27.2, §28.3).

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A process group of an unsandboxed launch, with the start time of its leader so a reused id is not taken for it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Group {
    pgid: i32,
    start: Option<u64>,
}

impl Group {
    fn of(pgid: i32) -> Group {
        Group { pgid, start: delphi_core::peer::start_time(pgid) }
    }

    /// Alive while any process of the group is, unless its id now belongs to another leader (a different start time). Unknown is alive.
    fn alive(&self) -> bool {
        // SAFETY: signal 0 only checks that the group exists.
        let exists = self.pgid > 1 && (unsafe { libc::killpg(self.pgid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM));
        exists && !matches!((self.start, delphi_core::peer::start_time(self.pgid)), (Some(a), Some(b)) if a != b)
    }
}

/// What the record says: the groups launched outside the sandbox and the launches (by id) whose group is not yet recorded.
#[derive(Debug, Clone, Default)]
struct Disk {
    groups: Vec<Group>,
    pending: Vec<String>,
}

pub struct Taint {
    path: PathBuf,
    lock_path: PathBuf,
    launches: PathBuf,
    seam: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    fail_write: AtomicBool,
}

impl std::fmt::Debug for Taint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Taint").field("path", &self.path).finish_non_exhaustive()
    }
}

/// A decided unsandboxed launch, in flight until its group is recorded ([`LaunchGuard::track`]). One dropped before that (the spawn
/// failed) is closed in the ledger and removed from the record; one whose group could not be recorded stays, and refuses.
pub struct LaunchGuard {
    taint: Arc<Taint>,
    id: String,
    tracked: AtomicBool,
}

impl LaunchGuard {
    /// Record the process group the launch started (with its leader's start time). `Err` means it could not be recorded: the caller
    /// must kill the group, and the launch stays in flight.
    pub fn track(&self, pgid: i32) -> Result<(), String> {
        self.tracked.store(true, Ordering::SeqCst);
        let group = Group::of(pgid);
        self.taint
            .locked(|| {
                self.taint.append_ledger(&json!({"event": "group", "id": self.id, "pgid": group.pgid, "start": group.start, "at": now()})).map_err(|e| e.to_string())?;
                self.taint.mutate(|d| {
                    d.pending.retain(|p| *p != self.id);
                    if !d.groups.contains(&group) {
                        d.groups.push(group.clone());
                    }
                })
            })
            .and_then(|r| r)
    }
}

impl Drop for LaunchGuard {
    fn drop(&mut self) {
        if !self.tracked.load(Ordering::SeqCst) {
            let _ = self.taint.locked(|| {
                self.taint.append_ledger(&json!({"event": "abandoned", "id": self.id, "at": now()})).map_err(|e| e.to_string())?;
                self.taint.mutate(|d| d.pending.retain(|p| *p != self.id))
            });
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ── the daemon's own launches of host CLIs ─────────────────────────────────────────────────────────────────────────────────

static REGISTERED: Mutex<Vec<(u64, std::sync::Weak<Taint>, Scope)>> = Mutex::new(Vec::new());
static NEXT_REG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Which launches a registration records: in Delphi, every launch of the process ([`Scope`] is empty and every scope matches).
#[cfg(not(test))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Scope;

#[cfg(not(test))]
fn scope() -> Scope {
    Scope
}

/// Under test, the thread that registered: each test runs on a thread of its own, and a test's launches are made from its own
/// thread (the body of a `#[tokio::test]`, of either flavour, is polled on it), so a test's home records its own launches and not
/// those of the tests running beside it in the same binary. Without this, one test's launch in flight was a `pending` entry in the
/// record of another (`harness::tests::a_host_cli_is_recorded_before_it_spawns_and_refuses_the_terminal_yes_only_while_it_lives`),
/// and every daemon a test boots registers its home for life and would take every other test's host CLI as its own.
#[cfg(test)]
type Scope = std::thread::ThreadId;

#[cfg(test)]
fn scope() -> Scope {
    std::thread::current().id()
}

/// This process's registration of a home's record: every launch of a host CLI ([`launch_in_process`]) is recorded in the registered
/// homes until it is dropped. The daemon registers its home for its life ([`register_for_life`]), so no seat launch can forget it.
pub struct Registration(u64);

impl Drop for Registration {
    fn drop(&mut self) {
        REGISTERED.lock().unwrap().retain(|(id, _, _)| *id != self.0);
    }
}

pub fn register(t: &Arc<Taint>) -> Registration {
    let id = NEXT_REG.fetch_add(1, Ordering::SeqCst);
    REGISTERED.lock().unwrap().push((id, Arc::downgrade(t), scope()));
    Registration(id)
}

pub fn register_for_life(t: &Arc<Taint>) {
    std::mem::forget(register(t));
}

/// Launches decided, one per registered home, for one process Delphi starts outside the sandbox.
pub struct ProcessLaunch {
    guards: Vec<LaunchGuard>,
}

impl ProcessLaunch {
    /// Record the started group in every home's record; `Err` if any could not take it (the caller kills the group).
    pub fn track(&self, pgid: i32) -> Result<(), String> {
        let mut out = Ok(());
        for g in &self.guards {
            let r = g.track(pgid);
            out = out.and(r);
        }
        out
    }
}

/// Decide a launch of a process outside the sandbox on every home registered in this process: each record is written and fsynced
/// first, and if any cannot be, nothing starts.
pub fn launch_in_process(why: &str) -> Result<ProcessLaunch, String> {
    let here = scope();
    let live: Vec<Arc<Taint>> = REGISTERED.lock().unwrap().iter().filter(|(_, _, s)| *s == here).filter_map(|(_, w, _)| w.upgrade()).collect();
    Ok(ProcessLaunch { guards: live.iter().map(|t| t.begin_launch(why)).collect::<Result<_, _>>()? })
}

/// The held `flock` of the home's lock; released when dropped.
struct HomeLock {
    _file: std::fs::File,
}

impl Taint {
    pub fn open(home: &Path) -> Arc<Taint> {
        Arc::new(Taint {
            path: home.join("run/unsandboxed-taint.json"),
            lock_path: home.join("run/unsandboxed-taint.lock"),
            launches: home.join("ledger/unsandboxed-launches.jsonl"),
            seam: Mutex::new(None),
            fail_write: AtomicBool::new(false),
        })
    }

    /// Run `f` under the home-wide lock. A lock that cannot be taken is an error: fail closed.
    fn locked<R>(&self, f: impl FnOnce() -> R) -> Result<R, String> {
        let _h = self.home_lock().map_err(|e| format!("the home's launch lock cannot be taken: {e}"))?;
        Ok(f())
    }

    fn home_lock(&self) -> std::io::Result<HomeLock> {
        use std::os::fd::AsRawFd;
        std::fs::create_dir_all(self.lock_path.parent().expect("a lock has a directory"))?;
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&self.lock_path)?;
        // SAFETY: a valid descriptor; blocks until the lock is ours, and is released when the file closes.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(HomeLock { _file: file })
    }

    /// The record, or `None` when it is missing, unreadable or malformed.
    fn read_record(&self) -> Option<Disk> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.path).ok()?).ok()?;
        let groups = v["groups"].as_array()?.iter().map(|g| Some(Group { pgid: g["pgid"].as_i64()? as i32, start: g["start"].as_u64() })).collect::<Option<_>>()?;
        let pending = v["pending"].as_array()?.iter().map(|p| p.as_str().map(String::from)).collect::<Option<_>>()?;
        Some(Disk { groups, pending })
    }

    /// Liveness rebuilt from the ledger when the record is lost: the groups it names that are alive, and the launches that never
    /// settled. A ledger that cannot be read or parsed is an error (refuse); a missing one means nothing was ever launched.
    fn rebuild(&self) -> Result<Disk, String> {
        let text = match std::fs::read_to_string(&self.launches) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Disk::default()),
            Err(e) => return Err(format!("the launch record is lost and the launch ledger cannot be read: {e}")),
        };
        let (mut launched, mut settled, mut groups) = (Vec::new(), Vec::<String>::new(), Vec::new());
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let v: Value = serde_json::from_str(line).map_err(|_| "the launch record is lost and the launch ledger is malformed".to_string())?;
            let id = v["id"].as_str().ok_or("the launch ledger has a line with no launch id")?.to_string();
            match v["event"].as_str() {
                Some("launch") => launched.push(id),
                Some("group") => {
                    groups.push(Group { pgid: v["pgid"].as_i64().ok_or("the launch ledger has a group line with no group id")? as i32, start: v["start"].as_u64() });
                    settled.push(id);
                }
                Some("abandoned") => settled.push(id),
                _ => return Err("the launch record is lost and the launch ledger has a line it cannot read".into()),
            }
        }
        launched.retain(|id| !settled.contains(id));
        groups.retain(Group::alive);
        Ok(Disk { groups, pending: launched })
    }

    /// What the home says now, under the lock: the record, or the ledger's rebuild of it.
    fn state(&self) -> Result<Disk, String> {
        match self.read_record() {
            Some(d) => Ok(d),
            None => self.rebuild(),
        }
    }

    fn write_record(&self, d: &Disk) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the launch record write was made to fail"));
        }
        let dir = self.path.parent().expect("a record has a directory");
        std::fs::create_dir_all(dir)?;
        let rec = json!({"groups": d.groups.iter().map(|g| json!({"pgid": g.pgid, "start": g.start})).collect::<Vec<_>>(), "pending": d.pending});
        let tmp = self.path.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(rec.to_string().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &self.path)?;
        std::fs::File::open(dir)?.sync_all()
    }

    /// Read the home's state afresh (under the lock), let `f` change it (groups that have exited are dropped), and write it back: other
    /// daemons' entries are merged, never overwritten. Call under [`Self::locked`].
    fn mutate(&self, f: impl FnOnce(&mut Disk)) -> Result<(), String> {
        let mut d = self.state()?;
        d.groups.retain(Group::alive);
        f(&mut d);
        self.write_record(&d).map_err(|e| e.to_string())
    }

    fn append_ledger(&self, line: &Value) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the launch ledger write was made to fail"));
        }
        std::fs::create_dir_all(self.launches.parent().expect("a ledger has a directory"))?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.launches)?;
        f.write_all(format!("{line}\n").as_bytes())?;
        f.sync_all()
    }

    /// Decide something that must not interleave with a launch (a terminal allow): `f` runs under the home-wide lock and is told whether
    /// the home has a launch live (`Err` carries why, or that it could not be told). It must allow only on `Ok`.
    pub fn decide<R>(&self, f: impl FnOnce(Result<(), String>) -> R) -> R {
        let _home = match self.home_lock() {
            Ok(h) => h,
            Err(e) => return f(Err(format!("the home's launch lock cannot be taken: {e}"))),
        };
        f(self.state().and_then(|d| {
            if !d.pending.is_empty() {
                Err("an unsandboxed launch is in flight".to_string())
            } else if d.groups.iter().any(Group::alive) {
                Err("a process Delphi launched outside the sandbox is still running".to_string())
            } else {
                Ok(())
            }
        }))
    }

    /// Is a launch outside the sandbox live? `Err` carries why.
    pub fn check(&self) -> Result<(), String> {
        self.decide(|s| s)
    }

    /// Decide an unsandboxed launch: write and fsync the ledger line and the record, in flight, under the home-wide lock. When either
    /// write fails (or the lock can't be taken) the launch must not happen.
    pub fn begin_launch(self: &Arc<Self>, why: &str) -> Result<LaunchGuard, String> {
        let nonce = crate::approval_input::random_hex(8).ok_or_else(|| "no randomness for a launch id, so nothing starts".to_string())?;
        let id = format!("{}-{nonce}", std::process::id());
        let wrote = self.locked(|| {
            self.append_ledger(&json!({"event": "launch", "id": id, "reason": why, "at": now()})).map_err(|e| e.to_string())?;
            self.mutate(|d| {
                if !d.pending.contains(&id) {
                    d.pending.push(id.clone());
                }
            })
            .inspect_err(|_| {
                let _ = self.append_ledger(&json!({"event": "abandoned", "id": id, "at": now()}));
            })
        });
        wrote.and_then(|r| r).map_err(|e| format!("the unsandboxed launch could not be recorded, so nothing starts: {e}"))?;
        // The window between the record and the child: a test holds it here, outside the lock so that the launch is seen.
        let seam = self.seam.lock().unwrap().clone();
        if let Some(f) = seam {
            f();
        }
        Ok(LaunchGuard { taint: self.clone(), id, tracked: AtomicBool::new(false) })
    }

    /// Test seams: a pause between the record and the child, and a failing write.
    #[doc(hidden)]
    pub fn set_seam(&self, f: Option<Arc<dyn Fn() + Send + Sync>>) {
        *self.seam.lock().unwrap() = f;
    }

    #[doc(hidden)]
    pub fn fail_writes(&self, on: bool) {
        self.fail_write.store(on, Ordering::SeqCst);
    }

    /// The record's path, for the tests that edit it.
    #[doc(hidden)]
    pub fn record_path(&self) -> &Path {
        &self.path
    }

    /// The launch ledger's path, for the tests that edit it.
    #[doc(hidden)]
    pub fn launches_path(&self) -> &Path {
        &self.launches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;

    fn wait_gone(pgid: i32) {
        for _ in 0..200 {
            if !(Group { pgid, start: None }).alive() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("group {pgid} did not exit");
    }

    fn sleeper() -> std::process::Child {
        std::process::Command::new("sleep").arg("30").process_group(0).spawn().unwrap()
    }

    fn reap(mut c: std::process::Child) {
        unsafe { libc::killpg(c.id() as i32, libc::SIGKILL) };
        c.wait().unwrap();
        wait_gone(c.id() as i32);
    }

    /// AC-A16-1: in flight and alive refuse; once the group has exited the home is clean again, with no clear.
    #[test]
    fn a_launch_in_flight_and_a_live_group_refuse_and_an_exited_one_does_not() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (Taint::open(d.path()), Taint::open(d.path()));
        assert!(b.check().is_ok());
        let g = a.begin_launch("off").unwrap();
        assert!(b.check().is_err(), "in flight, seen by another daemon of the home");
        let child = sleeper();
        g.track(child.id() as i32).unwrap();
        assert!(b.check().is_err(), "its group is alive");
        reap(child);
        assert!(b.check().is_ok(), "exited: the terminal yes is back, with no reboot and no clear");
    }

    #[test]
    fn a_failed_write_starts_nothing_and_leaves_nothing_in_flight() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        t.fail_writes(true);
        assert!(t.begin_launch("off").is_err());
        t.fail_writes(false);
        assert!(t.check().is_ok());
    }

    #[test]
    fn a_launch_whose_spawn_failed_is_closed() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        drop(t.begin_launch("off").unwrap());
        assert!(t.check().is_ok());
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(t.check().is_ok(), "and closed in the ledger too");
    }

    /// A member of the group in its own process outlives the leader: the leader exiting does not end the refusal.
    #[test]
    fn a_group_member_that_outlives_the_leader_still_refuses() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        let g = t.begin_launch("off").unwrap();
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg("sleep 30 >/dev/null 2>&1 & exit 0").process_group(0);
        let mut leader = cmd.spawn().unwrap();
        let pgid = leader.id() as i32;
        g.track(pgid).unwrap();
        leader.wait().unwrap();
        assert!(t.check().is_err(), "the leader is gone, its member is not");
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
        wait_gone(pgid);
        assert!(t.check().is_ok());
    }

    /// A lost record is not a clean home: liveness comes back from the ledger.
    #[test]
    fn a_lost_record_is_rebuilt_from_the_ledger() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        let g = t.begin_launch("off").unwrap();
        let child = sleeper();
        g.track(child.id() as i32).unwrap();
        // deleted, and rewritten as junk: a restarted daemon still refuses while the group is alive
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(Taint::open(d.path()).check().is_err());
        std::fs::write(t.record_path(), "not json").unwrap();
        assert!(Taint::open(d.path()).check().is_err());
        reap(child);
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(Taint::open(d.path()).check().is_ok(), "every group the ledger names has exited");
    }

    #[test]
    fn a_launch_that_never_settled_and_an_unreadable_ledger_refuse_when_the_record_is_lost() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        let g = t.begin_launch("off").unwrap();
        std::mem::forget(g); // a daemon that died before it recorded the group
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(Taint::open(d.path()).check().is_err(), "an unsettled launch entry");
        std::fs::remove_file(t.launches_path()).unwrap();
        std::fs::create_dir(t.launches_path()).unwrap();
        assert!(Taint::open(d.path()).check().is_err(), "the record and the ledger are both unreadable");
        std::fs::remove_dir(t.launches_path()).unwrap();
        std::fs::write(t.launches_path(), "{not json\n").unwrap();
        assert!(Taint::open(d.path()).check().is_err(), "a malformed ledger");
    }

    /// A launch is decided on every home registered with it, and under test only on those its own test registered: a launch made
    /// on another test's thread is never in flight in this test's record.
    #[test]
    fn a_launch_is_decided_on_every_home_registered_with_it_and_under_test_on_no_other_tests() {
        let (d1, d2, d3) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (a, b) = (Taint::open(d1.path()), Taint::open(d2.path()));
        let (_ra, _rb) = (register(&a), register(&b));
        let launch = launch_in_process("off").unwrap();
        assert!(a.check().is_err() && b.check().is_err(), "in flight in both homes");
        drop(launch);
        assert!(a.check().is_ok() && b.check().is_ok());
        let other = Taint::open(d3.path());
        let held = {
            let other = other.clone();
            std::thread::spawn(move || register(&other)).join().unwrap()
        };
        let launch = launch_in_process("off").unwrap();
        assert!(a.check().is_err() && other.check().is_ok(), "another test's home records none of this test's launches");
        drop((launch, held));
    }

    /// A group that cannot be recorded leaves the launch in flight: it refuses.
    #[test]
    fn a_group_that_cannot_be_recorded_leaves_the_launch_in_flight() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open(d.path());
        let g = t.begin_launch("off").unwrap();
        let child = sleeper();
        t.fail_writes(true);
        assert!(g.track(child.id() as i32).is_err());
        t.fail_writes(false);
        drop(g);
        assert!(t.check().is_err());
        reap(child);
    }
}
