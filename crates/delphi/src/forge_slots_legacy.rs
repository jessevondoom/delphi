//! The legacy `BUILD-SLOTS.md` report (spec 135 §25, amendment 135-A11, slice A11-S1): the register is the only count, so a
//! hand-kept `BUILD-SLOTS.md` is reported by `slot status` and `delphi doctor`, never counted and never written.
//!
//! - Admission (`slot take`, `heavy start`, the finisher's slot, every gated start) never calls anything here (§25.2 item 3).
//! - The file is read only for the report: a regular file, opened without following links and without blocking, at most 64 KiB,
//!   within a 50 ms deadline, in a detached reader thread, with at most one read in flight per [`Probe`] (one per process for
//!   the commands), and never while this thread holds the register lock (§25.2 item 4; [`Probe::report`] asserts it at entry).
//! - Nothing here writes, edits or deletes the file.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, mpsc};
use std::time::Duration;

/// At most this many bytes of the file are read (§25.2 item 4).
pub const MAX_BYTES: usize = 64 * 1024;
/// The report stops waiting for the read after this long and shows `unreadable (timeout)` (§25.2 item 4).
pub const DEADLINE: Duration = Duration::from_millis(50);

/// A build line of the legacy file: `[- ]<cli>: <slice> start HH:MM[ anything]` (§23.2.7's parser, §23.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legacy {
    pub cli: String,
    pub slice: String,
    /// The start, in minutes after local midnight.
    pub start_min: u32,
}

fn hhmm(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':')?;
    if t.len() > 5 || h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// One build line, or `None`.
pub fn legacy_line(l: &str) -> Option<Legacy> {
    let l = l.strip_prefix("- ").unwrap_or(l);
    let (cli, rest) = l.split_once(": ")?;
    if cli.is_empty() || cli.len() > 40 || !cli.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        return None;
    }
    let idx: Vec<usize> = rest.match_indices(" start ").map(|(i, _)| i).collect();
    idx.into_iter().rev().find_map(|i| {
        let slice = rest[..i].trim();
        let start = rest[i + 7..].split_whitespace().next().and_then(hhmm)?;
        (!slice.is_empty()).then(|| Legacy { cli: cli.to_string(), slice: slice.to_string(), start_min: start })
    })
}

/// The build lines of a `BUILD-SLOTS.md` text (headings and blank lines skipped).
pub fn legacy_lines(text: &str) -> Vec<Legacy> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(legacy_line).collect()
}

/// The build lines that have not lapsed at `now`: a line gives only its start (local wall-clock time), so it lapses, as an
/// entry does (§19.4 item 1), at twice `slot_expect` after it. A start later in the day than now is read as yesterday's.
pub fn live_count(text: &str, now: i64, expect_min: u32) -> usize {
    let local = now + delphi_core::time::local_offset_secs(now);
    let now_min = (local.rem_euclid(86_400) / 60) as i64;
    legacy_lines(text).iter().filter(|l| (now_min - l.start_min as i64).rem_euclid(1440) < 2 * expect_min as i64).count()
}

/// What the report says (§25.2 item 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// No file configured, or none at the configured path: nothing shown, no legacy fields.
    Absent,
    /// A readable file with this many live lines.
    Lines(usize),
    /// A file that failed a check, could not be read, or did not answer within the deadline.
    Unreadable(String),
}

impl Report {
    /// The one report line, or `None` with no file.
    pub fn line(&self) -> Option<String> {
        match self {
            Report::Absent => None,
            Report::Lines(n) => Some(format!("legacy: {} live lines, not counted: move to delphi forge slot take", n)),
            Report::Unreadable(why) => Some(format!("legacy: unreadable ({}), not counted", why)),
        }
    }

    /// The `--json` fields: `legacy_counted: false` whenever a file is present, `legacy_lines` a number or `null` with
    /// `legacy_error`; nothing with no file.
    pub fn add_json(&self, doc: &mut Map<String, Value>) {
        match self {
            Report::Absent => {}
            Report::Lines(n) => {
                doc.insert("legacy_counted".into(), json!(false));
                doc.insert("legacy_lines".into(), json!(n));
            }
            Report::Unreadable(why) => {
                doc.insert("legacy_counted".into(), json!(false));
                doc.insert("legacy_lines".into(), Value::Null);
                doc.insert("legacy_error".into(), json!(why));
            }
        }
    }
}

/// How the file is read: the real filesystem, or a fake in tests. `None` means no file is there.
pub trait LegacyFs: Send + Sync {
    fn read(&self, path: &Path) -> Option<Result<Vec<u8>, String>>;
}

