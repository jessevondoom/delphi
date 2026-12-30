//! `when = "pushed"` (SKILL-4): whether the shell command that just ran pushed software, read from git's own record of the remote
//! branches and never from what the command printed. Whatever cannot be read counts as no push: this stops and delays nothing. Also the
//! notes of what a session was told once, after a push and after a worker was sent (`when = "sent:<worker>"`).

use crate::change_file;
use crate::status::{Git, Opened};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How far back a moved branch still belongs to the command that just ran.
const RECENT: Duration = Duration::from_secs(10 * 60);
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Markdown, plain text, office files, PDF, tables, pictures, sound, film and fonts.
pub(crate) const DOCUMENTS: &[&str] = &[
    "md", "markdown", "txt", "text", "doc", "docx", "dot", "dotx", "odt", "rtf", "pages", "ppt", "pptx", "pot", "potx", "odp", "key", "xls", "xlsx", "xltx", "ods", "numbers", "pdf", "csv", "tsv", "png", "jpg", "jpeg",
    "gif", "webp", "svg", "bmp", "tif", "tiff", "ico", "heic", "avif", "mp3", "wav", "m4a", "ogg", "flac", "aac", "aiff", "mp4", "mov", "m4v", "webm", "mkv", "avi", "ttf", "otf", "woff", "woff2",
];

/// The simple commands of a shell line, each as its words with the quotation marks taken off. The text of a here-document is no command.
pub(crate) fn commands(line: &str) -> Vec<Vec<String>> {
    let (mut out, mut words, mut word): (Vec<Vec<String>>, Vec<String>, Option<String>) = Default::default();
    let mut ends: Vec<String> = Vec::new();
    let mut chars = line.chars().peekable();
    fn close(word: &mut Option<String>, words: &mut Vec<String>) {
        words.extend(word.take());
    }
    while let Some(c) = chars.next() {
        match c {
            '\'' => word.get_or_insert_default().extend(chars.by_ref().take_while(|c| *c != '\'')),
            '"' => {
                let word = word.get_or_insert_default();
                while let Some(c) = chars.next().filter(|c| *c != '"') {
                    word.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
                }
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(c) => word.get_or_insert_default().push(c),
            },
            '#' if word.is_none() => while chars.peek().is_some_and(|c| *c != '\n') { chars.next(); },
            '<' if chars.peek() == Some(&'<') => {
                chars.next();
                close(&mut word, &mut words);
                if chars.peek() == Some(&'<') {
                    chars.next();
                    continue;
                }
                let mut end = String::new();
                while chars.peek().is_some_and(|c| *c == '-' || *c == ' ') {
                    chars.next();
                }
                while let Some(c) = chars.peek().copied().filter(|c| !c.is_whitespace() && !";&|()<>".contains(*c)) {
                    chars.next();
                    if !"'\"\\".contains(c) {
                        end.push(c);
                    }
                }
                ends.push(end);
            }
            ';' | '&' | '|' | '(' | ')' | '\n' => {
                close(&mut word, &mut words);
                out.push(std::mem::take(&mut words));
                if c == '\n' {
                    for end in ends.drain(..) {
                        loop {
                            let body: String = chars.by_ref().take_while(|c| *c != '\n').collect();
                            if body.trim_start_matches('\t') == end || chars.peek().is_none() {
                                break;
                            }
                        }
                    }
                }
            }
            c if c.is_whitespace() => close(&mut word, &mut words),
            c => word.get_or_insert_default().push(c),
        }
    }
    close(&mut word, &mut words);
    out.push(words);
    out.retain(|w| !w.is_empty());
    out
}

