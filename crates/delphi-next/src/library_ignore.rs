//! The library's local-only paths are always ignored by git (LIB-2, LIB-6, LIB-12).

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

pub const REQUIRED: [&str; 4] = [".local/", "lessons/", ".captures/", ".cache/"];

/// Ensure the required entries are present without changing any existing byte.
pub fn ensure(root: &Path) -> io::Result<()> {
    std::fs::create_dir_all(root)?;
    let path = root.join(".gitignore");
    if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::other(format!("refusing symlink {}", path.display())));
    }
    let existing = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let text = String::from_utf8_lossy(&existing);
    let missing: Vec<&str> = REQUIRED.iter().copied().filter(|entry| !text.lines().any(|line| line == *entry)).collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    if !existing.is_empty() && !existing.ends_with(b"\n") {
        file.write_all(b"\n")?;
    }
    for entry in missing {
        writeln!(file, "{entry}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_2_lib_6_lib_12_gitignore_is_append_only_and_complete() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(".gitignore"), "kept\n.local/").unwrap();
        ensure(t.path()).unwrap();
        assert_eq!(std::fs::read_to_string(t.path().join(".gitignore")).unwrap(), "kept\n.local/\nlessons/\n.captures/\n.cache/\n");
        ensure(t.path()).unwrap();
        assert_eq!(std::fs::read_to_string(t.path().join(".gitignore")).unwrap(), "kept\n.local/\nlessons/\n.captures/\n.cache/\n");
    }
}
