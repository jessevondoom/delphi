//! Time-based one-time passwords (RFC 6238; HMAC-SHA1, 6 digits, 30-second steps) — the second factor a relay needs
//! to approve a Red action (`specs/014` §7).
//!
//! SHA-1 is what authenticator apps use by default, and HMAC-SHA1 is not weakened by SHA-1's collision problems. The
//! secret lives with the operator's credentials (keychain, env, helper), never in a file. The daemon checks the code;
//! the relay only forwards it, so a compromised relay or mailbox cannot approve anything without the operator's phone.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const STEP_SECS: u64 = 30;
pub const DIGITS: usize = 6;
/// A code is accepted from one step before to one step after the current one, for clock drift.
pub const WINDOW: u64 = 1;
/// This many wrong codes within [`LOCKOUT_SECS`] lock step-up out for that long.
pub const MAX_FAILURES: usize = 5;
pub const LOCKOUT_SECS: u64 = 300;

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// RFC 4648 base32, without padding.
pub fn base32_encode(bytes: &[u8]) -> String {
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0u32);
    for b in bytes {
        buf = (buf << 8) | *b as u32;
        bits += 8;
        while bits >= 5 {
            out.push(B32[((buf >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(B32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Decodes base32 as authenticator apps show it: any case, spaces and dashes ignored, padding optional.
pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut buf, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in s.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '=') {
        let v = B32.iter().position(|b| *b as char == c.to_ascii_uppercase())? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            out.push((buf >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    Some(out)
}

/// RFC 4226 HOTP, truncated to `digits` decimal digits.
pub fn hotp(secret: &[u8], counter: u64, digits: u32) -> u32 {
    let mut m = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("HMAC accepts any key length");
    m.update(&counter.to_be_bytes());
    let h = m.finalize().into_bytes();
    let o = (h[h.len() - 1] & 0x0f) as usize;
    let n = ((h[o] as u32 & 0x7f) << 24) | ((h[o + 1] as u32) << 16) | ((h[o + 2] as u32) << 8) | h[o + 3] as u32;
    n % 10u32.pow(digits)
}

/// The code for a moment, zero-padded to six digits.
pub fn code_at(secret: &[u8], unix_secs: u64) -> String {
    format!("{:0width$}", hotp(secret, unix_secs / STEP_SECS, DIGITS as u32), width = DIGITS)
}

/// Does `code` match the secret within the drift window? Returns the step it matched.
pub fn matching_step(secret: &[u8], code: &str, unix_secs: u64) -> Option<u64> {
    if code.len() != DIGITS || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now = unix_secs / STEP_SECS;
    let mut found = None;
    // Every step in the window is compared, so how long this takes does not say which one matched.
    for step in now.saturating_sub(WINDOW)..=now + WINDOW {
        let expect = format!("{:0width$}", hotp(secret, step, DIGITS as u32), width = DIGITS);
        let same = expect.bytes().zip(code.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
        if same {
            found = Some(step);
        }
    }
    found
}

/// A fresh 160-bit secret.
pub fn new_secret() -> std::io::Result<Vec<u8>> {
    let mut b = [0u8; 20];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.to_vec())
}

/// What an authenticator app scans or imports.
pub fn otpauth_uri(account: &str, issuer: &str, secret: &[u8]) -> String {
    let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect::<String>();
    format!("otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}", enc(issuer), enc(account), base32_encode(secret), enc(issuer), DIGITS, STEP_SECS)
}

#[derive(Debug, PartialEq, Eq)]
pub enum StepUpError {
    /// Too many wrong codes recently: nothing is accepted for this many more seconds.
    Locked { retry_in_secs: u64 },
    /// The code does not match.
    Wrong,
    /// The code was already used.
    Replayed,
    /// The replay and lockout state could not be saved, so nothing is accepted.
    Unavailable,
}

impl std::fmt::Display for StepUpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StepUpError::Locked { retry_in_secs } => write!(f, "too many wrong codes; step-up is locked for {} more seconds", retry_in_secs),
            StepUpError::Wrong => write!(f, "that authenticator code is wrong"),
            StepUpError::Replayed => write!(f, "that authenticator code was already used; wait for the next one"),
            StepUpError::Unavailable => {
                write!(f, "step-up cannot record its state, so it approves nothing")
            }
        }
    }
}

/// The stateful half: a code works once, and wrong guesses are rationed. With a state file (`Verifier::persistent`)
/// both survive a restart; the file is written atomically (0600) and holds only what the code window still needs.
/// A state file that exists but cannot be read or parsed fails closed: step-up is locked for [`LOCKOUT_SECS`] from the
/// first check, never started empty. The same holds when the file has been deleted after its first creation (a marker beside it records that it existed) (`specs/014` amendment 014-A1, REV-SEC-09).
///
/// Three records say the state was armed: the state file, the marker beside it, and (when the state lives in a Delphi workspace,
/// `<home>/workspaces/<name>/local/totp-state`) an ANCHOR under `<home>/operator/`, a place nothing else here writes. The state is trusted
/// only when the file and the marker are both present. Any other combination fails closed (locked from the first check, then re-armed): the
/// file without the marker, the marker without the file, and, with the anchor, both deleted. **Accepted limit:** a process running as the
/// same user that deletes all three (the file, the marker and the anchor) gets a clean start and resets the five-per-300-seconds rationing;
/// it can also read the authenticator secret from the login keychain (see `specs/092`, known limits), so this closes the accidental and the
/// partial deletion, not that process. The same class, equally accepted: restoring an OLDER copy of the state file with the marker and the
/// anchor intact, and deleting `operator/` together with the file and the marker.
#[derive(Default)]
pub struct Verifier {
    used: Mutex<HashSet<u64>>,
    failures: Mutex<VecDeque<u64>>,
    path: Option<PathBuf>,
    distrust: Mutex<bool>,
}

const MAX_STATE_BYTES: u64 = 16 * 1024;

impl Verifier {
    /// A verifier that keeps its replay and lockout state in `path`.
    pub fn persistent(path: PathBuf) -> Verifier {
        remove_stale_temps(&path);
        let v = Verifier { path: Some(path.clone()), ..Default::default() };
        // Serialized with every other opener and checker, so a first run in one process is never seen half made by another.
        let _arming = lock_beside(&path).ok();
        let (marker, anchor) = (marker_of(&path), anchor_of(&path));
        let marker_there = marker.exists();
        let anchor_there = anchor.as_ref().is_some_and(|a| a.exists());
        match read_state(&path) {
            Ok(Some((used, failures))) => {
                *v.used.lock().unwrap() = used;
                *v.failures.lock().unwrap() = failures;
                // A state file with no marker beside it is not how this code leaves things (the marker is written first): fail closed.
                if !marker_there {
                    *v.distrust.lock().unwrap() = true;
                }
            }
            Ok(None) => {
                // No file. A first run (no marker, no anchor) creates all three. A marker or an anchor without the file means the state
                // was deleted, which is treated like corruption, not like a clean start.
                let first_run = !marker_there && !anchor_there;
                if !first_run || arm(&marker, anchor.as_deref()).is_err() || v.save(&HashSet::new(), &VecDeque::new()).is_err() {
                    *v.distrust.lock().unwrap() = true;
                }
            }
            Err(()) => *v.distrust.lock().unwrap() = true,
        }
        // The anchor lost alone is made again (it is a copy of "armed", not a reset); the other combinations were handled above.
        if !*v.distrust.lock().unwrap() {
            if let Some(a) = anchor.as_deref() {
                if !a.exists() {
                    let _ = write_anchor(a);
                }
            }
        }
        v
    }

    /// Check a code. With a state file, the check runs under an advisory lock beside the file and first **merges** what the
    /// file holds (spent steps and failures written by any other process that shares it, such as the daemon and `delphi test
    /// authorize`) into memory, so a code spent anywhere is spent everywhere and one process's save cannot erase another's.
    pub fn check(&self, secret: &[u8], code: &str, now_secs: u64) -> Result<(), StepUpError> {
        let _guard = match &self.path {
            Some(p) => Some(lock_beside(p).map_err(|_| StepUpError::Unavailable)?),
            None => None,
        };
        let mut failures = self.failures.lock().unwrap();
        let mut used = self.used.lock().unwrap();
        if let Some(p) = &self.path {
            match read_state(p) {
                Ok(Some((u, f))) => {
                    used.extend(u);
                    // A multiset union: the same second can hold several failures, and none seen by either side is lost.
                    let mut from_file: std::collections::BTreeMap<u64, usize> = Default::default();
                    for t in f {
                        *from_file.entry(t).or_default() += 1;
                    }
                    for (t, n) in from_file {
                        let have = failures.iter().filter(|x| **x == t).count();
                        for _ in have..n {
                            failures.push_back(t);
                        }
                    }
                    failures.make_contiguous().sort_unstable();
                }
                Ok(None) => {}
                Err(()) => *self.distrust.lock().unwrap() = true,
            }
        }
        self.check_merged(secret, code, now_secs, &mut failures, &mut used)
    }

    fn check_merged(&self, secret: &[u8], code: &str, now_secs: u64, failures: &mut VecDeque<u64>, used: &mut HashSet<u64>) -> Result<(), StepUpError> {
        if std::mem::take(&mut *self.distrust.lock().unwrap()) {
            failures.clear();
            failures.extend(std::iter::repeat_n(now_secs, MAX_FAILURES));
            let _ = self.save(used, failures);
            // Locked from this check on; armed again, so the next opener finds a complete, trusted set and the lockout runs its course.
            if let Some(p) = &self.path {
                let _ = arm(&marker_of(p), anchor_of(p).as_deref());
            }
        }
        while failures.front().is_some_and(|t| now_secs.saturating_sub(*t) >= LOCKOUT_SECS) {
            failures.pop_front();
        }
        if failures.len() >= MAX_FAILURES {
            let last = *failures.back().unwrap_or(&now_secs);
            return Err(StepUpError::Locked { retry_in_secs: LOCKOUT_SECS.saturating_sub(now_secs.saturating_sub(last)).max(1) });
        }
        let Some(step) = matching_step(secret, code, now_secs) else {
            failures.push_back(now_secs);
            self.save(used, failures).map_err(|_| StepUpError::Unavailable)?;
            return Err(StepUpError::Wrong);
        };
        used.retain(|s| *s + 2 * WINDOW + 1 >= now_secs / STEP_SECS);
        if !used.insert(step) {
            return Err(StepUpError::Replayed);
        }
        failures.clear();
        self.save(used, failures).map_err(|_| StepUpError::Unavailable)
    }

    fn save(&self, used: &HashSet<u64>, failures: &VecDeque<u64>) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut text = String::from("delphi-totp-state 1\n");
        let mut steps: Vec<_> = used.iter().collect();
        steps.sort();
        for s in steps {
            text.push_str(&format!("used {}\n", s));
        }
        for t in failures {
            text.push_str(&format!("fail {}\n", t));
        }
        // A fresh, exclusively created temp file (O_EXCL never follows a planted symlink), forced to 0600.
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = temp_prefix(path).with_extra(format!("{}.{}.{}", std::process::id(), nanos, SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        let mut f = opts.open(&tmp)?;
        let done = (|| {
            #[cfg(unix)]
            f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
            std::io::Write::write_all(&mut f, text.as_bytes())?;
            f.sync_all()?;
            std::fs::rename(&tmp, path)
        })();
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }
}

/// An exclusive advisory lock on `<state file>.lock`, released when the returned file is dropped.
fn lock_beside(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::io::AsRawFd;
    let mut n = path.file_name().unwrap_or_default().to_os_string();
    n.push(".lock");
    let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path.with_file_name(n))?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(f)
}

/// The anchor of a state file inside a Delphi home: `<home>/operator/totp-armed`, for a state at `<home>/workspaces/<name>/local/totp-state`.
/// `None` for any other place (a test directory, a state kept elsewhere), which then has the file and the marker only.
fn anchor_of(path: &Path) -> Option<PathBuf> {
    let local = path.parent()?;
    let ws = local.parent()?;
    let workspaces = ws.parent()?;
    if local.file_name()? != "local" || workspaces.file_name()? != "workspaces" {
        return None;
    }
    let home = workspaces.parent()?;
    let operator = home.join("operator");
    operator.is_dir().then(|| operator.join("totp-armed"))
}

/// Write the anchor without following a symlink (a dangling one would create its target): `O_NOFOLLOW`, then the opened file must be a
/// regular file owned by this user.
fn write_anchor(a: &Path) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(a)?;
    let m = f.metadata()?;
    // SAFETY: geteuid has no preconditions.
    if !m.is_file() || m.uid() != unsafe { libc::geteuid() } {
        return Err(std::io::Error::other("the anchor is not a regular file of this user"));
    }
    f.write_all(b"armed\n")
}

/// Write the marker, then the anchor (the marker first, so a state file never exists without one).
fn arm(marker: &Path, anchor: Option<&Path>) -> std::io::Result<()> {
    std::fs::write(marker, b"armed\n")?;
    if let Some(a) = anchor {
        write_anchor(a)?;
    }
    Ok(())
}

fn marker_of(path: &Path) -> PathBuf {
    let mut n = path.file_name().unwrap_or_default().to_os_string();
    n.push(".armed");
    path.with_file_name(n)
}

struct TempName(PathBuf);

impl TempName {
    fn with_extra(self, extra: String) -> PathBuf {
        let mut n = self.0.file_name().unwrap_or_default().to_os_string();
        n.push(&extra);
        self.0.with_file_name(n)
    }
}

/// `<state file>.tmp.`: every temp file this verifier makes starts with it.
fn temp_prefix(path: &Path) -> TempName {
    let mut n = path.file_name().unwrap_or_default().to_os_string();
    n.push(".tmp.");
    TempName(path.with_file_name(n))
}

/// Remove temp files a crash left behind; unlinking never follows a symlink.
fn remove_stale_temps(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return;
    };
    let prefix = format!("{}.tmp.", name);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// `Ok(None)`: no file yet. `Err`: present but unusable.
#[allow(clippy::type_complexity)]
fn read_state(path: &Path) -> Result<Option<(HashSet<u64>, VecDeque<u64>)>, ()> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    if meta.len() > MAX_STATE_BYTES {
        return Err(());
    }
    let text = std::fs::read_to_string(path).map_err(|_| ())?;
    let mut lines = text.lines();
    if lines.next() != Some("delphi-totp-state 1") {
        return Err(());
    }
    let (mut used, mut failures) = (HashSet::new(), VecDeque::new());
    for l in lines {
        match l.split_once(' ') {
            Some(("used", n)) => used.insert(n.parse::<u64>().map_err(|_| ())?),
            Some(("fail", n)) => {
                failures.push_back(n.parse::<u64>().map_err(|_| ())?);
                true
            }
            _ => return Err(()),
        };
    }
    Ok(Some((used, failures)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_SECRET: &[u8] = b"12345678901234567890";

    #[test]
    fn it_matches_the_rfc_6238_sha1_test_vectors() {
        // RFC 6238 Appendix B (SHA-1, 8 digits); the last six digits are the 6-digit code.
        for (t, eight) in [(59u64, "94287082"), (1111111109, "07081804"), (1111111111, "14050471"), (1234567890, "89005924"), (2000000000, "69279037"), (20000000000, "65353130")] {
            assert_eq!(format!("{:08}", hotp(RFC_SECRET, t / 30, 8)), eight, "t={}", t);
            assert_eq!(code_at(RFC_SECRET, t), eight[2..], "t={}", t);
        }
    }

    #[test]
    fn it_matches_the_rfc_4226_hotp_vectors() {
        let expect = ["755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583", "399871", "520489"];
        for (i, e) in expect.iter().enumerate() {
            assert_eq!(format!("{:06}", hotp(RFC_SECRET, i as u64, 6)), *e);
        }
    }

    #[test]
    fn base32_round_trips_and_reads_what_authenticator_apps_show() {
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
        assert_eq!(base32_decode("MZXW6YTBOI").unwrap(), b"foobar");
        assert_eq!(base32_decode("mzxw 6ytb-oi==").unwrap(), b"foobar", "case, spaces, dashes and padding are ignored");
        assert!(base32_decode("MZXW1").is_none(), "1 is not a base32 digit");
        for len in 0..40 {
            let b: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(base32_decode(&base32_encode(&b)).unwrap(), b, "{} bytes", len);
        }
    }

    #[test]
    fn a_code_is_accepted_one_step_either_side_and_no_further() {
        let t = 1_700_000_000u64;
        for (dt, ok) in [(0i64, true), (-30, true), (30, true), (-60, false), (60, false)] {
            let code = code_at(RFC_SECRET, (t as i64 + dt) as u64);
            assert_eq!(matching_step(RFC_SECRET, &code, t).is_some(), ok, "dt={}", dt);
        }
        for bad in ["", "12345", "1234567", "12345a", " 12345", "١٢٣٤٥٦"] {
            assert!(matching_step(RFC_SECRET, bad, t).is_none(), "{:?}", bad);
        }
    }

    #[test]
    fn a_code_works_once_and_wrong_guesses_are_rationed() {
        let v = Verifier::default();
        let t = 1_700_000_000u64;
        let code = code_at(RFC_SECRET, t);
        assert_eq!(v.check(RFC_SECRET, &code, t), Ok(()));
        assert_eq!(v.check(RFC_SECRET, &code, t + 5), Err(StepUpError::Replayed), "the same code cannot be used twice");
        assert_eq!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + 30), t + 30), Ok(()), "the next step's code is a different code");
        // Five wrong codes lock it out, even for the right code, until the lockout passes.
        let v = Verifier::default();
        for i in 0..MAX_FAILURES {
            assert_eq!(v.check(RFC_SECRET, "000000", t + i as u64), Err(StepUpError::Wrong));
        }
        assert!(matches!(v.check(RFC_SECRET, &code, t + 10), Err(StepUpError::Locked { retry_in_secs }) if retry_in_secs > 200), "locked even for the right code");
        assert_eq!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + LOCKOUT_SECS + 10), t + LOCKOUT_SECS + 10), Ok(()), "and open again afterwards");
    }

    #[test]
    fn replay_and_lockout_survive_a_restart_and_a_bad_state_file_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("totp-state");
        let t = 1_700_000_000u64;
        let code = code_at(RFC_SECRET, t);
        assert_eq!(Verifier::persistent(path.clone()).check(RFC_SECRET, &code, t), Ok(()));
        let v = Verifier::persistent(path.clone());
        assert_eq!(v.check(RFC_SECRET, &code, t + 5), Err(StepUpError::Replayed), "a used code stays used after a reload");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&path).unwrap().permissions()) & 0o777, 0o600);
        for i in 0..MAX_FAILURES {
            assert_eq!(v.check(RFC_SECRET, "000000", t + 40 + i as u64), Err(StepUpError::Wrong));
        }
        let v = Verifier::persistent(path.clone());
        let fresh = code_at(RFC_SECRET, t + 90);
        assert!(matches!(v.check(RFC_SECRET, &fresh, t + 90), Err(StepUpError::Locked { .. })), "the lockout survives a reload");
        for junk in ["garbage", "delphi-totp-state 1\nused x\n"] {
            std::fs::write(&path, junk).unwrap();
            let v = Verifier::persistent(path.clone());
            assert!(matches!(v.check(RFC_SECRET, &fresh, t + 90), Err(StepUpError::Locked { .. })), "a corrupt file starts locked, not empty: {}", junk);
            assert_eq!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + 90 + LOCKOUT_SECS), t + 90 + LOCKOUT_SECS), Ok(()), "and opens when the window passes");
        }
    }

    #[test]
    fn a_deleted_state_file_fails_closed_and_stale_or_planted_temp_files_are_not_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("totp-state");
        let t = 1_700_000_000u64;
        let code = code_at(RFC_SECRET, t);
        assert_eq!(Verifier::persistent(path.clone()).check(RFC_SECRET, &code, t), Ok(()), "a first run starts clean and creates the file");
        assert!(path.exists());
        std::fs::remove_file(&path).unwrap();
        let v = Verifier::persistent(path.clone());
        assert!(matches!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + 90), t + 90), Err(StepUpError::Locked { .. })), "deleting the file does not reset anything");
        // A stale 0644 temp and a symlink at a temp name are removed, never followed or kept.
        let victim = dir.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        let stale = dir.path().join("totp-state.tmp.1.2.3");
        std::fs::write(&stale, "old").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, dir.path().join("totp-state.tmp.9.9.9")).unwrap();
        let v = Verifier::persistent(path.clone());
        assert!(!stale.exists() && std::fs::symlink_metadata(dir.path().join("totp-state.tmp.9.9.9")).is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep", "the symlink target was not touched");
        let _ = v.check(RFC_SECRET, "000000", t);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        let leftovers = std::fs::read_dir(dir.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".tmp.")).count();
        assert_eq!(leftovers, 0, "no temp file is left behind");
    }

    /// A state in a Delphi-shaped home: `<home>/workspaces/w/local/totp-state` with `<home>/operator/` beside it.
    fn homed() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("workspaces/w/local")).unwrap();
        std::fs::create_dir_all(dir.path().join("operator")).unwrap();
        let path = dir.path().join("workspaces/w/local/totp-state");
        (dir, path)
    }

    /// Arm a state (one wrong guess), then let `tamper` delete things; is the next verifier locked out for a VALID code?
    fn locked_after(path: &Path, tamper: impl Fn(&Path)) -> bool {
        let t = 1_700_000_000u64;
        let _ = Verifier::persistent(path.to_path_buf()).check(RFC_SECRET, "000000", t);
        tamper(path);
        let v = Verifier::persistent(path.to_path_buf());
        matches!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + 90), t + 90), Err(StepUpError::Locked { .. }))
    }

    #[test]
    fn every_partial_deletion_of_the_armed_state_fails_closed() {
        let rm = |p: &Path| {
            let _ = std::fs::remove_file(p);
        };
        let (_d, path) = homed();
        let anchor = anchor_of(&path).expect("a home-shaped path has an anchor");
        assert!(anchor.ends_with("operator/totp-armed"));
        // the file alone
        assert!(locked_after(&path, |p| rm(p)), "the file deleted");
        // the marker alone (the file remains)
        let (_d, path) = homed();
        assert!(locked_after(&path, |p| rm(&marker_of(p))), "the marker deleted");
        // the file and the marker, with the anchor left: the pair deleted is not a clean start
        let (_d, path) = homed();
        assert!(
            locked_after(&path, |p| {
                rm(p);
                rm(&marker_of(p));
            }),
            "the file and the marker deleted, the anchor remains"
        );
        // the file and the anchor, with the marker left
        let (_d, path) = homed();
        assert!(
            locked_after(&path, |p| {
                rm(p);
                rm(&anchor_of(p).unwrap());
            }),
            "the file and the anchor deleted, the marker remains"
        );
        // the anchor alone is only made again: the state keeps its history (a replayed code is still a replay)
        let (_d, path) = homed();
        let t = 1_700_000_000u64;
        let code = code_at(RFC_SECRET, t);
        assert_eq!(Verifier::persistent(path.clone()).check(RFC_SECRET, &code, t), Ok(()));
        rm(&anchor_of(&path).unwrap());
        let v = Verifier::persistent(path.clone());
        assert!(anchor_of(&path).unwrap().exists(), "an anchor lost alone is written again");
        assert_eq!(v.check(RFC_SECRET, &code, t), Err(StepUpError::Replayed));
    }

    #[test]
    fn a_state_that_failed_closed_runs_its_lockout_and_is_trusted_again_not_locked_forever() {
        let (_d, path) = homed();
        let t = 1_700_000_000u64;
        let _ = Verifier::persistent(path.clone()).check(RFC_SECRET, "000000", t);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(marker_of(&path));
        let v = Verifier::persistent(path.clone());
        assert!(matches!(v.check(RFC_SECRET, &code_at(RFC_SECRET, t + 1), t + 1), Err(StepUpError::Locked { .. })));
        // re-armed: after the lockout, a fresh opener finds a complete set and accepts a valid code
        let later = t + LOCKOUT_SECS + 60;
        assert_eq!(Verifier::persistent(path.clone()).check(RFC_SECRET, &code_at(RFC_SECRET, later), later), Ok(()));
    }

    // ACCEPTED LIMIT, asserted so that it is stated and not forgotten: a process of the same user that deletes the file, the marker AND the
    // anchor gets a clean start. The same process can read the authenticator secret from the login keychain (specs/092, known limits).
    #[test]
    fn deleting_the_file_the_marker_and_the_anchor_together_is_the_accepted_limit_and_resets_the_rationing() {
        let (_d, path) = homed();
        assert!(!locked_after(&path, |p| {
            let _ = std::fs::remove_file(p);
            let _ = std::fs::remove_file(marker_of(p));
            let _ = std::fs::remove_file(anchor_of(p).unwrap());
        }));
    }

    #[test]
    fn the_anchor_is_never_written_through_a_symlink() {
        let (d, path) = homed();
        let anchor = anchor_of(&path).unwrap();
        let victim = d.path().join("created-by-a-followed-link");
        std::os::unix::fs::symlink(&victim, &anchor).unwrap();
        assert!(write_anchor(&anchor).is_err(), "a dangling symlink at the anchor path is refused");
        assert!(!victim.exists(), "its target was not created");
        // arming through the verifier refuses the same way and fails closed
        let v = Verifier::persistent(path.clone());
        assert!(matches!(v.check(RFC_SECRET, &code_at(RFC_SECRET, 1_700_000_000), 1_700_000_000), Err(StepUpError::Locked { .. })));
        assert!(!victim.exists());
        // a plain path is written, as 0600
        let (_d2, p2) = homed();
        let a2 = anchor_of(&p2).unwrap();
        write_anchor(&a2).unwrap();
        assert_eq!(std::fs::read(&a2).unwrap(), b"armed\n");
    }

    #[test]
    fn a_state_outside_a_home_has_the_file_and_the_marker_and_no_anchor() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("totp-state");
        assert_eq!(anchor_of(&path), None);
        assert!(locked_after(&path, |p| {
            let _ = std::fs::remove_file(p);
        }));
    }

    // Two processes (the daemon and `delphi test authorize`) share one state file: a code spent in either is spent in both, and
    // neither one's save erases the other's spent steps or failures.
    #[test]
    fn two_verifiers_on_one_file_share_spent_codes_and_failures() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("totp-state");
        let t = 1_800_000_000u64;
        let (a, b) = (Verifier::persistent(path.clone()), Verifier::persistent(path.clone()));
        let code = code_at(RFC_SECRET, t);
        assert_eq!(a.check(RFC_SECRET, &code, t), Ok(()));
        assert_eq!(b.check(RFC_SECRET, &code, t), Err(StepUpError::Replayed), "spent in one, spent in the other");
        // b records failures; a (stale in memory) must still see them, and its next save must not erase them
        let next = code_at(RFC_SECRET, t + 30);
        for _ in 0..MAX_FAILURES {
            assert_eq!(b.check(RFC_SECRET, "000000", t), Err(StepUpError::Wrong));
        }
        assert!(matches!(a.check(RFC_SECRET, &next, t + 30), Err(StepUpError::Locked { .. })), "the lockout is shared");
        let c = Verifier::persistent(path);
        assert_eq!(c.check(RFC_SECRET, &code, t), Err(StepUpError::Locked { retry_in_secs: LOCKOUT_SECS }), "and survives a save by the stale one");
    }

    #[test]
    fn the_enrolment_uri_has_what_an_authenticator_needs() {
        let u = otpauth_uri("ws:my project", "Delphi", RFC_SECRET);
        assert_eq!(u, "otpauth://totp/Delphi:ws%3Amy%20project?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Delphi&algorithm=SHA1&digits=6&period=30");
        assert_eq!(new_secret().unwrap().len(), 20);
        assert_ne!(new_secret().unwrap(), new_secret().unwrap());
    }
}
