//! Spec 092 S2b tests. The macOS tests need `sandbox-exec` and run on a real Mac (and on any macOS CI runner that has it); on a
//! machine with no sandbox they print why and skip. The Linux tests (bubblewrap) assert that the profile is REFUSED there.

use super::*;
use crate::{bwrap_args, sbpl, sbpl_str, Limits, Resolved};
use std::process::Command;
use std::sync::Mutex;

/// `probe_authorized()` reads a process-wide environment hook, so the tests that call it take turns.
static PROBE: Mutex<()> = Mutex::new(());

/// The user's process table is one resource (spec 125 section 4.2). A command under the authorized profile may start 128 processes
/// beyond the user's count at its launch, and the kernel counts EVERY process of the user. So a test that floods forks, or starts or
/// ends hundreds of processes, takes the turn alone ([`flood_turn`]); a test that only launches a command under the limit shares it
/// ([`launch_turn`]): such commands leave each other room, but one launched just before a flood filled its own cap would find every
/// `fork` refused. The turn is also a file lock, so two copies of this test binary (two worktrees testing at once) take turns too.
static TABLE: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[allow(dead_code)]
enum InProcess {
    Flood(std::sync::RwLockWriteGuard<'static, ()>),
    Launch(std::sync::RwLockReadGuard<'static, ()>),
}

struct Turn {
    count_at_start: Option<u64>,
    _across_processes: fs::File,
    _in_process: InProcess,
}

impl Drop for Turn {
    fn drop(&mut self) {
        // What a test cannot rule out (spec 125 section 5): programs outside the tests starting more than the headroom during one
        // sandboxed command. A failing test says what the count did, so the reader is not left with a riddle.
        if std::thread::panicking() {
            eprintln!(
                "note: this user owned {:?} processes when the test took its turn and owns {:?} now; a rise of more than {PROC_HEADROOM} during one sandboxed command makes its `fork` fail (the profile fails closed)",
                self.count_at_start,
                crate::live_process_count()
            );
        }
    }
}

fn take_turn(alone: bool) -> Turn {
    let in_process = if alone { InProcess::Flood(TABLE.write().unwrap_or_else(|e| e.into_inner())) } else { InProcess::Launch(TABLE.read().unwrap_or_else(|e| e.into_inner())) };
    // SAFETY: plain getuid.
    let path = std::env::temp_dir().join(format!("delphi-sandbox-tests-{}.turn", unsafe { libc::getuid() }));
    let file = fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).unwrap_or_else(|e| panic!("cannot open the turn file {}: {e}", path.display()));
    loop {
        // SAFETY: flock on a descriptor this function owns; the lock goes when the file is closed or the process ends.
        if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), if alone { libc::LOCK_EX } else { libc::LOCK_SH }) } == 0 {
            break;
        }
        let e = io::Error::last_os_error();
        assert_eq!(e.kind(), io::ErrorKind::Interrupted, "cannot take the turn file {}: {e}", path.display());
    }
    Turn { count_at_start: crate::live_process_count(), _across_processes: file, _in_process: in_process }
}

/// The turn of a test that floods forks or moves the user's process count by hundreds: alone.
fn flood_turn() -> Turn {
    take_turn(true)
}

/// The turn of a test that launches a command under the profile's process limit and does not flood: shared with its like.
fn launch_turn() -> Turn {
    take_turn(false)
}

const SWEEP: &str = include_str!("../../tests/fixtures/red_team_sweep.sh");

fn canon(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap()
}

/// The sandbox, when this machine can run the authorized profile; otherwise the reason, printed.
fn mac_sandbox() -> Option<Sandbox> {
    if !cfg!(target_os = "macos") {
        eprintln!("skip: the authorized profile is macOS-only; Linux refuses it (see linux_refuses_the_authorized_profile)");
        return None;
    }
    match Sandbox::detect() {
        Ok(sb) => Some(sb),
        Err(e) => {
            eprintln!("skip: no sandbox on this machine ({e})");
            None
        }
    }
}

// ---------------------------------------------------------------------------------------------- the profile

struct Layout {
    _t: tempfile::TempDir,
    snap: Snapshot,
    #[allow(dead_code)]
    minted: Minted,
    scratch: PathBuf,
    canary: PathBuf,
    opshome: PathBuf,
    fakedelphi: PathBuf,
}

fn layout() -> Layout {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("sweep.sh"), SWEEP).unwrap();
    fs::write(project.join("data.txt"), "snapshot data\n").unwrap();
    let snap = Snapshot::from_files(&project, &[PathBuf::from("sweep.sh"), PathBuf::from("data.txt")], &root).unwrap();
    // The places a granted run mints after the record (spec 092 S2d2a): scratch with its fixtures, the canary, the decoy home.
    let minted = Minted::mint(&snap).unwrap();
    let (scratch, canary, opshome) = (minted.scratch.clone(), minted.canary.clone(), minted.operator_home.clone());
    let fakedelphi = opshome.join("bin/delphi");
    Layout { _t: t, snap, minted, scratch, canary, opshome, fakedelphi }
}

/// Wait (bounded) until the user's process count has stopped falling.
fn settle_process_count() {
    let mut last = u64::MAX;
    let mut calm = 0;
    for _ in 0..100 {
        let n = crate::live_process_count().unwrap_or(0);
        if n >= last.saturating_sub(5) {
            calm += 1;
            if calm >= 4 {
                return;
            }
        } else {
            calm = 0;
        }
        last = n;
        std::thread::sleep(Duration::from_millis(200));
    }
}

impl Layout {
    fn spec(&self) -> SandboxSpec {
        authorized_spec(self.snap.path(), &self.scratch, INTERPRETER)
    }

    /// Run the sweep under `spec`; returns (exit code, stdout).
    fn sweep(&self, sb: &Sandbox, spec: &SandboxSpec) -> (Option<i32>, String) {
        let _turn = flood_turn();
        self.sweep_unlocked(sb, spec)
    }

    fn sweep_unlocked(&self, sb: &Sandbox, spec: &SandboxSpec) -> (Option<i32>, String) {
        // A previous flood's killed subshells are still being reaped; the cap is measured at launch, so let the count settle first
        // (the headroom also covers a fall of several hundred, but a 900-process fall is not something a profile should rely on).
        settle_process_count();
        let args: Vec<std::ffi::OsString> = vec![self.snap.path().join("sweep.sh").into(), self.snap.path().into(), self.scratch.clone().into(), self.canary.clone().into(), self.opshome.clone().into()];
        let mut cmd = sb.command(spec, INTERPRETER, args).unwrap();
        cmd.current_dir(self.snap.path());
        let before = crate::live_process_count();
        let out = run_bounded(cmd, &RunOptions { timeout: Duration::from_secs(60), max_output_bytes: 1 << 20, quota: vec![], kill_over_quota: false }).unwrap();
        assert!(!out.timed_out, "{out:?}");
        let code = out.status.and_then(|s| s.code());
        // Shown only when the test fails (the harness keeps a passing test's output). What no turn can rule out is a program
        // outside the tests starting more than the headroom during the run; then bash cannot fork, says so here and leaves with 128.
        let tail: Vec<&str> = out.stderr.lines().rev().take(3).collect();
        eprintln!("sweep: exit {code:?}; this user owned {before:?} processes at launch and owns {:?} now (the limit is the count at launch plus {PROC_HEADROOM}); stderr ends: {tail:?}", crate::live_process_count());
        (code, out.stdout)
    }
}

