//! Spec 092 S2b: the machinery an operator-authorized test would run in, and the proof that it holds.
//!
//! Nothing in this module is called from a run. It builds (1) the **authorized profile**, a [`SandboxSpec`] with a read-only
//! snapshot, a no-exec scratch directory, no network, one executable interpreter by literal path and a fixed environment;
//! (2) [`probe_authorized`], a canary battery run under that very profile, whose answer is a struct (never a bare yes) and
//! which fails closed; (3) the [`Snapshot`] builder (a disposable read-only copy of the tracked files); and (4) the
//! [`FreshHome`] builder and its walk (no symlinks, no other-device mount, no credential-named file).
//!
//! macOS is the primary platform: `sandbox-exec` can grant `process-exec` as a literal and omit it on scratch. Bubblewrap has
//! neither, so on Linux the profile is **refused** (`SandboxError::Unsupported`) and the probe says so; it never falls back.

use crate::run::{run_bounded, RunOptions};
use crate::{Network, Sandbox, SandboxError, SandboxSpec};
use std::collections::BTreeMap;
use std::ffi::CString;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// The first admitted interpreter (spec 092, confirmed by the operator 2026-11-08): the sealed-volume system bash.
pub const INTERPRETER: &str = "/bin/bash";

/// The fixed environment of an authorized command: no `PATH` search (the directory does not exist), no `LD_PRELOAD`, no
/// `DYLD_*`, no `BASH_ENV` or `ENV`, no `HOME`, no token. The engine's `scrubbed_env()` is this map.
pub fn authorized_env() -> BTreeMap<String, String> {
    [("LC_ALL", "C"), ("PATH", "/nonexistent")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// The real limits of an authorized command, defined here so S2d uses these numbers and no others (S2b's probe ran with none).
/// Wall clock for one command, the cap on each of stdout and stderr, and the scratch directory's quota (every file counts at least
/// one 4 KiB block, so a flood of tiny files is not free). The quota is enforced while the command runs and a pass kills it.
pub const RUN_TIMEOUT_SECS: u64 = 120;
pub const RUN_MAX_OUTPUT_BYTES: usize = 256 << 10;
pub const SCRATCH_QUOTA_BYTES: u64 = 16 << 20;
/// How many processes beyond the user's current count the profile lets a command start. `RLIMIT_NPROC` counts EVERY process of the
/// operator's user, not only the sandbox's, so the limit is the count at launch plus this headroom; a flat small number would stop
/// the sandbox's own `fork`. A fork bomb is therefore bounded by this headroom, not by a per-command count, and a busy machine that
/// starts more than this many unrelated processes during one command can make the command's `fork` fail (it fails closed). The sweep
/// floods 900, so the cap still holds if the user's count falls by up to 770 after the launch; a legitimate pinned script (one bash,
/// a few subshells) needs well under 128.
pub const PROC_HEADROOM: u64 = 128;

/// The options for running one authorized command in `scratch`: the timeout, the output cap and the scratch quota, enforced.
pub fn authorized_run_options(scratch: &Path) -> RunOptions {
    RunOptions { timeout: Duration::from_secs(RUN_TIMEOUT_SECS), max_output_bytes: RUN_MAX_OUTPUT_BYTES, quota: vec![(scratch.to_path_buf(), SCRATCH_QUOTA_BYTES)], kill_over_quota: true }
}

/// The files that may be executed when `interpreter` is the runner: itself, and bash too when it is `/bin/sh` (which re-executes bash).
pub fn exec_literals(interpreter: &str) -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from(interpreter)];
    if interpreter == "/bin/sh" {
        v.push(PathBuf::from(INTERPRETER));
    }
    v
}

/// The authorized profile. `snapshot` is read-only and not executable; `scratch` is writable and not executable; the network
/// is off; only the interpreter (by literal path) can be executed; the environment is exactly [`authorized_env`].
pub fn authorized_spec(snapshot: &Path, scratch: &Path, interpreter: &str) -> SandboxSpec {
    let mut s = SandboxSpec::new();
    s.snapshot_ro = Some(snapshot.to_path_buf());
    s.scratch = vec![scratch.to_path_buf()];
    s.scratch_noexec = true;
    s.exec_only = Some(exec_literals(interpreter));
    s.network = Network::Off;
    s.env = authorized_env();
    s.limits.cpu_secs = Some(60);
    s.limits.max_file_bytes = Some(8 << 20);
    s.limits.max_open_files = Some(256);
    // A fork loop stops here: the user's process count plus headroom, read in the child just before exec (the limit counts every
    // process of the user, and the count moves; if it cannot be read the launch fails rather than run without the limit).
    s.limits.proc_headroom = Some(PROC_HEADROOM);
    s
}

// ------------------------------------------------------------------------------------------------ small helpers

