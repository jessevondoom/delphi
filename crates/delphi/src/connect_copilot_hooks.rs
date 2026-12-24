//! `specs/001` §6H.19 item 1 (erratum 001-A9-E3): Copilot CLI's own hooks file, which `delphi connect copilot` installs at
//! `$COPILOT_HOME/hooks/delphi.json` (default `~/.copilot/hooks/delphi.json`), byte-identical to `delphi plugin export --host copilot`.
//!
//! - **Consent.** Only the operator's own `delphi connect copilot` (`--update`, `--remove`) changes the file. It refuses without an
//!   interactive terminal and inside an agent seat. The full plan is shown with a plain `[y/N]`: the operation, the resolved path,
//!   what is there now with a short hash of its bytes, the hook command and the bytes to be written, and the file's reach. The yes
//!   holds for that plan only: the plan is bound to a snapshot (the resolved path and the exact prior bytes), and if the snapshot
//!   differs when setup acts, the new plan is shown and asked again, at most three times. `--dry-run` shows the plan and writes nothing.
//! - **Ownership.** The file's only variable part is the executable path, rendered as one shell word
//!   ([`host_hooks::hook_exe_word`]). The paths setup rendered are recorded in Delphi's home (`operator/copilot-hooks.json`). A missing
//!   record is empty; an unreadable or invalid one is refused and never overwritten. A file counts as Delphi's only if its bytes equal
//!   a shipped template rendered with a recorded path or the current one. A path change adds the new path to the record first, then
//!   writes the file, and drops the old path only after that commit, so an interruption leaves every path the file could carry in the
//!   record. A failed cleanup after the file changed is reported as a partial outcome, naming what is live.
//! - **Safety.** The hooks folder is resolved (its nearest existing ancestor canonicalized) before the plan is shown, and both the
//!   given and the resolved location must lie outside any `.github` folder, with the hooks folder itself not a symbolic link. Every file
//!   operation is relative to a descriptor of that verified folder, opened without following a link. Only a regular file (or no file)
//!   is changed. An install links its temporary file into place, which fails if a file appeared after the last check, so it never
//!   overwrites. An update renames over the old file and a removal unlinks it after a last check of folder, type and bytes; a same-user
//!   process racing the step after that check is out of scope (§6H.19 item 1: it could edit the file directly).

use std::ffi::CString;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use delphi_engine::host_hooks;
use sha2::{Digest, Sha256};

/// The record of the paths setup rendered, under `$DELPHI_HOME/operator/`.
const RECORD: &str = "copilot-hooks.json";
/// The file's name in the hooks folder.
const FILE: &str = "delphi.json";
/// A larger file than this is not Delphi's (the shipped one is a few hundred bytes).
const MAX_FILE: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Install,
    Update,
    Remove,
}

impl Op {
    fn name(self) -> &'static str {
        match self {
            Op::Install => "install",
            Op::Update => "update",
            Op::Remove => "remove",
        }
    }

    fn command(self) -> &'static str {
        match self {
            Op::Install => "delphi connect copilot",
            Op::Update => "delphi connect copilot --update",
            Op::Remove => "delphi connect copilot --remove",
        }
    }
}

/// What is at the target path now; the strings are short hashes of the bytes found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Absent,
    /// Delphi's rendering for the current executable path.
    Current(String),
    /// A shipped rendering with a recorded path, or an older shipped template.
    Stale(String),
    /// A regular file that is not Delphi's.
    Changed(String),
    /// A symbolic link, a directory, or another kind of entry.
    NotRegular(&'static str),
    /// The hooks folder is a symbolic link, not a folder, or (given or resolved) under `.github`.
    BadParent(String),
}

impl Found {
    fn describe(&self) -> String {
        match self {
            Found::Absent => "absent".into(),
            Found::Current(h) => format!("Delphi's rendering, current (sha256 {h})"),
            Found::Stale(h) => format!("Delphi's rendering, an older one (sha256 {h})"),
            Found::Changed(h) => format!("a file that is not Delphi's (sha256 {h})"),
            Found::NotRegular(k) => format!("{k}, not a regular file"),
            Found::BadParent(why) => why.clone(),
        }
    }
}

/// What a plan is bound to: the resolved hooks folder and what is in it now (with the hash of its exact bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub dir: PathBuf,
    pub found: Found,
}

impl Snapshot {
    fn target(&self) -> PathBuf {
        self.dir.join(FILE)
    }
}

/// Where the file goes and which executable its commands name.
pub struct Ctx {
    pub copilot_home: PathBuf,
    pub delphi_home: PathBuf,
    /// The executable: an absolute path, or `"$HOME/.local/bin/delphi"` ([`host_hooks::HOOK_PROGRAM`]) as the export writes it.
    pub command: String,
}

impl Ctx {
    /// The operator's own: `COPILOT_HOME` when absolute, else `~/.copilot`; Delphi's home; the export's stable launcher.
    pub fn now(home: &Path) -> Ctx {
        Ctx { copilot_home: copilot_home(home, std::env::var("COPILOT_HOME").ok().as_deref()), delphi_home: crate::home::delphi_home(None), command: host_hooks::HOOK_PROGRAM.to_string() }
    }

    fn dir(&self) -> PathBuf {
        self.copilot_home.join("hooks")
    }

    /// The target as given (before resolution).
    #[cfg(test)]
    fn target(&self) -> PathBuf {
        self.dir().join(FILE)
    }

    /// The exact bytes setup installs, or why the executable path cannot be rendered as one shell word.
    fn rendered(&self) -> Result<String, String> {
        host_hooks::hook_exe_word(&self.command).map(|w| host_hooks::copilot_hooks_json_with(&w))
    }
}

/// Copilot's own folder: `COPILOT_HOME` when it is absolute, else `~/.copilot` (`copilot help hooks`).
pub fn copilot_home(home: &Path, var: Option<&str>) -> PathBuf {
    var.filter(|v| Path::new(v).is_absolute()).map(PathBuf::from).unwrap_or_else(|| home.join(".copilot"))
}

/// The rendering spec 148 S3 shipped in the Copilot export (three events, `--host copilot`): an older shipped template.
fn rendered_148(word: &str) -> String {
    let hooks: serde_json::Map<String, serde_json::Value> = [("sessionStart", "session-start"), ("userPromptSubmitted", "prompt"), ("sessionEnd", "session-end")]
        .iter()
        .map(|(host_event, ours)| (host_event.to_string(), serde_json::json!([{"type": "command", "bash": format!("{word} mcp --hook {ours} --host copilot"), "timeoutSec": 10}])))
        .collect();
    let mut s = serde_json::to_string_pretty(&serde_json::json!({"version": 1, "hooks": hooks})).unwrap_or_default();
    s.push('\n');
    s
}

/// A path as a plan shows it: quoted, with control characters and newlines escaped. The snapshot keeps the real path.
fn shown(p: &Path) -> String {
    format!("{:?}", p.to_string_lossy())
}

fn record_path(delphi_home: &Path) -> PathBuf {
    delphi_home.join("operator").join(RECORD)
}

/// The ownership record: for each resolved hooks folder, the executable paths setup has rendered into its file, oldest first.
/// Keyed by destination, so an update under one `COPILOT_HOME` never drops a path another home's file still carries.
pub type Record = std::collections::BTreeMap<String, Vec<String>>;

fn dest_key(dir: &Path) -> String {
    dir.to_string_lossy().into_owned()
}

/// The whole record. Only an absent record is empty. It is opened without following a link and without blocking, and must be a
/// regular file (a FIFO or a link gives a diagnostic, never a hang); one that cannot be read or is not valid is an error, so setup
/// never mistakes it for empty and overwrites it.
fn read_record_file(delphi_home: &Path) -> Result<Record, String> {
    let path = record_path(delphi_home);
    let cant = |why: String| format!("the ownership record {} {why}; setup changes nothing until it is fixed or removed", shown(&path));
    let c = cstr(path.as_os_str().as_bytes()).map_err(|e| cant(format!("cannot be read ({e})")))?;
    // SAFETY: `c` is a valid NUL-terminated path; the descriptor is owned by the `File` below.
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    if fd < 0 {
        let e = std::io::Error::last_os_error();
        if e.kind() == std::io::ErrorKind::NotFound {
            return Ok(Record::new());
        }
        return Err(cant(if e.raw_os_error() == Some(libc::ELOOP) { "is a symbolic link".into() } else { format!("cannot be read ({e})") }));
    }
    // SAFETY: `fd` is a fresh descriptor this function owns.
    let f = unsafe { std::fs::File::from_raw_fd(fd) };
    if !f.metadata().map(|m| m.file_type().is_file()).unwrap_or(false) {
        return Err(cant("is not a regular file".into()));
    }
    let mut text = String::new();
    let invalid = || cant("is not valid".into());
    if f.take(MAX_FILE + 1).read_to_string(&mut text).is_err() || text.len() as u64 > MAX_FILE {
        return Err(invalid());
    }
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| invalid())?;
    if v.get("schema") != Some(&serde_json::json!(2)) {
        return Err(invalid());
    }
    let dests = v.get("destinations").and_then(|d| d.as_object()).ok_or_else(invalid)?;
    let mut out = Record::new();
    for (k, paths) in dests {
        let list = paths.as_array().ok_or_else(invalid)?.iter().map(|p| p.as_str().map(String::from).ok_or_else(invalid)).collect::<Result<Vec<_>, _>>()?;
        out.insert(k.clone(), list);
    }
    Ok(out)
}

