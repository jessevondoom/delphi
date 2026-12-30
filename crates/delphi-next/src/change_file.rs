//! `spec/change.toml`: what a project says about its changes. One reader for every rule that uses it (CHK-17, CHK-19, SKILL-4).

use std::path::Path;

pub const FILE: &str = "spec/change.toml";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeFile {
    /// The one test command: a program and its arguments (CHK-19).
    pub test: Option<Vec<String>>,
    /// The branch that changes are held against, when it is not the local `main`.
    pub base: Option<String>,
    /// Paths that are documents and no software; a folder ends in `/`.
    pub documents: Vec<String>,
    /// The files that decide whether work passes, written the same way (CHK-17).
    pub checks: Vec<String>,
}

/// Whether one of these lists names a path.
pub fn holds(list: &[String], path: &str) -> bool {
    list.iter().any(|p| if p.ends_with('/') { path.starts_with(p.as_str()) } else { p == path })
}

pub fn parse(text: &str) -> Result<ChangeFile, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("{e}").trim().replace('\n', " "))?;
    let list = |key: &str| -> Result<Option<Vec<String>>, String> {
        let Some(value) = table.get(key) else { return Ok(None) };
        let items = value.as_array().and_then(|a| a.iter().map(|v| v.as_str().map(String::from)).collect::<Option<Vec<_>>>());
        items.map(Some).ok_or_else(|| format!("`{key}` must be a list of texts"))
    };
    let test = list("test")?;
    if test.as_ref().is_some_and(|t| t.first().is_none_or(|p| p.trim().is_empty())) {
        return Err("`test` names no program".into());
    }
    let base = match table.get("base") {
        None => None,
        Some(v) => Some(v.as_str().filter(|b| !b.trim().is_empty() && !b.starts_with('-')).ok_or("`base` must name a branch")?.to_string()),
    };
    Ok(ChangeFile { test, base, documents: list("documents")?.unwrap_or_default(), checks: list("checks")?.unwrap_or_default() })
}

/// The file of the project at `root`; a project without one names nothing.
pub fn read(root: &Path) -> Result<ChangeFile, String> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).map_err(|e| format!("cannot read {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ChangeFile::default()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_19_the_file_names_one_command_and_a_mistake_in_it_is_said() {
        let read = parse("test = [\"cargo\", \"test\"]\nbase = \"trunk\"\ndocuments = [\"art/\"]\nchecks = [\"scripts/\"]\n").unwrap();
        assert_eq!(read, ChangeFile { test: Some(vec!["cargo".into(), "test".into()]), base: Some("trunk".into()), documents: vec!["art/".into()], checks: vec!["scripts/".into()] });
        assert_eq!(parse("").unwrap(), ChangeFile::default());
        for wrong in ["test = \"cargo test\"", "test = []", "test = [1]", "base = \"--upload-pack=x\"", "test = ["] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }
}