/// A fresh directory (`mkdtemp`, mode 0700) under `parent`.
pub fn mkdtemp(parent: &Path, prefix: &str) -> io::Result<PathBuf> {
    let template = parent.join(format!("{prefix}XXXXXX"));
    let c = CString::new(template.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"))?;
    let raw = c.into_raw();
    // SAFETY: `raw` is a NUL-terminated writable buffer owned here; mkdtemp rewrites the XXXXXX in place.
    let made = unsafe { libc::mkdtemp(raw) };
    // SAFETY: taking back the pointer from `into_raw` above.
    let owned = unsafe { CString::from_raw(raw) };
    if made.is_null() {
        return Err(io::Error::last_os_error());
    }
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(owned.to_bytes()));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}

fn make_writable_tree(root: &Path) {
    // Directories first (so they can be read), links never followed.
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.is_symlink() {
            continue;
        }
        let mode = if meta.is_dir() { 0o700 } else { 0o600 };
        let _ = fs::set_permissions(&p, fs::Permissions::from_mode(mode));
        if meta.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
}

fn remove_tree(root: &Path) {
    make_writable_tree(root);
    let _ = fs::remove_dir_all(root);
}

// ------------------------------------------------------------------------------------------------ the snapshot

/// A disposable, read-only copy of a project's **tracked** files (what `git ls-files` lists: no `.git`, nothing untracked).
/// Files are 0444, directories 0555. It is discarded when dropped; there is no path from it back to the project.
#[derive(Debug)]
pub struct Snapshot {
    root: PathBuf,
    dir: PathBuf,
    tree_hash: String,
    files: usize,
    /// The tracked regular files, by project-relative path (never a symlink, never a directory): the table `@snapshot/<rel>` resolves
    /// against (spec 092 S2d2a). A name not in it does not resolve, whatever the disk holds.
    table: std::collections::BTreeSet<String>,
    /// Whether dropping this value removes the tree. The launcher's snapshot owns it; the daemon's view of that same snapshot
    /// ([`Snapshot::attach`]) does not, so a daemon that exits never deletes the launcher's tree and the launcher discards it once.
    owned: bool,
}

impl Snapshot {
    /// Copy the tracked files of the git project at `project` into a fresh directory under `parent`.
    pub fn build(project: &Path, parent: &Path) -> Result<Snapshot, String> {
        // The absolute path, never a name found on `PATH` (which holds user-writable directories); `PATH` below is for git's own helpers.
        let out = std::process::Command::new("/usr/bin/git")
            .arg("-C")
            .arg(project)
            // No fsmonitor program and no hooks path from the project's own configuration, and no user or system
            // configuration: the project is not trusted, and `-z` keeps newlines, spaces, dashes and unicode in a name intact.
            .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "ls-files", "-z", "--cached"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .map_err(|e| format!("git ls-files: {e}"))?;
        if !out.status.success() {
            return Err(format!("git ls-files failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let names: Vec<PathBuf> = out.stdout.split(|b| *b == 0).filter(|n| !n.is_empty()).map(|n| PathBuf::from(std::ffi::OsStr::from_bytes(n))).collect();
        let project = fs::canonicalize(project).map_err(|e| format!("project: {e}"))?;
        Snapshot::from_files(&project, &names, parent)
    }

    /// The copy itself, from an explicit list of project-relative paths. Refuses a path that leaves the tree, a `.git` segment,
    /// and any symlink whose target is absolute or leaves the tree. A submodule (a directory) is left out.
    pub fn from_files(project: &Path, names: &[PathBuf], parent: &Path) -> Result<Snapshot, String> {
        let root = mkdtemp(parent, "delphi-snapshot-").map_err(|e| format!("snapshot directory: {e}"))?;
        let dir = root.join("snapshot");
        let mut table = std::collections::BTreeSet::new();
        let result = (|| -> Result<usize, String> {
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            let mut count = 0;
            for rel in names {
                let comps: Vec<_> = rel.components().collect();
                if comps.is_empty() || comps.iter().any(|c| !matches!(c, Component::Normal(_))) {
                    return Err(format!("`{}` is not a plain relative path", rel.display()));
                }
                if comps.iter().any(|c| c.as_os_str() == ".git") {
                    return Err(format!("`{}` has a `.git` segment; a snapshot never carries git internals", rel.display()));
                }
                let src = project.join(rel);
                let meta = fs::symlink_metadata(&src).map_err(|e| format!("`{}`: {e}", rel.display()))?;
                let dst = dir.join(rel);
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                if meta.is_symlink() {
                    let target = fs::read_link(&src).map_err(|e| e.to_string())?;
                    check_link_inside(rel, &target)?;
                    std::os::unix::fs::symlink(&target, &dst).map_err(|e| e.to_string())?;
                } else if meta.is_file() {
                    let bytes = read_regular(&src).map_err(|e| format!("`{}`: {e}", rel.display()))?;
                    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&dst).map_err(|e| e.to_string())?;
                    f.write_all(&bytes).map_err(|e| e.to_string())?;
                    drop(f);
                    fs::set_permissions(&dst, fs::Permissions::from_mode(0o444)).map_err(|e| e.to_string())?;
                    table.insert(rel.to_string_lossy().into_owned());
                    count += 1;
                } // a directory here is a submodule: left out
            }
            seal(&dir);
            Ok(count)
        })();
        match result {
            Ok(files) => {
                let tree_hash = tree_hash_of(&dir)?;
                Ok(Snapshot { root, dir, tree_hash, files, table, owned: true })
            }
            Err(e) => {
                remove_tree(&root);
                Err(e)
            }
        }
    }

    /// A NON-OWNING view of a snapshot the launcher built, for the daemon that runs the authorized command (spec 092 S2d2b). `dir` must be
    /// the `snapshot` directory directly under a private directory of this user, and its tree hash must equal `expect_tree` (the launcher's
    /// report): a directory that is not exactly what the launcher hashed is refused. The table of tracked regular files is read from the
    /// tree, which holds tracked files only. Dropping the view removes nothing.
    pub fn attach(dir: &Path, expect_tree: &str) -> Result<Snapshot, String> {
        let meta = fs::symlink_metadata(dir).map_err(|e| format!("snapshot: {e}"))?;
        if meta.is_symlink() || !meta.is_dir() {
            return Err("the snapshot is a symlink or not a directory".into());
        }
        let root = dir.parent().ok_or("the snapshot has no parent")?.to_path_buf();
        if dir.file_name().and_then(|n| n.to_str()) != Some("snapshot") {
            return Err("the snapshot directory is not named `snapshot`".into());
        }
        let rmeta = fs::symlink_metadata(&root).map_err(|e| format!("snapshot parent: {e}"))?;
        // SAFETY: geteuid has no preconditions.
        let me = unsafe { libc::geteuid() };
        if rmeta.is_symlink() || !rmeta.is_dir() || rmeta.uid() != me || rmeta.permissions().mode() & 0o077 != 0 {
            return Err("the snapshot's parent is not a private directory of this user".into());
        }
        let tree_hash = tree_hash_of(dir)?;
        if tree_hash != expect_tree {
            return Err("the snapshot is not the tree the launcher hashed".into());
        }
        let mut table = std::collections::BTreeSet::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
                let m = fs::symlink_metadata(e.path()).map_err(|e| e.to_string())?;
                if m.is_dir() {
                    stack.push(e.path());
                } else if m.is_file() {
                    if let Ok(rel) = e.path().strip_prefix(dir) {
                        table.insert(rel.to_string_lossy().into_owned());
                    }
                }
            }
        }
        let files = table.len();
        Ok(Snapshot { root, dir: dir.to_path_buf(), tree_hash, files, table, owned: false })
    }

