//! What a bundle made or added by `delphi bundle` may carry (LAYER-5, LAYER-7): a short list of allowed files and fields, not a list
//! of bad ones. Every problem is a sentence for a person who has never seen the format: what is wrong, then what to do.
//!
//! These checks look at the bytes in hand, before anything is written. [`crate::validate`] then runs in full on a copy of the same bytes.

use crate::ids::{body_of, frontmatter_of, get_str};
use crate::ROLES;
use delphi_core::share_check::{credentialed_url, Files};
use regex::Regex;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub const MANIFEST: &str = "bundle.toml";
pub const FILES_JSON: &str = ".delphi-bundle/files.json";
pub const SIG_JSON: &str = ".delphi-bundle/sig.json";
pub const INDEX: &str = "knowledge/index.md";
pub const AGREED: &str = "knowledge/agreed.md";
/// The parts of a bundle, in the order a preview shows them.
pub const PARTS: [&str; 4] = ["knowledge", "skills", "agents", "behavior"];

/// Where hosts keep what they run, and what runs by its name.
const RUNS_DIRS: [&str; 4] = ["hooks", "commands", "scripts", "bin"];
const RUNS_FILES: [&str; 5] = [".mcp.json", "mcp.json", "hooks.json", "settings.json", "plugin.json"];
const RUNS_EXT: [&str; 14] = ["sh", "bash", "zsh", "py", "js", "mjs", "ts", "rb", "pl", "exe", "bat", "ps1", "command", "app"];
const PAGE_KEYS: [&str; 19] = [
    "title", "summary", "tags", "also_called", "id", "author", "timestamp", "date", "source_type", "confidence", "status", "source_mission", "review_by", "question", "conclusion", "evidence", "pointers", "sources", "licence",
];
const SKILL_KEYS: [&str; 8] = ["name", "description", "license", "metadata", "authorized_agents", "required_permissions", "input_schema", "output_schema"];
const AGENT_KEYS: [&str; 5] = ["name", "description", "tools", "model", "delphi-role"];
/// Role guidance is a page that also names its role.
const GUIDANCE_KEYS: [&str; 2] = ["role", "effect"];

static PLAIN_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-][A-Za-z0-9._-]{0,63}$").unwrap());
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s<>"'`|\\^{}]+|\bwww\.[^\s<>"'`|\\^{}]+|\]\((//[^\s<>"'`|\\^{}]+)"#).unwrap());
static FILE_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bfile:[/\\]").unwrap());
static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+").unwrap());

/// Text as a bundle holds it: LF line endings, composed letters, no byte-order mark. What an editor on another system adds is no fault
/// of the author's.
pub fn normal(text: &str) -> String {
    text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n").nfc().collect()
}

/// A page's title: its `title` field, or its first `# ` line.
pub fn title(text: &str) -> Option<String> {
    let named = frontmatter_of(text).and_then(|fm| get_str(&fm, "title").map(String::from));
    named.or_else(|| body_of(text).lines().find_map(|l| l.trim_start().strip_prefix("# ").map(String::from))).map(|t| one_line(&t)).filter(|t| !t.is_empty())
}

/// A field of a page's frontmatter, on one line.
pub fn field(text: &str, key: &str) -> Option<String> {
    frontmatter_of(text).and_then(|fm| get_str(&fm, key).map(one_line)).filter(|t| !t.is_empty())
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The decisions in `knowledge/agreed.md`: a title, then one line each. Parsed, never pasted: anything that could pass for a heading or
/// a second block when a session shows them is refused.
pub fn agreed(text: &str) -> Result<Vec<String>, String> {
    let body = body_of(text);
    let above = text.lines().count() - body.lines().count();
    let mut titled = frontmatter_of(text).is_some_and(|fm| get_str(&fm, "title").is_some());
    let mut out = Vec::new();
    for (i, line) in body.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        if !titled && out.is_empty() && line.starts_with("# ") {
            titled = true;
            continue;
        }
        let entry = line.strip_prefix("- ").map(str::trim).filter(|e| !e.is_empty() && !e.starts_with(['#', '-', '>']) && !e.contains("```") && !e.contains("~~~") && e.chars().all(|c| crate::tree::bad_char(c).is_none() && !matches!(c, '\u{2028}' | '\u{2029}')));
        match entry {
            Some(e) => out.push(e.to_string()),
            None => return Err(format!("line {} is not one decision. After the title, write each decision on a single line that starts with `- ` and then plain words", above + i + 1)),
        }
    }
    if out.is_empty() {
        return Err("it holds no decision. Write each one on its own line, starting with `- `, or delete the file".into());
    }
    Ok(out)
}