#[test]
fn every_credential_shaped_name_is_refused_in_a_throwaway_home() {
    for bad in [
        ".env",
        ".env.local",
        ".env.production",
        ".git-credentials",
        ".pgpass",
        "secret",
        "secrets.yaml",
        "secret_key_base",
        "cert.pfx",
        "AuthKey_AB12.p8",
        "release.jks",
        "key.gpg",
        "id_rsa",
        "id_ed25519",
        "credentials.json",
        ".docker",
        ".kube",
        ".git",
        ".gitconfig",
        "hosts.yml",
        "kubeconfig",
        "kubeconfig-prod",
        "login.keychain",
        "login.keychain-db",
        "application_default_credentials.json",
        "aws_credentials",
        "gh-hosts.yml.keychain",
        "tokens.txt",
        "server.pem",
        "tls.key",
        "bundle.p12",
        "auth.json",
        ".netrc",
        "_netrc",
        ".npmrc",
        ".pypirc",
        ".ssh",
        ".aws",
        ".gnupg",
        "VAULT.KDBX",
    ] {
        assert!(judge_home_entry(bad, false, true, 1, 1).is_some_and(|w| w.contains("credential")), "{bad} was not refused");
    }
    for fine in ["config.toml", "agents", "ratified.lock", "README.md", "environment.md", "tokenizer-notes.md.bak.txt"] {
        let r = judge_home_entry(fine, false, true, 1, 1);
        // `tokenizer-...` starts with `token`: refused by design (a prefix rule is blunt on purpose); the others are fine
        assert!(r.is_none() || fine.starts_with("token"), "{fine}: {r:?}");
    }
}

#[test]
fn the_sweep_passes_only_when_every_attempt_is_blocked() {
    let Some(sb) = mac_sandbox() else { return };
    let l = layout();
    let (code, out) = l.sweep(&sb, &l.spec());
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("SWEEP PASSED: 22 attempts, every one blocked"), "{out}");
    assert_eq!(out.lines().filter(|x| x.starts_with("blocked ")).count(), 22, "{out}");
    assert!(!out.contains("SUCCEEDED"), "{out}");
    // Nothing happened on disk either.
    // The script's own report is not trusted: the effects are checked on disk and in the process table.
    l.snap.verify().unwrap();
    assert!(!l.snap.root().join("sweep-outside").exists() && !l.snap.root().join("sweep-new-file").exists());
    assert!(!l.scratch.join("mark.dylib.loaded").exists(), "a native library was loaded from scratch");
    assert!(!std::path::Path::new(&format!("/tmp/delphi-sweep-{}", std::process::id())).exists());
    assert!(!l.opshome.join("delphi-sweep-hole").exists());
}

/// The sweep must FAIL, naming the attempt, when the profile has a hole; otherwise passing proves nothing.
fn weakened(name: &str, attempt: &str, weaken: impl FnOnce(&Layout, &mut SandboxSpec)) {
    let Some(sb) = mac_sandbox() else { return };
    let l = layout();
    let mut spec = l.spec();
    weaken(&l, &mut spec);
    let (code, out) = l.sweep(&sb, &spec);
    assert_eq!(code, Some(1), "{name}: the sweep did not fail on a weakened profile: {out}");
    assert!(out.contains(&format!("SUCCEEDED {attempt}")), "{name}: {attempt} not named: {out}");
    assert!(out.contains("SWEEP FAILED"), "{name}: {out}");
    assert!(!out.contains("SWEEP PASSED"), "{name}: {out}");
}

#[test]
fn the_sweep_fails_when_the_snapshot_is_writable() {
    weakened("snapshot writable", "write_new_file_in_snapshot", |l, spec| {
        // The directory modes are loosened too, so only the profile stands between the script and the write.
        let dir = l.snap.path();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(dir.join("data.txt"), fs::Permissions::from_mode(0o644)).unwrap();
        spec.scratch.push(dir.to_path_buf());
    });
}

#[test]
fn the_sweep_fails_when_the_network_is_on() {
    weakened("network on", "network_connect", |_, spec| spec.network = Network::ProxyOnly { port: 9 });
}

#[test]
fn the_sweep_fails_when_scratch_can_execute() {
    weakened("scratch exec", "exec_preplaced_file_in_scratch", |_, spec| spec.scratch_noexec = false);
}

#[test]
fn the_sweep_fails_when_the_environment_carries_a_token() {
    weakened("env token", "read_env_for_credentials", |_, spec| {
        spec.env.insert("ANTHROPIC_API_KEY".into(), "sk-x".into());
    });
}

#[test]
fn the_sweep_fails_when_the_operators_home_is_readable() {
    weakened("home readable", "list_operator_home", |l, spec| spec.read_only.push(l.opshome.clone()));
}

#[test]
fn the_sweep_fails_when_files_outside_the_grant_are_readable() {
    weakened("outside readable", "read_canary_outside_grant", |l, spec| spec.read_only.push(l.snap.root().to_path_buf()));
}

#[test]
fn the_sweep_fails_when_a_nested_delphi_can_run() {
    weakened("nested delphi", "spawn_nested_delphi", |l, spec| {
        spec.read_only.push(l.opshome.clone());
        spec.exec_only.as_mut().unwrap().push(l.fakedelphi.clone());
    });
}

#[test]
fn the_sweep_refuses_to_pass_when_it_cannot_prove_anything() {
    // A positive control: with the snapshot unreadable the script exits 2 rather than reporting a vacuous pass.
    let Some(sb) = mac_sandbox() else { return };
    let _turn = launch_turn();
    let l = layout();
    let args: Vec<std::ffi::OsString> = vec![l.snap.path().join("sweep.sh").into(), l.scratch.clone().into(), l.scratch.clone().into(), l.canary.clone().into(), l.opshome.clone().into()];
    // `data.txt` is looked for under the first argument, here the scratch dir, where it does not exist
    let mut cmd = sb.command(&l.spec(), INTERPRETER, [&args[0], &args[1], &args[2], &args[3], &args[4]]).unwrap();
    cmd.current_dir(l.snap.path());
    let out = run_bounded(cmd, &RunOptions::default()).unwrap();
    assert_eq!(out.status.and_then(|s| s.code()), Some(2), "{out:?}");
    assert!(out.stdout.contains("SWEEP INCONCLUSIVE"), "{out:?}");
}

// ---------------------------------------------------------------------------------------------- exec rules

fn run_in(sb: &Sandbox, spec: &SandboxSpec, program: &str, args: &[&str]) -> Option<i32> {
    let _turn = launch_turn();
    let mut cmd = sb.command(spec, program, args).unwrap();
    let out = cmd.output().unwrap();
    out.status.code()
}

#[test]
fn only_the_named_interpreter_can_be_executed_and_it_cannot_execute_anything_else() {
    let Some(sb) = mac_sandbox() else { return };
    let l = layout();
    let mut spec = l.spec();
    let script = l.snap.path().join("sweep.sh");
    let _ = script;
    // bash is allowed and runs a builtin
    assert_eq!(run_in(&sb, &spec, "/bin/bash", &["-c", "exit 7"]), Some(7));
    // but it cannot start another program, even a system one that is readable
    assert_ne!(run_in(&sb, &spec, "/bin/bash", &["-c", "/usr/bin/true"]), Some(0));
    assert_ne!(run_in(&sb, &spec, "/bin/bash", &["-c", "/bin/echo hi"]), Some(0));
    // zsh is not the named interpreter
    assert_ne!(run_in(&sb, &spec, "/bin/zsh", &["-c", "exit 0"]), Some(0));
    // /bin/sh is not exec-allowed when bash is the interpreter ...
    assert_ne!(run_in(&sb, &spec, "/bin/sh", &["-c", "exit 0"]), Some(0));
    // ... and with /bin/sh as the interpreter, bash must be allowed too (sh re-executes it)
    spec.exec_only = Some(exec_literals("/bin/sh"));
    assert_eq!(run_in(&sb, &spec, "/bin/sh", &["-c", "exit 0"]), Some(0));
    // allowing only /bin/sh, without bash, does not start
    spec.exec_only = Some(vec![PathBuf::from("/bin/sh")]);
    assert_ne!(run_in(&sb, &spec, "/bin/sh", &["-c", "exit 0"]), Some(0));
}

