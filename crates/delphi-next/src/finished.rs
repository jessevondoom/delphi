//! `delphi check <file> --finished` (CHK-15): what Delphi's own bookkeeping left behind in work meant for others.

use crate::check::{Finding, Level};
use crate::library::Library;
use crate::project::Place;
use std::collections::BTreeSet;

const PHRASES: [&str; 5] =
    ["our notes show", "our notes say", "according to our notes", "per our notes", "delphi-index.md"];

/// Every `D-<n>` or `W-<n>` that stands alone in `text`.
fn ids(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|w| w.strip_prefix("D-").or_else(|| w.strip_prefix("W-")).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        .collect()
}

/// Only an id this library holds is reported, so a D-3 visa in a project with two decisions is left alone.
pub fn check(library: &Library, place: &Place, path: &str, text: &str) -> Result<Vec<Finding>, String> {
    let mut lists = vec![crate::decisions::everywhere_path(&library.root)];
    if let Place::Known { id, .. } = place {
        lists.push(crate::decisions::project_path(&library.root, id));
    }
    let mut held = BTreeSet::new();
    for list in lists {
        match std::fs::read_to_string(&list) {
            Ok(t) => held.extend(t.lines().filter_map(|l| l.strip_prefix("- ")).filter_map(|l| ids(l.split(' ').next()?).first().map(|i| i.to_string()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read {}: {e}", list.display())),
        }
    }
    let mut out = Vec::new();
    let mut fail = |line: usize, reason: String| out.push(Finding { path: path.into(), line, rule: "CHK-15", level: Level::Failed, reason });
    for (i, line) in text.lines().enumerate() {
        for id in ids(line).into_iter().filter(|id| held.contains(*id)) {
            fail(i + 1, format!("`{id}` is the id of a saved decision; readers do not have the list"));
        }
        let lower = line.to_lowercase();
        for phrase in PHRASES.iter().filter(|p| lower.contains(*p)) {
            fail(i + 1, format!("`{}` speaks of Delphi's records, which readers do not have", phrase.trim()));
        }
        if lower.replace("delphi-index.md", "").split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "delphi") {
            fail(i + 1, "`delphi` speaks of Delphi's records, which readers do not have".into());
        }
    }
    if out.is_empty() {
        out.push(Finding { path: path.into(), line: 1, rule: "CHK-15", level: Level::Checked, reason: "no decision id or record phrase left in".into() });
    }
    Ok(out)
}