/// The paths recorded for the hooks folder `dest` (resolved).
fn recorded(delphi_home: &Path, dest: &Path) -> Result<Vec<String>, String> {
    Ok(read_record_file(delphi_home)?.remove(&dest_key(dest)).unwrap_or_default())
}

/// Set the paths of `dest`, keeping every other destination's; through a temporary file and a rename. An empty record is removed.
fn write_record(delphi_home: &Path, dest: &Path, paths: &[String]) -> Result<(), String> {
    let mut all = read_record_file(delphi_home)?;
    if paths.is_empty() {
        all.remove(&dest_key(dest));
    } else {
        all.insert(dest_key(dest), paths.to_vec());
    }
    let path = record_path(delphi_home);
    if all.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", shown(&path))),
            _ => Ok(()),
        };
    }
    let dir = path.parent().unwrap_or(delphi_home);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", shown(dir)))?;
    let body = serde_json::json!({"schema": 2, "destinations": all}).to_string();
    let tmp = dir.join(format!(".{RECORD}.{}.{}.tmp", std::process::id(), nanos()));
    let written = (|| {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(body.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &path)
    })();
    written.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", shown(&path))
    })
}

fn nanos() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn under_github(p: &Path) -> bool {
    p.components().any(|c| c.as_os_str() == ".github")
}

/// The hooks folder resolved: its nearest existing ancestor canonicalized, the rest appended. The given and the resolved location
/// must both lie outside any `.github` folder, and the hooks folder itself must not be a symbolic link.
fn resolve(dir: &Path) -> Result<PathBuf, String> {
    if under_github(dir) {
        return Err(format!("{} lies under a .github folder, which setup never writes", shown(dir)));
    }
    if let Ok(m) = std::fs::symlink_metadata(dir) {
        if m.file_type().is_symlink() {
            return Err(format!("{} is a symbolic link", shown(dir)));
        }
        if !m.is_dir() {
            return Err(format!("{} is not a folder", shown(dir)));
        }
    }
    let mut existing = dir.to_path_buf();
    let mut rest = Vec::new();
    while std::fs::symlink_metadata(&existing).is_err() {
        let (Some(name), Some(parent)) = (existing.file_name().map(|n| n.to_os_string()), existing.parent().map(Path::to_path_buf)) else {
            return Err(format!("{} has no existing folder above it", shown(dir)));
        };
        rest.push(name);
        existing = parent;
    }
    let mut resolved = std::fs::canonicalize(&existing).map_err(|e| format!("{}: {e}", shown(&existing)))?;
    for name in rest.iter().rev() {
        resolved.push(name);
    }
    if under_github(&resolved) {
        return Err(format!("{} resolves to {}, under a .github folder, which setup never writes", shown(dir), shown(&resolved)));
    }
    Ok(resolved)
}

fn cstr(s: &[u8]) -> std::io::Result<CString> {
    CString::new(s).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))
}

/// A descriptor of the verified folder, opened without following a link.
fn open_dir(path: &Path) -> std::io::Result<OwnedFd> {
    let c = cstr(path.as_os_str().as_bytes())?;
    // SAFETY: `c` is a valid NUL-terminated path; the returned descriptor is owned below.
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh descriptor this function owns.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// What `name` is inside the folder `dir`, read without following a link: absent, a regular file's bytes, or another kind.
enum Entry {
    Absent,
    File(Vec<u8>),
    Other(&'static str),
}

fn entry(dir: &OwnedFd, name: &str) -> Entry {
    let Ok(c) = cstr(name.as_bytes()) else { return Entry::Other("an entry that cannot be read") };
    // SAFETY: an all-zero `stat` is a valid value for fstatat to overwrite.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `dir` is an open descriptor, `c` a valid name and `st` a valid out pointer.
    if unsafe { libc::fstatat(dir.as_raw_fd(), c.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) } != 0 {
        let e = std::io::Error::last_os_error();
        return if e.kind() == std::io::ErrorKind::NotFound { Entry::Absent } else { Entry::Other("an entry that cannot be read") };
    }
    let kind = st.st_mode & libc::S_IFMT;
    if kind == libc::S_IFLNK {
        return Entry::Other("a symbolic link");
    }
    if kind == libc::S_IFDIR {
        return Entry::Other("a directory");
    }
    if kind != libc::S_IFREG {
        return Entry::Other("a special file");
    }
    // SAFETY: as above; the descriptor is owned by the `File` below.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), c.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 {
        return Entry::Other("an entry that cannot be read");
    }
    // SAFETY: `fd` is a fresh descriptor this function owns.
    let f = unsafe { std::fs::File::from_raw_fd(fd) };
    let mut bytes = Vec::new();
    if f.take(MAX_FILE + 1).read_to_end(&mut bytes).is_err() {
        return Entry::Other("an entry that cannot be read");
    }
    Entry::File(bytes)
}

/// Delphi's, older Delphi's, or not Delphi's, by the exact bytes.
fn judge(ctx: &Ctx, record: &[String], bytes: &[u8]) -> Found {
    let h = sha256(bytes);
    if ctx.rendered().is_ok_and(|r| r.as_bytes() == bytes) {
        return Found::Current(h);
    }
    let words = record.iter().chain(std::iter::once(&ctx.command)).filter_map(|p| host_hooks::hook_exe_word(p).ok());
    for w in words {
        if bytes == host_hooks::copilot_hooks_json_with(&w).as_bytes() || bytes == rendered_148(&w).as_bytes() {
            return Found::Stale(h);
        }
    }
    Found::Changed(h)
}

fn found_in(ctx: &Ctx, record: &[String], dir: &OwnedFd) -> Found {
    match entry(dir, FILE) {
        Entry::Absent => Found::Absent,
        Entry::Other(k) => Found::NotRegular(k),
        Entry::File(b) => judge(ctx, record, &b),
    }
}

/// The snapshot now: the resolved folder and what is in it, judged against the paths `record` holds for that folder.
pub fn classify(ctx: &Ctx, record: &Record) -> Snapshot {
    let given = ctx.dir();
    let dir = match resolve(&given) {
        Ok(d) => d,
        Err(why) => return Snapshot { dir: given, found: Found::BadParent(why) },
    };
    let paths = record.get(&dest_key(&dir)).cloned().unwrap_or_default();
    let found = match open_dir(&dir) {
        Ok(fd) => found_in(ctx, &paths, &fd),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Found::Absent,
        Err(e) => Found::BadParent(format!("{}: {e}", shown(&dir))),
    };
    Snapshot { dir, found }
}

/// What `--status` and `delphi mcp --check copilot` say about the file.
pub fn status_line(ctx: &Ctx) -> String {
    let record = match read_record_file(&ctx.delphi_home) {
        Ok(r) => r,
        Err(e) => return format!("unknown: {e}"),
    };
    let snap = classify(ctx, &record);
    let path = shown(&snap.target());
    match snap.found {
        Found::Absent => format!("missing ({path}); `delphi connect copilot` installs it"),
        Found::Current(_) => format!("current ({path})"),
        Found::Stale(h) => format!("stale, an older shipped rendering (sha256 {h}, {path}); `delphi connect copilot --update` replaces it"),
        Found::Changed(h) => format!("changed, not Delphi's (sha256 {h}, {path}); setup leaves it as it is"),
        f => format!("not changeable by setup: {} ({path})", f.describe()),
    }
}

enum Act {
    Write,
    Unlink,
    /// Nothing to change, or something setup leaves alone: the report.
    Report(String),
}

fn act(op: Op, found: &Found) -> Act {
    match (op, found) {
        (Op::Install | Op::Update, Found::Absent) | (Op::Update, Found::Stale(_)) => Act::Write,
        (Op::Remove, Found::Current(_) | Found::Stale(_)) => Act::Unlink,
        (Op::Install | Op::Update, Found::Current(_)) => Act::Report("current; nothing to do".into()),
        (Op::Install, Found::Stale(_)) => Act::Report("an older shipped rendering is there; `delphi connect copilot --update` replaces it".into()),
        (Op::Remove, Found::Absent) => Act::Report("absent; nothing to remove".into()),
        (_, f) => Act::Report(format!("left as it is: {}", f.describe())),
    }
}

/// The change, as the confirmation shows it: operation, resolved path, what is there now (with its hash), the hook command, the bytes
/// to be written, and the file's reach.
pub fn plan(ctx: &Ctx, op: Op, snap: &Snapshot) -> Result<String, String> {
    let bytes = ctx.rendered()?;
    let commands: Vec<String> = serde_json::from_str::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|v| v["hooks"].as_object().map(|h| h.values().filter_map(|e| e[0]["bash"].as_str().map(String::from)).collect()))
        .unwrap_or_default();
    let change = match act(op, &snap.found) {
        Act::Unlink => "removes the file".to_string(),
        _ => format!("writes {} bytes, sha256 {}", bytes.len(), sha256(bytes.as_bytes())),
    };
    Ok(format!(
        "Copilot's own hooks file (specs/001 §6H.19)\n  operation: {}\n  path: {}\n  there now: {}\n  the hook command: {}\n  the change: {change}\n  reach: Copilot runs this file in every repository, including folders it has not trusted\n  takes effect in new Copilot sessions only\n",
        op.name(),
        shown(&snap.target()),
        snap.found.describe(),
        commands.join("; ")
    ))
}

