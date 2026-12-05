//! The service-manager backends of the one starter (`specs/137` §4.2, slice S2b).
//!
//! | Platform | Backend |
//! | :-- | :-- |
//! | macOS | `launchctl bootstrap gui/<uid> <home>/run/<h>.plist` (0600, `RunAtLoad`, no `KeepAlive`); stopped with `launchctl bootout` |
//! | Linux with a user systemd | `systemd-run --user --unit=delphi-<h>-<attempt> --collect` |
//! | otherwise | `setsid` ([`crate::spawn`]) |
//!
//! A job file or unit carries the program and its arguments only: the daemon's environment and the attempt secret travel in the
//! attempt's handoff file ([`crate::handoff`]). The helper programs run with a cleared environment. A home under the system's
//! temporary folders (a scratch run, every test) starts with `setsid`, so no service job outlives the folder it names.

use crate::spawn::Layout;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// How a daemon is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Launchd,
    Systemd,
    Setsid,
}

impl Backend {
    /// The name the presence file's `started_from` gives it.
    pub fn name(self) -> &'static str {
        match self {
            Backend::Launchd => "launchd",
            Backend::Systemd => "systemd",
            Backend::Setsid => "setsid",
        }
    }
}

/// The variable that picks a backend by name (`launchd`, `systemd`, `setsid`), read from the launcher's environment; for checks
/// and for an operator who needs the fallback. A name this platform does not have is ignored.
pub const BACKEND_VAR: &str = "DELPHI_DAEMON_BACKEND";

/// Whether `home` lies in the system's temporary folders: a scratch run, whose daemon a service manager must not remember.
pub fn scratch(home: &Path) -> bool {
    let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    [tmp.as_path(), Path::new("/tmp"), Path::new("/private/tmp"), Path::new("/var/tmp"), Path::new("/private/var/tmp"), Path::new("/private/var/folders")].iter().any(|t| home.starts_with(t))
}

fn get<'a>(launcher: &'a [(String, String)], name: &str) -> Option<&'a str> {
    launcher.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Whether the launcher has a user systemd it can reach (`$XDG_RUNTIME_DIR/systemd/private`).
fn user_systemd(launcher: &[(String, String)]) -> bool {
    get(launcher, "XDG_RUNTIME_DIR").is_some_and(|d| Path::new(d).join("systemd/private").exists())
}

/// The backend for a start of a daemon of `home` from `launcher`.
pub fn choose(home: &Path, launcher: &[(String, String)]) -> Backend {
    let mac = cfg!(target_os = "macos");
    match get(launcher, BACKEND_VAR) {
        Some("setsid") => return Backend::Setsid,
        Some("launchd") if mac => return Backend::Launchd,
        Some("systemd") if !mac => return Backend::Systemd,
        _ => {}
    }
    if scratch(home) {
        Backend::Setsid
    } else if mac {
        Backend::Launchd
    } else if user_systemd(launcher) {
        Backend::Systemd
    } else {
        Backend::Setsid
    }
}

/// The launchd label of a workspace's daemon.
pub fn label(l: &Layout) -> String {
    format!("delphi.{}", crate::handoff::stem(l))
}

/// The job file of a workspace's daemon: in `<home>/run/`, never in `~/Library/LaunchAgents`.
pub fn plist_path(l: &Layout) -> PathBuf {
    l.run_dir.join(format!("{}.plist", crate::handoff::stem(l)))
}

/// The systemd unit of one attempt.
pub fn unit(l: &Layout, attempt: &str) -> String {
    format!("delphi-{}-{}", crate::handoff::stem(l), attempt)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The launchd job: the label, the program and its arguments, the log, `RunAtLoad` and no `KeepAlive`. No environment.
pub fn plist(label: &str, argv: &[OsString], log: &Path) -> String {
    let args: String = argv.iter().map(|a| format!("    <string>{}</string>\n", xml(&a.to_string_lossy()))).collect();
    let log = xml(&log.to_string_lossy());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>{}</string>\n  <key>ProgramArguments</key>\n  <array>\n{}  </array>\n  <key>RunAtLoad</key>\n  <true/>\n  <key>KeepAlive</key>\n  <false/>\n  <key>StandardInPath</key>\n  <string>/dev/null</string>\n  <key>StandardOutPath</key>\n  <string>/dev/null</string>\n  <key>StandardErrorPath</key>\n  <string>{}</string>\n</dict>\n</plist>\n",
        xml(label),
        args,
        log
    )
}