/// A file name this format can hold, close to the one given.
pub fn plain_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)) {
        match c {
            c if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') => out.push(c),
            _ if !out.ends_with('-') => out.push('-'),
            _ => {}
        }
    }
    let (stem, ext) = out.rsplit_once('.').unwrap_or((&out, ""));
    let stem: String = stem.trim_matches(['-', '.']).chars().take(50).collect();
    let stem = if stem.is_empty() { "page".into() } else { stem };
    if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
}

fn path_problem(path: &str, files: &Files, is_pkg: bool, declared_tools: &BTreeSet<String>) -> Option<String> {
    if [MANIFEST, FILES_JSON, SIG_JSON].contains(&path) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let last = parts[parts.len() - 1];
    let ext = last.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if parts[..parts.len() - 1].iter().any(|p| RUNS_DIRS.iter().any(|d| p.eq_ignore_ascii_case(d)))
        || (parts[0] != "tools" && (RUNS_FILES.iter().any(|f| last.eq_ignore_ascii_case(f)) || RUNS_EXT.contains(&ext.as_str())))
    {
        return Some("this could run on somebody's computer (a hook, a command, a script, a tool server or a program), and a bundle carries only text to read. Take it out; if people need it, say in a page what it does".into());
    }
    if let Some(p) = parts.iter().find(|p| p.starts_with('.')) {
        return Some(format!("`{p}` is a hidden file or folder, and a bundle carries none. Delete it or move it out"));
    }
    if parts[0] == "tools" {
        if is_pkg {
            return Some("a research package may not carry tools (SHARE-13)".into());
        }
        if declared_tools.contains(path) {
            return None;
        }
        return Some("an undeclared file under tools/ is refused (LAYER-5): every file under tools/ must be a regular non-executable file named by exactly one [[tools]] entry with a matching sha256".into());
    }
    if parts.iter().any(|p| p.eq_ignore_ascii_case("decisions.md")) {
        return Some(format!("your own list of decisions stays with you. Write the ones the organisation shares in {AGREED}, and move this file out"));
    }
    if parts.iter().any(|p| p.eq_ignore_ascii_case("made.md")) {
        return Some("the list of files made with Delphi stays on your own computer. Move this file out".into());
    }
    if parts.iter().any(|p| p.eq_ignore_ascii_case("lessons")) {
        return Some("lessons stay on your own computer. Move this folder out".into());
    }
    if let Some(p) = parts.iter().find(|p| !PLAIN_NAME.is_match(p)) {
        return Some(format!("a name here can hold only letters without accents, numbers, dots, hyphens and underscores. Rename `{p}` to `{}`", plain_name(p)));
    }
    if !PARTS.contains(&parts[0]) || parts.len() < 2 {
        return Some("it is not in one of the folders a bundle carries. Move it into knowledge/, skills/, agents/ or behavior/, or out of the bundle's folder".into());
    }
    let Some(stem) = last.strip_suffix(".md") else {
        return Some("a bundle carries only Markdown pages, whose names end in `.md`. Put the text into such a page (your agent can do that), then move this file out".into());
    };
    if path != AGREED && path.eq_ignore_ascii_case(AGREED) {
        return Some(format!("name it {AGREED}, in small letters"));
    }
    match parts[0] {
        "skills" if parts.len() < 3 || !files.contains_key(&format!("skills/{}/SKILL.md", parts[1])) => {
            let name = if parts.len() < 3 { stem } else { parts[1] };
            Some(format!("each skill has a folder of its own with a page called SKILL.md. Put the instructions in skills/{name}/SKILL.md"))
        }
        "agents" if parts.len() != 2 => Some(format!("each specialist is one page directly in agents/. Move it to agents/{last}")),
        "behavior" if parts.len() != 3 || parts[1] != "roles" || !ROLES.contains(&stem) => {
            Some(format!("advice for a role goes in behavior/roles/<role>.md, where <role> is one of: {}", ROLES.join(", ")))
        }
        _ => None,
    }
}

