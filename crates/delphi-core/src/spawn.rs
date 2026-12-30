//! Race-free daemon start (`specs/005` §2.1 item 1; `specs/137` §4.2).
//!
//! [`start`], the one starter: connect; on failure take the workspace's **start lock** (`<h>.start.lock`, which serializes launchers;
//! polled, attaching whenever a daemon answers), connect again, and only then start one **attempt**: a public id and a secret, the
//! secret in the attempt's 0600 handoff file ([`crate::handoff`]). The daemon takes the **workspace lock by path** itself (a second
//! daemon exits 4) and clears stale sockets and presence files as its holder. It is ready when its presence file and a `hello` carry
//! the attempt id; the one `hello` that presents the secret gets the console token. A failed attempt removes only its own job and
//! handoff file. PID files are not used.
//!
//! An operator-authorized run (spec 092) keeps the direct path, [`connect_or_spawn_granted`]: the launcher holds the workspace lock
//! and passes the locked descriptor, a readiness pipe and the grant pipe across `exec`.

use crate::client::{Client, ClientError};
use crate::proto::Scope;
use crate::starter::Backend;
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const READY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a launcher waits for a peer launcher or a starting daemon, beyond the readiness timeout.
pub const LAUNCH_WAIT: Duration = Duration::from_secs(5);
/// How long a start attempt may take to become ready, and how long its secret is good for (`specs/137` §4.2 item 4). Longer than
/// [`READY_TIMEOUT`]: a service manager adds its own start-up.
pub const START_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a start waits for a daemon that was told to stop to let go of the workspace lock. It closes its sockets first and exits
/// only after it has ended a running apply and removed its files, so for a moment no daemon answers and the lock is still held.
pub const RELEASE_WAIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Layout {
    pub run_dir: PathBuf,
    pub sock: PathBuf,
    /// The read-only socket the Narrator attaches to (`D-25`).
    pub narrator_sock: PathBuf,
    /// The socket a relay attaches to (`specs/014`): approval cards out, answers in, nothing else.
    pub relay_sock: PathBuf,
    pub host_sock: PathBuf,
    /// The socket the desktop app proves its key on (`specs/120` §3).
    pub app_sock: PathBuf,
    pub lock: PathBuf,
    pub log: PathBuf,
    /// The presence file the daemon writes once ready (`specs/130` §2).
    pub presence: PathBuf,
}

/// 12 hex characters of the blake3 hash of the *canonical* workspace path (short enough for the
/// platform's Unix-socket path limit).
pub fn workspace_hash(workspace: &Path) -> io::Result<String> {
    let canon = fs::canonicalize(workspace)?;
    Ok(blake3::hash(canon.as_os_str().as_encoded_bytes()).to_hex()[..12].to_string())
}

pub fn layout(home: &Path, workspace: &Path) -> io::Result<Layout> {
    let h = workspace_hash(workspace)?;
    let run_dir = home.join("run");
    Ok(Layout {
        sock: run_dir.join(format!("{}.sock", h)),
        narrator_sock: run_dir.join(format!("{}.narrator.sock", h)),
        relay_sock: run_dir.join(format!("{}.relay.sock", h)),
        host_sock: run_dir.join(format!("{}.host.sock", h)),
        app_sock: run_dir.join(format!("{}.app.sock", h)),
        lock: run_dir.join(format!("{}.lock", h)),
        log: run_dir.join(format!("{}.log", h)),
        presence: run_dir.join(format!("{}.json", h)),
        run_dir,
    })
}

