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

/// `*`, `?` and `[…]` (with `!`/`^` and ranges) where the character was not quoted; everything else is literal.
fn fnmatch(p: &[Ch], name: &str) -> bool {
    let n: Vec<char> = name.chars().collect();
    fn go(p: &[Ch], n: &[char]) -> bool {
        let Some(first) = p.first() else { return n.is_empty() };
        if first.active && first.c == '*' {
            return (0..=n.len()).any(|k| go(&p[1..], &n[k..]));
        }
        let Some(c) = n.first() else { return false };
        if first.active && first.c == '?' {
            return go(&p[1..], &n[1..]);
        }
        if first.active && first.c == '[' {
            if let Some(close) = p.iter().skip(2).position(|x| x.c == ']').map(|k| k + 2) {
                let mut body = &p[1..close];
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
                return hit != negate && go(&p[close + 1..], &n[1..]);
            }
        }
        first.c == *c && go(&p[1..], &n[1..])
    }
    go(p, &n)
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
        let fin = std::fs::canonicalize(&cand).map_err(|e| format!("`{}` does not resolve: {e}", cand.display()))?;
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
const PROVENANCE_WALK_CAP: usize = 20_000;

/// A file as established: its canonical path, device and inode.
pub type FileId = (PathBuf, u64, u64);

/// What a 6b line will read, as far as Delphi can establish it before (and again after) the run (`specs/126` §19, taint).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    /// Why the output must be treated as untrusted: an untrusted path, a read outside the worktree, an alias, or a read whose
    /// source cannot be established. `None` when every source is established and trusted.
    pub taint: Option<String>,
    /// Each operand, its canonical target and the file it is (device, inode), or `None` where nothing exists: compared after the
    /// run, so a target that changed in between taints the output.
    pub sig: Vec<(String, Option<FileId>)>,
}

/// Establish the sources of `argv` (program first, already expanded) run in `wt`. `untrusted` takes a worktree-relative path.
/// Conservative: a lookup that fails for any reason but "not found", a target outside the worktree, a regular file with more than
/// one name (it may be an alias of a file elsewhere), a walk past its cap, or an untrusted path anywhere under a directory operand
/// taints. An operand that does not exist is no read (the tool cannot open it); the post-run comparison catches one that appeared.
pub fn read_provenance(argv: &[String], wt: &Path, untrusted: &dyn Fn(&str) -> bool) -> Provenance {
    use std::os::unix::fs::MetadataExt;
    let mut out = Provenance { taint: None, sig: vec![] };
    let Some(prog) = argv.first() else { return out };
    if READS_NO_FILE.contains(&prog.as_str()) {
        return out;
    }
    let top = match std::fs::canonicalize(wt) {
        Ok(t) => t,
        Err(e) => {
            out.taint = Some(format!("the worktree cannot be resolved: {e}"));
            return out;
        }
    };
    let mut operands: Vec<String> = vec![];
    let recursive_grep = prog == "grep" && argv[1..].iter().any(|a| a == "--recursive" || a == "--dereference-recursive" || (a.starts_with('-') && !a.starts_with("--") && (a.contains('r') || a.contains('R'))));
    for a in &argv[1..] {
        if let Some(rest) = a.strip_prefix("--") {
            if let Some((_, v)) = rest.split_once('=') {
                operands.push(v.to_string());
            }
        } else if !a.starts_with('-') || a == "-" {
            operands.push(a.clone());
        }
    }
    // A tool that reads the current directory with no operand reads the worktree.
    if matches!(prog.as_str(), "ls" | "find") || recursive_grep {
        operands.push(".".into());
    }
    let taint = |why: String, out: &mut Provenance| {
        if out.taint.is_none() {
            out.taint = Some(why);
        }
    };
    for op in operands {
        let joined = if Path::new(&op).is_absolute() { PathBuf::from(&op) } else { wt.join(&op) };
        let canon = match std::fs::canonicalize(&joined) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                out.sig.push((op, None));
                continue;
            }
            Err(e) => {
                taint(format!("`{op}` cannot be resolved ({e}), so what it reads is not established"), &mut out);
                out.sig.push((op, None));
                continue;
            }
        };
        let meta = match std::fs::metadata(&canon) {
            Ok(m) => m,
            Err(e) => {
                taint(format!("`{op}` cannot be inspected ({e})"), &mut out);
                out.sig.push((op, None));
                continue;
            }
        };
        out.sig.push((op.clone(), Some((canon.clone(), meta.dev(), meta.ino()))));
        let Ok(rel) = canon.strip_prefix(&top) else {
            taint(format!("`{op}` reads `{}`, outside the worktree", canon.display()), &mut out);
            continue;
        };
        let rel = rel.display().to_string();
        if untrusted(&rel) || untrusted(&format!("{}/x", rel.trim_end_matches('/'))) {
            taint(format!("`{op}` reads `{rel}`, an untrusted path"), &mut out);
            continue;
        }
        if meta.is_file() && meta.nlink() > 1 {
            taint(format!("`{op}` has {} names; another may be outside the worktree or untrusted", meta.nlink()), &mut out);
            continue;
        }
        if meta.is_dir() {
            if let Some(why) = walk_untrusted(&canon, &top, untrusted) {
                taint(format!("`{op}`: {why}"), &mut out);
            }
        }
    }
    out
}

