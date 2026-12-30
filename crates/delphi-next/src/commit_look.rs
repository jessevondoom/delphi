//! `check change --staged [--message <file>]` and `check change --hook` (CHK-21): a commit, looked at before git makes it.
//!
//! It reads what git is about to commit, as git holds it, and names only what this commit brings in. It is there for what is cheap to
//! mend now; it does not stop an agent that means to go round it.

use crate::change::{self, Commit};
use crate::change_file::{self, ChangeFile, FILE};
use crate::check::{Finding, Level};
use crate::cli::{fail, library_and_place, Ctx, Outcome};
use crate::project::Place;
use crate::status::{clean, Git, Opened};
use crate::{md_links, spec};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) const HOOK: &str = "--hook";
/// The hook of Delphi's own repository, and the one `--hook` prints.
const SCRIPT: &str = include_str!("../../../scripts/hooks/commit-msg");
const LOG: &str = ".local/commit-looks.txt";
const LARGE: u64 = 50_000_000;
/// Folders that tools fill by themselves; `.cargo` and `target` have conditions of their own.
const FILLED: [&str; 5] = ["node_modules", ".venv", "__pycache__", ".rustup", ".cargo"];
const SKIP: &str = "`git commit --no-verify` makes this commit without the look and needs no permission";
const BUILDER: &str = "when the cause is not plain, ask the builder";
/// What git has below a scissors line is not kept.
const SCISSORS: &str = " ------------------------ >8 ------------------------";

