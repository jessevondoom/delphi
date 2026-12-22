//! Rule 6b of `specs/126` §19 (erratum 126-A3-E3): where the sandbox is not SafeShell's boundary, Delphi runs exactly what it
//! classified. The line is split into words and expanded here (`$NAME` and `${NAME}` from the span's own environment, globs against
//! the worktree), that exact argument list is classified, and it runs directly, with no shell, by an executable resolved through
//! `PATH` to a file the span cannot write. Only programs that read and print are SafeShell here; anything this module cannot
//! evaluate is not SafeShell, so it asks as `UnsandboxedExec` does.

use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The programs that may be SafeShell under 6b: they read and print, and run no code the repository or the span can select.
/// Build and test tools (`cargo`, `go`, `pytest`, `npm`, `make`), interpreters and `git` (hooks, `core.fsmonitor`) are not here.
pub const READ_AND_PRINT: [&str; 21] = ["ls", "cat", "head", "tail", "wc", "grep", "diff", "cut", "tr", "find", "file", "stat", "sort", "uniq", "basename", "dirname", "pwd", "echo", "true", "false", "date"];

/// A character of a word and whether a glob may treat it as a pattern character (it was not quoted).
#[derive(Clone, Copy)]
struct Ch {
    c: char,
    active: bool,
}

/// The words of `line` after the expansion a shell would do, or why this module will not evaluate it (and the line asks).
pub fn expand(line: &str, env: &BTreeMap<String, String>, cwd: &Path) -> Result<Vec<String>, String> {
    let chars: Vec<char> = line.trim().chars().collect();
    let mut words: Vec<Vec<Ch>> = Vec::new();
    let mut cur: Vec<Ch> = Vec::new();
    let mut have = false;
    let mut i = 0;
    let var = |i: &mut usize| -> Result<String, String> {
        // `*i` is at the `$`.
        let start = *i + 1;
        let (name, end) = match chars.get(start) {
            Some('{') => {
                let close = chars[start..].iter().position(|c| *c == '}').map(|p| start + p).ok_or("an unclosed `${`")?;
                (chars[start + 1..close].iter().collect::<String>(), close)
            }
            Some(c) if c.is_ascii_alphabetic() || *c == '_' => {
                let mut e = start;
                while chars.get(e + 1).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_') {
                    e += 1;
                }
                (chars[start..=e].iter().collect::<String>(), e)
            }
            Some('(') => return Err("command substitution `$(…)`".into()),
            _ => return Err("a special parameter or `$'…'` quoting".into()),
        };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("`${{{name}}}` is a parameter expansion this reader does not evaluate"));
        }
        *i = end;
        env.get(&name).cloned().ok_or_else(|| format!("`${name}` is not set in the span's environment"))
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' => {
                if have {
                    words.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            '\'' => {
                let close = chars[i + 1..].iter().position(|c| *c == '\'').ok_or("an unclosed quote")?;
                cur.extend(chars[i + 1..i + 1 + close].iter().map(|c| Ch { c: *c, active: false }));
                have = true;
                i += close + 1;
            }
            '"' => {
                have = true;
                i += 1;
                loop {
                    match chars.get(i) {
                        None => return Err("an unclosed quote".into()),
                        Some('"') => break,
                        Some('\\') => match chars.get(i + 1) {
                            Some('\n') => i += 1,
                            Some(n @ ('$' | '`' | '"' | '\\')) => {
                                cur.push(Ch { c: *n, active: false });
                                i += 1;
                            }
                            _ => cur.push(Ch { c: '\\', active: false }),
                        },
                        Some('$') => cur.extend(var(&mut i)?.chars().map(|c| Ch { c, active: false })),
                        Some('`') => return Err("command substitution with backticks".into()),
                        Some(c) => cur.push(Ch { c: *c, active: false }),
                    }
                    i += 1;
                }
            }
            '\\' => match chars.get(i + 1) {
                Some('\n') => i += 1,
                Some(n) => {
                    cur.push(Ch { c: *n, active: false });
                    have = true;
                    i += 1;
                }
                None => return Err("a trailing backslash".into()),
            },
            '$' => {
                // Unquoted: the value is split into fields and each field is globbed, as a shell does.
                for v in var(&mut i)?.chars() {
                    if v == ' ' || v == '\t' || v == '\n' {
                        if have {
                            words.push(std::mem::take(&mut cur));
                            have = false;
                        }
                    } else {
                        cur.push(Ch { c: v, active: true });
                        have = true;
                    }
                }
            }
            '`' => return Err("command substitution with backticks".into()),
            '\n' | ';' | '&' | '|' => return Err("more than one command: Delphi runs one command, without a shell".into()),
            '<' | '>' => return Err("a redirect, process substitution or here-document".into()),
            '(' | ')' => return Err("a subshell or process substitution".into()),
            '{' | '}' => return Err("brace expansion".into()),
            '~' if !have => return Err("tilde expansion".into()),
            '#' if !have => return Err("a comment".into()),
            c => {
                cur.push(Ch { c, active: true });
                have = true;
            }
        }
        i += 1;
    }
    if have {
        words.push(cur);
    }
    if let Some(first) = words.first() {
        let s: String = first.iter().map(|c| c.c).collect();
        if let Some((k, _)) = s.split_once('=') {
            if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err("an environment assignment before the program".into());
            }
        }
    }
    let mut out = Vec::new();
    for w in words {
        if w.iter().any(|c| c.active && matches!(c.c, '*' | '?' | '[')) {
            out.extend(glob(&w, cwd)?);
        } else {
            out.push(w.iter().map(|c| c.c).collect());
        }
    }
    if out.first().is_some_and(|w| w == "eval" || w == "exec" || w == "source" || w == ".") {
        return Err(format!("`{}` runs text the reader cannot see", out[0]));
    }
    Ok(out)
}

