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
/// The longest text a pin of typed text takes, in characters (the daemon's `PIN_TEXT_MAX`).
pub const PIN_TEXT_MAX: usize = 4_000;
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
    if !dir.is_dir() {
        return Err("there is no Downloads folder in your home folder: nothing was written".into());
    }
    Ok(dir)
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

/// What a pin's nonce is spent against, as the arguments came (before their shape is checked): a reply (`reply:<task id>`) or a document
/// (`doc:pin`) with the hash drawn, or the typed-text form. A malformed pin spends its nonce too.
pub fn pin_bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    match arg["from"].as_str() {
        Some("text") => Bound::Form("pin"),
        Some("document") => Bound::Item { id: "doc:pin".into(), hash: s("content_blake3") },
        _ => Bound::Item { id: format!("reply:{}", s("task_id")), hash: s("content_blake3") },
    }
}

/// The daemon's parameters for a pin, built from the window's fields and their forms alone: `{from: "reply", task_id, content_blake3}`,
/// `{from: "document", pointer, content_blake3}` or `{from: "text", text}` (as typed, 1 to 4,000 characters), each with an optional
/// `mission`. `None` when a field is missing or not of its shape. A passage of a document is not pinned from the window yet.
pub fn pin_params(arg: &Value) -> Option<Value> {
    let from = match arg["from"].as_str()? {
        "reply" => json!({"task_id": task_id(&arg["task_id"])?}),
        "document" => json!({"pointer": pointer(&arg["pointer"])?}),
        "text" => json!({"text": arg["text"].as_str().filter(|t| !t.trim().is_empty() && t.chars().count() <= PIN_TEXT_MAX)?}),
        _ => return None,
    };
    let mut p = json!({"from": from});
    if arg["from"] != "text" {
        p["content_blake3"] = json!(hash(&arg["content_blake3"])?);
    }
    match &arg["mission"] {
        Value::Null => {}
        v => p["mission_id"] = json!(v.as_str().filter(|m| mission_ok(m))?),
    }
    Some(p)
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
        std::fs::create_dir(t.path().join("Downloads")).unwrap();
        assert_eq!(downloads(Some(t.path().as_os_str())).unwrap(), t.path().join("Downloads"));
    }

    /// Spec 138b AC-9 and AC-17: a pin takes ids, the daemon's hash and typed text of their forms only; its nonce is bound to the reply or
    /// document and that hash, or to the typed-text form.
    #[test]
    fn spec_138b_ac_9_a_pin_is_built_from_ids_and_hashes_only() {
        assert_eq!(pin_params(&json!({"from": "reply", "task_id": "t_0003", "content_blake3": H})).unwrap(), json!({"from": {"task_id": "t_0003"}, "content_blake3": H}));
        assert_eq!(pin_params(&json!({"from": "document", "pointer": "kb/a.md", "content_blake3": H, "mission": "m-1"})).unwrap(), json!({"from": {"pointer": "kb/a.md"}, "content_blake3": H, "mission_id": "m-1"}));
        assert_eq!(pin_params(&json!({"from": "text", "text": " typed "})).unwrap(), json!({"from": {"text": " typed "}}));
        for bad in [
            json!({"from": "reply", "task_id": "t_1;x", "content_blake3": H}),
            json!({"from": "reply", "task_id": "t_1"}),
            json!({"from": "document", "pointer": "../etc/passwd", "content_blake3": H}),
            json!({"from": "document", "pointer": "/etc/passwd", "content_blake3": H}),
            json!({"from": "text", "text": "   "}),
            json!({"from": "text", "text": "x".repeat(PIN_TEXT_MAX + 1)}),
            json!({"from": "reply", "task_id": "t_1", "content_blake3": H, "mission": "../m"}),
            json!({"from": "markdown", "text": "x"}),
        ] {
            assert!(pin_params(&bad).is_none(), "{bad}");
        }
        assert!(pin_bound(&json!({"from": "reply", "task_id": "t_1", "content_blake3": H})) == Bound::Item { id: "reply:t_1".into(), hash: H.into() });
        assert!(pin_bound(&json!({"from": "document", "pointer": "kb/a.md", "content_blake3": H})) == Bound::Item { id: "doc:pin".into(), hash: H.into() });
        assert!(pin_bound(&json!({"from": "text", "text": "x"})) == Bound::Form("pin"));
        assert_eq!(doc_target("kb/a b.md"), "/v1/doc?path=kb/a%20b.md");
    }
}