/// Why the look could not be made: the fixed words for the log, which hold no name and no text, and what happened.
struct Broken(&'static str, String);

impl From<String> for Broken {
    fn from(e: String) -> Self {
        Broken("git could not be read", e)
    }
}

/// The files of one state of the project, and the folders that hold them.
struct Tree {
    /// The mode and the id of each file.
    files: BTreeMap<String, (String, String)>,
    folders: HashSet<String>,
}

impl Tree {
    fn new(files: BTreeMap<String, (String, String)>) -> Tree {
        let mut folders = HashSet::new();
        for path in files.keys() {
            let mut at = path.as_str();
            while let Some((folder, _)) = at.rsplit_once('/') {
                if !folders.insert(folder.to_string()) {
                    break;
                }
                at = folder;
            }
        }
        Tree { files, folders }
    }

    fn holds(&self, path: &str) -> bool {
        // What lies behind a symbolic link or in a repository of its own is not looked at.
        let elsewhere = |p: &str| self.files.get(p).is_some_and(|(mode, _)| mode == "120000" || mode == "160000");
        path.is_empty() || self.files.contains_key(path) || self.folders.contains(path) || path.match_indices('/').any(|(i, _)| elsewhere(&path[..i]))
    }

    /// The file or folder of this name in other capitals: on some computers the folder finds it, and git does not.
    fn in_other_capitals(&self, path: &str) -> Option<&str> {
        let low = path.to_lowercase();
        self.files.keys().chain(&self.folders).find(|p| p.to_lowercase() == low).map(String::as_str)
    }

    /// Whether a link in the file `from` leads somewhere in the project.
    fn leads(&self, from: &str, to: &str) -> bool {
        [Some(to.to_string()), decoded(to)].into_iter().flatten().filter_map(|to| joined(from, &to)).any(|p| self.holds(&p))
    }
}

/// A link's path from the top of the project, or `None` when it leaves the project.
fn joined(from: &str, to: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The text with `%20` and its like read, when it holds any.
fn decoded(to: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut rest = to.as_bytes();
    while let Some((c, tail)) = rest.split_first() {
        let hex = (*c == b'%').then(|| tail.get(..2)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(*c));
        rest = &tail[if hex.is_some() { 2 } else { 0 }..];
    }
    to.contains('%').then(|| String::from_utf8(out).ok()).flatten()
}

/// One file that the commit adds, changes, moves or takes away.
struct Change {
    old: Option<String>,
    new: Option<String>,
    old_id: String,
    new_id: String,
}

/// The state before the commit and after it, and what lies between. A first commit is held against nothing.
fn trees(git: &Git) -> Result<(Tree, Tree, Vec<Change>), String> {
    let read = |args: &[&str]| git.run(args).and_then(|r| if r.ok { Ok(r.out) } else { Err(format!("git could not read the commit: {}", r.err)) });
    let first = !git.names("HEAD^{commit}");
    let empty = if first { read(&["hash-object", "-t", "tree", "--stdin"])? } else { String::new() };
    let mut files = BTreeMap::new();
    if !first {
        for e in read(&["ls-tree", "-r", "-z", "--full-tree", "HEAD"])?.split('\0') {
            if let Some((mode, id, path)) = e.split_once('\t').and_then(|(m, path)| Some((m.split(' ').next()?, m.rsplit(' ').next()?, path))) {
                files.insert(path.to_string(), (mode.to_string(), id.to_string()));
            }
        }
    }
    let before = Tree::new(files.clone());
    // A file only announced with `git add -N` is in no commit yet.
    let args = ["diff-index", "--cached", "--raw", "-z", "--no-abbrev", "-M", "-l400", "--ita-invisible-in-index", "--no-ext-diff", "--no-textconv", "--ignore-submodules=none"];
    let raw = read(&[&args[..], &[if first { empty.trim() } else { "HEAD" }, "--"]].concat())?;
    let mut parts = raw.split('\0');
    let mut changes = Vec::new();
    while let Some(head) = parts.next().filter(|h| !h.is_empty()) {
        let f: Vec<&str> = head.trim_start_matches(':').split(' ').collect();
        let (Some(path), [_, mode, old_id, new_id, how]) = (parts.next(), &f[..]) else { return Err("git gave a list that could not be read".into()) };
        let (old, new) = match how.as_bytes().first() {
            Some(b'A') => (None, Some(path)),
            Some(b'D') => (Some(path), None),
            Some(b'R') => (Some(path), parts.next()),
            _ => (Some(path), Some(path)),
        };
        old.map(|p| files.remove(p));
        if let Some(p) = new {
            files.insert(p.to_string(), (mode.to_string(), new_id.to_string()));
        }
        changes.push(Change { old: old.map(String::from), new: new.map(String::from), old_id: old_id.to_string(), new_id: new_id.to_string() });
    }
    Ok((before, Tree::new(files), changes))
}

/// The texts of these files, by id.
fn texts(git: &Git, ids: &BTreeSet<&str>) -> Result<HashMap<String, String>, String> {
    let ids: Vec<&str> = ids.iter().copied().collect();
    let out = git.objects("--batch", &ids)?;
    let mut texts = HashMap::new();
    let mut rest = &out[..];
    while let Some(end) = rest.iter().position(|c| *c == b'\n') {
        let head = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        // `<id> blob <size>`, or `<id> missing` when only a part of the repository was cloned.
        if let [id, _, size] = head.split(' ').collect::<Vec<_>>()[..] {
            let size: usize = size.parse().ok().filter(|n| *n < rest.len()).ok_or("git gave a file that could not be read")?;
            texts.insert(id.to_string(), String::from_utf8_lossy(&rest[..size]).into_owned());
            rest = &rest[size + 1..];
        }
    }
    Ok(texts)
}

fn stop(path: &str, line: usize, code: &str, what: String, next: &str, ask: &str) -> Finding {
    Finding { path: clean(path), line, rule: "CHK-21", level: Level::Failed, reason: format!("{code}: {what}; next: {next}; {ask}") }
}

/// `git`, told to read names as they stand where one holds a sign that it would take for a pattern.
fn git_for<'a>(names: impl IntoIterator<Item = &'a str>) -> &'static str {
    if names.into_iter().any(|n| n.starts_with(':') || n.contains(['*', '?', '[', '\\'])) { "git --literal-pathspecs" } else { "git" }
}

/// The line of a `.gitignore` that means the path as it stands, whatever signs of a pattern it holds.
fn ignore_line(path: &str) -> String {
    let name = path.trim_end_matches(' ');
    let mut line = String::from("/"); // without it, a name at the top would mean every folder of that name
    for c in name.chars() {
        line.extend(matches!(c, '*' | '?' | '[' | '\\').then_some('\\'));
        line.push(c);
    }
    line + &"\\ ".repeat(path.len() - name.len())
}