fn text_problem(path: &str, text: &str) -> Option<String> {
    let part = path.split('/').next().unwrap_or("");
    let skill = path.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md"));
    let front = frontmatter_of(text);
    if front.is_none() && text.starts_with("---\n") {
        return Some("it starts with a `---` line, but what follows cannot be read as `name: value` lines closed by another `---` line. Correct those lines or delete them".into());
    }
    let front = front.unwrap_or_default();
    let allowed: Vec<&str> = match part {
        "skills" if skill.is_some() => SKILL_KEYS.to_vec(),
        "skills" | "knowledge" => PAGE_KEYS.to_vec(),
        "agents" => AGENT_KEYS.to_vec(),
        _ => PAGE_KEYS.into_iter().chain(GUIDANCE_KEYS).collect(),
    };
    if let Some(k) = front.keys().find(|k| !k.as_str().is_some_and(|k| allowed.contains(&k))) {
        let k = k.as_str().map_or_else(|| "?".into(), one_line);
        return Some(format!("the line `{k}:` at its top is not one a bundle may carry. Delete that line (allowed here: {})", allowed.join(", ")));
    }
    if part != "knowledge" && (text.contains("!`") || text.contains("```!")) {
        return Some("it holds an exclamation mark next to a backtick, which some tools run as a command. Take the exclamation mark out".into());
    }
    let has = |k: &str| get_str(&front, k).is_some_and(|v| !v.trim().is_empty());
    match (part, skill) {
        ("skills", Some(name)) if get_str(&front, "name") != Some(name) || !has("description") => {
            Some(format!("a skill starts with four lines: `---`, `name: {name}`, `description:` and in a few words when to use it, `---`. Add or correct them"))
        }
        ("agents", _) if !has("name") || !has("description") || !get_str(&front, "delphi-role").is_some_and(|r| ROLES.contains(&r)) => Some(format!(
            "a specialist starts with five lines: `---`, `name:` and its name, `description:` and what it is for, `delphi-role:` and the role it works as, `---`. The role is one of: {}",
            ROLES.join(", ")
        )),
        ("knowledge", _) | ("behavior", _) if title(text).is_none() => Some("it has no title. Make its first line a `#`, a space and the title".into()),
        _ if path == AGREED => agreed(text).err(),
        _ => None,
    }
}

/// Everything in `files` that a bundle may not carry, one sentence each: `<path>: <what is wrong>. <what to do>`.
pub fn problems(files: &Files) -> Vec<String> {
    let manifest_text = files.get(MANIFEST).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
    problems_with_manifest(files, manifest_text)
}