/// What stands after `delphi` in one of these commands, when it runs that program. Before it only settings, the shell's own words and
/// starters such as `env` or `timeout 60` may stand, never another command's words.
pub(crate) fn delphi_call(words: &[String]) -> Option<&[String]> {
    /// Each starter, the letters of its options that take a value, and how many words of its own stand before the command.
    const STARTERS: &[(&str, &str, usize)] =
        &[("env", "uCP", 0), ("command", "", 0), ("exec", "a", 0), ("time", "fo", 0), ("nohup", "", 0), ("nice", "n", 0), ("timeout", "ks", 1), ("gtimeout", "ks", 1), ("sudo", "ugpChDRrTtU", 0)];
    const LONG: &[&str] = &["--unset", "--chdir", "--format", "--output", "--adjustment", "--signal", "--kill-after", "--user", "--group", "--prompt"];
    const SHELL: &[&str] = &["if", "then", "elif", "else", "while", "until", "do", "!", "{"];
    let mut at = 0;
    loop {
        let word = words.get(at)?;
        let name = word.rsplit('/').next().unwrap_or(word);
        at += 1;
        // A setting first: the value of `REPO=/work/delphi` is no program, and `/tmp/a=1/delphi` is one.
        if word.split_once('=').is_some_and(|(key, _)| !key.is_empty() && !key.contains('/')) {
            continue;
        }
        if name == "delphi" {
            return Some(&words[at..]);
        }
        if SHELL.contains(&word.as_str()) {
            continue;
        }
        let (_, valued, own) = STARTERS.iter().find(|(starter, ..)| *starter == name)?;
        while let Some(option) = words.get(at).filter(|w| w.starts_with('-')) {
            at += 1;
            let letters = option.trim_start_matches('-');
            // `command -v delphi` says where it is and runs nothing.
            if name == "command" && letters.contains(['v', 'V']) {
                return None;
            }
            let takes_next = if option.starts_with("--") { LONG.contains(&option.as_str()) } else { letters.find(|c| valued.contains(c)).is_some_and(|i| i + 1 == letters.len()) };
            at += usize::from(takes_next);
        }
        at += own;
    }
}