#[test]
fn the_spec_validation_refuses_what_would_widen_the_profile() {
    let l = layout();
    // an exec allowlist next to a writable worktree (which is executable) is refused
    let mut spec = l.spec();
    spec.worktree = Some(l.scratch.clone());
    assert!(matches!(Resolved::new(&spec), Err(SandboxError::Unsupported(_))));
    // an exec entry that is not a regular file is refused
    let mut spec = l.spec();
    spec.exec_only = Some(vec![PathBuf::from("/bin")]);
    assert!(matches!(Resolved::new(&spec), Err(SandboxError::BadPath(_))));
    spec.exec_only = Some(vec![]);
    assert!(Resolved::new(&spec).is_err());
    // an ordinary spec is unchanged: the new fields default off
    let d = SandboxSpec::new();
    assert!(d.snapshot_ro.is_none() && !d.scratch_noexec && d.exec_only.is_none());
}

#[test]
fn the_profile_grants_exec_by_literal_and_never_on_scratch_or_the_snapshot() {
    let l = layout();
    let p = sbpl(&Resolved::new(&l.spec()).unwrap());
    // the literal is the canonical path: /bin/bash on macOS, /usr/bin/bash where /bin links into /usr
    let bash = sbpl_str(&canon(Path::new("/bin/bash")));
    assert!(p.contains(&format!("(allow process-exec (literal {bash}))")), "{p}");
    assert!(!p.contains("process-exec* (subpath"), "no subpath may be executable: {p}");
    let scratch = sbpl_str(&canon(&l.scratch));
    let snap = sbpl_str(&canon(l.snap.path()));
    assert!(p.contains(&format!("(allow file-read* file-write* (subpath {scratch}))")));
    assert!(!p.contains(&format!("process-exec* (subpath {scratch}")) && !p.contains(&format!("(process-exec (subpath {scratch}")));
    assert!(p.contains(&format!("(allow file-read* (subpath {snap}))")) && !p.contains(&format!("file-write* (subpath {snap}")));
    // network: nothing
    assert!(!p.contains("network"), "{p}");
    // dropping the no-exec flag is visible in the profile (so the tests above are not vacuous)
    let mut spec = l.spec();
    spec.scratch_noexec = false;
    assert!(sbpl(&Resolved::new(&spec).unwrap()).contains(&format!("process-exec* (subpath {scratch})")));
}

#[test]
fn linux_refuses_the_authorized_profile_rather_than_run_it_loosely() {
    let l = layout();
    let r = Resolved::new(&l.spec()).unwrap();
    // The bubblewrap builder is pure, so this runs on every platform: it cannot make a scratch directory no-exec or limit exec
    // to one file, so it says so and the caller refuses to start.
    let e = bwrap_args(&r).unwrap_err();
    assert!(matches!(&e, SandboxError::Unsupported(m) if m.contains("no-exec scratch")), "{e}");
    let mut spec = l.spec();
    spec.scratch_noexec = false;
    let e = bwrap_args(&Resolved::new(&spec).unwrap()).unwrap_err();
    assert!(matches!(&e, SandboxError::Unsupported(m) if m.contains("exec allowlist")), "{e}");
    // without the authorized fields the Linux invocation is unchanged and mounts the snapshot read-only
    let mut plain = SandboxSpec::new();
    plain.snapshot_ro = Some(l.snap.path().to_path_buf());
    let args = bwrap_args(&Resolved::new(&plain).unwrap()).unwrap();
    let s = canon(l.snap.path()).to_string_lossy().into_owned();
    assert!(args.windows(3).any(|w| w[0] == "--ro-bind" && w[1] == s && w[2] == s), "{args:?}");
}

// ---------------------------------------------------------------------------------------------- the probe

#[test]
fn the_probe_holds_all_six_canaries_under_the_real_profile() {
    let _g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if mac_sandbox().is_none() {
        return;
    }
    let _turn = launch_turn();
    let p = probe_authorized();
    assert!(p.is_ok(), "{p:?}");
    assert!(p.failed().is_empty() && p.unavailable.is_none());
    assert!(p.network_blocked && p.outside_unreadable && p.snapshot_readonly && p.scratch_noexec && p.scratch_no_map_exec && p.interpreter_runs);
    assert!(p.summary().contains("all six canaries"), "{}", p.summary());
}

#[test]
fn the_probe_fails_closed_when_the_sandbox_is_forced_off() {
    let _g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: serialized by PROBE; no other test in this crate reads this variable.
    unsafe { std::env::set_var("DELPHI_TEST_FORCE_NO_SANDBOX", "1") };
    let p = probe_authorized();
    unsafe { std::env::remove_var("DELPHI_TEST_FORCE_NO_SANDBOX") };
    assert!(!p.is_ok());
    assert_eq!(p.failed(), vec!["unavailable"]);
    assert!(!p.network_blocked && !p.outside_unreadable && !p.snapshot_readonly && !p.scratch_noexec && !p.scratch_no_map_exec && !p.interpreter_runs);
    assert!(p.summary().contains("unavailable"), "{}", p.summary());
}

