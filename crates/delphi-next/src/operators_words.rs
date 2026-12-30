//! The operator's own words as evidence (LIB-27): a decision is cited as `D-2` or `W-1` and an answer as `O-1 given 1`, since the lines
//! of both lists move at the next save. Ids are looked up in the project's section and in the library's root, and nowhere else.

use crate::library::{self, Library};

/// One decision or one filed answer, as it stands in its list now.
#[derive(Debug, Clone)]
pub(crate) struct Words {
    /// None for a decision typed by hand that has no id yet.
    pub(crate) id: Option<String>,
    /// Its first line and its last, from 1.
    pub(crate) at: (usize, usize),
    pub(crate) words: String,
    /// What there is to say of one that no longer holds.
    pub(crate) then: Option<String>,
}

fn section_list(section: &str, file: &str) -> String {
    format!("projects/{section}/{file}")
}

/// Every decision or answer in the list at `rel`, or nothing when no list of the operator's stands at just that place.
pub(crate) fn list(lib: &Library, rel: &str) -> Option<Vec<Words>> {
    let of = |file: &str| library::section_of(rel).is_some_and(|s| lib.allows(rel) && rel == section_list(s, file));
    let text = || std::fs::read_to_string(lib.root.join(rel)).unwrap_or_default();
    if rel == crate::decisions::FILE || of(crate::decisions::FILE) {
        return Some(crate::decisions::every(&text()));
    }
    of(crate::open::FILE).then(|| crate::open::answers(&text()))
}

/// What the lines `from` to `to` hold, when each of them belongs to one of these.
pub(crate) fn at(held: Vec<Words>, from: usize, to: usize) -> Option<Vec<Words>> {
    let on = |w: &Words, line: usize| (w.at.0..=w.at.1).contains(&line);
    (from..=to).all(|line| held.iter().any(|w| on(w, line))).then(|| held.into_iter().filter(|w| (from..=to).any(|line| on(w, line))).collect())
}

/// Whether this has the form of such an id. `O-1` has it too: what is wrong with it is said where it is looked up.
pub(crate) fn is_id(given: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let entry = |id: &str, kinds: &[&str]| kinds.iter().any(|k| id.strip_prefix(k).is_some_and(number));
    match given.split_whitespace().collect::<Vec<_>>().as_slice() {
        [id] => entry(id, &["D-", "W-", "O-"]),
        [id, "given", n] => entry(id, &["O-"]) && number(n),
        _ => false,
    }
}

/// The list an id belongs to.
fn list_of(section: &str, id: &str) -> String {
    match &id[..1] {
        "W" => crate::decisions::FILE.into(),
        "D" => section_list(section, crate::decisions::FILE),
        _ => section_list(section, crate::open::FILE),
    }
}

/// The decision or answer with this id, or why there is none; nothing where `given` is no such id.
pub(crate) fn find(lib: &Library, section: &str, given: &str) -> Option<Result<Words, String>> {
    let given = given.trim().trim_matches('`');
    if !is_id(given) {
        return None;
    }
    let id = given.split_whitespace().collect::<Vec<_>>().join(" ");
    if id.starts_with('O') && !id.contains(' ') {
        return Some(Err(format!("`{id}` is a question: name the answer, as `{id} given 1`")));
    }
    let mut found: Vec<Words> = list(lib, &list_of(section, &id)).unwrap_or_default().into_iter().filter(|w| w.id.as_deref() == Some(&id)).collect();
    Some(match found.len() {
        0 => Err(format!("`{id}` is no {} here", if id.starts_with('O') { "answer in the open list" } else { "decision" })),
        1 => Ok(found.remove(0)),
        _ => Err(format!("`{id}` stands more than once in {}: give each its own id", list_of(section, &id))),
    })
}

/// What stands inside a `[source: …]`, with each id in it turned into the lines it has now, for what reads files.
pub(crate) fn as_lines(lib: &Library, section: &str, value: &str) -> String {
    if !value.split([',', ';']).any(|part| is_id(part.trim().trim_matches('`'))) {
        return value.into();
    }
    let one = |part: &str| match find(lib, section, part) {
        // From the library's root, also where the project has a file of that name in its own folder.
        Some(Ok(w)) => format!("{}#L{}-L{}", list_of(section, part.trim().trim_matches('`')).replacen(crate::decisions::FILE, if part.trim().trim_matches('`').starts_with('W') { "projects/../decisions.md" } else { crate::decisions::FILE }, 1), w.at.0, w.at.1),
        _ => part.trim().to_string(),
    };
    value.split([',', ';']).map(one).collect::<Vec<_>>().join(", ")
}

/// A line of evidence with every pointer to lines of these lists turned into ids. What has no id, or stands in another project's list, keeps
/// its lines.
pub(crate) fn by_id(lib: &Library, repo: &std::path::Path, section: &str, evidence: &str) -> String {
    let ids = |path: &str, from: usize, to: usize| -> Option<Vec<String>> {
        let path = crate::answer::clean_path(path);
        if repo.join(&path).is_file() {
            return None;
        }
        let rel = library::path_in(&lib.root, &lib.root.join(path))?;
        let here = rel == crate::decisions::FILE || library::section_of(&rel) == Some(section);
        at(list(lib, &rel).filter(|_| here)?, from, to)?.into_iter().map(|w| w.id).collect()
    };
    let mut out = evidence.to_string();
    for (s, e) in crate::answer::source_spans(evidence).into_iter().rev() {
        let Some((.., inner)) = crate::answer::source_span(&evidence[s..e]) else { continue };
        let parts = crate::ground::parts(repo, &inner);
        let turned: Vec<Option<Vec<String>>> = parts.iter().map(|(_, place)| place.as_ref().and_then(|(path, from, to)| ids(path, *from, *to))).collect();
        if turned.iter().all(Option::is_none) {
            continue;
        }
        let whole = |(part, place): &(String, Option<crate::answer::Place>)| place.as_ref().map_or(part.clone(), |(path, from, to)| format!("{path}#L{from}-L{to}"));
        let all: Vec<String> = parts.iter().zip(turned).flat_map(|(part, ids)| ids.unwrap_or_else(|| vec![whole(part)])).map(|p| format!("[source: {p}]")).collect();
        out.replace_range(s..e, &all.join(" "));
    }
    out
}