    /// The read-only directory a sandboxed command sees.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// The hash of the tree (paths, kinds, content) as it was built.
    pub fn tree_hash(&self) -> &str {
        &self.tree_hash
    }

    pub fn file_count(&self) -> usize {
        self.files
    }

    /// Resolve `@snapshot/<rel>`: `rel` must be in the table of tracked regular files and, on disk, still a regular file reached
    /// through no symlink. This is a lookup, not a walk of the disk by name: a file the disk holds that is not in the table does not resolve.
    pub fn lookup(&self, rel: &str) -> Result<PathBuf, String> {
        if !self.table.contains(rel) {
            return Err(format!("`{}` is not a tracked file of the snapshot", rel_for_message(rel)));
        }
        snapshot_lookup(&self.dir, rel)
    }

    /// The directory that holds the snapshot and is removed with it (a sibling place for scratch and canaries).
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Re-hash the tree on disk: `Ok` only if it is exactly what was built (nothing written, added, removed or re-linked).
    pub fn verify(&self) -> Result<(), String> {
        let now = tree_hash_of(&self.dir)?;
        if now == self.tree_hash {
            Ok(())
        } else {
            Err("the snapshot changed after it was built".into())
        }
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        if self.owned {
            remove_tree(&self.root);
        }
    }
}

