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

/// Whether any process of the group `pgid` is still there (test seam: tests reap a group and wait for it to be gone).
#[doc(hidden)]
pub fn group_alive(pgid: i32) -> bool {
    Group { pgid, start: None }.alive()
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
    Set(Disk),
    Clear,
    Unreadable,
}

/// A launch decided and recorded but whose process group is not yet published: its owner daemon, and the launch's id. A clear is
/// refused while any stands, whoever owns it, so a launch of another daemon of the home cannot be raced by a clear.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pending {
    id: String,
    owner: i32,
}

/// What the shared record says: the reason, the published groups and the launches not yet published. Every change reads it afresh under
/// the home lock and merges into it, so a stale writer cannot erase what another daemon recorded.
#[derive(Debug, Clone, Default)]
struct Disk {
    reason: String,
    groups: Vec<Group>,
    pending: Vec<Pending>,
}

#[derive(Default)]
struct St {
    set: bool,
    reason: String,
    inflight: usize,
    /// A launch's group could not be recorded: no clear while this stands.
    unpersisted: bool,
}

/// Why an app clear was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearRefused {
    /// Only an `app_button` action clears the taint.
    NotApp,
    /// A launch is decided and not yet exited.
    InFlight,
    /// A launch (of any daemon of the home) is recorded and its process group is not yet published, or could not be.
    Pending,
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

#[derive(PartialEq, Eq, Clone, Copy)]
enum Phase {
    Pending,
    Published,
    Stuck,
}

/// A decided unsandboxed launch, in flight until this is dropped. Its record carries a pending entry until its process group is
/// published; a guard dropped before that (the spawn failed) removes the entry, and one whose publication failed leaves it, which
/// blocks every clear.
pub struct LaunchGuard {
    taint: Arc<Taint>,
    id: String,
    phase: Arc<Mutex<Phase>>,
}

impl LaunchGuard {
    /// Hold `cmd`'s child before its program runs until its group is published (verified) to this launch's record, by a watcher thread
    /// (the spawn call does not return until the exec, so the caller cannot publish in between). Spawn, then call [`Self::settled`]: a
    /// group that cannot be published is killed having run nothing, and leaves the pending entry (no clear).
    pub fn gated(&self, cmd: &mut std::process::Command) -> Result<(), String> {
        let gate = Arc::new(self.taint.spawn_gate()?);
        gate.arm(cmd);
        let publish = self.publisher();
        gate.watch(publish);
        Ok(())
    }

