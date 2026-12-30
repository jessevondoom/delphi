//! SHARE-7. Review the final file set, not a source directory or a caller's description of it.

pub use crate::xenia_action::escape;
use crate::{
    redact::Redactor,
    secret::{credential_query_key, secret_listed},
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

pub type Files = BTreeMap<String, Vec<u8>>;

pub fn read_tree(root: &Path) -> Result<Files, String> {
    fn visit(root: &Path, dir: &Path, files: &mut Files) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                visit(root, &path, files)?;
            } else if kind.is_file() {
                let rel = path.strip_prefix(root).unwrap().to_str().ok_or_else(|| std::io::Error::other("non-UTF-8 path"))?;
                files.insert(rel.into(), std::fs::read(&path)?);
            } else {
                return Err(std::io::Error::other(format!("not a regular file or directory: {path:?}")));
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    visit(root, root, &mut files).map_err(|e| format!("{root:?}: {e}"))?;
    Ok(files)
}

pub trait Approval {
    fn approve(&mut self, preview: &str) -> Result<(), String>;

    /// The same question where the answer is `words` and a code that also covers `binds`: bytes the preview stands for but does not
    /// print, such as a content hash that says nothing to its reader.
    fn approve_as(&mut self, preview: &str, words: &str, binds: &str) -> Result<(), String> {
        let _ = (words, binds);
        self.approve(preview)
    }

    /// The question where going on is an override (CHK-23): the reason as typed, empty when none was given. A yes is never one, so
    /// whatever asks a person has to say how it reads the word.
    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        let _ = preview;
        Err("an override cannot be asked for here".into())
    }
}

/// A closure stands for a person who agrees to what was asked, or does not.
impl<F: FnMut(&str) -> Result<(), String>> Approval for F {
    fn approve(&mut self, preview: &str) -> Result<(), String> {
        self(preview)
    }

    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        self(preview).map(|_| String::new())
    }
}

/// The reason in `override: <reason>`, empty for `override` alone. `None` for anything else, a yes included.
pub fn overriding(answer: &str) -> Option<String> {
    let (word, reason) = answer.split_once(':').unwrap_or((answer, ""));
    word.trim().eq_ignore_ascii_case("override").then(|| reason.trim().to_string())
}

/// Why `TerminalApproval` refuses with no terminal: nobody was asked, so it is not a "no".
pub const NO_TERMINAL: &str = "confirmation requires stdin and stderr attached to a terminal";

/// A healthy check that someone reads the preview before it goes out. Not proof of who answered: a program can hold a terminal too.
pub struct TerminalApproval;

impl Approval for TerminalApproval {
    fn approve(&mut self, preview: &str) -> Result<(), String> {
        self.approve_as(preview, "yes", "")
    }

    fn approve_as(&mut self, preview: &str, words: &str, binds: &str) -> Result<(), String> {
        let code = &blake3::hash(format!("{preview}{binds}").as_bytes()).to_hex()[..8];
        let answer = typed(&format!("{preview}\nType {words} {code} to continue: "))?;
        if answer.trim() != format!("{words} {code}") {
            return Err("not confirmed".into());
        }
        Ok(())
    }

    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        overriding(&typed(&format!("{preview}\nWhy send all of it the same? Type override: <why>, on one line, or override alone.\nAnything else, a plain yes too, sends nothing: "))?).ok_or_else(|| "not confirmed".into())
    }
}

/// One line typed at the terminal, after `question`.
fn typed(question: &str) -> Result<String, String> {
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(NO_TERMINAL.into());
    }
    eprint!("{question}");
    std::io::stderr().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(answer)
}

/// The one settings file (ARCH-8): `<home>/config.toml` under an override, else the user's configuration directory.
pub fn config_path(home: Option<&Path>) -> Option<PathBuf> {
    if let Some(h) = home {
        return Some(h.join("config.toml"));
    }
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(x).join("delphi/config.toml"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/delphi/config.toml"))
}

/// What closes a question, below everything else in it, and whether going on is an override and not a yes (CHK-23).
#[derive(Default)]
pub struct Closing<'a> {
    pub text: &'a str,
    pub overrides: bool,
}

/// How a refusal begins when somebody was asked, or nobody was there to ask.
pub const UNCONFIRMED: &str = "confirmation refused:";
pub const SETTINGS_CHANGED: &str = "project sharing settings changed after the preview";

pub struct Review<'a> {
    pub config: &'a Path,
    pub projects: &'a [&'a str],
    pub approval: &'a mut dyn Approval,
}

