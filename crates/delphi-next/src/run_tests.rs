//! `delphi test` (CHK-19): the project's own test command, run by code on the files as they stand.

use crate::change_file::{self, ChangeFile};
use crate::cli::{fail, Ctx, Outcome};
use crate::status::{Git, Opened};
use crate::wait::{Bounds, End};
use serde_json::json;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const MINUTES: f64 = 30.0;
const TAIL_LINES: usize = 40;
const TAIL_BYTES: u64 = 256 << 10;
const LIMIT: &str = "Passing shows only what the tests look at.";

/// One command as a person would type it.
fn shown(command: &[String]) -> String {
    let plain = |w: &String| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c));
    crate::status::clean(&command.iter().map(|w| if plain(w) { w.clone() } else { crate::capture::shell_quote(w) }).collect::<Vec<_>>().join(" "))
}

/// The project's folder: the nearest one at or above `from` that holds the file, no higher than the repository or the project's own folder.
fn project(from: &Path, git: Option<&Git>) -> PathBuf {
    let top = git.map(|g| g.root.clone()).or_else(|| from.ancestors().find(|d| d.join(".delphi-project").is_file()).map(Path::to_path_buf)).unwrap_or_else(|| from.to_path_buf());
    let mut within = from.ancestors().take_while(|d| d.starts_with(&top));
    within.find(|d| d.join(change_file::FILE).is_file()).map_or(top.clone(), Path::to_path_buf)
}

/// The same for a folder as it stands, with git or without.
pub(crate) fn project_at(from: &Path) -> PathBuf {
    let from = from.canonicalize().unwrap_or_else(|_| from.to_path_buf());
    let git = match Git::open(&from) {
        Opened::Repo(mut g) => {
            g.root = g.root.canonicalize().unwrap_or(g.root);
            Some(g)
        }
        _ => None,
    };
    project(&from, git.as_ref())
}

