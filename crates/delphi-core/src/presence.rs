//! The presence file (`specs/130` §2): `<home>/run/<h>.json`, written by a daemon once it is ready and removed on a clean shutdown.
//!
//! It is data a reader never trusts: a crash leaves it behind, so a reader confirms the daemon over its socket and compares the
//! instance. It carries no token, key or ticket. A reader never deletes one; the daemon's own restart overwrites it.

use crate::spawn::Layout;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

pub const VERSION: u32 = 1;
/// The largest presence file a reader looks at.
pub const MAX_BYTES: u64 = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    pub version: u32,
    pub instance: String,
    pub pid: u32,
    pub binary_version: String,
    pub workspace: String,
    pub workspace_name: String,
    pub home: String,
    pub started: String,
    pub narrator_socket: String,
    pub app_socket: String,
    /// The newest stable release the daemon found (`1.2.3`), when it found one newer than itself (`specs/120` §13.2 item 12). An
    /// optional field: `version` stays 1, a reader that does not know it ignores it, and a file without it means no release is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_available: Option<String>,
    /// Set after an update was applied: this daemon still runs the old code until it is restarted. Cleared by the restart, which writes a
    /// new file.
    #[serde(default, skip_serializing_if = "is_false")]
    pub restart_pending: bool,
    /// How the daemon was started, as spec 137 §4.2 item 7 writes it. Untrusted display text (`specs/136` §3.1 item 5): read only
    /// through [`started_from_shown`]. An optional field: `version` stays 1, and a file without it is a daemon from before 137.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_from: Option<String>,
    /// The start attempt that started this daemon (`specs/137` §4.2 item 5): public, authorizes nothing. A starter takes a presence
    /// file as ready only when it names the starter's own attempt, so a stale file is never taken as ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Presence {
    /// The record for this process, from what the daemon already knows.
    pub fn new(layout: &Layout, instance: &str, binary_version: &str, workspace: &Path, home: &Path) -> Presence {
        Presence {
            version: VERSION,
            instance: instance.to_string(),
            pid: std::process::id(),
            binary_version: binary_version.to_string(),
            workspace: workspace.to_string_lossy().into_owned(),
            workspace_name: workspace.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            home: home.to_string_lossy().into_owned(),
            started: crate::time::now_rfc3339(),
            narrator_socket: layout.narrator_sock.to_string_lossy().into_owned(),
            app_socket: layout.app_sock.to_string_lossy().into_owned(),
            update_available: None,
            restart_pending: false,
            started_from: None,
            attempt: None,
        }
    }
}

/// Write the file: a new file readable by the operator only, in the run folder, moved into place.
pub fn write(layout: &Layout, p: &Presence) -> std::io::Result<()> {
    let tmp = layout.presence.with_extension("json.tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut text = serde_json::to_string_pretty(p).map_err(std::io::Error::other)?;
    text.push('\n');
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&tmp, &layout.presence)
}

/// Remove the file (a clean shutdown). A missing file is not an error.
pub fn remove(layout: &Layout) {
    let _ = std::fs::remove_file(&layout.presence);
}

/// Read a presence file as data: at most 4 KiB, a regular file (not a symbolic link) owned by this user with no group or other
/// bits, and `version` 1. Anything else is `None`.
pub fn read(path: &Path) -> Option<Presence> {
    let mut f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path).ok()?;
    let meta = f.metadata().ok()?;
    // SAFETY: geteuid has no preconditions.
    if !meta.file_type().is_file() || meta.len() > MAX_BYTES || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return None;
    }
    let mut text = String::new();
    (&mut f).take(MAX_BYTES + 1).read_to_string(&mut text).ok()?;
    let p: Presence = serde_json::from_str(&text).ok()?;
    (p.version == VERSION).then_some(p)
}

/// The values of `started_from` a reader shows (spec 137 §4.2 item 7); every other value is shown as `unknown`.
pub const STARTED_FROM: [&str; 4] = ["launchd", "systemd", "setsid", "direct-authorized"];