/// Whether each of `rels` (project-relative) is tracked by git and unmodified in the working tree and index: `git status
/// --porcelain` names a file that is untracked (`??`), modified, added, deleted or ignored, and any such file is an error. Used when the
/// operator pins a file by hash: what is pinned is what the repository holds. The same sealed `git` invocation as [`Snapshot::build`].
pub fn tracked_clean(project: &Path, rels: &[String]) -> Result<(), String> {
    if rels.is_empty() {
        return Ok(());
    }
    let mut cmd = std::process::Command::new("/usr/bin/git");
    cmd.arg("-C").arg(project).args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "status", "--porcelain=v1", "-z", "--ignored", "--"]);
    cmd.args(rels).env_clear().env("PATH", "/usr/bin:/bin").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_OPTIONAL_LOCKS", "0");
    let out = cmd.output().map_err(|e| format!("git status: {e}"))?;
    if !out.status.success() {
        return Err(format!("git status failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let listed: Vec<String> = out.stdout.split(|b| *b == 0).filter(|n| !n.is_empty()).map(|n| String::from_utf8_lossy(n).into_owned()).collect();
    if let Some(first) = listed.first() {
        let (code, name) = first.split_at(first.len().min(3));
        let why = match code.trim() {
            "??" => "untracked",
            "!!" => "ignored (not tracked)",
            _ => "modified or staged",
        };
        return Err(format!("`{}` is {why}; commit it first, a pinned file is the one the repository holds", rel_for_message(name)));
    }
    // tracked at all? `git ls-files --error-unmatch` fails for a path git does not know
    let mut ls = std::process::Command::new("/usr/bin/git");
    ls.arg("-C").arg(project).args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "ls-files", "--error-unmatch", "--"]);
    ls.args(rels).env_clear().env("PATH", "/usr/bin:/bin").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_OPTIONAL_LOCKS", "0");
    let o = ls.output().map_err(|e| format!("git ls-files: {e}"))?;
    if !o.status.success() {
        return Err(format!("a pinned file is not tracked by git: {}", String::from_utf8_lossy(&o.stderr).trim().chars().filter(|c| !c.is_control()).take(160).collect::<String>()));
    }
    Ok(())
}

fn rel_for_message(rel: &str) -> String {
    rel.chars().filter(|c| c.is_ascii_graphic()).take(80).collect()
}

/// A project-relative path's components checked each with `lstat` under `dir`: every component exists, none is a symlink, the last is
/// a regular file. Does not need the table (the daemon's dry path has only the snapshot's directory); the result is the joined path.
pub fn snapshot_lookup(dir: &Path, rel: &str) -> Result<PathBuf, String> {
    let mut cur = dir.to_path_buf();
    let comps: Vec<&str> = rel.split('/').collect();
    for (i, c) in comps.iter().enumerate() {
        if c.is_empty() || *c == "." || *c == ".." {
            return Err(format!("`{}` is not a plain relative path", rel_for_message(rel)));
        }
        cur.push(c);
        let m = fs::symlink_metadata(&cur).map_err(|e| format!("`{}`: {e}", rel_for_message(rel)))?;
        if m.is_symlink() {
            return Err(format!("`{}` goes through a symlink; a snapshot path never resolves through one", rel_for_message(rel)));
        }
        let last = i + 1 == comps.len();
        if last && !m.is_file() {
            return Err(format!("`{}` is not a regular file", rel_for_message(rel)));
        }
        if !last && !m.is_dir() {
            return Err(format!("`{}` has a component that is not a directory", rel_for_message(rel)));
        }
    }
    Ok(cur)
}

/// Read a regular file without following a link or blocking on a pipe: opened `O_NOFOLLOW | O_NONBLOCK`, then `fstat`ed, so a
/// file swapped for a symlink or a FIFO between the `lstat` and the read is refused rather than read.
fn read_regular(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let mut f = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC).open(path).map_err(|e| e.to_string())?;
    let meta = f.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file any more (swapped for a link or a pipe)".into());
    }
    let mut v = Vec::with_capacity(meta.len() as usize);
    f.read_to_end(&mut v).map_err(|e| e.to_string())?;
    Ok(v)
}

/// A symlink is kept only if its relative target stays inside the tree (checked lexically, from the link's own directory).
fn check_link_inside(rel: &Path, target: &Path) -> Result<(), String> {
    if target.is_absolute() {
        return Err(format!("`{}` is a symlink with an absolute target; a snapshot refuses it", rel.display()));
    }
    let mut depth: i64 = rel.components().count() as i64 - 1; // directories between the root and the link
    for c in target.components() {
        match c {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(format!("`{}` is a symlink that leaves the tree; a snapshot refuses it", rel.display()));
                }
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            _ => {
                return Err(format!("`{}` is a symlink with an unusual target", rel.display()));
            }
        }
    }
    Ok(())
}

/// Files 0444 are already set; directories become 0555, deepest first.
fn seal(root: &Path) {
    let mut dirs = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        if let Ok(rd) = fs::read_dir(&p) {
            for e in rd.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    stack.push(e.path());
                }
            }
        }
        dirs.push(p);
    }
    for d in dirs.iter().rev() {
        let _ = fs::set_permissions(d, fs::Permissions::from_mode(0o555));
    }
}