/// A glob matched against the worktree, sorted. A pattern that leaves the worktree or matches nothing is not evaluated.
fn glob(word: &[Ch], cwd: &Path) -> Result<Vec<String>, String> {
    let shown: String = word.iter().map(|c| c.c).collect();
    if word.first().is_some_and(|c| c.c == '/') {
        return Err(format!("`{shown}` is a glob outside the worktree"));
    }
    let segs: Vec<&[Ch]> = word.split(|c| c.c == '/').collect();
    if segs.iter().any(|s| s.is_empty() || s.iter().map(|c| c.c).collect::<String>() == "..") {
        return Err(format!("`{shown}` is a glob this reader does not evaluate"));
    }
    // A directory the glob walks through must stay inside the worktree, through every symlink.
    let top = std::fs::canonicalize(cwd).map_err(|e| e.to_string())?;
    let inside = |rel: &str| std::fs::canonicalize(cwd.join(rel)).is_ok_and(|r| r.starts_with(&top));
    let mut found: Vec<String> = vec![String::new()];
    for (n, seg) in segs.iter().enumerate() {
        let last = n + 1 == segs.len();
        let pattern = seg.iter().any(|c| c.active && matches!(c.c, '*' | '?' | '['));
        let mut next = Vec::new();
        for base in &found {
            if !base.is_empty() && !inside(base) {
                return Err(format!("`{shown}` walks out of the worktree through `{base}`"));
            }
            let join = |name: &str| if base.is_empty() { name.to_string() } else { format!("{base}/{name}") };
            if pattern {
                let Ok(rd) = std::fs::read_dir(if base.is_empty() { cwd.to_path_buf() } else { cwd.join(base) }) else { continue };
                let mut names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(String::from)).collect();
                names.sort();
                for name in names {
                    if name.starts_with('.') && seg.first().is_none_or(|c| c.c != '.') {
                        continue;
                    }
                    let p = join(&name);
                    if fnmatch(seg, &name) && (last || cwd.join(&p).is_dir()) {
                        next.push(p);
                    }
                }
            } else {
                let p = join(&seg.iter().map(|c| c.c).collect::<String>());
                if std::fs::symlink_metadata(cwd.join(&p)).is_ok() {
                    next.push(p);
                }
            }
        }
        found = next;
    }
    if found.is_empty() {
        return Err(format!("`{shown}` matches nothing"));
    }
    Ok(found)
}

/// `*`, `?` and `[…]` (with `!`/`^` and ranges) where the character was not quoted; everything else is literal. Each (pattern,
/// name) position is decided once, so a pattern with many `*` costs at most pattern length × name length steps.
fn fnmatch(p: &[Ch], name: &str) -> bool {
    let n: Vec<char> = name.chars().collect();
    let width = n.len() + 1;
    let mut memo: Vec<Option<bool>> = vec![None; (p.len() + 1) * width];
    // A pattern too long to match in the budget is treated as matching nothing, so the line asks.
    if (p.len() + 1).saturating_mul(width) > 1 << 20 {
        return false;
    }
    fn go(p: &[Ch], n: &[char], pi: usize, ni: usize, width: usize, memo: &mut Vec<Option<bool>>) -> bool {
        if let Some(v) = memo[pi * width + ni] {
            return v;
        }
        let v = step(p, n, pi, ni, width, memo);
        memo[pi * width + ni] = Some(v);
        v
    }
    fn step(p: &[Ch], n: &[char], pi: usize, ni: usize, width: usize, memo: &mut Vec<Option<bool>>) -> bool {
        let Some(first) = p.get(pi) else { return ni == n.len() };
        if first.active && first.c == '*' {
            return (ni..=n.len()).any(|k| go(p, n, pi + 1, k, width, memo));
        }
        let Some(c) = n.get(ni) else { return false };
        if first.active && first.c == '?' {
            return go(p, n, pi + 1, ni + 1, width, memo);
        }
        if first.active && first.c == '[' {
            if let Some(close) = p[pi..].iter().skip(2).position(|x| x.c == ']').map(|k| pi + k + 2) {
                let mut body = &p[pi + 1..close];
                let negate = body.first().is_some_and(|x| x.c == '!' || x.c == '^');
                if negate {
                    body = &body[1..];
                }
                let mut hit = false;
                let mut k = 0;
                while k < body.len() {
                    if k + 2 < body.len() && body[k + 1].c == '-' {
                        hit |= body[k].c <= *c && *c <= body[k + 2].c;
                        k += 3;
                    } else {
                        hit |= body[k].c == *c;
                        k += 1;
                    }
                }
                return hit != negate && go(p, n, close + 1, ni + 1, width, memo);
            }
        }
        first.c == *c && go(p, n, pi + 1, ni + 1, width, memo)
    }
    go(p, &n, 0, 0, width, &mut memo)
}