/// `started_from` as every reader shows it (`specs/136` §3.1 item 5, AC-10): one of [`STARTED_FROM`], or `unknown` for a missing
/// value, one outside the list, one longer than 64 characters or one holding a control character. Only ever text.
pub fn started_from_shown(raw: Option<&str>) -> &'static str {
    let Some(v) = raw.filter(|v| v.len() <= 64 && !v.chars().any(char::is_control)) else {
        return "unknown";
    };
    STARTED_FROM.iter().copied().find(|s| *s == v).unwrap_or("unknown")
}

/// One value quoted for a POSIX shell (`specs/136` §3.3 item 4): as it is when it holds only characters no shell treats specially
/// and begins with neither `~` nor `-` (a leading `-` is quoted so a reader sees a value, not an option), otherwise in single
/// quotes, each `'` inside written as `'\''`.
pub fn shell_quote(v: &str) -> String {
    let plain = !v.is_empty() && !v.starts_with(['~', '-']) && v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b'@' | b'%' | b'+' | b'=' | b':' | b','));
    if plain {
        v.to_string()
    } else {
        format!("'{}'", v.replace('\'', r"'\''"))
    }
}

/// The selector every printed or copied command names a workspace with (`specs/136` §3.3 item 4): `--workspace <name>`, plus
/// `--home <home>` when `home` is not `default_home` (`~/.delphi`), each value quoted for a POSIX shell. `None` for a workspace
/// that is not `<home>/workspaces/<name>` (`in_home` false), because no `--workspace` value reaches it: it is shown by its path
/// only. The app holds its own copy (`app/src-tauri/src/locate.rs`), kept equal by `workspaces.fixture.json`.
pub fn selector(name: &str, in_home: bool, home: &Path, default_home: Option<&Path>) -> Option<String> {
    if !in_home || name.is_empty() {
        return None;
    }
    let mut s = format!("--workspace {}", shell_quote(name));
    if default_home != Some(home) {
        s.push_str(&format!(" --home {}", shell_quote(&home.to_string_lossy())));
    }
    Some(s)
}

/// The default home every printed command leaves out (`~/.delphi`); a command for any other home names it with `--home`.
pub fn default_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from).filter(|h| h.is_absolute()).map(|h| h.join(".delphi"))
}

/// What the "already running" paragraph says about the daemon, from a presence file that names a live process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningFacts {
    pub pid: u32,
    /// The local clock time it started (`09:14`), with the date in front when that is not today.
    pub since: String,
    /// Through [`started_from_shown`].
    pub started_from: &'static str,
}

/// The one paragraph a launcher that cannot attach, a grant run and the daemon that loses the workspace lock all print
/// (`specs/136` §3.1 item 4). `facts` is `None` when the presence file is missing or stale: then the pid, the time and how it was
/// started are left out ("no details yet"), never shown from a stale file. `selector` is [`selector`]'s; a workspace outside
/// `<home>/workspaces/` has none and is named by its path, with no command.
pub fn already_running_text(name: &str, facts: Option<&RunningFacts>, selector: Option<&str>, path: &Path) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let details = match facts {
        Some(f) => format!("pid {}, since {}, started by {}", f.pid, f.since, f.started_from),
        None => "no details yet".to_string(),
    };
    match selector {
        Some(s) => format!("Delphi is already running for workspace \"{name}\" ({details}). Open it with: delphi {s}. Stop it with: delphi daemon stop {s}."),
        None => format!("Delphi is already running for workspace \"{name}\" ({details}), at {}.", path.display().to_string().chars().filter(|c| !c.is_control()).collect::<String>()),
    }
}

