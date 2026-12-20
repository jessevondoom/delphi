//! The home-wide unsandboxed-launch taint (`specs/058` §27.3 item 4).
//!
//! **One home-wide lock** (a mutex, and `flock` on `run/unsandboxed-taint.lock` for the other daemons of the home) is held by the three
//! things that must not interleave: deciding an unsandboxed launch ([`Taint::begin_launch`]), deciding a terminal allow
//! ([`Taint::decide`], which the broker holds across its whole allow step) and clearing ([`Taint::clear`]). So an allow is decided
//! wholly before a launch's record or wholly after it, and a clear cannot race either.
//!
//! Before any process of this home runs outside the sandbox the record (with a ledger line) is written and fsynced under that lock. The
//! taint is sticky in memory for the daemon's lifetime, so editing or deleting the record does not clear it. A daemon that starts
//! reads it again: an unreadable or malformed record is set, a missing one is set when the launch ledger shows an unsandboxed launch
//! **or cannot be read**. The boot identifier clears a taint of an earlier boot. The record carries the process groups of the
//! unsandboxed launches with their leaders' start times, so a restarted daemon still refuses a clear while one is alive. The only
//! other clearing is [`Taint::clear`] by `app_button`, refused while a launch is in flight or a tracked group is alive, and refused
//! if its audit line cannot be written.
//!
//! It stops Delphi from offering terminal allows once it launched something it cannot contain. It does not bind a same-user process
//! outside the sandbox, which can rewrite any file of the home (§27.2).

use crate::approval_input::OriginKind;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// This machine's boot identifier, or empty when it cannot be read (a taint then is never cleared by a reboot).
pub fn boot_id() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().to_string()).unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 64];
        let mut len = buf.len();
        // SAFETY: the name is a NUL-terminated literal; `buf` is writable for `len` bytes, which sysctlbyname updates.
        let rc = unsafe { libc::sysctlbyname(c"kern.bootsessionuuid".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
        if rc != 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buf[..len]).trim_end_matches('\0').trim().to_string()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        String::new()
    }
}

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

    /// Alive unless the group is gone, or its id now belongs to another leader (a different start time). Unknown is alive.
    fn alive(&self) -> bool {
        // SAFETY: signal 0 only checks that the group exists.
        let exists = self.pgid > 1 && (unsafe { libc::killpg(self.pgid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM));
        exists && !matches!((self.start, delphi_core::peer::start_time(self.pgid)), (Some(a), Some(b)) if a != b)
    }

    fn json(&self) -> Value {
        json!({"pgid": self.pgid, "start": self.start})
    }
}

enum Rec {
    Missing,
    Set(String, Vec<Group>),
    Clear,
    Unreadable,
}

#[derive(Default)]
struct St {
    set: bool,
    reason: String,
    inflight: usize,
    groups: Vec<Group>,
    /// A tracked group could not be written to the record: no clear while this stands.
    unpersisted: bool,
}

/// Why an app clear was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearRefused {
    /// Only an `app_button` action clears the taint.
    NotApp,
    /// A launch is decided and not yet exited.
    InFlight,
    /// A process Delphi launched outside the sandbox, or its group, is still alive.
    Alive,
    /// The record, its audit line or the lock could not be written: nothing is cleared.
    Io(String),
}

pub struct Taint {
    path: PathBuf,
    lock_path: PathBuf,
    launches: PathBuf,
    boot: String,
    st: Mutex<St>,
    seam: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    fail_write: AtomicBool,
}

impl std::fmt::Debug for Taint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Taint").field("path", &self.path).finish_non_exhaustive()
    }
}

/// A decided unsandboxed launch, in flight until this is dropped (when its process group is tracked or the launch failed).
pub struct LaunchGuard {
    taint: Arc<Taint>,
}

impl LaunchGuard {
    /// Track a process group the launch started: from now on a clear is refused while it is alive, however long the child lives.
    pub fn track(&self, pgid: i32) {
        self.taint.track(pgid);
    }

    pub fn taint(&self) -> Arc<Taint> {
        self.taint.clone()
    }
}