/// The folders in which this line ran `git push`.
fn folders(line: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut here = cwd.to_path_buf();
    let mut out = Vec::new();
    for words in commands(line) {
        let assigned = |w: &&String| w.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        let mut words = words.iter().skip_while(assigned);
        match words.next().map(String::as_str) {
            Some("cd") => {
                if let Some(to) = words.find(|w| *w != "--") {
                    here = here.join(to);
                }
            }
            Some(git) if git == "git" || git.ends_with("/git") => {
                let mut at = here.clone();
                while let Some(word) = words.next() {
                    match word.as_str() {
                        "-C" => at = words.next().map_or(at.clone(), |to| at.join(to)),
                        "-c" | "--git-dir" | "--work-tree" | "--namespace" => _ = words.next(),
                        "push" => {
                            out.push(at);
                            break;
                        }
                        option if option.starts_with('-') => {}
                        _ => break,
                    }
                }
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

struct Moved {
    /// `<remote>/<branch>`.
    branch: String,
    /// `None` for a branch that is new there.
    before: Option<String>,
    now: String,
}

/// The remote branches a push moved in the last ten minutes, from git's own log of each.
fn moved(git: &Git) -> Option<Vec<Moved>> {
    let common = git.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok().filter(|r| r.ok)?;
    let logs = Path::new(common.out.trim_end_matches('\n')).join("logs/refs/remotes");
    let since = SystemTime::now() - RECENT;
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(&logs).into_iter().flatten() {
        if !entry.file_type().is_file() || entry.metadata().ok().and_then(|m| m.modified().ok()).is_none_or(|t| t < since) {
            continue;
        }
        let branch = entry.path().strip_prefix(&logs).ok()?.to_str()?.to_string();
        for line in String::from_utf8_lossy(&std::fs::read(entry.path()).ok()?).lines() {
            // `<before> <now> <name> <<address>> <seconds> <zone>\t<what moved it>`
            let Some((who, "update by push")) = line.split_once('\t') else { continue };
            let when = who.rsplit(' ').nth(1).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            if UNIX_EPOCH + Duration::from_secs(when) < since {
                continue;
            }
            let mut ids = who.split(' ');
            let (before, now) = (ids.next()?.to_string(), ids.next()?.to_string());
            out.push(Moved { branch: branch.clone(), before: Some(before).filter(|b| b.contains(|c| c != '0')), now });
        }
    }
    Some(out)
}

/// The files that differ between where a branch was and where it is; for a new branch, from where it left the default branch.
fn carried(git: &Git, moved: &Moved) -> Option<Vec<String>> {
    let said = |args: &[&str]| git.run(args).ok().filter(|r| r.ok).map(|r| r.out.trim().to_string()).filter(|s| !s.is_empty());
    let from = match &moved.before {
        Some(before) => before.clone(),
        None => {
            let remote = moved.branch.split('/').next()?;
            let head = said(&["symbolic-ref", "--quiet", &format!("refs/remotes/{remote}/HEAD")]);
            let usual = ["main", "master"].map(|b| format!("refs/remotes/{remote}/{b}")).into_iter().chain(["main", "master"].map(|b| format!("refs/heads/{b}")));
            let default = head.into_iter().chain(usual).find(|r| git.names(r))?;
            if default == format!("refs/remotes/{}", moved.branch) {
                // The default branch itself is new there: everything in it went out.
                said(&["hash-object", "-t", "tree", "/dev/null"])?
            } else {
                said(&["merge-base", &default, &moved.now])?
            }
        }
    };
    let names = git.run(&["diff", "--name-only", "--no-renames", "--no-ext-diff", "-z", &from, &moved.now, "--"]).ok().filter(|r| r.ok)?;
    Some(names.out.split('\0').filter(|n| !n.is_empty()).map(String::from).collect())
}

fn is_document(name: &str, listed: &[String]) -> bool {
    let kind = Path::new(name).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    kind.is_some_and(|k| DOCUMENTS.contains(&k.as_str())) || change_file::holds(listed, name)
}

/// Whether this command pushed software.
pub fn software(command: &str, cwd: &Path) -> bool {
    command.contains("push")
        && folders(command, cwd).iter().any(|folder| {
            let Opened::Repo(git) = Git::open(folder) else { return false };
            let listed = change_file::read(&git.root).unwrap_or_default().documents;
            moved(&git).unwrap_or_default().iter().any(|m| carried(&git, m).unwrap_or_default().iter().any(|name| !is_document(name, &listed)))
        })
}

/// The empty file that says this session was told: after a push, or after it sent this worker.
fn note(library: &Path, session: &str, sent: Option<&str>) -> PathBuf {
    let id = &crate::library::sha256_hex(session.as_bytes())[..16];
    let local = library.join(".local");
    sent.map_or_else(|| local.join("pushes").join(id), |worker| local.join("sent").join(format!("{id}-{worker}")))
}

/// Whether this session has not been told yet.
pub fn is_first(library: &Path, session: &str, sent: Option<&str>) -> bool {
    !note(library, session, sent).exists()
}

/// Note that this session is told now. `false` when it was told before, or when that cannot be written.
pub fn tell_once(library: &Path, session: &str, sent: Option<&str>) -> bool {
    let note = note(library, session, sent);
    let Some(dir) = note.parent() else { return false };
    if crate::library_ignore::ensure(library).is_err() || std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let age = old.metadata().ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
        if age.is_some_and(|age| age > KEPT) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    std::fs::File::options().write(true).create_new(true).open(&note).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_4_a_push_is_read_from_the_command_and_not_from_words_in_it() {
        let at = |line: &str| folders(line, Path::new("/w")).into_iter().map(|f| f.display().to_string()).collect::<Vec<_>>();
        assert_eq!(at("git push"), ["/w"]);
        assert_eq!(at("cd sub && git push origin main"), ["/w/sub"]);
        assert_eq!(at("(cd 'a b'; A=1 git -c x.y=z -C /r --no-pager push) 2>&1 | tail"), ["/r"]);
        assert_eq!(at("git commit -m 'x'\ngit push"), ["/w"]);
        for none in ["echo \"git push\"", "git commit -m 'then git push'", "git stash push", "git log push", "# git push", "cat <<'E'\ngit push\nE\n", "grep push"] {
            assert!(at(none).is_empty(), "{none}");
        }
        assert_eq!(at("git commit -F - <<E\nwords\nE\ngit push"), ["/w"]);
    }

    #[test]
    fn skill_4_what_counts_as_a_document() {
        let listed = ["art/".to_string(), "NOTICE".to_string()];
        for d in ["README.md", "a/b.PDF", "art/make.py", "NOTICE", "f.woff2"] {
            assert!(is_document(d, &listed), "{d}");
        }
        for s in ["src/a.rs", "NOTICE2", "part/x.py", "Makefile", "page.html"] {
            assert!(!is_document(s, &listed), "{s}");
        }
    }

    #[test]
    fn skill_4_a_note_of_a_session_goes_after_30_days() {
        let t = tempfile::tempdir().unwrap();
        for sent in [None, Some("scout")] {
            assert!(is_first(t.path(), "one", sent) && tell_once(t.path(), "one", sent));
            assert!(!is_first(t.path(), "one", sent) && !tell_once(t.path(), "one", sent));
            let old = std::fs::File::options().write(true).open(note(t.path(), "one", sent)).unwrap();
            old.set_modified(SystemTime::now() - KEPT - Duration::from_secs(60)).unwrap();
            assert!(tell_once(t.path(), "two", sent));
            assert!(is_first(t.path(), "one", sent), "the old note is gone");
        }
    }
}