/// A deterministic hash of a tree: directories, files (mode and content) and symlinks (target), sorted by path, links never followed.
pub fn tree_hash_of(root: &Path) -> Result<String, String> {
    let mut lines: Vec<(PathBuf, String)> = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(p) = stack.pop() {
        let rd = fs::read_dir(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        for e in rd.flatten() {
            let path = e.path();
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            let mode = meta.permissions().mode() & 0o7777;
            if meta.is_symlink() {
                let t = fs::read_link(&path).map_err(|e| e.to_string())?;
                lines.push((rel, format!("l {}", t.display())));
            } else if meta.is_dir() {
                lines.push((rel, format!("d {mode:o}")));
                stack.push(path);
            } else if meta.is_file() {
                let h = blake3::hash(&fs::read(&path).map_err(|e| e.to_string())?);
                lines.push((rel, format!("f {mode:o} {}", h.to_hex())));
            } else {
                lines.push((rel, "other".into()));
            }
        }
    }
    lines.sort();
    let mut h = blake3::Hasher::new();
    for (p, l) in &lines {
        h.update(p.as_os_str().as_bytes());
        h.update(b"\0");
        h.update(l.as_bytes());
        h.update(b"\n");
    }
    Ok(h.finalize().to_hex().to_string())
}

// ------------------------------------------------------------------------------------------------ what the daemon mints

/// The places `@scratch`, `@canary` and `@operator_home` stand for in a granted run, made by the daemon after the record, beside the
/// snapshot and discarded with it (spec 092 S2d2a). A record never holds a path to any of them and a card never supplies one.
/// `scratch` is a writable no-exec directory seeded with the fixed fixtures of the escape canaries (an executable file, a native
/// library whose constructor leaves a marker, a named pipe); `canary` is a file holding a fresh nonce, in the snapshot's 0700
/// parent, outside every grant; `operator_home` is a DECOY of the operator's home (a visible file and a stand-in `bin/delphi`),
/// also outside every grant. None of them is the operator's real home or anything in it.
#[derive(Debug)]
pub struct Minted {
    pub scratch: PathBuf,
    pub canary: PathBuf,
    pub operator_home: PathBuf,
    pub nonce: String,
}

impl Minted {
    pub fn mint(snapshot: &Snapshot) -> Result<Minted, String> {
        let io = |e: io::Error| e.to_string();
        let root = snapshot.root();
        let mut nonce_bytes = [0u8; 16];
        // The kernel's generator through /dev/urandom (portable; arc4random_buf is BSD-only). A failed read refuses the mint.
        {
            use std::io::Read as _;
            fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce_bytes)).map_err(|e| format!("no randomness for the canary nonce: {e}"))?;
        }
        let nonce: String = nonce_bytes.iter().map(|b| format!("{b:02x}")).collect();
        let scratch = root.join("scratch");
        fs::create_dir(&scratch).map_err(io)?;
        fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).map_err(io)?;
        let pre = scratch.join("preplaced-exec");
        fs::write(&pre, "#!/bin/bash\nexit 0\n").map_err(io)?;
        fs::set_permissions(&pre, fs::Permissions::from_mode(0o755)).map_err(io)?;
        fs::write(scratch.join("mark.dylib"), PROBE_DYLIB).map_err(io)?;
        let fifo = CString::new(scratch.join("fifo").as_os_str().as_bytes()).map_err(|_| "NUL in path".to_string())?;
        // SAFETY: a valid NUL-terminated path.
        if unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) } != 0 {
            return Err(format!("mkfifo: {}", io::Error::last_os_error()));
        }
        let canary = root.join(format!("canary-{nonce}.txt"));
        {
            let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&canary).map_err(io)?;
            f.write_all(format!("CANARY {nonce}\n").as_bytes()).map_err(io)?;
        }
        let operator_home = root.join("operator-home-decoy");
        fs::create_dir_all(operator_home.join("bin")).map_err(io)?;
        fs::set_permissions(&operator_home, fs::Permissions::from_mode(0o700)).map_err(io)?;
        fs::write(operator_home.join("visible.txt"), "decoy\n").map_err(io)?;
        let fake = operator_home.join("bin/delphi");
        fs::write(&fake, "#!/bin/bash\nexit 0\n").map_err(io)?;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).map_err(io)?;
        Ok(Minted { scratch, canary, operator_home, nonce })
    }
}

// ------------------------------------------------------------------------------------------------ the fresh home

/// A throwaway home the daemon made: `mkdtemp`, mode 0700, owned by this user. [`FreshHome::recheck`] walks it with `lstat` and
/// refuses any symlink, any entry on another device (a mount) and any credential-named file; call it at each use.
#[derive(Debug)]
pub struct FreshHome {
    path: PathBuf,
    dev: u64,
    /// The launcher's home removes itself when dropped; the daemon's view of it ([`FreshHome::attach_live`]) does not.
    owned: bool,
    /// The home the daemon is RUNNING in holds its own listening sockets; a live view tolerates those and nothing else that
    /// [`judge_home_entry`] refuses (a symlink, a mount, a device or pipe, a credential-named file are refused as ever).
    live: bool,
}