impl Drop for LaunchGuard {
    fn drop(&mut self) {
        let mut st = self.taint.st.lock().unwrap();
        st.inflight = st.inflight.saturating_sub(1);
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ── the daemon's own launches of host CLIs ─────────────────────────────────────────────────────────────────────────────────

static REGISTERED: Mutex<Vec<(u64, std::sync::Weak<Taint>)>> = Mutex::new(Vec::new());
static NEXT_REG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// This process's registration of a home's taint: every launch of a host CLI ([`launch_in_process`]) taints the registered homes
/// until it is dropped. The daemon registers its home for its life ([`register_for_life`]); no seat launch can then forget the taint.
pub struct Registration(u64);

impl Drop for Registration {
    fn drop(&mut self) {
        REGISTERED.lock().unwrap().retain(|(id, _)| *id != self.0);
    }
}

pub fn register(t: &Arc<Taint>) -> Registration {
    let id = NEXT_REG.fetch_add(1, Ordering::SeqCst);
    REGISTERED.lock().unwrap().push((id, Arc::downgrade(t)));
    Registration(id)
}

pub fn register_for_life(t: &Arc<Taint>) {
    std::mem::forget(register(t));
}

/// Launches decided for one process Delphi starts outside the sandbox, in flight until dropped (the process's owner holds it for the
/// process's whole life), with its process group tracked.
pub struct ProcessLaunch {
    guards: Vec<LaunchGuard>,
}

impl ProcessLaunch {
    pub fn track(&self, pgid: i32) {
        for g in &self.guards {
            g.track(pgid);
        }
    }
}

/// Decide a launch of a process outside the sandbox on every home registered in this process: each record is written and fsynced
/// first, and if any cannot be, nothing starts.
pub fn launch_in_process(why: &str) -> Result<ProcessLaunch, String> {
    let live: Vec<Arc<Taint>> = REGISTERED.lock().unwrap().iter().filter_map(|(_, w)| w.upgrade()).collect();
    let mut guards = Vec::new();
    for t in live {
        guards.push(t.begin_launch(why)?);
    }
    Ok(ProcessLaunch { guards })
}

/// The held `flock` of the home's taint lock; released when dropped.
struct HomeLock {
    _file: std::fs::File,
}

impl Taint {
    /// The taint of `home`, read as a starting daemon reads it.
    pub fn open(home: &Path) -> Arc<Taint> {
        Self::open_on(home, boot_id())
    }

    pub(crate) fn open_on(home: &Path, boot: String) -> Arc<Taint> {
        let t = Taint {
            path: home.join("run/unsandboxed-taint.json"),
            lock_path: home.join("run/unsandboxed-taint.lock"),
            launches: home.join("ledger/unsandboxed-launches.jsonl"),
            boot,
            st: Mutex::new(St::default()),
            seam: Mutex::new(None),
            fail_write: AtomicBool::new(false),
        };
        {
            let mut st = t.st.lock().unwrap();
            match t.home_lock() {
                Ok(_h) => t.sync_from_disk(&mut st),
                Err(_) => {
                    st.set = true;
                    st.reason = "the taint lock cannot be taken".into();
                }
            }
        }
        Arc::new(t)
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

    /// Run `f` under the home-wide lock. A lock that cannot be taken sets the taint in memory and is an error: fail closed.
    fn locked<R>(&self, f: impl FnOnce(&mut St) -> R) -> Result<R, String> {
        let mut st = self.st.lock().unwrap();
        match self.home_lock() {
            Ok(_h) => Ok(f(&mut st)),
            Err(e) => {
                st.set = true;
                st.reason = format!("the taint lock cannot be taken: {e}");
                Err(st.reason.clone())
            }
        }
    }

    /// Take what the disk says, under the lock, when this daemon holds no taint of its own: a record of another daemon of the home, one
    /// that cannot be read, or a ledger that shows a launch (or cannot be read) where the record is missing.
    fn sync_from_disk(&self, st: &mut St) {
        match self.read() {
            Rec::Set(r, groups) => {
                st.set = true;
                st.reason = r;
                st.groups = groups;
            }
            Rec::Unreadable => {
                st.set = true;
                st.reason = "the taint record cannot be read".into();
            }
            Rec::Missing => match std::fs::metadata(&self.launches) {
                Ok(m) if m.len() > 0 => {
                    st.set = true;
                    st.reason = "the home's ledger shows an unsandboxed launch and the taint record is missing".into();
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    st.set = true;
                    st.reason = "the home's launch ledger cannot be read and the taint record is missing".into();
                }
            },
            Rec::Clear => {}
        }
    }

    fn read(&self) -> Rec {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Rec::Missing,
            Err(_) => return Rec::Unreadable,
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return Rec::Unreadable };
        match v["state"].as_str() {
            Some("clear") => Rec::Clear,
            Some("set") => {
                let theirs = v["boot"].as_str().unwrap_or("");
                // A reboot ends every process: a taint of another boot is cleared on read.
                if !theirs.is_empty() && !self.boot.is_empty() && theirs != self.boot {
                    Rec::Clear
                } else {
                    let groups = v["groups"].as_array().into_iter().flatten().filter_map(|g| Some(Group { pgid: g["pgid"].as_i64()? as i32, start: g["start"].as_u64() })).collect();
                    Rec::Set(v["reason"].as_str().unwrap_or("an unsandboxed launch").to_string(), groups)
                }
            }
            _ => Rec::Unreadable,
        }
    }

    fn write_record(&self, rec: &Value) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the taint write was made to fail"));
        }
        let dir = self.path.parent().expect("a record has a directory");
        std::fs::create_dir_all(dir)?;
        let tmp = self.path.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(rec.to_string().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &self.path)?;
        std::fs::File::open(dir)?.sync_all()
    }

