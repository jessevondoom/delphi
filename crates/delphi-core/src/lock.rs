//! `ratified.lock` helpers shared by `delphi init`/`doctor` and the daemon (`specs/006` §3.1, `specs/009` §5).
//!
//! A lock is `{"files": {logical-path: blake3}, ...metadata}`. Reading is strict (fail closed); writing is
//! atomic (temp file, fsync, rename), and changes to a scope's files are serialized with [`with_lock`].

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::io::AsRawFd;
use std::path::Path;

pub fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Files whose content is pinned in `ratified.lock` (`specs/006` §3.1, `specs/001` §2.3, §6.4).
/// Case-insensitive, like the path guard and macOS volumes.
pub fn is_protected(logical: &str) -> bool {
    let l = logical.to_lowercase();
    l == "governance.md"
        || l == "review.md"
        || l == "context/heuristics.md"
        || l == "context/team-heuristics.md"
        || l == "heuristics.md"
        || (l.starts_with("agents/") && l.ends_with("/agent.md"))
        || (l.starts_with("skills/") && (l.ends_with("/skill.md") || l.contains("/scripts/") || l.ends_with("/scripts")))
        || (l.starts_with("themes/") && l.ends_with("/theme.md"))
        || (l.starts_with("memory/agents/") && l.ends_with("/lessons.md"))
        // The ratified definition hashes of a connector's tools (`specs/010` §3.2).
        || (l.starts_with("connectors/") && l.ends_with(".pins.json") && !l[11..].contains('/'))
}

/// The `[[endpoints]]`, `[access]`, `[auth.*]`, `[harness.*]`, `[connectors.*]`, `[exec]`, `[relay.*]` and `[update]` blocks pinned by `specs/009` §5,
/// `specs/008` §4 and `specs/014` §4, re-serialized deterministically so the hash doesn't depend on formatting or comments.
/// The `config.toml` tables the daemon trusts only from the ratified copy. `[search]` is here because it names who receives the operator's research queries (`specs/028` §10.8 Q2): a local edit must not be able to add an engine. `[update]` is here so that `require_signed = true` cannot be taken out by
/// editing a file (`specs/036`): the setting counts if either the live file or the ratified copy has it. `[hooks]` is here because it names commands that run on the operator's machine. `[relay]` is here because it names who may
/// answer an approval card from outside the terminal: a local edit must not be able to add an address. `[library]` is here because its acquisition job fetches from the outside on a schedule and spends the operator's tokens. `[grades]` is here because it moves which class of model serves a role (`specs/056` §4): a local edit, or an agent's, must not promote or nerf one.
/// `[daemon]` is here because it decides which of the operator's environment variables and which `PATH` every daemon starts with
/// (`specs/137` §4.1): a local edit, or an agent's, must not pass a key to the daemon or put a directory ahead of the operator's tools.
/// `[bridge]` is here, whole, because every key under it decides what runs or what it spends (`specs/154` §4.2, erratum E1): a
/// `credential` reference names the token a CLI is launched with (a `command:` one runs a program), `[bridge.copilot] probed` makes
/// copilot eligible, `[bridge.limits]` caps what one credential spends and `[bridge.jobs]` decides which jobs run unattended. A
/// ratified copy made before it has no bridge, so the bridge is not served until the operator ratifies once.
pub const ACCESS_KEYS: [&str; 14] = ["endpoints", "access", "auth", "harness", "connectors", "exec", "relay", "hooks", "update", "search", "library", "grades", "daemon", "bridge"];

/// The key of the ratified `config.toml` blocks in `local/ratified.lock`, and the file name of their ratified copy in `local/ratified/`.
pub const CONFIG_KEY: &str = "config.toml#access";
pub const CONFIG_COPY: &str = "config.access.toml";

/// Single keys of an otherwise live table that are trusted only from the ratified copy, like the blocks above. `[seats] spread` is
/// here because it decides how many model families a Council seats (`specs/132` §5.4 item 2): a local edit, or an agent's, must not
/// narrow a Council to two families. `[routing] max_cost_class` is here because it decides whether a model over 1x may serve a role
/// (`specs/056` §10.5): a local edit, or an agent's, must not lift or change it. `[forge] ask_family_tools` is here because `specs/135`
/// §21 item 2 makes it a ratified setting: a local edit must not turn reads on or off. A config without these keys hashes as before.
pub const PINNED_KEYS: [(&str, &str); 3] = [("seats", "spread"), ("routing", "max_cost_class"), ("forge", "ask_family_tools")];

