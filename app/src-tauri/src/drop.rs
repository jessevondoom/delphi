//! Files dropped on the window, and saving to the knowledge base (spec 138b §2.2 P4b; rows 52 and 49's neighbour).
//!
//! **A drop is taken in Rust.** The bridge receives the paths from the native drop event (`WindowEvent::DragDrop`, in `lib.rs`), never
//! from the window's own code. It keeps each path here and gives the window an opaque token with the file's name and size: one token per
//! file it would save (a plain `.md` file, not a link or a folder), at most [`PER_DROP`] a drop and [`HELD`] at once. A token is
//! [`TOKEN_HEX`] hex digits from the system's generator, works once and lives [`TTL`]; the window sends it back on "Save", and the bridge
//! resolves it itself and passes the path and the BLAKE3 of the bytes it read at the drop to the daemon (`app.kb_save {drop_path, drop_blake3}`), which saves only bytes with that hash, read from a descriptor of its own. The window has no command that takes a path, so
//! no path it names reaches the daemon. The daemon reads only a regular `.md` file the operator's user owns, through no link, under
//! `kb import`'s size limit (`crates/delphi-engine/src/app_save.rs`), and stores it untrusted, as "a file dropped on the app".
//!
//! What this does not do: Tauri itself also emits `tauri://drag-drop` with the paths to the webview, and the window's `core:event`
//! permission lets a script listen to it. The window's code does not listen to it (`app/test/call-sites.test.ts`), and nothing it could
//! learn there can be sent to the daemon, since no command takes a path.
//!
//! **A reply** is saved by its task id and the daemon's hash of the reply drawn, with a nonce bound to `save:<mission>:<task id>` and
//! that hash ([`save_item`]): a nonce drawn for a pin is not spent on a save.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::nonce::Bound;

/// How long a drop token lives.
pub const TTL: Duration = Duration::from_secs(120);
/// The most files one drop gives tokens for.
pub const PER_DROP: usize = 16;
/// The most tokens held at once; a drop past it is refused, never paid for by an older token.
pub const HELD: usize = 32;
/// The length of a token, in lower-case hex digits.
pub const TOKEN_HEX: usize = 32;
/// The longest file name the window is shown.
const NAME_MAX: usize = 120;

/// The most bytes a dropped file may hold: `kb import`'s limit for one page.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;

struct Held {
    token: String,
    /// The file's canonical path, in UTF-8: the only form the bridge keeps or sends.
    path: String,
    /// The BLAKE3 of the bytes read at the drop. The daemon reads the file again from a descriptor of its own and saves only bytes with
    /// this hash, so a file put at the same name since the drop is refused.
    blake3: String,
    at: Instant,
}

/// The paths of files dropped on the window, by token, in this process's memory only.
#[derive(Default)]
pub struct Drops(Mutex<Vec<Held>>);