/// The question shown right under the full plan. Only `y` or `yes` (any case) goes ahead; anything else, an empty line, end of
/// input or no answer changes nothing.
pub const QUESTION: &str = "Go ahead with exactly this change? [y/N] ";

/// Whether a line read after [`QUESTION`] is a yes; `None` is end of input or a failed read.
pub fn answer_is_yes(line: Option<&str>) -> bool {
    line.map(|l| l.trim().to_ascii_lowercase()).is_some_and(|l| l == "y" || l == "yes")
}

/// Show `plan` and [`QUESTION`] on the controlling terminal and read one answer from it.
fn ask_tty(plan: &str) -> bool {
    use std::io::BufRead;
    let Ok(tty) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty") else { return false };
    let Ok(mut out) = tty.try_clone() else { return false };
    if write!(out, "{plan}{QUESTION}").and_then(|_| out.flush()).is_err() {
        return false;
    }
    let mut line = String::new();
    let read = std::io::BufReader::new(tty).read_line(&mut line);
    answer_is_yes(match read {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(&line),
    })
}

/// Whether setup may change the file here: a person at an interactive terminal, not an agent seat.
pub fn may_change(terminal: bool, agent_seat: bool) -> Result<(), String> {
    if agent_seat {
        return Err("changing Copilot's hooks file is the operator's own act, and is refused inside an agent seat".into());
    }
    if !terminal {
        return Err("changing Copilot's hooks file needs an interactive terminal (use --dry-run to preview)".into());
    }
    Ok(())
}

/// What a run talks to: whether it may change anything, the question, and a point just before the commit (tests race it).
pub struct Io<'a> {
    pub may_change: Result<(), String>,
    /// Shows the plan and asks [`QUESTION`]: true only on a yes.
    pub ask: &'a mut dyn FnMut(&str) -> bool,
    pub before_commit: &'a mut dyn FnMut(),
}

/// A finished step: whether the file changed, and the report.
#[derive(Debug)]
pub struct Done {
    pub changed: bool,
    pub message: String,
}

/// A step that did not finish.
#[derive(Debug)]
pub enum Fail {
    /// Refused, declined or given up before the change: nothing changed.
    Refused(String),
    /// The file changed, but the ownership record could not be brought up to date: the message says what is live.
    Partial(String),
}

impl Fail {
    pub fn message(&self) -> &str {
        match self {
            Fail::Refused(m) | Fail::Partial(m) => m,
        }
    }

    pub fn code(&self) -> i32 {
        match self {
            Fail::Refused(_) => 2,
            Fail::Partial(_) => 1,
        }
    }
}

fn report(m: &str) -> Done {
    Done { changed: false, message: format!("copilot: hooks file: {m}") }
}

/// One run of the step for `op`.
pub fn run(ctx: &Ctx, op: Op, dry: bool, io: &mut Io) -> Result<Done, Fail> {
    let record = read_record_file(&ctx.delphi_home).map_err(Fail::Refused)?;
    let mut snap = classify(ctx, &record);
    if let Act::Report(m) = act(op, &snap.found) {
        return Ok(report(&m));
    }
    let mut text = plan(ctx, op, &snap).map_err(Fail::Refused)?;
    if dry {
        return Ok(Done { changed: false, message: format!("{text}`{}` will show this plan and ask `{}` for exactly this change", op.command(), QUESTION.trim_end()) });
    }
    io.may_change.clone().map_err(Fail::Refused)?;
    let mut confirmed = false;
    for _ in 0..3 {
        if !(io.ask)(&text) {
            return Err(Fail::Refused("not confirmed; Copilot's hooks file was not changed".into()));
        }
        // The yes holds for the snapshot it was shown: if the resolved path or the bytes differ now, show the new plan and ask again.
        let record = read_record_file(&ctx.delphi_home).map_err(Fail::Refused)?;
        let now = classify(ctx, &record);
        if now == snap {
            confirmed = true;
            break;
        }
        if let Act::Report(m) = act(op, &now.found) {
            return Ok(report(&format!("changed while you answered; {m}")));
        }
        println!("Copilot's hooks file changed while you answered; asking again for the change as it is now.");
        text = plan(ctx, op, &now).map_err(Fail::Refused)?;
        snap = now;
    }
    if !confirmed {
        return Err(Fail::Refused("Copilot's hooks file kept changing while setup asked; nothing was changed".into()));
    }
    apply(ctx, op, &snap, io.before_commit)
}

fn last_error(what: &str) -> String {
    format!("{what}: {}", std::io::Error::last_os_error())
}

/// The folder's identity, (device, inode), by its descriptor or by its path without following a link.
fn id_of_fd(fd: &OwnedFd) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::File::from(fd.try_clone()?).metadata()?;
    Ok((m.dev(), m.ino()))
}

fn id_of_path(p: &Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(p)?;
    if !m.is_dir() {
        return Err(std::io::Error::from(std::io::ErrorKind::NotADirectory));
    }
    Ok((m.dev(), m.ino()))
}

/// The held folder is still the one a fresh resolution finds: the same resolved path, and the same (device, inode) as the descriptor.
fn same_dir(ctx: &Ctx, snap: &Snapshot, fd: &OwnedFd) -> Result<(), String> {
    let fresh = resolve(&ctx.dir())?;
    let held = id_of_fd(fd).map_err(|e| format!("{}: {e}", shown(&snap.dir)))?;
    if fresh != snap.dir || id_of_path(&fresh).ok() != Some(held) {
        return Err(format!("the hooks folder {} is no longer the folder setup checked; setup left it as it is", shown(&snap.dir)));
    }
    Ok(())
}

/// Why an install's link step failed. A filesystem without hard links is refused plainly: setup never falls back to a rename that
/// could overwrite a file that appeared after the check.
fn link_refusal(target: &str, errno: Option<i32>) -> String {
    match errno {
        Some(libc::EEXIST) => format!("a file appeared at {target} after the check; setup did not overwrite it"),
        Some(e) if e == libc::EPERM || e == libc::ENOTSUP || e == libc::EOPNOTSUPP || e == libc::EXDEV => format!(
            "the folder of {target} does not allow the hard link setup installs with, and setup will not fall back to a rename that could overwrite a file; nothing was installed. Write the file yourself from `delphi plugin export --host copilot` (hooks/delphi.json)"
        ),
        _ => format!("{target}: {}", errno.map(std::io::Error::from_raw_os_error).map(|e| e.to_string()).unwrap_or_else(|| "link failed".into())),
    }
}