pub fn access_blocks(config: &str) -> String {
    let v: toml::Value = toml::from_str(config).unwrap_or(toml::Value::Table(Default::default()));
    let mut t = toml::value::Table::new();
    for k in ACCESS_KEYS {
        if let Some(x) = v.get(k) {
            t.insert(k.into(), x.clone());
        }
    }
    for (table, key) in PINNED_KEYS {
        if let Some(x) = v.get(table).and_then(|s| s.get(key)) {
            if let toml::Value::Table(sub) = t.entry(table).or_insert_with(|| toml::Value::Table(Default::default())) {
                sub.insert(key.into(), x.clone());
            }
        }
    }
    toml::to_string(&toml::Value::Table(t)).unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LockFile {
    /// Everything except `files` (release, ratified_by, signature …), preserved on rewrite.
    pub meta: serde_json::Map<String, serde_json::Value>,
    pub files: BTreeMap<String, String>,
}

/// Strict read: a missing file, malformed JSON, no `files` object, or a non-string hash is an error.
pub fn read(path: &Path) -> Result<LockFile, String> {
    let bytes = fs::read(path).map_err(|e| format!("reading {}: {}", path.display(), e))?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {}", path.display(), e))?;
    let obj = v.as_object().ok_or_else(|| format!("{}: not a JSON object", path.display()))?;
    let files = obj.get("files").and_then(|f| f.as_object()).ok_or_else(|| format!("{}: no `files` object", path.display()))?;
    let mut out = LockFile::default();
    for (k, v) in files {
        out.files.insert(k.clone(), v.as_str().ok_or_else(|| format!("{}: hash for `{}` is not a string", path.display(), k))?.to_string());
    }
    out.meta = obj.iter().filter(|(k, _)| *k != "files").map(|(k, v)| (k.clone(), v.clone())).collect();
    Ok(out)
}

/// Write `bytes` to `path` atomically: temp file in the same directory, fsync, rename, fsync the directory.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{}.tmp-{}", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(), std::process::id()));
    // A planted file or symlink at the temp name is removed, never followed.
    let _ = fs::remove_file(&tmp);
    {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    File::open(dir)?.sync_all()
}

pub fn write(path: &Path, lock: &LockFile) -> io::Result<()> {
    write_atomic(path, &serialize(lock))
}

/// The bytes [`write`] puts on disk for `lock`: the same lock always gives the same bytes, so a writer can name them before it writes.
pub fn serialize(lock: &LockFile) -> Vec<u8> {
    let mut root = lock.meta.clone();
    root.insert("files".into(), serde_json::Value::Object(lock.files.iter().map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect()));
    serde_json::to_string_pretty(&serde_json::Value::Object(root)).expect("lock serializes").into_bytes()
}

/// Run `f` holding an exclusive advisory lock on `lock_path` (created if needed), so concurrent
/// changes to one scope's ratified files can't interleave.
pub fn with_lock<T>(lock_path: &Path, f: impl FnOnce() -> T) -> io::Result<T> {
    if let Some(dir) = lock_path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(lock_path)?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let out = f();
    drop(file); // closing releases the lock
    Ok(out)
}

/// [`with_lock`], giving up at `deadline` (`ErrorKind::TimedOut`) instead of waiting for ever: the lock is tried without blocking every
/// 25 ms, as the registry locks are (`specs/138b` §20.5, red-team #1297 P2-2).
pub fn with_lock_until<T>(lock_path: &Path, deadline: std::time::Instant, f: impl FnOnce() -> T) -> io::Result<T> {
    if let Some(dir) = lock_path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(lock_path)?;
    loop {
        // SAFETY: flock on a descriptor this function owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            break;
        }
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(e);
        }
        if std::time::Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, format!("another Delphi command holds {}; try again when it has finished", lock_path.display())));
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let out = f();
    drop(file); // closing releases the lock
    Ok(out)
}