/// Is `s` of a token's form?
pub fn token_ok(s: &str) -> bool {
    s.len() == TOKEN_HEX && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn new_token() -> Option<String> {
    let mut b = [0u8; TOKEN_HEX / 2];
    getrandom::fill(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// A file's name as the window is shown it: no control or bidirectional character, at most [`NAME_MAX`] characters. Drawn inert there.
pub fn shown_name(path: &Path) -> String {
    let n = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    n.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')).take(NAME_MAX).collect()
}

/// Open `path` (absolute and canonical) one component at a time from `/`: each folder with `O_DIRECTORY | O_NOFOLLOW` relative to the
/// folder before it, the file with `O_NOFOLLOW | O_NONBLOCK` relative to its own folder. A link anywhere in the path, even one put
/// there after the path was checked, makes the open fail; nothing is resolved by name twice.
#[cfg(unix)]
pub fn open_no_links(path: &Path) -> std::io::Result<std::fs::File> {
    use std::ffi::CString;
    use std::io::{Error, ErrorKind};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Component;
    let bad = || Error::from(ErrorKind::InvalidInput);
    let mut comps = path.components();
    if comps.next() != Some(Component::RootDir) {
        return Err(bad());
    }
    let mut parts = Vec::new();
    for c in comps {
        match c {
            Component::Normal(n) => parts.push(CString::new(n.as_bytes()).map_err(|_| bad())?),
            _ => return Err(bad()),
        }
    }
    let (leaf, dirs) = parts.split_last().ok_or_else(bad)?;
    let open = |dir: libc::c_int, name: &CString, flags: libc::c_int| -> std::io::Result<OwnedFd> {
        // SAFETY: `name` is a valid C string for the call; `dir` is an open folder descriptor this function holds (or `AT_FDCWD`).
        let fd = unsafe { libc::openat(dir, name.as_ptr(), flags | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: `fd` was just returned by `openat`, is open, and is owned by nothing else.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    };
    let root = CString::new("/").map_err(|_| bad())?;
    let mut dir = open(libc::AT_FDCWD, &root, libc::O_RDONLY | libc::O_DIRECTORY)?;
    for d in dirs {
        dir = open(dir.as_raw_fd(), d, libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW)?;
    }
    Ok(std::fs::File::from(open(dir.as_raw_fd(), leaf, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK)?))
}

/// What the bridge reads of a dropped item at the drop: `Ok((canonical path, size, BLAKE3 of the bytes))` for a file the daemon may save,
/// or why it is given no token. A file the daemon may save: a path in UTF-8 (never converted with loss), already canonical (no link in
/// any folder of it, no `.` or `..`), a `.md` name not starting with `.`, opened without following a link (`O_NOFOLLOW`, `O_NONBLOCK`),
/// the same file as the name (device and inode), a regular file with one link, owned by this user, at most [`MAX_BYTES`].
pub fn read_drop(path: &Path) -> Result<(String, u64, String), &'static str> {
    use std::io::Read;
    let Some(text) = path.to_str() else { return Err("a name this app cannot read (not UTF-8)") };
    if !path.is_absolute() {
        return Err("not a file this app can read");
    }
    let md = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.') && n.len() > 3 && n.to_ascii_lowercase().ends_with(".md"));
    let named = match std::fs::symlink_metadata(path) {
        Err(_) => return Err("no longer there"),
        Ok(m) if m.file_type().is_symlink() => return Err("a link: drop the file itself"),
        Ok(m) if !m.file_type().is_file() => return Err("a folder or a special file: drop one Markdown file"),
        Ok(_) if !md => return Err("not a Markdown file (`.md`)"),
        Ok(m) => m,
    };
    match std::fs::canonicalize(path) {
        Ok(c) if c == path => {}
        Ok(_) => return Err("reached through a linked folder: drop the file from where it is"),
        Err(_) => return Err("no longer there"),
    }
    #[cfg(unix)]
    let f = open_no_links(path).map_err(|_| "a link, a file reached through one, or a file this app cannot open")?;
    #[cfg(not(unix))]
    let f: std::fs::File = return Err("not a file this app can read");
    let opened = f.metadata().map_err(|_| "no longer there")?;
    if !opened.is_file() {
        return Err("a folder or a special file: drop one Markdown file");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != named.dev() || opened.ino() != named.ino() {
            return Err("changed while it was read: drop it again");
        }
        if opened.nlink() != 1 {
            return Err("a file with more than one name: drop a copy of it");
        }
        // SAFETY: `geteuid` has no preconditions and cannot fail.
        if opened.uid() != unsafe { libc::geteuid() } {
            return Err("not owned by you");
        }
    }
    if opened.len() > MAX_BYTES {
        return Err("over the 2 MB limit for one page: import it at a terminal");
    }
    let mut bytes = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| "could not be read")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("over the 2 MB limit for one page: import it at a terminal");
    }
    Ok((text.to_string(), bytes.len() as u64, blake3::hash(&bytes).to_hex().to_string()))
}

impl Drops {
    pub fn new() -> Drops {
        Drops::default()
    }

    /// Take a drop's paths: a token for each file the daemon may save, and for any other item its name and why it is not taken. What the
    /// window is sent: `[{token, name, size}]` or `[{name, refused}]`, never a path.
    pub fn receive(&self, paths: &[PathBuf], now: Instant) -> Vec<Value> {
        let mut held = self.0.lock().unwrap_or_else(|p| p.into_inner());
        held.retain(|h| now.saturating_duration_since(h.at) < TTL);
        let mut out = Vec::new();
        for path in paths.iter().take(PER_DROP) {
            let name = shown_name(path);
            let (path, size, blake3) = match read_drop(path) {
                Ok(r) => r,
                Err(why) => {
                    out.push(json!({"name": name, "refused": why}));
                    continue;
                }
            };
            // Nothing held is pushed out by a later drop (AC-18: a row the window lists keeps its token while it is listed); a drop
            // past the limit is refused until tokens are used or run out.
            if held.len() >= HELD {
                out.push(json!({"name": name, "refused": "too many dropped files are waiting: save some, or drop again in two minutes"}));
                continue;
            }
            let Some(token) = new_token() else {
                out.push(json!({"name": name, "refused": "no token could be made: drop it again"}));
                continue;
            };
            held.push(Held { token: token.clone(), path, blake3, at: now });
            out.push(json!({"token": token, "name": name, "size": size}));
        }
        if paths.len() > PER_DROP {
            out.push(json!({"name": format!("{} more", paths.len() - PER_DROP), "refused": "at most 16 files a drop"}));
        }
        out
    }

    /// The path a token stands for and the hash of the bytes dropped, once: the token is gone after this, whether it was found or not.
    /// `None` for an unknown, used or expired token.
    pub fn take(&self, token: &str, now: Instant) -> Option<(String, String)> {
        if !token_ok(token) {
            return None;
        }
        let mut held = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let i = held.iter().position(|h| h.token == token)?;
        let h = held.remove(i);
        (now.saturating_duration_since(h.at) < TTL).then_some((h.path, h.blake3))
    }
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|t| t.len() > 2 && t.len() <= 24 && t.starts_with("t_") && t[2..].bytes().all(|b| b.is_ascii_digit()))
}

/// A reply's save, parsed once from the window's fields: the mission, the task id and the daemon's hash of the reply drawn. The nonce
/// is bound to exactly what is sent.
#[derive(Debug, PartialEq, Eq)]
pub struct SaveReply {
    pub mission: String,
    pub task: String,
    pub hash: String,
}

/// Parse a reply's save: `{from: "reply", mission, task_id, <hash>}`, the hash named `hash` (as the window asks for a nonce, with
/// `of: "save"`) or `content_blake3` (as it acts). Refused (`None`): any other field, both hash fields, a field not of its form.
pub fn parse_save(arg: &Value) -> Option<SaveReply> {
    let obj = arg.as_object()?;
    if obj.keys().any(|k| !["of", "from", "mission", "task_id", "hash", "content_blake3"].contains(&k.as_str())) {
        return None;
    }
    if obj.get("of").is_some_and(|o| o != "save") || obj.get("from")?.as_str()? != "reply" {
        return None;
    }
    let h = match (obj.get("hash"), obj.get("content_blake3")) {
        (Some(h), None) | (None, Some(h)) => hash(h)?,
        _ => return None,
    };
    let mission = obj.get("mission")?.as_str().filter(|m| crate::export::mission_ok(m))?;
    Some(SaveReply { mission: mission.to_string(), task: task_id(obj.get("task_id")?)?.to_string(), hash: h.to_string() })
}

impl SaveReply {
    /// The item its nonce is issued for: `save:<mission>:<task id>` with the hash, so a pin's nonce is never a save's.
    pub fn item(&self) -> Value {
        json!({"id": format!("save:{}:{}", self.mission, self.task), "hash": self.hash})
    }

    /// What the nonce is spent against.
    pub fn bound(&self) -> Bound {
        Bound::Item { id: format!("save:{}:{}", self.mission, self.task), hash: self.hash.clone(), sel: None }
    }

    /// The daemon's parameters: the same mission, task and hash.
    pub fn params(&self) -> Value {
        json!({"mission_id": self.mission, "task_id": self.task, "content_blake3": self.hash})
    }
}

/// The item a reply's save nonce is bound to (the window's `nonce` call with `of: "save"`), or `None`.
pub fn save_item(arg: &Value) -> Option<Value> {
    parse_save(arg).map(|r| r.item())
}

/// What `kb_save` sends, from the window's argument: a dropped file by its token alone, or a reply parsed once, its nonce spent against
/// that parse and the same parse sent. A path, a `drop_path` or any other field from the window is refused, and no refusal names a path.
pub fn save_request(drops: &Drops, nonces: &crate::nonce::Nonces, arg: Option<Value>, now: Instant) -> Result<Value, String> {
    let mut arg = arg.unwrap_or(Value::Null);
    if arg.get("drop_token").is_some() {
        return drop_params(drops, &arg, now).map_err(String::from);
    }
    let presented = crate::nonce::strip(&mut arg);
    let parsed = parse_save(&arg);
    let bound = parsed.as_ref().map(SaveReply::bound).unwrap_or(Bound::Item { id: "save:malformed".into(), hash: String::new(), sel: None });
    nonces.take(presented.as_deref(), &bound, now).map_err(|r| r.words().to_string())?;
    parsed.map(|r| r.params()).ok_or_else(|| "that is not a save this app sends, or one of its fields is not of the shape it takes".to_string())
}

/// The daemon's parameters for saving a dropped file: the path this bridge kept for `token`, taken once. The window's arguments carry the
/// token and nothing else; any other field, a path among them, refuses the save.
pub fn drop_params(drops: &Drops, arg: &Value, now: Instant) -> Result<Value, &'static str> {
    let obj = arg.as_object().ok_or("that is not a save this app sends")?;
    if obj.keys().any(|k| k != "drop_token") {
        return Err("a dropped file is saved by its token alone");
    }
    let token = obj.get("drop_token").and_then(Value::as_str).ok_or("that is not a save this app sends")?;
    let (path, blake3) = drops.take(token, now).ok_or("that drop is no longer held (a token works once, for two minutes): drop the file again")?;
    Ok(json!({"drop_path": path, "drop_blake3": blake3}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// A temporary folder by its canonical path (on macOS the system's temporary folder is reached through `/var`, a link).
    fn dir() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = std::fs::canonicalize(t.path()).unwrap();
        (t, p)
    }

    fn b3(b: &[u8]) -> String {
        blake3::hash(b).to_hex().to_string()
    }

    /// Spec 138b AC-9: a drop gives the window tokens, names and sizes, never a path; a token works once and for two minutes; a link, a
    /// folder and a file that is not Markdown get no token.
    #[test]
    fn spec_138b_ac_9_a_drop_gives_tokens_and_never_a_path() {
        let (_t, d) = dir();
        let md = d.join("notes.md");
        std::fs::write(&md, "# Notes\n").unwrap();
        let txt = d.join("notes.txt");
        std::fs::write(&txt, "x").unwrap();
        let folder = d.join("folder.md");
        std::fs::create_dir(&folder).unwrap();
        let mut paths = vec![md.clone(), txt, folder];
        #[cfg(unix)]
        {
            let link = d.join("link.md");
            std::os::unix::fs::symlink(&md, &link).unwrap();
            paths.push(link);
        }
        let drops = Drops::new();
        let at = Instant::now();
        let got = drops.receive(&paths, at);
        let shown = serde_json::to_string(&got).unwrap();
        assert!(!shown.contains(&*d.to_string_lossy()), "no path reaches the window: {shown}");
        assert_eq!(got.iter().filter(|e| e["token"].is_string()).count(), 1, "{shown}");
        assert_eq!((got[0]["name"].as_str(), got[0]["size"].as_u64()), (Some("notes.md"), Some(8)));
        assert!(got[1..].iter().all(|e| e["refused"].is_string() && e["token"].is_null()), "{shown}");
        let token = got[0]["token"].as_str().unwrap().to_string();
        assert!(token_ok(&token));
        let want = json!({"drop_path": md.to_str().unwrap(), "drop_blake3": b3(b"# Notes\n")});
        assert_eq!(drop_params(&drops, &json!({"drop_token": token}), at).unwrap(), want);
        assert!(drop_params(&drops, &json!({"drop_token": token}), at).is_err(), "a token works once");
        let late = drops.receive(std::slice::from_ref(&md), at);
        let late = late[0]["token"].as_str().unwrap();
        assert!(drops.take(late, at + TTL).is_none(), "a token lives two minutes");
        assert!(drops.take("../../etc/passwd", at).is_none() && drops.take(&"g".repeat(TOKEN_HEX), at).is_none());
    }

    /// Red-team read of #1137, P0: the token is bound to the bytes read at the drop. A file swapped in at the same name keeps the first
    /// file's hash (the daemon then refuses it); a path through a linked folder and a path not in UTF-8 get no token.
    #[cfg(unix)]
    #[test]
    fn spec_138b_ac_9_a_drop_is_bound_to_its_bytes_and_its_canonical_path() {
        let (_t, d) = dir();
        let md = d.join("notes.md");
        std::fs::write(&md, "# Dropped\n").unwrap();
        let drops = Drops::new();
        let at = Instant::now();
        let token = drops.receive(std::slice::from_ref(&md), at)[0]["token"].as_str().unwrap().to_string();
        let other = d.join("other.md");
        std::fs::write(&other, "# Swapped in\n").unwrap();
        std::fs::rename(&other, &md).unwrap();
        let sent = drop_params(&drops, &json!({"drop_token": token}), at).unwrap();
        assert_eq!(sent["drop_blake3"], b3(b"# Dropped\n"), "the hash is the dropped bytes', not what is at the name now");
        let real = d.join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("n.md"), "x").unwrap();
        std::os::unix::fs::symlink(&real, d.join("via")).unwrap();
        use std::os::unix::ffi::OsStrExt;
        let raw = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/\xff\xfe.md"));
        let got = drops.receive(&[d.join("via").join("n.md"), d.join("real/../real/n.md"), raw], at);
        assert!(got.iter().all(|e| e["token"].is_null() && e["refused"].is_string()), "{got:?}");
        assert_eq!(got[2]["refused"], "a name this app cannot read (not UTF-8)");
        assert!(drops.receive(&[real.join("n.md")], at)[0]["token"].is_string());
    }

    #[test]
    fn spec_138b_ac_9_a_drop_is_bounded() {
        let (_t, d) = dir();
        let paths: Vec<PathBuf> = (0..40).map(|i| { let p = d.join(format!("n{i}.md")); std::fs::write(&p, "x").unwrap(); p }).collect();
        let drops = Drops::new();
        let at = Instant::now();
        let got = drops.receive(&paths, at);
        assert_eq!(got.iter().filter(|e| e["token"].is_string()).count(), PER_DROP);
        assert!(got.last().unwrap()["refused"].is_string());
        let first: Vec<String> = got.iter().filter_map(|e| e["token"].as_str().map(String::from)).collect();
        for _ in 0..3 {
            drops.receive(&paths[..PER_DROP], at);
        }
        assert_eq!(drops.0.lock().unwrap().len(), HELD);
        let past = drops.receive(&paths[..1], at);
        assert!(past[0]["token"].is_null() && past[0]["refused"].as_str().unwrap().starts_with("too many"), "{past:?}");
        assert!(first.iter().all(|t| drops.0.lock().unwrap().iter().any(|h| &h.token == t)), "no held token is pushed out");
        let hidden = d.join("a\u{202e}dm.md");
        std::fs::write(&hidden, "x").unwrap();
        assert_eq!(shown_name(&hidden), "adm.md", "a bidirectional mark is not shown");
    }

    /// Spec 138b AC-9 and AC-17, and the red-team read of #1137 (P1 item 1): a reply's save is parsed once; the nonce is bound to and
    /// the daemon sent the same mission, task and hash. Both hash fields, unknown fields and fields not of their form are refused.
    #[test]
    fn spec_138b_ac_9_a_reply_save_is_parsed_once_from_ids_and_hashes_only() {
        let arg = json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1"});
        let r = parse_save(&arg).unwrap();
        assert_eq!(r.params(), json!({"mission_id": "m-1", "task_id": "t_0003", "content_blake3": H}));
        assert!(r.bound() == Bound::Item { id: "save:m-1:t_0003".into(), hash: H.into(), sel: None });
        assert_eq!(save_item(&json!({"of": "save", "from": "reply", "task_id": "t_0003", "hash": H, "mission": "m-1"})).unwrap(), json!({"id": "save:m-1:t_0003", "hash": H}));
        assert!(r.bound() != crate::export::pin_bound(&arg), "a pin's nonce is not a save's");
        let other = "f".repeat(64);
        for bad in [
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "hash": other, "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "hash": H, "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1", "path": "/etc/passwd"}),
            json!({"from": "reply", "task_id": "t_1;x", "content_blake3": H, "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_1", "mission": "m-1"}),
            json!({"from": "document", "pointer": "kb/a.md", "content_blake3": H, "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_1", "content_blake3": H, "mission": "../m"}),
            json!({"of": "pin", "from": "reply", "task_id": "t_1", "hash": H, "mission": "m-1"}),
        ] {
            assert!(parse_save(&bad).is_none(), "{bad}");
        }
    }

    /// Red-team read of #1137, P1 item 4: `kb_save` refuses a path or a `drop_path` the window supplies, whatever else it carries, and
    /// sends a reply's save only with the nonce drawn for that exact parse (both hash fields present and different: refused, nothing sent).
    /// No refusal names a path.
    #[test]
    fn spec_138b_kb_save_refuses_a_window_path_and_names_none() {
        let (_t, d) = dir();
        let md = d.join("notes.md");
        std::fs::write(&md, "# Notes\n").unwrap();
        let drops = Drops::new();
        let nonces = crate::nonce::Nonces::default();
        let at = Instant::now();
        let token = drops.receive(std::slice::from_ref(&md), at)[0]["token"].as_str().unwrap().to_string();
        let p = md.to_str().unwrap();
        let mut said = Vec::new();
        for bad in [
            json!({"drop_token": token, "drop_path": p}),
            json!({"drop_token": token, "path": p}),
            json!({"drop_token": token, "drop_blake3": H}),
            json!({"drop_path": p}),
            json!({"drop_path": p, "drop_blake3": H}),
            json!({"path": p}),
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1", "drop_path": p, "nonce": "x"}),
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "hash": "f".repeat(64), "mission": "m-1", "nonce": "x"}),
            json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1"}),
        ] {
            let e = save_request(&drops, &nonces, Some(bad.clone()), at).expect_err(&bad.to_string());
            said.push(e);
        }
        // A request refused for its shape spends no token; the token alone then sends the bridge's own path and hash.
        let ok = save_request(&drops, &nonces, Some(json!({"drop_token": token})), at).unwrap();
        assert_eq!(ok.as_object().unwrap().keys().collect::<Vec<_>>(), ["drop_blake3", "drop_path"]);
        assert!(save_request(&drops, &nonces, Some(json!({"drop_token": token})), at).is_err(), "once");
        let root = d.to_string_lossy().into_owned();
        for e in &said {
            assert!(!e.contains(&root) && !e.contains("/etc"), "a refusal names no path: {e}");
        }
        let refusals: Vec<Value> = drops.receive(&[d.join("missing.md"), d.join("x.txt"), d.clone()], at);
        assert!(!serde_json::to_string(&refusals).unwrap().contains(&root), "{refusals:?}");
    }

    /// Red-team re-read of #1137, P1 item 2: the file is opened one component at a time from `/`, so a folder of its path that is a link
    /// (as one swapped in after the path was made canonical would be) fails the open itself, not only the earlier check.
    #[cfg(unix)]
    #[test]
    fn spec_138b_ac_9_a_link_in_any_folder_of_the_path_fails_the_open() {
        let (_t, d) = dir();
        let real = d.join("real");
        std::fs::create_dir_all(real.join("deep")).unwrap();
        std::fs::write(real.join("deep/n.md"), "x").unwrap();
        assert!(open_no_links(&real.join("deep/n.md")).is_ok());
        // The folder `real` replaced by a link to itself after the check: every step through it is refused.
        std::fs::rename(&real, d.join("moved")).unwrap();
        std::os::unix::fs::symlink(d.join("moved"), &real).unwrap();
        assert!(open_no_links(&real.join("deep/n.md")).is_err(), "a link as a parent folder");
        std::os::unix::fs::symlink(d.join("moved/deep/n.md"), d.join("leaf.md")).unwrap();
        assert!(open_no_links(&d.join("leaf.md")).is_err(), "a link as the file");
        for bad in ["relative/n.md", "/tmp/../tmp/n.md", "/"] {
            assert!(open_no_links(Path::new(bad)).is_err(), "{bad}");
        }
        assert!(open_no_links(&d.join("moved/deep/n.md")).is_ok());
    }
}
