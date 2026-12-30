//! The lines of a source's record (LIB-2), changed one field at a time: what another command wrote stays byte for byte (CAP-12, LIB-25).

use crate::frontmatter::{self, Front};
use crate::library::Library;

/// One field of the front matter with every line it takes.
pub(crate) struct Block {
    pub key: String,
    pub lines: Vec<String>,
}

impl Block {
    pub fn new(key: &str, values: &[String]) -> Block {
        let lines = match values {
            [one] => vec![format!("{key}: {one}")],
            many => std::iter::once(format!("{key}:")).chain(many.iter().map(|v| format!("  - {v}"))).collect(),
        };
        Block { key: key.into(), lines }
    }
}

/// The fields of a record in order, and what stands after them. `None` when it has no front matter.
pub(crate) fn blocks(text: &str) -> Option<(Vec<Block>, &str)> {
    let (front, body) = frontmatter::split(text);
    if front.body_line == 1 {
        return None;
    }
    let mut out: Vec<Block> = Vec::new();
    let mut list_key = String::new();
    for line in text.lines().skip(1).take(front.body_line - 3) {
        let key = line.split_once(':').filter(|(k, _)| !line.starts_with(['#', ' ', '-', '\t']) && !k.trim().is_empty()).map(|(k, v)| (k.trim(), v.trim()));
        match key {
            Some((key, val)) => {
                list_key = if val.is_empty() || (val.starts_with('[') && val.ends_with(']')) { key.into() } else { String::new() };
                out.push(Block { key: key.into(), lines: vec![line.into()] });
            }
            // Only list items under a list field belong to that field; every comment, blank line, indented line or plain note stays its own (CAP-12).
            None if !list_key.is_empty() && line.starts_with([' ', '-']) && line.trim_start().starts_with("- ") => match out.last_mut() {
                Some(last) if last.key == list_key => last.lines.push(line.into()),
                _ => out.push(Block { key: list_key.clone(), lines: vec![line.into()] }),
            },
            None => out.push(Block { key: String::new(), lines: vec![line.into()] }),
        }
    }
    Some((out, body))
}

pub(crate) fn text_of(blocks: &[Block], body: &str) -> String {
    let lines: String = blocks.iter().flat_map(|b| &b.lines).map(|l| format!("{l}\n")).collect();
    format!("---\n{lines}---\n{body}")
}

pub(crate) fn write(lib: &Library, rel: &str, text: &str) -> Result<(), String> {
    let target = lib.root.join(rel);
    std::fs::create_dir_all(target.parent().unwrap_or(&lib.root)).map_err(|e| e.to_string())?;
    let tmp = target.with_extension("md.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("cannot replace the source record: {e}"))
}

/// Change the record at `rel`; the caller holds the source's lock. Nothing is written when `change` refuses.
pub(crate) fn change(lib: &Library, rel: &str, change: impl FnOnce(&Front, &mut Vec<Block>) -> Result<(), String>) -> Result<(), String> {
    let text = std::fs::read_to_string(lib.root.join(rel)).map_err(|e| format!("cannot read the source record: {e}"))?;
    let (mut fields, body) = blocks(&text).ok_or("the source record has no front matter")?;
    change(&frontmatter::split(&text).0, &mut fields)?;
    write(lib, rel, &text_of(&fields, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_25_6_a_record_taken_apart_and_put_together_is_the_same() {
        for text in ["---\ntitle: \"a: b\"\nregistry:\n  - \"x: y\"\n- z\nlooked_up: 2026-12-01\n\nodd line\n---\nBody\n\n---\nmore", "---\na: 1\n---\n"] {
            let (fields, body) = blocks(text).unwrap();
            assert_eq!(text_of(&fields, body), text);
        }
        assert!(blocks("# no front matter\n").is_none());
        let (fields, _) = blocks("---\na: 1\nb:\n  - x: y\n  - z\nc: 2\n---\n").unwrap();
        assert_eq!(fields.iter().map(|b| (b.key.as_str(), b.lines.len())).collect::<Vec<_>>(), [("a", 1), ("b", 3), ("c", 1)]);
    }
}