/// The `systemd-run` arguments for one attempt: its own unit, collected when it ends, standard error appended to the log.
pub fn systemd_args(unit: &str, argv: &[OsString], log: &Path) -> Vec<OsString> {
    let mut out: Vec<OsString> = ["--user", "--collect", "--quiet"].iter().map(OsString::from).collect();
    out.push(format!("--unit={unit}").into());
    out.push("--property=StandardOutput=null".into());
    let mut err = OsString::from("--property=StandardError=append:");
    err.push(log);
    out.push(err);
    out.push("--".into());
    out.extend(argv.iter().cloned());
    out
}

/// Where the service managers' own programs are. [`Tools::system`] in every start; a test gives stand-ins.
#[derive(Clone, Debug)]
pub struct Tools {
    pub launchctl: PathBuf,
    pub systemd_run: PathBuf,
    pub systemctl: PathBuf,
}

impl Tools {
    pub fn system() -> Tools {
        Tools { launchctl: "/bin/launchctl".into(), systemd_run: "/usr/bin/systemd-run".into(), systemctl: "/usr/bin/systemctl".into() }
    }
}

/// Run a service manager's own program with a cleared environment (the names a user manager needs to be reached, nothing else).
fn helper(prog: &Path, args: &[&OsStr], launcher: &[(String, String)]) -> io::Result<Output> {
    let mut cmd = Command::new(prog);
    cmd.env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    for name in ["HOME", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
        if let Some(v) = get(launcher, name) {
            cmd.env(name, v);
        }
    }
    cmd.args(args).stdin(Stdio::null()).output()
}

fn uid() -> u32 {
    // SAFETY: getuid has no preconditions.
    unsafe { libc::getuid() }
}

fn failed(what: &str, out: &Output) -> io::Error {
    io::Error::other(format!("{what} failed ({}): {}", out.status, String::from_utf8_lossy(&out.stderr).trim()))
}

/// One attempt's service job: what a failed attempt removes, and only that.
pub struct Job {
    backend: Backend,
    /// The launchd label or the systemd unit.
    name: String,
    /// The launchd job file.
    file: Option<PathBuf>,
    launcher: Vec<(String, String)>,
    tools: Tools,
}

impl Job {
    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// Stop and remove this attempt's job (`specs/137` §4.2 item 6). Called under the start lock, so no later attempt exists; the
    /// systemd unit is named for this attempt alone.
    pub fn roll_back(self) {
        let _ = match self.backend {
            Backend::Launchd => helper(&self.tools.launchctl, &[OsStr::new("bootout"), OsStr::new(&format!("gui/{}/{}", uid(), self.name))], &self.launcher),
            _ => helper(&self.tools.systemctl, &[OsStr::new("--user"), OsStr::new("stop"), OsStr::new(&self.name)], &self.launcher),
        };
        if let Some(f) = self.file {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// Start the daemon as a launchd job in the user's GUI domain. A job of an earlier attempt of this workspace is unloaded first: the
/// caller holds the start lock and no daemon answers, so that job's daemon is gone. No GUI domain (a start over SSH): an error,
/// and the caller falls back to `setsid`.
pub fn launch_launchd(l: &Layout, argv: &[OsString], launcher: &[(String, String)], tools: &Tools) -> io::Result<Job> {
    let label = label(l);
    let domain = format!("gui/{}", uid());
    let _ = helper(&tools.launchctl, &[OsStr::new("bootout"), OsStr::new(&format!("{domain}/{label}"))], launcher);
    let file = plist_path(l);
    let _ = std::fs::remove_file(&file);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&file)?;
    f.write_all(plist(&label, argv, &l.log).as_bytes())?;
    f.sync_all()?;
    drop(f);
    let out = helper(&tools.launchctl, &[OsStr::new("bootstrap"), OsStr::new(&domain), file.as_os_str()], launcher)?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&file);
        return Err(failed("launchctl bootstrap", &out));
    }
    Ok(Job { backend: Backend::Launchd, name: label, file: Some(file), launcher: launcher.to_vec(), tools: tools.clone() })
}

