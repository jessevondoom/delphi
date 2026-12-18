//! The recording file system the AC-45 fault tests run the one writer through (`specs/138b` §20.5): it performs each operation on the
//! real disk under a root, records it, fails a chosen one with `EIO`, stops every later one (a process kill), and drops every directory
//! operation not yet fsynced (a power loss).

use delphi_core::durable::{Fs, Real};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One injected fault: the `nth` (from 0) operation named `op` whose path (as the log names it) is `path` fails `times` times (`usize::MAX`: always).
/// With `kill`, the failing operation and every one after it fail and change nothing. With `after`, the fault is armed only once that line
/// is in the log, and `nth` counts from there: a fault named by the trace (red-team #1297 P2-2), not by a count a protocol change shifts.
#[derive(Clone, Debug)]
pub struct Fault {
    pub op: &'static str,
    pub path: String,
    pub nth: usize,
    pub times: usize,
    pub kill: bool,
    pub after: Option<&'static str>,
}

pub fn fail(op: &'static str, path: &str) -> Fault {
    Fault { op, path: path.into(), nth: 0, times: usize::MAX, kill: false, after: None }
}

/// The first `op` on `path` once `line` is in the log fails (`times`: how often).
pub fn fail_after(line: &'static str, op: &'static str, path: &str, times: usize) -> Fault {
    Fault { after: Some(line), times, ..fail(op, path) }
}

pub fn fail_once(op: &'static str, path: &str) -> Fault {
    Fault { times: 1, ..fail(op, path) }
}

pub fn kill_at(op: &'static str, path: &str) -> Fault {
    Fault { kill: true, ..fail(op, path) }
}

/// A directory operation not yet made durable, and how to undo it.
enum Undo {
    Created(PathBuf),
    Renamed { from: PathBuf, to: PathBuf, moved: Vec<u8>, prior: Option<Vec<u8>> },
    Unlinked { path: PathBuf, bytes: Vec<u8> },
}

impl Undo {
    fn dir(&self) -> PathBuf {
        let p = match self {
            Undo::Created(p) | Undo::Unlinked { path: p, .. } => p,
            Undo::Renamed { to, .. } => to,
        };
        p.parent().unwrap_or(Path::new("/")).to_path_buf()
    }
}

pub struct Shim {
    root: PathBuf,
    log: Mutex<Vec<String>>,
    faults: Mutex<Vec<(Fault, usize)>>,
    killed: Mutex<bool>,
    pending: Mutex<Vec<Undo>>,
}

impl Shim {
    pub fn new(root: &Path) -> Shim {
        Shim { root: root.to_path_buf(), log: Mutex::default(), faults: Mutex::default(), killed: Mutex::new(false), pending: Mutex::default() }
    }

    pub fn with(root: &Path, faults: &[Fault]) -> Shim {
        let s = Shim::new(root);
        *s.faults.lock().unwrap() = faults.iter().cloned().map(|f| (f, 0)).collect();
        s
    }

    /// Every fault removed and the process alive again: later operations run.
    pub fn heal(&self) {
        self.faults.lock().unwrap().clear();
        *self.killed.lock().unwrap() = false;
    }

