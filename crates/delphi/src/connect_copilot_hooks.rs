//! `specs/001` §6H.19 item 1 (erratum 001-A9-E3): Copilot CLI's own hooks file, which `delphi connect copilot` installs at
//! `$COPILOT_HOME/hooks/delphi.json` (default `~/.copilot/hooks/delphi.json`), byte-identical to `delphi plugin export --host copilot`.
//!
//! - **Consent.** Only the operator's own `delphi connect copilot` (`--update`, `--remove`) changes the file. It refuses without an
//!   interactive terminal and inside an agent seat, and its confirmation is bound to the exact change: the operation, the path, what is
//!   there now, the hook command and the file's reach. If any of those differ when setup acts, it asks again. `--dry-run` shows the
//!   same and writes nothing.
//! - **Ownership.** The file's only variable part is the executable path. The paths setup rendered are recorded in Delphi's home
//!   (`operator/copilot-hooks.json`). A file counts as Delphi's only if its bytes equal a shipped template rendered with a recorded
//!   path or the current one. A path change adds the new path to the record first, then writes the file, then drops the old path, so
//!   an interruption leaves every path the file could carry in the record.
//! - **Safety.** Only a regular file (or no file) whose parent is `$COPILOT_HOME/hooks`, itself not a symbolic link, is changed.
//!   Anything else is reported and left. Writes go through a temporary file in the same folder and a rename. Just before the rename
//!   or the unlink, type, parent and bytes are checked again. Nothing under a `.github` folder is ever written.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use delphi_engine::host_hooks;
use sha2::{Digest, Sha256};

/// The record of the paths setup rendered, under `$DELPHI_HOME/operator/`.
const RECORD: &str = "copilot-hooks.json";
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

/// What is at the target path now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Absent,
    /// Delphi's rendering for the current executable path.
    Current,
    /// A shipped rendering with a recorded path, or an older shipped template.
    Stale,
    /// A regular file that is not Delphi's: its sha256.
    Changed(String),
    /// A symbolic link, a directory, or another kind of entry.
    NotRegular(&'static str),
    /// The hooks folder is a symbolic link, not a folder, or under `.github`.
    BadParent(String),
}

impl Found {
    fn describe(&self) -> String {
        match self {
            Found::Absent => "absent".into(),
            Found::Current => "Delphi's rendering, current".into(),
            Found::Stale => "Delphi's rendering, an older one".into(),
            Found::Changed(h) => format!("a file that is not Delphi's (sha256 {h})"),
            Found::NotRegular(k) => format!("{k}, not a regular file"),
            Found::BadParent(why) => why.clone(),
        }
    }
}

/// Where the file goes and which executable its commands name.
pub struct Ctx {
    pub copilot_home: PathBuf,
    pub delphi_home: PathBuf,
    /// The executable as the hook commands name it: an absolute path, or `"$HOME/.local/bin/delphi"` as the export writes it.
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

    pub fn target(&self) -> PathBuf {
        self.dir().join("delphi.json")
    }

    fn rendered(&self) -> String {
        host_hooks::copilot_hooks_json_with(&self.command)
    }

    /// The command lines the file runs, one per hook.
    fn hook_commands(&self) -> String {
        host_hooks::COPILOT_EVENTS.iter().map(|(_, ours)| format!("{} mcp --hook {ours} --host copilot", self.command)).collect::<Vec<_>>().join("; ")
    }
}

/// Copilot's own folder: `COPILOT_HOME` when it is absolute, else `~/.copilot` (`copilot help hooks`).
pub fn copilot_home(home: &Path, var: Option<&str>) -> PathBuf {
    var.filter(|v| Path::new(v).is_absolute()).map(PathBuf::from).unwrap_or_else(|| home.join(".copilot"))
}

/// The rendering spec 148 S3 shipped in the Copilot export (three events, `--host copilot`): an older shipped template.
fn rendered_148(command: &str) -> String {
    let hooks: serde_json::Map<String, serde_json::Value> = [("sessionStart", "session-start"), ("userPromptSubmitted", "prompt"), ("sessionEnd", "session-end")]
        .iter()
        .map(|(host_event, ours)| (host_event.to_string(), serde_json::json!([{"type": "command", "bash": format!("{command} mcp --hook {ours} --host copilot"), "timeoutSec": 10}])))
        .collect();
    let mut s = serde_json::to_string_pretty(&serde_json::json!({"version": 1, "hooks": hooks})).unwrap_or_default();
    s.push('\n');
    s
}

