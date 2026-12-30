//! The search for a name or wording that had to go (LIB-24): the text files of the checkout a close runs in, or of the project's folder.

use crate::status::{Git, Opened};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Where a close runs: a git checkout, or the project's folder where there is no git.
pub(crate) struct Checkout {
    pub(crate) root: PathBuf,
    git: Option<Git>,
    /// Why git could not be read, where the folder is in a git repository.
    trouble: Option<String>,
}

impl Checkout {
    /// Git is never required: a computer without it has plain folders.
    pub(crate) fn of(here: &Path, project: &Path) -> Checkout {
        let (git, trouble) = match Git::open(here) {
            Opened::Repo(git) => (Some(git), None),
            Opened::None => (None, None),
            Opened::Unknown(e) => (None, crate::project::git_root(here).map(|_| format!("git could not be read ({e})"))),
        };
        Checkout { root: git.as_ref().map_or(project, |g| g.root.as_path()).to_path_buf(), git, trouble }
    }

    /// The commit this checkout stands at, and whether everything in it is committed. `None` without git.
    pub(crate) fn commit(&self) -> Option<String> {
        if let Some(e) = &self.trouble {
            return Some(format!("unknown: {e}"));
        }
        let git = self.git.as_ref()?;
        let head = match git.run(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]) {
            Ok(r) if r.ok => r.out.trim().to_string(),
            _ => "none yet".into(),
        };
        let clean = git.run(&["status", "--porcelain", "--untracked-files=normal", "--ignore-submodules=dirty"]).is_ok_and(|r| r.ok && r.out.is_empty());
        Some(if clean { head } else { format!("{head}, with files not yet committed") })
    }

    /// The full id of a commit named by its first digits.
    pub(crate) fn has_commit(&self, id: &str) -> Option<String> {
        let r = self.git.as_ref()?.run(&["rev-parse", "--verify", "--quiet", &format!("{id}^{{commit}}")]).ok()?;
        r.ok.then(|| r.out.trim().to_string())
    }

    /// Every file of the checkout, those git ignores apart, as paths from its root.
    pub(crate) fn files(&self) -> Result<Vec<String>, String> {
        // Which files git ignores cannot be told without it.
        if let Some(e) = &self.trouble {
            return Err(e.clone());
        }
        let mut files: Vec<String> = match &self.git {
            Some(git) => {
                let r = git.run(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
                if !r.ok {
                    return Err(format!("git ls-files failed: {}", r.err));
                }
                r.out.split('\0').filter(|f| !f.is_empty()).map(String::from).collect()
            }
            None => {
                let mut found = Vec::new();
                for entry in walkdir::WalkDir::new(&self.root).into_iter().filter_entry(|e| e.file_name() != ".git") {
                    let entry = entry.map_err(|e| format!("cannot read the folder: {e}"))?;
                    if let Some(rel) = entry.path().strip_prefix(&self.root).ok().filter(|_| entry.file_type().is_file()) {
                        found.push(rel.to_string_lossy().into_owned());
                    }
                }
                found
            }
        };
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Every place that holds one of `old`. A file that cannot be read may hold them, so it counts as a place too.
    /// What Delphi itself keeps the operator's words in is no such place: its index note, and the lists of `library` when that lies in here.
    pub(crate) fn places(&self, old: &[String], library: &Path) -> Result<Vec<Place>, String> {
        let wanted: Vec<Vec<String>> = old.iter().map(|w| words(w)).collect();
        let files = self.files()?;
        let step = crate::wait::start("searching the files for the old words", None);
        let mut out = Vec::new();
        for (n, file) in files.iter().enumerate() {
            step.count(n, files.len());
            let path = self.root.join(file);
            if is_list_of(library, &path) {
                continue;
            }
            match text(&path) {
                Ok(None) => {}
                Ok(Some(text)) if path.file_name().is_some_and(|n| n == crate::index_note::FILE) && crate::index_note::is_ours(&text) => {}
                Ok(Some(text)) => {
                    let mut lines: Vec<usize> = wanted.iter().flat_map(|w| lines_with(&text, w)).collect();
                    lines.sort_unstable();
                    lines.dedup();
                    out.extend(lines.into_iter().map(|line| Place { file: file.clone(), line: Some(line) }));
                }
                Err(_) => out.push(Place { file: file.clone(), line: None }),
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) file: String,
    /// `None` for a file that could not be read.
    pub(crate) line: Option<usize>,
}

impl Place {
    pub(crate) fn text(&self) -> String {
        match self.line {
            Some(line) => format!("{}:{line}", crate::status::clean(&self.file)),
            None => format!("{} (it could not be read)", crate::status::clean(&self.file)),
        }
    }
}

/// `<path>[#L<line>]: <why>`: a place where the old words rightly stay.
pub(crate) struct Stays {
    file: String,
    line: Option<usize>,
}

impl Stays {
    pub(crate) fn parse(given: &str) -> Option<Stays> {
        let (place, why) = given.split_once(": ")?;
        let place = place.trim().trim_start_matches("./");
        if place.is_empty() || why.trim().is_empty() {
            return None;
        }
        let line = place.rsplit_once("#L").and_then(|(file, n)| Some((file, n.parse().ok()?)));
        Some(line.map_or(Stays { file: place.into(), line: None }, |(file, n)| Stays { file: file.into(), line: Some(n) }))
    }

    pub(crate) fn covers(&self, place: &Place) -> bool {
        self.file == place.file && (self.line.is_none() || self.line == place.line)
    }
}

/// Whether this is `decisions.md`, `open.md` or a page in `reviews/` of the library itself.
fn is_list_of(library: &Path, path: &Path) -> bool {
    let list = path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(crate::decisions::FILE) || n.eq_ignore_ascii_case(crate::open::FILE));
    let page = path.parent().and_then(Path::file_name).is_some_and(|n| n == crate::review::FOLDER);
    if !list && !page {
        return false;
    }
    let (Ok(library), Ok(path)) = (library.canonicalize(), path.canonicalize()) else { return false };
    let Some(folder) = path.strip_prefix(&library).ok().and_then(Path::parent) else { return false };
    let section = |f: Option<&Path>| f.and_then(Path::parent) == Some(Path::new("projects"));
    list && (folder == Path::new("") || section(Some(folder))) || page && section(folder.parent())
}

/// A file's text; `None` for a link, a folder, a file that is gone and one that is no text, as git tells them: by a zero byte near its start.
fn text(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Ok(None),
        // git also lists a file that was deleted and not yet committed. A name it could not give as text is no such file.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !path.to_string_lossy().contains('\u{fffd}') => return Ok(None),
        Err(e) => return Err(e),
    }
    crate::wait::file_read();
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.by_ref().take(8_000).read_to_end(&mut bytes)?;
    if bytes.contains(&0) {
        return Ok(None);
    }
    file.read_to_end(&mut bytes)?;
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

fn joins(c: char) -> bool {
    c.is_whitespace() || c == '-' || c == '_'
}

/// The single words of an old wording, in small letters. Empty when it holds none to look for.
pub(crate) fn words(old: &str) -> Vec<String> {
    let found: Vec<String> = old.to_lowercase().split(joins).filter(|w| !w.is_empty()).map(String::from).collect();
    if found.iter().any(|w| w.chars().any(char::is_alphanumeric)) { found } else { Vec::new() }
}

/// What may stand between two words: spaces, a hyphen, an underscore or one line break, after which a comment or quotation sign of the
/// next line may follow. The rest after it, or `None` when nothing stands there.
fn after_join(rest: &str) -> Option<&str> {
    let mut breaks = 0;
    let end = rest.find(|c: char| {
        breaks += usize::from(c == '\n');
        breaks > 1 || !(joins(c) || breaks == 1 && matches!(c, '/' | '*' | '#' | '>' | '!' | ';'))
    });
    end.filter(|end| *end > 0).map(|end| &rest[end..])
}

/// The lines, counted from 1, on which the words begin. They begin where a word begins, so "preview page" does not hold "review page".
fn lines_with(text: &str, words: &[String]) -> Vec<usize> {
    let Some(first) = words.first() else { return Vec::new() };
    let text = text.to_lowercase();
    text.match_indices(first.as_str())
        .filter(|(at, _)| !(first.starts_with(char::is_alphanumeric) && text[..*at].ends_with(char::is_alphanumeric)))
        .filter(|(at, _)| words[1..].iter().try_fold(&text[at + first.len()..], |rest, w| after_join(rest)?.strip_prefix(w.as_str())).is_some())
        .map(|(at, _)| text[..at].matches('\n').count() + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_24_old_words_are_found_however_they_are_joined_and_only_where_a_word_begins() {
        let on = |text: &str| lines_with(text, &words("Review Page"));
        for held in ["review page", "REVIEW-PAGE", "old_review_page", "(review  pages)", "a review\r\n\t page", "> review\n> page", "review\u{a0}page"] {
            assert_eq!(on(held), [1], "{held:?}");
        }
        for free in ["preview page", "reviewpage", "review, page", "reviews page", "review\n\npage", "review"] {
            assert!(on(free).is_empty(), "{free:?}");
        }
        assert_eq!(on("x\nİ review page\n\nreview-\npage"), [2, 4]);
        assert!(words(" - _ ").is_empty());
    }
}
