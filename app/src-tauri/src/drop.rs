//! Files dropped on the window, and saving to the knowledge base (spec 138b §2.2 P4b; rows 52 and 49's neighbour).
//!
//! **A drop is taken in Rust.** The bridge receives the paths from the native drop event (`WindowEvent::DragDrop`, in `lib.rs`), never
//! from the window's own code. It keeps each path here and gives the window an opaque token with the file's name and size: one token per
//! file it would save (a plain `.md` file, not a link or a folder), at most [`PER_DROP`] a drop and [`HELD`] at once. A token is
//! [`TOKEN_HEX`] hex digits from the system's generator, works once and lives [`TTL`]; the window sends it back on "Save", and the bridge
//! resolves it itself and passes the path to the daemon (`app.kb_save {drop_path}`). The window has no command that takes a path, so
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
/// The most tokens held at once; the oldest goes first.
pub const HELD: usize = 32;
/// The length of a token, in lower-case hex digits.
pub const TOKEN_HEX: usize = 32;
/// The longest file name the window is shown.
const NAME_MAX: usize = 120;

struct Held {
    token: String,
    path: PathBuf,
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

/// Why a dropped item is given no token, or `None` when it is one the daemon may save: a plain `.md` file, not a link or a folder.
pub fn refused(path: &Path) -> Option<&'static str> {
    let md = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.') && n.len() > 3 && n.to_ascii_lowercase().ends_with(".md"));
    match std::fs::symlink_metadata(path) {
        _ if !path.is_absolute() => Some("not a file this app can read"),
        Err(_) => Some("no longer there"),
        Ok(m) if m.file_type().is_symlink() => Some("a link: drop the file itself"),
        Ok(m) if !m.file_type().is_file() => Some("a folder or a special file: drop one Markdown file"),
        Ok(_) if !md => Some("not a Markdown file (`.md`)"),
        Ok(_) => None,
    }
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
            if let Some(why) = refused(path) {
                out.push(json!({"name": name, "refused": why}));
                continue;
            }
            let Some(token) = new_token() else {
                out.push(json!({"name": name, "refused": "no token could be made: drop it again"}));
                continue;
            };
            let size = std::fs::symlink_metadata(path).map(|m| m.len()).unwrap_or(0);
            if held.len() >= HELD {
                held.remove(0);
            }
            held.push(Held { token: token.clone(), path: path.clone(), at: now });
            out.push(json!({"token": token, "name": name, "size": size}));
        }
        if paths.len() > PER_DROP {
            out.push(json!({"name": format!("{} more", paths.len() - PER_DROP), "refused": "at most 16 files a drop"}));
        }
        out
    }

    /// The path a token stands for, once: the token is gone after this, whether it was found or not. `None` for an unknown, used or
    /// expired token.
    pub fn take(&self, token: &str, now: Instant) -> Option<PathBuf> {
        if !token_ok(token) {
            return None;
        }
        let mut held = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let i = held.iter().position(|h| h.token == token)?;
        let h = held.remove(i);
        (now.saturating_duration_since(h.at) < TTL).then_some(h.path)
    }
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|t| t.len() > 2 && t.len() <= 24 && t.starts_with("t_") && t[2..].bytes().all(|b| b.is_ascii_digit()))
}

/// The item a reply's save nonce is bound to, built by the bridge from the fields: `save:<mission>:<task id>` with the daemon's hash (as
/// the window draws it, `hash`; as the act carries it, `content_blake3`). `None` for fields not of their form.
pub fn save_item(arg: &Value) -> Option<Value> {
    let mission = arg["mission"].as_str().filter(|m| crate::export::mission_ok(m))?;
    let h = hash(&arg["hash"]).or_else(|| hash(&arg["content_blake3"]))?;
    if arg["from"].as_str()? != "reply" {
        return None;
    }
    Some(json!({"id": format!("save:{mission}:{}", task_id(&arg["task_id"])?), "hash": h}))
}

/// What a reply's save spends its nonce against, as the arguments came: [`save_item`]'s id and hash, or an item no nonce is issued for.
pub fn save_bound(arg: &Value) -> Bound {
    match save_item(arg) {
        Some(i) => Bound::Item { id: i["id"].as_str().unwrap_or_default().to_string(), hash: i["hash"].as_str().unwrap_or_default().to_string(), sel: None },
        None => Bound::Item { id: "save:malformed".into(), hash: String::new(), sel: None },
    }
}

/// The daemon's parameters for saving a reply, from the window's fields and their forms alone: `{mission_id, task_id, content_blake3}`.
pub fn save_params(arg: &Value) -> Option<Value> {
    if arg["from"].as_str()? != "reply" {
        return None;
    }
    Some(json!({"mission_id": arg["mission"].as_str().filter(|m| crate::export::mission_ok(m))?, "task_id": task_id(&arg["task_id"])?, "content_blake3": hash(&arg["content_blake3"])?}))
}