    /// A power loss: every directory operation since its directory's last fsync is undone, last first; then the shim is healed.
    pub fn power_loss(&self) {
        let undo: Vec<Undo> = std::mem::take(&mut *self.pending.lock().unwrap());
        for u in undo.into_iter().rev() {
            match u {
                Undo::Created(p) => {
                    let _ = std::fs::remove_file(p);
                }
                Undo::Renamed { from, to, moved, prior } => {
                    match prior {
                        Some(b) => std::fs::write(&to, b).unwrap(),
                        None => {
                            let _ = std::fs::remove_file(&to);
                        }
                    }
                    std::fs::write(from, moved).unwrap();
                }
                Undo::Unlinked { path, bytes } => std::fs::write(path, bytes).unwrap(),
            }
        }
        self.heal();
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn clear_log(&self) {
        self.log.lock().unwrap().clear();
    }

    /// A path as the log names it: relative to the root, a temporary file of `durable::replace` as `<dir>/~tmp`.
    fn name(&self, p: &Path) -> String {
        let rel = p.strip_prefix(&self.root).unwrap_or(p).to_string_lossy().into_owned();
        let file = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if file.starts_with('.') && file.ends_with(".tmp") {
            let dir = Path::new(&rel).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            return if dir.is_empty() { "~tmp".into() } else { format!("{dir}/~tmp") };
        }
        if rel.is_empty() {
            ".".into()
        } else {
            rel
        }
    }

    /// Record `op` on `p`, and say whether it fails.
    fn gate(&self, op: &'static str, p: &Path, shown: String) -> io::Result<()> {
        if *self.killed.lock().unwrap() {
            return Err(io::Error::other("the process was killed"));
        }
        let name = self.name(p);
        let mut faults = self.faults.lock().unwrap();
        let log = self.log.lock().unwrap().clone();
        for (f, seen) in faults.iter_mut() {
            if f.op == op && name == f.path && f.after.is_none_or(|l| log.iter().any(|x| x == l)) {
                *seen += 1;
                if *seen > f.nth && f.times > 0 {
                    f.times = f.times.saturating_sub(1);
                    if f.kill {
                        *self.killed.lock().unwrap() = true;
                        self.log.lock().unwrap().push(format!("{shown} KILLED"));
                        return Err(io::Error::other("the process was killed"));
                    }
                    self.log.lock().unwrap().push(format!("{shown} EIO"));
                    return Err(io::Error::from_raw_os_error(libc::EIO));
                }
            }
        }
        // Armed once its line is seen, and kept armed when the log is cleared afterwards.
        for (f, _) in faults.iter_mut() {
            if f.after == Some(shown.as_str()) {
                f.after = None;
            }
        }
        self.log.lock().unwrap().push(shown);
        Ok(())
    }
}

impl Fs for Shim {
    fn create_new(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        self.gate("create", path, format!("create {}", self.name(path)))?;
        Real.create_new(path, bytes, mode)?;
        self.pending.lock().unwrap().push(Undo::Created(path.to_path_buf()));
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.gate("rename", to, format!("rename {} {}", self.name(from), self.name(to)))?;
        let (moved, prior) = (std::fs::read(from)?, std::fs::read(to).ok());
        Real.rename(from, to)?;
        self.pending.lock().unwrap().push(Undo::Renamed { from: from.to_path_buf(), to: to.to_path_buf(), moved, prior });
        Ok(())
    }

    fn rename_noreplace(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.gate("rename", to, format!("rename {} {}", self.name(from), self.name(to)))?;
        let moved = std::fs::read(from)?;
        Real.rename_noreplace(from, to)?;
        self.pending.lock().unwrap().push(Undo::Renamed { from: from.to_path_buf(), to: to.to_path_buf(), moved, prior: None });
        Ok(())
    }

    fn unlink(&self, path: &Path) -> io::Result<()> {
        self.gate("unlink", path, format!("unlink {}", self.name(path)))?;
        let bytes = std::fs::read(path).unwrap_or_default();
        Real.unlink(path)?;
        self.pending.lock().unwrap().push(Undo::Unlinked { path: path.to_path_buf(), bytes });
        Ok(())
    }

    fn fsync_dir(&self, dir: &Path) -> io::Result<()> {
        self.gate("fsyncdir", dir, format!("fsyncdir {}", self.name(dir)))?;
        Real.fsync_dir(dir)?;
        self.pending.lock().unwrap().retain(|u| u.dir() != dir);
        Ok(())
    }

    fn fsync_file(&self, path: &Path) -> io::Result<()> {
        self.gate("fsync", path, format!("fsync {}", self.name(path)))?;
        Real.fsync_file(path)
    }

    fn note(&self, what: &str) {
        self.log.lock().unwrap().push(format!("note {what}"));
    }
}