/// Create `run/` with mode 0700 (and tighten it if it already exists).
pub fn ensure_run_dir(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

pub struct Attached {
    pub client: Client,
    pub scope: Scope,
    /// Set when this call started the daemon.
    pub spawned: bool,
    pub daemon_pid: u64,
    /// The release the daemon is running (from its `hello`).
    pub daemon_version: String,
    /// Set when this call found a daemon of another release, idle, and replaced it: the old version.
    pub replaced: Option<String>,
    /// Set when the daemon is another release but busy (a task or approval is waiting), so it was left running.
    pub stale: bool,
    /// The capability token, for opening further connections as the same console.
    pub token: String,
    pub sock: PathBuf,
    /// The daemon's `hello` reply: with `seat` and the daemon's `instance` when a claim was granted (`specs/136` §3.2 item 2).
    pub hello: Value,
}

pub struct SpawnOptions<'a> {
    pub home: &'a Path,
    pub workspace: &'a Path,
    /// Path of the `delphi-core` binary to exec.
    pub daemon_exe: &'a Path,
    /// Extra arguments for the daemon (tests only).
    pub extra_args: Vec<String>,
    /// Arguments before `--daemon` (`delphi` runs the daemon as `delphi __core --daemon …`).
    pub prefix_args: Vec<String>,
    /// The release to compare the daemon against (tests only; `None` means this build's version).
    pub own_version: Option<&'a str>,
}

fn flock(file: &File, op: libc::c_int) -> io::Result<()> {
    if unsafe { libc::flock(file.as_raw_fd(), op) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Is the workspace lock free, that is, does no daemon process hold it? A probe only: when it is free it is let go again at once.
/// A missing lock file is free; nothing is created.
pub fn workspace_lock_free(l: &Layout) -> io::Result<bool> {
    let f = match OpenOptions::new().read(true).write(true).open(&l.lock) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(e) => return Err(e),
    };
    match flock(&f, libc::LOCK_EX | libc::LOCK_NB) {
        Ok(()) => Ok(true),
        Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => Ok(false),
        Err(e) => Err(e),
    }
}

/// What [`wait_lock_released`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Released {
    /// No process holds the workspace lock.
    Free,
    /// A daemon answers on the socket (one started meanwhile).
    Answering,
    /// Something still held the lock at the deadline and no daemon answered.
    Held,
}

/// Wait until a daemon that was told to stop has let go of the workspace lock (`specs/146` C2: a restart started its new daemon while
/// the old one, its sockets already closed, still held the lock, and the new one exited 4), or until a daemon answers, or `deadline`.
pub fn wait_lock_released(l: &Layout, deadline: Instant) -> io::Result<Released> {
    loop {
        if workspace_lock_free(l)? {
            return Ok(Released::Free);
        }
        if Client::connect(&l.sock).is_ok() {
            return Ok(Released::Answering);
        }
        if Instant::now() >= deadline {
            return Ok(Released::Held);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The words for a lock that stayed held with no daemon answering.
fn lock_held_error(l: &Layout, waited: Duration) -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "a daemon process still holds this workspace's lock ({}) after {} s but answers on no socket: it is still shutting down, or it hangs. Nothing was started; try again, or stop that process",
            l.lock.display(),
            waited.as_secs()
        ),
    )
}

fn clear_cloexec(fd: RawFd) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC);
    }
}

/// Read from the readiness pipe until `\n`, or fail at the deadline.
fn read_ready(pipe: &mut File, deadline: Instant) -> io::Result<String> {
    let mut out = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "daemon did not become ready"));
        }
        let mut pfd = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let n = unsafe { libc::poll(&mut pfd, 1, left.as_millis().min(i32::MAX as u128) as i32) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if n == 0 {
            continue;
        }
        match pipe.read(&mut byte)? {
            0 => {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "daemon exited before it was ready"));
            }
            _ if byte[0] == b'\n' => return Ok(String::from_utf8_lossy(&out).into_owned()),
            _ => out.push(byte[0]),
        }
    }
}

fn tail(path: &Path) -> String {
    let t = fs::read_to_string(path).unwrap_or_default();
    t.lines().rev().take(15).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
}

/// Attach as the console, starting the daemon if none is running. A daemon left over from another release (an
/// upgrade does not stop it) would run old code under a new client: when it is idle it is stopped and started again;
/// when it is busy it is left alone and `stale` says so.
pub fn connect_or_spawn(opts: &SpawnOptions) -> Result<Attached, ClientError> {
    connect_or_spawn_claiming(opts, None)
}

/// [`connect_or_spawn`] with the console's claim on the driver seat (`specs/136` §3.2 item 1): `driver` is sent in `hello`. Only
/// `chat::connect` passes one; every other caller attaches as a connection that does not drive.
pub fn connect_or_spawn_claiming(opts: &SpawnOptions, driver: Option<&Value>) -> Result<Attached, ClientError> {
    attach_or_spawn(opts, &crate::daemon_env::launcher_env(), driver)
}