/// The daemon's parameters for saving a dropped file: the path this bridge kept for `token`, taken once. The window's arguments carry the
/// token and nothing else; any other field, a path among them, refuses the save.
pub fn drop_params(drops: &Drops, arg: &Value, now: Instant) -> Result<Value, &'static str> {
    let obj = arg.as_object().ok_or("that is not a save this app sends")?;
    if obj.keys().any(|k| k != "drop_token") {
        return Err("a dropped file is saved by its token alone");
    }
    let token = obj.get("drop_token").and_then(Value::as_str).ok_or("that is not a save this app sends")?;
    let path = drops.take(token, now).ok_or("that drop is no longer held (a token works once, for two minutes): drop the file again")?;
    Ok(json!({"drop_path": path.to_string_lossy()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Spec 138b AC-9: a drop gives the window tokens, names and sizes, never a path; a token works once and for two minutes; a link, a
    /// folder and a file that is not Markdown get no token.
    #[test]
    fn spec_138b_ac_9_a_drop_gives_tokens_and_never_a_path() {
        let t = tempfile::tempdir().unwrap();
        let md = t.path().join("notes.md");
        std::fs::write(&md, "# Notes\n").unwrap();
        let txt = t.path().join("notes.txt");
        std::fs::write(&txt, "x").unwrap();
        let dir = t.path().join("folder.md");
        std::fs::create_dir(&dir).unwrap();
        let mut paths = vec![md.clone(), txt, dir];
        #[cfg(unix)]
        {
            let link = t.path().join("link.md");
            std::os::unix::fs::symlink(&md, &link).unwrap();
            paths.push(link);
        }
        let drops = Drops::new();
        let at = Instant::now();
        let got = drops.receive(&paths, at);
        let shown = serde_json::to_string(&got).unwrap();
        assert!(!shown.contains(&t.path().to_string_lossy().into_owned()), "no path reaches the window: {shown}");
        assert_eq!(got.iter().filter(|e| e["token"].is_string()).count(), 1, "{shown}");
        assert_eq!((got[0]["name"].as_str(), got[0]["size"].as_u64()), (Some("notes.md"), Some(8)));
        assert!(got[1..].iter().all(|e| e["refused"].is_string() && e["token"].is_null()), "{shown}");
        let token = got[0]["token"].as_str().unwrap().to_string();
        assert!(token_ok(&token));
        // The window's own path is refused: the save takes the token alone.
        assert!(drop_params(&drops, &json!({"drop_token": token, "drop_path": "/etc/passwd"}), at).is_err());
        assert!(drop_params(&drops, &json!({"drop_path": md.to_string_lossy()}), at).is_err());
        assert!(drop_params(&drops, &json!({"path": "../x.md"}), at).is_err());
        assert_eq!(drop_params(&drops, &json!({"drop_token": token}), at).unwrap(), json!({"drop_path": md.to_string_lossy()}));
        assert!(drop_params(&drops, &json!({"drop_token": token}), at).is_err(), "a token works once");
        let late = drops.receive(&[md.clone()], at);
        let late = late[0]["token"].as_str().unwrap();
        assert!(drops.take(late, at + TTL).is_none(), "a token lives two minutes");
        assert!(drops.take("../../etc/passwd", at).is_none() && drops.take(&"g".repeat(TOKEN_HEX), at).is_none());
    }

    #[test]
    fn spec_138b_ac_9_a_drop_is_bounded() {
        let t = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = (0..40).map(|i| { let p = t.path().join(format!("n{i}.md")); std::fs::write(&p, "x").unwrap(); p }).collect();
        let drops = Drops::new();
        let at = Instant::now();
        let got = drops.receive(&paths, at);
        assert_eq!(got.iter().filter(|e| e["token"].is_string()).count(), PER_DROP);
        assert!(got.last().unwrap()["refused"].is_string());
        for _ in 0..3 {
            drops.receive(&paths[..PER_DROP], at);
        }
        assert_eq!(drops.0.lock().unwrap().len(), HELD);
        let hidden = t.path().join("a\u{202e}dm.md");
        std::fs::write(&hidden, "x").unwrap();
        assert_eq!(shown_name(&hidden), "adm.md", "a bidirectional mark is not shown");
    }

    /// Spec 138b AC-9 and AC-17: a reply's save is built from ids and the daemon's hash alone; its nonce is bound to `save:`, so a pin's
    /// nonce for the same reply is not spent on it.
    #[test]
    fn spec_138b_ac_9_a_reply_save_is_built_from_ids_and_hashes_only() {
        let arg = json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1"});
        assert_eq!(save_params(&arg).unwrap(), json!({"mission_id": "m-1", "task_id": "t_0003", "content_blake3": H}));
        assert!(save_bound(&arg) == Bound::Item { id: "save:m-1:t_0003".into(), hash: H.into(), sel: None });
        assert!(save_bound(&arg) != crate::export::pin_bound(&arg), "a pin's nonce is not a save's");
        for bad in [json!({"from": "reply", "task_id": "t_1;x", "content_blake3": H, "mission": "m-1"}), json!({"from": "reply", "task_id": "t_1", "mission": "m-1"}), json!({"from": "document", "pointer": "kb/a.md", "content_blake3": H, "mission": "m-1"}), json!({"from": "reply", "task_id": "t_1", "content_blake3": H, "mission": "../m"})] {
            assert!(save_params(&bad).is_none(), "{bad}");
        }
        assert!(save_bound(&json!({"from": "text"})) == Bound::Item { id: "save:malformed".into(), hash: String::new(), sel: None });
    }
}
