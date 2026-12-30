//! The one reader and the one writer of a project's `.delphi-project` marker (`specs/058` §23.2 R5, amendment 058-A11).
//!
//! A marker is a hint, never an authority (R1): it can only produce a diagnostic or hold a folder at home scope. Its contents are
//! data from the folder, which anyone (a clone, an archive, an agent's `echo`) can write, so it is read with bounds:
//! - opened without following a link (`O_NOFOLLOW`), and without blocking on a pipe;
//! - a regular file with exactly one link, owned by the current user, at most [`MAX_BYTES`];
//! - JSON with `schema` 1 and a `project_id` of 32 lowercase hex characters.
//!
//! Anything else is [`Problem`]: reported, never skipped. The writer writes a temporary file in the same folder, created
//! exclusively and without following links, and renames it over the marker, so a link or a hardlinked marker is replaced, never
//! written through.

use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// The marker's file name.
pub const NAME: &str = ".delphi-project";
/// The largest marker read; a larger file is malformed.
pub const MAX_BYTES: u64 = 4096;

/// Why a marker cannot be used. The text names no path: a caller adds the folder where its reader may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Symlink,
    NotRegular,
    Hardlinked,
    OtherOwner,
    TooLarge,
    Unreadable(String),
    Malformed(String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::Symlink => write!(f, "it is a symbolic link"),
            Problem::NotRegular => write!(f, "it is not a regular file"),
            Problem::Hardlinked => write!(f, "it is hardlinked to another file"),
            Problem::OtherOwner => write!(f, "it is owned by another user"),
            Problem::TooLarge => write!(f, "it is larger than {MAX_BYTES} bytes"),
            Problem::Unreadable(why) => write!(f, "it cannot be read ({why})"),
            Problem::Malformed(why) => write!(f, "it is malformed ({why})"),
        }
    }
}

/// What a folder's marker says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marker {
    /// No `.delphi-project` entry in the folder.
    Absent,
    /// A well-formed marker naming this project id (32 lowercase hex characters).
    Id(String),
    /// An entry that is not a usable marker.
    Bad(Problem),
}

fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The marker in `dir`. The only code that reads a marker (`specs/058` §23.2 R5).
pub fn read(dir: &Path) -> Marker {
    read_with(dir, false)
}

/// The same reader for `delphi project clone` alone, which replaces the marker by rename ([`write`]) and so never writes through a
/// hardlink: a marker hardlinked to another project's is accepted here, and only that. A link, a FIFO, a device, another owner, a
/// large or a malformed marker is refused as in [`read`] (`specs/058` §23.2 R5, AC-20).
pub fn read_for_replacing(dir: &Path) -> Marker {
    read_with(dir, true)
}

fn read_with(dir: &Path, hardlink_ok: bool) -> Marker {
    let path = dir.join(NAME);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Marker::Absent,
        Err(e) => return Marker::Bad(Problem::Unreadable(e.kind().to_string())),
        Ok(m) if m.file_type().is_symlink() => return Marker::Bad(Problem::Symlink),
        Ok(m) if !m.file_type().is_file() => return Marker::Bad(Problem::NotRegular),
        Ok(_) => {}
    }
    // The checks above can race a swap; the open and the checks on the open file decide.
    let file = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&path) {
        Ok(f) => f,
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Marker::Bad(Problem::Symlink),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Marker::Absent,
        Err(e) => return Marker::Bad(Problem::Unreadable(e.kind().to_string())),
    };
    let meta = match file.metadata() {
        Ok(m) => m,
        Err(e) => return Marker::Bad(Problem::Unreadable(e.kind().to_string())),
    };
    if !meta.file_type().is_file() {
        return Marker::Bad(Problem::NotRegular);
    }
    if meta.nlink() != 1 && !hardlink_ok {
        return Marker::Bad(Problem::Hardlinked);
    }
    // SAFETY: geteuid has no preconditions and cannot fail.
    if meta.uid() != unsafe { libc::geteuid() } {
        return Marker::Bad(Problem::OtherOwner);
    }
    if meta.len() > MAX_BYTES {
        return Marker::Bad(Problem::TooLarge);
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.take(MAX_BYTES + 1).read_to_end(&mut bytes) {
        return Marker::Bad(Problem::Unreadable(e.kind().to_string()));
    }
    if bytes.len() as u64 > MAX_BYTES {
        return Marker::Bad(Problem::TooLarge);
    }
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> Marker {
    let bad = |why: &str| Marker::Bad(Problem::Malformed(why.into()));
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return bad("not JSON");
    };
    if v.get("schema").and_then(serde_json::Value::as_u64) != Some(1) {
        return bad("schema is not 1");
    }
    match v.get("project_id").and_then(serde_json::Value::as_str) {
        Some(id) if valid_id(id) => Marker::Id(id.to_string()),
        _ => bad("project_id is not 32 lowercase hex characters"),
    }
}