/// Same as [`problems`], validating `[[tools]]` against `manifest_text` even when `bundle.toml`
/// is not included in `files` (such as during `bundle make`).
pub fn problems_with_manifest(files: &Files, manifest_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let is_pkg = is_package(manifest_text);
    let (_, tool_errs) = crate::manifest::parse_tools(manifest_text);
    for err in tool_errs {
        out.push(format!("{MANIFEST}: {err}"));
    }
    let declared_tools = if is_pkg {
        BTreeSet::new()
    } else {
        crate::manifest::verified_tool_entries_from_files(manifest_text, files)
    };
    // Every folder on the way counts: `A/x.md` and `a/y.md` are one folder on some computers and two on others.
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (path, bytes) in files {
        let ends = path.match_indices('/').map(|(i, _)| i).chain([path.len()]);
        let clash = ends.map(|i| &path[..i]).find_map(|p| {
            let first = seen.entry(p.nfc().collect::<String>().to_lowercase()).or_insert_with(|| p.to_string());
            (first != p).then(|| first.clone())
        });
        if let Some(other) = clash {
            out.push(format!("{path}: its name differs from `{other}` only in capitals or accents, and some computers cannot hold both. Rename one"));
        } else if let Some(why) = path_problem(path, files, is_pkg, &declared_tools) {
            out.push(format!("{path}: {why}"));
        } else if path.ends_with(".md") {
            match std::str::from_utf8(bytes) {
                Ok(text) => out.extend(text_problem(path, text).map(|why| format!("{path}: {why}"))),
                Err(_) => out.push(format!("{path}: it is not plain text. Save it again as UTF-8 text")),
            }
        }
    }
    out
}

fn texts(files: &Files) -> impl Iterator<Item = (&str, &str)> {
    files.iter().filter(|(p, _)| !p.starts_with(".delphi-bundle/")).filter_map(|(p, b)| Some((p.as_str(), std::str::from_utf8(b).ok()?)))
}

/// Every outside address the files hold, with the files it is in; or why one must not leave this computer. The refused address itself
/// is not repeated: it may be the secret.
pub fn addresses(files: &Files) -> Result<BTreeMap<String, BTreeSet<String>>, Vec<String>> {
    let (mut out, mut bad) = (BTreeMap::<String, BTreeSet<String>>::new(), Vec::new());
    for (path, text) in texts(files) {
        for (i, line) in text.lines().enumerate() {
            if FILE_ADDRESS.is_match(line) {
                bad.push(format!("{path}, line {}: it points to a file on this computer (`file:`), which nobody else can open. Take the address out", i + 1));
                continue;
            }
            for c in ADDRESS.captures_iter(line) {
                let mut a = c.get(1).unwrap_or_else(|| c.get(0).unwrap()).as_str();
                loop {
                    let cut = a.trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', ']']);
                    // `(see https://example.org/a)`: the bracket belongs to the sentence unless the address opened one.
                    let cut = if cut.matches(')').count() > cut.matches('(').count() { cut.strip_suffix(')').unwrap_or(cut) } else { cut };
                    if cut == a {
                        break;
                    }
                    a = cut;
                }
                if credentialed_url(a) {
                    bad.push(format!("{path}, line {}: an address carries a login, key or token. Replace it with the plain address of the page", i + 1));
                } else {
                    out.entry(a.to_string()).or_default().insert(path.to_string());
                }
            }
        }
    }
    if bad.is_empty() { Ok(out) } else { Err(bad) }
}

/// What stands where a file of the author's own was named.
pub const NOT_INCLUDED: &str = "a file not included";

