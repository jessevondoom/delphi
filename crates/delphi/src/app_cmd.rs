//! `delphi app` (`specs/120` §2, §5): start the desktop app from a terminal, which is what vouches for it, and list,
//! revoke and grant its keys.
//!
//! * Every form is the operator's, at a terminal: refused inside an agent seat, and refused when the input is not a
//!   terminal (the test the console's attach uses, [`crate::chat::is_tty`]). The daemon holds the same line from its
//!   side: it gives a pairing ticket, revokes and grants only for a console client attached to a terminal.
//! * `delphi app` asks the daemon for a pairing ticket and starts the app's executable directly, with the ticket on the
//!   app's standard input, a pipe only the two of them hold. The ticket is never in an argument, an environment variable or
//!   a file. Nothing is asked of the operator.
//! * `grant` takes only a grant the code's table defines ([`delphi_core::app_keys::GRANTS`]).
//! * `delphi app approve` (`specs/120` §13.1): an app with no key shows a code in its window; the operator types that code
//!   here. Enter alone approves nothing, and nothing a process does for itself can type it. A key approved this way holds
//!   `read`; `--grant request` adds `request`.
//! * The same command approves a pending update (§13.2 item 5): the daemon names the key and the release it found, and the
//!   operator types the code the app's window shows for it. Enter alone, or any other string, approves nothing. `grant <name> update --auto` records a standing
//!   authorization, which skips that approval for this key's `app.update_apply` and for nothing else.

use delphi_core::app_keys;
use delphi_core::client::{Client, ClientError};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Pair and start the app.
    Start,
    List,
    Log,
    /// `log --stats [--days N]` (`specs/138a` §2.7): the friction counts, per day, from the event log only.
    Stats { days: u32 },
    Revoke(String),
    Grant { name: String, grant: String, remove: bool, auto: bool },
    /// Keep `delphi update` and `install.sh` from installing the desktop app, for good (spec 122 §10.3). Needs no terminal.
    OptOut,
    /// Undo [`Action::OptOut`].
    OptIn,
    /// Approve a pairing request by the code typed at a prompt (§13.1); `request` adds that grant to the new key.
    Approve { request: bool },
}

/// The refusal every form of the command shares, before a workspace is looked up or a daemon is spoken to: an agent seat (whatever
/// its terminal), then input that is not a terminal. A form that pairs or gives authority (`widens`: starting and pairing the app,
/// `approve`, `grant`) also needs its output to be a terminal (`specs/138b` OD-4, red-team read of #1049).
pub(crate) fn gate(agent_seat: bool, input_is_terminal: bool, output_is_terminal: bool, widens: bool) -> Result<(), &'static str> {
    if agent_seat {
        return Err("refused; the desktop app is paired, granted and revoked by the operator, and this process was started by an agent seat");
    }
    if !input_is_terminal {
        return Err("refused; run it in a terminal (its input is not one). Starting the app from a terminal is what vouches for it");
    }
    if widens && !output_is_terminal {
        return Err("refused; run it in a terminal (its output is not one). Pairing and granting are shown to the operator as they happen");
    }
    Ok(())
}

/// Whether a form pairs a key or gives it authority: [`gate`] then needs a terminal on output too.
pub(crate) fn widens(action: &Result<Action, String>) -> bool {
    matches!(action, Ok(Action::Start | Action::Approve { .. } | Action::Grant { .. }))
}

/// What was asked, from the arguments after `app`. `--workspace` and `--home` (with their values) are the caller's.
pub(crate) fn parse(args: &[String]) -> Result<Action, String> {
    let mut words: Vec<&str> = Vec::new();
    let mut remove = false;
    let mut auto = false;
    let mut grant_flag: Option<String> = None;
    let (mut stats, mut days): (bool, Option<u32>) = (false, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--workspace" | "--home" => {
                it.next();
            }
            "--remove" => remove = true,
            "--auto" => auto = true,
            "--grant" => grant_flag = Some(it.next().ok_or("`--grant` takes a grant: request")?.clone()),
            "--stats" => stats = true,
            "--days" => days = Some(it.next().and_then(|d| d.parse().ok()).filter(|d| (1..=366).contains(d)).ok_or("`--days` takes a number of days, 1 to 366")?),
            other if other.starts_with("--") => return Err(format!("unknown option `{}`", other)),
            other => words.push(other),
        }
    }
    let key = |name: &str| -> Result<String, String> {
        if app_keys::is_name(name) {
            Ok(name.to_string())
        } else {
            Err("that is not a key's name (one looks like app-1a2b3c; `delphi app list` shows them)".to_string())
        }
    };
    let action = match words[..] {
        [] => Action::Start,
        ["list"] => Action::List,
        ["log"] if stats => Action::Stats { days: days.unwrap_or(STATS_DAYS) },
        ["log"] => Action::Log,
        ["opt-out"] => Action::OptOut,
        ["opt-in"] => Action::OptIn,
        ["revoke", name] => Action::Revoke(key(name)?),
        ["approve"] => Action::Approve { request: false },
        ["grant", name, grant] => {
            // Only a grant the table defines (§5 item 1); the daemon holds the same line.
            if !app_keys::is_grant(grant) {
                return Err(format!("no such grant; the grants are: {}", app_keys::GRANTS.iter().map(|g| g.name).collect::<Vec<_>>().join(", ")));
            }
            Action::Grant { name: key(name)?, grant: grant.to_string(), remove, auto }
        }
        _ => return Err("usage: delphi app | app list | app log [--stats [--days N]] | app approve [--grant request] | app revoke <name> | app grant <name> [--remove] <grant> [--auto] | app opt-out | app opt-in".to_string()),
    };
    let action = match (action, grant_flag.as_deref()) {
        (Action::Approve { .. }, Some("request")) => Action::Approve { request: true },
        (Action::Approve { .. }, Some(_)) => return Err("a key approved by code may be given `request` here and nothing else: `--grant request`".to_string()),
        (_, Some(_)) => return Err("`--grant` goes with `approve`".to_string()),
        (a, None) => a,
    };
    if (stats || days.is_some()) && !matches!(action, Action::Stats { .. }) {
        return Err("`--stats` and `--days` go with `log`, and `--days` with `--stats`".to_string());
    }
    if remove && !matches!(action, Action::Grant { .. }) {
        return Err("`--remove` goes with `grant`".to_string());
    }
    // A standing authorization (§13.2 item 6) is for `update` alone, and `--remove` ends it rather than giving it.
    match &action {
        Action::Grant { grant, remove, auto: true, .. } if grant != "update" || *remove => return Err("`--auto` goes with giving `update`: a standing authorization covers `app.update_apply` and nothing else, and `--remove` ends it".to_string()),
        Action::Grant { .. } => {}
        _ if auto => return Err("`--auto` goes with `grant <name> update`".to_string()),
        _ => {}
    }
    Ok(action)
}

/// The opt-out file (spec 122 §10.3): `<home>/app/opt-out`, empty. `install.sh` looks at the same path.
pub(crate) fn opt_out_path(delphi_home: &Path) -> PathBuf {
    delphi_home.join("app").join("opt-out")
}

/// Is the desktop app opted out of, for the Delphi home `delphi_home`? Anything at the path counts, a link included (dangling
/// or not): it is not followed, and `install.sh` tests the same (`-e` or `-L`).
pub(crate) fn opted_out(delphi_home: &Path) -> bool {
    std::fs::symlink_metadata(opt_out_path(delphi_home)).is_ok()
}

/// `delphi app opt-out` and `opt-in`: write or remove the opt-out file, an empty file of mode 0600. Its folder is made with
/// mode 0700 when it is new; an existing `<home>/app` keeps its own mode. Nothing is started and no daemon is spoken to. A
/// symbolic link at the path is never followed.
pub(crate) fn opt(action: &Action, delphi_home: &Path, out: &mut dyn std::io::Write) -> i32 {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let file = opt_out_path(delphi_home);
    match action {
        Action::OptOut => {
            let made = file.parent().map(|d| std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d)).unwrap_or(Ok(()));
            let made = made.and_then(|()| std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&file).map(|_| ()));
            match made {
                Ok(()) => {
                    let _ = writeln!(out, "opted out: {} exists, so `delphi update` and install.sh leave the desktop app alone. An installed app is not removed. `delphi app opt-in` undoes it.", file.display());
                    0
                }
                Err(e) => {
                    eprintln!("delphi app: could not write {}: {}", file.display(), e);
                    1
                }
            }
        }
        _ => match std::fs::remove_file(&file) {
            Ok(()) => {
                let _ = writeln!(out, "opted in: {} is gone, so `delphi update` and install.sh handle the desktop app again.", file.display());
                0
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = writeln!(out, "already opted in: there is no {}.", file.display());
                0
            }
            Err(e) => {
                eprintln!("delphi app: could not remove {}: {}", file.display(), e);
                1
            }
        },
    }
}

/// Is this a file the operator (or root) alone can change, and can it be run? A ticket is about to be handed to it.
fn runnable(p: &Path) -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let Ok(m) = std::fs::metadata(p) else { return false };
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    m.is_file() && m.permissions().mode() & 0o111 != 0 && m.permissions().mode() & 0o022 == 0 && (m.uid() == me || m.uid() == 0)
}

/// The executable inside a macOS `.app` folder (`Contents/MacOS/delphi-app`, as the app's build makes it), or the file itself.
fn executable_of(p: &Path) -> Option<PathBuf> {
    if p.is_dir() {
        let inner = p.join("Contents/MacOS/delphi-app");
        return runnable(&inner).then_some(inner);
    }
    runnable(p).then(|| p.to_path_buf())
}