/// Start the daemon as a transient unit of the user's systemd, one unit per attempt.
pub fn launch_systemd(l: &Layout, attempt: &str, argv: &[OsString], launcher: &[(String, String)], tools: &Tools) -> io::Result<Job> {
    let unit = unit(l, attempt);
    let args = systemd_args(&unit, argv, &l.log);
    let refs: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    let out = helper(&tools.systemd_run, &refs, launcher)?;
    if !out.status.success() {
        return Err(failed("systemd-run", &out));
    }
    Ok(Job { backend: Backend::Systemd, name: unit, file: None, launcher: launcher.to_vec(), tools: tools.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// specs/137 §4.2: launchd on macOS, a user systemd on Linux, `setsid` otherwise; a scratch home always `setsid`; the variable
    /// picks one the platform has.
    #[test]
    fn specs_137_the_backend_follows_the_platform_and_a_scratch_home_uses_setsid() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(scratch(tmp.path()) && scratch(Path::new("/tmp/x")) && !scratch(Path::new("/opt/op-home/.delphi")) && !scratch(Path::new("/srv/op-home/.delphi")));
        assert_eq!(choose(tmp.path(), &[]), Backend::Setsid);
        let home = Path::new("/opt/op-home/.delphi");
        let native = if cfg!(target_os = "macos") { Backend::Launchd } else { Backend::Setsid };
        assert_eq!(choose(home, &[]), native, "no user systemd reachable on Linux: setsid");
        assert_eq!(choose(home, &vars(&[(BACKEND_VAR, "setsid")])), Backend::Setsid);
        let forced = if cfg!(target_os = "macos") { "launchd" } else { "systemd" };
        assert_eq!(choose(tmp.path(), &vars(&[(BACKEND_VAR, forced)])).name(), forced);
        let other = if cfg!(target_os = "macos") { "systemd" } else { "launchd" };
        assert_eq!(choose(tmp.path(), &vars(&[(BACKEND_VAR, other)])), Backend::Setsid, "a backend the platform lacks is ignored");
        if !cfg!(target_os = "macos") {
            let run = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(run.path().join("systemd/private")).unwrap();
            assert_eq!(choose(home, &vars(&[("XDG_RUNTIME_DIR", run.path().to_str().unwrap())])), Backend::Systemd);
        }
    }

    /// specs/137 AC-8: the job file and the unit's arguments carry the program, its arguments and the log path, and no value: no
    /// environment block, nothing of the handoff.
    #[test]
    fn specs_137_ac8_the_job_file_and_unit_carry_no_value() {
        let argv: Vec<OsString> = ["/opt/delphi", "__core", "--daemon", "--workspace", "/w/a&b", "--attempt", "0123456789abcdef", "--started-from", "launchd"].iter().map(OsString::from).collect();
        let p = plist("delphi.abc", &argv, Path::new("/h/run/abc.log"));
        assert!(p.contains("<string>/w/a&amp;b</string>") && p.contains("<key>RunAtLoad</key>\n  <true/>") && p.contains("<key>KeepAlive</key>\n  <false/>"));
        assert!(!p.contains("EnvironmentVariables") && !p.contains("secret"), "{p}");
        let s = systemd_args("delphi-abc-0123456789abcdef", &argv, Path::new("/h/run/abc.log"));
        let s: Vec<String> = s.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(&s[..7], ["--user", "--collect", "--quiet", "--unit=delphi-abc-0123456789abcdef", "--property=StandardOutput=null", "--property=StandardError=append:/h/run/abc.log", "--"]);
        assert!(!s.iter().any(|a| a.starts_with("--setenv") || a.starts_with("-E") || a.contains("Environment")));
    }
}