/// [`connect_or_spawn`] with the launcher's environment given: a daemon this call starts gets only what
/// [`crate::daemon_env::for_workspace`] takes from it (`specs/137` §4.1).
pub fn connect_or_spawn_from(opts: &SpawnOptions, launcher: &[(String, String)]) -> Result<Attached, ClientError> {
    attach_or_spawn(opts, launcher, None)
}

fn attach_or_spawn(opts: &SpawnOptions, launcher: &[(String, String)], driver: Option<&Value>) -> Result<Attached, ClientError> {
    let mut a = connect_or_spawn_once(opts, None, launcher, driver)?;
    let own = opts.own_version.unwrap_or(env!("CARGO_PKG_VERSION"));
    if a.spawned || a.daemon_version == own {
        return Ok(a);
    }
    let old = a.daemon_version.clone();
    let idle = match a.client.call("session.snapshot", json!({})) {
        Ok(v) => v["running_tasks"].as_array().is_none_or(|t| t.is_empty()) && v["pending_approvals"].as_array().is_none_or(|t| t.is_empty()),
        Err(_) => false,
    };
    if !idle {
        a.stale = true;
        return Ok(a);
    }
    let _ = a.client.call("daemon.shutdown", json!({}));
    let l = layout(opts.home, opts.workspace)?;
    let until = Instant::now() + Duration::from_secs(10);
    while Client::connect(&l.sock).is_ok() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(a);
    let mut fresh = connect_or_spawn_once(opts, None, launcher, driver)?;
    fresh.replaced = Some(if old.is_empty() { "an older release".to_string() } else { old });
    Ok(fresh)
}

/// The variables a daemon that holds a grant may inherit, and nothing else. `HOME` stays the launcher's real one because the harness CLIs
/// (claude) find their own login through it and have no other way to; the seat's own environment is narrowed again by `cli_env`.
/// The daemon reaches its Delphi home through `--home`, so `DELPHI_HOME` and every other `DELPHI_*` variable except the release
/// stamp are left out, as is everything that looks like a key: provider API keys are therefore NOT available to a granted run, which
/// serves only through harness logins.
pub fn granted_env(vars: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    const KEEP: [&str; 11] = ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "LANG", "LC_ALL", "TERM", "TMPDIR", "XDG_CONFIG_HOME", "DELPHI_RELEASE_VERSION"];
    let mut kept: Vec<(String, String)> = vars.filter(|(k, _)| KEEP.contains(&k.as_str())).collect();
    // The marker a nested `delphi run` finds in its environment and refuses on (spec 092 TA-2: a run nested inside an authorized run may
    // not carry the flag). Every process the granted daemon starts inherits it.
    kept.push(("DELPHI_AUTHORIZED_RUN".to_string(), "1".to_string()));
    kept
}

/// Start a NEW daemon that holds `grant` (spec 092 S2c), never attach to a running one: the bytes are written into a pipe whose read
/// end the daemon inherits (`--grant-fd N`) and reads once. A daemon already running for the workspace is an error, since a grant can
/// only be handed to a daemon the launcher spawned itself. The payload goes in no environment variable, argument or file.
pub fn connect_or_spawn_granted(opts: &SpawnOptions, grant: &[u8]) -> Result<Attached, ClientError> {
    connect_or_spawn_once(opts, Some(grant), &crate::daemon_env::launcher_env(), None)
}

fn connect_or_spawn_once(opts: &SpawnOptions, grant: Option<&[u8]>, launcher: &[(String, String)], driver: Option<&Value>) -> Result<Attached, ClientError> {
    if let Some(grant) = grant {
        return spawn_granted(opts, grant);
    }
    let l = layout(opts.home, opts.workspace)?;
    ensure_run_dir(&l.run_dir)?;
    if let Some(a) = try_attach(&l, driver)? {
        return Ok(a);
    }
    // The console's seat claim (`specs/136` §3.2 item 1) rides on the starter's own hello, the one that presents the attempt secret.
    let backend = crate::starter::choose(opts.home, launcher);
    match start_inner(opts, launcher, Want::Console, backend, &crate::starter::Tools::system(), driver)? {
        Start::Started(Started { console: Some((client, token)), pid, version, hello, .. }) => {
            Ok(Attached { client, scope: Scope::Console, spawned: true, daemon_pid: pid, daemon_version: version, replaced: None, stale: false, token, sock: l.sock.clone(), hello })
        }
        // Another launcher's daemon answered meanwhile: attach to it as any launcher does.
        _ => try_attach(&l, driver)?.ok_or_else(|| io::Error::other("a daemon answered and then went away").into()),
    }
}