fn apply(ctx: &Ctx, op: Op, snap: &Snapshot, before_commit: &mut dyn FnMut()) -> Result<Done, Fail> {
    let target = shown(&snap.target());
    let moved = |what: &str| Fail::Refused(format!("{target} changed between the check and the {what}; setup left it as it is"));
    let name = cstr(FILE.as_bytes()).map_err(|e| Fail::Refused(e.to_string()))?;
    // The last check, relative to the open folder: the folder is still the one checked, the record still reads, and the entry is what
    // the plan showed. A record that no longer reads is an error, never an empty record.
    let still = |fd: &OwnedFd, what: &str| -> Result<(), Fail> {
        same_dir(ctx, snap, fd).map_err(Fail::Refused)?;
        let paths = recorded(&ctx.delphi_home, &snap.dir).map_err(Fail::Refused)?;
        if found_in(ctx, &paths, fd) != snap.found {
            return Err(moved(what));
        }
        Ok(())
    };
    let open = |dir: &Path| open_dir(dir).map_err(|e| Fail::Refused(format!("{}: {e}", shown(dir))));
    match act(op, &snap.found) {
        Act::Report(m) => Ok(report(&m)),
        Act::Write => {
            let bytes = ctx.rendered().map_err(Fail::Refused)?;
            // 1. The new path joins this destination's record (the old ones stay), so an interruption from here on leaves the file
            //    recognizable.
            let mut paths = recorded(&ctx.delphi_home, &snap.dir).map_err(Fail::Refused)?;
            if !paths.contains(&ctx.command) {
                paths.push(ctx.command.clone());
                write_record(&ctx.delphi_home, &snap.dir, &paths).map_err(Fail::Refused)?;
            }
            // A missing folder is created, then checked: it must resolve to the folder the plan named.
            if snap.found == Found::Absent && std::fs::symlink_metadata(&snap.dir).is_err() {
                std::fs::create_dir_all(&snap.dir).map_err(|e| Fail::Refused(format!("{}: {e}", shown(&snap.dir))))?;
            }
            let fd = open(&snap.dir)?;
            same_dir(ctx, snap, &fd).map_err(Fail::Refused)?;
            // 2. A temporary file in the verified folder.
            let tmp_name = format!(".{FILE}.{}.{}.tmp", std::process::id(), nanos());
            let tmp = cstr(tmp_name.as_bytes()).map_err(|e| Fail::Refused(e.to_string()))?;
            let mode: libc::c_uint = 0o644;
            // SAFETY: `fd` is an open folder descriptor and `tmp` a valid name; the descriptor is owned by the `File` below.
            let raw = unsafe { libc::openat(fd.as_raw_fd(), tmp.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, mode) };
            if raw < 0 {
                return Err(Fail::Refused(last_error(&tmp_name)));
            }
            // SAFETY: `raw` is a fresh descriptor this function owns.
            let mut f = unsafe { std::fs::File::from_raw_fd(raw) };
            // SAFETY (each call below): `fd` is an open folder descriptor and the names are valid NUL-terminated strings.
            let drop_tmp = || unsafe { libc::unlinkat(fd.as_raw_fd(), tmp.as_ptr(), 0) };
            if let Err(e) = f.write_all(bytes.as_bytes()).and_then(|_| f.sync_all()) {
                drop_tmp();
                return Err(Fail::Refused(format!("{tmp_name}: {e}")));
            }
            drop(f);
            before_commit();
            if let Err(e) = still(&fd, "write") {
                drop_tmp();
                return Err(e);
            }
            if snap.found == Found::Absent {
                // 3a. An install links the file into place: this fails if a file appeared after the check, so it never overwrites.
                if unsafe { libc::linkat(fd.as_raw_fd(), tmp.as_ptr(), fd.as_raw_fd(), name.as_ptr(), 0) } != 0 {
                    let e = std::io::Error::last_os_error();
                    drop_tmp();
                    return Err(Fail::Refused(link_refusal(&target, e.raw_os_error())));
                }
                drop_tmp();
            } else if unsafe { libc::renameat(fd.as_raw_fd(), tmp.as_ptr(), fd.as_raw_fd(), name.as_ptr()) } != 0 {
                // 3b. An update renames over the older rendering just checked; a same-user process racing this step is out of scope
                // (§6H.19 item 1).
                let e = last_error(&target);
                drop_tmp();
                return Err(Fail::Refused(e));
            }
            // 4. Only now this destination's old paths go. The file is live, so a failure here is a partial outcome.
            write_record(&ctx.delphi_home, &snap.dir, std::slice::from_ref(&ctx.command)).map_err(|e| {
                Fail::Partial(format!("the hooks file at {target} is written and runs in new Copilot sessions, but the ownership record could not be updated ({e}); it still names the older paths too, so `delphi connect copilot --update` or `--remove` still recognizes the file"))
            })?;
            Ok(Done { changed: true, message: format!("copilot: hooks file: written to {target} ({}); it takes effect in new Copilot sessions only", op.name()) })
        }
        Act::Unlink => {
            let fd = open(&snap.dir)?;
            same_dir(ctx, snap, &fd).map_err(Fail::Refused)?;
            before_commit();
            still(&fd, "removal")?;
            // A same-user process racing between this check and the unlink is out of scope (§6H.19 item 1).
            // SAFETY: `fd` is an open folder descriptor and `name` a valid name.
            if unsafe { libc::unlinkat(fd.as_raw_fd(), name.as_ptr(), 0) } != 0 {
                return Err(Fail::Refused(last_error(&target)));
            }
            write_record(&ctx.delphi_home, &snap.dir, &[]).map_err(|e| Fail::Partial(format!("the hooks file at {target} is removed, so new Copilot sessions no longer run it, but the ownership record could not be cleared ({e})")))?;
            Ok(Done { changed: true, message: format!("copilot: hooks file: removed {target}; new Copilot sessions no longer run it") })
        }
    }
}

/// `--dry-run`: the plan, printed, and nothing written.
pub fn connect_dry(op: Op, home: &Path) -> i32 {
    let mut ask = |_: &str| false;
    let mut nothing = || {};
    let mut io = Io { may_change: Err("a dry run changes nothing".into()), ask: &mut ask, before_commit: &mut nothing };
    finish(run(&Ctx::now(home), op, true, &mut io), &mut |l: &str| println!("{l}"), &mut |l: &str| eprintln!("{l}")).0
}

/// The step at the operator's terminal: the plan, the `[y/N]`, and the change.
pub fn connect_change(op: Op, home: &Path) -> Result<Done, Fail> {
    // SAFETY: isatty has no preconditions.
    let terminal = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    let mut ask = |plan: &str| ask_tty(plan);
    let mut nothing = || {};
    let mut io = Io { may_change: may_change(terminal, crate::xenia_terminal::inside_an_agent_seat()), ask: &mut ask, before_commit: &mut nothing };
    run(&Ctx::now(home), op, false, &mut io)
}

/// Print a step's outcome; the exit code and whether the file changed.
fn finish(r: Result<Done, Fail>, out: &mut dyn FnMut(&str), err: &mut dyn FnMut(&str)) -> (i32, bool) {
    match r {
        Ok(d) => {
            for l in d.message.lines() {
                out(&crate::connect_cmd::sanitize(l));
            }
            (0, d.changed)
        }
        Err(f) => {
            err(&format!("delphi connect: {}", crate::connect_cmd::sanitize(f.message())));
            (f.code(), false)
        }
    }
}

/// What to say when the plugin step did not finish after the hooks file changed.
pub fn after_plugin_failure(op: Op) -> String {
    match op {
        Op::Remove => "delphi connect: Copilot's hooks file was removed, but the plugin's removal did not finish. Run `delphi connect copilot --remove` again to finish it.".into(),
        _ => "delphi connect: Copilot's hooks file is installed and runs in new Copilot sessions, but the plugin step did not finish. To finish, run `delphi connect copilot --update`; to undo the hooks file, run `delphi connect copilot --remove`.".into(),
    }
}