/// The words as one line in which each is single-quoted, so the classifier reads exactly these arguments and nothing more.
pub fn quote_line(argv: &[String]) -> String {
    argv.iter().map(|w| format!("'{}'", w.replace('\'', "'\\''"))).collect::<Vec<_>>().join(" ")
}

/// The executable a 6b line runs: resolved through `PATH`, every symlink followed, opened once. What was checked is this open file.
#[derive(Debug)]
pub struct Pinned {
    pub path: PathBuf,
    pub file: std::fs::File,
    pub dev: u64,
    pub ino: u64,
}

/// Whether the span could change the file or directory at `p`: anything when the daemon runs as root; anything the daemon's user
/// owns (an owner can `chmod` it back to writable); anything writable by group or others; and anything `access(W_OK)` says the user
/// may write (which also counts ACLs).
fn span_can_write(p: &Path, m: &std::fs::Metadata) -> bool {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: `getuid` has no preconditions.
    let uid = unsafe { libc::getuid() };
    if uid == 0 || m.mode() & 0o022 != 0 {
        return true;
    }
    if test_owned_as_trusted(p) {
        // Treated as another user's: the owner and ACL checks below are the daemon user's, so they do not apply.
        return false;
    }
    if m.uid() == uid {
        return true;
    }
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return true };
    // SAFETY: a valid NUL-terminated path.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// Tests cannot make a file another user owns. A test may name directories whose own files it treats as installed by another
/// user (still checked for mode bits, ACLs and every other rule); production code has no such list.
#[cfg(test)]
pub(crate) static TEST_TRUSTED_ROOTS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
fn test_owned_as_trusted(p: &Path) -> bool {
    TEST_TRUSTED_ROOTS.lock().unwrap().iter().any(|r| p.starts_with(r) || r.starts_with(p))
}

#[cfg(not(test))]
fn test_owned_as_trusted(_: &Path) -> bool {
    false
}

fn under(p: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| p.starts_with(r))
}

/// The file at `fin` and every directory above it, up to `/`, may not be changed by the span, and none lies in `roots`.
fn trusted_chain(fin: &Path, roots: &[PathBuf]) -> Result<(), String> {
    if under(fin, roots) {
        return Err(format!("`{}` is in a place the span writes", fin.display()));
    }
    let mut child = fin;
    let mut cur = fin.parent();
    while let Some(d) = cur {
        let m = std::fs::metadata(d).map_err(|e| format!("`{}`: {e}", d.display()))?;
        // A sticky directory (`/tmp`) lets no one rename or remove an entry they do not own: it holds a child the span cannot change.
        let sticky_guard = m.mode() & 0o1000 != 0 && std::fs::symlink_metadata(child).is_ok_and(|cm| !span_can_write(child, &cm));
        if span_can_write(d, &m) && !sticky_guard {
            return Err(format!("`{}` is a directory the span can change", d.display()));
        }
        child = d;
        cur = d.parent();
    }
    Ok(())
}

/// Resolve `p` component by component as the kernel does, calling `check` on every component reached (a link with its own
/// metadata, then each component of its target from where it points), and return the real path. Errors fail; more than 40 links fail.
pub fn resolve_hops(p: &Path, check: &dyn Fn(&Path, &std::fs::Metadata) -> Result<(), String>) -> Result<PathBuf, String> {
    fn go(p: &Path, depth: usize, check: &dyn Fn(&Path, &std::fs::Metadata) -> Result<(), String>) -> Result<PathBuf, String> {
        if depth > 40 {
            return Err(format!("`{}` has too many levels of links", p.display()));
        }
        if !p.is_absolute() {
            return Err(format!("`{}` is not an absolute path", p.display()));
        }
        let mut cur = PathBuf::from("/");
        let root = std::fs::symlink_metadata(&cur).map_err(|e| format!("`/`: {e}"))?;
        check(&cur, &root)?;
        for c in p.components() {
            match c {
                std::path::Component::RootDir | std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    cur.pop();
                }
                std::path::Component::Normal(n) => {
                    let next = cur.join(n);
                    let m = std::fs::symlink_metadata(&next).map_err(|e| format!("`{}`: {e}", next.display()))?;
                    check(&next, &m)?;
                    if m.file_type().is_symlink() {
                        let t = std::fs::read_link(&next).map_err(|e| format!("`{}`: {e}", next.display()))?;
                        let joined = if t.is_absolute() { t } else { cur.join(t) };
                        cur = go(&joined, depth + 1, check)?;
                    } else {
                        cur = next;
                    }
                }
                std::path::Component::Prefix(_) => return Err(format!("`{}` is not a plain path", p.display())),
            }
        }
        Ok(cur)
    }
    go(p, 0, check)
}