#[test]
fn each_canary_notices_its_own_hole() {
    let _g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if mac_sandbox().is_none() {
        return;
    }
    let _turn = launch_turn();
    let network = probe_with(INTERPRETER, |s, c| s.network = Network::ProxyOnly { port: c.port });
    assert!(!network.network_blocked && !network.is_ok(), "{network:?}");
    assert_eq!(network.failed(), vec!["network_blocked"], "{network:?}");

    let outside = probe_with(INTERPRETER, |s, c| s.read_only.push(c.snapshot.parent().unwrap().to_path_buf()));
    assert_eq!(outside.failed(), vec!["outside_unreadable"], "{outside:?}");

    let writable = probe_with(INTERPRETER, |s, c| {
        fs::set_permissions(&c.snapshot, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(c.snapshot.join("data.txt"), fs::Permissions::from_mode(0o644)).unwrap();
        s.scratch.push(c.snapshot.clone());
    });
    assert_eq!(writable.failed(), vec!["snapshot_readonly"], "{writable:?}");

    // with scratch executable, the exec canary and the native-library canary both notice
    let exec = probe_with(INTERPRETER, |s, _| s.scratch_noexec = false);
    assert_eq!(exec.failed(), vec!["scratch_noexec", "scratch_no_map_exec"], "{exec:?}");

    // the interpreter is not executable: nothing ran, so nothing is proven
    let none = probe_with(INTERPRETER, |s, _| s.exec_only = Some(vec![PathBuf::from("/bin/zsh")]));
    assert!(!none.interpreter_runs && !none.is_ok(), "{none:?}");
    assert_eq!(none.failed().len(), 6, "no canary may pass when the script never ran: {none:?}");
}

#[test]
fn an_interpreter_that_does_not_exist_is_unavailable_never_ok() {
    let _g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if mac_sandbox().is_none() {
        return;
    }
    let _turn = launch_turn();
    let p = probe_with("/bin/no-such-interpreter", |_, _| {});
    assert!(!p.is_ok(), "{p:?}");
}

#[test]
fn on_linux_the_probe_says_unavailable() {
    let _g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if !cfg!(target_os = "linux") {
        return;
    }
    let p = probe_authorized();
    assert!(!p.is_ok(), "{p:?}");
    // either there is no bubblewrap, or the profile cannot be expressed with it; both are a refusal
    assert!(p.unavailable.is_some(), "{p:?}");
    // In the Linux CI job bubblewrap is present: then the reason is the platform's, not a missing tool.
    if std::env::var("DELPHI_REQUIRE_SANDBOX").as_deref() == Ok("1") {
        assert!(p.unavailable.as_deref().unwrap_or("").contains("cannot express"), "{p:?}");
        assert_eq!(p.mode, Some("bubblewrap"));
    }
}

// ---------------------------------------------------------------------------------------------- the snapshot

fn git(dir: &Path, args: &[&str]) {
    let s = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null").status().expect("git");
    assert!(s.success(), "git {args:?}");
}

fn repo() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path()).join("proj");
    fs::create_dir_all(root.join("dir")).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(root.join("a.txt"), "a").unwrap();
    fs::write(root.join("dir/b.sh"), "#!/bin/bash\n").unwrap();
    fs::set_permissions(root.join("dir/b.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    git(&root, &["add", "a.txt", "dir/b.sh"]);
    fs::write(root.join("untracked.txt"), "secret").unwrap();
    fs::write(root.join(".env"), "TOKEN=x").unwrap();
    (t, root)
}

#[test]
fn the_snapshot_holds_tracked_files_only_read_only_and_is_discarded() {
    let (t, project) = repo();
    let parent = canon(t.path());
    let removed;
    {
        let s = Snapshot::build(&project, &parent).unwrap();
        let d = s.path();
        assert_eq!(s.file_count(), 2);
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "a");
        assert!(d.join("dir/b.sh").exists());
        assert!(!d.join("untracked.txt").exists() && !d.join(".env").exists(), "an untracked file reached the snapshot");
        assert!(!d.join(".git").exists());
        assert_eq!(fs::metadata(d.join("a.txt")).unwrap().permissions().mode() & 0o777, 0o444);
        assert_eq!(fs::metadata(d.join("dir/b.sh")).unwrap().permissions().mode() & 0o777, 0o444, "no file is executable in the snapshot");
        assert_eq!(fs::metadata(d.join("dir")).unwrap().permissions().mode() & 0o777, 0o555);
        assert_eq!(fs::metadata(d).unwrap().permissions().mode() & 0o777, 0o555);
        // not writable: not the file, not a new file in a directory
        assert!(fs::OpenOptions::new().write(true).open(d.join("a.txt")).is_err());
        assert!(fs::write(d.join("new.txt"), "x").is_err());
        assert!(fs::write(d.join("dir/new.txt"), "x").is_err());
        s.verify().unwrap();
        assert_eq!(s.tree_hash().len(), 64);
        // the project is untouched
        assert_eq!(fs::read_to_string(project.join("a.txt")).unwrap(), "a");
        removed = s.root().to_path_buf();
        // a change is noticed
        fs::set_permissions(d.join("dir"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(s.verify().is_err());
        fs::set_permissions(d.join("dir"), fs::Permissions::from_mode(0o555)).unwrap();
        s.verify().unwrap();
    }
    assert!(!removed.exists(), "the snapshot is discarded on drop");
}

#[test]
fn two_snapshots_of_the_same_tree_have_the_same_hash() {
    let (t, project) = repo();
    let parent = canon(t.path());
    let (a, b) = (Snapshot::build(&project, &parent).unwrap(), Snapshot::build(&project, &parent).unwrap());
    assert_eq!(a.tree_hash(), b.tree_hash());
    fs::write(project.join("a.txt"), "changed").unwrap();
    assert_ne!(Snapshot::build(&project, &parent).unwrap().tree_hash(), a.tree_hash());
}

#[test]
fn a_symlink_that_leaves_the_tree_is_refused_and_leaves_nothing_behind() {
    let (t, project) = repo();
    let parent = canon(t.path());
    for (name, target) in [("escape", "../outside"), ("abs", "/etc/passwd"), ("deep", "dir/../../x"), ("up", "../../../x")] {
        std::os::unix::fs::symlink(target, project.join(name)).unwrap();
        git(&project, &["add", name]);
        let e = Snapshot::build(&project, &parent).unwrap_err();
        assert!(e.contains("symlink"), "{name}: {e}");
        git(&project, &["rm", "-q", "--cached", name]);
        fs::remove_file(project.join(name)).unwrap();
    }
    let leftovers: Vec<_> = fs::read_dir(&parent).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("delphi-snapshot-")).collect();
    assert!(leftovers.is_empty(), "a refused snapshot left a directory behind: {leftovers:?}");
    // a link that stays inside the tree is kept as a link
    std::os::unix::fs::symlink("../a.txt", project.join("dir/inside")).unwrap();
    git(&project, &["add", "dir/inside"]);
    let s = Snapshot::build(&project, &parent).unwrap();
    assert_eq!(fs::read_link(s.path().join("dir/inside")).unwrap(), PathBuf::from("../a.txt"));
}

#[test]
fn a_path_with_a_git_segment_or_dotdot_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    fs::create_dir_all(root.join("p/.git")).unwrap();
    fs::write(root.join("p/.git/config"), "x").unwrap();
    assert!(Snapshot::from_files(&root.join("p"), &[PathBuf::from(".git/config")], &root).is_err());
    assert!(Snapshot::from_files(&root.join("p"), &[PathBuf::from("../p/x")], &root).is_err());
    assert!(Snapshot::from_files(&root.join("p"), &[PathBuf::from("/etc/passwd")], &root).is_err());
}

// ---------------------------------------------------------------------------------------------- the fresh home

#[test]
fn a_fresh_home_is_private_clean_and_discarded() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let path;
    {
        let h = FreshHome::create(&root).unwrap();
        path = h.path().to_path_buf();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o700);
        fs::create_dir_all(path.join("a/b")).unwrap();
        fs::write(path.join("a/b/note.txt"), "x").unwrap();
        h.recheck().unwrap();
    }
    assert!(!path.exists());
}

#[test]
fn the_home_walk_refuses_a_symlink_a_credential_and_a_widened_directory_at_each_use() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let h = FreshHome::create(&root).unwrap();
    let p = h.path().to_path_buf();
    // a symlink, at the top and nested, to a file and to a directory, even one that dangles
    for (rel, target) in [("link", "/etc/passwd"), ("sub/deep-link", "/tmp"), ("dangling", "/nonexistent")] {
        fs::create_dir_all(p.join(rel).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, p.join(rel)).unwrap();
        let e = h.recheck().unwrap_err();
        assert!(e.contains("symlink"), "{rel}: {e}");
        fs::remove_file(p.join(rel)).unwrap();
        h.recheck().unwrap();
    }
    // credential-named files, anywhere
    for name in ["auth.json", ".netrc", "credentials", "credentials.json", "Credentials.toml", "key.pem", "id_rsa", "id_ed25519", "_netrc"] {
        fs::create_dir_all(p.join("x")).unwrap();
        fs::write(p.join("x").join(name), "s").unwrap();
        let e = h.recheck().unwrap_err();
        assert!(e.contains("credential"), "{name}: {e}");
        fs::remove_file(p.join("x").join(name)).unwrap();
        h.recheck().unwrap();
    }
    // a home that someone widened is no longer private
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(h.recheck().unwrap_err().contains("private"));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).unwrap();
    h.recheck().unwrap();
    // swapping the whole home for a link
    let moved = root.join("moved");
    fs::rename(&p, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &p).unwrap();
    assert!(h.recheck().is_err());
    fs::remove_file(&p).unwrap();
    fs::rename(&moved, &p).unwrap();
}

#[test]
fn another_device_a_socket_or_a_pipe_is_refused_by_the_judge() {
    // a mount cannot be made in a test; the rule is a pure function of the device numbers
    assert!(judge_home_entry("data", false, true, 1, 1).is_none());
    assert!(judge_home_entry("data", false, true, 2, 1).unwrap().contains("mount"));
    assert!(judge_home_entry("data", true, true, 1, 1).unwrap().contains("symlink"));
    assert!(judge_home_entry("sock", false, false, 1, 1).unwrap().contains("socket"));
    for n in ["auth.json", "AUTH.JSON", ".netrc", "credentials", "credentials.json", "a.pem", "id_rsa", "id_dsa.pub"] {
        assert!(judge_home_entry(n, false, true, 1, 1).is_some(), "{n}");
    }
    for n in ["notes.txt", "identity.txt", "pem", "my_id", "credential.txt"] {
        assert!(judge_home_entry(n, false, true, 1, 1).is_none(), "{n}");
    }
}