/// `text` with every place on this computer replaced by [`NOT_INCLUDED`], and how many there were: a full path, a `~` path, a `file:`
/// address, or anything under `roots`. A path in quotes, backticks or brackets goes up to the closing one, so spaces in it are covered.
pub fn without_local_paths(text: &str, roots: &[String]) -> (String, usize) {
    let known: String = roots.iter().filter(|r| r.len() > 1).map(|r| format!("{}|", regex::escape(r))).collect();
    let start = format!(r"(?:{known}(?i:file:[/\\])|~[/\\]|/(?:Users|home|root|private|var|tmp|Volumes|mnt|opt|etc|srv|media)/|[A-Za-z]:\\|\\\\)");
    let shapes = format!(r#"(?m)(`){start}[^`\n]*|("){start}[^"\n]*|(\(){start}[^)\n]*|(<){start}[^>\n]*|(^|[\s'\[=,;:|*_]){start}[^\s'"`)\]>|]*"#);
    let Ok(shapes) = Regex::new(&shapes) else { return (String::new(), 0) };
    let mut n = 0;
    let out = shapes.replace_all(text, |c: &regex::Captures| {
        n += 1;
        let before = (1..=5).find_map(|i| c.get(i)).map_or("", |m| m.as_str());
        format!("{before}{NOT_INCLUDED}")
    });
    (out.into_owned(), n)
}

/// Every e-mail address the files hold, with the files it is in.
pub fn emails(files: &Files) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::<String, BTreeSet<String>>::new();
    for (path, text) in texts(files) {
        for m in EMAIL.find_iter(text) {
            out.entry(m.as_str().to_string()).or_default().insert(path.to_string());
        }
    }
    out
}

/// Whether a manifest is that of a package, one person's findings (SHARE-13).
pub fn is_package(manifest: &str) -> bool {
    manifest.parse::<toml::Table>().is_ok_and(|t| t.get("bundle").and_then(|b| b.get("kind")).and_then(|k| k.as_str()) == Some("package"))
}

/// `knowledge/index.md`, from the pages' titles and summaries. `None` when there are no pages.
pub fn index(name: &str, files: &Files, package: bool) -> Option<String> {
    let quoted = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let plain = |s: &str| s.replace(['[', '('], "(").replace([']', ')'], ")");
    let mut out = format!("---\ntitle: {}\nsummary: {}\n---\n\n", quoted(&if package { format!("Findings: {name}") } else { format!("What {name} knows") }), quoted(INDEX_MARK));
    let mut any = false;
    for (path, text) in texts(files).filter(|(p, _)| p.starts_with("knowledge/") && *p != INDEX) {
        any = true;
        let summary = field(text, "summary").unwrap_or_else(|| "(no summary)".into());
        out.push_str(&format!("- [{}]({}): {summary}\n", plain(&title(text).unwrap_or_default()), &path["knowledge/".len()..]));
    }
    any.then_some(out)
}

/// In an index this code wrote, so that one a person wrote is not replaced.
pub const INDEX_MARK: &str = "The list of pages. `bundle make` writes it: changes made here are lost.";

