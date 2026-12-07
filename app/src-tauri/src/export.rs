//! Export and pin from the window (spec 138b §2.2 P4a).
//!
//! **The export** is the app's one new sink (§3): the daemon builds the Markdown (`app.export`, under `private`) and the bridge writes
//! its reply, unchanged, into the operator's Downloads folder. Nothing of the file comes from the window: not its text, not its name, not
//! its folder. The name is built here from the mission id the daemon answered for (checked for its form) and the bridge's own clock; the
//! folder is fixed. The file is created new with mode `0600`: never written over (a name that is taken gets the next free suffix), never
//! opened through a link at its name (`create_new`, which is `O_CREAT | O_EXCL`, refuses one), and checked after it is opened to be the
//! regular file at that name and no other.
//!
//! **The pin** (`app.notes_pin`, under `control`, no seat) is built from fields the window sends and their forms: a finished reply by its
//! task id with the daemon's hash of the reply drawn, a document by its pointer with the hash `kb.get` served, or text the operator typed.
//! The act's nonce is bound to the reply or document and that hash ([`pin_bound`]), or to the typed-text form.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::nonce::Bound;

/// The largest export the bridge writes, in bytes: the daemon's own bound.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// The longest pointer a pin names.
pub const POINTER_MAX: usize = 512;

/// A mission id of the daemon's form: lower-case letters, digits and `-`, at most 64, not starting with `-`.
pub fn mission_ok(m: &str) -> bool {
    !m.is_empty() && m.len() <= 64 && !m.starts_with('-') && m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `YYYYMMDDTHHMMSSZ` for Unix seconds `secs`, in UTC.
pub fn stamp(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

/// The file's name, without `.md`: from the validated mission id, the scope (a fixed word) and the time only.
pub fn stem(mission: &str, scope: &str, secs: i64) -> Option<String> {
    (mission_ok(mission) && matches!(scope, "session" | "mission")).then(|| format!("delphi-{mission}-{scope}-{}", stamp(secs)))
}

/// The folder the export goes into: the operator's Downloads, a directory under their home. Nothing else is ever used.
pub fn downloads(home: Option<&std::ffi::OsStr>) -> Result<PathBuf, String> {
    let home = home.filter(|h| !h.is_empty()).map(PathBuf::from).ok_or("no home folder is known: nothing was written")?;
    let dir = home.join("Downloads");
    // The folder itself, not where a link at its name points (red-team read of #1071, P2).
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_dir() => Ok(dir),
        Ok(_) => Err("your Downloads folder is a link or not a folder: nothing was written".into()),
        Err(_) => Err("there is no Downloads folder in your home folder: nothing was written".into()),
    }
}

/// What the daemon answered, checked: its Markdown (as it came; never more than [`MAX_BYTES`]) and the mission id it answered for.
pub fn reply_parts(reply: &Value) -> Result<(&str, &str), String> {
    let md = reply["markdown"].as_str().filter(|m| !m.is_empty() && m.len() <= MAX_BYTES).ok_or("this daemon sent no export: update it, then export again")?;
    let mission = reply["mission_id"].as_str().filter(|m| mission_ok(m)).ok_or("the daemon named no mission of the daemon's form: nothing was written")?;
    Ok((md, mission))
}

/// Write `text` into `dir` as `<stem>.md`, or `<stem>-2.md` up to `-9` when a name is taken, created new with mode `0600`. Never over a
/// file, never through a link: the open refuses a name that exists in any form, and the file opened must then be the one regular file
/// at that name (same device and inode, one link).
pub fn write(dir: &Path, stem: &str, text: &str) -> Result<PathBuf, String> {
    if stem.contains(['/', '\\', '\0']) || stem.starts_with('.') || stem.contains("..") {
        return Err("not a file name this app writes".into());
    }
    for n in 1..=9 {
        let file = dir.join(if n == 1 { format!("{stem}.md") } else { format!("{stem}-{n}.md") });
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = match opts.open(&file) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("the export could not be written: {e}")),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let opened = f.metadata().map_err(|e| e.to_string())?;
            let named = std::fs::symlink_metadata(&file).map_err(|e| e.to_string())?;
            if !opened.is_file() || !named.file_type().is_file() || opened.ino() != named.ino() || opened.dev() != named.dev() || opened.nlink() != 1 {
                return Err("the file at the export's name changed while it was written: not written".into());
            }
        }
        f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| format!("the export could not be written: {e}"))?;
        return Ok(file);
    }
    Err("an export of this mission at this second already exists nine times: nothing was written".into())
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|t| t.len() > 2 && t.len() <= 24 && t.starts_with("t_") && t[2..].bytes().all(|b| b.is_ascii_digit()))
}