/// Resolve `name` through `path_var` (§19, 6b). Entries that are relative, inside the worktree or a place the span writes, or
/// changeable by the span are skipped. The first entry that has `name` decides: its final executable, after every symlink, must lie
/// outside those places, neither it nor any directory above it may be changeable by the span, and it may not be a script. Otherwise the name is not SafeShell. `roots` are the worktree and every place the span can write.
pub fn resolve(name: &str, path_var: &str, roots: &[PathBuf]) -> Result<Pinned, String> {
    if name.is_empty() || name.contains('/') {
        return Err(format!("`{name}` is given by path, not resolved through PATH"));
    }
    let roots: Vec<PathBuf> = roots.iter().flat_map(|r| [r.clone(), std::fs::canonicalize(r).unwrap_or_else(|_| r.clone())]).collect();
    for dir in path_var.split(':') {
        let d = Path::new(dir);
        if dir.is_empty() || !d.is_absolute() {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(d) else { continue };
        if under(d, &roots) || under(&real, &roots) || std::fs::metadata(&real).map(|m| span_can_write(&real, &m)).unwrap_or(true) {
            continue;
        }
        let cand = real.join(name);
        if std::fs::symlink_metadata(&cand).is_err() {
            continue;
        }
        // Every directory the lookup passes through, link by link, must be one the span cannot change (a link is judged by the
        // directory that holds it, which is checked as the component before it).
        let hop = |q: &Path, m: &std::fs::Metadata| -> Result<(), String> {
            if m.file_type().is_symlink() {
                return Ok(());
            }
            if m.is_dir() && span_can_write(q, m) && !(m.mode() & 0o1000 != 0 && m.uid() == 0) {
                return Err(format!("the lookup passes through `{}`, a directory the span can change", q.display()));
            }
            if under(q, &roots) {
                return Err(format!("the lookup passes through `{}`, a place the span writes", q.display()));
            }
            Ok(())
        };
        let fin = resolve_hops(&d.join(name), &hop).map_err(|why| format!("`{name}` through `{dir}`: {why}"))?;
        let _ = &cand;
        trusted_chain(&fin, &roots).map_err(|why| format!("`{name}` resolves to `{}`: {why}, a place the span writes or can change", fin.display()))?;
        let file = std::fs::File::open(&fin).map_err(|e| format!("`{}` cannot be opened: {e}", fin.display()))?;
        let m = file.metadata().map_err(|e| e.to_string())?;
        if !m.is_file() || m.mode() & 0o111 == 0 {
            return Err(format!("`{}` is not an executable file", fin.display()));
        }
        if span_can_write(&fin, &m) {
            return Err(format!("`{name}` resolves to `{}`, which the span can write", fin.display()));
        }
        // A script runs an interpreter the kernel finds by the path written in it, which this check would not bind: scripts are not
        // SafeShell under 6b. A header that cannot be read is not evidence either way, so it is refused too.
        let mut head = [0u8; 2];
        std::io::Read::read_exact(&mut &file, &mut head).map_err(|e| format!("`{}` cannot be inspected: {e}", fin.display()))?;
        if &head == b"#!" {
            return Err(format!("`{}` is a script; its interpreter cannot be bound, so it is not SafeShell", fin.display()));
        }
        // The descriptor is executed later from offset 0 by the kernel, whatever this read moved.
        return Ok(Pinned { path: fin, dev: m.dev(), ino: m.ino(), file });
    }
    Err(format!("`{name}` is not on a PATH entry outside the worktree that the span cannot write"))
}

/// The environment a 6b program gets: the span's, cleared of every variable that selects code. `PATH` is only the resolved directory.
pub fn cleared_env(span: &BTreeMap<String, String>, dir: &Path) -> BTreeMap<String, String> {
    const KEEP: [&str; 7] = ["HOME", "USER", "LOGNAME", "LANG", "TERM", "TMPDIR", delphi_core::registry_lock::SEAT_MARKER];
    let mut env: BTreeMap<String, String> = span.iter().filter(|(k, _)| KEEP.contains(&k.as_str()) || k.starts_with("LC_")).map(|(k, v)| (k.clone(), v.clone())).collect();
    env.insert("PATH".into(), dir.display().to_string());
    env
}

/// Variables that make the loader or a tool run other code: a span environment with one of these set is not SafeShell under 6b.
pub fn selects_code(span: &BTreeMap<String, String>) -> Option<&str> {
    span.keys().find(|k| k.starts_with("LD_") || k.starts_with("DYLD_")).map(String::as_str)
}

/// The read-and-print tools that open no file named by their arguments (they print words, the clock or the directory, or read
/// standard input only).
const READS_NO_FILE: [&str; 8] = ["echo", "true", "false", "date", "pwd", "basename", "dirname", "tr"];

/// Entries walked under one directory operand before the walk gives up and calls the read unestablished.
const WALK_CAP: usize = 20_000;

/// Under a directory a walk reads (links not followed): the first regular file with more than one name, an entry that cannot be
/// read, or more than [`WALK_CAP`] entries.
fn aliased_under(dir: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let mut stack = vec![dir.to_path_buf()];
    let mut count = 0usize;
    while let Some(d) = stack.pop() {
        let rd = match std::fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(e) => return Some(format!("`{}` cannot be listed ({e})", d.display())),
        };
        for e in rd {
            count += 1;
            if count > WALK_CAP {
                return Some(format!("more than {WALK_CAP} entries, not all established"));
            }
            let p = match e {
                Ok(e) => e.path(),
                Err(e) => return Some(format!("an entry under `{}` cannot be read ({e})", d.display())),
            };
            match std::fs::symlink_metadata(&p) {
                Ok(m) if m.is_dir() => stack.push(p),
                Ok(m) if m.is_file() && m.nlink() > 1 => return Some(format!("`{}` has {} names", p.display(), m.nlink())),
                Ok(_) => {}
                Err(e) => return Some(format!("`{}` cannot be inspected ({e})", p.display())),
            }
        }
    }
    None
}