/// `delphi connect copilot`'s order (review t_0237): both plans are prepared before either change (the caller resolves the Copilot
/// executable and the plugin's plan first); then the hooks file's own confirmation and change; then the plugin's, with its own
/// confirmation. A hooks step that is refused stops before the plugin; a plugin step that fails after the hooks file changed says so
/// and names the command that finishes or undoes it.
pub fn sequence(op: Op, hooks: &mut dyn FnMut() -> Result<Done, Fail>, plugin: &mut dyn FnMut() -> i32, out: &mut dyn FnMut(&str), err: &mut dyn FnMut(&str)) -> i32 {
    let (code, changed) = finish(hooks(), out, err);
    if code != 0 {
        return code;
    }
    let code = plugin();
    if code != 0 && changed {
        err(&after_plugin_failure(op));
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch {
        _t: tempfile::TempDir,
        ctx: Ctx,
    }

    fn scratch(command: &str) -> Scratch {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let ctx = Ctx { copilot_home: root.join("copilot"), delphi_home: root.join("delphi"), command: command.into() };
        std::fs::create_dir_all(&ctx.copilot_home).unwrap();
        Scratch { _t: t, ctx }
    }

    /// This destination's recorded paths (the scratch roots are canonical, so the given folder is the resolved one).
    fn rec(ctx: &Ctx) -> Result<Vec<String>, String> {
        recorded(&ctx.delphi_home, &ctx.dir())
    }

    fn set_rec(ctx: &Ctx, paths: &[String]) -> Result<(), String> {
        write_record(&ctx.delphi_home, &ctx.dir(), paths)
    }

    fn whole(ctx: &Ctx) -> Record {
        read_record_file(&ctx.delphi_home).unwrap()
    }

    fn flat(r: Result<Done, Fail>) -> Result<String, String> {
        r.map(|d| d.message).map_err(|f| f.message().to_string())
    }

    /// Run `op` answering yes, and count the questions.
    fn yes(ctx: &Ctx, op: Op) -> (Result<String, String>, usize) {
        let mut asked = 0;
        let mut ask = |_: &str| {
            asked += 1;
            true
        };
        let mut nothing = || {};
        let r = run(ctx, op, false, &mut Io { may_change: Ok(()), ask: &mut ask, before_commit: &mut nothing });
        (flat(r), asked)
    }

    fn run_with(ctx: &Ctx, op: Op, ask: &mut dyn FnMut(&str) -> bool, before_commit: &mut dyn FnMut()) -> Result<Done, Fail> {
        run(ctx, op, false, &mut Io { may_change: Ok(()), ask, before_commit })
    }

    fn word(p: &str) -> String {
        host_hooks::hook_exe_word(p).unwrap()
    }

    fn bytes(p: &Path) -> Option<Vec<u8>> {
        std::fs::read(p).ok()
    }

    /// Every file under `root`, for "nothing was written" checks.
    fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let m = std::fs::symlink_metadata(&p).unwrap();
                if m.is_dir() {
                    stack.push(p);
                } else {
                    out.push((p.clone(), std::fs::read(&p).unwrap_or_default()));
                }
            }
        }
        out.sort();
        out
    }

    /// AC-H21: against a scratch `$COPILOT_HOME`, setup writes the export's exact file, naming Delphi by absolute path; a second run
    /// is a no-op; without a terminal or in an agent seat it refuses and writes nothing; `--dry-run` writes nothing.
    #[test]
    fn ac_h21_install_is_the_export_and_a_second_run_is_a_no_op() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let before = files(s._t.path());
        for refusal in [may_change(false, false), may_change(true, true), may_change(false, true)] {
            assert!(refusal.is_err());
            let mut ask = |_: &str| -> bool { panic!("no question when refused") };
            let mut nothing = || {};
            assert!(run(&s.ctx, Op::Install, false, &mut Io { may_change: refusal, ask: &mut ask, before_commit: &mut nothing }).is_err());
        }
        assert!(crate::xenia_terminal::seat_env(|k| k == "DELPHI_BRIDGE_SOCKET"), "an agent-seat variable is a seat");
        let mut ask = |_: &str| -> bool { panic!("a dry run asks nothing") };
        let mut nothing = || {};
        let dry = flat(run(&s.ctx, Op::Install, true, &mut Io { may_change: Err("no terminal".into()), ask: &mut ask, before_commit: &mut nothing })).unwrap();
        assert_eq!(files(s._t.path()), before, "refusals and the dry run wrote nothing");
        // The plan shows the operation, the path, what is there now, the command, the bytes and the reach, and what it will ask.
        let export = delphi_engine::mcp_hosts::export_files("copilot", "1.0.0").unwrap().into_iter().find(|(p, _)| p == Path::new("hooks/delphi.json")).unwrap().1;
        for part in ["operation: install".to_string(), format!("path: {}", shown(&s.ctx.target())), "there now: absent".into(), "\"$HOME/.local/bin/delphi\" mcp --hook messages --host copilot".into(), format!("writes {} bytes, sha256 {}", export.len(), sha256(export.as_bytes())), "every repository, including folders it has not trusted".into(), "[y/N]".into()] {
            assert!(dry.contains(&part), "{part:?} in {dry}");
        }
        let (r, asked) = yes(&s.ctx, Op::Install);
        assert!(r.unwrap().contains("written to"), "installed");
        assert_eq!(asked, 1);
        assert_eq!(bytes(&s.ctx.target()).unwrap(), export.as_bytes(), "byte-identical to the export");
        let v: serde_json::Value = serde_json::from_str(&export).unwrap();
        for (_, entries) in v["hooks"].as_object().unwrap() {
            let bash = entries[0]["bash"].as_str().unwrap();
            assert!(bash.starts_with("\"$HOME/") || bash.starts_with("'/"), "absolute path, never PATH: {bash}");
        }
        let (again, asked) = yes(&s.ctx, Op::Install);
        assert!(again.unwrap().contains("nothing to do") && asked == 0, "a second run is a no-op");
        assert_eq!(rec(&s.ctx).unwrap(), [host_hooks::HOOK_PROGRAM]);
        assert!(!files(s._t.path()).iter().any(|(p, _)| under_github(p)), "nothing under .github");
        // A `$COPILOT_HOME` under a `.github` folder is refused, and nothing is written there.
        let g = scratch(host_hooks::HOOK_PROGRAM);
        let gctx = Ctx { copilot_home: g.ctx.copilot_home.join("repo/.github"), delphi_home: g.ctx.delphi_home.clone(), command: g.ctx.command.clone() };
        assert!(yes(&gctx, Op::Install).0.unwrap().contains("left as it is"));
        assert!(!gctx.copilot_home.exists());
        // An executable path that is not one safe shell word is refused before any plan.
        let q = scratch("/opt/it's/delphi");
        assert!(yes(&q.ctx, Op::Install).0.unwrap_err().contains("quote"));
        assert!(!q.ctx.target().exists());
    }

    /// Review t_0238/t_0239 P0: a symbolically linked ancestor that leads into a `.github` folder is refused, whether the hooks
    /// folder exists there yet or not, and nothing is written through it.
    #[test]
    fn ac_h21_a_symlinked_ancestor_into_github_is_refused() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let root = s.ctx.copilot_home.parent().unwrap().to_path_buf();
        let gh = root.join("repo/.github");
        std::fs::create_dir_all(&gh).unwrap();
        std::os::unix::fs::symlink(&gh, root.join("link")).unwrap();
        let ctx = Ctx { copilot_home: root.join("link"), delphi_home: s.ctx.delphi_home.clone(), command: s.ctx.command.clone() };
        assert!(!under_github(&ctx.dir()), "the given path names no .github");
        for _ in 0..2 {
            assert!(matches!(&classify(&ctx, &Record::new()).found, Found::BadParent(w) if w.contains(".github")));
            for op in [Op::Install, Op::Update, Op::Remove] {
                assert!(yes(&ctx, op).0.unwrap().contains(".github"), "{op:?}");
            }
            assert!(status_line(&ctx).contains(".github"));
            // Then with the hooks folder already inside the `.github` folder.
            std::fs::create_dir_all(gh.join("hooks")).unwrap();
        }
        assert_eq!(std::fs::read_dir(gh.join("hooks")).unwrap().count(), 0, "nothing written under .github");
        assert!(!record_path(&ctx.delphi_home).exists());
    }

    /// Review item 2: an install never overwrites. A file that appears after the last check is kept, and the install reports it.
    #[test]
    fn ac_h21_install_never_overwrites_a_file_that_appears_after_the_check() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        let target = s.ctx.target();
        let mut ask = |_: &str| true;
        // The file appears after the last check (simulated by linking it in at the commit point, past `still`).
        let t = target.clone();
        let mut appear = move || std::fs::write(&t, "{\"theirs\": 1}\n").unwrap();
        let e = flat(run_with(&s.ctx, Op::Install, &mut ask, &mut appear)).unwrap_err();
        assert!(e.contains("changed between the check") || e.contains("did not overwrite"), "{e}");
        assert_eq!(bytes(&target).unwrap(), b"{\"theirs\": 1}\n", "kept");
        assert!(std::fs::read_dir(s.ctx.dir()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no temporary file left");
        // The link step itself refuses an existing name (the step the recheck cannot cover).
        let fd = open_dir(&s.ctx.dir()).unwrap();
        let (a, b) = (cstr(b"x.tmp").unwrap(), cstr(FILE.as_bytes()).unwrap());
        std::fs::write(s.ctx.dir().join("x.tmp"), "new").unwrap();
        // SAFETY: an open folder descriptor and valid names.
        let r = unsafe { libc::linkat(fd.as_raw_fd(), a.as_ptr(), fd.as_raw_fd(), b.as_ptr(), 0) };
        assert!(r != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EEXIST));
        assert_eq!(bytes(&target).unwrap(), b"{\"theirs\": 1}\n");
    }

    /// AC-H21: the question is a plain `[y/N]` under the full plan; declining, end of input or no answer changes nothing; if the
    /// file changes between the answer and the write, setup shows the new plan and asks again (at most three times) instead of acting.
    #[test]
    fn ac_h21_a_change_after_the_answer_asks_again_and_declining_changes_nothing() {
        for (line, yes) in [(Some("y\n"), true), (Some("YES\n"), true), (Some(" Yes "), true), (Some("\n"), false), (Some("n\n"), false), (Some("yep\n"), false), (Some("COPILOT HOOKS INSTALL ab12\n"), false), (None, false)] {
            assert_eq!(answer_is_yes(line), yes, "{line:?}");
        }
        assert!(QUESTION.contains("[y/N]"));
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let mut nothing = || {};
        let mut shown_plans = Vec::new();
        let mut no = |plan: &str| {
            shown_plans.push(plan.to_string());
            answer_is_yes(None)
        };
        assert!(run_with(&s.ctx, Op::Install, &mut no, &mut nothing).is_err());
        assert!(shown_plans.len() == 1 && shown_plans[0].contains("operation: install") && shown_plans[0].contains("there now: absent"), "the full plan is shown: {shown_plans:?}");
        assert!(!s.ctx.target().exists() && !record_path(&s.ctx.delphi_home).exists(), "end of input wrote nothing");
        let old = word("/opt/old/delphi");
        // An older rendering is there; while the operator answers the update, it is swapped for a file that is not Delphi's.
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        std::fs::write(s.ctx.target(), rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        set_rec(&s.ctx, &["/opt/old/delphi".into()]).unwrap();
        let target = s.ctx.target();
        let mut n = 0;
        let mut ask = |_: &str| {
            n += 1;
            std::fs::write(&target, "{\"mine\": true}\n").unwrap();
            true
        };
        assert!(flat(run_with(&s.ctx, Op::Update, &mut ask, &mut nothing)).unwrap().contains("left as it is"), "the changed file is left, not overwritten");
        assert_eq!(n, 1);
        assert_eq!(bytes(&s.ctx.target()).unwrap(), b"{\"mine\": true}\n");
        // A change that still needs a write: the new plan is shown and asked again; the yes to the old plan does not carry over.
        std::fs::write(s.ctx.target(), host_hooks::copilot_hooks_json_with(&old)).unwrap();
        let mut plans: Vec<String> = Vec::new();
        let mut ask2 = |plan: &str| {
            plans.push(plan.to_string());
            if plans.len() == 1 {
                std::fs::remove_file(&target).unwrap();
            }
            true
        };
        assert!(flat(run_with(&s.ctx, Op::Update, &mut ask2, &mut nothing)).unwrap().contains("written to"));
        assert_eq!(plans.len(), 2, "asked again");
        assert!(plans[0].contains("an older one") && plans[1].contains("there now: absent"), "{plans:?}");
        // A declined second question changes nothing (the old path is recorded again, so its rendering is Delphi's).
        set_rec(&s.ctx, &["/opt/old/delphi".into()]).unwrap();
        std::fs::write(s.ctx.target(), host_hooks::copilot_hooks_json_with(&old)).unwrap();
        let mut k = 0;
        let mut ask3 = |_: &str| {
            k += 1;
            if k == 1 {
                std::fs::remove_file(&target).unwrap();
                true
            } else {
                false
            }
        };
        assert!(run_with(&s.ctx, Op::Update, &mut ask3, &mut nothing).is_err());
        assert!(!target.exists(), "nothing written after the declined second question");
        // A file that keeps changing is asked at most three times, then nothing is changed.
        std::fs::write(&target, host_hooks::copilot_hooks_json_with(&old)).unwrap();
        let mut asked = 0;
        let mut flip = |_: &str| {
            asked += 1;
            if target.exists() {
                std::fs::remove_file(&target).unwrap();
            } else {
                std::fs::write(&target, host_hooks::copilot_hooks_json_with(&old)).unwrap();
            }
            true
        };
        let e = flat(run_with(&s.ctx, Op::Update, &mut flip, &mut nothing)).unwrap_err();
        assert!(e.contains("kept changing") && asked == 3, "{e} after {asked}");
    }

    /// Review item 3: the plan is bound to the exact prior bytes. Two different older renderings show different hashes, and a swap of
    /// one for the other while the operator answers is shown and asked again, although both are "an older rendering".
    #[test]
    fn ac_h21_two_different_older_renderings_look_different_and_a_swap_asks_again() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        set_rec(&s.ctx, &["/opt/a/delphi".into(), "/opt/b/delphi".into()]).unwrap();
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        let (a, b) = (host_hooks::copilot_hooks_json_with(&word("/opt/a/delphi")), host_hooks::copilot_hooks_json_with(&word("/opt/b/delphi")));
        let target = s.ctx.target();
        std::fs::write(&target, &a).unwrap();
        let sa = classify(&s.ctx, &whole(&s.ctx));
        std::fs::write(&target, &b).unwrap();
        let sb = classify(&s.ctx, &whole(&s.ctx));
        assert!(matches!((&sa.found, &sb.found), (Found::Stale(x), Found::Stale(y)) if x != y));
        let (pa, pb) = (plan(&s.ctx, Op::Update, &sa).unwrap(), plan(&s.ctx, Op::Update, &sb).unwrap());
        assert_ne!(pa, pb, "the plans differ by the hash of what is found");
        std::fs::write(&target, &a).unwrap();
        let mut plans: Vec<String> = Vec::new();
        let mut ask = |plan: &str| {
            plans.push(plan.to_string());
            if plans.len() == 1 {
                std::fs::write(&target, &b).unwrap();
            }
            true
        };
        let mut nothing = || {};
        assert!(flat(run_with(&s.ctx, Op::Update, &mut ask, &mut nothing)).unwrap().contains("written to"));
        assert_eq!(plans, [pa, pb], "asked again with the new bytes' plan");
    }

    /// AC-H21: a file rendered with a non-default executable path is recognized on `--update` and `--remove`, also after an update
    /// interrupted between the record and the file write; `--update` replaces an older shipped rendering.
    #[test]
    fn ac_h21_a_custom_path_is_recognized_also_after_an_interrupted_update() {
        let old = scratch("/opt/custom/bin/delphi");
        assert!(yes(&old.ctx, Op::Install).0.unwrap().contains("written to"));
        assert!(bytes(&old.ctx.target()).unwrap().windows(25).any(|w| w == b"'/opt/custom/bin/delphi' "), "one quoted shell word");
        // The resolved path changes; the update is interrupted after the record gained the new path, before the file was written.
        let new = Ctx { copilot_home: old.ctx.copilot_home.clone(), delphi_home: old.ctx.delphi_home.clone(), command: host_hooks::HOOK_PROGRAM.into() };
        let mut paths = rec(&new).unwrap();
        paths.push(new.command.clone());
        set_rec(&new, &paths).unwrap();
        assert!(matches!(classify(&new, &whole(&new)).found, Found::Stale(_)), "the old rendering is still Delphi's");
        assert!(yes(&new, Op::Update).0.unwrap().contains("written to"));
        assert!(matches!(classify(&new, &Record::new()).found, Found::Current(_)));
        assert_eq!(rec(&new).unwrap(), [host_hooks::HOOK_PROGRAM], "the old path is dropped only after the write");
        // Interrupted after the write, before the old path was dropped: the file is current, and `--remove` recognizes it.
        set_rec(&new, &["/opt/custom/bin/delphi".into(), host_hooks::HOOK_PROGRAM.into()]).unwrap();
        assert!(yes(&new, Op::Remove).0.unwrap().contains("removed"));
        assert!(!new.target().exists() && !record_path(&new.delphi_home).exists());
        // A custom rendering from a record, removed under the default path: still Delphi's.
        assert!(yes(&old.ctx, Op::Install).0.unwrap().contains("written to"));
        assert!(yes(&new, Op::Remove).0.unwrap().contains("removed"));
        // Spec 148's three-event rendering is an older shipped one: install reports it, update replaces it.
        std::fs::write(new.target(), rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        assert!(yes(&new, Op::Install).0.unwrap().contains("--update"));
        assert!(status_line(&new).starts_with("stale"));
        assert!(yes(&new, Op::Update).0.unwrap().contains("written to"));
        assert!(status_line(&new).starts_with("current"));
    }

    /// Review item 4: a missing record is empty; an unreadable or invalid one is refused and reported, never overwritten, and the
    /// file is left as it is. A cleanup that fails after the file changed is a partial outcome (non-zero) saying what is live.
    #[test]
    fn ac_h21_a_bad_record_is_refused_and_a_failed_cleanup_is_partial() {
        use std::os::unix::fs::PermissionsExt;
        let s = scratch(host_hooks::HOOK_PROGRAM);
        assert_eq!(rec(&s.ctx).unwrap(), Vec::<String>::new(), "missing is empty");
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        std::fs::write(s.ctx.target(), rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        let rp = record_path(&s.ctx.delphi_home);
        std::fs::create_dir_all(rp.parent().unwrap()).unwrap();
        for bad in ["not json", "{\"schema\": 2, \"paths\": []}", "{\"schema\": 1, \"paths\": [3]}", "{\"schema\": 1}"] {
            std::fs::write(&rp, bad).unwrap();
            for op in [Op::Install, Op::Update, Op::Remove] {
                let e = yes(&s.ctx, op).0.unwrap_err();
                assert!(e.contains("not valid"), "{bad}: {e}");
            }
            assert_eq!(std::fs::read_to_string(&rp).unwrap(), bad, "never overwritten");
            assert!(status_line(&s.ctx).starts_with("unknown"));
        }
        assert_eq!(bytes(&s.ctx.target()).unwrap(), rendered_148(host_hooks::HOOK_PROGRAM).as_bytes(), "the file is left as it is");
        std::fs::remove_file(&rp).unwrap();
        // The cleanup after the write fails (the record's folder turns read-only at the commit point): partial, exit 1.
        let dir = rp.parent().unwrap().to_path_buf();
        let d = dir.clone();
        let mut lock = move || std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).unwrap();
        let mut ask = |_: &str| true;
        let r = run_with(&s.ctx, Op::Update, &mut ask, &mut lock);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let f = r.unwrap_err();
        assert!(matches!(f, Fail::Partial(_)) && f.code() == 1, "{f:?}");
        assert!(f.message().contains("is written and runs in new Copilot sessions"), "{}", f.message());
        assert!(matches!(classify(&s.ctx, &Record::new()).found, Found::Current(_)), "the new file is live");
        assert_eq!(rec(&s.ctx).unwrap(), [host_hooks::HOOK_PROGRAM], "the record kept its entries");
    }

    /// Review t_0240 item 2: the record is opened without following a link and without blocking, and must be a regular file: a FIFO
    /// or a symbolic link gives a diagnostic at once (no hang) and nothing is written. A record that breaks at the final check is an
    /// error, not an empty record, and the staged temporary file is removed.
    #[test]
    fn ac_h21_the_record_is_never_read_through_a_fifo_or_a_link_and_a_broken_one_stops_the_commit() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let rp = record_path(&s.ctx.delphi_home);
        std::fs::create_dir_all(rp.parent().unwrap()).unwrap();
        let c = cstr(rp.as_os_str().as_bytes()).unwrap();
        // SAFETY: a valid path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let t = std::time::Instant::now();
        let e = yes(&s.ctx, Op::Install).0.unwrap_err();
        assert!(e.contains("is not a regular file") && t.elapsed() < std::time::Duration::from_secs(5), "{e}");
        std::fs::remove_file(&rp).unwrap();
        let other = rp.with_extension("other");
        std::fs::write(&other, "{\"schema\": 2, \"destinations\": {}}").unwrap();
        std::os::unix::fs::symlink(&other, &rp).unwrap();
        assert!(yes(&s.ctx, Op::Install).0.unwrap_err().contains("is a symbolic link"));
        assert!(!s.ctx.target().exists());
        std::fs::remove_file(&rp).unwrap();
        // The record breaks between staging and the commit: refused, the temporary file gone, nothing installed.
        let r = rp.clone();
        let mut garble = move || std::fs::write(&r, "garbage").unwrap();
        let mut ask = |_: &str| true;
        let e = flat(run_with(&s.ctx, Op::Install, &mut ask, &mut garble)).unwrap_err();
        assert!(e.contains("not valid"), "{e}");
        assert!(!s.ctx.target().exists());
        assert!(std::fs::read_dir(s.ctx.dir()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no temporary file left");
        assert_eq!(std::fs::read_to_string(&rp).unwrap(), "garbage", "never overwritten");
    }

    /// Review t_0240 item 3: ownership is kept per destination. Two `COPILOT_HOME`s carry a custom path; an update in one to a new
    /// path drops the old path for that home only, so the other home's file is still Delphi's and can still be updated or removed.
    #[test]
    fn ac_h21_ownership_is_per_destination_across_a_path_change() {
        let s = scratch("/opt/one/delphi");
        let root = s.ctx.copilot_home.parent().unwrap().to_path_buf();
        let a = Ctx { copilot_home: root.join("home-a"), delphi_home: s.ctx.delphi_home.clone(), command: "/opt/one/delphi".into() };
        let b = Ctx { copilot_home: root.join("home-b"), delphi_home: s.ctx.delphi_home.clone(), command: "/opt/one/delphi".into() };
        for c in [&a, &b] {
            std::fs::create_dir_all(&c.copilot_home).unwrap();
            assert!(yes(c, Op::Install).0.unwrap().contains("written to"));
        }
        let a2 = Ctx { command: "/opt/two/delphi".into(), ..a };
        let b2 = Ctx { command: "/opt/two/delphi".into(), ..b };
        assert!(yes(&a2, Op::Update).0.unwrap().contains("written to"));
        assert_eq!(rec(&a2).unwrap(), ["/opt/two/delphi"]);
        assert_eq!(rec(&b2).unwrap(), ["/opt/one/delphi"], "the other home keeps its path");
        assert!(matches!(classify(&b2, &whole(&b2)).found, Found::Stale(_)), "the other home's file is still Delphi's");
        assert!(yes(&b2, Op::Update).0.unwrap().contains("written to"));
        assert!(yes(&b2, Op::Remove).0.unwrap().contains("removed"));
        assert!(rec(&b2).unwrap().is_empty() && rec(&a2).unwrap() == ["/opt/two/delphi"]);
    }

    /// Review t_0240 item 4: the held folder's (device, inode) is compared with a fresh resolution before staging and before the
    /// commit; a folder swapped for another at the same path is refused and nothing is written into either.
    #[test]
    fn ac_h21_a_swapped_hooks_folder_is_refused() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        let (dir, aside) = (s.ctx.dir(), s.ctx.copilot_home.join("hooks-aside"));
        let (d, x) = (dir.clone(), aside.clone());
        let mut swap = move || {
            std::fs::rename(&d, &x).unwrap();
            std::fs::create_dir(&d).unwrap();
        };
        let mut ask = |_: &str| true;
        let e = flat(run_with(&s.ctx, Op::Install, &mut ask, &mut swap)).unwrap_err();
        assert!(e.contains("no longer the folder setup checked"), "{e}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing in the new folder");
        assert_eq!(std::fs::read_dir(&aside).unwrap().count(), 0, "the staged file was removed from the held folder");
    }

    /// Review t_0240 item 5: a filesystem without hard links is refused plainly; setup never falls back to an overwriting rename.
    #[test]
    fn ac_h21_no_hard_links_is_refused_without_a_rename() {
        for e in [libc::EPERM, libc::ENOTSUP, libc::EOPNOTSUPP, libc::EXDEV] {
            let m = link_refusal("\"/x/delphi.json\"", Some(e));
            assert!(m.contains("will not fall back to a rename") && m.contains("nothing was installed"), "{e}: {m}");
        }
        assert!(link_refusal("t", Some(libc::EEXIST)).contains("did not overwrite"));
        assert!(link_refusal("t", Some(libc::EIO)).starts_with("t: "));
    }

    /// Review item 5: the plan escapes control characters and newlines in the path and delimits it; the snapshot keeps the real path.
    #[test]
    fn ac_h21_the_plan_escapes_the_path() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let root = s.ctx.copilot_home.parent().unwrap().to_path_buf();
        let odd = root.join("co\npilot\u{1b}[2J");
        std::fs::create_dir_all(&odd).unwrap();
        let ctx = Ctx { copilot_home: odd.clone(), delphi_home: s.ctx.delphi_home.clone(), command: s.ctx.command.clone() };
        let snap = classify(&ctx, &Record::new());
        assert_eq!(snap.dir, odd.join("hooks"), "the real path");
        let p = plan(&ctx, Op::Install, &snap).unwrap();
        let line = p.lines().find(|l| l.starts_with("  path: ")).unwrap();
        assert!(line.contains("co\\npilot\\u{1b}[2J") && line.ends_with("delphi.json\""), "{line}");
        assert!(!p.contains('\u{1b}') && p.lines().count() == 8, "{p:?}");
        assert!(yes(&ctx, Op::Install).0.unwrap().contains("written to"));
        assert!(odd.join("hooks").join(FILE).exists());
    }

    /// AC-H21: `--update` and `--remove` leave a changed file, an unrelated file, a symbolic link and a directory in place and report
    /// them, and a redirected (symbolically linked) hooks folder is refused.
    #[test]
    fn ac_h21_what_is_not_delphis_is_left_and_reported() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        let mut changed = host_hooks::copilot_hooks_json().into_bytes();
        changed.extend_from_slice(b" ");
        type Make = Box<dyn Fn(&Path)>;
        let cases: Vec<(&str, Make)> = vec![
            ("changed", Box::new(move |p: &Path| std::fs::write(p, &changed).unwrap())),
            ("unrelated", Box::new(|p: &Path| std::fs::write(p, "{\"hooks\": {}}").unwrap())),
            ("link", Box::new(|p: &Path| std::os::unix::fs::symlink("/etc/hosts", p).unwrap())),
            ("dir", Box::new(|p: &Path| std::fs::create_dir(p).unwrap())),
        ];
        let target = s.ctx.target();
        for (name, make) in &cases {
            make(&target);
            let before = files(s._t.path());
            let link = std::fs::read_link(&target).ok();
            for op in [Op::Update, Op::Remove, Op::Install] {
                let (r, asked) = yes(&s.ctx, op);
                assert!(r.unwrap().contains("left as it is"), "{name} {op:?}");
                assert_eq!(asked, 0, "{name}: nothing to confirm");
            }
            assert_eq!(files(s._t.path()), before, "{name} left in place");
            assert_eq!(std::fs::read_link(&target).ok(), link);
            assert!(status_line(&s.ctx).contains(if *name == "changed" || *name == "unrelated" { "changed, not Delphi's" } else { "not changeable" }), "{name}");
            if std::fs::symlink_metadata(&target).unwrap().is_dir() {
                std::fs::remove_dir(&target).unwrap();
            } else {
                std::fs::remove_file(&target).unwrap();
            }
        }
        // A redirected hooks folder: refused, and nothing is written through it.
        let r = scratch(host_hooks::HOOK_PROGRAM);
        let elsewhere = r._t.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, r.ctx.dir()).unwrap();
        assert!(matches!(classify(&r.ctx, &Record::new()).found, Found::BadParent(_)));
        for op in [Op::Install, Op::Update, Op::Remove] {
            assert!(yes(&r.ctx, op).0.unwrap().contains("symbolic link"));
        }
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
    }

    /// AC-H21: a file replaced between the last check and the rename or unlink is left alone, with a report.
    #[test]
    fn ac_h21_a_file_replaced_before_the_rename_or_unlink_is_left_alone() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let target = s.ctx.target();
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        std::fs::write(&target, rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        for op in [Op::Update, Op::Remove] {
            let mut ask = |_: &str| true;
            let t = target.clone();
            let mut swap = move || std::fs::write(&t, "{\"theirs\": 1}\n").unwrap();
            let e = flat(run_with(&s.ctx, op, &mut ask, &mut swap)).unwrap_err();
            assert!(e.contains("changed between the check"), "{op:?}: {e}");
            assert_eq!(bytes(&target).unwrap(), b"{\"theirs\": 1}\n", "{op:?}: left alone");
            assert!(std::fs::read_dir(s.ctx.dir()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no temporary file left");
            std::fs::write(&target, rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        }
    }

    /// Co-equal hosts: with the plugin already present and the hooks file missing, a plain `delphi connect copilot` still plans and
    /// installs the file (the hooks step first), reports the plugin as present, and exits 0.
    #[test]
    fn ac_h21_plugin_present_and_hooks_missing_a_plain_connect_installs_the_file() {
        use crate::connect_cmd::copilot_plugin_present as present;
        use delphi_engine::mcp_check::State;
        assert!(present("copilot", State::Configured, false, false), "installed, enabled and current: present");
        for st in [State::Stale, State::Incompatible, State::Missing, State::Unknown, State::Unverified] {
            assert!(!present("copilot", st, false, false), "{st:?}: not present, so the old refusal (or a normal install) stands");
        }
        assert!(!present("copilot", State::Configured, false, true) && !present("copilot", State::Configured, true, false));
        assert!(!present("claude-code", State::Configured, false, false), "other hosts keep their refusal");
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let (mut out, mut plans) = (Vec::<String>::new(), Vec::<String>::new());
        let order = std::cell::RefCell::new(Vec::new());
        let mut ask = |plan: &str| {
            plans.push(plan.to_string());
            true
        };
        let mut nothing = || {};
        let code = sequence(Op::Install, &mut || {
            order.borrow_mut().push("hooks");
            run_with(&s.ctx, Op::Install, &mut ask, &mut nothing)
        }, &mut || {
            order.borrow_mut().push("plugin");
            0
        }, &mut |l: &str| out.push(l.into()), &mut |_: &str| {});
        assert_eq!(code, 0);
        assert_eq!(*order.borrow(), ["hooks", "plugin"]);
        assert!(plans.len() == 1 && plans[0].contains("operation: install") && plans[0].contains("there now: absent"), "{plans:?}");
        assert_eq!(bytes(&s.ctx.target()).unwrap(), host_hooks::copilot_hooks_json().as_bytes());
        assert!(out.iter().any(|l| l.contains("written to")), "{out:?}");
    }

    /// Review t_0237: the order of `delphi connect copilot`. A refused hooks step stops before the plugin; a plugin step that fails
    /// after the hooks file changed says so plainly and names the commands that finish or undo it; nothing extra when nothing changed.
    #[test]
    fn ac_h21_plugin_failure_after_a_hooks_change_says_how_to_finish() {
        let s = scratch(host_hooks::HOOK_PROGRAM);
        let (mut out, mut err) = (Vec::<String>::new(), Vec::<String>::new());
        let mut plugin_ran = false;
        let mut ask = |_: &str| true;
        let mut nothing = || {};
        let code = sequence(Op::Install, &mut || run_with(&s.ctx, Op::Install, &mut ask, &mut nothing), &mut || {
            plugin_ran = true;
            1
        }, &mut |l: &str| out.push(l.into()), &mut |l: &str| err.push(l.into()));
        assert_eq!(code, 1);
        assert!(plugin_ran && s.ctx.target().exists());
        assert!(out.iter().any(|l| l.contains("written to")), "{out:?}");
        assert!(err.iter().any(|l| l.contains("plugin step did not finish") && l.contains("delphi connect copilot --update") && l.contains("delphi connect copilot --remove")), "{err:?}");
        // A refused hooks step: the plugin step never runs.
        let mut ran = false;
        let mut err2 = Vec::<String>::new();
        let code = sequence(Op::Install, &mut || Err(Fail::Refused("not confirmed".into())), &mut || {
            ran = true;
            0
        }, &mut |_: &str| {}, &mut |l: &str| err2.push(l.into()));
        assert!(code == 2 && !ran && err2.len() == 1, "{err2:?}");
        // Nothing changed (already current), plugin fails: no hooks notice.
        let mut err3 = Vec::<String>::new();
        let code = sequence(Op::Install, &mut || run_with(&s.ctx, Op::Install, &mut |_: &str| true, &mut || {}), &mut || 1, &mut |_: &str| {}, &mut |l: &str| err3.push(l.into()));
        assert!(code == 1 && err3.is_empty(), "{err3:?}");
        // A removal whose plugin step fails names the command that finishes it.
        let mut err4 = Vec::<String>::new();
        sequence(Op::Remove, &mut || run_with(&s.ctx, Op::Remove, &mut |_: &str| true, &mut || {}), &mut || 2, &mut |_: &str| {}, &mut |l: &str| err4.push(l.into()));
        assert!(err4.iter().any(|l| l.contains("was removed") && l.contains("delphi connect copilot --remove")), "{err4:?}");
    }
}