/// The real read: a regular file (a symlink, FIFO, socket or directory is refused from its own metadata, so nothing blocks),
/// opened with `O_NOFOLLOW | O_NONBLOCK`, checked again on the open descriptor, and read to at most 64 KiB.
pub struct RealFs;

impl LegacyFs for RealFs {
    fn read(&self, path: &Path) -> Option<Result<Vec<u8>, String>> {
        use std::io::Read;
        let md = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => return Some(Err(e.kind().to_string())),
        };
        let ft = md.file_type();
        if ft.is_symlink() {
            return Some(Err("a symbolic link".into()));
        }
        if !ft.is_file() {
            return Some(Err("not a regular file".into()));
        }
        if md.len() > MAX_BYTES as u64 {
            return Some(Err("over 64 KiB".into()));
        }
        let mut o = std::fs::OpenOptions::new();
        o.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let f = match o.open(path) {
            Ok(f) => f,
            Err(e) => return Some(Err(e.kind().to_string())),
        };
        match f.metadata() {
            Ok(m) if m.file_type().is_file() => {}
            Ok(_) => return Some(Err("not a regular file".into())),
            Err(e) => return Some(Err(e.kind().to_string())),
        }
        let mut buf = Vec::new();
        if let Err(e) = f.take(MAX_BYTES as u64 + 1).read_to_end(&mut buf) {
            return Some(Err(e.kind().to_string()));
        }
        if buf.len() > MAX_BYTES {
            return Some(Err("over 64 KiB".into()));
        }
        Some(Ok(buf))
    }
}

#[cfg(test)]
thread_local! {
    /// A read spy for the tests (§25.4 AC-A11-1): how many reports this thread has asked for.
    static PROBES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many legacy reports this thread has asked for.
#[cfg(test)]
pub fn probes_on_this_thread() -> u64 {
    PROBES.with(|c| c.get())
}

/// The reader gate: at most one read in flight. A read that never returns keeps its one detached thread and holds the gate,
/// so later reports show the timeout line at once and reads cannot pile up in a long-lived process (§25.2 item 4).
#[derive(Default)]
pub struct Probe {
    in_flight: Arc<AtomicBool>,
}

/// The process's one probe, for the commands.
pub static PROBE: LazyLock<Probe> = LazyLock::new(Probe::default);

impl Probe {
    /// The report for the file at `path` (`None`: not configured). Panics when this thread holds the register lock: the
    /// caller-side assertion of §25.4 AC-A11-3, so a report path that reads under the lock fails its tests.
    pub fn report(&self, path: Option<&Path>, fs: Arc<dyn LegacyFs>, deadline: Duration, now: i64, expect_min: u32) -> Report {
        assert!(!crate::forge_heavy::register_lock_held(), "the legacy BUILD-SLOTS.md probe was called while holding the register lock (spec 135 §25.2 item 4)");
        #[cfg(test)]
        PROBES.with(|c| c.set(c.get() + 1));
        let Some(path) = path else { return Report::Absent };
        if self.in_flight.swap(true, Ordering::SeqCst) {
            return Report::Unreadable("timeout".into());
        }
        let (tx, rx) = mpsc::channel();
        let (gate, p): (Arc<AtomicBool>, PathBuf) = (self.in_flight.clone(), path.to_path_buf());
        let spawned = std::thread::Builder::new().name("legacy-slots-read".into()).spawn(move || {
            let r = fs.read(&p);
            gate.store(false, Ordering::SeqCst);
            let _ = tx.send(r);
        });
        if spawned.is_err() {
            self.in_flight.store(false, Ordering::SeqCst);
            return Report::Unreadable("no reader thread".into());
        }
        match rx.recv_timeout(deadline) {
            Ok(None) => Report::Absent,
            Ok(Some(Err(why))) => Report::Unreadable(why),
            Ok(Some(Ok(bytes))) => match String::from_utf8(bytes) {
                Ok(t) => Report::Lines(live_count(&t, now, expect_min)),
                Err(_) => Report::Unreadable("not UTF-8".into()),
            },
            Err(mpsc::RecvTimeoutError::Timeout) => Report::Unreadable("timeout".into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => Report::Unreadable("the reader failed".into()),
        }
    }
}

/// The report for the commands: the process's probe, the real filesystem, the 50 ms deadline.
pub fn report(cfg: &crate::forge_slots::Config, now: i64) -> Report {
    PROBE.report(cfg.legacy_slots_file.as_deref(), Arc::new(RealFs), DEADLINE, now, cfg.slot_expect_min.0)
}