/// Where the app's executable is. `DELPHI_APP` when it is set, and then nothing else is tried. Otherwise the build beside this
/// program (a source checkout: `app/dev/build.sh` leaves `target/app/release/bundle/macos/Delphi.app` and
/// `target/app/release/delphi-app`, and this program is `target/<profile>/delphi`), then `/Applications/Delphi.app`, then
/// `~/Applications/Delphi.app`. Never a path under the working directory: a folder the operator happens to stand in does not
/// get to name the program that is handed a ticket.
pub(crate) fn find_app(delphi_app: Option<&str>, this_exe: Option<&Path>, user_home: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = delphi_app.filter(|p| !p.is_empty()) {
        let p = Path::new(p);
        if !p.is_absolute() {
            return Err("DELPHI_APP must be an absolute path".to_string());
        }
        return executable_of(p).ok_or_else(|| format!("DELPHI_APP names {}, which is not an executable only you can change (or a Delphi.app holding one)", p.display()));
    }
    let mut places: Vec<PathBuf> = Vec::new();
    // Only a program that is itself a build in a `target/` folder has a build beside it: an installed `delphi`
    // (`~/.local/bin/delphi`) looks nowhere near itself.
    let profile = this_exe.and_then(|e| e.parent()).filter(|d| d.file_name().is_some_and(|n| n == "debug" || n == "release"));
    if let Some(target) = profile.and_then(|d| d.parent()).filter(|t| t.file_name().is_some_and(|n| n == "target")) {
        places.push(target.join("app/release/bundle/macos/Delphi.app"));
        places.push(target.join("app/release/delphi-app"));
    }
    places.push(PathBuf::from("/Applications/Delphi.app"));
    if let Some(h) = user_home {
        places.push(h.join("Applications/Delphi.app"));
    }
    places.iter().find_map(|p| executable_of(p)).ok_or_else(|| "the desktop app was not found: build it with `app/dev/build.sh` in a source checkout, put Delphi.app in /Applications, or set DELPHI_APP to its executable".to_string())
}

/// Is starting the app switched on in this build? See [`start_with_ticket`].
pub(crate) const START_ENABLED: bool = true;

/// Start the app's executable directly and hand it the ticket on its standard input (§2 item 3). No argument, no environment
/// variable and no file carries the ticket; the pipe is written once and closed. The app runs in a session of its own, so
/// closing the terminal does not close the window, and is told which daemon to pair with by the same three variables the
/// bridge already reads (`DELPHI_EXE`, `DELPHI_HOME`, `DELPHI_WORKSPACE`): paths and a name, nothing secret.
///
/// This is a place where the program starts a process: it is listed, with its class, in
/// `crates/delphi/tests/spawn_sites.toml` (spec 093 K1).
fn start_with_ticket(exe: &Path, ticket: &str, daemon: &[(&str, String)]) -> std::io::Result<u32> {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    for (k, v) in daemon {
        cmd.env(k, v);
    }
    // SAFETY: setsid is async-signal-safe and touches nothing of the parent's.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    let mut pipe = child.stdin.take().ok_or_else(|| std::io::Error::other("no pipe to the app"))?;
    pipe.write_all(ticket.as_bytes())?;
    pipe.write_all(b"\n")?;
    drop(pipe);
    let pid = child.id();
    // The app is its own program from here; do not leave a zombie behind while this one waits for the pairing. An app that exits
    // with a failure before it pairs is noted, so the wait for its pairing ends at once (`specs/146` §2.3 item 4); one that exits
    // cleanly may have handed over to a running copy, and its pairing is watched as usual.
    std::thread::spawn(move || {
        if let Ok(st) = child.wait() {
            if !st.success() {
                FAILED.lock().unwrap_or_else(|e| e.into_inner()).push((pid, st.to_string()));
            }
        }
    });
    Ok(pid)
}

/// Apps this process started that exited with a failure: `(pid, status)`.
static FAILED: std::sync::Mutex<Vec<(u32, String)>> = std::sync::Mutex::new(Vec::new());

/// How the app started as `pid` failed, if it exited with a failure.
fn failed(pid: u32) -> Option<String> {
    FAILED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, _)| *p == pid).map(|(_, s)| s.clone())
}

fn day(ts: &str) -> &str {
    ts.get(..10).unwrap_or(ts)
}

/// `delphi app list`, from the daemon's `app.keys`.
pub(crate) fn render_list(listed: &Value) -> String {
    let keys = listed["keys"].as_array().cloned().unwrap_or_default();
    if keys.is_empty() {
        return "no app is paired. `delphi app`, in a terminal, starts the desktop app and pairs it.\n".to_string();
    }
    let mut out = format!("{:<12}{:<18}{:<12}{:<12}{:<10}{}\n", "NAME", "GRANTS", "PAIRED", "LAST USED", "APP", "OPEN");
    for k in &keys {
        let auto = k["update_auto"] == true;
        let grants = k["grants"].as_array().map(|g| g.iter().filter_map(|x| x.as_str()).map(|x| if x == "update" && auto { "update (auto)" } else { x }).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let grants = if grants.is_empty() { "(none)".to_string() } else { grants };
        out.push_str(&format!("{:<12}{:<18}{:<12}{:<12}{:<10}{}\n", k["name"].as_str().unwrap_or("?"), grants, day(k["paired_at"].as_str().unwrap_or("")), day(k["last_used"].as_str().unwrap_or("")), k["app_version"].as_str().filter(|v| !v.is_empty()).unwrap_or("-"), k["sessions"].as_u64().unwrap_or(0)));
    }
    out.push_str("a key unused for 180 days is removed. `delphi app revoke <name>` removes one now and closes its sessions.\n");
    out
}

/// One line of `delphi app log` for an event of the app socket: when, what, which key, and the fixed words that go with it.
pub(crate) fn render_event(timestamp: &str, kind: &str, p: &Value) -> String {
    let name = p["name"].as_str().unwrap_or("-");
    let list = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let what = match kind {
        "app.paired" => format!("paired with {}", list(&p["grants"])),
        "app.pair_requested" => format!("asked to pair (key {}, app {})", p["fingerprint"].as_str().unwrap_or("?"), p["app_version"].as_str().filter(|v| !v.is_empty()).unwrap_or("-")),
        "app.pair_approved" => format!("approved by code with {}", list(&p["grants"])),
        // A window's count of the refusals past its first twenty (`specs/129` §10.1). `locked_out` is in records written before the
        // lockout was replaced.
        "app.refused" if p["reason"] == "aggregated" => format!("refused {} more time(s) in {} s, not written one by one", p["count"].as_u64().unwrap_or(0), p["window_secs"].as_u64().unwrap_or(60)),
        "app.refused" => format!("refused: {}{}", p["reason"].as_str().unwrap_or("?"), if p["locked_out"] == true { " (the socket was closed to new connections for a minute)" } else { "" }),
        "app.revoked" => format!("revoked; {} session(s) closed{}", p["sessions_closed"].as_u64().unwrap_or(0), cancelled_words(p)),
        "app.granted" => format!("{} {}{}{}", if p["removed"] == true { "lost" } else { "given" }, p["grant"].as_str().unwrap_or("?"), if p["auto"] == true { " (auto: its update requests skip the terminal approval)" } else { "" }, cancelled_words(p)),
        "app.updated" => format!("updated Delphi {} -> {}; restart the daemon when idle", p["from"].as_str().unwrap_or("?"), p["to"].as_str().unwrap_or("?")),
        "app.update_refused" => format!("update refused: {}{}", p["reason"].as_str().unwrap_or("?"), p["why"].as_str().filter(|w| !w.is_empty()).map(|w| format!(" ({})", w.chars().filter(|c| !c.is_control()).take(200).collect::<String>())).unwrap_or_default()),
        "app.expired" => "removed: unused for 180 days".to_string(),
        // `app.request` (§4.2 item 4): the method, the ids it named and where the request stands. Never what was typed: the
        // daemon does not record it. The reason is the daemon's own sentence, cut to one short line when it was written.
        "app.request" => {
            let state = match (p["state"].as_str(), p["why"].as_str()) {
                (Some(s), Some(why)) => format!(": {} ({})", s, why.chars().filter(|c| !c.is_control()).take(200).collect::<String>()),
                // `specs/129` §10.2: a request a revoke cancelled, or one it came too late to stop.
                (Some(s), None) if p["reason"] == "revoked" => format!(": {} (the key was revoked)", s),
                // `specs/138a` AC-15: an `answer` or `control` call the server refused before the engine heard of it.
                (Some(s), None) if p["reason"] == "unpaired" => format!(": {} (the key is no longer paired)", s),
                (Some(s), None) if p["reason"] == "lacks_grant" => format!(": {} (the key does not hold the grant)", s),
                (Some(s), None) if p["revoked"] == "after_last_check" => format!(": {} (the key was revoked after its last check; it ran to its end)", s),
                (Some(s), None) => format!(": {}", s),
                _ => String::new(),
            };
            let ids = if p["ids"].is_null() { String::new() } else { format!(" {}", p["ids"]) };
            format!("asked {}{}{}", p["method"].as_str().unwrap_or("?"), ids, state)
        }
        other => other.to_string(),
    };
    format!("{}  {:<12}{}", timestamp, name, what)
}

/// What a revoke, or a `request` grant taken away, cancelled and left running (`specs/129` §10.2): ids and method names only, and
/// nothing when there was nothing.
fn cancelled_words(p: &Value) -> String {
    let mut out = String::new();
    let n = p["requests_cancelled"]["count"].as_u64().unwrap_or(0);
    if n > 0 {
        let ids: Vec<&str> = p["requests_cancelled"]["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        out.push_str(&format!("; {} running request(s) cancelled ({})", n, ids.join(", ")));
    }
    let left: Vec<String> = p["left_running"].as_array().into_iter().flatten().map(|l| format!("{} {}", l["method"].as_str().unwrap_or("?"), l["request"].as_str().unwrap_or("?"))).collect();
    if !left.is_empty() {
        out.push_str(&format!("; left running to its end: {}", left.join(", ")));
    }
    out.chars().filter(|c| !c.is_control()).collect()
}

/// `delphi app log`: the app socket's events, oldest first, read from the logs of the daemon's own day sessions (where it
/// writes them). At most the newest `max` lines.
pub(crate) fn render_log(ws_dir: &Path, max: usize) -> String {
    let mut dirs: Vec<(String, PathBuf)> = delphi_core::sessions::dirs(ws_dir).into_iter().filter(|(id, _)| id.ends_with("-session")).collect();
    dirs.sort();
    let mut lines: Vec<String> = Vec::new();
    for (_, dir) in dirs {
        for e in delphi_core::log::replay(&dir).unwrap_or_default() {
            if e.kind.starts_with("app.") {
                lines.push(render_event(&e.timestamp, &e.kind, &e.payload));
            }
        }
    }
    if lines.is_empty() {
        return "nothing yet: no app has paired, asked or been refused in this workspace.\n".to_string();
    }
    let from = lines.len().saturating_sub(max);
    let mut out = lines[from..].join("\n");
    out.push('\n');
    out
}

/// How many days `delphi app log --stats` reads back when `--days` is not given.
pub(crate) const STATS_DAYS: u32 = 14;

/// The channel an answer came by, from its `by` (`specs/138a` §2.7 item 1). `None` for a card that ended without an answer
/// (a timeout, a cancelled task, a restart).
fn channel(by: &str) -> Option<&'static str> {
    if by == "console" || by.starts_with("console-") {
        Some("console")
    } else if by.starts_with("app:") {
        Some("app")
    } else if by.starts_with("relay:") {
        Some("relay")
    } else {
        None
    }
}

/// Why an answer was refused, from the daemon's own words on the `app.request` record.
fn refusal(why: &str) -> &'static str {
    if why.contains("already answered by timeout") {
        "expired"
    } else if why.contains("already answered by") {
        "answered elsewhere"
    } else if why.contains("does not match the payload") {
        "changed action"
    } else {
        "other"
    }
}