/// Under a directory the tool may read: the first untrusted path, link out of the worktree, aliased file or unreadable entry.
fn walk_untrusted(dir: &Path, top: &Path, untrusted: &dyn Fn(&str) -> bool) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = std::collections::BTreeSet::new();
    let mut count = 0usize;
    while let Some(d) = stack.pop() {
        if !seen.insert(d.clone()) {
            continue;
        }
        let entries = match std::fs::read_dir(&d) {
            Ok(e) => e,
            Err(e) => return Some(format!("`{}` cannot be listed ({e})", d.display())),
        };
        for entry in entries {
            count += 1;
            if count > PROVENANCE_WALK_CAP {
                return Some(format!("more than {PROVENANCE_WALK_CAP} entries, not all established"));
            }
            let path = match entry {
                Ok(e) => e.path(),
                Err(e) => return Some(format!("an entry under `{}` cannot be read ({e})", d.display())),
            };
            let lm = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) => return Some(format!("`{}` cannot be inspected ({e})", path.display())),
            };
            let target = if lm.file_type().is_symlink() {
                match std::fs::canonicalize(&path) {
                    Ok(t) => t,
                    // A dangling link reads nothing.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Some(format!("`{}` cannot be resolved ({e})", path.display())),
                }
            } else {
                path.clone()
            };
            let Ok(rel) = target.strip_prefix(top) else {
                return Some(format!("`{}` leads outside the worktree", path.display()));
            };
            let rel = rel.display().to_string();
            if rel == ".git" || rel.starts_with(".git/") {
                continue;
            }
            if untrusted(&rel) {
                return Some(format!("`{rel}` is an untrusted path"));
            }
            let m = match std::fs::metadata(&target) {
                Ok(m) => m,
                Err(e) => return Some(format!("`{}` cannot be inspected ({e})", target.display())),
            };
            if m.is_dir() {
                stack.push(target);
            } else if m.is_file() && m.nlink() > 1 {
                return Some(format!("`{rel}` has {} names", m.nlink()));
            }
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
        assert!(err.contains("the span writes"), "a symlink to a span-writable file: {err}");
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

    /// t_0130 finding 3: a 6b line's sources are established from the files, conservatively.
    #[test]
    fn shellsafe_6b_read_provenance_follows_the_files_and_taints_what_it_cannot_establish() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let wt = std::fs::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(wt.join("vendor")).unwrap();
        std::fs::create_dir_all(wt.join("src")).unwrap();
        std::fs::write(wt.join("vendor/x.txt"), "u").unwrap();
        std::fs::write(wt.join("src/a.txt"), "a").unwrap();
        std::os::unix::fs::symlink(wt.join("vendor/x.txt"), wt.join("src/link.txt")).unwrap();
        let untrusted = |p: &str| p.starts_with("vendor/");
        let argv = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let prov = |v: &[&str]| read_provenance(&argv(v), &wt, &untrusted);
        assert_eq!(prov(&["cat", "src/a.txt"]).taint, None);
        assert_eq!(prov(&["head", "-n", "1", "src/a.txt"]).taint, None, "a missing operand (`1`) is no read");
        assert!(prov(&["cat", "src/link.txt"]).taint.unwrap().contains("untrusted path"), "through a link the text does not show");
        assert!(prov(&["cat", "/etc/hosts"]).taint.unwrap().contains("outside the worktree"));
        assert!(prov(&["grep", "-r", "x", "src"]).taint.unwrap().contains("untrusted"), "a directory operand holding a link to an untrusted path");
        assert!(prov(&["ls"]).taint.is_some(), "no operand: the worktree, which holds `vendor/`");
        assert_eq!(prov(&["echo", "vendor/x.txt"]).taint, None, "echo opens no file");
        std::fs::hard_link(wt.join("src/a.txt"), wt.join("src/alias.txt")).unwrap();
        assert!(prov(&["cat", "src/alias.txt"]).taint.unwrap().contains("names"), "a file with two names may be an alias");
        // A source that changes between two checks is visible in the signature.
        std::fs::write(wt.join("src/b.txt"), "b").unwrap();
        let first = prov(&["cat", "src/b.txt", "src/new.txt"]);
        std::fs::remove_file(wt.join("src/b.txt")).unwrap();
        std::fs::write(wt.join("src/b.txt"), "b2").unwrap();
        std::fs::write(wt.join("src/new.txt"), "n").unwrap();
        assert_ne!(first.sig, prov(&["cat", "src/b.txt", "src/new.txt"]).sig);
        // An operand whose lookup fails for any reason other than "not found" taints.
        std::fs::create_dir_all(wt.join("locked/in")).unwrap();
        std::fs::set_permissions(wt.join("locked"), std::fs::Permissions::from_mode(0o000)).unwrap();
        let locked = prov(&["cat", "locked/in/f"]);
        std::fs::set_permissions(wt.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();
        if unsafe { libc::geteuid() } != 0 {
            assert!(locked.taint.unwrap().contains("cannot be resolved"));
        }
    }
}