/// Every tracked and every new file git does not ignore, each with the hash of what it holds.
fn files(git: &Git) -> Result<Vec<(String, String)>, String> {
    let listed = git.run(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    if !listed.ok {
        return Err(format!("git ls-files failed: {}", listed.err));
    }
    let mut names: Vec<&str> = listed.out.split('\0').filter(|n| !n.is_empty()).collect();
    names.sort_unstable();
    names.dedup();
    let held = |name: &str| {
        use std::os::unix::fs::PermissionsExt;
        let path = git.root.join(name);
        let Ok(meta) = path.symlink_metadata() else { return "gone".to_string() };
        if meta.is_symlink() {
            return format!("link {}", std::fs::read_link(&path).unwrap_or_default().display());
        }
        if meta.is_dir() {
            return "a repository of its own".into();
        }
        let runs = meta.permissions().mode() & 0o100 != 0;
        std::fs::read(&path).map_or_else(|e| format!("unreadable {}", e.kind()), |bytes| format!("{} {runs}", crate::library::sha256_hex(&bytes)))
    };
    Ok(names.into_iter().map(|n| (n.to_string(), held(n))).collect())
}

fn fingerprint(files: &[(String, String)]) -> String {
    let all: String = files.iter().map(|(n, h)| format!("{n}\0{h}\0")).collect();
    crate::library::sha256_hex(all.as_bytes())[..16].to_string()
}

/// What to say about the command against the branch that changes are held against: nothing when it is the same.
fn against_base(git: Option<&Git>, root: &Path, now: &ChangeFile, command: &[String]) -> Option<String> {
    let base = now.base.as_deref().unwrap_or("main");
    let Some(git) = git else { return Some("Whether this command was changed cannot be told: there is no git here.\n".into()) };
    if !git.names(&format!("refs/heads/{base}^{{commit}}")) {
        return Some(format!("Whether this branch changed the command cannot be told: there is no branch `{base}` here to compare with.\n"));
    }
    let rel = root.strip_prefix(&git.root).unwrap_or(Path::new("")).join(change_file::FILE);
    let there = git.run(&["cat-file", "blob", &format!("refs/heads/{base}:{}", rel.display())]).map(|r| if r.ok { change_file::parse(&r.out) } else { Ok(ChangeFile::default()) });
    match there {
        Ok(Ok(there)) if there.test.as_deref() == Some(command) => None,
        Ok(Ok(there)) => Some(format!("This branch changed the test command.\n  on {base}: {}\n  here: {}\n", there.test.as_deref().map_or("none is named".into(), shown), shown(command))),
        Ok(Err(e)) | Err(e) => Some(format!("Whether this branch changed the command cannot be told: {} on `{base}` cannot be read: {e}\n", change_file::FILE)),
    }
}

/// Where the whole output goes: the library's cache, or the computer's own place for short-lived files when there is no library.
fn output_file(ctx: &Ctx) -> Result<(PathBuf, File), String> {
    let dir = match crate::cli::library(ctx).ok().filter(|l| l.root.is_dir()) {
        Some(lib) => {
            crate::library_ignore::ensure(&lib.root).map_err(|e| format!("cannot prepare library {}: {e}", lib.root.display()))?;
            lib.root.join(".cache/tests")
        }
        None => std::env::temp_dir().join("delphi-tests"),
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let path = dir.join(format!("{now}-{}.txt", std::process::id()));
    let file = std::fs::create_dir_all(&dir).and_then(|_| File::options().read(true).append(true).create_new(true).open(&path));
    file.map(|f| (path.clone(), f)).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// The last lines of the output, as a person can safely read them.
fn tail(mut file: &File) -> std::io::Result<(String, bool)> {
    let size = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL_BYTES)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(TAIL_LINES);
    Ok((lines[from..].iter().map(|l| crate::status::clean(l) + "\n").collect(), from > 0 || size > TAIL_BYTES))
}

pub fn run(ctx: &Ctx) -> Outcome {
    if !ctx.args.is_empty() {
        return fail(2, "test takes no arguments: it runs the one command the project names", "run `delphi test`");
    }
    let minutes = match ctx.timeout_as_given.as_deref().map_or(Ok(MINUTES), str::parse::<f64>) {
        Ok(m) if m.is_finite() && m > 0.0 && m <= 1e6 => m,
        _ => return fail(2, "--timeout needs a number of minutes", "run `delphi test --timeout 30`"),
    };
    let from = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| ".".into());
    let from = match from.canonicalize() {
        Ok(f) => f,
        Err(e) => return fail(2, format!("cannot read {}: {e}", from.display()), "pass --repo <dir>"),
    };
    let (git, no_git) = match Git::open(&from) {
        Opened::Repo(mut g) => {
            g.root = g.root.canonicalize().unwrap_or(g.root);
            (Some(g), None)
        }
        Opened::None => (None, Some("there is no git here".to_string())),
        Opened::Unknown(e) => (None, Some(e)),
    };
    let root = project(&from, git.as_ref());
    let named = match change_file::read(&root) {
        Ok(n) => n,
        Err(e) => return fail(2, e, "mend that file, then run `delphi test` again"),
    };
    let Some(command) = named.test.clone() else {
        return fail(2, "this project names no test command, and none is guessed", format!("add a line to {}, such as `test = [\"cargo\", \"test\"]`: the program, then each of its arguments", root.join(change_file::FILE).display()));
    };
    let (path, file) = match output_file(ctx) {
        Ok(f) => f,
        Err(e) => return fail(2, e, "check the folder's permissions"),
    };

    // Said before anything of the project's runs, so that a person can still stop it.
    let mut first = format!("Command: {}\nIn: {}\n", shown(&command), root.display());
    first.push_str(&against_base(git.as_ref(), &root, &named, &command).unwrap_or_default());
    if ctx.json {
        eprint!("{first}");
    } else {
        print!("{first}");
        let _ = std::io::stdout().flush();
    }
    let look = || git.as_ref().map(files);
    let before = look();
    let limit = Duration::from_secs_f64(minutes * 60.0);
    let waiting = crate::wait::start(format!("running the project's tests: {}", shown(&command)), Some(limit)).kept("The output so far is kept; run `delphi test` again.");
    let ran = crate::wait::run(Command::new(&command[0]).args(&command[1..]).current_dir(&root), &Bounds { input: &[], limit, max_bytes: u64::MAX, stop: Some(&ctx.stop), into: Some(&file) });
    let end = match ran {
        Ok(r) => r.end,
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            return fail(2, format!("the test command could not start: `{}`: {e}", command[0]), format!("correct `test` in {}", root.join(change_file::FILE).display()));
        }
    };
    if end == End::Limit {
        waiting.gave_up();
    }
    drop(waiting);
    let after = look();

    let (mut text, cut) = tail(&file).unwrap_or_default();
    if cut {
        text = format!("(the last {TAIL_LINES} lines)\n{text}");
    }
    text.push_str(&format!("Output: {}\n", path.display()));
    let mut data = json!({"command": command, "folder": root, "output": path});
    match (&before, &after) {
        (Some(Ok(b)), Some(Ok(a))) if a == b => {
            text.push_str(&format!("Files tested: {} ({} files, tracked and new)\n", fingerprint(a), a.len()));
            data["fingerprint"] = json!(fingerprint(a));
        }
        (Some(Ok(b)), Some(Ok(a))) => {
            let mut changed: Vec<&str> = b.iter().filter(|f| !a.contains(f)).chain(a.iter().filter(|f| !b.contains(f))).map(|(n, _)| n.as_str()).collect();
            changed.sort_unstable();
            changed.dedup();
            let names = changed.iter().take(5).map(|n| crate::status::clean(n)).collect::<Vec<_>>().join(", ");
            let more = if changed.len() > 5 { format!(", {} more", changed.len() - 5) } else { String::new() };
            text.push_str(&format!("Files changed during the run ({names}{more}), so the result belongs to no single state.\n"));
            data["changed_during_the_run"] = json!(changed);
        }
        (Some(Err(e)), _) | (_, Some(Err(e))) => text.push_str(&format!("Which files were tested cannot be told: {e}\n")),
        _ => text.push_str(&format!("Which files were tested cannot be told: {}.\n", no_git.unwrap_or_default())),
    }
    let ended = |code, word, verdict: String, next: &str| Outcome { code, text: format!("{text}{LIMIT}\n"), verdict, next: next.into(), data: data.clone(), word: Some(word), exact: false };
    match end {
        End::Exited(status) if status.success() => ended(0, "ok", "passed, exit code 0".into(), "have someone who did not write the change read it (`delphi skill show fresh-read`)"),
        End::Exited(status) => {
            use std::os::unix::process::ExitStatusExt;
            let how = status.code().map_or_else(|| format!("stopped by signal {}", status.signal().unwrap_or(0)), |c| format!("exit code {c}"));
            ended(1, "failed", format!("failed, {how}"), "mend what failed, then run `delphi test` again")
        }
        End::Limit => ended(2, "error", format!("stopped at the time limit of {minutes} minutes; neither passed nor failed"), "give more time with `--timeout <minutes>`, or find what never ends"),
        End::Stopped | End::TooMuch => ended(2, "error", "stopped; neither passed nor failed".into(), "run `delphi test` again"),
    }
}