/// The projects the settings keep from being shared.
pub fn restricted(config: &Path) -> Result<BTreeSet<String>, String> {
    let text = match std::fs::read_to_string(config) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", config.display())),
    };
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{}: {}", config.display(), e.message()))?;
    let mut denied = BTreeSet::new();
    if let Some(projects) = table.get("projects") {
        for (name, row) in projects.as_table().ok_or("projects must be a table")? {
            let row = row.as_table().ok_or("project settings must be a table")?;
            if row.get("share").is_some_and(|v| v.as_bool() != Some(true)) || row.get("privacy").is_some_and(|v| v.as_str() != Some("public")) {
                denied.insert(name.clone());
            }
        }
    }
    Ok(denied)
}

/// One project name as YAML writes it, or `None` when this check cannot be sure what it names.
fn project_name(s: &str) -> Option<String> {
    let s = s.trim();
    let (name, rest) = if s.starts_with('"') {
        let mut values = serde_json::Deserializer::from_str(s).into_iter::<String>();
        let name = values.next()?.ok()?;
        (name, &s[values.byte_offset()..])
    } else if let Some(quoted) = s.strip_prefix('\'') {
        let mut end = 0;
        loop {
            end += quoted[end..].find('\'')?;
            if !quoted[end + 1..].starts_with('\'') {
                break;
            }
            end += 2;
        }
        (quoted[..end].replace("''", "'"), &quoted[end + 1..])
    } else {
        let words: Vec<&str> = s.split([' ', '\t']).take_while(|w| !w.starts_with('#')).collect();
        let name = words.join(" ").trim().to_string();
        if name.starts_with(['|', '>', '&', '*', '!', '{', '[', ']', '}', '%', '@', '`', '?', ',']) || name.contains(": ") || name.ends_with(':') || name == "-" || name.starts_with("- ") || matches!(name.as_str(), "~" | "null") {
            return None;
        }
        (name, "")
    };
    let rest = rest.trim_start();
    (!name.trim().is_empty() && (rest.is_empty() || rest.starts_with('#'))).then_some(name)
}

/// The projects a record's frontmatter names: one value, an inline list or a block list, quoted or not, with or without a comment.
/// `None` when a `project` field is there and names nothing this check can read: the share stops, because the name could be a restricted one.
pub fn named_projects(text: &str) -> Option<Vec<String>> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().map(str::trim_end);
    if lines.next() != Some("---") {
        return Some(Vec::new());
    }
    let head: Vec<&str> = lines.take_while(|line| *line != "---").collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let blank = |line: &str| line.trim().is_empty() || line.trim_start().starts_with('#');
    let mut out = Vec::new();
    for (i, line) in head.iter().enumerate() {
        let Some((key, value)) = line.split_once(':').filter(|(key, _)| key.trim().trim_matches(['"', '\'']) == "project") else {
            continue;
        };
        let value = value.trim();
        let mut below = head[i + 1..].iter().filter(|l| !blank(l));
        if value.is_empty() || value.starts_with('#') {
            let items: Vec<&str> = below.take_while(|l| indent(l) > indent(key) || (indent(l) == indent(key) && (l.trim() == "-" || l.trim_start().starts_with("- ")))).copied().collect();
            if items.is_empty() {
                return None;
            }
            for item in items {
                out.push(project_name(item.trim_start().strip_prefix('-').filter(|rest| rest.starts_with([' ', '\t']))?)?);
            }
            continue;
        }
        // A value that goes on below its line is not read.
        if below.next().is_some_and(|l| indent(l) > indent(key)) {
            return None;
        }
        match value.strip_prefix('[') {
            Some(list) => {
                let (list, _) = list.split_once(']').filter(|(_, rest)| rest.trim().is_empty() || rest.trim_start().starts_with('#'))?;
                for name in list.split(',') {
                    out.push(project_name(name)?);
                }
            }
            None => out.push(project_name(value)?),
        }
    }
    Some(out)
}