/// `true` when `pid` names a process that exists (a process of another user counts).
fn alive(pid: u32) -> bool {
    let Ok(p) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 checks for the process and sends nothing.
    p > 0 && (unsafe { libc::kill(p, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

/// `started` (RFC 3339) as a local clock time, with the date when it is not the day of `now` (Unix seconds).
pub(crate) fn local_since(started: &str, now: i64) -> Option<String> {
    let at = crate::time::parse_rfc3339(started)?;
    let local = |t: i64| crate::time::format_unix_millis(t + crate::time::local_offset_secs(t), 0);
    let (s, today) = (local(at), local(now));
    Some(if s.get(..10) == today.get(..10) { s.get(11..16)?.to_string() } else { format!("{} {}", s.get(..10)?, s.get(11..16)?) })
}

/// The facts of a presence file, or `None` when it is unreadable, names another workspace or names a process that is gone.
pub fn running_facts(p: Option<&Presence>, workspace: &Path, now: i64) -> Option<RunningFacts> {
    let p = p?;
    let same = std::fs::canonicalize(workspace).is_ok_and(|w| Path::new(&p.workspace) == w);
    if !same || !alive(p.pid) {
        return None;
    }
    Some(RunningFacts { pid: p.pid, since: local_since(&p.started, now)?, started_from: started_from_shown(p.started_from.as_deref()) })
}

/// [`already_running_text`] for `workspace` in `home`, read from its presence file now.
pub fn already_running(home: &Path, workspace: &Path, default_home: Option<&Path>) -> String {
    let p = crate::spawn::layout(home, workspace).ok().and_then(|l| read(&l.presence));
    let now = crate::time::parse_rfc3339(&crate::time::now_rfc3339()).unwrap_or(0);
    let name = workspace.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let in_home = std::fs::canonicalize(home.join("workspaces").join(&name)).ok().zip(std::fs::canonicalize(workspace).ok()).is_some_and(|(a, b)| a == b);
    let sel = selector(&name, in_home, home, default_home);
    already_running_text(&name, running_facts(p.as_ref(), workspace, now).as_ref(), sel.as_deref(), workspace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Layout) {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("work");
        std::fs::create_dir_all(&ws).unwrap();
        let home = dir.path().join("home");
        let l = crate::spawn::layout(&home, &ws).unwrap();
        crate::spawn::ensure_run_dir(&l.run_dir).unwrap();
        (dir, l)
    }

    fn sample(l: &Layout) -> Presence {
        Presence::new(l, "0123456789abcdef0123456789abcdef", "0.6.5", Path::new("/w/default"), Path::new("/h"))
    }

    #[test]
    fn written_private_with_the_spec_fields_and_removed() {
        let (_d, l) = fixture();
        let p = sample(&l);
        write(&l, &p).unwrap();
        assert!(l.presence.to_string_lossy().ends_with(".json"));
        assert_eq!(std::fs::metadata(&l.presence).unwrap().permissions().mode() & 0o777, 0o600);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&l.presence).unwrap()).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["app_socket", "binary_version", "home", "instance", "narrator_socket", "pid", "started", "version", "workspace", "workspace_name"]);
        assert_eq!((v["version"].as_u64(), v["workspace_name"].as_str(), v["pid"].as_u64()), (Some(1), Some("default"), Some(std::process::id() as u64)));
        assert!(crate::time::parse_rfc3339(v["started"].as_str().unwrap()).is_some());
        assert!(v["narrator_socket"].as_str().unwrap().ends_with(".narrator.sock") && v["app_socket"].as_str().unwrap().ends_with(".app.sock"));
        assert!(!l.presence.with_extension("json.tmp").exists(), "no temporary file is left");
        assert_eq!(read(&l.presence), Some(p));
        remove(&l);
        assert!(!l.presence.exists());
        remove(&l);
    }

    /// `specs/120` §13.2 item 12: the two update fields are optional. Absent they are not written (the file is what it was), present they
    /// are read back, a reader of the older shape ignores them, and the file is still `version` 1.
    #[test]
    fn the_update_fields_are_optional_and_ignored_by_a_reader_that_does_not_know_them() {
        let (_d, l) = fixture();
        let mut p = sample(&l);
        write(&l, &p).unwrap();
        let text = std::fs::read_to_string(&l.presence).unwrap();
        assert!(!text.contains("update_available") && !text.contains("restart_pending"), "nothing known, nothing written");
        p.update_available = Some("0.6.6".into());
        p.restart_pending = true;
        write(&l, &p).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&l.presence).unwrap()).unwrap();
        assert_eq!((v["version"].as_u64(), v["update_available"].as_str(), v["restart_pending"].as_bool()), (Some(1), Some("0.6.6"), Some(true)));
        assert_eq!(read(&l.presence), Some(p.clone()));
        // A reader of the file as it was before: it names only the fields it knew, and the extra keys do not stop it.
        #[derive(serde::Deserialize)]
        struct Older {
            version: u32,
            instance: String,
        }
        let older: Older = serde_json::from_str(&std::fs::read_to_string(&l.presence).unwrap()).unwrap();
        assert_eq!((older.version, older.instance.len()), (1, 32));
        // A file written without the fields reads as none known.
        let mut stripped = v.clone();
        stripped.as_object_mut().unwrap().remove("update_available");
        stripped.as_object_mut().unwrap().remove("restart_pending");
        let back: Presence = serde_json::from_value(stripped).unwrap();
        assert_eq!((back.update_available, back.restart_pending), (None, false));
        for k in v.as_object().unwrap().keys() {
            for bad in ["token", "secret", "ticket", "key"] {
                assert!(!k.to_lowercase().contains(bad), "{k} looks like a secret");
            }
        }
    }

    #[test]
    fn no_key_names_a_token_a_secret_a_ticket_or_a_key() {
        let (_d, l) = fixture();
        write(&l, &sample(&l)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&l.presence).unwrap()).unwrap();
        for k in v.as_object().unwrap().keys() {
            for bad in ["token", "secret", "ticket", "key"] {
                assert!(!k.to_lowercase().contains(bad), "{k} looks like a secret");
            }
        }
    }

    #[test]
    fn a_restart_overwrites_a_stale_file() {
        let (_d, l) = fixture();
        let mut old = sample(&l);
        old.pid = 1;
        write(&l, &old).unwrap();
        let new = Presence { instance: "f".repeat(32), ..sample(&l) };
        write(&l, &new).unwrap();
        assert_eq!(read(&l.presence).unwrap().instance, "f".repeat(32));
    }

    #[test]
    fn the_reader_refuses_what_it_should_not_trust() {
        let (d, l) = fixture();
        let good = sample(&l);
        write(&l, &good).unwrap();
        let text = std::fs::read_to_string(&l.presence).unwrap();
        // a mode with a group or other bit
        std::fs::set_permissions(&l.presence, std::fs::Permissions::from_mode(0o640)).unwrap();
        assert_eq!(read(&l.presence), None);
        std::fs::set_permissions(&l.presence, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(read(&l.presence).is_some());
        // a symbolic link
        let link = d.path().join("link.json");
        std::os::unix::fs::symlink(&l.presence, &link).unwrap();
        assert_eq!(read(&link), None);
        // not JSON, too large, another version, a missing file, a folder
        let other = d.path().join("o.json");
        let put = |s: &str| {
            let _ = std::fs::remove_file(&other);
            std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&other).unwrap().write_all(s.as_bytes()).unwrap();
        };
        put("not json");
        assert_eq!(read(&other), None);
        put(&format!("{}{}", text, " ".repeat(5000)));
        assert_eq!(read(&other), None);
        put(&text.replace("\"version\": 1", "\"version\": 2"));
        assert_eq!(read(&other), None);
        assert_eq!(read(&d.path().join("none.json")), None);
        assert_eq!(read(d.path()), None);
    }

    /// A home with `workspaces/research`, and the presence file a live daemon of it would write (this process stands in for it).
    fn running_home(started_from: Option<&str>) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf, Layout) {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let ws = home.join("workspaces/research");
        std::fs::create_dir_all(&ws).unwrap();
        let ws = std::fs::canonicalize(&ws).unwrap();
        let l = crate::spawn::layout(&home, &ws).unwrap();
        crate::spawn::ensure_run_dir(&l.run_dir).unwrap();
        let mut p = Presence::new(&l, &"a".repeat(32), "0.6.8", &ws, &home);
        p.started_from = started_from.map(str::to_string);
        write(&l, &p).unwrap();
        (d, home, ws, l)
    }

    fn reaped_pid() -> u32 {
        let mut c = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        let pid = c.id();
        c.wait().unwrap();
        pid
    }

    /// `specs/136` AC-2: the paragraph carries the pid, the start time and `started_from` from a live presence file, and the commands
    /// use the selector (`--home` for a home that is not the default).
    #[test]
    fn specs_136_ac_2_the_paragraph_carries_the_facts_of_a_live_presence_file() {
        let (_d, home, ws, l) = running_home(Some("launchd"));
        let p = read(&l.presence).unwrap();
        let since = local_since(&p.started, crate::time::parse_rfc3339(&p.started).unwrap()).unwrap();
        assert_eq!(since.len(), 5, "today's start is a clock time: {since}");
        let h = home.display();
        assert_eq!(
            already_running(&home, &ws, None),
            format!(
                "Delphi is already running for workspace \"research\" (pid {}, since {since}, started by launchd). Open it with: delphi --workspace research --home {h}. Stop it with: delphi daemon stop --workspace research --home {h}.",
                std::process::id()
            )
        );
        // the default home is left out of the commands
        let text = already_running(&home, &ws, Some(&home));
        assert!(text.ends_with("Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research."), "{text}");
        // a start on another day shows its date
        let day = 86_400 * 3;
        let older = local_since("2026-12-01T09:14:00Z", crate::time::parse_rfc3339("2026-12-01T09:14:00Z").unwrap() + day).unwrap();
        assert!(older.len() == 16 && older.starts_with("2026-1") && older.as_bytes()[10] == b' ', "{older}");
    }

    /// `specs/136` AC-2: a missing or stale presence file gives the "no details yet" form and no stale fact.
    #[test]
    fn specs_136_ac_2_a_missing_or_stale_presence_file_gives_no_details() {
        let (_d, home, ws, l) = running_home(Some("launchd"));
        let no_details = "Delphi is already running for workspace \"research\" (no details yet). Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research.";
        // stale: the file names a process that is gone
        let mut p = read(&l.presence).unwrap();
        p.pid = reaped_pid();
        write(&l, &p).unwrap();
        let text = already_running(&home, &ws, Some(&home));
        assert_eq!(text, no_details);
        assert!(!text.contains(&p.pid.to_string()) && !text.contains("launchd"));
        // stale: the file names another workspace
        let mut p = read(&l.presence).unwrap();
        p.pid = std::process::id();
        p.workspace = "/elsewhere/research".into();
        write(&l, &p).unwrap();
        assert_eq!(already_running(&home, &ws, Some(&home)), no_details);
        // missing (the winner has not written it yet)
        remove(&l);
        assert_eq!(already_running(&home, &ws, Some(&home)), no_details);
    }

    /// `specs/136` AC-10 (a): the message shows `started_from` only from the closed list; anything else is `unknown`.
    #[test]
    fn specs_136_ac_10a_the_message_shows_started_from_from_the_closed_list_only() {
        let long = "launchd".repeat(10);
        for (raw, shown) in [
            (Some("launchd"), "launchd"),
            (Some("systemd"), "systemd"),
            (Some("setsid"), "setsid"),
            (Some("direct-authorized"), "direct-authorized"),
            (None, "unknown"),
            (Some("cron"), "unknown"),
            (Some("launchd\u{1b}[2J"), "unknown"),
            (Some("launchd\n"), "unknown"),
            (Some(long.as_str()), "unknown"),
            (Some(""), "unknown"),
        ] {
            let (_d, home, ws, _l) = running_home(raw);
            let text = already_running(&home, &ws, Some(&home));
            assert!(text.contains(&format!(", started by {shown})")), "{raw:?}: {text}");
            assert!(!text.chars().any(char::is_control), "{raw:?}: {text}");
        }
    }

    /// `specs/136` §3.3 item 4: a workspace outside `<home>/workspaces/` gets no command, only its path; a shell-hostile name is quoted.
    #[test]
    fn specs_136_s1_a_workspace_outside_the_home_gets_its_path_and_a_hostile_name_is_quoted() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let ws = d.path().join("elsewhere/notes");
        std::fs::create_dir_all(&ws).unwrap();
        let text = already_running(&home, &ws, None);
        assert_eq!(text, format!("Delphi is already running for workspace \"notes\" (no details yet), at {}.", ws.display()));
        let hostile = home.join("workspaces/it's $x");
        std::fs::create_dir_all(&hostile).unwrap();
        let text = already_running(&home, &hostile, Some(&home));
        assert!(text.contains(r"Open it with: delphi --workspace 'it'\''s $x'. Stop it with: delphi daemon stop --workspace 'it'\''s $x'."), "{text}");
    }
}