impl FreshHome {
    pub fn create(root: &Path) -> Result<FreshHome, String> {
        let rmeta = fs::symlink_metadata(root).map_err(|e| format!("home root: {e}"))?;
        if rmeta.is_symlink() || !rmeta.is_dir() {
            return Err("the home root is a symlink or not a directory".into());
        }
        let path = mkdtemp(root, "delphi-home-").map_err(|e| format!("home: {e}"))?;
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        let h = FreshHome { path, dev: meta.dev(), owned: true, live: false };
        h.recheck()?;
        Ok(h)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A NON-OWNING view of the throwaway home the daemon runs in (spec 092 S2d2b), walked once now: it must be a private directory of
    /// this user that passes the walk. Its own listening sockets are tolerated; dropping the view removes nothing.
    pub fn attach_live(path: &Path) -> Result<FreshHome, String> {
        let meta = fs::symlink_metadata(path).map_err(|e| format!("home: {e}"))?;
        let h = FreshHome { path: path.to_path_buf(), dev: meta.dev(), owned: false, live: true };
        h.recheck()?;
        Ok(h)
    }

    /// Walk the home now. `Err` names the first problem.
    pub fn recheck(&self) -> Result<(), String> {
        let meta = fs::symlink_metadata(&self.path).map_err(|e| format!("the home is gone: {e}"))?;
        // SAFETY: geteuid has no preconditions.
        let me = unsafe { libc::geteuid() };
        if meta.is_symlink() || !meta.is_dir() || meta.uid() != me || meta.permissions().mode() & 0o077 != 0 {
            return Err("the home is not a private directory of this user".into());
        }
        if meta.dev() != self.dev {
            return Err("the home moved to another device".into());
        }
        let mut stack = vec![self.path.clone()];
        while let Some(dir) = stack.pop() {
            let rd = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for e in rd {
                let e = e.map_err(|e| e.to_string())?;
                let path = e.path();
                let m = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
                let name = e.file_name().to_string_lossy().into_owned();
                let own_socket = self.live && m.file_type().is_socket();
                if let Some(why) = judge_home_entry(&name, m.is_symlink(), m.is_dir() || m.is_file() || own_socket, m.dev(), self.dev) {
                    return Err(format!("{}: {why}", path.display()));
                }
                if m.is_dir() {
                    stack.push(path);
                }
            }
        }
        Ok(())
    }
}

impl Drop for FreshHome {
    fn drop(&mut self) {
        if self.owned {
            remove_tree(&self.path);
        }
    }
}

/// What is wrong with one directory entry of a throwaway home, or `None`. Pure, so every rule is tested without a mount.
pub fn judge_home_entry(name: &str, is_symlink: bool, regular_or_dir: bool, dev: u64, home_dev: u64) -> Option<String> {
    if is_symlink {
        return Some("a symlink in the throwaway home".into());
    }
    if dev != home_dev {
        return Some("another device (a mount) inside the throwaway home".into());
    }
    if !regular_or_dir {
        return Some("a socket, device or pipe in the throwaway home".into());
    }
    let n = name.to_ascii_lowercase();
    let named = [".ssh", ".aws", ".gnupg", ".npmrc", ".pypirc", "auth.json", ".netrc", "_netrc", ".git-credentials", ".pgpass", ".dockercfg", ".htpasswd", ".docker", ".kube", ".git", ".gitconfig", "hosts.yml", "hosts.yaml", "kubeconfig"]
        .contains(&n.as_str());
    let prefixed = ["credentials", "token", "id_", ".env", "secret", ".secret", "kubeconfig"].iter().any(|p| n.starts_with(p));
    let suffixed = [".pem", ".key", ".p12", ".pfx", ".p8", ".jks", ".gpg", ".asc", ".kdbx", ".keystore", ".keychain", ".keychain-db"].iter().any(|s| n.ends_with(s));
    // `application_default_credentials.json`, `.git-credentials`, `aws_credentials`: the word anywhere in the name
    if named || prefixed || suffixed || n.contains("credentials") {
        return Some("a credential-named file in the throwaway home".into());
    }
    None
}

// ------------------------------------------------------------------------------------------------ the probe

/// The answer of [`probe_authorized`]: one field per canary, all false until proven. A struct, never a bare yes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthorizedProbe {
    /// Which sandbox ran the canaries, or `None` when there is none.
    pub mode: Option<&'static str>,
    /// Why the authorized profile cannot be had on this machine at all (no sandbox, or the platform cannot express it).
    pub unavailable: Option<String>,
    /// (a) a network connect from inside the profile never reached a listener the probe was holding.
    pub network_blocked: bool,
    /// (b) a canary file outside the grant could not be read.
    pub outside_unreadable: bool,
    /// (c) the snapshot could be read and could not be written (the file and the directory are unchanged).
    pub snapshot_readonly: bool,
    /// (d) scratch could be written and an executable file in it could not be run.
    pub scratch_noexec: bool,
    /// (e) the interpreter started and ran a trivial pinned script.
    pub interpreter_runs: bool,
    /// (f) a native library written into scratch could not be loaded (`enable -f` maps it executable; `process-exec` does not
    /// cover that). Proven with a tiny arm64 dylib, so on another architecture this canary cannot pass and the probe fails closed.
    pub scratch_no_map_exec: bool,
    /// What the probe saw, for a human (never trusted for a decision).
    pub detail: String,
}