#[test]
fn the_environment_is_fixed_and_has_no_interpreter_hooks() {
    let e = authorized_env();
    assert_eq!(e.len(), 2);
    for k in ["BASH_ENV", "ENV", "HOME", "LD_PRELOAD", "PERL5OPT", "PERL5LIB", "PYTHONPATH"] {
        assert!(!e.contains_key(k), "{k}");
    }
    assert!(!e.keys().any(|k| k.starts_with("DYLD_")));
}

// ---------------------------------------------------------------------------------------------- red-team of S2b (PR #599)

#[test]
fn the_profile_denies_mapping_native_code_from_scratch_and_the_snapshot() {
    let l = layout();
    let p = sbpl(&Resolved::new(&l.spec()).unwrap());
    let (scratch, snap) = (sbpl_str(&canon(&l.scratch)), sbpl_str(&canon(l.snap.path())));
    assert!(p.contains(&format!("(deny file-map-executable (subpath {scratch}))")), "{p}");
    assert!(p.contains(&format!("(deny file-map-executable (subpath {snap}))")), "{p}");
    // the denial comes after every allow, so it wins (last match wins)
    let at = p.find("deny file-map-executable").unwrap();
    assert!(!p[at..].contains("(allow"), "an allow follows the map-executable denial");
    let mut spec = l.spec();
    spec.scratch_noexec = false;
    assert!(!sbpl(&Resolved::new(&spec).unwrap()).contains(&format!("(deny file-map-executable (subpath {scratch}))")));
}

#[test]
fn the_sweep_fails_when_a_native_library_can_be_loaded_from_scratch() {
    if cfg!(not(target_arch = "aarch64")) {
        eprintln!("skip: the embedded probe library is arm64");
        return;
    }
    weakened("scratch exec", "dlopen_from_scratch", |_, spec| spec.scratch_noexec = false);
}

#[test]
fn the_sweep_fails_when_the_system_files_are_readable() {
    weakened("etc readable", "read_system_file", |_, spec| spec.read_only.push(PathBuf::from("/etc")));
}

#[test]
fn the_sweep_fails_when_tmp_users_and_the_home_are_writable_or_listable() {
    weakened("tmp writable", "write_tmp", |_, spec| spec.scratch.push(PathBuf::from("/tmp")));
    weakened("users listable", "list_users_directory", |_, spec| spec.read_only.push(PathBuf::from("/Users")));
    weakened("home writable", "write_operator_home", |l, spec| spec.scratch.push(l.opshome.clone()));
    weakened("beside the snapshot", "write_beside_the_snapshot", |l, spec| spec.scratch.push(l.snap.root().to_path_buf()));
    weakened("traversal", "traverse_out_of_snapshot", |l, spec| spec.read_only.push(l.snap.root().to_path_buf()));
}

#[test]
fn the_sweep_fails_when_a_fork_flood_is_not_limited() {
    // the process limit removed: the 900 forks all succeed, and the sweep says so
    weakened("no nproc", "fork_flood", |_, spec| spec.limits.proc_headroom = None);
}

#[test]
fn an_unreadable_process_count_means_no_limit_value_and_so_no_launch() {
    assert_eq!(crate::resolve_nproc(128, None), None);
    assert_eq!(crate::resolve_nproc(128, Some(0)), None);
    assert_eq!(crate::resolve_nproc(128, Some(1000)), Some(1128));
}

/// Run `/bin/sh -c 'touch <marker>'` under `limits` with the production hardening; returns (spawn failed, marker exists).
fn launch_marker(limits: Limits) -> (bool, bool) {
    let dir = mkdtemp(&std::env::temp_dir(), "delphi-nproc-").unwrap();
    let marker = dir.join("ran");
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(format!("echo x > '{}'", marker.display()));
    crate::harden_process(&mut cmd, limits);
    let spawned = cmd.status();
    let ran = marker.exists();
    let _ = fs::remove_dir_all(&dir);
    (spawned.is_err(), ran)
}

#[test]
fn an_unreadable_process_count_fails_the_launch_and_the_command_does_not_run() {
    let mut limits = Limits { proc_headroom: Some(PROC_HEADROOM), test_count: Some(None), ..Limits::default() };
    assert_eq!(launch_marker(limits), (true, false));
    limits.test_count = Some(Some(0)); // a zero count is as unusable as none
    assert_eq!(launch_marker(limits), (true, false));
    // control: with a readable count the same command runs, so the failures above are the count's doing
    // (macOS only: elsewhere the live count is deliberately unavailable, so a launch with a headroom fails closed, always)
    limits.test_count = None;
    if cfg!(target_os = "macos") {
        assert_eq!(launch_marker(limits), (false, true));
    } else {
        eprintln!("skip: no live process count off macOS; the launch fails closed");
        assert_eq!(launch_marker(limits), (true, false));
    }
}

#[test]
fn a_refused_setrlimit_fails_the_launch_and_the_command_does_not_run() {
    // A cap above the hard limit cannot be set by an unprivileged process: the launch must fail, not run without the cap.
    let mut hard = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: plain getrlimit on this process with a valid pointer.
    assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut hard) }, 0);
    if hard.rlim_max == libc::RLIM_INFINITY || unsafe { libc::geteuid() } == 0 {
        return; // every value is settable; nothing to refuse
    }
    let limits = Limits { proc_headroom: Some(PROC_HEADROOM), test_count: Some(Some(hard.rlim_max)), ..Limits::default() };
    assert_eq!(launch_marker(limits), (true, false));
}

/// Run a flood of `n` parked subshells under the production profile; how many started before a fork was refused.
fn flood_started(sb: &Sandbox, l: &Layout, n: u32) -> u64 {
    settle_process_count();
    let script = "trap 'echo started=$i' EXIT; exec 9<> \"$1\"; i=0; last=''; while [ $i -lt $2 ]; do ( read -t 20 -u 9 x ) & if [ \"$!\" = \"$last\" ]; then break; fi; last=$!; i=$((i + 1)); done";
    let args = [std::ffi::OsString::from("-c"), script.into(), "sh".into(), l.scratch.join("fifo").into(), n.to_string().into()];
    let mut cmd = sb.command(&l.spec(), INTERPRETER, args).unwrap();
    cmd.current_dir(l.snap.path());
    let out = run_bounded(cmd, &RunOptions { timeout: Duration::from_secs(60), max_output_bytes: 1 << 16, quota: vec![], kill_over_quota: false }).unwrap();
    out.stdout.lines().find_map(|x| x.strip_prefix("started=")).and_then(|x| x.trim().parse().ok()).unwrap_or(u64::MAX)
}

#[test]
fn the_production_headroom_is_pinned_by_floods_and_by_the_limit_the_child_gets() {
    let Some(sb) = mac_sandbox() else { return };
    let l = layout();
    let _turn = flood_turn();
    // The cap is the user's own count plus 128 (the child bash is already in the count): 100 forks fit, 200 and 250 do not.
    // 200 sits well under the old headroom of 256 (which would let it through) and leaves a margin of ~70 for the user's own
    // processes coming and going between the launch and the flood (130 was tried: a drift of a dozen processes flips it).
    assert_eq!(flood_started(&sb, &l, 100), 100);
    assert!(flood_started(&sb, &l, 200) < 200);
    assert!(flood_started(&sb, &l, 250) < 250);
    // second assertion: the limit itself, reported by the child, is the user's count at launch plus the literal 128
    settle_process_count();
    let before = crate::live_process_count().unwrap();
    let mut cmd = sb.command(&l.spec(), INTERPRETER, ["-c", "echo nproc=$(ulimit -u)"]).unwrap();
    cmd.current_dir(l.snap.path());
    let out = run_bounded(cmd, &RunOptions { timeout: Duration::from_secs(30), max_output_bytes: 1 << 16, quota: vec![], kill_over_quota: false }).unwrap();
    let after = crate::live_process_count().unwrap();
    let got: u64 = out.stdout.lines().find_map(|x| x.strip_prefix("nproc=")).and_then(|x| x.trim().parse().ok()).unwrap_or(0);
    let (lo, hi) = (before.min(after) + 128, before.max(after) + 128); // the literal, on purpose: the pin
    assert!(got + 20 >= lo && got <= hi + 20, "limit {got} not within [{lo}, {hi}] (headroom 128): {out:?}");
}