/// The folder filled by a tool that a file lies in, the outermost one.
fn filled<'a>(path: &'a str, tree: &Tree) -> Option<&'a str> {
    path.match_indices('/').find_map(|(end, _)| {
        let (above, name) = path[..end].rsplit_once('/').map_or(("", &path[..end]), |(a, n)| (&path[..a.len() + 1], n));
        let own = name == ".cargo" && matches!(&path[end + 1..], "config" | "config.toml");
        let built = name == "target" && tree.files.contains_key(&format!("{above}Cargo.toml"));
        ((FILLED.contains(&name) && !own) || built).then_some(&path[..end])
    })
}

/// `stray`: a file too large to be kept in git, and a folder that a tool fills by itself.
fn strays(git: &Git, before: &Tree, after: &Tree, changes: &[Change]) -> Result<Vec<Finding>, String> {
    let blob = |id: &str| id.bytes().any(|c| c != b'0');
    let ids: BTreeSet<&str> = changes.iter().flat_map(|c| [c.old_id.as_str(), c.new_id.as_str()]).filter(|id| blob(id)).collect();
    let ids: Vec<&str> = ids.into_iter().collect();
    let sizes = String::from_utf8_lossy(&git.objects("--batch-check", &ids)?).into_owned();
    let size: HashMap<&str, u64> = sizes.lines().filter_map(|l| Some((l.split(' ').next()?, l.rsplit(' ').next()?.parse().ok()?))).collect();
    let size = |id: &str| size.get(id).copied().unwrap_or(0);
    let quoted = |paths: BTreeSet<&str>| paths.into_iter().map(crate::capture::shell_quote).collect::<Vec<_>>().join(" ");
    // What was moved is under its old name in git again, and no longer in the folder.
    let lost = |old: &[&str]| old.iter().any(|p| !git.root.join(p).symlink_metadata().is_ok_and(|m| !m.is_dir()));
    let missing = |old: &[&str]| if lost(old) { "; the old name is then missing from the folder, so `git commit -a` would take it out of git" } else { "" };
    // The files that leave git here, the largest first: git does not see a file that was renamed and changed much as the same one.
    let mut gone: Vec<(&str, u64)> = changes.iter().filter(|c| c.new.is_none()).filter_map(|c| Some((c.old.as_deref()?, size(&c.old_id)))).collect();
    gone.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let gone: Vec<&str> = gone.into_iter().map(|(p, _)| p).collect();
    let renamed = |this: &str, gone: &[&str]| match gone {
        [] => String::new(),
        [one] => format!("this commit also takes {0} out of git: if {this} is that file under a new name, first run `{2} restore --staged -- {0}`{1}; then ", crate::capture::shell_quote(one), missing(gone), git_for([*one])),
        _ => {
            let more = if gone.len() > 3 { format!(" and {} more", gone.len() - 3) } else { String::new() };
            let names = gone.iter().take(3).map(|p| crate::capture::shell_quote(p)).collect::<Vec<_>>().join(", ");
            format!("this commit also takes {names}{more} out of git: if {this} is one of those under a new name, first run `{} restore --staged -- <old name>`{}; then ", git_for(gone.iter().copied()), missing(gone))
        }
    };
    let mut found = Vec::new();
    for c in changes {
        if let Some(path) = c.new.as_deref().filter(|_| size(&c.new_id) > LARGE && size(&c.old_id) <= LARGE) {
            // `git rm --cached` would take a file that git already holds away from everybody.
            let next = match c.old.as_deref() {
                None => format!("{}take it out of the commit with `{} rm --cached -- {}` and keep it outside git", renamed("this", &gone), git_for([path]), crate::capture::shell_quote(path)),
                Some(old) => format!("leave what git holds as it was with `{} restore --staged -- {}` and keep the large version outside git{}", git_for([old, path]), quoted([old, path].into()), if old == path { "" } else { missing(&[old]) }),
            };
            found.push(stop(path, 1, "stray", format!("the file is {} MB, and git keeps every version of it for good", size(&c.new_id) / 1_000_000), &next, BUILDER));
        }
    }
    let had: BTreeSet<&str> = before.files.keys().filter_map(|p| filled(p, before)).collect();
    // Each folder with how many files come into it, what of it to take out, and where git held those that were moved in.
    let mut folders: BTreeMap<&str, (usize, BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    for (c, path) in changes.iter().filter(|c| c.old != c.new).filter_map(|c| Some((c, c.new.as_deref()?))) {
        if let Some(folder) = filled(path, after).filter(|f| !had.contains(f)) {
            let (n, what, from) = folders.entry(folder).or_default();
            *n += 1;
            // Beside what a tool puts there, `.cargo` holds the project's own config.
            let within = path[folder.len() + 1..].find('/').map_or(path, |i| &path[..folder.len() + 1 + i]);
            what.insert(if folder.rsplit('/').next() == Some(".cargo") { within } else { folder });
            from.extend(c.old.as_deref());
        }
    }
    found.extend(folders.into_iter().map(|(folder, (n, what, from))| {
        let out = quoted(what.clone());
        let ignore = what.iter().map(|p| format!("`{}`", ignore_line(p))).collect::<Vec<_>>().join(", ");
        // Where git holds files already, `git rm --cached` could take some of them away from everybody.
        let next = if before.files.is_empty() {
            format!("take it out of the commit with `{} rm -r --cached -- {out}` and name {ignore} in .gitignore", git_for(what.iter().copied()))
        } else {
            let old: Vec<&str> = from.iter().copied().collect();
            // What this commit deletes in the folder itself, or under its name, comes back into git with the folder.
            let (back, gone): (Vec<&str>, Vec<&str>) = gone.iter().copied().partition(|p| what.iter().any(|w| p.strip_prefix(w).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))));
            let warned = match missing(&old) {
                "" if lost(&back) => "; what git holds there is then missing from the folder, so `git commit -a` would take it out of git",
                words => words,
            };
            format!("{}take out what is new and keep what git holds with `{} restore --staged -- {}`, and name {ignore} in .gitignore{warned}", renamed(if n == 1 { "this" } else { "one of these files" }, &gone), git_for(what.union(&from).copied()), quoted(&what | &from))
        };
        let files = if n == 1 { "1 file".to_string() } else { format!("{n} files") };
        stop(folder, 1, "stray", format!("the commit adds {files} in a folder that a tool fills by itself"), &next, BUILDER)
    }));
    Ok(found)
}

