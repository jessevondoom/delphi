//! Race-free daemon auto-spawn (`specs/005` §2.1 item 1).
//!
//! `connect_or_spawn`: connect; on failure take an exclusive `flock` on the workspace lock (which
//! serializes concurrent launches; polled, because a live daemon holds it), retry the connect, and only then — holding the lock, with the
//! connect failing, which proves no live daemon exists — unlink any stale socket and spawn the
//! daemon, **passing the locked file descriptor across `exec`** so the daemon holds the lock for its
//! lifetime and never re-locks by path. PID files are not used.

use crate::client::{Client, ClientError};
use crate::proto::Scope;
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const READY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a launcher waits for a peer launcher or a starting daemon, beyond the readiness timeout.
pub const LAUNCH_WAIT: Duration = Duration::from_secs(5);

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
    Ok(Layout { sock: run_dir.join(format!("{}.sock", h)), narrator_sock: run_dir.join(format!("{}.narrator.sock", h)), relay_sock: run_dir.join(format!("{}.relay.sock", h)), host_sock: run_dir.join(format!("{}.host.sock", h)), app_sock: run_dir.join(format!("{}.app.sock", h)), lock: run_dir.join(format!("{}.lock", h)), log: run_dir.join(format!("{}.log", h)), presence: run_dir.join(format!("{}.json", h)), run_dir })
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
            0 => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "daemon exited before it was ready")),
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
    let l = layout(opts.home, opts.workspace)?;
    ensure_run_dir(&l.run_dir)?;

    // A grant run never attaches (`specs/136` §3.1 item 4): it asks only whether a daemon answers, so the refusal does not depend on
    // having a terminal for a token, and it says what runs there in the one paragraph every launcher prints.
    let running = || io::Error::new(io::ErrorKind::AlreadyExists, format!("an authorized run needs a daemon of its own. {}", crate::presence::already_running(opts.home, opts.workspace, crate::presence::default_home().as_deref())));
    if grant.is_some() && Client::connect(&l.sock).is_ok() {
        return Err(running().into());
    }
    if let Some(a) = try_attach(&l, driver)? {
        if grant.is_some() {
            return Err(running().into());
        }
        return Ok(a);
    }
    // No daemon answered. Serialize with every other launcher. A live daemon holds this lock for its
    // whole lifetime, so a blocking `flock` would wait forever: poll instead, attaching whenever a
    // daemon (possibly one another launcher just started) answers, and spawning only once we own the
    // lock, which proves that no live daemon and no other launcher exists.
    let lock = OpenOptions::new().create(true).read(true).write(true).truncate(false).open(&l.lock)?;
    let deadline = Instant::now() + READY_TIMEOUT + LAUNCH_WAIT;
    loop {
        match flock(&lock, libc::LOCK_EX | libc::LOCK_NB) {
            Ok(()) => break,
            Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => {
                if let Some(a) = try_attach(&l, driver)? {
                    if grant.is_some() {
                        return Err(running().into());
                    }
                    return Ok(a);
                }
                if Instant::now() >= deadline {
                    crate::elog::error("daemon", "launch_lock_timeout", "another launcher holds the workspace lock but no daemon answered", serde_json::json!({"phase": "launch", "kind": "timeout"}));
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "another launcher holds the workspace lock but no daemon answered").into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e.into()),
        }
    }
    // A daemon may have started between our first attempt and taking the lock.
    if let Some(a) = try_attach(&l, driver)? {
        if grant.is_some() {
            return Err(running().into());
        }
        return Ok(a);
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
    let mut grant_r: Option<File> = None;
    if let Some(bytes) = grant {
        let mut g = [0 as RawFd; 2];
        if unsafe { libc::pipe(g.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error().into());
        }
        let (r, mut w) = unsafe { (File::from_raw_fd(g[0]), File::from_raw_fd(g[1])) };
        for fd in [r.as_raw_fd(), w.as_raw_fd()] {
            unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        w.write_all(bytes)?;
        drop(w);
        grant_r = Some(r);
    }
    let grant_fd = grant_r.as_ref().map(|f| f.as_raw_fd());

    let log = OpenOptions::new().create(true).append(true).open(&l.log)?;
    fs::set_permissions(&l.log, fs::Permissions::from_mode(0o600))?;
    let mut cmd = Command::new(opts.daemon_exe);
    cmd.env_clear();
    if grant.is_some() {
        // A daemon that holds an operator authorization starts with an ALLOWLISTED environment (spec 092 S2d1), never the launcher's whole
        // one: no API key, token or cloud credential the operator's shell happens to export reaches it, and so none reaches a seat it starts.
        for (k, v) in granted_env(std::env::vars()) {
            cmd.env(k, v);
        }
    } else {
        // Every other daemon starts from an explicit list (`specs/137` §4.1): the base, the ratified `PATH`, and the variables a ratified
        // credential reference or `[daemon] env_pass` names. Never `granted_env`, whose marker stays unique to spec 092's path. The
        // daemon is the first and only process this starter launches, so nothing runs with the launcher's environment before it.
        for (k, v) in crate::daemon_env::for_workspace(opts.workspace, launcher) {
            cmd.env(k, v);
        }
        crate::daemon_env::record_migration(opts.workspace, launcher);
    }
    cmd.args(&opts.prefix_args).arg("--daemon")
        .arg("--workspace")
        .arg(opts.workspace)
        .arg("--home")
        .arg(opts.home)
        .arg("--ready-fd")
        .arg(ready_fd.to_string())
        .arg("--lock-fd")
        .arg(lock_fd.to_string())
        .args(&opts.extra_args)
        .args(grant_fd.iter().flat_map(|fd| ["--grant-fd".to_string(), fd.to_string()]))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log);
    unsafe {
        cmd.pre_exec(move || {
            // Pass the locked descriptor and the readiness pipe across exec; detach from our session.
            clear_cloexec(lock_fd);
            clear_cloexec(ready_fd);
            if let Some(fd) = grant_fd {
                clear_cloexec(fd);
            }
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
    let hello = client.hello_driving(&token, driver)?;
    Ok(Attached { client, scope: Scope::Console, spawned: true, daemon_pid: hello["pid"].as_u64().unwrap_or(0), daemon_version: hello["binary_version"].as_str().unwrap_or("").to_string(), replaced: None, stale: false, token, sock: l.sock.clone(), hello })
}

/// Connect to a running daemon and obtain a console token through the TTY challenge.
fn try_attach(l: &Layout, driver: Option<&Value>) -> Result<Option<Attached>, ClientError> {
    let mut client = match Client::connect(&l.sock) {
        Ok(c) => c,
        Err(_) => return Ok(None),
    };
    let token = client.issue_token(Scope::Console)?;
    let hello = client.hello_driving(&token, driver)?;
    Ok(Some(Attached { client, scope: Scope::Console, spawned: false, daemon_pid: hello["pid"].as_u64().unwrap_or(0), daemon_version: hello["binary_version"].as_str().unwrap_or("").to_string(), replaced: None, stale: false, token, sock: l.sock.clone(), hello }))
}

#[cfg(test)]
mod granted_env_tests {
    use super::granted_env;

    #[test]
    fn a_granted_daemon_inherits_the_allowlist_and_no_secret() {
        let vars = [("PATH", "/usr/bin"), ("HOME", "/Users/x"), ("LANG", "C"), ("ANTHROPIC_API_KEY", "sk-secret"), ("OPENAI_API_KEY", "sk-secret2"), ("GITHUB_TOKEN", "ghp_secret"), ("AWS_SECRET_ACCESS_KEY", "aws"), ("DELPHI_HOME", "/x"), ("DELPHI_BRIDGE_TOKEN", "t"), ("DELPHI_RELEASE_VERSION", "1.2.3"), ("SSH_AUTH_SOCK", "/sock")];
        let kept = granted_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let names: Vec<&str> = kept.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["PATH", "HOME", "LANG", "DELPHI_RELEASE_VERSION", "DELPHI_AUTHORIZED_RUN"]);
        assert!(!kept.iter().any(|(_, v)| v.contains("secret")));
    }
}