/// Operands of a 6b line: the words that are not options (all words after `--`), and the value of each `--option=value`. For
/// `grep`, its pattern and the values of its value-taking options are not operands, and a file it reads patterns or exclusions from
/// is. A missing operand reads nothing.
fn operands(argv: &[String]) -> Vec<String> {
    let grep = argv.first().is_some_and(|p| p == "grep");
    // grep's long options that take the next word as a value, and those whose next word is a file it reads.
    const GREP_VALUE: [&str; 13] = ["--regexp", "--max-count", "--after-context", "--before-context", "--context", "--include", "--exclude", "--exclude-dir", "--label", "--devices", "--directories", "--binary-files", "--group-separator"];
    const GREP_FILE: [&str; 2] = ["--file", "--exclude-from"];
    enum Next {
        Word,
        Value,
        File,
    }
    let mut out = vec![];
    let mut pattern_given = false;
    let mut next = Next::Word;
    let mut after_dashdash = false;
    for a in argv.iter().skip(1) {
        match std::mem::replace(&mut next, Next::Word) {
            Next::Value => continue,
            Next::File => {
                out.push(a.clone());
                continue;
            }
            Next::Word => {}
        }
        if !after_dashdash && a == "--" {
            after_dashdash = true;
            continue;
        }
        if !after_dashdash && a.starts_with('-') && a != "-" {
            if let Some(rest) = a.strip_prefix("--") {
                match rest.split_once('=') {
                    Some((k, v)) => {
                        if grep && k == "regexp" {
                            pattern_given = true;
                        } else {
                            pattern_given |= grep && k == "file";
                            out.push(v.to_string());
                        }
                    }
                    None if grep && GREP_VALUE.contains(&a.as_str()) => {
                        pattern_given |= a == "--regexp";
                        next = Next::Value;
                    }
                    None if grep && GREP_FILE.contains(&a.as_str()) => {
                        pattern_given |= a == "--file";
                        next = Next::File;
                    }
                    None => {}
                }
                continue;
            }
            if grep {
                // A short option cluster: the first value-taking letter takes the rest of the word, or the next word.
                let letters: Vec<char> = a.chars().skip(1).collect();
                if let Some(i) = letters.iter().position(|c| matches!(c, 'e' | 'f' | 'm' | 'A' | 'B' | 'C' | 'd' | 'D')) {
                    let c = letters[i];
                    let attached: String = letters[i + 1..].iter().collect();
                    pattern_given |= c == 'e' || c == 'f';
                    match (c, attached.is_empty()) {
                        ('f', true) => next = Next::File,
                        ('f', false) => out.push(attached),
                        (_, true) => next = Next::Value,
                        _ => {}
                    }
                }
            }
            continue;
        }
        if grep && !pattern_given {
            pattern_given = true;
            continue;
        }
        out.push(a.clone());
    }
    out
}

fn short_flags(argv: &[String]) -> impl Iterator<Item = char> + '_ {
    argv.iter().skip(1).filter(|a| a.starts_with('-') && !a.starts_with("--")).flat_map(|a| a.chars().skip(1))
}