/// The value at `q` (0 to 1) of sorted seconds, nearest rank.
fn rank(sorted: &[i64], q: f64) -> i64 {
    let i = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[i - 1]
}

/// `delphi app log --stats [--days N]` (`specs/138a` §2.7, AC-14): per day, from the workspace's event logs only, the cards raised by
/// tier, the answers by channel, the cards denied on timeout, the median and 90th-percentile time to answer by channel, and the app's
/// refused answers by reason. Counts and times only: no card text, no file but the event logs, no network. `now` is a Unix time.
pub(crate) fn render_stats(ws_dir: &Path, days: u32, now: i64) -> String {
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Day {
        raised: BTreeMap<String, u32>,
        answered: BTreeMap<&'static str, Vec<i64>>,
        timed_out: u32,
        refused: BTreeMap<&'static str, u32>,
    }
    let since = now - i64::from(days) * 86_400;
    let mut by_day: BTreeMap<String, Day> = BTreeMap::new();
    for (_, dir) in delphi_core::sessions::dirs(ws_dir) {
        let events = delphi_core::log::replay(&dir).unwrap_or_default();
        let mut raised_at: BTreeMap<String, i64> = BTreeMap::new();
        for e in &events {
            let Some(at) = delphi_core::time::parse_rfc3339(&e.timestamp) else { continue };
            let id = e.payload["approval_id"].as_str().unwrap_or("").to_string();
            if e.kind == "approval.requested" {
                raised_at.insert(id.clone(), at);
            }
            if at < since {
                continue;
            }
            let day = by_day.entry(day(&e.timestamp).to_string()).or_default();
            match e.kind.as_str() {
                "approval.requested" => *day.raised.entry(e.payload["tier"].as_str().unwrap_or("?").to_string()).or_default() += 1,
                "approval.resolved" if e.payload["resolution"] == "timed_out" => day.timed_out += 1,
                "approval.resolved" => {
                    if let Some(ch) = channel(e.payload["by"].as_str().unwrap_or("")) {
                        let took = raised_at.get(&id).map_or(0, |r| (at - r).max(0));
                        day.answered.entry(ch).or_default().push(took);
                    }
                }
                "app.request" if e.payload["method"] == "app.approval_resolve" && e.payload["state"] == "refused" => *day.refused.entry(refusal(e.payload["why"].as_str().unwrap_or(""))).or_default() += 1,
                _ => {}
            }
        }
    }
    by_day.retain(|_, d| !d.raised.is_empty() || !d.answered.is_empty() || d.timed_out > 0 || !d.refused.is_empty());
    let mut out = format!("cards and answers per day, the last {} day(s), from this workspace's event log (counts only)\n", days);
    if by_day.is_empty() {
        out.push_str("no card was raised or answered in that time.\n");
        return out;
    }
    let list = |m: Vec<(&str, String)>| m.into_iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(", ");
    for (date, d) in by_day {
        out.push_str(&format!("{}\n", date));
        out.push_str(&format!("  raised: {}\n", list(["amber", "red"].iter().map(|t| (*t, d.raised.get(*t).copied().unwrap_or(0).to_string())).collect())));
        out.push_str(&format!("  answered: {}\n", list(["console", "app", "relay"].iter().map(|c| (*c, d.answered.get(*c).map_or(0, Vec::len).to_string())).collect())));
        out.push_str(&format!("  denied on timeout: {}\n", d.timed_out));
        let times: Vec<String> = ["console", "app", "relay"]
            .iter()
            .filter_map(|c| {
                let mut s = d.answered.get(*c)?.clone();
                s.sort_unstable();
                Some(format!("{} median {} s, p90 {} s", c, rank(&s, 0.5), rank(&s, 0.9)))
            })
            .collect();
        out.push_str(&format!("  time to answer: {}\n", if times.is_empty() { "-".to_string() } else { times.join("; ") }));
        out.push_str(&format!("  refused app answers: {}\n", list(["expired", "answered elsewhere", "changed action", "other"].iter().map(|r| (*r, d.refused.get(*r).copied().unwrap_or(0).to_string())).collect())));
    }
    out
}

fn fail(e: &ClientError) -> i32 {
    eprintln!("delphi app: {}", crate::chat::rpc_error(e));
    1
}

/// Ask for a ticket, start the app with it, and say what became of it. `started` starts the app (a test gives its own).
#[cfg(test)]
pub(crate) fn pair(client: &mut Client, exe: &Path, start: &dyn Fn(&Path, &str) -> std::io::Result<u32>, input: &mut dyn std::io::BufRead, out: &mut dyn std::io::Write) -> i32 {
    let mut asked: Vec<u8> = Vec::new();
    let code = pair_to(client, exe, start, &mut || private_offer(input, &mut asked), out, &mut std::io::stderr());
    let _ = out.write_all(&asked);
    code
}

/// The `private` offer (`specs/138b` OD-4, option B), asked before the ticket where the daemon makes it: where the carrier guards the key
/// (`app.keys`' `offers`). The default is yes: Enter, `y` or `yes` gives it; `n` or `no` declines; anything else asks again, at most
/// three times, and then declines. End of input declines. It is asked only where the daemon offers it ([`pair_to`]); nothing is given
/// elsewhere. It is written to the terminal itself, never to the output bare `delphi` keeps to say why the app did not open.
/// [`private_offer`] only at a terminal: without one (`terminal` false: standard input or output is not a terminal) nothing is read and
/// `private` is not given. Every `delphi app` form already refuses without a terminal ([`gate`]); this holds the line here too.
pub(crate) fn private_answer(terminal: bool, agent_seat: bool, input: &mut dyn std::io::BufRead, out: &mut dyn std::io::Write) -> bool {
    if agent_seat {
        let _ = writeln!(out, "`private` not given: an agent seat started this. `delphi app grant <name> private` gives it later, from your own terminal.");
        return false;
    }
    if !terminal {
        let _ = writeln!(out, "`private` not given: this is not a terminal. `delphi app grant <name> private` gives it later.");
        return false;
    }
    private_offer(input, out)
}

pub(crate) fn private_offer(input: &mut dyn std::io::BufRead, out: &mut dyn std::io::Write) -> bool {
    let _ = writeln!(out, "The app can also read your private records: the project history, the mission notebook, and later the bodies of decisions and handoffs, which can quote what you typed (grant `private`).");
    for _ in 0..3 {
        let _ = write!(out, "Give this key `private`? [Y/n] ");
        let _ = out.flush();
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        match line.trim().to_ascii_lowercase().as_str() {
            "" | "y" | "yes" => return true,
            "n" | "no" => break,
            _ => {}
        }
    }
    let _ = writeln!(out, "not given; `delphi app grant <name> private` gives it later.");
    false
}