/// The first parent part of `path` that is a symbolic link, if any.
fn link_in<'a>(git: &Git, path: &'a str) -> Option<&'a str> {
    path.match_indices('/').map(|(i, _)| &path[..i]).find(|p| git.root.join(p).symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()))
}

/// Whether git ignores `path`, including when it runs through a symbolic link (which makes `git check-ignore` exit 128).
fn is_ignored(git: &Git, path: &str) -> Result<bool, String> {
    let here = link_in(git, path).unwrap_or(path);
    if git.run(&["check-ignore", "-q", "--", here])?.ok {
        return Ok(true);
    }
    if here == path {
        return Ok(false);
    }
    let resolved = git.root.canonicalize().ok().and_then(|root| {
        let real = git.root.join(path).canonicalize().ok()?;
        Some(real.strip_prefix(root).ok()?.to_str()?.to_string())
    });
    match resolved {
        Some(real) if !real.is_empty() => Ok(git.run(&["check-ignore", "-q", "--", &real])?.ok),
        _ => Ok(false),
    }
}

/// `link`: a relative link in a Markdown file that leads nowhere in the project, where this commit is the cause.
fn broken_links(git: &Git, before: &Tree, after: &Tree, changes: &[Change]) -> Result<Vec<Finding>, String> {
    let page = |tree: &Tree, path: &str| tree.files.get(path).filter(|(mode, _)| change::is_markdown(path) && mode.starts_with("100")).map(|(_, id)| id.clone());
    let origin: HashMap<&str, Option<&str>> = changes.iter().filter_map(|c| Some((c.new.as_deref()?, c.old.as_deref()))).collect();
    let taken = changes.iter().any(|c| c.old.is_some() && c.old != c.new);
    // The pages after the commit, each with the page it was before. One that the commit left alone counts only when something went away.
    let pages: Vec<_> = after
        .files
        .keys()
        .filter(|p| taken || origin.contains_key(p.as_str()))
        .filter_map(|p| {
            let was = origin.get(p.as_str()).copied().unwrap_or(Some(p));
            Some((p.as_str(), page(after, p)?, was.and_then(|w| Some((w, page(before, w)?)))))
        })
        .collect();
    let ids: BTreeSet<&str> = pages.iter().flat_map(|(_, id, was)| [Some(id.as_str()), was.as_ref().map(|w| w.1.as_str())]).flatten().collect();
    let texts = texts(git, &ids)?;
    let links = |id: &str| texts.get(id).map(|t| md_links::relative(t)).unwrap_or_default();
    let mut found = Vec::new();
    for (path, id, was) in &pages {
        let bad: Vec<(usize, String)> = links(id).into_iter().filter(|(_, to)| !after.leads(path, to)).collect();
        if bad.is_empty() {
            continue;
        }
        let old = was.as_ref().map(|(p, id)| (p, links(id))).into_iter().flat_map(|(p, l)| l.into_iter().map(move |(_, to)| (*p, to))).collect::<Vec<_>>();
        let targets: BTreeSet<&String> = bad.iter().map(|(_, to)| to).collect();
        for to in targets {
            let now: Vec<usize> = bad.iter().filter(|(_, t)| t == to).map(|(line, _)| *line).collect();
            let same: Vec<&str> = old.iter().filter(|(_, t)| t == to).map(|(p, _)| *p).collect();
            // As many as were broken before are an old fault.
            let led = same.iter().any(|p| before.leads(p, to));
            if !led && now.len() <= same.len() {
                continue;
            }
            let target = joined(path, &decoded(to).unwrap_or(to.clone()));
            let (why, next) = match target.as_deref() {
                // Not `git add`: it was taken out of git, perhaps on purpose.
                Some(t) if before.holds(t) => ("; this commit takes it away".to_string(), "change the link, or take it out"),
                Some(t) => match after.in_other_capitals(t) {
                    Some(held) => (format!("; git holds it as `{}`", clean(held)), "write the link with the same capitals"),
                    None => match before.in_other_capitals(t) {
                        Some(held) => (format!("; this commit takes `{}` away", clean(held)), "change the link, or take it out"),
                        None if !git.root.join(t).exists() => (String::new(), "mend the link, or take it out"),
                        None if is_ignored(git, t)? => ("; it stands in the folder, and git is told to ignore it".into(), "change the link, or take it out"),
                        None if link_in(git, t).is_some() => ("; it lies behind a symbolic link that git does not know".into(), "change the link, or take it out"),
                        None if git.root.join(t).is_dir() => ("; it stands in the folder and is not in this commit".into(), "change the link, or, if everyone should have what lies in that folder, add it with `git add`"),
                        None => ("; it stands in the folder and is not in this commit".into(), "change the link, or, if everyone should have that file, add it with `git add`"),
                    },
                },
                None => (String::new(), "mend the link, or take it out"),
            };
            let line = if led { now[0] } else { now[now.len() - 1] };
            found.push(stop(path, line, "link", format!("`{}` leads to no file or folder of the project{why}", clean(to)), next, BUILDER));
        }
    }
    found.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    Ok(found)
}