/// A 6b walk must stay under its root (`specs/126` §20.4): an option that makes a tool follow links it meets, or read a list of
/// names from a file, takes the line out of SafeShell. Says why, or `None`.
pub fn leaves_its_root(argv: &[String]) -> Option<String> {
    let prog = argv.first()?.as_str();
    let long = |names: &[&str]| argv.iter().skip(1).any(|a| names.iter().any(|n| a == n || a.starts_with(&format!("{n}="))));
    let short = |c: char| short_flags(argv).any(|f| f == c);
    let why = match prog {
        "find" if argv.iter().skip(1).any(|a| a == "-L" || a == "-H" || a == "-follow") => "`find -L`, `-H` or `-follow` follows links",
        "grep" if short('R') || long(&["--dereference-recursive"]) => "`grep -R` follows links",
        "ls" if short('L') || long(&["--dereference", "--dereference-command-line-symlink-to-dir"]) => "`ls -L` follows links",
        "diff" if short('r') || long(&["--recursive"]) => "`diff -r` follows links inside the trees",
        "wc" | "sort" | "du" if long(&["--files0-from"]) => "`--files0-from` reads names from a file",
        _ => return None,
    };
    Some(why.to_string())
}

/// Whether a 6b line's output is untrusted, by the trust rules (`specs/126` §20.4), and why. It is when an operand (after expansion)
/// crosses a symbolic link at any component, cannot be resolved for a reason other than "not found", names a path outside the
/// worktree or one the rules match, is a file with more than one name, or is a directory (or the implicit `.` of `ls`, `find`,
/// `grep -r`) under which the rules could match some path. `untrusted` and `untrusted_under` take worktree-relative paths.
pub fn taint_by_rule(argv: &[String], wt: &Path, untrusted: &dyn Fn(&str) -> bool, untrusted_under: &dyn Fn(&str) -> bool) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let prog = argv.first()?.as_str();
    if READS_NO_FILE.contains(&prog) {
        return None;
    }
    let top = match std::fs::canonicalize(wt) {
        Ok(t) => t,
        Err(e) => return Some(format!("the worktree cannot be resolved: {e}")),
    };
    let mut ops = operands(argv);
    // The implicit `.`: `ls` with no operand, `find` with no starting point, `grep -r` with no file after its pattern.
    let recursive_grep = prog == "grep" && (short_flags(argv).any(|c| c == 'r' || c == 'R') || argv.iter().any(|a| a == "--recursive"));
    let implicit = match prog {
        "ls" => ops.is_empty(),
        "find" => argv.get(1).is_none_or(|a| a.starts_with('-') || a == "(" || a == "!"),
        _ => recursive_grep && ops.is_empty(),
    };
    if implicit {
        ops.push(".".into());
    }
    for op in ops {
        let p = Path::new(&op);
        if p.is_absolute() {
            match std::fs::symlink_metadata(p) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                _ => return Some(format!("`{op}` is outside the worktree")),
            }
        }
        // Each component from the worktree down, as written: a link anywhere taints (it can be re-pointed before the child opens it).
        let mut cur = top.clone();
        let mut missing = false;
        for c in p.components() {
            match c {
                std::path::Component::CurDir => continue,
                std::path::Component::Normal(n) => cur.push(n),
                _ => return Some(format!("`{op}` leaves the worktree")),
            }
            match std::fs::symlink_metadata(&cur) {
                Ok(m) if m.file_type().is_symlink() => return Some(format!("`{op}` crosses a symbolic link at `{}`", cur.strip_prefix(&top).unwrap_or(&cur).display())),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    missing = true;
                    break;
                }
                Err(e) => return Some(format!("`{op}` cannot be resolved ({e})")),
            }
        }
        if missing {
            continue;
        }
        let rel = cur.strip_prefix(&top).map(|r| r.display().to_string()).unwrap_or_default();
        let m = match std::fs::metadata(&cur) {
            Ok(m) => m,
            Err(e) => return Some(format!("`{op}` cannot be inspected ({e})")),
        };
        if m.is_dir() {
            if prog == "diff" {
                return Some(format!("`{op}` is a directory, and `diff` compares its entries through their links"));
            }
            if untrusted_under(&rel) {
                return Some(format!("`{op}` is a directory under which the untrusted rules could match"));
            }
            // A walk does not follow links, but a file with two names inside the tree is another name for a file elsewhere.
            if let Some(why) = aliased_under(&cur) {
                return Some(format!("`{op}`: {why}"));
            }
        } else if untrusted(&rel) {
            return Some(format!("`{op}` is an untrusted path"));
        } else if m.nlink() > 1 {
            return Some(format!("`{op}` has {} names", m.nlink()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn shellsafe_6b_expands_variables_quotes_and_globs_as_a_shell_does() {
        let t = tempfile::tempdir().unwrap();
        for f in ["src/a.rs", "src/b.rs", "src/.hidden", "src/c.txt"] {
            std::fs::create_dir_all(t.path().join(f).parent().unwrap()).unwrap();
            std::fs::write(t.path().join(f), "").unwrap();
        }
        let e = env(&[("FLAGS", "--workspace --locked"), ("X", "a b"), ("EMPTY", "")]);
        let x = |l: &str| expand(l, &e, t.path());
        assert_eq!(x("cargo test $FLAGS").unwrap(), ["cargo", "test", "--workspace", "--locked"]);
        assert_eq!(x("echo \"$X\" '$X' ${X}").unwrap(), ["echo", "a b", "$X", "a", "b"]);
        assert_eq!(x("ls src/*").unwrap(), ["ls", "src/a.rs", "src/b.rs", "src/c.txt"]);
        assert_eq!(x("ls src/*.rs 'src/*'").unwrap(), ["ls", "src/a.rs", "src/b.rs", "src/*"]);
        assert_eq!(x("ls src/[ab].r?").unwrap(), ["ls", "src/a.rs", "src/b.rs"]);
        assert_eq!(x("ls s\\ rc $EMPTY").unwrap(), ["ls", "s rc"]);
        for bad in ["ls $(id)", "ls `id`", "cat <(ls)", "cat <<EOF", "ls > a", "ls | wc", "ls; id", "ls && id", "ls $UNSET", "ls ~", "ls {a,b}", "ls /etc/*", "ls ../*", "ls nothing*", "X=1 ls", "eval ls", "ls ${X:-y}", "ls $1", "ls \"unclosed", "(ls)", "ls &"] {
            assert!(x(bad).is_err(), "`{bad}` must not be evaluated: {:?}", x(bad));
        }
    }

    #[test]
    fn shellsafe_6b_quoted_words_reach_the_classifier_unchanged() {
        assert_eq!(quote_line(&["cat".into(), "it's".into(), "--out=specs/a.md".into()]), "'cat' 'it'\\''s' '--out=specs/a.md'");
        assert_eq!(crate::shellsafe::classify(&quote_line(&["cat".into(), "--out=specs/a.md".into()]), None, &[]), crate::shellsafe::Danger::Caution);
        assert_eq!(crate::shellsafe::classify(&quote_line(&["cat".into(), "a.md".into()]), None, &[]), crate::shellsafe::Danger::Safe);
    }

    #[test]
    fn shellsafe_6b_resolves_outside_the_worktree_and_refuses_what_the_span_can_write() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(t.path()).unwrap();
        let (wt, trusted, writable, links) = (root.join("ws/wt"), root.join("trusted"), root.join("ws/evil"), root.join("links"));
        for d in [&wt, &trusted, &writable, &links] {
            std::fs::create_dir_all(d).unwrap();
        }
        let exe = |p: &Path, mode: u32| {
            std::fs::write(p, "#!/bin/sh\necho hi\n").unwrap();
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        exe(&wt.join("ls"), 0o755);
        std::fs::copy("/bin/echo", trusted.join("cat")).unwrap();
        std::fs::set_permissions(trusted.join("cat"), std::fs::Permissions::from_mode(0o555)).unwrap();
        exe(&trusted.join("script"), 0o555);
        exe(&writable.join("head"), 0o755);
        std::os::unix::fs::symlink(writable.join("head"), links.join("head")).unwrap();
        std::fs::set_permissions(&trusted, std::fs::Permissions::from_mode(0o555)).unwrap();
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o555)).unwrap();
        let roots = [wt.clone(), root.join("ws")];
        // A directory the daemon's user owns is one the span can change (an owner can `chmod`): with no test exemption, `trusted`
        // and `links` are skipped and the system's tools are found instead.
        assert_ne!(resolve("cat", &format!("{}:/bin", trusted.display()), &roots).unwrap().path, trusted.join("cat"));
        // The test stands in for an install owned by another user.
        TEST_TRUSTED_ROOTS.lock().unwrap().extend([trusted.clone(), links.clone()]);
        // A PATH entry inside the worktree is skipped, so `ls` falls through to the system's.
        let ls = resolve("ls", &format!("{}:/bin:/usr/bin", wt.display()), &roots).unwrap();
        assert!(!ls.path.starts_with(&root), "{}", ls.path.display());
        assert!(resolve("ls", &wt.display().to_string(), &roots).is_err(), "a name only the worktree has is not SafeShell");
        assert!(resolve("./ls", "/bin", &roots).is_err() && resolve("/bin/ls", "/bin", &roots).is_err());
        let cat = resolve("cat", &format!("{}:/bin", trusted.display()), &roots).unwrap();
        assert_eq!(cat.path, trusted.join("cat"));
        let err = resolve("script", &trusted.display().to_string(), &roots).unwrap_err();
        assert!(err.contains("is a script"), "{err}");
        let err = resolve("head", &format!("{}:/usr/bin", links.display()), &roots).unwrap_err();
        assert!(err.contains("the span writes") || err.contains("the span can change"), "a symlink to a span-writable file: {err}");
        // A file the span can write, outside its roots, is refused too.
        exe(&root.join("loose"), 0o755);
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_file(links.join("head")).unwrap();
        std::os::unix::fs::symlink(root.join("loose"), links.join("head")).unwrap();
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o555)).unwrap();
        assert!(resolve("head", &links.display().to_string(), &roots).is_err());
        for d in [&trusted, &links] {
            std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn shellsafe_6b_clears_what_selects_code() {
        let span = env(&[("PATH", "/a:/b"), ("HOME", "/h"), ("LD_PRELOAD", "x"), ("GREP_OPTIONS", "-r"), ("RIPGREP_CONFIG_PATH", "/c"), ("LC_ALL", "C"), ("X", "1")]);
        assert_eq!(selects_code(&span), Some("LD_PRELOAD"));
        let e = cleared_env(&span, Path::new("/usr/bin"));
        assert_eq!(e, env(&[("PATH", "/usr/bin"), ("HOME", "/h"), ("LC_ALL", "C")]));
        assert_eq!(selects_code(&env(&[("DYLD_INSERT_LIBRARIES", "x")])), Some("DYLD_INSERT_LIBRARIES"));
    }

    /// AC-A3-E4-4 (`direct_taint_by_rule`), the rule itself: links taint wherever they are, a directory taints when the rules could
    /// match under it, a missing operand reads nothing, a walk that follows links leaves SafeShell.
    #[test]
    fn shellsafe_6b_taint_by_rule() {
        let tmp = tempfile::tempdir().unwrap();
        let wt = std::fs::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(wt.join("vendor")).unwrap();
        std::fs::create_dir_all(wt.join("src")).unwrap();
        std::fs::write(wt.join("vendor/x.txt"), "u").unwrap();
        std::fs::write(wt.join("src/a.txt"), "a").unwrap();
        std::os::unix::fs::symlink(wt.join("vendor/x.txt"), wt.join("src/to_vendor.txt")).unwrap();
        std::os::unix::fs::symlink(wt.join("src/a.txt"), wt.join("src/to_a.txt")).unwrap();
        std::os::unix::fs::symlink(wt.join("src"), wt.join("srclink")).unwrap();
        let rules = delphi_core::provenance::OriginRules::with_defaults();
        let (u, uu) = (|p: &str| rules.untrusted(p), |p: &str| rules.untrusted_under(p));
        let t = |v: &[&str]| taint_by_rule(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &wt, &u, &uu);
        assert_eq!(t(&["cat", "src/a.txt"]), None, "a trusted single file");
        assert_eq!(t(&["head", "-n", "1", "src/a.txt"]), None, "a missing operand (`1`) reads nothing");
        assert!(t(&["cat", "src/to_vendor.txt"]).unwrap().contains("symbolic link"));
        assert!(t(&["cat", "src/to_a.txt"]).unwrap().contains("symbolic link"), "even to a trusted file");
        assert!(t(&["cat", "srclink/a.txt"]).unwrap().contains("symbolic link"), "at any component");
        assert!(t(&["cat", "vendor/x.txt"]).unwrap().contains("untrusted path"));
        assert!(t(&["cat", "/etc/hosts"]).unwrap().contains("outside"));
        assert!(t(&["cat", "../x"]).unwrap().contains("leaves"));
        assert!(t(&["grep", "-r", "x", "."]).unwrap().contains("could match"), "the root, whatever it holds");
        assert!(t(&["ls"]).is_some(), "the implicit `.`");
        assert_eq!(t(&["grep", "-r", "x", "src"]), None, "rules cannot match under `src`; the link inside is not followed");
        assert_eq!(t(&["echo", "vendor/x.txt"]), None, "echo opens no file");
        assert!(t(&["cat", "--", "vendor/x.txt"]).is_some(), "an operand after `--`");
        assert!(t(&["grep", "-r", "-e", "a", "-e", "b"]).unwrap().contains("could match"), "patterns given by -e: the implicit `.`");
        assert_eq!(t(&["grep", "-r", "vendor", "src"]), None, "the pattern is not an operand");
        assert!(t(&["grep", "-f", "vendor/x.txt", "src/a.txt"]).unwrap().contains("untrusted"), "`-f FILE` reads FILE");
        assert!(t(&["diff", "src", "src"]).unwrap().contains("diff"), "a directory comparison");
        std::fs::hard_link(wt.join("src/a.txt"), wt.join("src/alias.txt")).unwrap();
        assert!(t(&["cat", "src/alias.txt"]).unwrap().contains("names"));
        assert!(t(&["grep", "-r", "x", "src"]).unwrap().contains("names"), "a hard-linked file inside a walked tree");
        let l = |v: &[&str]| leaves_its_root(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        for v in [&["grep", "-R", "x", "."][..], &["grep", "-rR", "x"], &["grep", "--dereference-recursive", "x"], &["find", "-L", "."], &["find", ".", "-follow"], &["ls", "-RL"], &["diff", "-r", "a", "b"]] {
            assert!(l(v).is_some(), "{v:?}");
        }
        for v in [&["grep", "-r", "x", "."][..], &["find", ".", "-name", "x"], &["ls", "-R"], &["diff", "a", "b"]] {
            assert!(l(v).is_none(), "{v:?}");
        }
    }
}
