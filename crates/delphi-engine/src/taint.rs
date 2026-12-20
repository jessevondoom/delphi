//! The home-wide unsandboxed-launch taint (`specs/058` §27.3 item 4).
//!
//! Before any process of this home runs outside the sandbox, [`Taint::begin_launch`] writes and fsyncs the record under the home's run
//! directory, and a line in the launch ledger, under the taint's lock; a decision to launch and the record are one step, so no allow
//! is decided in between ([`Taint::check`] takes the same lock). The taint is sticky in memory for the daemon's lifetime, so editing
//! or deleting the record does not clear it. A daemon that starts reads it again: an unreadable or malformed record is set, a missing
//! one is set when the launch ledger shows an unsandboxed launch. The boot identifier clears a taint of an earlier boot; the only
//! other clearing is [`Taint::clear`] by `app_button`, refused while a launch is in flight or a tracked process group is alive.
//!
//! It stops Delphi from offering terminal allows once it launched something it cannot contain. It does not bind a same-user process
//! outside the sandbox, which can rewrite any file of the home (§27.2).

use crate::approval_input::OriginKind;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// This machine's boot identifier, or empty when it cannot be read (a taint then is never cleared by a reboot).
pub fn boot_id() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().to_string()).unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 64];
        let mut len = buf.len();
        // SAFETY: the name is a NUL-terminated literal; `buf` is writable for `len` bytes, which sysctlbyname updates.
        let rc = unsafe { libc::sysctlbyname(c"kern.bootsessionuuid".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
        if rc != 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buf[..len]).trim_end_matches('\0').trim().to_string()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        String::new()
    }
}

enum Rec {
    Missing,
    Set(String),
    Clear,
    Unreadable,
}

#[derive(Default)]
struct St {
    set: bool,
    reason: String,
    inflight: usize,
    groups: Vec<i32>,
}

/// Why an app clear was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearRefused {
    /// Only an `app_button` action clears the taint.
    NotApp,
    /// A launch is decided and not yet exited.
    InFlight,
    /// A process Delphi launched outside the sandbox, or its group, is still alive.
    Alive,
    Io(String),
}

pub struct Taint {
    path: PathBuf,
    launches: PathBuf,
    boot: String,
    st: Mutex<St>,
    seam: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    fail_write: AtomicBool,
}

/// A decided unsandboxed launch, in flight until this is dropped (when the command has exited).
pub struct LaunchGuard {
    taint: Arc<Taint>,
}

impl LaunchGuard {
    /// Track a process group the launch started.
    pub fn track(&self, pgid: i32) {
        self.taint.track(pgid);
    }

    pub fn taint(&self) -> Arc<Taint> {
        self.taint.clone()
    }
}

impl Drop for LaunchGuard {
    fn drop(&mut self) {
        let mut st = self.taint.st.lock().unwrap();
        st.inflight = st.inflight.saturating_sub(1);
    }
}

