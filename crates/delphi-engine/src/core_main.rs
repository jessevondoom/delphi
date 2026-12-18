//! The per-workspace daemon and its maintenance subcommands. Normally started by `delphi` itself
//! (`delphi __core --daemon …`), so one executable is all an install needs, in one of two ways:
//! - by the starter (`specs/137` §4.2, [`delphi_core::spawn::start`]): `--attempt <id>`. The daemon reads its attempt's handoff file
//!   once, takes the workspace lock by path (exit 4 when another daemon holds it, touching nothing of that daemon's), and is ready
//!   when its presence file and its `hello` carry the attempt id;
//! - for an operator-authorized run only (spec 092): `--ready-fd N --lock-fd M [--grant-fd G]`, the inherited locked descriptor and
//!   readiness pipe.

use delphi_core::server::{Daemon, DaemonConfig};
use delphi_core::spawn::{ensure_run_dir, layout};
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::FromRawFd;
use std::path::PathBuf;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn die(msg: &str) -> ! {
    eprintln!("delphi-core: {}", msg);
    // The daemon's own startup failure, beside the per-daemon file the CLI shows (`specs/039`).
    delphi_core::elog::error("daemon", "startup_failed", msg, serde_json::json!({"phase": "startup"}));
    std::process::exit(1);
}