    fn write_set(&self, st: &St) -> std::io::Result<()> {
        self.write_record(&json!({"state": "set", "boot": self.boot, "reason": st.reason, "at": now(), "groups": st.groups.iter().map(Group::json).collect::<Vec<_>>()}))
    }

    fn append_launch(&self, line: &Value) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the launch ledger write was made to fail"));
        }
        std::fs::create_dir_all(self.launches.parent().expect("a ledger has a directory"))?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.launches)?;
        f.write_all(format!("{line}\n").as_bytes())?;
        f.sync_all()
    }

    /// Decide something that must not interleave with a launch or a clear (a terminal allow): `f` runs under the home-wide lock and is
    /// told whether the home is clean (`Err` carries the taint's reason, or that the lock could not be taken). It must allow only on `Ok`.
    pub fn decide<R>(&self, f: impl FnOnce(Result<(), String>) -> R) -> R {
        let mut st = self.st.lock().unwrap();
        let _home = match self.home_lock() {
            Ok(h) => h,
            Err(e) => {
                st.set = true;
                st.reason = format!("the taint lock cannot be taken: {e}");
                return f(Err(st.reason.clone()));
            }
        };
        if !st.set {
            self.sync_from_disk(&mut st);
        }
        let state = if st.set { Err(st.reason.clone()) } else { Ok(()) };
        f(state)
    }

    /// Is the home tainted? `Err` carries the reason.
    pub fn check(&self) -> Result<(), String> {
        self.decide(|s| s)
    }

    /// Decide an unsandboxed launch: write and fsync the ledger line and the record, and set the taint, in one step under the home-wide
    /// lock. When either write fails (or the lock can't be taken) the taint is set anyway and the launch must not happen.
    pub fn begin_launch(self: &Arc<Self>, why: &str) -> Result<LaunchGuard, String> {
        let wrote = self.locked(|st| {
            let line = json!({"event": "launch", "boot": self.boot, "reason": why, "at": now()});
            st.set = true;
            st.reason = why.to_string();
            let wrote = self.append_launch(&line).and_then(|_| self.write_set(st));
            if wrote.is_ok() {
                st.inflight += 1;
            }
            wrote
        })?;
        wrote.map_err(|e| format!("the unsandboxed-launch taint could not be recorded, so nothing starts: {e}"))?;
        // The window between the record and the launch: a test holds it here, outside the lock so that the taint is seen.
        let seam = self.seam.lock().unwrap().clone();
        if let Some(f) = seam {
            f();
        }
        Ok(LaunchGuard { taint: self.clone() })
    }

    /// Track a process group of an unsandboxed launch, in memory and in the record: a clear is refused while it is alive, also after a
    /// restart. A group that could not be recorded blocks every clear.
    pub fn track(&self, pgid: i32) {
        let _ = self.locked(|st| {
            st.groups.push(Group::of(pgid));
            if self.write_set(st).is_err() {
                st.unpersisted = true;
            }
        });
    }

    /// Clear the taint, which only an `app_button` action may do, while no launch is in flight and no tracked process group (this
    /// daemon's, or one a daemon of this home recorded) is alive. The audit line is written first and must succeed.
    /// Returns the taint's reason, which the caller records with the clear.
    pub fn clear(&self, origin: OriginKind) -> Result<String, ClearRefused> {
        if origin != OriginKind::AppButton {
            return Err(ClearRefused::NotApp);
        }
        self.locked(|st| {
            if st.inflight > 0 {
                return Err(ClearRefused::InFlight);
            }
            if let Rec::Set(_, theirs) = self.read() {
                for g in theirs {
                    if !st.groups.contains(&g) {
                        st.groups.push(g);
                    }
                }
            }
            st.groups.retain(Group::alive);
            if !st.groups.is_empty() {
                return Err(ClearRefused::Alive);
            }
            if st.unpersisted {
                return Err(ClearRefused::Io("a launched process group could not be recorded, so it cannot be ruled out".into()));
            }
            let reason = st.reason.clone();
            self.append_launch(&json!({"event": "cleared", "by": "app_button", "boot": self.boot, "reason": reason, "at": now()})).map_err(|e| ClearRefused::Io(format!("the audit line could not be written: {e}")))?;
            self.write_record(&json!({"state": "clear", "boot": self.boot, "cleared_by": "app_button", "reason": reason, "at": now()})).map_err(|e| ClearRefused::Io(e.to_string()))?;
            st.set = false;
            st.reason.clear();
            Ok(reason)
        })
        .map_err(ClearRefused::Io)?
    }

    /// Test seams: a pause between the record and the launch, and a failing write.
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

    #[test]
    fn a_launch_is_recorded_before_it_starts_and_the_taint_is_sticky_until_the_app_clears_it() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "boot-1".into());
        assert!(t.check().is_ok());
        let g = t.begin_launch("[exec] sandbox is off").unwrap();
        assert!(d.path().join("run/unsandboxed-taint.json").exists());
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(t.check().is_err(), "deleting the record does not clear a running daemon's taint");
        std::fs::write(t.record_path(), "{\"state\":\"clear\"}").unwrap();
        assert!(t.check().is_err(), "nor does rewriting it");
        assert_eq!(t.clear(OriginKind::TtyConfirm), Err(ClearRefused::NotApp));
        assert_eq!(t.clear(OriginKind::AppButton), Err(ClearRefused::InFlight));
        g.track(i32::MAX - 5);
        drop(g);
        assert_eq!(t.clear(OriginKind::AppButton).unwrap(), "[exec] sandbox is off");
        assert!(t.check().is_ok());
    }

    #[test]
    fn a_failed_write_starts_nothing_and_leaves_the_home_tainted() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        t.fail_writes(true);
        assert!(t.begin_launch("x").is_err());
        assert!(t.check().is_err());
    }

    #[test]
    fn a_restart_reads_the_record_and_the_ledger_and_a_reboot_clears() {
        let d = tempfile::tempdir().unwrap();
        let first = Taint::open_on(d.path(), "b1".into());
        drop(first.begin_launch("off").unwrap());
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a restart in the same boot");
        assert!(Taint::open_on(d.path(), "b2".into()).check().is_ok(), "another boot: cleared on read");
        std::fs::remove_file(d.path().join("run/unsandboxed-taint.json")).unwrap();
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a deleted record where the ledger shows a launch");
        std::fs::create_dir_all(d.path().join("run")).unwrap();
        std::fs::write(d.path().join("run/unsandboxed-taint.json"), "not json").unwrap();
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a malformed record");
        let fresh = tempfile::tempdir().unwrap();
        assert!(Taint::open_on(fresh.path(), "b".into()).check().is_ok(), "a home that never launched outside the sandbox");
    }

    #[test]
    fn spec_058_ac_a15_a_ledger_that_cannot_be_read_is_a_taint_where_the_record_is_missing() {
        let d = tempfile::tempdir().unwrap();
        // the ledger path is a file under a file: its metadata fails with something other than "not found"
        std::fs::create_dir_all(d.path().join("ledger")).unwrap();
        std::fs::write(d.path().join("ledger/unsandboxed-launches.jsonl"), "x").unwrap();
        std::fs::remove_file(d.path().join("ledger/unsandboxed-launches.jsonl")).unwrap();
        std::fs::write(d.path().join("ledger/unsandboxed-launches.jsonl"), "").unwrap();
        // a ledger that is not a directory-walkable path: make `ledger` a file so the ledger's metadata is ENOTDIR
        let e = tempfile::tempdir().unwrap();
        std::fs::write(e.path().join("ledger"), "not a directory").unwrap();
        assert!(Taint::open_on(e.path(), "b".into()).check().is_err(), "a ledger whose metadata errors is read as a launch");
        assert!(Taint::open_on(d.path(), "b".into()).check().is_ok(), "an empty ledger is none");
    }

    #[test]
    fn another_daemon_of_the_home_taints_this_one_and_a_live_group_blocks_the_clear() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (Taint::open_on(d.path(), "b".into()), Taint::open_on(d.path(), "b".into()));
        let g = a.begin_launch("off").unwrap();
        assert!(b.check().is_err());
        g.track(unsafe { libc::getpgrp() });
        drop(g);
        assert_eq!(a.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the test's own group is alive");
    }

    #[test]
    fn spec_058_ac_a15_a_live_group_survives_a_restart_in_the_record_and_blocks_a_clear_by_the_new_daemon() {
        let d = tempfile::tempdir().unwrap();
        let first = Taint::open_on(d.path(), "b".into());
        let g = first.begin_launch("off").unwrap();
        g.track(unsafe { libc::getpgrp() });
        drop(g);
        drop(first);
        let second = Taint::open_on(d.path(), "b".into());
        assert!(second.check().is_err());
        assert_eq!(second.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the group the first daemon recorded is still alive");
        // a group whose id is now another leader's is not ours: its recorded start time differs
        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(other.path().join("run")).unwrap();
        let rec = json!({"state": "set", "boot": "b", "reason": "off", "groups": [{"pgid": unsafe { libc::getpgrp() }, "start": 1}]});
        std::fs::write(other.path().join("run/unsandboxed-taint.json"), rec.to_string()).unwrap();
        let reused = Taint::open_on(other.path(), "b".into());
        assert_eq!(reused.clear(OriginKind::AppButton).unwrap(), "off", "a reused id with another start time is not the launched group");
    }

    #[test]
    fn spec_058_ac_a15_a_clear_that_cannot_write_its_audit_line_clears_nothing() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        drop(t.begin_launch("off").unwrap());
        t.fail_writes(true);
        assert!(matches!(t.clear(OriginKind::AppButton), Err(ClearRefused::Io(_))));
        assert!(t.check().is_err(), "still tainted");
        t.fail_writes(false);
        assert_eq!(t.clear(OriginKind::AppButton).unwrap(), "off");
        let ledger = std::fs::read_to_string(t.launches_path()).unwrap();
        assert!(ledger.lines().last().unwrap().contains("\"cleared\""), "the clear is in the ledger: {ledger}");
    }

    #[test]
    fn spec_058_ac_a15_an_allow_is_decided_wholly_before_a_launch_or_wholly_after_it() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        let (entered_tx, entered_rx) = std::sync::mpsc::channel::<()>();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let t2 = t.clone();
        // an allow in its critical section, paused: the launch's record must wait for it
        let allow = std::thread::spawn(move || {
            t2.decide(|state| {
                assert!(state.is_ok());
                entered_tx.send(()).unwrap();
                go_rx.recv().unwrap();
                "decided"
            })
        });
        entered_rx.recv().unwrap();
        let t3 = t.clone();
        let started = std::sync::Arc::new(AtomicBool::new(false));
        let flag = started.clone();
        let launch = std::thread::spawn(move || {
            let g = t3.begin_launch("off").map(|_| ());
            flag.store(true, Ordering::SeqCst);
            g
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!started.load(Ordering::SeqCst), "the launch cannot be recorded while an allow is being decided");
        go_tx.send(()).unwrap();
        assert_eq!(allow.join().unwrap(), "decided", "the allow decided before the record");
        launch.join().unwrap().unwrap();
        assert!(t.decide(|s| s).is_err(), "an allow after the record sees the taint");
    }
}