/// The message as git will keep it. Comment lines are left in: none of them can be a line that is looked for.
fn kept(message: &str) -> String {
    let cut = |l: &&str| l.strip_suffix(SCISSORS).is_some_and(|c| !c.is_empty() && !c.contains(|c: char| c.is_alphanumeric() || c.is_whitespace()));
    message.lines().take_while(|l| !cut(l)).map(|l| format!("{l}\n")).collect()
}

struct Looked {
    findings: Vec<Finding>,
    not: Vec<&'static str>,
}

fn look(ctx: &Ctx, git: &Git) -> Result<Looked, Broken> {
    if git.names("MERGE_HEAD") {
        return Ok(Looked { findings: Vec::new(), not: vec!["not looked at: this commit is a merge"] });
    }
    let r = git.run(&["rev-parse", "--git-path", "rebase-merge", "--git-path", "rebase-apply"])?;
    if r.out.lines().any(|p| git.root.join(p).is_dir()) {
        return Ok(Looked { findings: Vec::new(), not: vec!["not looked at: git is in the middle of a rebase"] });
    }
    let message = match &ctx.message {
        None => None,
        Some(p) => {
            let text = std::fs::read(p).map_err(|e| Broken("the message could not be read", format!("cannot read the message, {}: {e}", clean(p))))?;
            Some(kept(&String::from_utf8_lossy(&text)))
        }
    };
    let (before, after, changes) = trees(git)?;
    let mut findings = strays(git, &before, &after, &changes)?;
    findings.extend(broken_links(git, &before, &after, &changes)?);
    let spec = |tree: &Tree| tree.files.get(spec::SOURCE).map(|(_, id)| id.clone());
    let (was, now) = (spec(&before), spec(&after));
    if was.is_none() && now.is_none() {
        return Ok(Looked { findings, not: vec![] });
    }
    let Some(body) = message else {
        return Ok(Looked { findings, not: vec!["not looked at: no-rule and no-kind, since no message was given (`--message <file>`)"] });
    };
    let listed = before.files.get(FILE).map(|(_, id)| id.clone());
    // `git commit --fixup` and `--squash`: the commit goes into another one, whose message counts.
    if ["fixup! ", "squash! ", "amend! "].iter().any(|w| body.trim_start().starts_with(w)) {
        return Ok(Looked { findings, not: vec!["not looked at: no-rule and no-kind, since this commit is to go into an earlier one"] });
    }
    let texts = texts(git, &[&was, &now, &listed].into_iter().flatten().map(String::as_str).collect())?;
    let text = |id: &Option<String>| id.as_ref().and_then(|id| texts.get(id)).cloned().unwrap_or_default();
    let listed = match &listed {
        Some(_) => change_file::parse(&text(&listed)).map_err(|e| Broken("the project's list of documents could not be read", format!("{FILE} in the last commit cannot be read: {e}")))?,
        None => ChangeFile::default(),
    };
    let files: BTreeSet<&String> = changes.iter().flat_map(|c| [&c.old, &c.new]).flatten().collect();
    let commit = Commit::staged(body, files.into_iter().cloned().collect());
    if let Some((path, what)) = commit.no_rule(&listed) {
        findings.push(stop(path, 1, "no-rule", format!("the commit changes software and has {what}"), &change::name_the_rule(), BUILDER));
    }
    if was != now && commit.kind().is_none() && change::differing(&text(&was), &text(&now)).any() {
        findings.push(stop(spec::SOURCE, 1, "no-kind", format!("the commit {}", change::NO_KIND), change::NAME_THE_KIND, "when it is not plain which, ask the architect"));
    }
    Ok(Looked { findings, not: vec![] })
}