/// Whether an address carries a credential: user information in a URL, or a query key that names one. A bare SSH login name
/// (`ssh://git@host/path`) is an address, not a secret; with a password it is refused.
pub fn credentialed_url(destination: &str) -> bool {
    let mut ssh = false;
    let mut userinfo = false;
    for (i, part) in destination.split("://").enumerate() {
        if i > 0 {
            let authority = part.split(|c: char| "/\\?#".contains(c) || c.is_whitespace()).next().unwrap_or("");
            userinfo |= authority.rsplit_once('@').is_some_and(|(user, _)| !ssh || user.contains(':') || user.contains('%'));
        }
        ssh = part.rsplit(|c: char| !c.is_ascii_alphanumeric() && !"+-.".contains(c)).next().is_some_and(|scheme| scheme.eq_ignore_ascii_case("ssh"));
    }
    userinfo || destination.split(['?', '&', '#', ';']).skip(1).any(|part| part.split_once('=').is_some_and(|(key, _)| credential_query_key(key)))
}

impl Review<'_> {
    pub fn check(&mut self, action: &str, destination: &str, files: &Files) -> Result<(), String> {
        self.check_as(action, destination, files, None)
    }

    /// `plain` is for a reader who is not a coder: the files by path only, with the hash of their contents in the code to type.
    pub fn check_as(&mut self, action: &str, destination: &str, files: &Files, plain: Option<&str>) -> Result<(), String> {
        self.check_closing(action, destination, files, plain, &Closing::default()).map(|_| ())
    }

    /// The same, with `closing` as the last words of the one question. Gives the reason of an override, as typed.
    pub fn check_closing(&mut self, action: &str, destination: &str, files: &Files, plain: Option<&str>, closing: &Closing) -> Result<Option<String>, String> {
        let denied = restricted(self.config)?;
        let check_project = |name: &str| {
            if denied.contains(name) { Err(format!("project {name:?} does not allow sharing")) } else { Ok(()) }
        };
        if destination.trim().is_empty() || self.projects.is_empty() || self.projects.iter().any(|p| p.trim().is_empty()) {
            return Err("sharing requires a project and destination".into());
        }
        for project in self.projects {
            check_project(project)?;
        }
        let redactor = Redactor::new();
        let credential = regex::Regex::new(r#"(?i)\b(?:[\w-]*[_-])?(?:api[_-]?key|secret(?:[_-]?key)?|token|password|passwd|passphrase|pwd|credentials?|authorization|(?:access|private|signing|encryption)[_-]?key)["']?\s*[:=]\s*["']?[^\s"']+|bearer\s+[\w.-]+|-----BEGIN [A-Z ]*PRIVATE KEY-----"#).unwrap();
        if redactor.redact_str(destination).1 || credential.is_match(destination) || credentialed_url(destination) {
            return Err("likely credentials in destination: remove user information and keys from the URL (an SSH login name alone is fine)".into());
        }
        let action = escape(action.as_bytes());
        let mut preview = match plain {
            Some(_) => format!("{action}\nTo be written: {}\nFiles:\n", escape(destination.as_bytes())),
            None => format!("{action}\nProjects: {:?}\nDestination: {destination:?}\nFiles (BLAKE3, bytes, path):\n", self.projects),
        };
        for (path, bytes) in files {
            if path.split(['/', '\\']).any(|p| ["lessons", ".local", ".cache", ".captures", "decisions.md", "made.md"].iter().any(|d| p.eq_ignore_ascii_case(d))) {
                return Err(format!("local-only content cannot be shared: {path:?}"));
            }
            if redactor.redact_str(path).1 || credential.is_match(path) {
                return Err("likely credentials in filename".into());
            }
            if secret_listed(path) {
                return Err(format!("likely credentials: file on the secret list: {path:?}"));
            }
            let text = String::from_utf8_lossy(bytes);
            let named = named_projects(&text).ok_or_else(|| format!("the `project` field of {path:?} is empty or cannot be read: write one name or a list of names"))?;
            for project in named {
                check_project(&project)?;
            }
            let warning = if redactor.redact_str(&text).1 || credential.is_match(&text) { " WARNING: likely credentials" } else { "" };
            preview.push_str(&match plain {
                Some(_) => format!("  - {}{warning}\n", escape(path.as_bytes())),
                None => format!("{} {} {path:?}{warning}\n", blake3::hash(bytes), bytes.len()),
            });
        }
        preview.push_str(&escape(closing.text.as_bytes()));
        let reason = match plain {
            _ if closing.overrides => self.approval.override_as(&preview).map(Some),
            Some(hash) => self.approval.approve_as(&preview, "yes", hash).map(|_| None),
            None => self.approval.approve(&preview).map(|_| None),
        }
        .map_err(|e| format!("{UNCONFIRMED} {e}"))?;
        if restricted(self.config)? != denied {
            return Err(SETTINGS_CHANGED.into());
        }
        Ok(reason)
    }
}