/// The manifest tables that follow from the files: `[sections]`, `[agents]`, `[touches] roles` and `[extends]`. What the author added to
/// an agent's table stays.
pub fn fill_tables(files: &Files, manifest: &mut toml::Table) {
    let mut roles: BTreeSet<String> = BTreeSet::new();
    let mut extends: BTreeMap<String, toml::Table> = BTreeMap::new();
    let mut sections = toml::Table::new();
    let had = manifest.remove("agents").and_then(|a| a.as_table().cloned()).unwrap_or_default();
    let mut agents = toml::Table::new();
    let push = |t: &mut toml::Table, key: &str, name: &str| {
        if let toml::Value::Array(a) = t.entry(key).or_insert_with(|| toml::Value::Array(Vec::new())) {
            a.push(name.into());
        }
    };
    for (path, text) in texts(files) {
        let part = path.split('/').next().unwrap_or("");
        if PARTS.contains(&part) {
            sections.insert(part.into(), true.into());
        }
        let front = frontmatter_of(text).unwrap_or_default();
        if let Some(name) = path.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md")) {
            let named = crate::skills::delphi_field(&front, "authorized_agents");
            let named: BTreeSet<String> = named.as_ref().and_then(Value::as_sequence).into_iter().flatten().filter_map(|r| r.as_str().map(String::from)).collect();
            for role in named {
                push(extends.entry(role.clone()).or_default(), "skills", name);
                roles.insert(role);
            }
        } else if let Some(name) = path.strip_prefix("agents/").and_then(|p| p.strip_suffix(".md")) {
            let Some(role) = get_str(&front, "delphi-role") else { continue };
            let mut table = had.get(name).and_then(|t| t.as_table().cloned()).unwrap_or_default();
            table.insert("role".into(), role.into());
            agents.insert(name.into(), table.into());
            push(extends.entry(role.into()).or_default(), "team", name);
            roles.insert(role.into());
        } else if let Some(role) = path.strip_prefix("behavior/roles/").and_then(|p| p.strip_suffix(".md")) {
            extends.entry(role.into()).or_default().insert("guidance".into(), path.into());
            roles.insert(role.into());
        }
    }
    manifest.insert("sections".into(), sections.into());
    if !agents.is_empty() {
        manifest.insert("agents".into(), agents.into());
    }
    let mut touches = manifest.remove("touches").and_then(|t| t.as_table().cloned()).unwrap_or_default();
    touches.insert("roles".into(), toml::Value::Array(roles.into_iter().map(Into::into).collect()));
    manifest.insert("touches".into(), touches.into());
    let extends: toml::Table = extends.into_iter().map(|(k, v)| (k, v.into())).collect();
    if extends.is_empty() {
        manifest.remove("extends");
    } else {
        manifest.insert("extends".into(), extends.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_7_no_place_on_this_computer_stays_in_a_text() {
        let clean = |t: &str| without_local_paths(t, &["/srv2/lib".into()]);
        for (text, want) in [
            ("See /Users/ana/My notes.md today", "See a file not included notes.md today"),
            ("See `/Users/ana/My notes.md` today", "See `a file not included` today"),
            ("[x](/home/ana/a b.md)", "[x](a file not included)"),
            ("(file:///tmp/a) and ~/b, C:\\c\\d", "(a file not included) and a file not included a file not included"),
            ("/srv2/lib/projects/x.md#L3", "a file not included"),
        ] {
            assert_eq!(clean(text).0, want, "{text}");
        }
        for same in ["https://example.org/home/ana and and/or, 3/4, ~5", "https://example.org/Users/x"] {
            assert_eq!(clean(same), (same.to_string(), 0));
        }
    }

    fn files(list: &[(&str, &str)]) -> Files {
        list.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())).collect()
    }

    fn refused(list: &[(&str, &str)], want: &str) {
        let got = problems(&files(list));
        assert!(got.len() == 1 && got[0].contains(want), "wanted `{want}` in {got:?}");
    }

    #[test]
    fn layer_7_only_the_listed_files_and_fields_are_carried() {
        const PAGE: &str = "# A title\n\nWords.\n";
        const SKILL: &str = "---\nname: press\ndescription: Before a press statement.\n---\nNothing goes to the press without sign-off from the director.\n";
        const AGENT: &str = "---\nname: grants\ndescription: Reads bids.\ndelphi-role: writer\ntools: Read\n---\nRead the bid.\n";
        let good = [("bundle.toml", ""), ("knowledge/a/b.md", PAGE), ("skills/press/SKILL.md", SKILL), ("skills/press/form.md", PAGE), ("agents/grants.md", AGENT), ("behavior/roles/writer.md", PAGE)];
        assert_eq!(problems(&files(&good)), Vec::<String>::new());
        refused(&[("knowledge/.hidden.md", PAGE)], "hidden");
        refused(&[(".delphi-bundle/eval.json", "")], "hidden");
        refused(&[("README.md", PAGE)], "not in one of the folders");
        refused(&[("evals/a.md", PAGE)], "not in one of the folders");
        refused(&[("knowledge/run.sh", "")], "could run on");
        refused(&[("knowledge/decisions.md", PAGE)], "agreed.md");
        refused(&[("knowledge/Lessons/a.md", PAGE)], "lessons stay");
        refused(&[("knowledge/Café plan.md", PAGE)], "Rename `Café plan.md` to `Cafe-plan.md`");
        refused(&[("knowledge/a.md", PAGE), ("knowledge/A.md", PAGE)], "only in capitals");
        refused(&[("knowledge/B/a.md", PAGE), ("knowledge/b/c.md", PAGE)], "only in capitals");
        refused(&[("knowledge/a.md", "no title\n")], "no title");
        refused(&[("knowledge/a.md", "---\ntitle: A\ntrust: high\n---\n")], "`trust:`");
        refused(&[("knowledge/a.md", "---\ntitle: A\nproject: harbour\n---\n")], "`project:`");
        refused(&[("skills/press.md", SKILL)], "skills/press/SKILL.md");
        refused(&[("skills/press/SKILL.md", "Do it.\n")], "four lines");
        refused(&[("skills/press/SKILL.md", "---\nname: press\ndescription: d\nallowed-tools: Bash\n---\n")], "`allowed-tools:`");
        refused(&[("skills/press/SKILL.md", "---\nname: press\ndescription: d\n---\nNow !`date`\n")], "run as a command");
        refused(&[("skills/press/SKILL.md", "---\nname: press\ndescription: d\n---\n```!\ndate\n```\n")], "run as a command");
        refused(&[("agents/grants.md", "---\nname: grants\ndescription: d\ndelphi-role: writer\nhooks: x\n---\n")], "`hooks:`");
        refused(&[("agents/grants.md", "---\nname: grants\ndescription: d\n---\n")], "delphi-role");
        refused(&[("behavior/goals.md", PAGE)], "behavior/roles/<role>.md");
    }

    #[test]
    fn layer_5_agreed_decisions_are_one_plain_line_each() {
        assert_eq!(agreed("# Agreed\n\n- We apply only for grants above £10,000.\n- D-2 (2026-12-01): No raffles.\n").unwrap(), ["We apply only for grants above £10,000.", "D-2 (2026-12-01): No raffles."]);
        for bad in ["# A\n## In force\n- a\n", "# A\n- a\n  more\n", "# A\nprose\n", "# A\n- # Heading\n", "# A\n- a\u{1b}[2J\n", "# A\n- a\u{202e}b\n", "# A\n- ```\n", "# A\n", "- a\n# A\n", "# A\n- \n"] {
            assert!(agreed(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn share_7_every_address_is_listed_and_local_or_secret_ones_are_refused() {
        let ok = files(&[("knowledge/a.md", "See https://example.org/a_(b), (https://example.org/c). [x](//cdn.example.net/y) www.example.com. ssh://git@example.org/r\n")]);
        let got: Vec<String> = addresses(&ok).unwrap().into_keys().collect();
        assert_eq!(got, ["//cdn.example.net/y", "https://example.org/a_(b)", "https://example.org/c", "ssh://git@example.org/r", "www.example.com"]);
        for bad in ["file:///tmp/x", "<FILE:/tmp/x>", "https://me:pw@example.org/", "https://me@example.org/", "https://example.org/a?x=1&access_token=abc", "https://example.org/a#sig=abc", "www.example.org/?api%5Fkey=1"] {
            let e = addresses(&files(&[("knowledge/a.md", bad)])).unwrap_err();
            assert!(e.len() == 1 && !e[0].contains("abc"), "{bad}: {e:?}");
        }
        assert_eq!(emails(&files(&[("knowledge/a.md", "Ask ana@example.org.")])).into_keys().collect::<Vec<_>>(), ["ana@example.org"]);
    }

    #[test]
    fn layer_5_text_is_normalised_and_titles_come_from_a_heading_or_a_field() {
        assert_eq!(normal("\u{feff}a\r\ne\u{301}\r"), "a\n\u{e9}\n");
        assert_eq!(title("Intro\n# The  title \n").as_deref(), Some("The title"));
        assert_eq!(title("---\ntitle: \"One\\nTwo\"\n---\n").as_deref(), Some("One Two"));
        assert_eq!(title("words\n"), None);
    }
}