/// One line for a stop or an error: the day, the project, and the code or the reason. No file name and no text goes in.
fn log(ctx: &Ctx, folder: &Path, git: Option<&Git>, what: &str) -> Result<(), String> {
    let (lib, place) = library_and_place(ctx, folder)?;
    if !lib.root.is_dir() {
        return Err("there is no library".into());
    }
    let project = match &place {
        Place::Known { id, name, .. } | Place::Copy { id, name, .. } | Place::Unknown { id, name, .. } => format!("{name} ({id})"),
        // The folder that holds the repository itself, and not that of a worktree.
        _ => git
            .and_then(|g| g.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok())
            .and_then(|r| Path::new(r.out.trim_end()).ancestors().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).find(|n| n != ".git"))
            .unwrap_or("no project".into()),
    };
    let line = format!("{} | {} | {what}\n", crate::decisions::today(), clean(&project).replace('|', " "));
    let path = lib.root.join(LOG);
    crate::library_ignore::ensure(&lib.root)
        .and_then(|_| std::fs::create_dir_all(path.parent().unwrap_or(&lib.root)))
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(&path))
        .and_then(|mut f| f.write_all(line.as_bytes()))
        .map_err(|e| e.to_string())
}

/// `check change --hook`: the hook on stdout, byte for byte; where it goes and how to take it out beside it.
fn print_hook(git: &Git) -> Outcome {
    let line = |args: &[&str]| git.run(args).ok().filter(|r| r.ok).map(|r| r.out);
    // Our own calls turn hooks off by a setting of the scope `command`; what the user set is wanted here.
    let set = line(&["config", "--show-scope", "--type=path", "--get-all", "core.hooksPath"]).unwrap_or_default();
    let set = set.lines().filter_map(|l| l.split_once('\t')).rfind(|(scope, _)| *scope != "command");
    let every = set.is_some_and(|(scope, _)| matches!(scope, "global" | "system"));
    let set = set.map(|(_, p)| git.root.join(p));
    let common = || line(&["rev-parse", "--path-format=absolute", "--git-common-dir"]).map(|p| PathBuf::from(p.trim_end()).join("hooks"));
    let Some(folder) = set.or_else(common) else {
        return fail(2, "git does not say where its hooks are", "make git work in this folder, then run it again");
    };
    let to = folder.join("commit-msg");
    let path = crate::capture::shell_quote(&to.to_string_lossy());
    let next = match std::fs::read_to_string(&to) {
        Ok(t) if t == SCRIPT => format!("nothing: it is there already; to take it out, `rm {path}`"),
        _ if to.exists() => format!("another commit-msg hook stands at {path}: put a call to this one into it, or leave it; nothing was written"),
        _ => format!("to put it there, `delphi check change --hook > {path} && chmod +x {path}`; to take it out again, `rm {path}`"),
    };
    let next = if every { format!("{next}. Your own git settings name that folder (core.hooksPath), so a hook there runs in every repository, and only Delphi's own is meant to have this one for now") } else { next };
    Outcome { code: 0, text: SCRIPT.into(), verdict: format!("the git hook, which goes to {}; nothing was written", clean(&to.to_string_lossy())), next: clean(&next), data: json!({"hook": SCRIPT, "path": to}), word: None, exact: true }
}