fn record_path(delphi_home: &Path) -> PathBuf {
    delphi_home.join("operator").join(RECORD)
}

/// The executable paths setup has rendered into the file, oldest first. A missing or unreadable record is empty.
fn recorded(delphi_home: &Path) -> Vec<String> {
    let Ok(f) = std::fs::File::open(record_path(delphi_home)) else { return Vec::new() };
    let mut text = String::new();
    if f.take(MAX_FILE).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["paths"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect())).unwrap_or_default()
}

/// Write the record whole, through a temporary file and a rename; an empty list removes it.
fn write_record(delphi_home: &Path, paths: &[String]) -> Result<(), String> {
    let path = record_path(delphi_home);
    if paths.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        };
    }
    let dir = path.parent().unwrap_or(delphi_home);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let body = serde_json::json!({"schema": 1, "paths": paths}).to_string();
    let tmp = write_temp(dir, RECORD, body.as_bytes(), 0o600)?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// A new file next to `name` in `dir`, created exclusively, holding `bytes`.
fn write_temp(dir: &Path, name: &str, bytes: &[u8], mode: u32) -> Result<PathBuf, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let tmp = dir.join(format!(".{name}.{}.{nanos}.tmp", std::process::id()));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", tmp.display()));
    }
    Ok(tmp)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// What is at the target now, by type, parent and bytes.
pub fn classify(ctx: &Ctx) -> Found {
    let dir = ctx.dir();
    if dir.components().any(|c| c.as_os_str() == ".github") {
        return Found::BadParent(format!("{} lies under a .github folder, which setup never writes", dir.display()));
    }
    match std::fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Found::Absent,
        Err(e) => return Found::BadParent(format!("{}: {e}", dir.display())),
        Ok(m) if m.file_type().is_symlink() => return Found::BadParent(format!("{} is a symbolic link", dir.display())),
        Ok(m) if !m.is_dir() => return Found::BadParent(format!("{} is not a folder", dir.display())),
        Ok(_) => {}
    }
    let target = ctx.target();
    let meta = match std::fs::symlink_metadata(&target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Found::Absent,
        Err(_) => return Found::NotRegular("an entry that cannot be read"),
        Ok(m) => m,
    };
    if meta.file_type().is_symlink() {
        return Found::NotRegular("a symbolic link");
    }
    if meta.is_dir() {
        return Found::NotRegular("a directory");
    }
    if !meta.is_file() {
        return Found::NotRegular("a special file");
    }
    let mut bytes = Vec::new();
    match std::fs::File::open(&target) {
        Ok(f) => {
            if f.take(MAX_FILE + 1).read_to_end(&mut bytes).is_err() {
                return Found::NotRegular("an entry that cannot be read");
            }
        }
        Err(_) => return Found::NotRegular("an entry that cannot be read"),
    }
    if bytes == ctx.rendered().as_bytes() {
        return Found::Current;
    }
    let mut paths = recorded(&ctx.delphi_home);
    paths.push(ctx.command.clone());
    if paths.iter().any(|p| bytes == host_hooks::copilot_hooks_json_with(p).as_bytes() || bytes == rendered_148(p).as_bytes()) {
        return Found::Stale;
    }
    Found::Changed(sha256(&bytes))
}

/// What `--status` and `delphi mcp --check copilot` say about the file.
pub fn status_line(ctx: &Ctx) -> String {
    let path = ctx.target().display().to_string();
    match classify(ctx) {
        Found::Absent => format!("missing ({path}); `delphi connect copilot` installs it"),
        Found::Current => format!("current ({path})"),
        Found::Stale => format!("stale, an older shipped rendering ({path}); `delphi connect copilot --update` replaces it"),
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
        (Op::Install | Op::Update, Found::Absent) | (Op::Update, Found::Stale) => Act::Write,
        (Op::Remove, Found::Current | Found::Stale) => Act::Unlink,
        (Op::Install | Op::Update, Found::Current) => Act::Report("current; nothing to do".into()),
        (Op::Install, Found::Stale) => Act::Report("an older shipped rendering is there; `delphi connect copilot --update` replaces it".into()),
        (Op::Remove, Found::Absent) => Act::Report("absent; nothing to remove".into()),
        (_, f) => Act::Report(format!("left as it is: {}", f.describe())),
    }
}