    /// Publishes a group to this launch's record, setting the launch's phase; a group that cannot be published is killed (it has run
    /// nothing, being held by the gate).
    fn publisher(&self) -> impl Fn(i32) -> bool + Send + Sync + 'static {
        let (taint, id, phase) = (self.taint.clone(), self.id.clone(), self.phase.clone());
        move |pgid: i32| match taint.publish(&id, pgid) {
            Ok(()) => {
                *phase.lock().unwrap() = Phase::Published;
                true
            }
            Err(_) => {
                // the child is never released: the gate is told to deny, and it fails to start (no kill is relied on, and none sent: a
                // child killed in the gate would look to `spawn` like one that started)
                *phase.lock().unwrap() = Phase::Stuck;
                false
            }
        }
    }

    /// After the spawn: wait (briefly) for the watcher's publication; `Err` if the group could not be recorded (it was killed).
    pub fn settled(&self) -> Result<(), String> {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            match *self.phase.lock().unwrap() {
                Phase::Published => return Ok(()),
                Phase::Stuck => return Err("the process group could not be recorded in the taint record".into()),
                Phase::Pending => {}
            }
            if std::time::Instant::now() >= until {
                // uncertain (the child may yet be held): the pending entry stays, so no clear, until a reboot
                *self.phase.lock().unwrap() = Phase::Stuck;
                return Err("the process group was never published".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Publish the verified identity of the process group the launch started, before the child runs (the spawn gate holds it): from
    /// now on a clear is refused while it is alive, however long the child lives. An `Err` means the group could not be recorded or
    /// verified: the caller must kill it.
    pub fn track(&self, pgid: i32) -> Result<(), String> {
        let r = self.taint.publish(&self.id, pgid);
        *self.phase.lock().unwrap() = if r.is_ok() { Phase::Published } else { Phase::Stuck };
        r
    }

    pub fn taint(&self) -> Arc<Taint> {
        self.taint.clone()
    }
}

impl Drop for LaunchGuard {
    fn drop(&mut self) {
        if *self.phase.lock().unwrap() == Phase::Pending {
            // the spawn failed: nothing runs, so the pending entry goes
            let _ = self.taint.locked(|st| self.taint.mutate(st, |d| d.pending.retain(|p| p.id != self.id)));
        }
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

/// A child held between its fork and its exec until its process group is recorded in the home's record. The child writes its pid into
/// the gate's file and polls it for a release byte, which a watcher on the parent's side writes once the group is published; so a
/// process Delphi starts outside the sandbox runs no instruction of its program before the group that holds it is published (the
/// descriptor-closing `plain_command` closes inherited descriptors, so the gate is a path; a held `flock` would be inherited by the
/// held child itself). The file is removed when this drops.
pub struct SpawnGate {
    file: std::fs::File,
    path: PathBuf,
}

static NEXT_GATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl SpawnGate {
    /// A channel of this launch alone: its path carries a random nonce and is created exclusively, so a crashed launch's leftover (or a
    /// reused process id) can never be the channel of another.
    fn new(dir: &Path) -> std::io::Result<SpawnGate> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::create_dir_all(dir)?;
        let nonce = crate::approval_input::random_hex(16).ok_or_else(|| std::io::Error::other("no randomness for a gate nonce"))?;
        let path = dir.join(format!("spawn-gate-{}-{nonce}", std::process::id()));
        let file = std::fs::OpenOptions::new().create_new(true).read(true).write(true).mode(0o600).open(&path)?;
        Ok(SpawnGate { file, path })
    }

    /// The gate's path (for the tests that act as the child).
    #[doc(hidden)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Make `cmd`'s child wait, before it runs its program, until [`SpawnGate::release`].
    pub fn arm(&self, cmd: &mut std::process::Command) {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::process::CommandExt;
        let path = std::ffi::CString::new(self.path.as_os_str().as_bytes()).expect("a gate path has no NUL");
        // SAFETY: only async-signal-safe calls (open, write, getpid, flock, close) between the fork and the exec; the path is built
        // beforehand.
        unsafe {
            cmd.pre_exec(move || {
                let fd = libc::open(path.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
                if fd < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // tell the parent who is held (the spawn call itself does not return until the exec, which the gate delays)
                let pid = libc::getpid().to_ne_bytes();
                libc::write(fd, pid.as_ptr().cast(), pid.len());
                // wait for the release byte (a held lock would be inherited by this very child, so the gate is polled); a child never
                // released within a minute fails to start rather than run unpublished
                // `1` releases; anything else never does: `2` is the parent's denial (its publication failed), a gate file with no name
                // left (the parent is gone or dropped the channel) is a closed channel, and a minute without a release is a denial too
                let mut b = 0u8;
                let mut waited = 0u32;
                loop {
                    if libc::pread(fd, (&mut b as *mut u8).cast(), 1, 4) == 1 {
                        if b == 1 {
                            libc::close(fd);
                            return Ok(());
                        }
                        if b == 2 {
                            libc::close(fd);
                            return Err(std::io::Error::from_raw_os_error(libc::EACCES));
                        }
                    }
                    let mut st: libc::stat = std::mem::zeroed();
                    if libc::fstat(fd, &mut st) != 0 || st.st_nlink == 0 || waited >= 60_000 {
                        // the name may have gone just after the release byte was written: read the open descriptor once more before
                        // denying, so a release that happened is never lost to the unlink that followed it
                        if libc::pread(fd, (&mut b as *mut u8).cast(), 1, 4) == 1 && b == 1 {
                            libc::close(fd);
                            return Ok(());
                        }
                        libc::close(fd);
                        return Err(std::io::Error::from_raw_os_error(if waited >= 60_000 { libc::ETIMEDOUT } else { libc::EPIPE }));
                    }
                    libc::usleep(1000);
                    waited += 1;
                }
            });
        }
    }

    /// Watch for the held child's process id (it writes it before waiting), call `on_pid` with it, then let it run. A child that never
    /// arrives (the spawn failed) is given up on after 30 s and not released. The spawn call does not return until the exec, so this
    /// runs on its own thread.
    pub fn watch(self: Arc<Self>, on_pid: impl FnOnce(i32) -> bool + Send + 'static) {
        std::thread::spawn(move || {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while std::time::Instant::now() < until {
                if let Ok(b) = std::fs::read(&self.path) {
                    if b.len() >= 4 {
                        // released only once the group is durably published; otherwise the child is told it is denied
                        if on_pid(i32::from_ne_bytes([b[0], b[1], b[2], b[3]])) {
                            self.release();
                        } else {
                            self.deny();
                        }
                        return;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        });
    }

    /// Let the child run (its group is published).
    pub fn release(&self) {
        use std::os::unix::fs::FileExt;
        let _ = self.file.write_at(&[1], 4);
    }

    /// Tell the child it is denied: it fails to start and runs nothing.
    pub fn deny(&self) {
        use std::os::unix::fs::FileExt;
        let _ = self.file.write_at(&[2], 4);
    }
}

impl Drop for SpawnGate {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Launches decided for one process Delphi starts outside the sandbox, in flight until dropped (the process's owner holds it for the
/// process's whole life), with its process group published before the child runs.
pub struct ProcessLaunch {
    guards: Vec<LaunchGuard>,
    gate: Option<Arc<SpawnGate>>,
}

impl ProcessLaunch {
    /// Hold the child before its program runs until its group is published to every home's record (a watcher does that, since the
    /// spawn call does not return until the exec). Call on the command before it is spawned, then [`ProcessLaunch::settled`] after.
    pub fn arm(&self, cmd: &mut std::process::Command) {
        if let Some(g) = &self.gate {
            g.arm(cmd);
            let publishers: Vec<_> = self.guards.iter().map(|l| l.publisher()).collect();
            // every home's record must hold the group (all publishers run) before the child is released
            g.clone().watch(move |pid| publishers.iter().map(|p| p(pid)).collect::<Vec<bool>>().into_iter().all(|ok| ok));
        }
    }

    /// After the spawn: `Err` if any home's record could not take the group, so the caller must treat the child as killed (it has run
    /// nothing) and the pending entries stay, blocking every clear.
    pub fn settled(&self) -> Result<(), String> {
        self.guards.iter().try_for_each(|g| g.settled())
    }
}

/// Decide a launch of a process outside the sandbox on every home registered in this process: each record is written and fsynced
/// first, and if any cannot be, nothing starts.
pub fn launch_in_process(why: &str) -> Result<ProcessLaunch, String> {
    let live: Vec<Arc<Taint>> = REGISTERED.lock().unwrap().iter().filter_map(|(_, w)| w.upgrade()).collect();
    let mut guards = Vec::new();
    let mut gate = None;
    for t in live {
        guards.push(t.begin_launch(why)?);
        if gate.is_none() {
            gate = Some(Arc::new(t.spawn_gate()?));
        }
    }
    Ok(ProcessLaunch { guards, gate })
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
            Rec::Set(d) => {
                st.set = true;
                st.reason = d.reason;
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
                    let pending = v["pending"].as_array().into_iter().flatten().filter_map(|p| Some(Pending { id: p["id"].as_str()?.to_string(), owner: p["owner"].as_i64()? as i32 })).collect();
                    Rec::Set(Disk { reason: v["reason"].as_str().unwrap_or("an unsandboxed launch").to_string(), groups, pending })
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

    fn write_set(&self, d: &Disk) -> std::io::Result<()> {
        self.write_record(&json!({"state": "set", "boot": self.boot, "reason": d.reason, "at": now(), "groups": d.groups.iter().map(Group::json).collect::<Vec<_>>(), "pending": d.pending.iter().map(|p| json!({"id": p.id, "owner": p.owner})).collect::<Vec<_>>()}))
    }

    /// Read the record afresh (under the home lock), let `f` change it, and write it back: another daemon's groups and pending launches
    /// are merged, never overwritten. A record that cannot be read is an error (fail closed), not an empty one to write over. `why` is
    /// the reason a fresh record takes when there is none (missing, cleared, or of another boot).
    fn mutate_why(&self, st: &mut St, why: &str, f: impl FnOnce(&mut Disk)) -> std::io::Result<()> {
        let mut d = match self.read() {
            Rec::Set(d) => d,
            Rec::Missing | Rec::Clear => Disk { reason: if st.reason.is_empty() { why.to_string() } else { st.reason.clone() }, ..Disk::default() },
            Rec::Unreadable => return Err(std::io::Error::other("the taint record cannot be read, so it is not overwritten")),
        };
        f(&mut d);
        self.write_set(&d)?;
        st.set = true;
        if st.reason.is_empty() {
            st.reason = d.reason;
        }
        Ok(())
    }

    fn mutate(&self, st: &mut St, f: impl FnOnce(&mut Disk)) -> std::io::Result<()> {
        self.mutate_why(st, "an unsandboxed launch", f)
    }

    /// A gate that holds an unsandboxed child before it runs until its group is published (see [`SpawnGate`]).
    pub fn spawn_gate(&self) -> Result<SpawnGate, String> {
        SpawnGate::new(self.lock_path.parent().expect("a lock has a directory")).map_err(|e| format!("the spawn gate could not be made, so nothing starts: {e}"))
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
        // a random nonce as well as the process id and a counter: a crashed daemon's leftover entry and a reused pid can never share an id
        let nonce = crate::approval_input::random_hex(8).ok_or_else(|| "no randomness for a launch id, so nothing starts".to_string())?;
        let id = format!("{}-{}-{nonce}", std::process::id(), NEXT_GATE.fetch_add(1, Ordering::SeqCst));
        let owner = std::process::id() as i32;
        let wrote = self.locked(|st| {
            let line = json!({"event": "launch", "boot": self.boot, "reason": why, "at": now()});
            st.set = true;
            st.reason = why.to_string();
            // the launch is recorded as pending, merged into whatever the other daemons of the home recorded, and fsynced, before
            // anything is spawned: a clear by any daemon now sees it
            let wrote = self.append_launch(&line).and_then(|_| self.mutate_why(st, why, |d| d.pending.push(Pending { id: id.clone(), owner })));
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
        Ok(LaunchGuard { taint: self.clone(), id, phase: Arc::new(Mutex::new(Phase::Pending)) })
    }

    /// Publish a launch's process group in the shared record, with its leader's start time, merged with the other daemons' entries:
    /// the pending entry becomes the group. The identity must be verifiable (a start time that can be read): otherwise, or when the
    /// write fails, the pending entry stays and blocks every clear, and this is an error.
    fn publish(&self, id: &str, pgid: i32) -> Result<(), String> {
        let group = Group::of(pgid);
        let r = self.locked(|st| {
            if group.start.is_none() {
                st.unpersisted = true;
                return Err("the process group's identity could not be read".to_string());
            }
            let r = self.mutate(st, |d| {
                d.pending.retain(|p| p.id != id);
                if !d.groups.contains(&group) {
                    d.groups.push(group.clone());
                }
            });
            if r.is_err() {
                st.unpersisted = true;
            }
            r.map_err(|e| e.to_string())
        });
        match r {
            Ok(r) => r,
            Err(e) => {
                self.st.lock().unwrap().unpersisted = true;
                Err(e)
            }
        }
    }

    /// Clear the taint, which only an `app_button` action may do, while no launch is in flight, none is recorded and unpublished (by
    /// any daemon of the home), and no published process group is alive. The audit line is written first and must succeed.
    /// Returns the taint's reason, which the caller records with the clear.
    pub fn clear(&self, origin: OriginKind) -> Result<String, ClearRefused> {
        if origin != OriginKind::AppButton {
            return Err(ClearRefused::NotApp);
        }
        self.locked(|st| {
            if st.inflight > 0 {
                return Err(ClearRefused::InFlight);
            }
            let disk = match self.read() {
                Rec::Set(d) => d,
                Rec::Unreadable => return Err(ClearRefused::Io("the taint record cannot be read, so it is not cleared".into())),
                Rec::Missing | Rec::Clear => Disk { reason: st.reason.clone(), ..Disk::default() },
            };
            if !disk.pending.is_empty() || st.unpersisted {
                return Err(ClearRefused::Pending);
            }
            if disk.groups.iter().any(Group::alive) {
                return Err(ClearRefused::Alive);
            }
            let reason = disk.reason.clone();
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
        g.track(i32::MAX - 5).expect_err("a group whose identity cannot be read is not published");
        drop(g);
        assert_eq!(t.clear(OriginKind::AppButton), Err(ClearRefused::Pending), "an unpublished launch blocks the clear");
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
        g.track(unsafe { libc::getpgrp() }).unwrap();
        drop(g);
        assert_eq!(a.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the test's own group is alive");
    }

    #[test]
    fn spec_058_ac_a15_a_launch_in_one_daemon_blocks_a_clear_by_another_until_its_group_is_published_and_gone() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (Taint::open_on(d.path(), "b".into()), Taint::open_on(d.path(), "b".into()));
        let g = a.begin_launch("off").unwrap();
        assert_eq!(b.clear(OriginKind::AppButton), Err(ClearRefused::Pending), "the pending launch is in the shared record");
        // a real child, held by the gate until its group is published
        let mut cmd = std::process::Command::new("sleep");
        cmd.arg("30");
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        g.gated(&mut cmd).unwrap();
        let mut child = cmd.spawn().unwrap();
        g.settled().unwrap();
        assert_eq!(b.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the published group is alive");
        // a stale daemon's launch merges into the record: it does not erase the live group
        let stale = Taint::open_on(d.path(), "b".into());
        drop(stale.begin_launch("off again").unwrap());
        assert_eq!(b.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "a stale writer did not erase the group");
        // reap the group, not only its leader, and wait for it to be gone before the one clear
        unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
        child.wait().unwrap();
        drop(g);
        for _ in 0..200 {
            if !group_alive(child.id() as i32) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(b.clear(OriginKind::AppButton).unwrap(), "off");
    }

    /// A member of the group in its own process outlives the leader: the leader exiting does not free the clear.
    #[test]
    fn spec_058_ac_a15_a_a_group_member_that_outlives_the_leader_still_blocks_the_clear() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (Taint::open_on(d.path(), "b".into()), Taint::open_on(d.path(), "b".into()));
        let g = a.begin_launch("off").unwrap();
        let member = d.path().join("member.pid");
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg(format!("sleep 30 >/dev/null 2>&1 & echo $! > '{}'; exit 0", member.display()));
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        g.gated(&mut cmd).unwrap();
        let mut leader = cmd.spawn().unwrap();
        g.settled().unwrap();
        let pgid = leader.id() as i32;
        leader.wait().unwrap();
        drop(g);
        let pid: i32 = loop {
            if let Some(n) = std::fs::read_to_string(&member).ok().and_then(|t| t.trim().parse().ok()) {
                break n;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(group_alive(pgid), "the member {pid} keeps the group alive after the leader exited");
        assert_eq!(b.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the leader is gone, the member is not");
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
        for _ in 0..200 {
            if !group_alive(pgid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(b.clear(OriginKind::AppButton).unwrap(), "off");
    }

    #[test]
    fn spec_058_ac_a15_a_live_group_survives_a_restart_in_the_record_and_blocks_a_clear_by_the_new_daemon() {
        let d = tempfile::tempdir().unwrap();
        let first = Taint::open_on(d.path(), "b".into());
        let g = first.begin_launch("off").unwrap();
        g.track(unsafe { libc::getpgrp() }).unwrap();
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
    /// A real child process through the gate: held until its group is published, and only then does its program run; the record holds
    /// its group before the first instruction of the program.
    #[test]
    fn spec_058_ac_a15_a_child_process_runs_only_after_its_group_is_published() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        let g = t.begin_launch("off").unwrap();
        let (marker, seen) = (d.path().join("ran"), d.path().join("seen-in-record"));
        let record = t.record_path().to_path_buf();
        // the program itself reads the record: its own group must already be in it
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg(format!("grep -q '\"pgid\"' '{}' && touch '{}'; touch '{}'", record.display(), seen.display(), marker.display()));
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        g.gated(&mut cmd).unwrap();
        let mut child = cmd.spawn().unwrap();
        g.settled().unwrap();
        child.wait().unwrap();
        assert!(marker.exists(), "the released child ran");
        assert!(seen.exists(), "its group was in the record before its program ran: {}", std::fs::read_to_string(&record).unwrap_or_default());
        drop(g);
        assert_eq!(t.clear(OriginKind::AppButton).map(|_| ()), Ok(()), "a published, exited group no longer blocks the clear");
    }

    /// A publication that fails never releases the child: it is denied (the channel's answer, not a kill), runs nothing, and the pending
    /// entry stays so no daemon clears the taint.
    #[test]
    fn spec_058_ac_a15_a_child_is_never_released_when_its_publication_fails() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        let g = t.begin_launch("off").unwrap();
        let marker = d.path().join("ran");
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg(format!("touch '{}'", marker.display()));
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        g.gated(&mut cmd).unwrap();
        // the record can no longer be written: the group cannot be published
        let run = t.record_path().parent().unwrap().to_path_buf();
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o500)).unwrap();
        let spawned = cmd.spawn();
        let settled = g.settled();
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(spawned.is_err(), "the denied child never starts its program: {settled:?} {:?}", std::fs::read_to_string(t.record_path()));
        assert!(settled.is_err());
        assert!(!marker.exists(), "nothing ran");
        drop(g);
        assert_eq!(t.clear(OriginKind::AppButton), Err(ClearRefused::Pending), "the pending entry stays");
    }

    /// A channel that closes (its file is gone) denies the child; and two gates never share a path.
    #[test]
    fn spec_058_ac_a15_a_closed_channel_denies_the_child_and_each_launch_has_its_own() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        let (a, b) = (t.spawn_gate().unwrap(), t.spawn_gate().unwrap());
        assert_ne!(a.path(), b.path());
        let mut cmd = std::process::Command::new("true");
        a.arm(&mut cmd);
        let gate_path = a.path().to_path_buf();
        let handle = std::thread::spawn(move || cmd.spawn().map(|_| ()));
        // the held child writes its pid, then the parent drops the channel without a release
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::fs::metadata(&gate_path).map(|m| m.len()).unwrap_or(0) < 4 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        drop(a);
        assert!(handle.join().unwrap().is_err(), "a closed channel is a denial");
    }

    /// Durable pending ids carry a random nonce: two launches of one process never share one, and neither does a restarted process
    /// that reuses a process id.
    #[test]
    fn spec_058_ac_a15_a_pending_launch_ids_carry_a_nonce() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        let (a, b) = (t.begin_launch("[exec] one").unwrap(), t.begin_launch("[exec] two").unwrap());
        assert_ne!(a.id, b.id);
        assert_eq!(a.id.split('-').count(), 3, "pid, counter and nonce: {}", a.id);
        assert!(a.id.rsplit('-').next().is_some_and(|n| n.len() == 16 && n.chars().all(|c| c.is_ascii_hexdigit())));
        let rec = std::fs::read_to_string(t.record_path()).unwrap();
        assert!(rec.contains(&a.id) && rec.contains(&b.id), "both ids are in the durable record");
    }
}