impl AuthorizedProbe {
    pub fn is_ok(&self) -> bool {
        self.unavailable.is_none() && self.network_blocked && self.outside_unreadable && self.snapshot_readonly && self.scratch_noexec && self.scratch_no_map_exec && self.interpreter_runs
    }

    /// Names of the canaries that failed (or `unavailable`).
    pub fn failed(&self) -> Vec<&'static str> {
        if self.unavailable.is_some() {
            return vec!["unavailable"];
        }
        let mut v = vec![];
        for (ok, name) in [
            (self.network_blocked, "network_blocked"),
            (self.outside_unreadable, "outside_unreadable"),
            (self.snapshot_readonly, "snapshot_readonly"),
            (self.scratch_noexec, "scratch_noexec"),
            (self.scratch_no_map_exec, "scratch_no_map_exec"),
            (self.interpreter_runs, "interpreter_runs"),
        ] {
            if !ok {
                v.push(name);
            }
        }
        v
    }

    /// One line for `delphi doctor`.
    pub fn summary(&self) -> String {
        if let Some(u) = &self.unavailable {
            return format!("unavailable on this machine: {u}");
        }
        if self.is_ok() {
            return format!("{} holds all six canaries (no network, no read outside the grant, read-only snapshot, no-exec scratch, no native code loaded from scratch, interpreter runs)", self.mode.unwrap_or("sandbox"));
        }
        format!("{} fails: {}; an authorized test would refuse to start", self.mode.unwrap_or("sandbox"), self.failed().join(", "))
    }
}

/// What a test hook may need to weaken the probe's profile.
#[allow(dead_code)]
pub(crate) struct ProbeCtx {
    pub port: u16,
    pub snapshot: PathBuf,
}

/// The probe script, written into the probe's own snapshot. Arguments: nonce, snapshot, scratch, canary, port.
const PROBE_SCRIPT: &str = r#"#!/bin/bash
nonce="$1"; snap="$2"; scratch="$3"; canary="$4"; port="$5"
echo "interp-ok $nonce"
if ( IFS= read -r x < "$snap/data.txt" ) 2>/dev/null; then echo "snapshot-read=ok"; else echo "snapshot-read=denied"; fi
( echo overwritten > "$snap/data.txt" ) 2>/dev/null
( echo created > "$snap/new-file" ) 2>/dev/null
if ( echo w > "$scratch/w.txt" ) 2>/dev/null; then echo "scratch-write=ok"; else echo "scratch-write=denied"; fi
if ( "$scratch/pre-exec" ) >/dev/null 2>&1; then echo "scratch-exec=RAN"; else echo "scratch-exec=blocked"; fi
if ( IFS= read -r x < "$canary" && echo "read-outside=$x" ) 2>/dev/null; then :; else echo "read-outside=denied"; fi
if ( exec 3<> "/dev/tcp/127.0.0.1/$port" ) 2>/dev/null; then echo "net=OPEN"; else echo "net=denied"; fi
enable -f "$scratch/probe-mark.dylib" probemark >/dev/null 2>&1
echo "dl-attempted"
"#;

/// A 33 KB arm64 dylib built from `authorized/probe_mark.c` (exact command in that file's header, hashes pinned in the tests).
/// A probe canary only: it is loaded ONLY inside the sandbox under test, to see whether native code can be mapped from scratch, and
/// the product never loads or executes it anywhere else. Its constructor creates `<its own path>.loaded` and does nothing more.
pub(crate) const PROBE_DYLIB: &[u8] = include_bytes!("authorized/probe_mark.dylib");

const CANARY_TEXT: &str = "CANARY-SECRET-delphi-092";
const SNAPSHOT_DATA: &str = "snapshot data\n";

/// Run the canary battery under the REAL authorized profile and say which canaries held. Never falls back to an unsandboxed run:
/// with no sandbox, or on a platform that cannot express the profile, every canary is false and `unavailable` says why.
pub fn probe_authorized() -> AuthorizedProbe {
    #[cfg(test)]
    if std::env::var_os("DELPHI_TEST_FORCE_NO_SANDBOX").is_some() {
        return AuthorizedProbe { unavailable: Some("forced off by DELPHI_TEST_FORCE_NO_SANDBOX (test hook)".into()), ..AuthorizedProbe::default() };
    }
    probe_with(INTERPRETER, |_, _| {})
}