/// What a start waits for (`specs/137` §4.2 item 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Ready, and the console token by the attempt secret: a launcher that attaches (the console, `delphi run`).
    Console,
    /// Ready only, by the presence file and a scope-less ping, and never a token (`delphi daemon start`).
    Ready,
}

/// A daemon this call started.
pub struct Started {
    /// The start attempt's public id.
    pub attempt: String,
    /// The backend that started it, as the presence file names it.
    pub started_from: &'static str,
    pub pid: u64,
    /// The daemon's release (from its `hello`; empty with [`Want::Ready`]).
    pub version: String,
    /// With [`Want::Console`]: the connection that presented the secret, and the console token it was given.
    pub console: Option<(Client, String)>,
    /// Set when the platform's service manager could not start it and `setsid` did (§4.2 item 9): why.
    pub fallback: Option<String>,
    /// The daemon's answer: the `hello` reply with [`Want::Console`] (with `seat` when a driver claim was granted), else the ping's.
    pub hello: Value,
}

/// What [`start`] did. Made once per start and taken apart at once, so its size does not matter.
#[allow(clippy::large_enum_variant)]
pub enum Start {
    /// A daemon already answered (perhaps one another launcher started meanwhile); nothing was started.
    Running,
    Started(Started),
}

thread_local! {
    static LAUNCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many daemon starts this thread has begun, through either launch path (the one starter and spec 092's granted start). A
/// counting seam for tests that must show a code path starts nothing (`specs/154` AC-D1d); it counts attempts, not successes.
pub fn launches_on_this_thread() -> usize {
    LAUNCHES.with(|c| c.get())
}

fn count_launch() {
    LAUNCHES.with(|c| c.set(c.get() + 1));
}

/// The one starter (`specs/137` §4.2): start this workspace's daemon unless one answers, with the backend this platform and home
/// call for ([`crate::starter::choose`]). Launchers are serialized by the start lock; the attempt is ready when the daemon's presence
/// file and its answer carry the attempt id; a failed attempt removes only its own job and handoff file, and the error names the
/// reason and the daemon log.
pub fn start(opts: &SpawnOptions, launcher: &[(String, String)], want: Want) -> Result<Start, ClientError> {
    start_with(opts, launcher, want, crate::starter::choose(opts.home, launcher), &crate::starter::Tools::system())
}

/// [`start`] with the backend and the service managers' programs given (tests give stand-ins).
pub fn start_with(opts: &SpawnOptions, launcher: &[(String, String)], want: Want, backend: Backend, tools: &crate::starter::Tools) -> Result<Start, ClientError> {
    start_inner(opts, launcher, want, backend, tools, None)
}

/// [`start_with`], with the console's claim on the driver seat (`specs/136` §3.2 item 1) sent in the secret's `hello`.
fn start_inner(opts: &SpawnOptions, launcher: &[(String, String)], want: Want, backend: Backend, tools: &crate::starter::Tools, driver: Option<&Value>) -> Result<Start, ClientError> {
    count_launch();
    let l = layout(opts.home, opts.workspace)?;
    ensure_run_dir(&l.run_dir)?;
    if Client::connect(&l.sock).is_ok() {
        return Ok(Start::Running);
    }
    let start_lock = OpenOptions::new().create(true).read(true).write(true).truncate(false).mode(0o600).open(l.run_dir.join(format!("{}.start.lock", crate::handoff::stem(&l))))?;
    let deadline = Instant::now() + START_TIMEOUT + LAUNCH_WAIT;
    loop {
        match flock(&start_lock, libc::LOCK_EX | libc::LOCK_NB) {
            Ok(()) => break,
            Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => {
                if Client::connect(&l.sock).is_ok() {
                    return Ok(Start::Running);
                }
                if Instant::now() >= deadline {
                    crate::elog::error("daemon", "launch_lock_timeout", "another launcher holds the start lock but no daemon answered", json!({"phase": "launch", "kind": "timeout"}));
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "another launcher is starting this workspace's daemon, and no daemon answered").into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e.into()),
        }
    }
    // A daemon may have become ready between the first connect and taking the lock.
    if Client::connect(&l.sock).is_ok() {
        return Ok(Start::Running);
    }
    // A daemon that was just told to stop (a restart, a release replaced) closes its sockets before it exits and lets go of the
    // workspace lock: a daemon started in that gap finds the lock taken and exits 4. Wait for the lock first, under the start lock.
    match wait_lock_released(&l, Instant::now() + RELEASE_WAIT)? {
        Released::Free => {}
        Released::Answering => return Ok(Start::Running),
        Released::Held => {
            crate::elog::error("daemon", "lock_still_held", "a stopping daemon still held the workspace lock and answered on no socket", json!({"phase": "launch", "kind": "timeout"}));
            return Err(lock_held_error(&l, RELEASE_WAIT).into());
        }
    }
    let (id, secret) = crate::handoff::new_attempt()?;
    // From a committed snapshot only (`specs/138b` §20.17.5): selected under the writer's registry locks.
    let env = crate::daemon_env::for_workspace_committed(opts.home, opts.workspace, launcher).map_err(io::Error::other)?;
    let hp = crate::handoff::path(&l, &id);
    // A service manager cannot be given the environment without writing it into the job: it travels in the handoff file.
    let carried = (backend != Backend::Setsid).then(|| env.clone());
    crate::handoff::write(&hp, &crate::handoff::Handoff { attempt: id.clone(), secret: secret.clone(), env: carried })?;
    let mut fallback = None;
    let launched = match backend {
        Backend::Setsid => launch_setsid(opts, &l, &id, &env),
        Backend::Launchd => crate::starter::launch_launchd(&l, &daemon_argv(opts, &id, backend), launcher, tools).map(Job::Service),
        Backend::Systemd => crate::starter::launch_systemd(&l, &id, &daemon_argv(opts, &id, backend), launcher, tools).map(Job::Service),
    };
    // §4.2 item 9 (P16): no GUI domain or no reachable user manager (a start over SSH, a headless box): the defined fallback is
    // `setsid`, and the start says so.
    let launched = match launched {
        Err(e) if backend != Backend::Setsid => {
            let note = format!("{} could not start the daemon ({e}); started it with setsid instead", backend.name());
            crate::elog::warn("daemon", "start_fallback", &note, json!({"phase": "launch", "backend": backend.name(), "attempt": id}));
            fallback = Some(note);
            launch_setsid(opts, &l, &id, &env)
        }
        other => other,
    };
    let mut job = match launched {
        Ok(j) => j,
        Err(e) => {
            let _ = fs::remove_file(&hp);
            return Err(e.into());
        }
    };
    let ready = wait_ready(&l, &id, &secret, want, &mut job, Instant::now() + START_TIMEOUT, driver);
    // Success and rollback both happen under the start lock: no later attempt can exist while this one's job is removed.
    let out = match ready {
        Ok(mut s) => {
            s.started_from = job.started_from();
            s.fallback = fallback;
            job.release();
            Ok(Start::Started(s))
        }
        Err(e) => {
            job.roll_back();
            let _ = fs::remove_file(&hp);
            crate::elog::error("daemon", "daemon_start_failed", &e.to_string(), json!({"phase": "launch", "kind": format!("{:?}", e.kind()), "attempt": id, "stderr_tail": tail(&l.log)}));
            Err(io::Error::new(e.kind(), format!("{e} (start attempt {id}; daemon log {}):\n{}", l.log.display(), tail(&l.log))).into())
        }
    };
    drop(start_lock);
    out
}

/// One attempt's job: what a failed attempt removes, and only that (`specs/137` §4.2 item 6).
enum Job {
    /// The daemon itself, started in its own session.
    Child(std::process::Child),
    /// A launchd job or a systemd unit.
    Service(crate::starter::Job),
}

impl Job {
    fn started_from(&self) -> &'static str {
        match self {
            Job::Child(_) => "setsid",
            Job::Service(j) => j.backend().name(),
        }
    }

    /// `Some(status)` once the job's daemon has exited (`None` inside: killed by a signal). A service job is not watched: its
    /// attempt ends at readiness or at the timeout.
    fn exited(&mut self) -> Option<Option<i32>> {
        match self {
            Job::Child(c) => c.try_wait().ok().flatten().map(|s| s.code()),
            Job::Service(_) => None,
        }
    }

    /// Stop and remove this attempt's job. It never reaches another attempt's daemon: the child is this attempt's own process, and
    /// the service job is removed under the start lock.
    fn roll_back(self) {
        match self {
            Job::Child(mut c) => {
                if matches!(c.try_wait(), Ok(None)) {
                    let _ = c.kill();
                }
                let _ = c.wait();
            }
            Job::Service(j) => j.roll_back(),
        }
    }

    /// The attempt succeeded: the daemon is on its own; leave no zombie handle behind.
    fn release(self) {
        if let Job::Child(mut c) = self {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
        }
    }
}

/// The daemon's whole argument list for a service manager's job: the program, then what [`daemon_command`] and [`launch_setsid`]
/// give it. Paths and the public attempt id only.
fn daemon_argv(opts: &SpawnOptions, id: &str, backend: Backend) -> Vec<std::ffi::OsString> {
    let mut v: Vec<std::ffi::OsString> = vec![opts.daemon_exe.into()];
    v.extend(opts.prefix_args.iter().map(Into::into));
    v.extend(["--daemon".into(), "--workspace".into(), opts.workspace.into(), "--home".into(), opts.home.into(), "--attempt".into(), id.into(), "--started-from".into(), backend.name().into()]);
    v.extend(opts.extra_args.iter().map(Into::into));
    v
}

/// The daemon's program and fixed arguments, with an empty environment: the one place this module starts a process. The order
/// `--daemon --workspace <dir>` is kept: test reapers find daemons by it.
fn daemon_command(opts: &SpawnOptions) -> Command {
    let mut cmd = Command::new(opts.daemon_exe);
    cmd.env_clear();
    cmd.args(&opts.prefix_args).arg("--daemon").arg("--workspace").arg(opts.workspace).arg("--home").arg(opts.home);
    cmd
}

/// The fallback backend: the daemon in its own session (`setsid`), its environment set on the process from the explicit list
/// (`specs/137` §4.1), its standard error appended to the per-daemon log.
fn launch_setsid(opts: &SpawnOptions, l: &Layout, id: &str, env: &[(String, String)]) -> io::Result<Job> {
    let log = OpenOptions::new().create(true).append(true).open(&l.log)?;
    fs::set_permissions(&l.log, fs::Permissions::from_mode(0o600))?;
    let mut cmd = daemon_command(opts);
    cmd.envs(env.iter().map(|(k, v)| (k, v))).args(["--attempt", id, "--started-from", "setsid"]).args(&opts.extra_args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log);
    // SAFETY: setsid is async-signal-safe and touches no memory of this process.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    Ok(Job::Child(cmd.spawn()?))
}

/// Wait until this attempt's daemon is ready: its presence file names the attempt, and on its socket the secret's `hello`
/// ([`Want::Console`]) or a scope-less ping ([`Want::Ready`]) answers with the attempt id. A presence file of another attempt (a
/// stale one) is never taken as ready.
fn wait_ready(l: &Layout, id: &str, secret: &str, want: Want, job: &mut Job, deadline: Instant, driver: Option<&Value>) -> io::Result<Started> {
    loop {
        if let Some(code) = job.exited() {
            return Err(match code {
                Some(4) => io::Error::new(io::ErrorKind::AlreadyExists, "another daemon holds this workspace's lock, so the new one exited (status 4)"),
                c => io::Error::new(io::ErrorKind::UnexpectedEof, format!("the daemon exited before it was ready (status {})", c.map_or("by signal".to_string(), |c| c.to_string()))),
            });
        }
        let ours = crate::presence::read(&l.presence).is_some_and(|p| p.attempt.as_deref() == Some(id));
        if ours {
            if let Ok(mut c) = Client::connect(&l.sock) {
                let answer = match want {
                    Want::Console => c.hello_attempt_driving(secret, driver),
                    Want::Ready => c.ping(),
                };
                let v = answer.map_err(|e| io::Error::other(format!("the daemon of this attempt did not accept its hello ({e})")))?;
                if v["attempt"].as_str() != Some(id) {
                    return Err(io::Error::other("a daemon of another attempt answered on the socket"));
                }
                let console = match want {
                    Want::Console => Some((c, v["token"].as_str().ok_or_else(|| io::Error::other("the daemon's hello carried no token"))?.to_string())),
                    Want::Ready => None,
                };
                return Ok(Started { attempt: id.to_string(), started_from: "", pid: v["pid"].as_u64().unwrap_or(0), version: v["binary_version"].as_str().unwrap_or("").to_string(), hello: v.clone(), console, fallback: None });
            }
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the daemon did not become ready"));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Spec 092's direct path, for an operator-authorized run only: a NEW daemon that holds `grant`, never one that is running. The
/// launcher takes the workspace lock and passes the locked descriptor, the readiness pipe and the grant pipe across `exec`.
fn spawn_granted(opts: &SpawnOptions, grant: &[u8]) -> Result<Attached, ClientError> {
    count_launch();
    let l = layout(opts.home, opts.workspace)?;
    ensure_run_dir(&l.run_dir)?;

    // A grant run never attaches (`specs/136` §3.1 item 4): it asks only whether a daemon answers, so the refusal does not depend on
    // having a terminal for a token, and it says what runs there in the one paragraph every launcher prints.
    let running = || io::Error::new(io::ErrorKind::AlreadyExists, format!("an authorized run needs a daemon of its own. {}", crate::presence::already_running(opts.home, opts.workspace, crate::presence::default_home().as_deref())));
    if Client::connect(&l.sock).is_ok() {
        return Err(running().into());
    }
    // A live daemon holds this lock for its whole lifetime, so a blocking `flock` would wait forever: poll instead, refusing whenever
    // a daemon answers, and spawning only once we own the lock, which proves that no live daemon and no other launcher exists.
    let lock = OpenOptions::new().create(true).read(true).write(true).truncate(false).open(&l.lock)?;
    let deadline = Instant::now() + READY_TIMEOUT + LAUNCH_WAIT;
    loop {
        match flock(&lock, libc::LOCK_EX | libc::LOCK_NB) {
            Ok(()) => break,
            Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => {
                if Client::connect(&l.sock).is_ok() {
                    return Err(running().into());
                }
                if Instant::now() >= deadline {
                    crate::elog::error("daemon", "launch_lock_timeout", "another launcher holds the workspace lock but no daemon answered", json!({"phase": "launch", "kind": "timeout"}));
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "another launcher holds the workspace lock but no daemon answered").into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e.into()),
        }
    }
    if Client::connect(&l.sock).is_ok() {
        return Err(running().into());
    }
    // We hold the lock and the connect failed: no live daemon exists. Clear any stale socket.
    let _ = fs::remove_file(&l.sock);

    let mut fds = [0 as RawFd; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    let (mut ready_r, ready_w) = unsafe { (File::from_raw_fd(fds[0]), File::from_raw_fd(fds[1])) };
    let (lock_fd, ready_fd) = (lock.as_raw_fd(), ready_w.as_raw_fd());
    // The grant pipe: the payload is written and the write end closed BEFORE the daemon starts (the payload is small enough for the
    // pipe buffer, so this never blocks); only the read end is passed on.
    let mut g = [0 as RawFd; 2];
    if unsafe { libc::pipe(g.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    let (grant_r, mut w) = unsafe { (File::from_raw_fd(g[0]), File::from_raw_fd(g[1])) };
    for fd in [grant_r.as_raw_fd(), w.as_raw_fd()] {
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    w.write_all(grant)?;
    drop(w);
    let grant_fd = grant_r.as_raw_fd();

    let log = OpenOptions::new().create(true).append(true).open(&l.log)?;
    fs::set_permissions(&l.log, fs::Permissions::from_mode(0o600))?;
    let mut cmd = daemon_command(opts);
    // A daemon that holds an operator authorization starts with an ALLOWLISTED environment (spec 092 S2d1), never the launcher's whole
    // one: no API key, token or cloud credential the operator's shell happens to export reaches it, and so none reaches a seat it starts.
    for (k, v) in granted_env(std::env::vars()) {
        cmd.env(k, v);
    }
    cmd.arg("--ready-fd").arg(ready_fd.to_string()).arg("--lock-fd").arg(lock_fd.to_string()).args(&opts.extra_args).args(["--grant-fd".to_string(), grant_fd.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log);
    unsafe {
        cmd.pre_exec(move || {
            // Pass the locked descriptor and the readiness pipe across exec; detach from our session.
            clear_cloexec(lock_fd);
            clear_cloexec(ready_fd);
            clear_cloexec(grant_fd);
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    // Close our copies: the daemon's inherited lock fd is now the only holder, and EOF on the pipe
    // means the daemon died.
    drop(ready_w);
    drop(lock);
    drop(grant_r);

    let reply = match read_ready(&mut ready_r, Instant::now() + READY_TIMEOUT) {
        Ok(r) => r,
        Err(e) => {
            // The daemon's own startup failure: what the CLI saw and the tail of the per-daemon file (redacted by the log).
            crate::elog::error("daemon", "daemon_start_failed", &e.to_string(), serde_json::json!({"phase": "launch", "kind": format!("{:?}", e.kind()), "stderr_tail": tail(&l.log)}));
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(e.kind(), format!("{} — daemon log:\n{}", e, tail(&l.log))).into());
        }
    };
    // The daemon is now an independent process; don't leave a zombie handle behind.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    let token = reply.trim().to_string();
    let mut client = Client::connect(&l.sock)?;
    // An authorized run's console does not claim the driver seat.
    let hello = client.hello(&token)?;
    Ok(Attached {
        client,
        scope: Scope::Console,
        spawned: true,
        daemon_pid: hello["pid"].as_u64().unwrap_or(0),
        daemon_version: hello["binary_version"].as_str().unwrap_or("").to_string(),
        replaced: None,
        stale: false,
        token,
        sock: l.sock.clone(),
        hello,
    })
}

/// Connect to a running daemon and obtain a console token through the TTY challenge.
fn try_attach(l: &Layout, driver: Option<&Value>) -> Result<Option<Attached>, ClientError> {
    let mut client = match Client::connect(&l.sock) {
        Ok(c) => c,
        Err(_) => return Ok(None),
    };
    let token = client.issue_token(Scope::Console)?;
    let hello = client.hello_driving(&token, driver)?;
    Ok(Some(Attached {
        client,
        scope: Scope::Console,
        spawned: false,
        daemon_pid: hello["pid"].as_u64().unwrap_or(0),
        daemon_version: hello["binary_version"].as_str().unwrap_or("").to_string(),
        replaced: None,
        stale: false,
        token,
        sock: l.sock.clone(),
        hello,
    }))
}

#[cfg(test)]
mod granted_env_tests {
    use super::granted_env;

    #[test]
    fn a_granted_daemon_inherits_the_allowlist_and_no_secret() {
        let vars = [
            ("PATH", "/usr/bin"),
            ("HOME", "/Users/x"),
            ("LANG", "C"),
            ("ANTHROPIC_API_KEY", "sk-secret"),
            ("OPENAI_API_KEY", "sk-secret2"),
            ("GITHUB_TOKEN", "ghp_secret"),
            ("AWS_SECRET_ACCESS_KEY", "aws"),
            ("DELPHI_HOME", "/x"),
            ("DELPHI_BRIDGE_TOKEN", "t"),
            ("DELPHI_RELEASE_VERSION", "1.2.3"),
            ("SSH_AUTH_SOCK", "/sock"),
        ];
        let kept = granted_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let names: Vec<&str> = kept.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["PATH", "HOME", "LANG", "DELPHI_RELEASE_VERSION", "DELPHI_AUTHORIZED_RUN"]);
        assert!(!kept.iter().any(|(_, v)| v.contains("secret")));
    }
}