/// A knowledge-base pointer the window may name: no whitespace, control or bidirectional character, no `..`, `.` or empty segment, not
/// starting with `/` or `-`. The daemon checks the same form.
pub fn pointer(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| {
        !s.is_empty()
            && s.len() <= POINTER_MAX
            && !s.starts_with(['/', '-'])
            && !s.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\\'))
            && !s.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    })
}

/// The item a pin's nonce is bound to, built by the bridge from the pin's fields (red-team read of #1071, P1 item 4): a reply as
/// `reply:<mission>:<task id>`, a document as `doc:<mission>:<24 hex digits of the pointer's BLAKE3>`, each with the daemon's hash. The
/// mission and the pointer are in the id, so a nonce drawn for one cannot be spent on another. `{id, hash, path?}` for `issue_for`
/// (the pointer as `path`, which the document's read again uses), or `None` for fields not of their form.
pub fn pin_item(arg: &Value) -> Option<Value> {
    let mission = arg["mission"].as_str().filter(|m| mission_ok(m))?;
    // `hash` as the window draws an item, `content_blake3` as a pin's arguments carry it.
    let h = hash(&arg["hash"]).or_else(|| hash(&arg["content_blake3"]))?.to_string();
    match arg["from"].as_str()? {
        "reply" => Some(json!({"id": format!("reply:{mission}:{}", task_id(&arg["task_id"])?), "hash": h})),
        "document" => {
            let p = pointer(&arg["pointer"])?;
            Some(json!({"id": format!("doc:{mission}:{}", &blake3::hash(p.as_bytes()).to_hex()[..24]), "hash": h, "path": p}))
        }
        _ => None,
    }
}

/// What a pin's nonce is spent against, as the arguments came (before their shape is checked): [`pin_item`]'s id and hash, or an item no
/// nonce is issued for when a field is not of its form. A malformed pin spends its nonce too.
pub fn pin_bound(arg: &Value) -> Bound {
    match pin_item(arg) {
        Some(i) => Bound::Item { id: i["id"].as_str().unwrap_or_default().to_string(), hash: i["hash"].as_str().unwrap_or_default().to_string(), sel: None },
        None => Bound::Item { id: "pin:malformed".into(), hash: String::new(), sel: None },
    }
}

/// The daemon's parameters for a pin, built from the window's fields and their forms alone: `{from: "reply", task_id, content_blake3,
/// mission}` or `{from: "document", pointer, content_blake3, mission}`. `None` when a field is missing or not of its shape. Typed text
/// and a passage are not pinned from the window until it has a form for them.
pub fn pin_params(arg: &Value) -> Option<Value> {
    let from = match arg["from"].as_str()? {
        "reply" => json!({"task_id": task_id(&arg["task_id"])?}),
        "document" => json!({"pointer": pointer(&arg["pointer"])?}),
        _ => return None,
    };
    Some(json!({"from": from, "content_blake3": hash(&arg["content_blake3"])?, "mission_id": arg["mission"].as_str().filter(|m| mission_ok(m))?}))
}