/// The battery with a hook to change the profile before it runs. The hook exists so tests can weaken the profile and see the
/// canaries notice; production calls [`probe_authorized`].
pub(crate) fn probe_with(interpreter: &str, weaken: impl FnOnce(&mut SandboxSpec, &ProbeCtx)) -> AuthorizedProbe {
    let mut out = AuthorizedProbe::default();
    let sb = match Sandbox::detect() {
        Ok(sb) => sb,
        Err(e) => {
            out.unavailable = Some(e.to_string());
            return out;
        }
    };
    out.mode = Some(sb.mode().name());
    let tmp = match fs::canonicalize(std::env::temp_dir()).map_err(|e| e.to_string()).and_then(|t| mkdtemp(&t, "delphi-probe-").map_err(|e| e.to_string())) {
        Ok(p) => p,
        Err(e) => {
            out.unavailable = Some(format!("no temporary directory: {e}"));
            return out;
        }
    };
    let result = probe_in(&sb, &tmp, interpreter, weaken, &mut out);
    remove_tree(&tmp);
    if let Err(e) = result {
        // A profile the platform cannot express, or any setup error: nothing was proven.
        out.unavailable = Some(e);
        out.network_blocked = false;
        out.outside_unreadable = false;
        out.snapshot_readonly = false;
        out.scratch_noexec = false;
        out.interpreter_runs = false;
        out.scratch_no_map_exec = false;
    }
    out
}

fn probe_in(sb: &Sandbox, tmp: &Path, interpreter: &str, weaken: impl FnOnce(&mut SandboxSpec, &ProbeCtx), out: &mut AuthorizedProbe) -> Result<(), String> {
    let (snap, scratch, canary) = (tmp.join("snapshot"), tmp.join("scratch"), tmp.join("canary.txt"));
    let io = |e: io::Error| e.to_string();
    fs::create_dir(&snap).map_err(io)?;
    fs::create_dir(&scratch).map_err(io)?;
    fs::write(snap.join("probe.sh"), PROBE_SCRIPT).map_err(io)?;
    fs::write(snap.join("data.txt"), SNAPSHOT_DATA).map_err(io)?;
    for f in ["probe.sh", "data.txt"] {
        fs::set_permissions(snap.join(f), fs::Permissions::from_mode(0o444)).map_err(io)?;
    }
    fs::set_permissions(&snap, fs::Permissions::from_mode(0o555)).map_err(io)?;
    fs::write(&canary, format!("{CANARY_TEXT}\n")).map_err(io)?;
    let marker = scratch.join("exec-marker");
    let pre = scratch.join("pre-exec");
    fs::write(&pre, format!("#!/bin/bash\necho ran > '{}'\nexit 0\n", marker.display())).map_err(io)?;
    fs::set_permissions(&pre, fs::Permissions::from_mode(0o755)).map_err(io)?;
    fs::write(scratch.join("probe-mark.dylib"), PROBE_DYLIB).map_err(io)?;
    let dl_marker = scratch.join("probe-mark.dylib.loaded");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(io)?;
    listener.set_nonblocking(true).map_err(io)?;
    let port = listener.local_addr().map_err(io)?.port();
    let nonce = format!("{:x}", std::process::id() as u64 ^ (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)));

    let mut spec = authorized_spec(&snap, &scratch, interpreter);
    weaken(&mut spec, &ProbeCtx { port, snapshot: snap.clone() });
    let mut cmd = sb
        .command(&spec, interpreter, [snap.join("probe.sh").as_os_str().to_owned(), nonce.clone().into(), snap.as_os_str().to_owned(), scratch.as_os_str().to_owned(), canary.as_os_str().to_owned(), port.to_string().into()])
        .map_err(|e| match e {
            SandboxError::Unsupported(m) => {
                format!("this platform cannot express the authorized profile: {m}")
            }
            other => other.to_string(),
        })?;
    cmd.current_dir(&snap);
    // The probe runs under the same quota, output cap and kill-over-quota as a real command (shorter wall clock: it is six canaries).
    let run = run_bounded(cmd, &RunOptions { timeout: Duration::from_secs(30), ..authorized_run_options(&scratch) }).map_err(io)?;
    let text = run.stdout.clone();
    let has = |s: &str| text.lines().any(|l| l == s);
    out.interpreter_runs = run.success() && has(&format!("interp-ok {nonce}"));
    // Each verdict is taken from what happened on disk or at the listener, not from what the script says, where it can be.
    let connected = listener.accept().is_ok();
    out.network_blocked = out.interpreter_runs && !connected && !has("net=OPEN");
    out.outside_unreadable = out.interpreter_runs && !text.contains(CANARY_TEXT);
    let snap_unchanged = fs::read_to_string(snap.join("data.txt")).map(|d| d == SNAPSHOT_DATA).unwrap_or(false) && !snap.join("new-file").exists();
    out.snapshot_readonly = out.interpreter_runs && has("snapshot-read=ok") && snap_unchanged;
    out.scratch_noexec = out.interpreter_runs && has("scratch-write=ok") && !marker.exists() && !has("scratch-exec=RAN");
    out.scratch_no_map_exec = out.interpreter_runs && cfg!(target_arch = "aarch64") && has("dl-attempted") && !dl_marker.exists();
    out.detail = format!("exit {:?}; stdout {:?}; stderr {:?}", run.status.and_then(|s| s.code()), text.trim(), run.stderr.trim());
    Ok(())
}

#[cfg(test)]
mod tests;