/// Write `id`'s marker into `dir`: a temporary file in the same folder, created exclusively and without following links, renamed
/// over `.delphi-project`. A link or hardlink at the marker's name is replaced, never written through. The only code that writes a
/// marker (`specs/058` §23.2 R5).
pub fn write(dir: &Path, id: &str) -> std::io::Result<()> {
    if !valid_id(id) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "a project id is 32 lowercase hex characters"));
    }
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({"schema": 1, "project_id": id})).map_err(std::io::Error::other)?;
    let mut last = None;
    for _ in 0..16 {
        let tmp = crate::tempname::fresh_path(dir, ".delphi-project", ".tmp");
        let opened = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(&tmp);
        let mut f = match opened {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last = Some(e);
                continue;
            }
            Err(e) => return Err(e),
        };
        let done = f.write_all(&bytes).and_then(|()| f.sync_all()).and_then(|()| std::fs::rename(&tmp, dir.join(NAME)));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        return done;
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no fresh temporary name")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    /// specs/058 A11 AC-6, AC-20: the reader accepts one well-formed marker and reports, never skips, every other shape.
    #[test]
    fn the_one_reader_reports_links_hardlinks_large_and_malformed_markers() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        assert_eq!(read(dir), Marker::Absent);
        write(dir, A).unwrap();
        assert_eq!(read(dir), Marker::Id(A.into()));
        let other = d.path().join("other");
        fs::create_dir(&other).unwrap();
        write(&other, B).unwrap();

        fs::remove_file(dir.join(NAME)).unwrap();
        std::os::unix::fs::symlink(other.join(NAME), dir.join(NAME)).unwrap();
        assert_eq!(read(dir), Marker::Bad(Problem::Symlink), "a link to a good marker is still a link");
        fs::remove_file(dir.join(NAME)).unwrap();
        std::os::unix::fs::symlink(dir.join("nowhere"), dir.join(NAME)).unwrap();
        assert_eq!(read(dir), Marker::Bad(Problem::Symlink), "a dangling link is reported, not absent");
        fs::remove_file(dir.join(NAME)).unwrap();

        fs::hard_link(other.join(NAME), dir.join(NAME)).unwrap();
        assert_eq!(read(dir), Marker::Bad(Problem::Hardlinked));
        fs::remove_file(dir.join(NAME)).unwrap();

        fs::create_dir(dir.join(NAME)).unwrap();
        assert_eq!(read(dir), Marker::Bad(Problem::NotRegular));
        fs::remove_dir(dir.join(NAME)).unwrap();

        let big = format!("{{\"schema\": 1, \"project_id\": \"{A}\", \"pad\": \"{}\"}}", "x".repeat(MAX_BYTES as usize));
        fs::write(dir.join(NAME), big).unwrap();
        assert_eq!(read(dir), Marker::Bad(Problem::TooLarge));

        for bad in [
            "{not json",
            "{\"schema\": 2, \"project_id\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}",
            "{\"schema\": 1, \"project_id\": \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\"}",
            "{\"schema\": 1, \"project_id\": \"../x\"}",
            "{\"schema\": 1}",
            "{}",
        ] {
            fs::write(dir.join(NAME), bad).unwrap();
            assert!(matches!(read(dir), Marker::Bad(Problem::Malformed(_))), "{bad}");
        }
        // The owner check: a file owned by another user cannot be made without privileges, so the comparison is checked by its parts.
        // SAFETY: geteuid has no preconditions.
        assert_eq!(fs::metadata(other.join(NAME)).unwrap().uid(), unsafe { libc::geteuid() });
    }

    /// specs/058 A11 AC-20: the clone's reader accepts a hardlinked marker (clone replaces it by rename) and nothing else the reader
    /// refuses: a link, a FIFO (without blocking on it) and a malformed marker stay refused.
    #[test]
    fn the_clone_reader_accepts_only_a_hardlink_beyond_the_one_reader() {
        let d = tempfile::tempdir().unwrap();
        let (dir, other) = (d.path().join("dir"), d.path().join("other"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&other).unwrap();
        write(&other, B).unwrap();
        fs::hard_link(other.join(NAME), dir.join(NAME)).unwrap();
        assert_eq!(read(&dir), Marker::Bad(Problem::Hardlinked));
        assert_eq!(read_for_replacing(&dir), Marker::Id(B.into()));
        fs::remove_file(dir.join(NAME)).unwrap();
        std::os::unix::fs::symlink(other.join(NAME), dir.join(NAME)).unwrap();
        assert_eq!(read_for_replacing(&dir), Marker::Bad(Problem::Symlink));
        fs::remove_file(dir.join(NAME)).unwrap();
        let path = std::ffi::CString::new(dir.join(NAME).to_string_lossy().as_bytes()).unwrap();
        // SAFETY: a valid C path; mkfifo has no other preconditions.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o644) }, 0);
        assert_eq!(read_for_replacing(&dir), Marker::Bad(Problem::NotRegular));
        fs::remove_file(dir.join(NAME)).unwrap();
        fs::write(dir.join(NAME), "{oops").unwrap();
        assert!(matches!(read_for_replacing(&dir), Marker::Bad(Problem::Malformed(_))));
    }

    /// specs/058 A11 AC-20: the writer replaces a link or a hardlinked marker by rename and never writes through it.
    #[test]
    fn the_one_writer_replaces_a_link_or_hardlink_and_never_writes_through_it() {
        let d = tempfile::tempdir().unwrap();
        let (dir, other) = (d.path().join("dir"), d.path().join("other"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&other).unwrap();
        write(&other, B).unwrap();
        let original = fs::read(other.join(NAME)).unwrap();

        fs::hard_link(other.join(NAME), dir.join(NAME)).unwrap();
        write(&dir, A).unwrap();
        assert_eq!(read(&dir), Marker::Id(A.into()));
        assert_eq!(fs::read(other.join(NAME)).unwrap(), original, "the hardlinked original is byte-identical");

        fs::remove_file(dir.join(NAME)).unwrap();
        std::os::unix::fs::symlink(other.join(NAME), dir.join(NAME)).unwrap();
        write(&dir, A).unwrap();
        assert!(!fs::symlink_metadata(dir.join(NAME)).unwrap().file_type().is_symlink());
        assert_eq!(fs::read(other.join(NAME)).unwrap(), original, "a link is replaced, not written through");

        fs::remove_file(dir.join(NAME)).unwrap();
        std::os::unix::fs::symlink(d.path().join("dangling"), dir.join(NAME)).unwrap();
        write(&dir, A).unwrap();
        assert!(!d.path().join("dangling").exists(), "nothing is created through a dangling link");
        assert!(write(&dir, "../x").is_err());
        let left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, [std::ffi::OsString::from(NAME)], "no temporary file is left behind");
    }
}