/// [`pair`], with what went wrong written to `err` (so bare `delphi` can say it in one line, `specs/146` §2.3 item 4).
fn pair_to(client: &mut Client, exe: &Path, start: &dyn Fn(&Path, &str) -> std::io::Result<u32>, ask_private: &mut dyn FnMut() -> bool, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    fn fail(err: &mut dyn std::io::Write, e: &ClientError) -> i32 {
        let _ = writeln!(err, "delphi app: {}", crate::chat::rpc_error(e));
        1
    }
    // `specs/138b` OD-4: the daemon says what a terminal pairing offers here; an older daemon says nothing, and nothing is asked.
    let offered = client.call("app.keys", json!({})).ok().and_then(|v| v["offers"].as_array().map(|o| o.iter().any(|g| g == app_keys::OFFERED_GRANT))).unwrap_or(false);
    let private = offered && ask_private();
    let t = match client.call("auth.pair_ticket", json!({"private": private})) {
        Ok(t) => t,
        Err(e) => return fail(err, &e),
    };
    let (Some(ticket), Some(name)) = (t["ticket"].as_str(), t["name"].as_str()) else {
        let _ = writeln!(err, "delphi app: the daemon gave no ticket");
        return 1;
    };
    let secs = t["expires_in"].as_u64().unwrap_or(60);
    let pid = match start(exe, ticket) {
        Ok(pid) => pid,
        Err(e) => {
            let _ = writeln!(err, "delphi app: {} could not be started: {}", exe.display(), e);
            return 1;
        }
    };
    let _ = writeln!(out, "started {} with a pairing ticket (good once, for {} seconds)", exe.display(), secs);
    // The app pairs on its own; watch for what became of the ticket. Nothing is asked of the operator (§2 item 6).
    let deadline = Instant::now() + Duration::from_secs(secs + 5);
    loop {
        let listed = match client.call("app.keys", json!({})) {
            Ok(v) => v,
            Err(e) => return fail(err, &e),
        };
        let spent = listed["spent"].as_array().and_then(|s| s.iter().find(|s| s["ticket"] == name).cloned());
        if let Some(s) = spent {
            let key = s["key"].as_str().unwrap_or("");
            let grants = listed["keys"].as_array().and_then(|k| k.iter().find(|k| k["name"] == key)).map(|k| k["grants"].as_array().map(|g| g.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default()).unwrap_or_default();
            return match s["outcome"].as_str() {
                Some("paired") => {
                    let _ = writeln!(out, "paired: {} may {}. `delphi app list` shows it; `delphi app revoke {}` removes it.", key, if grants.is_empty() { "do nothing".to_string() } else { format!("use the grants {}", grants) }, key);
                    0
                }
                Some("already_paired") => {
                    let _ = writeln!(out, "the app already holds a paired key, {} ({}); nothing was changed.", key, if grants.is_empty() { "no grants" } else { &grants });
                    0
                }
                other => {
                    let _ = writeln!(err, "delphi app: the pairing was refused ({}); `delphi app log` shows it", other.unwrap_or("?"));
                    1
                }
            };
        }
        if let Some(st) = failed(pid) {
            let _ = writeln!(err, "delphi app: {} exited at once ({}) without pairing", exe.display(), st);
            return 1;
        }
        let pending = listed["pending"].as_array().is_some_and(|p| p.iter().any(|p| p == name));
        if !pending || Instant::now() >= deadline {
            let _ = writeln!(err, "delphi app: the app did not pair within {} seconds, and the ticket is no longer good. Run `delphi app` again.", secs);
            return 1;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// `delphi app approve` (§13.1 item 3, §13.2 item 5): list what waits (pairing requests and a pending update), ask for what proves the
/// operator is looking, and send it with the request's id. For a pairing request that is the code shown in the app's window; for an
/// update it is the code the app's window shows for it, typed (the list names the key and the release and never the code). A line with
/// nothing in it approves nothing and sends nothing; the daemon holds the code, so a wrong one is refused there and three cancel the request.
pub(crate) fn approve(client: &mut Client, request: bool, input: &mut dyn std::io::BufRead, out: &mut dyn std::io::Write) -> i32 {
    let listed = match client.call("app.pair_pending", json!({})) {
        Ok(v) => v,
        Err(e) => return fail(&e),
    };
    let pending = listed["pending"].as_array().cloned().unwrap_or_default();
    // A daemon from before the `update` grant has no such method: nothing waits there.
    let updates: Vec<Value> = client.call("app.update_pending", json!({})).ok().and_then(|v| v["pending"].as_array().cloned()).unwrap_or_default();
    if pending.is_empty() && updates.is_empty() {
        let _ = writeln!(out, "nothing is waiting to be approved. Start the desktop app; with no key it shows a code and waits. An app that asks to update waits here too.");
        return 1;
    }
    let _ = writeln!(out, "{:<4}{:<10}{:<16}{:<12}ASKED", "NO.", "FOR", "KEY", "APP");
    for (i, p) in pending.iter().enumerate() {
        let _ = writeln!(out, "{:<4}{:<10}{:<16}{:<12}{}s ago (good for {}s more)", i + 1, "pairing", p["fingerprint"].as_str().unwrap_or("?"), p["app_version"].as_str().filter(|v| !v.is_empty()).unwrap_or("-"), p["age_secs"].as_u64().unwrap_or(0), p["expires_in"].as_u64().unwrap_or(0));
    }
    for (i, u) in updates.iter().enumerate() {
        let _ = writeln!(out, "{:<4}{:<10}{:<16}{:<12}{}s ago (good for {}s more): Delphi {} -> {}", pending.len() + i + 1, "update", u["key"].as_str().unwrap_or("?"), "-", u["age_secs"].as_u64().unwrap_or(0), u["expires_in"].as_u64().unwrap_or(0), u["installed"].as_str().unwrap_or("?"), u["version"].as_str().unwrap_or("?"));
    }
    let mut ask = |question: &str, out: &mut dyn std::io::Write| -> Option<String> {
        let _ = write!(out, "{}", question);
        let _ = out.flush();
        let mut line = String::new();
        (input.read_line(&mut line).ok()? > 0).then(|| line.trim().to_string())
    };
    let total = pending.len() + updates.len();
    let chosen = if total == 1 {
        0
    } else {
        match ask("which one? (the number): ", out).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=total).contains(n)) {
            Some(n) => n - 1,
            None => {
                let _ = writeln!(out, "nothing was approved.");
                return 1;
            }
        }
    };
    if chosen >= pending.len() {
        let u = &updates[chosen - pending.len()];
        let version = u["version"].as_str().unwrap_or("");
        let typed = ask(&format!("type the code shown in the app window to install Delphi {version}: "), out).unwrap_or_default();
        if typed.is_empty() {
            let _ = writeln!(out, "nothing was approved: approval is the code typed, not Enter.");
            return 1;
        }
        return match client.call("app.update_approve", json!({"code": typed})) {
            Ok(v) => {
                let _ = writeln!(out, "approved: {} will install Delphi {}; it does not restart the daemon, and the release's changes to the built-in agents and skills wait for /ratify. `delphi app log` shows how it went.", v["name"].as_str().unwrap_or("the app's key"), v["version"].as_str().unwrap_or(version));
                0
            }
            Err(e) => fail(&e),
        };
    }
    let typed = ask("type the code shown in the app window: ", out).unwrap_or_default();
    if typed.is_empty() {
        let _ = writeln!(out, "nothing was approved: approval is the code typed, not Enter.");
        return 1;
    }
    let grants: Vec<&str> = if request { vec!["request"] } else { vec![] };
    match client.call("app.pair_approve", json!({"request_id": pending[chosen]["request_id"], "code": typed, "grants": grants})) {
        Ok(v) => {
            let held = v["grants"].as_array().map(|g| g.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            let name = v["name"].as_str().unwrap_or("?");
            let _ = writeln!(out, "approved: {} may use the grants {}. `delphi app list` shows it; `delphi app grant {} request` gives `request`; `delphi app revoke {}` removes it.", name, held, name, name);
            0
        }
        Err(e) => fail(&e),
    }
}

/// The forms that speak to the daemon over an attached console connection.
pub(crate) fn act(client: &mut Client, action: &Action, out: &mut dyn std::io::Write) -> i32 {
    match action {
        Action::List => match client.call("app.keys", json!({})) {
            Ok(v) => {
                let _ = write!(out, "{}", render_list(&v));
                0
            }
            Err(e) => fail(&e),
        },
        Action::Revoke(name) => match client.call("app.revoke", json!({"name": name})) {
            Ok(v) => {
                let _ = writeln!(out, "revoked {}; {} open session(s) closed{}", name, v["sessions_closed"].as_u64().unwrap_or(0), cancelled_words(&v));
                0
            }
            Err(e) => fail(&e),
        },
        Action::Grant { name, grant, remove, auto } => match client.call("app.grant", json!({"name": name, "grant": grant, "remove": remove, "auto": auto})) {
            Ok(v) => {
                let held = v["grants"].as_array().map(|g| g.iter().filter_map(|x| x.as_str()).map(|x| if x == "update" && v["update_auto"] == true { "update (auto)" } else { x }).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                let change = match (v["changed"] == true, *remove) {
                    (true, false) if *auto => format!("{} now holds {} with a standing authorization: its update requests skip the terminal approval until `--remove` or `revoke`", name, grant),
                    (true, false) => format!("{} now holds {}", name, grant),
                    (true, true) => format!("{} no longer holds {}; {} open session(s) closed{}", name, grant, v["sessions_closed"].as_u64().unwrap_or(0), cancelled_words(&v)),
                    (false, false) => format!("{} already holds {}", name, grant),
                    (false, true) => format!("{} did not hold {}", name, grant),
                };
                let _ = writeln!(out, "{} (grants: {})", change, if held.is_empty() { "none" } else { &held });
                0
            }
            Err(e) => fail(&e),
        },
Action::Start | Action::Log | Action::Stats { .. } | Action::Approve { .. } | Action::OptOut | Action::OptIn => 2,
    }
}

/// `delphi app …`, past the gate, for the workspace `ws_dir` (named `ws_name`) under `home`.
pub(crate) fn run(action: Action, home: &Path, ws_dir: &Path, ws_name: &str) -> i32 {
    let mut out = std::io::stdout();
    if action == Action::Log {
        print!("{}", render_log(ws_dir, 200));
        return 0;
    }
    if let Action::Stats { days } = action {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        print!("{}", render_stats(ws_dir, days, now));
        return 0;
    }
    if action == Action::Start {
        return start_app(home, ws_dir, ws_name, &mut out, &mut std::io::stderr());
    }
    let Some(daemon_exe) = crate::chat::daemon_exe() else {
        eprintln!("delphi app: cannot locate this program to start the daemon");
        return 1;
    };
    let mut attached = match delphi_core::spawn::connect_or_spawn(&spawn_options(home, ws_dir, &daemon_exe)) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    match action {
        Action::Approve { request } => approve(&mut attached.client, request, &mut std::io::stdin().lock(), &mut out),
        _ => act(&mut attached.client, &action, &mut out),
    }
}

fn spawn_options<'a>(home: &'a Path, ws_dir: &'a Path, daemon_exe: &'a Path) -> delphi_core::spawn::SpawnOptions<'a> {
    delphi_core::spawn::SpawnOptions { home, workspace: ws_dir, daemon_exe, extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) }
}

/// The start path (§2): find the app, attach to the daemon (starting it if none runs), ask for a ticket and start the app with it,
/// then wait for it to pair. `delphi app` and bare `delphi` (`specs/146` §2.3 item 3) both come here; it is the one place that
/// starts the app ([`start_with_ticket`]).
fn start_app(home: &Path, ws_dir: &Path, ws_name: &str, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    // An agent seat never starts or pairs the app, whatever its terminal (`gate` refuses it for `delphi app`; bare `delphi` never
    // chooses the app in one, `start::interface`; this holds the line here too).
    if crate::xenia_terminal::inside_an_agent_seat() {
        let _ = writeln!(err, "delphi app: {}", gate(true, true, true, true).unwrap_err());
        return 2;
    }
    // Find the app before a ticket is asked for: a ticket nobody can use is not issued.
    if !START_ENABLED {
        let _ = writeln!(err, "delphi app: starting the app is not switched on in this build. It adds a place where this program starts a process, which must first be listed in crates/delphi/tests/spawn_sites.toml (specs/120, slice K2). `delphi app list`, `log`, `revoke` and `grant` work.");
        return 1;
    }
    let exe = match located() {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(err, "delphi app: {}", e);
            return 1;
        }
    };
    let Some(daemon_exe) = crate::chat::daemon_exe() else {
        let _ = writeln!(err, "delphi app: cannot locate this program to start the daemon");
        return 1;
    };
    // Attach as a terminal client on the console socket (§2 item 2), starting the daemon if none is running.
    let mut attached = match delphi_core::spawn::connect_or_spawn(&spawn_options(home, ws_dir, &daemon_exe)) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(err, "delphi app: {}", crate::chat::rpc_error(&e));
            return 1;
        }
    };
    let daemon = [("DELPHI_EXE", daemon_exe.display().to_string()), ("DELPHI_HOME", home.display().to_string()), ("DELPHI_WORKSPACE", ws_name.to_string())];
    // The `private` question goes to the terminal itself: bare `delphi` keeps `out` to itself (`open`). Asked only when both standard
    // input and output are a terminal; otherwise declined unasked, so piped input (`echo | delphi app`) can never give it.
    // SAFETY: isatty has no preconditions.
    let terminal = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    let seat = crate::xenia_terminal::inside_an_agent_seat();
    let mut ask = || private_answer(terminal, seat, &mut std::io::stdin().lock(), &mut std::io::stdout());
    pair_to(&mut attached.client, &exe, &|exe, ticket| start_with_ticket(exe, ticket, &daemon), &mut ask, out, err)
}