pub(crate) fn run(ctx: &Ctx) -> Outcome {
    let hook = ctx.args.get(1).is_some_and(|a| a == HOOK);
    let extra = ctx.args.get(if hook { 2 } else { 1 }).cloned().or(ctx.base.as_ref().map(|_| "--base".into())).or((hook && ctx.staged).then(|| "--staged".into()));
    if let Some(extra) = extra {
        let form = if hook { "--hook" } else { "--staged" };
        return fail(2, format!("`check change {form}` takes no `{}`", clean(&extra)), "run `delphi check change --staged [--message <file>]`");
    }
    let folder = ctx.repo.clone().unwrap_or_else(|| PathBuf::from("."));
    // In its own hook git names the repository and the index of this very commit, which `git commit <file>` makes for the purpose.
    let opened = match Git::open_in(&folder, ctx.repo.is_none()) {
        Opened::Repo(g) => Ok(g),
        Opened::None => Err(Broken("no git repository", "this folder is in no git repository".into())),
        Opened::Unknown(e) => Err(Broken::from(e)),
    };
    if hook {
        return match &opened {
            Ok(git) => print_hook(git),
            Err(Broken(_, e)) => fail(2, e.clone(), "run it in the project's folder, or pass --repo <dir>"),
        };
    }
    let looked = opened.as_ref().map_err(|Broken(w, e)| Broken(w, e.clone())).and_then(|git| look(ctx, git));
    let write = |what: &str| log(ctx, &folder, opened.as_ref().ok(), what).err().map_or(String::new(), |e| format!("no line was added to the log: {}\n", clean(&e)));
    let Looked { findings, not } = match looked {
        Ok(l) => l,
        Err(Broken(reason, e)) => return Outcome { text: write(reason), ..fail(2, format!("this commit was not looked at: {e}"), "mend that, then run it again; the commit itself can go on") },
    };
    let mut text: String = findings.iter().map(|f| f.line_text() + "\n").chain(not.iter().map(|n| format!("{n}\n"))).collect();
    let codes: Vec<&str> = ["stray", "link", "no-rule", "no-kind"].into_iter().filter(|c| findings.iter().any(|f| f.reason.starts_with(&format!("{c}: ")))).collect();
    if !codes.is_empty() {
        text.push_str(&write(&codes.join(", ")));
    }
    Outcome {
        code: i32::from(!codes.is_empty()),
        text,
        verdict: if codes.is_empty() { "nothing to mend in what git is about to commit".into() } else { format!("{} to mend before this commit: {}", findings.len(), codes.join(", ")) },
        next: if codes.is_empty() { "go on with the commit".into() } else { format!("do the next step on each failed line, then commit again; {SKIP}") },
        data: json!({"findings": findings.iter().map(Finding::to_json).collect::<Vec<_>>(), "not_looked_at": not}),
        word: None,
        exact: false,
    }
}