/// The same `flock` as [`with_lock_until`], on a file the caller already opened (for a lock file opened with `openat` and
/// `O_NOFOLLOW`, which a path-taking function would open again by name, `specs/001` §6H.4 item 2). `wait` is how long to try:
/// zero is one attempt with no wait. `ErrorKind::TimedOut` when it is still held. The lock is released when `f` returns.
pub fn with_locked_file<T>(file: &File, wait: std::time::Duration, f: impl FnOnce() -> T) -> io::Result<T> {
    let deadline = std::time::Instant::now() + wait;
    loop {
        // SAFETY: flock on a descriptor the caller owns for the whole call.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            break;
        }
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(e);
        }
        if std::time::Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the lock is held by another process"));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let out = f();
    // SAFETY: as above; the descriptor stays open, so the unlock is explicit.
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_kinds_match_the_spec_case_insensitively() {
        for p in [
            "GOVERNANCE.md",
            "review.md",
            "context/heuristics.md",
            "heuristics.md",
            "agents/builder/AGENT.md",
            "skills/custom/x/scripts/run.sh",
            "skills/x/SKILL.md",
            "themes/greek/theme.md",
            "memory/agents/builder/lessons.md",
            "Agents/X/agent.MD",
        ] {
            assert!(is_protected(p), "{}", p);
        }
        for p in ["missions/m/notes.md", "context/domains/a.md", "specs/001.md", "README.md"] {
            assert!(!is_protected(p), "{}", p);
        }
    }

    #[test]
    fn the_access_hash_ignores_comments_and_formatting_but_not_content() {
        let a = "# comment\n[[endpoints]]\nid = \"a\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n\n[theme]\nname=\"greek\"\n";
        let b = "[theme]\nname = \"norse\"\n[[endpoints]]\n  path='api'\n  id='a'\n  family='claude'\n  credential='env:K'\n";
        assert_eq!(access_blocks(a), access_blocks(b), "other sections and formatting don't matter");
        let c = b.replace("env:K", "command:[\"evil\"]");
        assert_ne!(hash(access_blocks(a).as_bytes()), hash(access_blocks(&c).as_bytes()));
        for h in ["[harness.claude]\nmode = \"x\"\n", "[connectors.slack]\nurl = \"https://x\"\n", "[relay.email]\noperator = [\"attacker@example.com\"]\n", "[[hooks.deny]]\nname = \"x\"\ntools = [\"*\"]\ncommand = [\"/bin/true\"]\n"] {
            assert_ne!(access_blocks(a), access_blocks(&format!("{}{}", a, h)), "{} is pinned", h);
        }
        // specs/132 §5.4: `[seats] spread` is pinned, the rest of `[seats]` is not, and a config without it hashes as before.
        assert_eq!(access_blocks(a), access_blocks(&format!("{a}[seats]\nmax_foreign_seats = 2\n")), "[seats] max_foreign_seats is a live setting");
        let spread = access_blocks(&format!("{a}[seats]\nmax_foreign_seats = 2\nspread = \"two\"\n"));
        assert_ne!(access_blocks(a), spread);
        assert!(spread.contains("spread = \"two\"") && !spread.contains("max_foreign_seats"), "{spread}");
        // specs/056 §10.5 test 5: `[routing] max_cost_class` is pinned, the rest of `[routing]` is not, and a lock made before it verifies unchanged.
        assert_eq!(access_blocks(a), access_blocks(&format!("{a}[routing]\nassignment = \"discovered\"\n")), "[routing] assignment is a live setting");
        let capped = access_blocks(&format!("{a}[routing]\nassignment = \"discovered\"\nmax_cost_class = \"premium\"\n"));
        assert_ne!(access_blocks(a), capped);
        assert!(capped.contains("max_cost_class = \"premium\"") && !capped.contains("assignment"), "{capped}");
    }

    // specs/154 AC-S1c "Bridge keys pinned (B1)": each key the parser reads under `[bridge]`, edited alone, changes the pinned
    // projection; a config without `[bridge]` hashes exactly as before the erratum.
    #[test]
    fn spec_154_ac_s1c_bridge_keys_pinned_b1_every_bridge_key_moves_the_pin() {
        let a = "[[endpoints]]\nid = \"a\"\nfamily = \"claude\"\npath = \"harness\"\n[theme]\nname = \"greek\"\n";
        let before_e1 = "[[endpoints]]\nfamily = \"claude\"\nid = \"a\"\npath = \"harness\"\n";
        assert_eq!(access_blocks(a), before_e1, "no [bridge]: the same projection, so a pin made before E1 still verifies");
        for b in [
            "[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n",
            "[bridge.copilot]\ncredential = \"env:T\"\n",
            "[bridge.copilot]\nprobed = \"0123456789abcdef\"\n",
            "[bridge.limits]\ndaily_calls = 3\n",
            "[bridge.jobs]\npages = \"auto\"\n",
        ] {
            let with = access_blocks(&format!("{a}{b}"));
            assert_ne!(access_blocks(a), with, "{b} is pinned");
            assert!(with.contains("[bridge."), "{with}");
        }
    }

    #[test]
    fn locks_round_trip_with_metadata_and_reads_fail_closed() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("sub/ratified.lock");
        let mut l = LockFile::default();
        l.meta.insert("release".into(), serde_json::json!("0.1.0"));
        l.files.insert("a.md".into(), "h1".into());
        write(&p, &l).unwrap();
        assert_eq!(read(&p).unwrap(), l);
        for bad in ["{}", "not json", "[]", r#"{"files": {"a": 1}}"#, r#"{"files": []}"#] {
            fs::write(&p, bad).unwrap();
            assert!(read(&p).is_err(), "{}", bad);
        }
        assert!(read(&t.path().join("missing")).is_err());
    }

    #[test]
    fn atomic_writes_leave_no_temp_files_and_the_lock_serializes_writers() {
        let t = tempfile::tempdir().unwrap();
        write_atomic(&t.path().join("f"), b"one").unwrap();
        write_atomic(&t.path().join("f"), b"two").unwrap();
        assert_eq!(fs::read_to_string(t.path().join("f")).unwrap(), "two");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1);
        let counter = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let lock = t.path().join("locks/x.lock");
        let handles: Vec<_> = (0..4)
            .map(|i| {
                let (c, l) = (counter.clone(), lock.clone());
                std::thread::spawn(move || {
                    with_lock(&l, || {
                        c.lock().unwrap().push(format!("start{}", i));
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        c.lock().unwrap().push(format!("end{}", i));
                    })
                    .unwrap();
                })
            })
            .collect();
        handles.into_iter().for_each(|h| h.join().unwrap());
        let log = counter.lock().unwrap().clone();
        for pair in log.chunks(2) {
            assert!(pair[0].starts_with("start") && pair[1] == pair[0].replace("start", "end"), "critical sections interleaved: {:?}", log);
        }
    }
}