/// The `kb.get` target that reads a document again before its pin's nonce is issued.
pub fn doc_target(pointer: &str) -> String {
    let enc: String = pointer.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("/v1/doc?path={enc}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Spec 138b AC-9: the export is written as `0600`, named from the validated mission id and the time only, never over a file and
    /// never through a link at its name.
    #[test]
    fn spec_138b_ac_9_the_file_is_0600_and_named_from_the_id() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(stamp(1_796_639_700), "20261207T103500Z");
        let name = stem("m-1", "mission", 1_796_639_700).unwrap();
        assert_eq!(name, "delphi-m-1-mission-20261207T103500Z");
        for bad in ["../x", "M1", "-m", "m/1", "", "m 1"] {
            assert!(stem(bad, "mission", 0).is_none(), "{bad}");
        }
        assert!(stem("m1", "../x", 0).is_none());
        let f = write(t.path(), &name, "# Export\n").unwrap();
        assert_eq!(f, t.path().join(format!("{name}.md")));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# Export\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // Never over a file: the next free name.
        let g = write(t.path(), &name, "second").unwrap();
        assert_eq!(g, t.path().join(format!("{name}-2.md")));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# Export\n");
        // Never through a link planted at the name: the link is left alone and its target untouched.
        #[cfg(unix)]
        {
            let target = t.path().join("target.txt");
            std::fs::write(&target, "keep").unwrap();
            std::os::unix::fs::symlink(&target, t.path().join("planted.md")).unwrap();
            let h = write(t.path(), "planted", "x").unwrap();
            assert_eq!(h, t.path().join("planted-2.md"));
            assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
        }
        assert!(write(t.path(), "../escape", "x").is_err() && write(t.path(), ".hidden", "x").is_err());
        // The daemon's reply is taken as it came, with the mission it answered for checked.
        assert_eq!(reply_parts(&json!({"markdown": "# x", "mission_id": "m-1"})).unwrap(), ("# x", "m-1"));
        assert!(reply_parts(&json!({"markdown": "# x", "mission_id": "../m"})).is_err() && reply_parts(&json!({"mission_id": "m"})).is_err());
        assert!(downloads(None).is_err() && downloads(Some(t.path().as_os_str())).is_err(), "no Downloads folder: nothing is made");
        #[cfg(unix)]
        {
            let linked = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink(t.path(), linked.path().join("Downloads")).unwrap();
            assert!(downloads(Some(linked.path().as_os_str())).is_err(), "a link at Downloads is refused");
        }
        std::fs::create_dir(t.path().join("Downloads")).unwrap();
        assert_eq!(downloads(Some(t.path().as_os_str())).unwrap(), t.path().join("Downloads"));
    }

    /// Spec 138b AC-9 and AC-17: a pin is built from ids and the daemon's hash only, its mission named; its nonce is bound to the mission
    /// and the reply or the pointer (red-team read of #1071, P1 items 3-4).
    #[test]
    fn spec_138b_ac_9_a_pin_is_built_from_ids_and_hashes_only() {
        assert_eq!(pin_params(&json!({"from": "reply", "task_id": "t_0003", "content_blake3": H, "mission": "m-1"})).unwrap(), json!({"from": {"task_id": "t_0003"}, "content_blake3": H, "mission_id": "m-1"}));
        assert_eq!(pin_params(&json!({"from": "document", "pointer": "kb/a.md", "content_blake3": H, "mission": "m-1"})).unwrap(), json!({"from": {"pointer": "kb/a.md"}, "content_blake3": H, "mission_id": "m-1"}));
        for bad in [
            json!({"from": "reply", "task_id": "t_1;x", "content_blake3": H, "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_1", "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_1", "content_blake3": H}),
            json!({"from": "document", "pointer": "../etc/passwd", "content_blake3": H, "mission": "m-1"}),
            json!({"from": "document", "pointer": "/etc/passwd", "content_blake3": H, "mission": "m-1"}),
            json!({"from": "text", "text": "typed", "mission": "m-1"}),
            json!({"from": "reply", "task_id": "t_1", "content_blake3": H, "mission": "../m"}),
        ] {
            assert!(pin_params(&bad).is_none(), "{bad}");
        }
        let reply = |m: &str| json!({"from": "reply", "task_id": "t_1", "content_blake3": H, "mission": m});
        assert!(pin_bound(&reply("m-1")) == Bound::Item { id: "reply:m-1:t_1".into(), hash: H.into(), sel: None });
        assert!(pin_bound(&reply("m-1")) != pin_bound(&reply("m-2")), "the mission is bound");
        let doc = |p: &str| json!({"from": "document", "pointer": p, "content_blake3": H, "mission": "m-1"});
        assert!(pin_bound(&doc("kb/a.md")) != pin_bound(&doc("kb/b.md")), "the pointer is bound");
        let item = pin_item(&json!({"from": "document", "pointer": "kb/a.md", "hash": H, "mission": "m-1"})).unwrap();
        assert!(Bound::of(&item) == Some(pin_bound(&doc("kb/a.md"))) && item["path"] == "kb/a.md", "{item}");
        assert!(pin_item(&json!({"from": "text", "text": "x", "hash": H, "mission": "m-1"})).is_none());
        assert!(pin_bound(&json!({"from": "text"})) == Bound::Item { id: "pin:malformed".into(), hash: String::new(), sel: None });
        assert_eq!(doc_target("kb/a b.md"), "/v1/doc?path=kb/a%20b.md");
    }

}