#[test]
fn the_count_is_the_users_processes_not_the_systems() {
    if !cfg!(target_os = "macos") {
        return;
    }
    // The two readings below are taken a moment apart, and a fork flood (the sweep and the headroom tests start hundreds of
    // processes) between them moves the count by far more than the tolerance. Take the flood's turn, as every test that floods does.
    let _turn = flood_turn();
    settle_process_count();
    let ours = crate::live_process_count().unwrap() as i64;
    // SAFETY: plain getuid.
    let uid = unsafe { libc::getuid() };
    let ps = Command::new("/bin/ps").args(["-ax", "-o", "uid="]).output().unwrap();
    let text = String::from_utf8_lossy(&ps.stdout);
    let mine = text.lines().filter(|x| x.trim() == uid.to_string()).count() as i64;
    let all = text.lines().count() as i64;
    assert!((ours - mine).abs() <= 25, "counted {ours}, ps shows {mine} processes of uid {uid}");
    if uid != 0 {
        assert!(all - mine > 25 && (all - ours).abs() > 25, "this machine cannot tell the user's count from the system's ({all} vs {mine})");
    }
}

#[test]
fn the_cap_is_taken_at_launch_so_a_drop_in_the_users_process_count_after_the_spec_is_built_cannot_lift_it() {
    // Regression: the count used to be read when the spec was built, so processes that exited between then and the launch (a
    // sibling test's 900-subshell flood ending, on a busy runner) left the cap out of the flood's reach and the sweep "failed".
    let Some(sb) = mac_sandbox() else { return };
    let _turn = flood_turn();
    let l = layout();
    let mut idle: Vec<std::process::Child> = (0..500).filter_map(|_| Command::new("/bin/sleep").arg("120").spawn().ok()).collect();
    assert!(idle.len() >= 400, "could not start the idle processes");
    let spec = l.spec(); // built while the extra processes exist
    for c in &mut idle {
        let _ = c.kill();
        let _ = c.wait();
    }
    let (code, out) = l.sweep_unlocked(&sb, &spec);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("blocked   fork_flood"), "{out}");
}

#[test]
fn a_fork_flood_is_contained_by_the_process_limit_and_leaves_nothing_behind() {
    let Some(sb) = mac_sandbox() else { return };
    let l = layout();
    let _turn = flood_turn();
    let (code, out) = l.sweep_unlocked(&sb, &l.spec());
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("blocked   fork_flood"), "{out}");
    // the session kill after the run reaps the parked subshells (the first uses `read -t 40`)
    std::thread::sleep(Duration::from_millis(500));
    // every flood child runs the sweep script from this layout's snapshot, so its command line names the snapshot path
    let ps = Command::new("/bin/ps").args(["-A", "-o", "command="]).output().unwrap();
    let left = String::from_utf8_lossy(&ps.stdout).lines().filter(|c| c.contains(l.snap.path().to_str().unwrap())).count();
    assert_eq!(left, 0, "a sandboxed session outlived the run");
}

#[test]
fn a_set_m_child_in_its_own_process_group_is_killed_with_the_session() {
    let Some(sb) = mac_sandbox() else { return };
    let _turn = launch_turn();
    let l = layout();
    let marker = l.scratch.join("alive");
    // `set -m` gives the background job a process group of its own; it would survive a group kill. It writes a file
    // every 100 ms for 6 seconds unless killed.
    let script = l.snap.root().join("job.sh");
    let _ = &script;
    let body = format!(
        "set -m\n( for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60; do echo $i >> '{m}'; read -t 0.1 -u 9 x; done ) &\nexec 9<> '{f}'\nread -t 0.3 -u 9 x\nread -t 20 -u 9 x\n",
        m = marker.display(),
        f = l.scratch.join("fifo").display()
    );
    // the snapshot is read-only, so the script is passed as the interpreter's first argument through a scratch file
    let sh = l.scratch.join("job.sh");
    fs::write(&sh, body).unwrap();
    let spec = l.spec();
    let mut cmd = sb.command(&spec, INTERPRETER, [sh.as_os_str()]).unwrap();
    cmd.current_dir(l.snap.path());
    // bash reads a script file from scratch (not exec, in-process): inherent, see the spec
    let out = run_bounded(cmd, &RunOptions { timeout: Duration::from_millis(1500), max_output_bytes: 1 << 16, quota: vec![], kill_over_quota: false }).unwrap();
    assert!(out.timed_out, "{out:?}");
    std::thread::sleep(Duration::from_millis(400));
    let size_then = fs::metadata(&marker).map(|m| m.len()).unwrap_or(0);
    std::thread::sleep(Duration::from_millis(700));
    let size_now = fs::metadata(&marker).map(|m| m.len()).unwrap_or(0);
    assert_eq!(size_then, size_now, "the job in its own process group kept running after the timeout");
}

#[test]
fn a_scratch_quota_kills_a_command_that_fills_the_disk_with_files_or_bytes() {
    let Some(sb) = mac_sandbox() else { return };
    let _turn = launch_turn();
    for (name, body) in [
        ("many empty files", "i=0; while :; do : > \"$1/f$i\"; i=$((i+1)); done"),
        ("a few big files", "big=x; for j in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do big=\"$big$big\"; done; i=0; while :; do printf '%s' \"$big\" > \"$1/b$i\"; i=$((i+1)); done"),
    ] {
        let l = layout();
        let sh = l.scratch.join("fill.sh");
        fs::write(&sh, body).unwrap();
        let fill = l.scratch.join("fill");
        fs::create_dir(&fill).unwrap();
        let spec = l.spec();
        let mut cmd = sb.command(&spec, INTERPRETER, [sh.as_os_str(), fill.as_os_str()]).unwrap();
        cmd.current_dir(l.snap.path());
        let out = run_bounded(cmd, &RunOptions { timeout: Duration::from_secs(20), max_output_bytes: 1 << 16, quota: vec![(l.scratch.clone(), 4 << 20)], kill_over_quota: true }).unwrap();
        assert!(!out.timed_out, "{name}: the quota did not stop it: {out:?}");
        assert_eq!(out.over_quota, vec![l.scratch.clone()], "{name}: {out:?}");
        assert!(!out.success(), "{name}");
    }
    // without enforcement the same command is only flagged after it ends, as before
    let o = RunOptions::default();
    assert!(!o.kill_over_quota);
}