/// Run as the per-workspace daemon, or as one of its maintenance subcommands. `args` excludes the program name.
pub fn run(args: Vec<String>) -> ! {
    // Before any credential is read: no core dump, no memory read by another process of this user.
    delphi_sandbox::harden_self().unwrap_or_else(|e| die(&format!("process hardening: {}", e)));
    // The MCP relay a subscription CLI starts for the Delphi tool bridge (`bridge.rs`). It takes no workspace and reads no secret of ours.
    if args.first().map(String::as_str) == Some("__mcp-bridge") {
        std::process::exit(crate::bridge::run_relay(&args[1..]));
    }
    // The Antigravity CLI's `PreToolUse` gate hook (`bridge.rs`): it asks the span's server whether a tool call may run.
    if args.first().map(String::as_str) == Some("__agy-hook") {
        std::process::exit(crate::bridge::run_agy_hook());
    }
    // The Claude CLI's connector-gate hook (`bridge.rs`): the same shape, for the span's account connectors.
    if args.first().map(String::as_str) == Some("__claude-hook") {
        std::process::exit(crate::bridge::run_claude_hook(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("auth") {
        let workspace = PathBuf::from(arg(&args, "--workspace").unwrap_or_else(|| die("--workspace is required")));
        std::process::exit(crate::auth_cli::run(&workspace, &args[1..]));
    }
    if args.first().map(String::as_str) == Some("endpoints") {
        let workspace = PathBuf::from(arg(&args, "--workspace").unwrap_or_else(|| die("--workspace is required")));
        std::process::exit(crate::endpoints_cli::run(&workspace, &args[1..]));
    }
    if !args.iter().any(|a| a == "--daemon") {
        die("usage: delphi-core --daemon --workspace <workspace dir> --home <dir> (--attempt <id> [--started-from <how>] | --ready-fd N --lock-fd M)");
    }
    let workspace = PathBuf::from(arg(&args, "--workspace").unwrap_or_else(|| die("--workspace is required")));
    let home = PathBuf::from(arg(&args, "--home").unwrap_or_else(|| die("--home is required")));
    // Every source fetch this daemon makes refuses the hosts this home's operator rejected, read live (`specs/098` §20.3 R6).
    crate::operator_sources::install(&home);
    // `specs/098` §22.1 item 2: the daemon refreshes the last-good snapshot when it sees a clean parse, here at start and on each check.
    let _ = crate::operator_sources::standing(&home);
    let l = layout(&home, &workspace).unwrap_or_else(|e| die(&format!("workspace: {}", e)));
    // Spec 137 §4.2 item 4: the attempt's handoff file, read once (and deleted) before anything else runs in this process. A
    // service-started daemon's environment arrives in it, so it is applied while this process has one thread.
    let attempt = arg(&args, "--attempt").map(|id| {
        if !delphi_core::handoff::valid_attempt(&id) {
            die("--attempt takes the 16 hex digits of a start attempt");
        }
        let h = delphi_core::handoff::take(&delphi_core::handoff::path(&l, &id), &id).unwrap_or_else(|e| die(&format!("the start attempt's handoff file: {e}")));
        if let Some(env) = &h.env {
            apply_env(env);
        }
        h
    });
    delphi_core::elog::init(&home, "daemon", &std::env::var("DELPHI_RELEASE_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string()));
    delphi_core::elog::install_panic_hook("daemon");
    ensure_run_dir(&l.run_dir).unwrap_or_else(|e| die(&format!("run dir: {}", e)));
    // The workspace lock, held (never closed) for the daemon's lifetime: inherited from an authorized-run launcher, or taken by path.
    let (_lock, mut ready) = match arg(&args, "--lock-fd") {
        Some(fd) => {
            let lock_fd: i32 = fd.parse().unwrap_or_else(|_| die("--lock-fd takes a descriptor number"));
            let ready_fd: i32 = arg(&args, "--ready-fd").and_then(|s| s.parse().ok()).unwrap_or_else(|| die("--ready-fd is required with --lock-fd"));
            // SAFETY: the launcher passed these descriptors across exec for this process to own.
            unsafe { (File::from_raw_fd(lock_fd), Some(File::from_raw_fd(ready_fd))) }
        }
        None if attempt.is_some() => (lock_by_path(&l.lock), None),
        None => die("--attempt or --lock-fd is required"),
    };
    // Only the holder of the workspace lock clears what a crashed attempt left (§4.1 item 5).
    if let Some(h) = &attempt {
        delphi_core::handoff::sweep(&l, &h.attempt);
    }

    // Spec 092 S2c: the grant of an operator-authorized run arrives on an inherited pipe, is read once and the descriptor is closed.
    // No environment variable, no file, no socket path. A daemon started without `--grant-fd` holds no grant. A grant that does not
    // verify (not from this daemon's parent, an unreadable store, a revoked or expired record) stops the daemon before it is ready.
    // The parent is captured ONCE, here: the grant check and the watcher below use this one value. Reading it again later would let a
    // launcher that died in between leave the daemon with pid 1 as its parent, holding a grant and never exiting.
    // SAFETY: getppid has no preconditions.
    let boot_parent = unsafe { libc::getppid() } as u32;
    let boot_grant = arg(&args, "--grant-fd").map(|s| {
        let fd: i32 = s.parse().unwrap_or_else(|_| die("--grant-fd takes a descriptor number"));
        let bytes = crate::authorization_grant::take_from_fd(fd).unwrap_or_else(|e| die(&e));
        let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or_else(|| die("the clock cannot be read, so a grant's expiry cannot be checked"));
        crate::authorization_grant::Grant::from_boot_system(&bytes, boot_parent, now).unwrap_or_else(|e| die(&format!("the operator authorization is refused: {e}")))
    });

    // A daemon that holds a grant lives and dies with the launcher that handed it over: if the launcher is gone (killed, crashed), the
    // grant goes with the daemon, and no later session can attach to a daemon that still holds it.
    if boot_grant.is_some() {
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(250));
            // SAFETY: getppid has no preconditions.
            if crate::authorization_grant::launcher_gone(boot_parent, unsafe { libc::getppid() } as u32) {
                std::process::exit(0);
            }
        });
    }

    // §4.2 item 7: how this daemon was started, for the presence file. Only the starter's own values are taken.
    let started_from = if boot_grant.is_some() {
        Some("direct-authorized".to_string())
    } else {
        arg(&args, "--started-from").filter(|v| ["launchd", "systemd", "setsid"].contains(&v.as_str()))
    };

    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap_or_else(|e| die(&format!("runtime: {}", e)));
    rt.block_on(async move {
        // The sockets, each 0600 from the moment it exists: the console's, the read-only one the Narrator uses, and
        // the one a relay uses to carry approval cards to the operator.
        let bind_private = |path: &std::path::Path| {
            let _ = std::fs::remove_file(path);
            let old = unsafe { libc::umask(0o177) };
            let listener = tokio::net::UnixListener::bind(path);
            unsafe { libc::umask(old) };
            let listener = listener.unwrap_or_else(|e| die(&format!("bind {}: {}", path.display(), e)));
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap_or_else(|e| die(&format!("chmod socket: {}", e)));
            listener
        };
        let listener = bind_private(&l.sock);
        let narrator_listener = bind_private(&l.narrator_sock);
        let relay_listener = bind_private(&l.relay_sock);
        let host_listener = bind_private(&l.host_sock);
        // The desktop app's socket (`specs/120` §3): the same permissions; a key is proved on it, no token is issued.
        let app_listener = bind_private(&l.app_sock);

        let canon = std::fs::canonicalize(&workspace).unwrap_or_else(|_| workspace.clone());
        let mut cfg = DaemonConfig::new(home.clone(), canon.clone());
        cfg.attempt = attempt.as_ref().map(|h| (h.attempt.clone(), h.secret.clone()));
        if let Ok(v) = std::env::var("DELPHI_RELEASE_VERSION") {
            cfg.binary_version = v;
        }
        let daemon_version = cfg.binary_version.clone();
        let daemon = Daemon::new(cfg).unwrap_or_else(|e| die(&format!("daemon: {}", e)));
        // The engine publishes through the daemon's hub, so attached clients see its events.
        let booted = crate::boot::build(&home, &canon, daemon.hub.clone()).unwrap_or_else(|e| die(&e));
        if let Some(g) = boot_grant {
            // Spec 092 S2d2b: the places the authorized command runs in. A grant without a snapshot, or one that does not attach, leaves the
            // daemon with no places, and a daemon with a grant and no places denies every command: it never runs one anywhere else.
            match g.snapshot_boot().map(|(dir, tree)| crate::authorization_run::RunPlaces::attach(dir, tree, &home)) {
                Some(Ok(p)) => {
                    let _ = booted.engine.places.set(std::sync::Arc::new(p));
                }
                Some(Err(e)) => eprintln!("delphi-core: the authorized-command places could not be attached ({e}); every command will be denied"),
                None => eprintln!("delphi-core: the grant carries no snapshot; every command will be denied"),
            }
            let _ = booted.engine.grant.set(std::sync::Arc::new(g));
        }
        daemon.set_extension(booted.service.extension());
        daemon.set_app_audit(booted.service.app_audit());
        booted.service.start_timers();
        // Spec 130 §2: the daemon announces itself for the desktop app. A failure to write it never stops the daemon.
        let mut presence = delphi_core::presence::Presence::new(&l, daemon.instance(), &daemon_version, &canon, &home);
        presence.started_from = started_from;
        presence.attempt = daemon.attempt_id().map(String::from);
        if let Err(e) = delphi_core::presence::write(&l, &presence) {
            eprintln!("delphi-core: the presence file could not be written ({e})");
        }
        // Spec 120 §13.2 item 12: the daemon looks for a newer release at start and every six hours, and says so in the presence file.
        booted.service.set_update_presence(l.clone(), presence);
        // Ready. An authorized run's launcher gets the token over the pipe only; the starter gets it by the attempt secret.
        if let Some(mut pipe) = ready.take() {
            writeln!(pipe, "{}", daemon.console_token()).unwrap_or_else(|e| die(&format!("ready pipe: {}", e)));
        }
        // The checks start the program, so they start only once the readiness pipe is closed: nothing started from here holds it open.
        booted.service.start_update_checks();
        eprintln!("delphi-core: ready on {} (mission {})", l.sock.display(), booted.default_mission);
        daemon.serve_with_app(listener, Some(narrator_listener), Some(relay_listener), Some(host_listener), Some(app_listener)).await;
        // An apply that is running is ended with everything it started before this process goes: a new daemon would not know of it.
        booted.service.update_shutdown().await;
        delphi_core::presence::remove(&l);
        let _ = std::fs::remove_file(&l.sock);
        let _ = std::fs::remove_file(&l.narrator_sock);
        let _ = std::fs::remove_file(&l.relay_sock);
        let _ = std::fs::remove_file(&l.host_sock);
        let _ = std::fs::remove_file(&l.app_sock);
    });
    std::process::exit(0);
}

/// Replace this process's environment with the handoff's (`specs/137` §4.1 item 1): nothing the service manager gave it stays.
///
/// One exception, which is no inherited value: `DELPHI_RELEASE_VERSION`, which `delphi __core` sets in this very process to the
/// release of the program running (§4.1 item 1 gives it to every daemon "on every start path"). The launcher's environment does not
/// carry it, so clearing it would make a service-started daemon report the library crate's version and every client think it stale.
/// The value this process set for itself wins over any the handoff carries; with none set, the handoff's (if any) stays.
fn apply_env(env: &[(String, String)]) {
    let own_release = std::env::var_os(RELEASE_VERSION);
    for (k, _) in std::env::vars_os() {
        // SAFETY: called before this process starts any thread (the runtime, the log and the watchers come later).
        unsafe { std::env::remove_var(k) };
    }
    for (k, v) in delphi_core::handoff::applicable(env) {
        // SAFETY: as above, one thread.
        unsafe { std::env::set_var(k, v) };
    }
    if let Some(v) = own_release {
        // SAFETY: as above, one thread.
        unsafe { std::env::set_var(RELEASE_VERSION, v) };
    }
}

/// The variable through which `delphi __core` tells the daemon its program's release.
const RELEASE_VERSION: &str = "DELPHI_RELEASE_VERSION";

/// The exit status of a daemon that found the workspace lock held (`specs/137` §4.2 item 3).
pub const LOCK_LOST: i32 = 4;

/// Take the workspace lock by path (`specs/137` §4.2 item 3). Another daemon holds it: exit [`LOCK_LOST`], touching none of its
/// sockets or its presence file. The path is the one every release uses, so an old and a new daemon exclude each other.
fn lock_by_path(path: &std::path::Path) -> File {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    let f = std::fs::OpenOptions::new().create(true).read(true).write(true).truncate(false).mode(0o600).open(path).unwrap_or_else(|e| die(&format!("workspace lock: {e}")));
    // SAFETY: flock on a descriptor this function owns.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
            eprintln!("delphi-core: another daemon holds this workspace's lock; this one exits");
            delphi_core::elog::warn("daemon", "lock_lost", "another daemon holds the workspace lock", serde_json::json!({"phase": "startup"}));
            std::process::exit(LOCK_LOST);
        }
        die(&format!("workspace lock: {e}"));
    }
    f
}