/// The change, as the confirmation shows it: operation, path, what is there now, the hook command and the file's reach.
pub fn plan(ctx: &Ctx, op: Op, found: &Found) -> String {
    format!(
        "Copilot's own hooks file (specs/001 §6H.19)\n  operation: {}\n  path: {}\n  there now: {}\n  the hook command: {}\n  reach: Copilot runs this file in every repository, including folders it has not trusted\n  takes effect in new Copilot sessions only\n",
        op.name(),
        ctx.target().display(),
        found.describe(),
        ctx.hook_commands()
    )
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

/// What a run talks to: whether it may change anything, the question, and a point just before the rename or unlink (tests race it).
pub struct Io<'a> {
    pub may_change: Result<(), String>,
    /// Shows the plan and asks [`QUESTION`]: true only on a yes.
    pub ask: &'a mut dyn FnMut(&str) -> bool,
    pub before_commit: &'a mut dyn FnMut(),
}

/// One run of the step for `op`. `Ok` is the report (a change made, nothing to do, or something left alone); `Err` changed nothing.
pub fn run(ctx: &Ctx, op: Op, dry: bool, io: &mut Io) -> Result<String, String> {
    let mut found = classify(ctx);
    if let Act::Report(m) = act(op, &found) {
        return Ok(format!("copilot: hooks file: {m}"));
    }
    let mut text = plan(ctx, op, &found);
    if dry {
        return Ok(format!("{text}`{}` will show this plan and ask `{}` for exactly this change", op.command(), QUESTION.trim_end()));
    }
    io.may_change.clone()?;
    let mut confirmed = false;
    for _ in 0..3 {
        if !(io.ask)(&text) {
            return Err("not confirmed; Copilot's hooks file was not changed".into());
        }
        // The answer holds for that change only: if anything shown differs now, ask again.
        let now = classify(ctx);
        let again = plan(ctx, op, &now);
        if again == text {
            confirmed = true;
            break;
        }
        if let Act::Report(m) = act(op, &now) {
            return Ok(format!("copilot: hooks file: changed while you answered; {m}"));
        }
        println!("Copilot's hooks file changed while you answered; asking again for the change as it is now.");
        found = now;
        text = again;
    }
    if !confirmed {
        return Err("Copilot's hooks file kept changing while setup asked; nothing was changed".into());
    }
    apply(ctx, op, &found, io.before_commit)
}