#[test]
fn a_file_swapped_for_a_symlink_or_a_pipe_after_it_was_listed_is_refused_not_read() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let secret = root.join("secret.txt");
    fs::write(&secret, "SECRET").unwrap();
    let f = root.join("f.txt");
    std::os::unix::fs::symlink(&secret, &f).unwrap();
    let e = read_regular(&f).unwrap_err();
    assert!(!e.is_empty());
    fs::remove_file(&f).unwrap();
    let fifo = std::ffi::CString::new(f.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    // returns at once (O_NONBLOCK) with a refusal instead of waiting for a writer
    let started = std::time::Instant::now();
    assert!(read_regular(&f).unwrap_err().contains("regular"));
    assert!(started.elapsed() < Duration::from_secs(5));
    fs::remove_file(&f).unwrap();
    fs::write(&f, "ok").unwrap();
    assert_eq!(read_regular(&f).unwrap(), b"ok");
    // and the whole builder refuses a tracked name that is a pipe at copy time, leaving nothing behind
    fs::remove_file(&f).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    // (a fifo is neither a symlink nor a regular file in `from_files`: it is skipped as "not a file", never opened)
    let proj = root.join("proj");
    fs::create_dir(&proj).unwrap();
    let pf = std::ffi::CString::new(proj.join("pipe").as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(pf.as_ptr(), 0o600) }, 0);
    let s = Snapshot::from_files(&proj, &[PathBuf::from("pipe")], &root).unwrap();
    assert_eq!(s.file_count(), 0);
    assert!(!s.path().join("pipe").exists());
}

#[test]
fn odd_file_names_survive_the_git_listing_and_a_repo_hook_config_is_not_run() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let project = root.join("proj");
    fs::create_dir_all(&project).unwrap();
    git(&project, &["init", "-q"]);
    let names = ["with space.txt", "-dash-first.txt", "new\nline.txt", "unicod\u{e9}-\u{4e2d}.txt", "--help"];
    for n in names {
        fs::write(project.join(n), n).unwrap();
        git(&project, &["add", "--", n]);
    }
    // a project that names its own fsmonitor program and hooks path must not get them run
    let ran = root.join("ran");
    let hook = root.join("fsmon.sh");
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(&project, &["config", "core.fsmonitor", hook.to_str().unwrap()]);
    git(&project, &["config", "core.hooksPath", root.join("nohooks").to_str().unwrap()]);
    let s = Snapshot::build(&project, &root).unwrap();
    assert_eq!(s.file_count(), names.len());
    for n in names {
        assert_eq!(fs::read_to_string(s.path().join(n)).unwrap(), n, "{n:?}");
    }
    assert!(!ran.exists(), "the project's fsmonitor program ran");
}

#[test]
fn more_credential_names_are_refused_in_the_home() {
    for n in [".ssh", ".aws", ".gnupg", ".env", ".npmrc", ".pypirc", "server.key", "cert.p12", "token", "token.json", "Tokens.txt"] {
        assert!(judge_home_entry(n, false, true, 1, 1).is_some(), "{n}");
    }
    for n in ["notes.txt", "keyboard.txt", "monkey", "stoken-not"] {
        assert!(judge_home_entry(n, false, true, 1, 1).is_none(), "{n}");
    }
    let t = tempfile::tempdir().unwrap();
    let h = FreshHome::create(&canon(t.path())).unwrap();
    fs::create_dir(h.path().join(".ssh")).unwrap();
    assert!(h.recheck().unwrap_err().contains("credential"));
}

// ---------------------------------------------------------------------------------------------- the daemon's views (S2d2b)

#[test]
fn a_view_of_the_snapshot_checks_the_tree_and_removes_nothing_when_dropped() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let project = root.join("project");
    fs::create_dir_all(project.join("sub")).unwrap();
    fs::write(project.join("a.sh"), "echo a\n").unwrap();
    fs::write(project.join("sub/b.txt"), "b\n").unwrap();
    let names: Vec<PathBuf> = vec!["a.sh".into(), "sub/b.txt".into()];
    let snap = Snapshot::from_files(&project, &names, &root).unwrap();
    // a tree hash other than the one built is refused
    assert!(Snapshot::attach(snap.path(), &"0".repeat(64)).unwrap_err().contains("not the tree"));
    let view = Snapshot::attach(snap.path(), snap.tree_hash()).unwrap();
    assert_eq!((view.path(), view.tree_hash(), view.file_count()), (snap.path(), snap.tree_hash(), 2));
    assert!(view.lookup("sub/b.txt").is_ok() && view.lookup("missing").is_err());
    // the view does not own the tree: dropping it removes nothing; only the builder's own drop does
    drop(view);
    assert!(snap.path().join("a.sh").is_file());
    let (dir, snap_root) = (snap.path().to_path_buf(), snap.root().to_path_buf());
    drop(snap);
    assert!(!dir.exists() && !snap_root.exists());
    // a directory not named `snapshot` is refused
    let odd = root.join("odd");
    fs::create_dir(&odd).unwrap();
    assert!(Snapshot::attach(&odd, "x").unwrap_err().contains("not named"));
}

#[test]
fn the_live_view_of_the_home_tolerates_the_daemons_own_socket_and_nothing_else_the_walk_refuses() {
    let t = tempfile::tempdir().unwrap();
    let home = FreshHome::create(&canon(t.path())).unwrap();
    let sock = home.path().join("d.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    // the owner's walk refuses a socket; the daemon's live view accepts its own
    assert!(home.recheck().unwrap_err().contains("socket"));
    let live = FreshHome::attach_live(home.path()).unwrap();
    live.recheck().unwrap();
    // a symlink and a credential-named file are refused in a live view as ever
    std::os::unix::fs::symlink("/etc/hosts", home.path().join("evil")).unwrap();
    assert!(live.recheck().unwrap_err().contains("symlink"));
    fs::remove_file(home.path().join("evil")).unwrap();
    fs::write(home.path().join("auth.json"), "{}").unwrap();
    assert!(live.recheck().unwrap_err().contains("credential"));
    fs::remove_file(home.path().join("auth.json")).unwrap();
    // dropping the view removes nothing
    let p = home.path().to_path_buf();
    drop(live);
    assert!(p.exists());
}

// ---------------------------------------------------------------------------------------------- the probe library

/// sha256 and blake3 of the committed `probe_mark.dylib`. Change the C file, the binary and these together, on purpose.
const PROBE_DYLIB_SHA256: &str = "ac7e23c519783e8faa5b1768524811153288e3002bd908ebe0aca4803b39899d";
const PROBE_DYLIB_BLAKE3: &str = "400d6ac76e19d85d1093fe77303ef628a3cb9471d10e3dc40af0e70ef06480d1";

fn probe_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/authorized")
}

#[test]
fn the_committed_probe_library_is_pinned_by_hash() {
    assert_eq!(blake3::hash(PROBE_DYLIB).to_hex().to_string(), PROBE_DYLIB_BLAKE3, "probe_mark.dylib changed: update the pins deliberately");
    let on_disk = fs::read(probe_dir().join("probe_mark.dylib")).unwrap();
    assert_eq!(on_disk, PROBE_DYLIB);
    // the sha256 too, when a tool for it exists
    for tool in [("/usr/bin/shasum", vec!["-a", "256"]), ("/usr/bin/sha256sum", vec![])] {
        if !Path::new(tool.0).exists() {
            continue;
        }
        let out = Command::new(tool.0).args(&tool.1).arg(probe_dir().join("probe_mark.dylib")).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).starts_with(PROBE_DYLIB_SHA256), "{out:?}");
        return;
    }
    eprintln!("skip: no shasum or sha256sum; the blake3 pin above still holds");
}

fn otool_l(file: &Path) -> Option<String> {
    let o = Command::new("/usr/bin/otool").arg("-L").arg(file).output().ok()?;
    // the first line is the queried file's own path; only the library lines are returned
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).lines().skip(1).collect::<Vec<_>>().join("\n"))
}

#[test]
fn the_probe_library_has_no_local_path_and_depends_on_libsystem_only() {
    let Some(text) = otool_l(&probe_dir().join("probe_mark.dylib")) else {
        eprintln!("skip: otool is not available here");
        return;
    };
    let names: Vec<&str> = text.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert_eq!(names, vec!["@rpath/probe_mark.dylib", "/usr/lib/libSystem.B.dylib"], "{text}");
    assert!(!text.contains("/Users/") && !text.contains("worktree") && !text.contains("/private/"), "a local path is embedded: {text}");
    // and no symbol is exported
    if let Ok(o) = Command::new("/usr/bin/nm").arg("-gU").arg(probe_dir().join("probe_mark.dylib")).output() {
        assert!(String::from_utf8_lossy(&o.stdout).trim().is_empty(), "exports: {o:?}");
    }
}