/// [`find_app`] for this process: `DELPHI_APP`, this program's path and the user's home.
pub(crate) fn located() -> Result<PathBuf, String> {
    let this = std::env::current_exe().ok();
    find_app(std::env::var("DELPHI_APP").ok().as_deref(), this.as_deref(), std::env::var_os("HOME").map(PathBuf::from).as_deref())
}

/// Bare `delphi` opening the app (`specs/146` §2.3 items 3 and 4): `delphi app`'s start path, the same ticket and pairing. `Err` is
/// why it did not open, in one line.
pub(crate) fn open(home: &Path, ws_dir: &Path, ws_name: &str) -> Result<(), String> {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    if start_app(home, ws_dir, ws_name, &mut out, &mut err) == 0 {
        return Ok(());
    }
    let why: Vec<String> = String::from_utf8_lossy(&err).lines().map(|l| l.trim_start_matches("delphi app: ").trim().to_string()).filter(|l| !l.is_empty()).collect();
    Err(if why.is_empty() { "the app did not pair".to_string() } else { why.join("; ") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_core::server::{Daemon, DaemonConfig, TtyPolicy};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    /// AC-2: an agent seat is refused, and so is input that is not a terminal, before anything else happens.
    #[test]
    fn every_form_is_refused_inside_an_agent_seat_or_without_a_terminal() {
        assert!(gate(true, true, true, true).unwrap_err().contains("agent seat"));
        assert!(gate(true, false, false, false).unwrap_err().contains("agent seat"));
        assert!(gate(false, false, true, false).unwrap_err().contains("terminal"));
        assert_eq!(gate(false, true, true, true), Ok(()));
    }

    #[test]
    fn the_forms_parse_and_grant_takes_only_a_grant_the_table_defines() {
        assert_eq!(parse(&args("")), Ok(Action::Start));
        assert_eq!(parse(&args("--workspace w --home /h")), Ok(Action::Start));
        assert_eq!(parse(&args("list --home /h")), Ok(Action::List));
        assert_eq!(parse(&args("log")), Ok(Action::Log));
        // `specs/138a` §2.7: the friction counts.
        assert_eq!(parse(&args("log --stats")), Ok(Action::Stats { days: STATS_DAYS }));
        assert_eq!(parse(&args("log --stats --days 30 --home /h")), Ok(Action::Stats { days: 30 }));
        for bad in ["log --days 7", "list --stats", "log --stats --days 0", "log --stats --days x", "log --stats --days", "grant app-0a1b2c request --stats"] {
            assert!(parse(&args(bad)).is_err(), "{bad:?} must not parse");
        }
        assert_eq!(parse(&args("approve")), Ok(Action::Approve { request: false }));
        assert_eq!(parse(&args("approve --grant request --home /h")), Ok(Action::Approve { request: true }));
        for bad in ["approve --grant update", "approve --grant", "approve extra", "list --grant request", "approve --remove"] {
            assert!(parse(&args(bad)).is_err(), "{bad:?} must not parse");
        }
        assert_eq!(parse(&args("revoke app-0a1b2c")), Ok(Action::Revoke("app-0a1b2c".into())));
        assert_eq!(parse(&args("grant app-0a1b2c request")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "request".into(), remove: false, auto: false }));
        assert_eq!(parse(&args("grant app-0a1b2c --remove request")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "request".into(), remove: true, auto: false }));
        // The standing authorization (§13.2 item 6): `--auto` goes with giving `update`, and with nothing else.
        assert_eq!(parse(&args("grant app-0a1b2c update")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "update".into(), remove: false, auto: false }));
        assert_eq!(parse(&args("grant app-0a1b2c update --auto")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "update".into(), remove: false, auto: true }));
        for bad in ["grant app-0a1b2c request --auto", "grant app-0a1b2c --remove update --auto", "list --auto", "approve --auto", "revoke app-0a1b2c --auto"] {
            assert!(parse(&args(bad)).is_err(), "{bad:?} must not parse");
        }
        for g in ["drive", "settings", "curate", "console", "*", "Read", "Review"] {
            assert!(parse(&args(&format!("grant app-0a1b2c {g}"))).unwrap_err().contains("the grants are: read, request, update, jobs, answer, control, private, review"), "{g}");
        }
        assert_eq!(parse(&args("grant app-0a1b2c private")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "private".into(), remove: false, auto: false }));
        // `specs/138b` §3 (P2 adds the name): `review` is given at a terminal by this form.
        assert_eq!(parse(&args("grant app-0a1b2c review")), Ok(Action::Grant { name: "app-0a1b2c".into(), grant: "review".into(), remove: false, auto: false }));
        // Giving it widens: an agent seat, input or output that is not a terminal, each refuses it before anything else.
        let review = parse(&args("grant app-0a1b2c review"));
        assert!(widens(&review));
        assert!(gate(true, true, true, widens(&review)).unwrap_err().contains("agent seat"));
        assert!(gate(false, false, true, widens(&review)).unwrap_err().contains("input is not one"));
        assert!(gate(false, true, false, widens(&review)).unwrap_err().contains("output is not one"));
        assert_eq!(parse(&args("opt-out --home /h")), Ok(Action::OptOut));
        assert_eq!(parse(&args("opt-in")), Ok(Action::OptIn));
        for bad in ["opt-out now", "opt-in --remove", "revoke", "revoke ../x", "revoke app-XYZ", "grant app-0a1b2c", "grant request", "pair", "list extra", "list --remove", "--remove", "revoke app-0a1b2c --yes", "start"] {
            assert!(parse(&args(bad)).is_err(), "{bad:?} must not parse");
        }
    }

    /// Spec 122 §10.3 (AC-9): opt-out writes an empty 0600 file in a 0700 folder, opt-in removes it, neither needs a terminal or a
    /// daemon, and a link at the path is not followed.
    #[test]
    fn opt_out_and_opt_in_write_and_remove_the_file() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("dh");
        let mut out = Vec::new();
        assert!(!opted_out(&home));
        assert_eq!(opt(&Action::OptOut, &home, &mut out), 0);
        assert!(opted_out(&home));
        let (f, d) = (std::fs::metadata(opt_out_path(&home)).unwrap(), std::fs::metadata(home.join("app")).unwrap());
        assert_eq!((f.len(), f.permissions().mode() & 0o777, d.permissions().mode() & 0o777), (0, 0o600, 0o700));
        assert_eq!(opt(&Action::OptOut, &home, &mut out), 0, "twice is fine");
        assert_eq!(opt(&Action::OptIn, &home, &mut out), 0);
        assert!(!opted_out(&home));
        assert_eq!(opt(&Action::OptIn, &home, &mut out), 0, "nothing to remove is not an error");
        assert!(String::from_utf8(out).unwrap().contains("already opted in"));
        // A link at the path is refused, and its target is untouched.
        let target = t.path().join("victim");
        std::fs::write(&target, b"keep").unwrap();
        std::os::unix::fs::symlink(&target, opt_out_path(&home)).unwrap();
        assert_eq!(opt(&Action::OptOut, &home, &mut Vec::new()), 1);
        assert_eq!(std::fs::read(&target).unwrap(), b"keep");
        // V3-7: a link counts as opted out even when it dangles, as `install.sh` reads it.
        std::fs::remove_file(&target).unwrap();
        assert!(opted_out(&home), "a dangling link at the path");
    }

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{}\n", body)).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[test]
    fn the_app_is_the_one_named_else_the_build_beside_this_program_and_never_a_file_others_can_change() {
        let t = tempfile::tempdir().unwrap();
        let d = std::fs::canonicalize(t.path()).unwrap();
        // DELPHI_APP: an executable, or a Delphi.app holding one; when set, nothing else is tried.
        let exe = script(&d, "my-app", "exit 0");
        assert_eq!(find_app(Some(exe.to_str().unwrap()), None, None), Ok(exe.clone()));
        std::fs::create_dir_all(d.join("Delphi.app/Contents/MacOS")).unwrap();
        let inner = script(&d.join("Delphi.app/Contents/MacOS"), "delphi-app", "exit 0");
        assert_eq!(find_app(Some(d.join("Delphi.app").to_str().unwrap()), None, None), Ok(inner));
        assert!(find_app(Some("relative/app"), None, None).unwrap_err().contains("absolute"));
        assert!(find_app(Some(d.join("missing").to_str().unwrap()), Some(&d.join("target/debug/delphi")), Some(&d)).is_err(), "a DELPHI_APP that is wrong is an error, not a reason to look elsewhere");
        // A file that is not executable, or that group or others may write, is not started.
        let plain = d.join("plain");
        std::fs::write(&plain, "x").unwrap();
        assert!(find_app(Some(plain.to_str().unwrap()), None, None).is_err());
        let loose = script(&d, "loose", "exit 0");
        std::fs::set_permissions(&loose, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(find_app(Some(loose.to_str().unwrap()), None, None).is_err());
        // With no DELPHI_APP: the build beside this program (target/<profile>/delphi -> target/app/release/...).
        let this = d.join("target/debug/delphi");
        assert!(find_app(None, Some(&this), Some(&d.join("nobody"))).is_err() || Path::new("/Applications/Delphi.app").exists());
        std::fs::create_dir_all(d.join("target/app/release")).unwrap();
        let built = script(&d.join("target/app/release"), "delphi-app", "exit 0");
        assert_eq!(find_app(None, Some(&this), Some(&d.join("nobody"))), Ok(built));
        std::fs::create_dir_all(d.join("target/app/release/bundle/macos/Delphi.app/Contents/MacOS")).unwrap();
        let bundled = script(&d.join("target/app/release/bundle/macos/Delphi.app/Contents/MacOS"), "delphi-app", "exit 0");
        assert_eq!(find_app(None, Some(&this), None), Ok(bundled), "the app bundle before the bare executable");
        // An installed program is not a build in a `target/` folder, so nothing beside it is looked at.
        std::fs::create_dir_all(d.join("local/app/release")).unwrap();
        script(&d.join("local/app/release"), "delphi-app", "exit 0");
        let found = find_app(None, Some(&d.join("local/bin/delphi")), Some(&d.join("nobody")));
        assert!(found.as_ref().is_ok_and(|p| p.starts_with("/Applications")) || found.is_err(), "{found:?}");
    }

    fn wait_for(p: &Path) -> String {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if let Ok(s) = std::fs::read_to_string(p) {
                if s.ends_with("END\n") {
                    return s;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("{} was not written", p.display());
    }

    /// §2 item 3: the ticket reaches the app on an inherited pipe and nowhere else: not in its arguments, not in its
    /// environment, and in no file this program wrote.
    #[test]
    fn the_ticket_is_handed_over_on_a_pipe_and_is_in_no_argument_or_variable() {
        let t = tempfile::tempdir().unwrap();
        let d = std::fs::canonicalize(t.path()).unwrap();
        let seen = d.join("seen");
        // A stand-in app: writes down its arguments, its environment and what its standard input held.
        let exe = script(&d, "app", &format!("{{ echo \"ARGS:$#:$*\"; env; echo STDIN:; cat; echo END; }} > '{}'", seen.display()));
        let ticket = "7a".repeat(32);
        let pid = start_with_ticket(&exe, &ticket, &[("DELPHI_HOME", "/h".to_string()), ("DELPHI_WORKSPACE", "w".to_string())]).unwrap();
        assert!(pid > 0);
        let got = wait_for(&seen);
        let (before, stdin) = got.split_once("STDIN:\n").unwrap();
        assert_eq!(stdin, format!("{}\nEND\n", ticket), "the pipe holds the ticket, one line, and is then closed");
        assert!(before.starts_with("ARGS:0:\n"), "no arguments: {before}");
        assert!(!before.contains(&ticket), "the ticket is in no environment variable");
        assert!(before.contains("DELPHI_HOME=/h\n") && before.contains("DELPHI_WORKSPACE=w\n"), "the app is told which daemon to pair with");
        // Nothing else in the folder holds it (no file was written with it).
        for e in std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.path() != seen) {
            assert!(!std::fs::read_to_string(e.path()).unwrap_or_default().contains(&ticket), "{}", e.path().display());
        }
    }

    /// An in-process daemon with an app socket, serving on a thread of its own; the test is a blocking console client.
    struct Served {
        _dir: tempfile::TempDir,
        home: PathBuf,
        app_sock: PathBuf,
        daemon: Arc<Daemon>,
        console: Client,
    }

    fn serve() -> Served {
        let dir = tempfile::Builder::new().prefix("dc").tempdir_in("/tmp").unwrap();
        let home = dir.path().to_path_buf();
        let (sock, app_sock) = (home.join("d.sock"), home.join("a.sock"));
        let mut cfg = DaemonConfig::new(home.clone(), home.clone());
        cfg.tty_policy = TtyPolicy::Disabled;
        let daemon = Daemon::new(cfg).unwrap();
        let (d, s, a) = (daemon.clone(), sock.clone(), app_sock.clone());
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            rt.block_on(async move {
                let console = tokio::net::UnixListener::bind(&s).unwrap();
                let app = tokio::net::UnixListener::bind(&a).unwrap();
                ready_tx.send(()).unwrap();
                d.serve_with_app(console, None, None, None, Some(app)).await;
            });
        });
        ready_rx.recv().unwrap();
        let mut console = Client::connect(&sock).unwrap();
        console.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        console.hello(daemon.console_token()).unwrap();
        Served { _dir: dir, home, app_sock, daemon, console }
    }

    /// What the app does with a ticket, as slice K3 builds it: answer the challenge's connection with `app.pair`.
    fn app_pairs(app_sock: &Path, ticket: &str, seed: [u8; 32]) -> Result<Value, ClientError> {
        let mut c = Client::connect(app_sock)?;
        c.set_read_timeout(Some(Duration::from_secs(5)))?;
        let ch = c.next_notification()?;
        let (public_key, _) = app_keys::test_sign(&seed, ch["params"]["nonce"].as_str().unwrap(), ch["params"]["instance"].as_str().unwrap(), 1, &app_sock.to_string_lossy());
        c.call("app.pair", json!({"ticket": ticket, "public_key": public_key, "app_version": "0.0.0"}))
    }

    /// AC-1, the terminal's half: `delphi app` gets a ticket, starts the app with it, and when the app has paired prints
    /// the key's name and grants. The record then holds one key with `read` and `request`. Then list, grant, revoke.
    #[test]
    fn pairing_prints_the_key_and_its_grants_and_the_other_forms_drive_the_daemon() {
        let mut s = serve();
        let sock = s.app_sock.clone();
        let exe = Path::new("/the/app");
        let mut out: Vec<u8> = Vec::new();
        let handed: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        let start = |_: &Path, ticket: &str| {
            *handed.lock().unwrap() = ticket.to_string();
            app_pairs(&sock, ticket, [5u8; 32]).map_err(|e| std::io::Error::other(e.to_string()))?;
            Ok(1)
        };
        assert_eq!(pair(&mut s.console, exe, &start, &mut std::io::empty(), &mut out), 0);
        let ticket = handed.lock().unwrap().clone();
        assert_eq!(ticket.len(), 64);
        let keys = app_keys::KeyStore::at(&s.home).load().unwrap();
        assert_eq!((keys.len(), keys[0].grants.clone()), (1, vec!["read".to_string(), "request".to_string()]));
        let name = keys[0].name.clone();
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("started /the/app with a pairing ticket") && said.contains(&format!("paired: {} may use the grants read, request", name)), "{said}");
        assert!(!said.contains(&ticket), "the ticket is not printed: {said}");

        // The same app started again from a terminal: its key is kept as it is.
        let sock = s.app_sock.clone();
        let mut out: Vec<u8> = Vec::new();
        let again = move |_: &Path, ticket: &str| app_pairs(&sock, ticket, [5u8; 32]).map(|_| 1).map_err(|e| std::io::Error::other(e.to_string()));
        assert_eq!(pair(&mut s.console, exe, &again, &mut std::io::empty(), &mut out), 0);
        assert!(String::from_utf8(out).unwrap().contains(&format!("already holds a paired key, {} (read, request); nothing was changed", name)));
        // An app that could not be started: no key, and the command fails.
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(pair(&mut s.console, exe, &|_, _| Err(std::io::Error::other("no such file")), &mut std::io::empty(), &mut out), 1);
        assert_eq!(app_keys::KeyStore::at(&s.home).load().unwrap().len(), 1);

        let mut out: Vec<u8> = Vec::new();
        assert_eq!(act(&mut s.console, &Action::List, &mut out), 0);
        let listed = String::from_utf8(out).unwrap();
        assert!(listed.lines().nth(1).unwrap().starts_with(&format!("{}  read, request", name)) && listed.contains("0.0.0"), "{listed}");

        let mut out: Vec<u8> = Vec::new();
        assert_eq!(act(&mut s.console, &Action::Grant { name: name.clone(), grant: "request".into(), remove: true, auto: false }, &mut out), 0);
        assert_eq!(act(&mut s.console, &Action::Grant { name: name.clone(), grant: "request".into(), remove: true, auto: false }, &mut out), 0);
        assert_eq!(act(&mut s.console, &Action::Grant { name: name.clone(), grant: "request".into(), remove: false, auto: false }, &mut out), 0);
        let said = String::from_utf8(out).unwrap();
        assert_eq!(said.lines().collect::<Vec<_>>(), [format!("{name} no longer holds request; 0 open session(s) closed (grants: read)"), format!("{name} did not hold request (grants: read)"), format!("{name} now holds request (grants: read, request)")]);
        // A grant the table does not define never reaches the record, even past `parse`.
        assert_eq!(act(&mut s.console, &Action::Grant { name: name.clone(), grant: "drive".into(), remove: false, auto: false }, &mut Vec::new()), 1);
        assert_eq!(app_keys::KeyStore::at(&s.home).load().unwrap()[0].grants, ["read", "request"]);

        let mut out: Vec<u8> = Vec::new();
        assert_eq!(act(&mut s.console, &Action::Revoke(name.clone()), &mut out), 0);
        assert_eq!(String::from_utf8(out).unwrap(), format!("revoked {name}; 0 open session(s) closed\n"));
        assert_eq!(act(&mut s.console, &Action::Revoke(name), &mut Vec::new()), 1, "it is gone");
        let mut out: Vec<u8> = Vec::new();
        act(&mut s.console, &Action::List, &mut out);
        assert!(String::from_utf8(out).unwrap().starts_with("no app is paired"));
        s.daemon.request_shutdown();
    }

    /// What an app with no key does (`specs/120` §13.1): ask on a fresh connection, and hold it open while it waits.
    fn app_asks(app_sock: &Path, seed: [u8; 32]) -> (Client, String, String) {
        let mut c = Client::connect(app_sock).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let ch = c.next_notification().unwrap();
        let (public_key, _) = app_keys::test_sign(&seed, ch["params"]["nonce"].as_str().unwrap(), ch["params"]["instance"].as_str().unwrap(), 1, &app_sock.to_string_lossy());
        let r = c.call("app.pair_request", json!({"public_key": public_key, "app_version": "0.0.0"})).unwrap();
        (c, r["code"].as_str().unwrap().to_string(), r["name"].as_str().unwrap().to_string())
    }

    /// AC-12: Enter alone approves nothing, a wrong code approves nothing, the code typed approves, with `read` only, or with
    /// `request` when the flag says so.
    #[test]
    fn approve_takes_the_code_typed_and_nothing_else() {
        let mut s = serve();
        // Nothing waiting: nothing to approve.
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(b"\n".to_vec()), &mut out), 1);
        assert!(String::from_utf8(out).unwrap().contains("nothing is waiting to be approved"));

        let (mut app, code, name) = app_asks(&s.app_sock, [9u8; 32]);
        // A process that filed a request and waits for an Enter: the empty line approves nothing, and the daemon is not asked.
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(b"\n".to_vec()), &mut out), 1);
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("type the code shown in the app window") && said.contains("nothing was approved"), "{said}");
        assert!(!said.contains(&code), "the code is not printed here");
        // End of input is no code either.
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(Vec::new()), &mut Vec::new()), 1);
        assert!(app_keys::KeyStore::at(&s.home).load().unwrap().is_empty());
        // A wrong code is refused by the daemon.
        let wrong = if code == "AAA-AAA" { "BBB-BBB" } else { "AAA-AAA" };
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(format!("{wrong}\n").into_bytes()), &mut Vec::new()), 1);
        assert!(app_keys::KeyStore::at(&s.home).load().unwrap().is_empty());
        // The code, as typed from the window.
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(format!("{code}\n").into_bytes()), &mut out), 0);
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains(&format!("approved: {name} may use the grants read.")), "{said}");
        let keys = app_keys::KeyStore::at(&s.home).load().unwrap();
        assert_eq!((keys.len(), keys[0].grants.clone()), (1, vec!["read".to_string()]));
        assert_eq!(app.next_notification().unwrap()["params"]["outcome"], "approved");

        // `--grant request`.
        let (mut app2, code2, name2) = app_asks(&s.app_sock, [8u8; 32]);
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, true, &mut std::io::Cursor::new(format!("{}\n", code2.to_lowercase()).into_bytes()), &mut out), 0);
        assert!(String::from_utf8(out).unwrap().contains(&format!("approved: {name2} may use the grants read, request.")));
        assert_eq!(app2.next_notification().unwrap()["params"]["outcome"], "approved");
        let keys = app_keys::KeyStore::at(&s.home).load().unwrap();
        assert_eq!(keys.iter().find(|k| k.name == name2).unwrap().grants, ["read", "request"]);
        s.daemon.request_shutdown();
    }

    /// A daemon's extension that holds one pending update, as the engine's does, to drive the terminal's half of §13.2 item 5. The list it
    /// gives names the key and the release and never the code.
    struct Waiting {
        version: String,
        code: String,
        approved: std::sync::Mutex<Vec<String>>,
    }

    impl delphi_core::server::Extension for Waiting {
        fn call(&self, _m: &str, _p: Value, _c: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
            Box::pin(async { None })
        }

        fn app_update_admin(&self, method: &str, params: Value) -> delphi_core::server::RpcFuture {
            let (version, code) = (self.version.clone(), self.code.clone());
            let typed = params["code"].as_str().unwrap_or("").to_string();
            let method = method.to_string();
            if method == "app.update_approve" {
                self.approved.lock().unwrap().push(typed.clone());
            }
            Box::pin(async move {
                match method.as_str() {
                    "app.update_pending" => Some(Ok(json!({"pending": [{"request_id": "au-1", "key": "app-0a1b2c", "version": version, "installed": "0.6.5", "age_secs": 3, "expires_in": 597}]}))),
                    _ if typed == code => Some(Ok(json!({"approved": true, "version": version, "name": "app-0a1b2c"}))),
                    _ => Some(Err(delphi_core::proto::RpcError { code: delphi_core::proto::code::FORBIDDEN, message: "that is not the code shown in the app's window".into(), data: None })),
                }
            })
        }
    }

    /// AC-17, the terminal's half: the daemon names the key and the release; Enter alone, end of input and a wrong string (the version
    /// itself included) approve nothing (the first two do not even ask the daemon); the code typed approves.
    #[test]
    fn a_pending_update_is_approved_by_typing_the_code_the_app_shows() {
        let mut s = serve();
        let ext = Arc::new(Waiting { version: "0.6.6".into(), code: "K7Q-4M2".into(), approved: Default::default() });
        s.daemon.set_extension(ext.clone());
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(b"\n".to_vec()), &mut out), 1);
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("update") && said.contains("app-0a1b2c") && said.contains("Delphi 0.6.5 -> 0.6.6"), "{said}");
        assert!(said.contains("type the code shown in the app window to install Delphi 0.6.6") && said.contains("nothing was approved: approval is the code typed, not Enter"), "{said}");
        assert!(!said.contains("K7Q"), "the list never holds the code: {said}");
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(Vec::new()), &mut Vec::new()), 1);
        assert!(ext.approved.lock().unwrap().is_empty(), "Enter and end of input are not sent");
        for wrong in ["0.6.6", "0.6.5", "K7Q-4M3", "yes"] {
            assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(format!("{wrong}\n").into_bytes()), &mut Vec::new()), 1, "{wrong}");
        }
        assert_eq!(ext.approved.lock().unwrap().len(), 4, "a wrong string is sent and the daemon refuses it");
        let mut out: Vec<u8> = Vec::new();
        assert_eq!(approve(&mut s.console, false, &mut std::io::Cursor::new(b"K7Q-4M2\n".to_vec()), &mut out), 0);
        assert_eq!(ext.approved.lock().unwrap().last().map(String::as_str), Some("K7Q-4M2"));
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("approved: app-0a1b2c will install Delphi 0.6.6; it does not restart the daemon"), "{said}");
        s.daemon.request_shutdown();
    }

    /// A daemon whose unattended seats all run under the carrier sandbox (`specs/138a` §2.1 item 1): a proven setup.
    struct Guarded;

    impl delphi_core::server::Extension for Guarded {
        fn call(&self, _m: &str, _p: Value, _c: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
            Box::pin(async { None })
        }

        fn carrier_sandbox_on(&self) -> bool {
            true
        }
    }

    /// `specs/138b` AC-1, OD-4 option B (the terminal's half): on a proven setup the terminal asks about `private` before the ticket, and
    /// Enter (the default) gives it; `n` declines it; where the carrier is off nothing is asked and nothing is given, even on a yes typed
    /// ahead. A key already paired keeps its record whatever is answered.
    #[test]
    fn spec_138b_ac_1_terminal_pairing_offers_private_defaulting_to_yes_and_a_no_declines_it() {
        let mut s = serve();
        let pair_seed = |s: &mut Served, seed: u8, typed: &str| {
            let sock = s.app_sock.clone();
            let start = move |_: &Path, ticket: &str| app_pairs(&sock, ticket, [seed; 32]).map(|_| 1).map_err(|e| std::io::Error::other(e.to_string()));
            let mut out: Vec<u8> = Vec::new();
            assert_eq!(pair(&mut s.console, Path::new("/the/app"), &start, &mut std::io::Cursor::new(typed.as_bytes().to_vec()), &mut out), 0);
            let said = String::from_utf8(out).unwrap();
            let keys = app_keys::KeyStore::at(&s.home).load().unwrap();
            let (public_key, _) = app_keys::test_sign(&[seed; 32], &"00".repeat(32), &"00".repeat(16), 1, "/s");
            (said, keys.into_iter().find(|k| k.public_key == public_key).unwrap().grants)
        };
        // Carrier off: no question, and a `y` typed ahead gives nothing.
        let (said, grants) = pair_seed(&mut s, 1, "y\n");
        assert!(!said.contains("[Y/n]"), "{said}");
        assert_eq!(grants, ["read", "request"]);
        // A proven setup: the question, and Enter gives it.
        s.daemon.set_extension(Arc::new(Guarded));
        let (said, grants) = pair_seed(&mut s, 2, "\n");
        assert!(said.contains("Give this key `private`? [Y/n]"), "{said}");
        assert_eq!(grants, ["read", "request", "answer", "control", "review", "private"]);
        // `n` declines; so does `no`, and an unclear answer asks again.
        let (said, grants) = pair_seed(&mut s, 3, "maybe\nno\n");
        assert_eq!(said.matches("[Y/n]").count(), 2, "{said}");
        assert!(said.contains("not given; `delphi app grant <name> private` gives it later"), "{said}");
        assert_eq!(grants, ["read", "request", "answer", "control", "review"]);
        // End of input declines.
        let (_, grants) = pair_seed(&mut s, 4, "");
        assert!(!grants.contains(&"private".to_string()));
        // A key paired before keeps its record: the app with seed 3 started again, answering yes, still lacks `private`.
        let (said, grants) = pair_seed(&mut s, 3, "y\n");
        assert!(said.contains("already holds a paired key"), "{said}");
        assert_eq!(grants, ["read", "request", "answer", "control", "review"]);
        s.daemon.request_shutdown();
    }

    /// `specs/138b` OD-4 (red-team read of #1049): off a terminal the offer reads nothing and gives nothing, whatever is piped in; at a
    /// terminal an empty line takes the default, and end of input declines.
    #[test]
    fn spec_138b_ac_1_private_is_never_given_from_input_that_is_not_a_terminal() {
        for piped in ["", "\n", "y\n", "yes\n"] {
            let mut input = std::io::Cursor::new(piped.as_bytes().to_vec());
            let mut out = Vec::new();
            assert!(!private_answer(false, false, &mut input, &mut out), "{piped:?}");
            assert_eq!(input.position(), 0, "nothing was read");
            assert!(String::from_utf8(out).unwrap().contains("not a terminal"));
        }
        assert!(private_answer(true, false, &mut std::io::Cursor::new(b"\n".to_vec()), &mut Vec::new()));
        assert!(!private_answer(true, false, &mut std::io::Cursor::new(Vec::new()), &mut Vec::new()), "end of input declines");
        // An agent seat on a terminal (a PTY passes `isatty`), answering Enter for the default yes: not asked, not given, nothing read.
        let mut input = std::io::Cursor::new(b"\n".to_vec());
        let mut out = Vec::new();
        assert!(!private_answer(true, true, &mut input, &mut out));
        assert_eq!(input.position(), 0);
        assert!(String::from_utf8(out).unwrap().contains("agent seat"));
        // The gate: a seat is refused before the terminal is looked at; a form that pairs or grants needs a terminal on output too.
        assert!(gate(true, true, true, false).unwrap_err().contains("agent seat"));
        assert!(gate(false, true, false, true).unwrap_err().contains("output"));
        assert!(gate(false, true, false, false).is_ok(), "`list` and `log` may be piped onward");
        for (args, w) in [("", true), ("grant app-0a1b2c private", true), ("grant app-0a1b2c --remove private", true), ("approve", true), ("list", false), ("revoke app-0a1b2c", false)] {
            assert_eq!(widens(&parse(&args.split_whitespace().map(String::from).collect::<Vec<_>>())), w, "{args:?}");
        }
    }

    /// §13.2 item 6: `grant <name> update --auto` records the standing authorization, `list` shows `update (auto)`, `--remove` ends it.
    #[test]
    fn a_standing_authorization_is_recorded_listed_and_ended_with_the_grant() {
        let mut s = serve();
        let sock = s.app_sock.clone();
        let start = move |_: &Path, ticket: &str| app_pairs(&sock, ticket, [4u8; 32]).map(|_| 1).map_err(|e| std::io::Error::other(e.to_string()));
        assert_eq!(pair(&mut s.console, Path::new("/the/app"), &start, &mut std::io::empty(), &mut Vec::new()), 0);
        let name = app_keys::KeyStore::at(&s.home).load().unwrap()[0].name.clone();
        let grant = |s: &mut Served, remove: bool, auto: bool| {
            let mut out: Vec<u8> = Vec::new();
            assert_eq!(act(&mut s.console, &Action::Grant { name: name.clone(), grant: "update".into(), remove, auto }, &mut out), 0);
            String::from_utf8(out).unwrap()
        };
        let said = grant(&mut s, false, false);
        assert!(said.contains("now holds update (grants: read, request, update)"), "{said}");
        let key = |s: &Served| app_keys::KeyStore::at(&s.home).load().unwrap().remove(0);
        assert!(!key(&s).update_auto, "the grant alone is no standing authorization");
        let said = grant(&mut s, false, true);
        assert!(said.contains("with a standing authorization") && said.contains("update (auto)"), "{said}");
        assert!(key(&s).update_auto);
        let mut out: Vec<u8> = Vec::new();
        act(&mut s.console, &Action::List, &mut out);
        assert!(String::from_utf8(out).unwrap().contains("read, request, update (auto)"));
        // Asking for the grant again without `--auto` changes nothing: only `--remove` or `revoke` ends it.
        assert!(grant(&mut s, false, false).contains("already holds update"));
        assert!(key(&s).update_auto);
        assert!(grant(&mut s, true, false).contains("no longer holds update"));
        assert!(!key(&s).update_auto && !key(&s).grants.contains(&"update".to_string()), "removing the grant ends the authorization");
        // The daemon holds the same line as the parser: `auto` with anything but giving `update` is refused.
        for (g, remove) in [("request", false), ("update", true)] {
            let r = s.console.call("app.grant", json!({"name": name, "grant": g, "remove": remove, "auto": true}));
            assert!(r.is_err(), "{g} {remove}");
        }
        assert!(!key(&s).update_auto);
        s.daemon.request_shutdown();
    }

    #[test]
    fn the_log_and_the_list_say_what_an_update_did_in_fixed_words() {
        assert_eq!(render_event("T", "app.updated", &json!({"name": "app-0a1b2c", "from": "0.6.5", "to": "0.6.6"})), "T  app-0a1b2c  updated Delphi 0.6.5 -> 0.6.6; restart the daemon when idle");
        assert_eq!(render_event("T", "app.update_refused", &json!({"name": "app-0a1b2c", "reason": "one_an_hour", "why": "one update an hour\nfor one key"})), "T  app-0a1b2c  update refused: one_an_hour (one update an hourfor one key)");
        assert_eq!(render_event("T", "app.update_refused", &json!({"name": "app-0a1b2c", "reason": "wrong_version"})), "T  app-0a1b2c  update refused: wrong_version");
        assert_eq!(render_event("T", "app.granted", &json!({"name": "app-0a1b2c", "grant": "update", "removed": false, "auto": true})), "T  app-0a1b2c  given update (auto: its update requests skip the terminal approval)");
        assert_eq!(render_event("T", "app.request", &json!({"name": "app-0a1b2c", "request": "au-1", "method": "app.update_apply", "ids": {}, "state": "waiting"})), "T  app-0a1b2c  asked app.update_apply {}: waiting");
        let listed = json!({"keys": [{"name": "app-0a1b2c", "grants": ["read", "update"], "update_auto": true, "paired_at": "2026-11-19T00:00:00Z", "last_used": "2026-11-20T00:00:00Z", "app_version": "0.6.5", "sessions": 0}, {"name": "app-0a1b2d", "grants": ["read", "update"], "paired_at": "2026-11-19T00:00:00Z", "last_used": "2026-11-20T00:00:00Z", "app_version": "", "sessions": 0}]});
        let out = render_list(&listed);
        let rows: Vec<&str> = out.lines().collect();
        assert!(rows[1].contains("read, update (auto)") && rows[2].contains("read, update ") && !rows[2].contains("(auto)"), "{out}");
    }

    #[test]
    fn the_log_says_who_did_what_in_fixed_words() {
        assert_eq!(render_event("T", "app.pair_requested", &json!({"name": "app-0a1b2c", "fingerprint": "0123456789ab", "app_version": "0.1.0"})), "T  app-0a1b2c  asked to pair (key 0123456789ab, app 0.1.0)");
        assert_eq!(render_event("T", "app.pair_approved", &json!({"name": "app-0a1b2c", "grants": ["read"]})), "T  app-0a1b2c  approved by code with read");
        assert_eq!(render_event("2026-11-15T10:00:00.000Z", "app.paired", &json!({"name": "app-0a1b2c", "grants": ["read", "request"]})), "2026-11-15T10:00:00.000Z  app-0a1b2c  paired with read, request");
        assert_eq!(render_event("T", "app.refused", &json!({"name": null, "reason": "bad_signature"})), "T  -           refused: bad_signature");
        assert_eq!(render_event("T", "app.refused", &json!({"name": null, "reason": "bad_signature", "locked_out": true})), "T  -           refused: bad_signature (the socket was closed to new connections for a minute)");
        assert_eq!(render_event("T", "app.refused", &json!({"name": null, "reason": "aggregated", "count": 41, "window_secs": 60})), "T  -           refused 41 more time(s) in 60 s, not written one by one");
        assert_eq!(render_event("T", "app.revoked", &json!({"name": "app-0a1b2c", "sessions_closed": 2})), "T  app-0a1b2c  revoked; 2 session(s) closed");
        assert_eq!(render_event("T", "app.revoked", &json!({"name": "app-0a1b2c", "sessions_closed": 1, "requests_cancelled": {"count": 0, "ids": []}, "left_running": []})), "T  app-0a1b2c  revoked; 1 session(s) closed");
        assert_eq!(
            render_event("T", "app.revoked", &json!({"name": "app-0a1b2c", "sessions_closed": 1, "requests_cancelled": {"count": 2, "ids": ["aq-1-1", "aq-1-2"]}, "left_running": [{"request": "au-9", "method": "app.update_apply"}]})),
            "T  app-0a1b2c  revoked; 1 session(s) closed; 2 running request(s) cancelled (aq-1-1, aq-1-2); left running to its end: app.update_apply au-9"
        );
        assert_eq!(render_event("T", "app.granted", &json!({"name": "app-0a1b2c", "grant": "request", "removed": true, "requests_cancelled": {"count": 1, "ids": ["aq-1-1"]}})), "T  app-0a1b2c  lost request; 1 running request(s) cancelled (aq-1-1)");
        assert_eq!(render_event("T", "app.request", &json!({"name": "app-0a1b2c", "request": "aq-1-1", "method": "app.page_rebuild", "ids": {"slug": "x"}, "state": "cancelled", "reason": "revoked"})), "T  app-0a1b2c  asked app.page_rebuild {\"slug\":\"x\"}: cancelled (the key was revoked)");
        assert_eq!(render_event("T", "app.granted", &json!({"name": "app-0a1b2c", "grant": "request", "removed": true})), "T  app-0a1b2c  lost request");
        assert_eq!(render_event("T", "app.request", &json!({"name": "app-0a1b2c", "method": "app.page_rebuild", "ids": {"slug": "x"}})), "T  app-0a1b2c  asked app.page_rebuild {\"slug\":\"x\"}");
        assert_eq!(render_event("T", "app.request", &json!({"name": "app-0a1b2c", "request": "aq-1-1", "method": "app.research_continue", "ids": {"topic_id": "tides-0123abcd"}, "state": "queued"})), "T  app-0a1b2c  asked app.research_continue {\"topic_id\":\"tides-0123abcd\"}: queued");
        assert_eq!(render_event("T", "app.request", &json!({"name": "app-0a1b2c", "method": "app.page_dispute", "ids": {"claim": "c-1"}, "state": "refused", "why": "no claim has\nthat id"})), "T  app-0a1b2c  asked app.page_dispute {\"claim\":\"c-1\"}: refused (no claim hasthat id)");
        let t = tempfile::tempdir().unwrap();
        assert!(render_log(t.path(), 200).starts_with("nothing yet"));
    }
}
