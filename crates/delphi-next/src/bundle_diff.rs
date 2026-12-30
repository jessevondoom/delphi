//! What is different between the accepted version of a bundle and a new one, for a person to read (LAYER-9). Old and new lines carry
//! words, not colours: `was |` and `now |`. The bar also keeps a line of a file from passing for a line of the preview.

use crate::bundle::text;
use delphi_bundle::carry;
use delphi_guard::share_check::Files;

/// Changed knowledge lines shown before the rest is only counted. Text an agent is told to follow, and decisions, are never cut.
const SHOWN: usize = 200;

/// The author's own settings in `bundle.toml`, a line each. What `make` writes is left out where it follows from the files; the version,
/// the date, the key and the texts without a final check are said elsewhere.
pub(crate) fn settings(files: &Files) -> Vec<String> {
    let Ok(mut all) = text(files, carry::MANIFEST).parse::<toml::Table>() else { return Vec::new() };
    const DERIVED: [&str; 4] = ["sections", "agents", "touches", "extends"];
    let mut plain = all.clone();
    plain.retain(|k, _| !DERIVED.contains(&k));
    let mut made = plain.clone();
    carry::fill_tables(files, &mut made);
    if made == all {
        all = plain;
    }
    for (table, keys) in [("bundle", vec!["version", "review_by", "schema", "unchecked"]), ("publisher", vec!["did"])] {
        if let Some(t) = all.get_mut(table).and_then(|t| t.as_table_mut()) {
            t.retain(|k, _| !keys.contains(&k));
        }
    }
    toml::to_string(&all).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

/// Whether the settings hold more than a name, a title and who made it: something a reader has to be shown.
pub(crate) fn unusual_settings(files: &Files) -> Option<Vec<String>> {
    let lines = settings(files);
    lines.iter().any(|l| l.starts_with('[') && l != "[bundle]" && l != "[publisher]").then_some(lines)
}

/// Whether the list of pages is what `make` writes. One that is not may hold anything, so it is shown like a page.
pub(crate) fn index_is_made(files: &Files) -> bool {
    let title = text(files, carry::MANIFEST).parse::<toml::Table>().ok().and_then(|t| t.get("bundle")?.get("title")?.as_str().map(String::from)).unwrap_or_default();
    files.get(carry::INDEX).is_none_or(|b| carry::index(&title, files, carry::is_package(text(files, carry::MANIFEST))).is_some_and(|i| i.as_bytes() == b))
}

/// The lines only one side has, in reading order; `true` for the new side. `room` bounds the work: past it, all of the old part comes
/// before all of the new, which is still every changed line.
pub(crate) fn lines<'a>(old: &[&'a str], new: &[&'a str], room: &mut usize) -> Vec<(bool, &'a str)> {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (a, b) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    let cells = (a.len() + 1).saturating_mul(b.len() + 1);
    if cells > *room {
        return a.iter().map(|l| (false, *l)).chain(b.iter().map(|l| (true, *l))).collect();
    }
    *room -= cells;
    // The longest run of lines both have, counted from the end.
    let width = b.len() + 1;
    let mut same = vec![0u32; cells];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            same[i * width + j] = if a[i] == b[j] { same[(i + 1) * width + j + 1] + 1 } else { same[(i + 1) * width + j].max(same[i * width + j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            (i, j) = (i + 1, j + 1);
        } else if i < a.len() && (j == b.len() || same[(i + 1) * width + j] >= same[i * width + j + 1]) {
            out.push((false, a[i]));
            i += 1;
        } else {
            out.push((true, b[j]));
            j += 1;
        }
    }
    out
}

/// Every line one page has and the other has not.
pub(crate) fn page_changes(old: &str, new: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    lines(&a, &b, &mut 4_000_000).into_iter().map(|(new, l)| format!("  {} | {l}\n", if new { "now" } else { "was" })).collect()
}

fn name(files: &Files, path: &str) -> String {
    let field = |k| carry::field(text(files, path), k).unwrap_or_default();
    let what = match path.split('/').next().unwrap_or("") {
        _ if path == carry::AGREED => "decisions".to_string(),
        "skills" => format!("skill: {}", field("name")),
        "agents" => format!("specialist: {}", field("name")),
        "behavior" => format!("advice for a role: {}", carry::title(text(files, path)).unwrap_or_default()),
        _ => format!("page: {}", carry::title(text(files, path)).unwrap_or_default()),
    };
    format!("{what}  [{path}]")
}

/// Everything that is different. `rest` is the command that shows it without a cut; `all` is that command's answer.
pub(crate) fn changes(old: &Files, new: &Files, all: bool, rest: &str) -> String {
    let skip = |p: &str| [carry::MANIFEST, carry::FILES_JSON, carry::SIG_JSON].contains(&p) || (p == carry::INDEX && index_is_made(old) && index_is_made(new));
    let only = |a: &Files, b: &Files| a.keys().filter(|p| !skip(p) && !b.contains_key(*p)).cloned().collect::<Vec<_>>();
    let (added, removed) = (only(new, old), only(old, new));
    let changed: Vec<String> = new.iter().filter(|(p, b)| !skip(p) && old.get(*p).is_some_and(|o| o != *b)).map(|(p, _)| p.clone()).collect();
    let mut out = String::new();
    for (heading, paths, files) in [("Added", &added, new), ("Changed", &changed, new), ("Removed", &removed, old)] {
        if !paths.is_empty() {
            out.push_str(&format!("\n{heading} ({}):\n{}", paths.len(), paths.iter().map(|p| format!("  - {}\n", name(files, p))).collect::<String>()));
        }
    }
    let mut room = 4_000_000;
    let (before, now) = (settings(old), settings(new));
    let refs = |v: &'_ [String]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut parts: Vec<(String, Vec<String>, Vec<String>, bool)> = vec![("the bundle's own settings".into(), refs(&before), refs(&now), true)];
    let split = |files: &Files, path: &str| text(files, path).lines().map(String::from).collect::<Vec<_>>();
    // Decisions first, then what agents follow, then knowledge.
    let rank = |p: &String| (p != carry::AGREED, p.starts_with("knowledge/"));
    let mut ordered = changed.clone();
    ordered.sort_by_key(|p| rank(p));
    for p in &ordered {
        parts.push((p.clone(), split(old, p), split(new, p), p == carry::AGREED || !p.starts_with("knowledge/")));
    }
    let (mut knowledge, mut hidden, mut hidden_in) = (0, 0, 0);
    for (what, before, now, whole) in &parts {
        let (a, b): (Vec<&str>, Vec<&str>) = (before.iter().map(String::as_str).collect(), now.iter().map(String::as_str).collect());
        let diff = lines(&a, &b, &mut room);
        if diff.is_empty() {
            if what.contains('/') {
                out.push_str(&format!("\nChanged in {what}: only how its lines end\n"));
            }
            continue;
        }
        let take = if *whole || all { diff.len() } else { SHOWN.saturating_sub(knowledge).min(diff.len()) };
        if !whole {
            knowledge += take;
        }
        if take < diff.len() {
            hidden += diff.len() - take;
            hidden_in += 1;
        }
        if take > 0 {
            out.push_str(&format!("\nChanged in {what}:\n{}", diff[..take].iter().map(|(new, l)| format!("  {} | {l}\n", if *new { "now" } else { "was" })).collect::<String>()));
        }
    }
    if hidden > 0 {
        out.push_str(&format!("\nNOT SHOWN: {hidden} more changed lines in {hidden_in} pages. To see them all, run: {rest}\n"));
    }
    for p in added.iter().filter(|p| *p == carry::AGREED || !p.starts_with("knowledge/")) {
        out.push_str(&whole(new, p));
    }
    for p in removed.iter().filter(|p| *p == carry::AGREED) {
        out.push_str(&format!("\nIt no longer carries these decisions:\n{}", carry::agreed(text(old, p)).unwrap_or_default().iter().map(|d| format!("  - {d}\n")).collect::<String>()));
    }
    if out.is_empty() { "\nNothing in it is different but the version.\n".into() } else { out }
}

pub(crate) fn whole(files: &Files, path: &str) -> String {
    format!("\nThe whole text of {path}:\n{}", text(files, path).lines().map(|l| format!("  | {l}\n")).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn layer_9_a_line_diff_shows_every_changed_line_once() {
        let (old, new) = (["a", "b", "c", "d"], ["a", "x", "c", "d", "e"]);
        let want = vec![(false, "b"), (true, "x"), (true, "e")];
        assert_eq!(lines(&old, &new, &mut 1000), want);
        assert_eq!(lines(&old, &new, &mut 0), [(false, "b"), (false, "c"), (false, "d"), (true, "x"), (true, "c"), (true, "d"), (true, "e")], "with no room left nothing is hidden");
        assert!(lines(&old, &old, &mut 0).is_empty());
        assert_eq!(lines(&[], &new, &mut 1000).len(), 5);
    }
}