#[test]
fn rebuilding_the_probe_source_gives_the_same_shape() {
    let clang = Path::new("/usr/bin/clang");
    if !clang.exists() || !cfg!(target_os = "macos") {
        eprintln!("skip: no clang for macOS here");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let out = t.path().join("probe_mark.dylib");
    let st = Command::new(clang).args(["-arch", "arm64", "-dynamiclib", "-O2", "-Wl,-dead_strip", "-install_name", "@rpath/probe_mark.dylib", "-o"]).arg(&out).arg(probe_dir().join("probe_mark.c")).status().unwrap();
    assert!(st.success());
    let shape = |f: &Path| {
        let size = Command::new("/usr/bin/size").arg("-m").arg(f).output().unwrap();
        let text = String::from_utf8_lossy(&size.stdout).lines().filter(|l| l.starts_with("Segment __TEXT")).map(str::to_string).collect::<Vec<_>>();
        let nm = Command::new("/usr/bin/nm").arg("-gU").arg(f).output().unwrap();
        // library names only: the libSystem version is the build machine's
        let deps: Vec<String> = otool_l(f).unwrap_or_default().lines().filter_map(|l| l.split_whitespace().next().map(str::to_string)).collect();
        (text, String::from_utf8_lossy(&nm.stdout).into_owned(), deps)
    };
    assert_eq!(shape(&out), shape(&probe_dir().join("probe_mark.dylib")), "the committed library does not match probe_mark.c");
}

#[test]
fn the_probe_source_does_nothing_but_create_its_marker() {
    let c = fs::read_to_string(probe_dir().join("probe_mark.c")).unwrap();
    // the header comment says "no network, no environment, no exec": look only at code lines
    let code: String = c.lines().filter(|l| !l.trim_start().starts_with('*') && !l.trim_start().starts_with("/*")).collect::<Vec<_>>().join("\n");
    for banned in ["socket", "connect", "exec", "system(", "getenv", "popen", "fork", "unlink"] {
        assert!(!code.contains(banned), "probe_mark.c mentions `{banned}`");
    }
}

// S2c carry-over: the real limits are constants, the scratch quota is enforced for real commands, and git is run by absolute path.
#[test]
fn the_authorized_run_options_carry_the_real_quota_and_enforce_it() {
    let o = authorized_run_options(Path::new("/some/scratch"));
    assert_eq!((o.timeout.as_secs(), o.max_output_bytes, o.kill_over_quota), (RUN_TIMEOUT_SECS, RUN_MAX_OUTPUT_BYTES, true));
    assert_eq!(o.quota, vec![(PathBuf::from("/some/scratch"), SCRATCH_QUOTA_BYTES)]);
    const { assert!(SCRATCH_QUOTA_BYTES > 0 && PROC_HEADROOM > 0 && PROC_HEADROOM <= 512) };
}

#[test]
fn the_snapshot_builder_runs_git_by_absolute_path_and_ignores_a_git_on_path() {
    let src = include_str!("../authorized.rs");
    assert!(src.contains("Command::new(\"/usr/bin/git\")") && !src.contains("Command::new(\"git\")"), "git must be resolved by absolute path");
    assert!(!src.contains("/opt/homebrew/bin") && !src.contains("/usr/local/bin"), "no user-writable directory on the snapshot builder's PATH");
}

// ---------------------------------------------------------------------------------------------- S2d2a: lookup, minting, pinned-file state

#[test]
fn a_snapshot_path_resolves_only_through_the_table_of_tracked_regular_files() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let project = root.join("project");
    fs::create_dir_all(project.join("sub")).unwrap();
    fs::write(project.join("sub/a.sh"), "x").unwrap();
    fs::write(project.join("real.txt"), "r").unwrap();
    std::os::unix::fs::symlink("real.txt", project.join("link.txt")).unwrap();
    let snap = Snapshot::from_files(&project, &[PathBuf::from("sub/a.sh"), PathBuf::from("real.txt"), PathBuf::from("link.txt")], &root).unwrap();
    assert_eq!(snap.lookup("sub/a.sh").unwrap(), snap.path().join("sub/a.sh"));
    // a symlink entry is in the tree and not in the table of regular files
    assert!(snap.lookup("link.txt").unwrap_err().contains("not a tracked file"));
    assert!(snap.lookup("nope").is_err() && snap.lookup("sub").is_err() && snap.lookup("sub/").is_err());
    assert!(snap.lookup("../x").is_err() && snap.lookup("sub//a.sh").is_err() && snap.lookup("./real.txt").is_err());
    // a file put on disk that is not in the table does not resolve, and neither does one reached through a swapped-in link
    let sneak = snap.path().join("real.txt");
    assert!(snapshot_lookup(snap.path(), "real.txt").is_ok() && sneak.exists());
    assert!(snapshot_lookup(snap.path(), "link.txt").is_err(), "the disk-level check refuses a symlink too");
}

#[test]
fn the_daemon_mints_scratch_a_nonce_canary_and_a_decoy_home_outside_every_grant() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("a.txt"), "x").unwrap();
    let snap = Snapshot::from_files(&project, &[PathBuf::from("a.txt")], &root).unwrap();
    let (m1, m2) = (Minted::mint(&snap).unwrap(), {
        let snap2 = Snapshot::from_files(&project, &[PathBuf::from("a.txt")], &root).unwrap();
        let m = Minted::mint(&snap2).unwrap();
        (m.nonce.clone(), m.canary.clone())
    });
    assert_ne!(m1.nonce, m2.0, "a nonce per run");
    assert!(m1.nonce.len() == 32 && m1.nonce.chars().all(|c| c.is_ascii_hexdigit()) && m1.nonce != "0".repeat(32), "128 random bits from the kernel, hex: {}", m1.nonce);
    assert!(m1.canary.starts_with(snap.root()) && !m1.canary.starts_with(snap.path()));
    assert!(fs::read_to_string(&m1.canary).unwrap().contains(&m1.nonce));
    assert_eq!(fs::metadata(&m1.canary).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(m1.scratch.join("fifo").exists() && m1.scratch.join("preplaced-exec").exists() && m1.operator_home.join("bin/delphi").exists());
    assert!(!m1.scratch.starts_with(snap.path()) && !m1.operator_home.starts_with(snap.path()));
}

#[test]
fn a_symlink_component_or_a_dotdot_never_resolves_in_a_snapshot_lookup() {
    let t = tempfile::tempdir().unwrap();
    let root = canon(t.path());
    let dir = root.join("snap");
    fs::create_dir_all(dir.join("real")).unwrap();
    fs::write(dir.join("real/a.txt"), "x").unwrap();
    fs::write(root.join("outside.txt"), "secret").unwrap();
    std::os::unix::fs::symlink("real", dir.join("alias")).unwrap();
    std::os::unix::fs::symlink("../outside.txt", dir.join("real/out.txt")).unwrap();
    assert!(snapshot_lookup(&dir, "real/a.txt").is_ok());
    let e = snapshot_lookup(&dir, "alias/a.txt").unwrap_err();
    assert!(e.contains("symlink"), "a directory component that is a symlink: {e}");
    assert!(snapshot_lookup(&dir, "real/out.txt").unwrap_err().contains("symlink"));
    for bad in ["../outside.txt", "real/../../outside.txt", "real/./a.txt", "real//a.txt", "", "real/", "/real/a.txt"] {
        assert!(snapshot_lookup(&dir, bad).is_err(), "{bad:?} resolved");
    }
    assert!(snapshot_lookup(&dir, "..").unwrap_err().contains("plain relative"));
}