fn apply(ctx: &Ctx, op: Op, found: &Found, before_commit: &mut dyn FnMut()) -> Result<String, String> {
    let target = ctx.target();
    let moved = |what: &str| format!("{} changed between the check and the {what}; setup left it as it is", target.display());
    match act(op, found) {
        Act::Report(m) => Ok(format!("copilot: hooks file: {m}")),
        Act::Write => {
            // 1. The new path joins the record (the old ones stay), so an interruption from here on leaves the file recognizable.
            let mut paths = recorded(&ctx.delphi_home);
            if !paths.contains(&ctx.command) {
                paths.push(ctx.command.clone());
                write_record(&ctx.delphi_home, &paths)?;
            }
            let dir = ctx.dir();
            if *found == Found::Absent && std::fs::symlink_metadata(&dir).is_err() {
                std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            // 2. The file, through a temporary file in the same folder and a rename, after a last check.
            let tmp = write_temp(&dir, "delphi.json", ctx.rendered().as_bytes(), 0o644)?;
            before_commit();
            if classify(ctx) != *found {
                let _ = std::fs::remove_file(&tmp);
                return Err(moved("write"));
            }
            if let Err(e) = std::fs::rename(&tmp, &target) {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("{}: {e}", target.display()));
            }
            // 3. Only now the old paths go.
            write_record(&ctx.delphi_home, std::slice::from_ref(&ctx.command))?;
            Ok(format!("copilot: hooks file: written to {} ({}); it takes effect in new Copilot sessions only", target.display(), op.name()))
        }
        Act::Unlink => {
            before_commit();
            if classify(ctx) != *found {
                return Err(moved("removal"));
            }
            std::fs::remove_file(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            write_record(&ctx.delphi_home, &[])?;
            Ok(format!("copilot: hooks file: removed {}; new Copilot sessions no longer run it", target.display()))
        }
    }
}

/// `delphi connect copilot`'s step for the file, at the operator's terminal. 0 when done, nothing to do or left alone; 2 when
/// refused or not confirmed (nothing changed).
pub fn connect_step(op: Op, dry: bool, home: &Path) -> i32 {
    let ctx = Ctx::now(home);
    // SAFETY: isatty has no preconditions.
    let terminal = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    let mut ask = |plan: &str| ask_tty(plan);
    let mut nothing = || {};
    let mut io = Io { may_change: may_change(terminal, crate::xenia_terminal::inside_an_agent_seat()), ask: &mut ask, before_commit: &mut nothing };
    match run(&ctx, op, dry, &mut io) {
        Ok(m) => {
            for l in m.lines() {
                println!("{}", crate::connect_cmd::sanitize(l));
            }
            0
        }
        Err(e) => {
            eprintln!("delphi connect: {}", crate::connect_cmd::sanitize(&e));
            2
        }
    }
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

    /// Run `op` answering yes, and count the questions.
    fn yes(ctx: &Ctx, op: Op) -> (Result<String, String>, usize) {
        let mut asked = 0;
        let mut ask = |_: &str| {
            asked += 1;
            true
        };
        let mut nothing = || {};
        let r = run(ctx, op, false, &mut Io { may_change: Ok(()), ask: &mut ask, before_commit: &mut nothing });
        (r, asked)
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
        let dry = run(&s.ctx, Op::Install, true, &mut Io { may_change: Err("no terminal".into()), ask: &mut ask, before_commit: &mut nothing }).unwrap();
        assert_eq!(files(s._t.path()), before, "refusals and the dry run wrote nothing");
        // The plan shows the operation, the path, what is there now, the command and the reach, and says what it will ask.
        for part in ["operation: install", &format!("path: {}", s.ctx.target().display()), "there now: absent", "mcp --hook messages --host copilot", "every repository, including folders it has not trusted", "[y/N]"] {
            assert!(dry.contains(part), "{part:?} in {dry}");
        }
        let (r, asked) = yes(&s.ctx, Op::Install);
        assert!(r.unwrap().contains("written to"), "installed");
        assert_eq!(asked, 1);
        let export = delphi_engine::mcp_hosts::export_files("copilot", "1.0.0").unwrap().into_iter().find(|(p, _)| p == Path::new("hooks/delphi.json")).unwrap().1;
        assert_eq!(bytes(&s.ctx.target()).unwrap(), export.as_bytes(), "byte-identical to the export");
        let v: serde_json::Value = serde_json::from_str(&export).unwrap();
        for (_, entries) in v["hooks"].as_object().unwrap() {
            let bash = entries[0]["bash"].as_str().unwrap();
            assert!(bash.starts_with("\"$HOME/") || bash.starts_with('/'), "absolute path, never PATH: {bash}");
        }
        let (again, asked) = yes(&s.ctx, Op::Install);
        assert!(again.unwrap().contains("nothing to do") && asked == 0, "a second run is a no-op");
        assert_eq!(recorded(&s.ctx.delphi_home), [host_hooks::HOOK_PROGRAM]);
        assert!(!files(s._t.path()).iter().any(|(p, _)| p.components().any(|c| c.as_os_str() == ".github")), "nothing under .github");
        // A `$COPILOT_HOME` under a `.github` folder is refused, and nothing is written there.
        let g = scratch(host_hooks::HOOK_PROGRAM);
        let gctx = Ctx { copilot_home: g.ctx.copilot_home.join("repo/.github"), delphi_home: g.ctx.delphi_home.clone(), command: g.ctx.command.clone() };
        assert!(yes(&gctx, Op::Install).0.unwrap().contains("left as it is"));
        assert!(!gctx.copilot_home.exists());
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
        let mut shown = Vec::new();
        let mut no = |plan: &str| {
            shown.push(plan.to_string());
            answer_is_yes(None)
        };
        assert!(run(&s.ctx, Op::Install, false, &mut Io { may_change: Ok(()), ask: &mut no, before_commit: &mut nothing }).is_err());
        assert!(shown.len() == 1 && shown[0].contains("operation: install") && shown[0].contains("there now: absent"), "the full plan is shown: {shown:?}");
        assert!(!s.ctx.target().exists() && !record_path(&s.ctx.delphi_home).exists(), "end of input wrote nothing");
        // An older rendering is there; while the operator answers the update, it is swapped for a file that is not Delphi's.
        std::fs::create_dir_all(s.ctx.dir()).unwrap();
        std::fs::write(s.ctx.target(), rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        write_record(&s.ctx.delphi_home, &["/opt/old/delphi".into()]).unwrap();
        let target = s.ctx.target();
        let mut n = 0;
        let mut ask = |_: &str| {
            n += 1;
            std::fs::write(&target, "{\"mine\": true}\n").unwrap();
            true
        };
        let r = run(&s.ctx, Op::Update, false, &mut Io { may_change: Ok(()), ask: &mut ask, before_commit: &mut nothing });
        assert!(r.unwrap().contains("left as it is"), "the changed file is left, not overwritten");
        assert_eq!(n, 1);
        assert_eq!(bytes(&s.ctx.target()).unwrap(), b"{\"mine\": true}\n");
        // A change that still needs a write: the new plan is shown and asked again; the yes to the old plan does not carry over.
        std::fs::write(s.ctx.target(), host_hooks::copilot_hooks_json_with("/opt/old/delphi")).unwrap();
        let mut plans: Vec<String> = Vec::new();
        let mut ask2 = |plan: &str| {
            plans.push(plan.to_string());
            if plans.len() == 1 {
                std::fs::remove_file(&target).unwrap();
            }
            true
        };
        let r = run(&s.ctx, Op::Update, false, &mut Io { may_change: Ok(()), ask: &mut ask2, before_commit: &mut nothing });
        assert!(r.unwrap().contains("written to"));
        assert_eq!(plans.len(), 2, "asked again");
        assert!(plans[0].contains("an older one") && plans[1].contains("there now: absent"), "{plans:?}");
        // A declined second question changes nothing (the old path is recorded again, so its rendering is Delphi's).
        write_record(&s.ctx.delphi_home, &["/opt/old/delphi".into()]).unwrap();
        std::fs::write(s.ctx.target(), host_hooks::copilot_hooks_json_with("/opt/old/delphi")).unwrap();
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
        assert!(run(&s.ctx, Op::Update, false, &mut Io { may_change: Ok(()), ask: &mut ask3, before_commit: &mut nothing }).is_err());
        assert!(!target.exists(), "nothing written after the declined second question");
        // A file that keeps changing is asked at most three times, then nothing is changed.
        std::fs::write(&target, host_hooks::copilot_hooks_json_with("/opt/old/delphi")).unwrap();
        let mut asked = 0;
        let mut flip = |_: &str| {
            asked += 1;
            if target.exists() {
                std::fs::remove_file(&target).unwrap();
            } else {
                std::fs::write(&target, host_hooks::copilot_hooks_json_with("/opt/old/delphi")).unwrap();
            }
            true
        };
        let e = run(&s.ctx, Op::Update, false, &mut Io { may_change: Ok(()), ask: &mut flip, before_commit: &mut nothing }).unwrap_err();
        assert!(e.contains("kept changing") && asked == 3, "{e} after {asked}");
    }

    /// AC-H21: a file rendered with a non-default executable path is recognized on `--update` and `--remove`, also after an update
    /// interrupted between the record and the file write; `--update` replaces an older shipped rendering.
    #[test]
    fn ac_h21_a_custom_path_is_recognized_also_after_an_interrupted_update() {
        let old = scratch("/opt/custom/bin/delphi");
        assert!(yes(&old.ctx, Op::Install).0.unwrap().contains("written to"));
        assert!(bytes(&old.ctx.target()).unwrap().starts_with(b"{"));
        // The resolved path changes; the update is interrupted after the record gained the new path, before the file was written.
        let new = Ctx { copilot_home: old.ctx.copilot_home.clone(), delphi_home: old.ctx.delphi_home.clone(), command: host_hooks::HOOK_PROGRAM.into() };
        let mut paths = recorded(&new.delphi_home);
        paths.push(new.command.clone());
        write_record(&new.delphi_home, &paths).unwrap();
        assert_eq!(classify(&new), Found::Stale, "the old rendering is still Delphi's");
        assert!(yes(&new, Op::Update).0.unwrap().contains("written to"));
        assert_eq!(classify(&new), Found::Current);
        assert_eq!(recorded(&new.delphi_home), [host_hooks::HOOK_PROGRAM], "the old path is dropped only after the write");
        // Interrupted after the write, before the old path was dropped: the file is current, and `--remove` recognizes it.
        write_record(&new.delphi_home, &["/opt/custom/bin/delphi".into(), host_hooks::HOOK_PROGRAM.into()]).unwrap();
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
        assert!(matches!(classify(&r.ctx), Found::BadParent(_)));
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
            let e = run(&s.ctx, op, false, &mut Io { may_change: Ok(()), ask: &mut ask, before_commit: &mut swap }).unwrap_err();
            assert!(e.contains("changed between the check"), "{op:?}: {e}");
            assert_eq!(bytes(&target).unwrap(), b"{\"theirs\": 1}\n", "{op:?}: left alone");
            assert!(std::fs::read_dir(s.ctx.dir()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no temporary file left");
            std::fs::write(&target, rendered_148(host_hooks::HOOK_PROGRAM)).unwrap();
        }
    }
}