fn alive(pgid: i32) -> bool {
    // SAFETY: signal 0 only checks that the group exists.
    pgid > 1 && (unsafe { libc::killpg(pgid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Taint {
    /// The taint of `home`, read as a starting daemon reads it.
    pub fn open(home: &Path) -> Arc<Taint> {
        Self::open_on(home, boot_id())
    }

    pub(crate) fn open_on(home: &Path, boot: String) -> Arc<Taint> {
        let t = Taint {
            path: home.join("run/unsandboxed-taint.json"),
            launches: home.join("ledger/unsandboxed-launches.jsonl"),
            boot,
            st: Mutex::new(St::default()),
            seam: Mutex::new(None),
            fail_write: AtomicBool::new(false),
        };
        let (set, reason) = match t.read() {
            Rec::Set(r) => (true, r),
            Rec::Unreadable => (true, "the taint record cannot be read".into()),
            Rec::Missing if std::fs::metadata(&t.launches).is_ok_and(|m| m.len() > 0) => (true, "the home's ledger shows an unsandboxed launch and the taint record is missing".into()),
            Rec::Missing | Rec::Clear => (false, String::new()),
        };
        *t.st.lock().unwrap() = St { set, reason, ..St::default() };
        Arc::new(t)
    }

    fn read(&self) -> Rec {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Rec::Missing,
            Err(_) => return Rec::Unreadable,
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return Rec::Unreadable };
        match v["state"].as_str() {
            Some("clear") => Rec::Clear,
            Some("set") => {
                let theirs = v["boot"].as_str().unwrap_or("");
                // A reboot ends every process: a taint of another boot is cleared on read.
                if !theirs.is_empty() && !self.boot.is_empty() && theirs != self.boot {
                    Rec::Clear
                } else {
                    Rec::Set(v["reason"].as_str().unwrap_or("an unsandboxed launch").to_string())
                }
            }
            _ => Rec::Unreadable,
        }
    }

    fn write_record(&self, rec: &Value) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the taint write was made to fail"));
        }
        let dir = self.path.parent().expect("a record has a directory");
        std::fs::create_dir_all(dir)?;
        let tmp = self.path.with_extension("tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(rec.to_string().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &self.path)?;
        std::fs::File::open(dir)?.sync_all()
    }

    fn append_launch(&self, line: &Value) -> std::io::Result<()> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the launch ledger write was made to fail"));
        }
        std::fs::create_dir_all(self.launches.parent().expect("a ledger has a directory"))?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.launches)?;
        f.write_all(format!("{line}\n").as_bytes())?;
        f.sync_all()
    }

    /// Is the home tainted? `Err` carries the reason. A taint once seen stays set in memory; a record of another daemon of this home,
    /// or one that cannot be read, sets it here.
    pub fn check(&self) -> Result<(), String> {
        let mut st = self.st.lock().unwrap();
        if st.set {
            return Err(st.reason.clone());
        }
        match self.read() {
            Rec::Set(r) => st.reason = r,
            Rec::Unreadable => st.reason = "the taint record cannot be read".into(),
            Rec::Missing | Rec::Clear => return Ok(()),
        }
        st.set = true;
        Err(st.reason.clone())
    }

    /// Decide an unsandboxed launch: write and fsync the ledger line and the record, and set the taint, in one step. When either write
    /// fails the taint is set anyway and the launch must not happen.
    pub fn begin_launch(self: &Arc<Self>, why: &str) -> Result<LaunchGuard, String> {
        let wrote = {
            let mut st = self.st.lock().unwrap();
            let line = json!({"event": "launch", "boot": self.boot, "reason": why, "at": now()});
            let wrote = self.append_launch(&line).and_then(|_| self.write_record(&json!({"state": "set", "boot": self.boot, "reason": why, "at": now()})));
            st.set = true;
            st.reason = why.to_string();
            if wrote.is_ok() {
                st.inflight += 1;
            }
            wrote
        };
        wrote.map_err(|e| format!("the unsandboxed-launch taint could not be recorded, so nothing starts: {e}"))?;
        // The window between the record and the launch: a test holds it here.
        let seam = self.seam.lock().unwrap().clone();
        if let Some(f) = seam {
            f();
        }
        Ok(LaunchGuard { taint: self.clone() })
    }

    /// Track a process group of an unsandboxed launch: a clear is refused while it is alive.
    pub fn track(&self, pgid: i32) {
        self.st.lock().unwrap().groups.push(pgid);
    }

    /// Clear the taint, which only an `app_button` action may do, while no launch is in flight and no tracked process group is alive.
    /// Returns the taint's reason, which the caller records with the clear.
    pub fn clear(&self, origin: OriginKind) -> Result<String, ClearRefused> {
        if origin != OriginKind::AppButton {
            return Err(ClearRefused::NotApp);
        }
        let mut st = self.st.lock().unwrap();
        if st.inflight > 0 {
            return Err(ClearRefused::InFlight);
        }
        st.groups.retain(|g| alive(*g));
        if !st.groups.is_empty() {
            return Err(ClearRefused::Alive);
        }
        let reason = st.reason.clone();
        let _ = self.append_launch(&json!({"event": "cleared", "by": "app_button", "boot": self.boot, "reason": reason, "at": now()}));
        self.write_record(&json!({"state": "clear", "boot": self.boot, "cleared_by": "app_button", "reason": reason, "at": now()})).map_err(|e| ClearRefused::Io(e.to_string()))?;
        st.set = false;
        st.reason.clear();
        Ok(reason)
    }

    /// Test seams: a pause between the record and the launch, and a failing write.
    #[doc(hidden)]
    pub fn set_seam(&self, f: Option<Arc<dyn Fn() + Send + Sync>>) {
        *self.seam.lock().unwrap() = f;
    }

    #[doc(hidden)]
    pub fn fail_writes(&self, on: bool) {
        self.fail_write.store(on, Ordering::SeqCst);
    }

    /// The record's path, for the tests that edit it.
    #[doc(hidden)]
    pub fn record_path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_is_recorded_before_it_starts_and_the_taint_is_sticky_until_the_app_clears_it() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "boot-1".into());
        assert!(t.check().is_ok());
        let g = t.begin_launch("[exec] sandbox is off").unwrap();
        assert!(d.path().join("run/unsandboxed-taint.json").exists());
        std::fs::remove_file(t.record_path()).unwrap();
        assert!(t.check().is_err(), "deleting the record does not clear a running daemon's taint");
        std::fs::write(t.record_path(), "{\"state\":\"clear\"}").unwrap();
        assert!(t.check().is_err(), "nor does rewriting it");
        assert_eq!(t.clear(OriginKind::TtyConfirm), Err(ClearRefused::NotApp));
        assert_eq!(t.clear(OriginKind::AppButton), Err(ClearRefused::InFlight));
        g.track(i32::MAX - 5);
        drop(g);
        assert_eq!(t.clear(OriginKind::AppButton).unwrap(), "[exec] sandbox is off");
        assert!(t.check().is_ok());
    }

    #[test]
    fn a_failed_write_starts_nothing_and_leaves_the_home_tainted() {
        let d = tempfile::tempdir().unwrap();
        let t = Taint::open_on(d.path(), "b".into());
        t.fail_writes(true);
        assert!(t.begin_launch("x").is_err());
        assert!(t.check().is_err());
    }

    #[test]
    fn a_restart_reads_the_record_and_the_ledger_and_a_reboot_clears() {
        let d = tempfile::tempdir().unwrap();
        let first = Taint::open_on(d.path(), "b1".into());
        drop(first.begin_launch("off").unwrap());
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a restart in the same boot");
        assert!(Taint::open_on(d.path(), "b2".into()).check().is_ok(), "another boot: cleared on read");
        std::fs::remove_file(d.path().join("run/unsandboxed-taint.json")).unwrap();
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a deleted record where the ledger shows a launch");
        std::fs::create_dir_all(d.path().join("run")).unwrap();
        std::fs::write(d.path().join("run/unsandboxed-taint.json"), "not json").unwrap();
        assert!(Taint::open_on(d.path(), "b1".into()).check().is_err(), "a malformed record");
        let fresh = tempfile::tempdir().unwrap();
        assert!(Taint::open_on(fresh.path(), "b".into()).check().is_ok(), "a home that never launched outside the sandbox");
    }

    #[test]
    fn another_daemon_of_the_home_taints_this_one_and_a_live_group_blocks_the_clear() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (Taint::open_on(d.path(), "b".into()), Taint::open_on(d.path(), "b".into()));
        let g = a.begin_launch("off").unwrap();
        assert!(b.check().is_err());
        g.track(unsafe { libc::getpgrp() });
        drop(g);
        assert_eq!(a.clear(OriginKind::AppButton), Err(ClearRefused::Alive), "the test's own group is alive");
    }
}
