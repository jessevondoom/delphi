//! Organisation bundles by hand (LAYER-5, LAYER-8, LAYER-9, SHARE-6): a person fills a folder with Markdown pages, `make` turns it into
//! one signed file, `add` installs or updates that file in another library, and `remove` takes it out again. What a bundle may carry is `delphi_bundle::carry`; what holds it
//! together is `delphi_layers::open_bundle`, the same check every later read makes.
//!
//! Both `make` and `add` work on bytes held in memory: what is shown, what is confirmed and what is written are the same bytes.

use crate::bundle_diff::{changes, index_is_made, unusual_settings, whole};
use crate::cli::{fail, Ctx, Outcome};
use crate::final_check::{self, Look, NO_LOG};
use crate::share::{Approval, AskPerson, KEY_FILE};
use delphi_bundle::archive::{self, Limits};
use delphi_bundle::carry;
use delphi_guard::share_check::{escape, Files, NO_TERMINAL, UNCONFIRMED};
use delphi_layers::{BundlePin, LayerHost, Pins, BUNDLES_DIR};
use delphi_xenia::identity::Identity;
use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const USAGE: &str = "bundle start <folder> --name \"<name>\" | bundle take <folder> [<id or path>...] | bundle make <folder> | bundle add <file|folder|https-url> [--all] | bundle remove <name> | bundle tool list|approve|run|revoke";
/// The explanation `start` writes. It is for the author: it never goes into a bundle.
const GUIDE: &str = "README.md";
/// What the Mac's file manager leaves in every folder it opens.
const FINDER: &str = ".DS_Store";
const YEAR: i64 = 365 * 86_400;

pub fn command(ctx: &Ctx) -> Outcome {
    command_with(ctx, &mut AskPerson)
}

pub fn command_with(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    match (ctx.args.first().map(String::as_str), ctx.args.len()) {
        (Some("start"), 2) => start(ctx),
        (Some("take"), 2..) => crate::bundle_take::take(ctx, false),
        (Some("make"), 2) => make(ctx, approval, false),
        (Some("add"), 2) => add(ctx, approval),
        (Some("remove"), 2) => remove(ctx, approval),
        (Some("tool"), 2..) => crate::bundle_tool::command(ctx, approval),
        _ => fail(2, format!("usage: {USAGE}"), "run `delphi help bundle`"),
    }
}

fn head(package: bool) -> String {
    format!("# The title, the description and the maker's name are yours to change. `delphi {} make` writes the rest.\n\n", word(package))
}

fn description(title: &str, package: bool) -> String {
    if package { "One person's findings, checked by nobody else.".into() } else { format!("What {title} knows and how it works.") }
}

/// What a person calls it.
pub(crate) fn word(package: bool) -> &'static str {
    if package { "package" } else { "bundle" }
}

/// A refusal that names several things, one a line.
fn refuse(what: &str, problems: &[String], next: impl Into<String>) -> Outcome {
    const SHOWN: usize = 12;
    let mut text: String = problems.iter().take(SHOWN).map(|p| format!("- {}\n", escape(p.as_bytes()))).collect();
    if problems.len() > SHOWN {
        text.push_str(&format!("- and {} more\n", problems.len() - SHOWN));
    }
    Outcome { text, data: json!({"problems": problems}), ..fail(1, what, next) }
}

/// The preview, with nobody there to answer it: an agent can read it and explain it.
fn unanswered(preview: String, word: &str, error: &str, nothing: &str, command: &str) -> Outcome {
    // The log of the run may have failed too (CHK-23): that is said as well, and hides nothing of the rest.
    let (error, log) = error.split_at(error.find(final_check::NOT_LOGGED).unwrap_or(error.len()));
    if error.ends_with(NO_TERMINAL) {
        let out = fail(2, format!("{nothing}: a person has to read this and type {word} in a terminal window{log}"), format!("in a terminal, run `{command}`"));
        return Outcome { data: json!({"preview": preview}), text: preview, ..out };
    }
    fail(2, format!("{nothing}: it was not confirmed{log}"), format!("when you are ready, run `{command}`"))
}

pub(crate) fn quoted(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

/// A name someone typed, on one line and inside quotes that it cannot close.
pub(crate) fn said(name: &str) -> String {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'");
    format!("\"{}\"", escape(line.as_bytes()))
}

/// Versions are 1, 2, 3, kept as `N.0.0` because the format asks for three numbers.
fn number(version: &str) -> &str {
    version.strip_suffix(".0.0").unwrap_or(version)
}

/// Why a bundle may not have this name (LAYER-4).
pub(crate) fn name_problem(name: &str) -> Option<String> {
    delphi_layers::RESERVED.contains(&name).then(|| format!("a bundle cannot be called `{name}`: Delphi uses that word itself"))
}

/// `Harbour Trust` as `harbour-trust`: the name in file names and labels.
fn slug(title: &str) -> String {
    let plain = carry::plain_name(title).to_lowercase().replace(['.', '_'], "-");
    let words: Vec<&str> = plain.split('-').filter(|w| !w.is_empty()).collect();
    words.join("-").chars().take(32).collect::<String>().trim_matches('-').to_string()
}

/// A folder for checking a copy, under the cache (ARCH-2). When it goes, the library is as it was.
struct Scratch {
    dir: PathBuf,
    made: Vec<PathBuf>,
}

impl Scratch {
    fn new(library: &Path) -> Result<Scratch, String> {
        let cache = library.join(".cache");
        let made: Vec<PathBuf> = cache.ancestors().take_while(|p| !p.exists()).map(Path::to_path_buf).collect();
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let dir = cache.join(format!("bundle-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Scratch { dir, made })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
        // Only while still empty.
        for dir in &self.made {
            let _ = fs::remove_dir(dir);
        }
    }
}

/// The files of a folder, and those marked as programs. Links are refused, not followed: a bundle must not pick up a file from elsewhere.
pub(crate) fn read_folder(root: &Path) -> Result<(Files, Vec<String>), String> {
    fn visit(root: &Path, dir: &Path, files: &mut Files, programs: &mut Vec<String>, bytes: &mut u64) -> Result<(), String> {
        const CAP: Limits = Limits::STANDARD;
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            let rel = path.strip_prefix(root).ok().and_then(Path::to_str).ok_or_else(|| format!("{path:?}: its name cannot be read. Rename it with plain letters"))?.to_string();
            let meta = fs::symlink_metadata(&path).map_err(|e| format!("{rel}: {e}"))?;
            if rel == GUIDE || path.file_name().is_some_and(|n| n == FINDER) {
                continue;
            }
            if meta.is_dir() {
                visit(root, &path, files, programs, bytes)?;
                continue;
            }
            if !meta.is_file() {
                return Err(format!("{rel}: it is a link or a special file, not a page. Put the page itself there, or delete it"));
            }
            *bytes += meta.len();
            if meta.len() > CAP.file_bytes || *bytes > CAP.tree_bytes || files.len() >= CAP.files {
                return Err(format!("{rel}: too much for one bundle (at most {} files, {} MB a file and {} MB in all). Take something out", CAP.files, CAP.file_bytes >> 20, CAP.tree_bytes >> 20));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 != 0 {
                    programs.push(rel.clone());
                }
            }
            files.insert(rel.clone(), fs::read(&path).map_err(|e| format!("{rel}: {e}"))?);
        }
        Ok(())
    }
    let (mut files, mut programs) = (Files::new(), Vec::new());
    visit(root, root, &mut files, &mut programs, &mut 0)?;
    Ok((files, programs))
}

fn write_files(dir: &Path, files: &Files) -> Result<(), String> {
    for (path, bytes) in files {
        let to = dir.join(path);
        fs::create_dir_all(to.parent().unwrap_or(dir)).and_then(|_| fs::write(&to, bytes)).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

pub(crate) fn text<'a>(files: &'a Files, path: &str) -> &'a str {
    files.get(path).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("")
}

/// What is in it, for a person: every title and every decision; with `full`, also every word an agent would be told to follow.
fn contents(files: &Files, full: bool) -> String {
    let under = |dir: &str| files.keys().filter(|p| p.starts_with(dir)).cloned().collect::<Vec<_>>();
    let mut out = String::new();
    let mut list = |heading: &str, rows: Vec<String>| {
        if !rows.is_empty() {
            out.push_str(&format!("\n{heading} ({}):\n{}", rows.len(), rows.iter().map(|r| format!("  - {r}\n")).collect::<String>()));
        }
    };
    let titled = |p: &String| format!("{}  [{p}]", carry::title(text(files, p)).unwrap_or_default());
    let package = carry::is_package(text(files, carry::MANIFEST));
    list(if package { "Findings" } else { "Pages" }, under("knowledge/").iter().filter(|p| **p != carry::AGREED && (**p != carry::INDEX || !index_is_made(files))).map(titled).collect());
    list("What the organisation has decided, in full", carry::agreed(text(files, carry::AGREED)).unwrap_or_default());
    let described = |p: &String| {
        let field = |k| carry::field(text(files, p), k).unwrap_or_default();
        format!("{}: {}  [{p}]", field("name"), field("description"))
    };
    list("Skills", under("skills/").iter().filter(|p| p.ends_with("/SKILL.md")).map(described).collect());
    list("Specialists", under("agents/").iter().map(described).collect());
    list("Advice for Delphi's roles", under("behavior/").iter().map(titled).collect());
    if full {
        for path in carry::PARTS[1..].iter().flat_map(|part| under(&format!("{part}/"))) {
            out.push_str(&whole(files, &path));
        }
        if let Some(lines) = unusual_settings(files) {
            out.push_str(&format!("\nSettings its maker added:\n{}", lines.iter().map(|l| format!("  | {l}\n")).collect::<String>()));
        }
    }
    out
}

/// Each shipped skill this bundle replaces, named before the yes in `bundle make` and `bundle add` (LAYER-15).
fn replaces_note(files: &Files, core_dir: Option<&Path>) -> String {
    let Some(core) = core_dir else { return String::new() };
    let names: Vec<&str> = files
        .keys()
        .filter_map(|p| p.strip_prefix("skills/").and_then(|r| r.strip_suffix("/SKILL.md")).filter(|n| !n.contains('/')))
        .filter(|n| core.join("skills").join(n).join("SKILL.md").is_file())
        .collect();
    if names.is_empty() {
        return String::new();
    }
    format!(
        "\nReplaces shipped skills ({}) — where this bundle applies, these take the place of Delphi's own:\n{}",
        names.len(),
        names.iter().map(|n| format!("  - {n}\n")).collect::<String>()
    )
}

/// One line for the tools its specialists ask for: they get none, so there is nothing to allow (LAYER-6).
fn asked_tools(files: &Files) -> String {
    let asks: Vec<String> = files.keys().filter(|p| p.starts_with("agents/")).filter_map(|p| {
        let tools = delphi_layers::declared_tools(text(files, p));
        (!tools.is_empty()).then(|| format!("{}: {}", p.trim_start_matches("agents/").trim_end_matches(".md"), tools.join(", ")))
    }).collect();
    if asks.is_empty() { String::new() } else { format!("\nIts specialists ask for tools ({}). Delphi gives none: a specialist works with what your host already allows, and your host still asks you.\n", asks.join("; ")) }
}

fn places(rows: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>) -> String {
    rows.into_iter().map(|(what, files)| format!("  - {what}  [{}]\n", files.into_iter().collect::<Vec<_>>().join(", "))).collect()
}

fn host(ctx: &Ctx) -> Result<LayerHost, String> {
    Ok(LayerHost { core_dir: Some(ctx.release.clone().map_or_else(crate::roles::default_dir, Ok)?) })
}

// ── start ────────────────────────────────────────────────────────────────────

const GUIDE_TEXT: &str = "# How to fill this folder

Write each page as plain Markdown in a file whose name ends in `.md`. Use only letters without accents, numbers and hyphens in file
names. The first line of a page is its title: a `#`, a space, then the title. Nothing else is required.

- `knowledge/`: what you know, one page for each subject.
- `knowledge/agreed.md`: what your organisation has decided. A title, then each decision on one line that starts with `- `.
  `delphi bundle take <this folder>` lists what your Delphi library holds that could be copied in, decisions included.
- `skills/<name>/SKILL.md`: how you do one kind of task. Above the instructions it has four lines: `---`, `name: <name>`,
  `description: <when to use it>`, `---`.
- `agents/<name>.md`: a specialist. Above the instructions it has five lines: `---`, `name: <name>`, `description: <what it is for>`,
  `delphi-role: <the role it works as>`, `---`.
- `behavior/roles/<role>.md`: advice for one of Delphi's roles.

You need only the parts you use. Everyone who gets the bundle can read all of it, so leave out passwords, private notes and anything
said in confidence. This file stays with you.

When it is ready, run this in a terminal, with the path of this folder in place of `<this folder>`:
`delphi bundle make <this folder>`
";

fn start(ctx: &Ctx) -> Outcome {
    let Some(title) = ctx.name.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
        return fail(2, "the bundle needs a name", format!("run `delphi bundle start {} --name \"<your organisation>\"`", quoted(Path::new(&ctx.args[1]))));
    };
    let Made { folder, name, maker } = match create(Path::new(&ctx.args[1]), title, false) {
        Ok(m) => m,
        Err(o) => return *o,
    };
    Outcome {
        text: format!(
            "Made {}\n  knowledge/  your pages\n  skills/, agents/, behavior/  only if you need them\n  {GUIDE}  what goes where\n  {}  the name, and who made it: {} (change it there if others should see another name)\n",
            folder.display(),
            carry::MANIFEST,
            said(&maker)
        ),
        verdict: format!("the folder for {} is ready to fill", said(title)),
        next: format!("write a page in knowledge/, then run `delphi bundle make {}`", quoted(&folder)),
        data: json!({"folder": folder, "name": name, "maker": maker}),
        ..Default::default()
    }
}

pub(crate) struct Made {
    pub folder: PathBuf,
    name: String,
    maker: String,
}

/// A new folder for a bundle or a package, with its settings.
pub(crate) fn create(folder: &Path, title: &str, package: bool) -> Result<Made, Box<Outcome>> {
    let refuse = |code, why: String, next: &str| Err(Box::new(fail(code, why, next)));
    let name = slug(title);
    // `page` is what is left of a name with no letter a file name can hold.
    let nameless = name == "page" && !title.to_lowercase().contains("page");
    if title.chars().any(char::is_control) || title.chars().count() > 80 || name.is_empty() || nameless {
        return refuse(2, "that name cannot be used".into(), "choose a name of at most 80 characters with some letters from A to Z in it");
    }
    if let Some(why) = name_problem(&name) {
        return refuse(2, why, "choose a longer name, such as your organisation's full name");
    }
    match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(m) if m.is_dir() && fs::read_dir(folder).is_ok_and(|mut d| d.next().is_none()) => {}
        Ok(_) => return refuse(1, format!("{} already exists and is not an empty folder; nothing was changed", folder.display()), "choose a new folder name; you can move your pages into it afterwards"),
        Err(e) => return refuse(2, format!("{}: {e}", folder.display()), "choose a folder you can write to"),
    }
    let maker = ["USER", "LOGNAME", "USERNAME"].iter().find_map(|k| std::env::var(k).ok()).map(|u| u.trim().to_string()).filter(|u| !u.is_empty() && !u.chars().any(char::is_control)).unwrap_or_else(|| title.to_string());
    let value = |s: &str| toml::Value::from(s).to_string();
    let made = (|| -> std::io::Result<PathBuf> {
        for part in if package { &["knowledge"][..] } else { &["knowledge", "skills", "agents", "behavior/roles"] } {
            fs::create_dir_all(folder.join(part))?;
        }
        let folder = folder.canonicalize()?;
        let manifest = format!(
            "{}[bundle]\n{} = {}\ntitle = {}\ndescription = {}\n\n[publisher]\nname = {}\n",
            head(package),
            // A package is named for its maker too, by `make`: two people may give theirs the same title.
            if package { "kind" } else { "name" },
            value(if package { "package" } else { &name }),
            value(title),
            value(&description(title, package)),
            value(&maker)
        );
        let guide = (!package).then(|| (GUIDE, GUIDE_TEXT.to_string()));
        for (file, text) in std::iter::once((carry::MANIFEST, manifest)).chain(guide) {
            fs::OpenOptions::new().write(true).create_new(true).open(folder.join(file))?.write_all(text.as_bytes())?;
        }
        Ok(folder)
    })();
    let folder = match made {
        Ok(f) => f,
        Err(e) => return refuse(2, format!("{}: {e}", folder.display()), "choose a folder you can write to"),
    };
    Ok(Made { folder, name, maker })
}

// ── make ─────────────────────────────────────────────────────────────────────

pub(crate) fn author_folder(given: &str, package: bool) -> Result<PathBuf, Box<Outcome>> {
    let folder = fs::canonicalize(given).ok().filter(|p| p.join(carry::MANIFEST).is_file());
    let found = folder.as_deref().map(|p| carry::is_package(&fs::read_to_string(p.join(carry::MANIFEST)).unwrap_or_default()));
    match (folder, found == Some(package)) {
        (Some(p), true) => Ok(p),
        (Some(_), false) => Err(Box::new(fail(2, format!("{given} is the folder of a {}, not of a {}; nothing was changed", word(!package), word(package)), format!("use `delphi {} take` and `make` for it", word(!package))))),
        (None, _) if package => Err(Box::new(fail(2, format!("{given} is not a folder made by `package take`"), "run `delphi package take <new folder> <finding>...`, which makes it"))),
        (None, _) => Err(Box::new(fail(2, format!("{given} is not a folder made by `bundle start`"), "run `delphi bundle start <new folder> --name \"<name>\"` and put your pages in the folder it makes"))),
    }
}

/// The maker's name as the folder has it.
pub(crate) fn maker_of(folder: &Path) -> String {
    let manifest = fs::read_to_string(folder.join(carry::MANIFEST)).ok().and_then(|t| t.parse::<toml::Table>().ok());
    manifest.and_then(|t| t.get("publisher")?.get("name")?.as_str().map(String::from)).unwrap_or_else(|| "the maker of this bundle".into())
}

struct Draft {
    /// Everything the bundle will hold, signature included.
    files: Files,
    org: String,
    name: String,
    title: String,
    maker: String,
    version: u64,
    version_str: String,
    prev_version: Option<String>,
    hash: String,
}

/// The finished bundle for `found`, checked on a copy, with the number of its texts the receiver is told had no final check (LAYER-5).
/// Writes nothing outside `scratch`.
fn draft(found: &Files, unchecked: usize, identity: &Identity, scratch: &Path, host: &LayerHost) -> Result<Draft, Vec<String>> {
    let one = |e: String| vec![e];
    let toml_error = |why: &str| vec![format!("{}: {why}", carry::MANIFEST)];
    let mut manifest: toml::Table = text(found, carry::MANIFEST).parse().map_err(|e: toml::de::Error| toml_error(&format!("it cannot be read ({}). Put back the quotes around the words you changed", e.message())))?;
    let mut table = |key: &str| match manifest.remove(key) {
        None => Ok(toml::Table::new()),
        Some(toml::Value::Table(t)) => Ok(t),
        Some(_) => Err(toml_error(&format!("`[{key}]` has to be a heading on its own line"))),
    };
    let (mut bundle, mut publisher) = (table("bundle")?, table("publisher")?);
    let line = |t: &toml::Table, key: &str| t.get(key).and_then(|v| v.as_str()).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty());
    let title = line(&bundle, "title").ok_or_else(|| toml_error("it has no title. Under `[bundle]`, write `title = \"<the name>\"`"))?;
    let maker = line(&publisher, "name").ok_or_else(|| toml_error("it does not say who made this. Under `[publisher]`, write `name = \"<your name>\"`"))?;
    let manifest_text = text(found, carry::MANIFEST);
    let package = carry::is_package(manifest_text);
    let declared_tool_entries: std::collections::BTreeSet<String> = if package {
        std::collections::BTreeSet::new()
    } else {
        delphi_bundle::parse_tools(manifest_text).0.into_iter().map(|t| t.entry).collect()
    };
    let short = |s: &str, n: usize| slug(s).chars().take(n).collect::<String>().trim_matches('-').to_string();
    let name = line(&bundle, "name").unwrap_or_else(|| if package { format!("{}-from-{}", short(&title, 28), short(&maker, 14)) } else { slug(&title) });
    let org = line(&bundle, "org").unwrap_or_else(|| name.chars().take(32).collect());
    let prev_version = bundle.get("version").and_then(|v| v.as_str()).map(String::from);
    let version_str = match bundle.get("version") {
        None => delphi_bundle::next_bundle_version(None).map_err(|e| toml_error(&e))?,
        Some(toml::Value::String(s)) => delphi_bundle::next_bundle_version(Some(s.as_str())).map_err(|e| toml_error(&e))?,
        Some(_) => return Err(toml_error("the version must be a string (e.g. \"1.0.0\" or \"1.2.3\"). Fix or delete the `version` line")),
    };
    let version = version_str.split('.').next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(1);

    let mut files: Files = found
        .iter()
        .filter(|(p, _)| ![carry::MANIFEST, carry::FILES_JSON, carry::SIG_JSON].contains(&p.as_str()))
        .map(|(p, b)| {
            // Preserve exact raw bytes for declared tool entries so BOM/CRLF/non-NFC
            // normalization never breaks pinned sha256 (LAYER-5).
            let bytes = if declared_tool_entries.contains(p) {
                b.clone()
            } else {
                std::str::from_utf8(b).map_or_else(|_| b.clone(), |t| carry::normal(t).into_bytes())
            };
            (p.clone(), bytes)
        })
        .collect();
    let mut problems = Vec::new();
    if files.remove(carry::INDEX).is_some_and(|b| !String::from_utf8_lossy(&b).contains(carry::INDEX_MARK)) {
        problems.push(format!("{}: `bundle make` writes the page with this name itself. Rename yours", carry::INDEX));
    }
    if files.is_empty() {
        problems.push(if package { "there is no finding in it. Copy one in with `package take`".into() } else { "there is nothing in it yet. Write a page in knowledge/: a line with `#`, a space and a title, then your text".into() });
    }
    problems.extend(name_problem(&name).map(|p| format!("{}: {p}. Change `name`", carry::MANIFEST)));
    problems.extend(carry::problems_with_manifest(&files, manifest_text));
    if !problems.is_empty() {
        return Err(problems);
    }

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    for (key, value) in [("title", title.clone()), ("name", name.clone()), ("org", org.clone()), ("version", version_str.clone()), ("review_by", delphi_xenia::time::format_utc(now + YEAR)[..10].to_string())] {
        bundle.insert(key.into(), value.into());
    }
    // The last version's number says nothing about this one.
    bundle.remove("unchecked");
    if unchecked > 0 {
        bundle.insert("unchecked".into(), (unchecked as i64).into());
    }
    bundle.insert("schema".into(), i64::from(delphi_bundle::SCHEMA).into());
    for (key, value) in [("description", description(&title, package)), ("license", "internal".into()), ("audience", if package { "person" } else { "org" }.into())] {
        bundle.entry(key).or_insert_with(|| value.into());
    }
    publisher.insert("name".into(), maker.clone().into());
    publisher.insert("did".into(), identity.did().into());
    manifest.insert("bundle".into(), bundle.into());
    manifest.insert("publisher".into(), publisher.into());
    carry::fill_tables(&files, &mut manifest);
    if let Some(index) = carry::index(&title, &files, package) {
        files.insert(carry::INDEX.into(), index.into_bytes());
    }
    files.insert(carry::MANIFEST.into(), format!("{}{}", head(package), toml::to_string(&manifest).map_err(|e| one(e.to_string()))?).into_bytes());

    write_files(scratch, &files).map_err(one)?;
    let hash = delphi_bundle::write_manifest(scratch, false, host).map_err(one)?;
    let list = fs::read(scratch.join(carry::FILES_JSON)).map_err(|e| one(e.to_string()))?;
    let sig = delphi_xenia::bundle_sig::sign(identity, &org, &name, &version_str, &list, &delphi_xenia::time::format_utc(now)).map_err(|e| one(format!("it cannot be signed: {e}")))?;
    let paperwork = Files::from([(carry::FILES_JSON.to_string(), list), (carry::SIG_JSON.to_string(), sig.to_json().into_bytes())]);
    write_files(scratch, &paperwork).map_err(one)?;
    files.extend(paperwork);
    let checked = delphi_layers::open_bundle(scratch, host).map_err(one)?;
    if checked.hash != hash || checked.signer != identity.did() {
        return Err(one("the checked copy is not what was written. Run it again".into()));
    }
    Ok(Draft { files, org, name, title, maker, version, version_str, prev_version, hash })
}

/// A bundle, or a package: the same file for another library, and beside it a summary for people (SHARE-13).
pub(crate) fn make(ctx: &Ctx, approval: &mut dyn Approval, package: bool) -> Outcome {
    let folder = match author_folder(&ctx.args[1], package) {
        Ok(f) => f,
        Err(o) => return *o,
    };
    let word = word(package);
    let cannot = format!("the folder cannot become a {word} yet; nothing was written");
    let command = format!("delphi {word} make {}", quoted(&folder));
    let again = format!("correct that, then run `{command}` again");
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let found = match read_folder(&folder) {
        Ok((files, programs)) => {
            if let Some(p) = programs.iter().find(|p| p.starts_with("tools/")) {
                return refuse(&cannot, &[format!("{p}: a file under tools/ must not have its execute bit set (LAYER-5). Run `chmod -x {p}`")], again);
            }
            files
        }
        Err(e) => return refuse(&cannot, &[e], again),
    };
    let mut pages = found.clone();
    let draft_text = if package { pages.remove(crate::package::SUMMARY) } else { None };
    // A new key is saved only after the yes, so a preview leaves nothing behind.
    let key = lib.root.join(KEY_FILE);
    let new_key = matches!(fs::symlink_metadata(&key), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    let identity = match if new_key { Identity::generate() } else { Identity::load(&key) } {
        Ok(i) => i,
        Err(e) => return fail(2, format!("your signing key {} cannot be used: {e}", key.display()), "restore that file from a backup, or move it away to sign as a new maker"),
    };
    // Decisions were settled by the people whose they are; the rest left out here is written by code.
    let look = Look::at(ctx, &lib, &folder, found.iter().filter(|(p, _)| ![carry::AGREED, carry::INDEX, carry::MANIFEST, carry::FILES_JSON, carry::SIG_JSON].contains(&p.as_str())));
    let unchecked = look.count();
    let told = final_check::told(unchecked);
    let drafted = Scratch::new(&lib.root).map_err(|e| vec![e]).and_then(|s| draft(&pages, unchecked, &identity, &s.dir, &host));
    let d = match drafted {
        Ok(d) => d,
        Err(problems) => return refuse(&cannot, &problems, again),
    };
    if package && draft_text.is_none() {
        return first_draft(&folder, &command);
    }
    let ver_label = number(&d.version_str);
    // What is shown, checked and confirmed: the bundle's files and, for a package, the summary.
    let mut all = d.files.clone();
    let mut summary = None;
    if package {
        let words = match crate::package::words(draft_text.as_deref(), &d.title, &d.files, &crate::bundle_take::own_places(&lib.root)) {
            Ok(w) => w,
            Err(problems) => return refuse(&cannot, &problems, again),
        };
        let closing = crate::package::closing(&d.maker, d.version, &format!("{}-{ver_label}.xbundle", d.name), &crate::decisions::today());
        let html = crate::package::html(&told, &words, &d.title, &closing);
        all.insert(crate::package::SUMMARY.into(), words.clone().into_bytes());
        summary = Some((words, closing, html));
    }
    let addresses = match carry::addresses(&all) {
        Ok(a) => a,
        Err(problems) => return refuse("the folder holds addresses that must not go out; nothing was written", &problems, again),
    };
    let Some(file) = folder.parent().map(|p| p.join(format!("{}-{ver_label}.xbundle", d.name))) else {
        return fail(2, format!("the top folder of a disk cannot be a {word}"), "move your pages into a folder of their own");
    };
    let page = file.with_file_name(format!("{}-{ver_label}.html", d.name));
    if let Some(there) = [Some(&file), summary.as_ref().map(|_| &page)].into_iter().flatten().find(|f| fs::symlink_metadata(f).is_ok()) {
        return fail(1, format!("{} already exists; nothing was written", there.display()), format!("move or delete that file, then run `{command}` again"));
    }

    let mut preview = format!("Make {}, version {ver_label}\nMade by {}: everyone who gets the file sees this name. To change it, edit {} under [publisher].\n", said(&d.title), said(&d.maker), carry::MANIFEST);
    if let Some((words, closing, _)) = &summary {
        preview.push_str(&crate::package::preview(words, closing, &d.files, &page, &file));
    } else {
        preview.push_str(&contents(&d.files, false));
        preview.push_str(&crate::bundle_tool::preview_for_add(&d.files, None));
    }
    preview.push_str(&replaces_note(&d.files, host.core_dir.as_deref()));
    preview.push_str(&asked_tools(&d.files));
    if addresses.is_empty() {
        preview.push_str("\nNo web addresses are in it.\n");
    } else {
        preview.push_str(&format!("\nEvery web address in it ({}). Is each one fine for others to see?\n{}", addresses.len(), places(addresses.clone())));
    }
    let emails = carry::emails(&all);
    if !emails.is_empty() {
        preview.push_str(&format!("\nE-mail addresses in it ({}). Do these people agree?\n{}", emails.len(), places(emails)));
    }
    let strict = crate::cli::strict_look(ctx, &folder, found.keys());
    if !strict.is_empty() {
        preview.push_str(&format!("\nA closer look at the numbers and quotes:\n{strict}"));
    }
    preview.push_str("\nEveryone who gets the file can read all of it. Delphi cannot tell what was said in confidence: please check.\n");
    let preview = escape(preview.as_bytes());
    let to = if package { format!("{} and {}", file.display(), page.display()) } else { file.display().to_string() };
    let binds = summary.as_ref().map_or(d.hash.clone(), |(.., html)| format!("{} {}", d.hash, crate::library::sha256_hex(html.as_bytes())));
    let files = summary.as_ref().map_or_else(|| d.files.clone(), |(.., html)| d.files.clone().into_iter().chain([(page.file_name().unwrap_or_default().to_string_lossy().into_owned(), html.clone().into_bytes())]).collect());
    let what = format!("{} version {}", said(&d.title), d.version);
    let going = final_check::Going { command: &format!("{word} make"), what: &what, hash: &d.hash, action: &preview, destination: &to, files: &files, plain: Some(&binds), told: &told };
    if let Err(e) = crate::share::review(ctx, &folder, &lib.root, None, approval, &going, &look) {
        return if e.starts_with(UNCONFIRMED) {
            look.stopped(unanswered(format!("{preview}{}", look.question(&told)), if look.count() > 0 { "override" } else { "yes" }, &e, "nothing was written", &command))
        } else if e.starts_with(NO_LOG) {
            fail(2, e, format!("check that you can write to that file, then run `{command}` again"))
        } else {
            refuse("the folder may not be shared; nothing was written", &[e], again)
        };
    }
    if read_folder(&folder).map(|(files, _)| files).as_ref() != Ok(&found) {
        return fail(1, "the folder changed while you were reading; nothing was written", format!("run `{command}` again and read the new list"));
    }
    let saved = crate::library_ignore::ensure(&lib.root).map_err(|e| e.to_string()).and_then(|_| if new_key { identity.store_new(&key).map_err(|e| e.to_string()) } else { Ok(()) });
    // Another run may have saved its own key first; the file must carry the one that is kept.
    if let Err(e) = saved.and_then(|_| if Identity::load(&key).is_ok_and(|k| k.did() == identity.did()) { Ok(()) } else { Err("another key was saved meanwhile".into()) }) {
        return fail(2, format!("your signing key cannot be saved in {}: {e}; nothing was written", key.display()), format!("run `{command}` again"));
    }
    let beside = summary.as_ref().map(|(.., html)| (page.as_path(), html.as_str()));
    if let Err(e) = write_out(&folder, &file, &d.files, &found, beside) {
        let kept = d.prev_version.as_deref().map(number).unwrap_or("0");
        return fail(2, format!("{e}; no {word} was made and the version is still {kept}"), format!("check that you can write to that folder, then run `{command}` again"));
    }
    if package {
        return Outcome {
            text: format!("Made two files. Nothing has been sent.\n  {}  for people: it opens with a double-click\n  {}  for somebody's Delphi library; they run: delphi bundle add <the file>\n", page.display(), file.display()),
            verdict: format!("version {ver_label} of {} is two files beside the folder", said(&d.title)),
            next: "send either file, or both, yourself".into(),
            data: json!({"summary": page, "file": file, "org": d.org, "name": d.name, "version": d.version, "semver": d.version_str, "hash": d.hash, "publisher": identity.did(), "strict": strict}),
            ..Default::default()
        };
    }
    Outcome {
        text: format!("Made {}\nSend that file to whoever should have it. They run: delphi bundle add <the file>\n", file.display()),
        verdict: format!("version {ver_label} of {} is one file: {}", said(&d.title), file.display()),
        next: format!("send the file; your colleague runs `delphi bundle add <the file>`. {}", crate::findings::OFFER),
        data: json!({"file": file, "org": d.org, "name": d.name, "version": d.version, "semver": d.version_str, "hash": d.hash, "publisher": identity.did(), "strict": strict}),
        ..Default::default()
    }
}

/// A package without a summary: code drafts one into the folder and stops there, so that a reader can check the words that go out.
fn first_draft(folder: &Path, command: &str) -> Outcome {
    let path = folder.join(crate::package::SUMMARY);
    if let Err(e) = crate::project::atomic_write(&path, crate::package::drafted(folder).as_bytes()) {
        return fail(2, format!("{}: {e}; nothing was made", path.display()), format!("check that you can write to that folder, then run `{command}` again"));
    }
    Outcome {
        text: format!("The summary for people, drafted from these findings: {}\n", path.display()),
        verdict: format!("there was no {}, so it was drafted; no package was made", crate::package::SUMMARY),
        next: format!("read it, change what you like and have it checked, then run `{command}` again"),
        data: json!({"drafted": path}),
        word: Some("noted"),
        ..Default::default()
    }
}

/// The file first, then the folder's own copy of what code wrote, the version last: a failure part-way leaves the old version in force.
fn write_out(folder: &Path, file: &Path, files: &Files, found: &Files, beside: Option<(&Path, &str)>) -> Result<(), String> {
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut made = None;
    let written = (|| {
        archive::write_files(files, &mut out)?;
        out.sync_all().map_err(|e| format!("{}: {e}", file.display()))?;
        if let Some((page, html)) = beside {
            fs::OpenOptions::new().write(true).create_new(true).open(page).and_then(|mut f| f.write_all(html.as_bytes()).and_then(|_| f.sync_all())).inspect_err(|e| {
                // One that was already there is somebody else's.
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    let _ = fs::remove_file(page);
                }
            }).map_err(|e| format!("{}: {e}", page.display()))?;
            made = Some(page);
        }
        let (last, first): (Files, Files) = files.clone().into_iter().filter(|(p, b)| found.get(p) != Some(b)).partition(|(p, _)| p == carry::MANIFEST);
        write_files(folder, &first)?;
        write_files(folder, &last)
    })();
    if written.is_err() {
        let _ = fs::remove_file(file);
        let _ = made.map(fs::remove_file);
    }
    written
}

// ── add ──────────────────────────────────────────────────────────────────────

/// Unpack bundle bytes (an `.xbundle` archive or a `.tar.gz` wrapping a signed bundle folder/file) into `Files`.
fn read_source_bytes(bytes: &[u8], scratch: &Path) -> Result<Files, String> {
    let limits = Limits { vector_files: 0, source_files: 0, ..Limits::STANDARD };
    let cap = limits.tree_bytes + 1024 * (limits.files as u64 + 16);
    if bytes.len() as u64 > cap {
        return Err("it is larger than any bundle may be".into());
    }
    let dir = scratch.join("unpacked");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let extract_err = match archive::extract(bytes, &dir, &limits) {
        Ok(unpacked) => {
            return unpacked.paths.into_iter().map(|p| fs::read(dir.join(&p)).map(|b| (p.clone(), b)).map_err(|e| format!("{p}: {e}"))).collect();
        }
        Err(e) => e,
    };
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Err(format!("it is not a bundle file, or it was damaged on the way ({extract_err})"));
    }
    // Fall back to safe `.tar.gz` extraction (e.g., a GitHub Release archive holding a signed bundle folder or `.xbundle`).
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::net_fetch::extract_tar_gz(bytes, &dir, cap, false).map_err(|e| format!("it is not a bundle file, or it was damaged on the way ({e})"))?;
    let mut found_dirs = Vec::new();
    let mut found_xbundles = Vec::new();
    for entry in walkdir::WalkDir::new(&dir).max_depth(2).sort_by_file_name().into_iter().flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name() == Some(std::ffi::OsStr::new(carry::SIG_JSON)) {
            if let Some(parent) = p.parent() {
                found_dirs.push(parent.to_path_buf());
            }
        }
        if p.is_file() && p.extension().is_some_and(|ext| ext == "xbundle") {
            found_xbundles.push(p.to_path_buf());
        }
    }
    if found_dirs.len() + found_xbundles.len() > 1 {
        return Err("the archive contains more than one bundle; send one bundle per archive".into());
    }
    if let Some(p) = found_xbundles.pop() {
        let inner = fs::read(&p).map_err(|e| e.to_string())?;
        let inner_dir = scratch.join("unpacked-inner");
        let _ = fs::remove_dir_all(&inner_dir);
        fs::create_dir_all(&inner_dir).map_err(|e| e.to_string())?;
        let unpacked = archive::extract(inner.as_slice(), &inner_dir, &limits).map_err(|e| format!("it is not a bundle file, or it was damaged on the way ({e})"))?;
        return unpacked.paths.into_iter().map(|rel| fs::read(inner_dir.join(&rel)).map(|b| (rel.clone(), b)).map_err(|e| format!("{rel}: {e}"))).collect();
    }
    match found_dirs.pop() {
        Some(folder) => read_source(&folder, scratch),
        None => Err("it is not a bundle file, and contains no signed bundle folder".into()),
    }
}

/// The bundle at `source`, a folder or an `.xbundle` file, in memory.
fn read_source(source: &Path, scratch: &Path) -> Result<Files, String> {
    if source.is_dir() {
        if !source.join(carry::SIG_JSON).is_file() {
            return Err("this folder is not a finished bundle: nobody has signed it".into());
        }
        let (files, programs) = read_folder(source)?;
        return match programs.first() {
            Some(p) => Err(format!("{p}: it is marked as a program (its execute bit is set), and a bundle carries none")),
            None => Ok(files),
        };
    }
    let limits = Limits { vector_files: 0, source_files: 0, ..Limits::STANDARD };
    // A header block and padding for each file.
    let cap = limits.tree_bytes + 1024 * (limits.files as u64 + 16);
    let mut bytes = Vec::new();
    fs::File::open(source).and_then(|f| f.take(cap + 1).read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    read_source_bytes(&bytes, scratch)
}

fn add(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    const REFUSED: &str = "this bundle was refused; nothing was added";
    const NEXT: &str = "ask whoever sent it to make the file again and to send you the new one; do not repair it yourself";
    let raw_arg = ctx.args[1].trim();
    let is_url = raw_arg.starts_with("https://") || raw_arg.starts_with("http://");
    let source = if is_url {
        if let Err(e) = crate::net_fetch::validate_https_url(raw_arg) {
            return fail(2, format!("{e}; nothing was added"), "pass an https:// URL without embedded credentials, or a local file/folder path");
        }
        None
    } else {
        match fs::canonicalize(raw_arg) {
            Ok(p) => Some(p),
            Err(e) => return fail(2, format!("{raw_arg}: {e}"), "give the path of the .xbundle file, folder, or https:// URL you were sent"),
        }
    };
    let display_source = match &source {
        Some(p) => p.display().to_string(),
        None => raw_arg.to_string(),
    };
    let command = match &source {
        Some(p) => format!("delphi bundle add {}", quoted(p)),
        None => format!("delphi bundle add {}", quoted(Path::new(raw_arg))),
    };
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let scratch = match Scratch::new(&lib.root) {
        Ok(s) => s,
        Err(e) => return fail(2, e, "check that you can write to the library folder"),
    };
    let files = match &source {
        Some(p) => match read_source(p, &scratch.dir) {
            Ok(f) => f,
            Err(e) => return refuse(REFUSED, &[e], NEXT),
        },
        None => {
            let limits = Limits { vector_files: 0, source_files: 0, ..Limits::STANDARD };
            let cap = (limits.tree_bytes + 1024 * (limits.files as u64 + 16)) as usize;
            let step = crate::wait::start("fetching bundle over HTTPS", None);
            let fetched = crate::net_fetch::get_bytes_with_progress(raw_arg, crate::net_fetch::ARCHIVE_TIMEOUT, cap, "bundle", &mut |done, total| step.bytes(done, total));
            match fetched.and_then(|bytes| read_source_bytes(&bytes, &scratch.dir)) {
                Ok(f) => f,
                Err(e) => return refuse(REFUSED, &[e], NEXT),
            }
        }
    };
    let problems = carry::problems(&files);
    if !problems.is_empty() {
        return refuse(REFUSED, &problems, NEXT);
    }
    let staged = scratch.dir.join("bundle");
    let b = match write_files(&staged, &files).and_then(|_| delphi_layers::open_bundle(&staged, &host)) {
        Ok(b) => b,
        Err(e) => return refuse(REFUSED, &[e], NEXT),
    };
    let m = &b.manifest;
    if let Some(req) = m.compat_delphi.as_deref() {
        let own = env!("CARGO_PKG_VERSION");
        match delphi_bundle::compat_matches(req, own) {
            Ok(true) => {}
            Ok(false) => {
                return refuse(
                    REFUSED,
                    &[format!("this bundle requires Delphi `{req}`, but this is Delphi {own}")],
                    "update Delphi (`delphi update`), or ask the sender for a compatible version",
                );
            }
            Err(e) => return refuse(REFUSED, &[e], NEXT),
        }
    }
    let version = number(&m.version);
    let pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    if let Some(why) = name_problem(&m.name) {
        return refuse(REFUSED, &[why], "ask whoever made it to give it another name");
    }
    let dir = format!("{}@{}", m.name, b.hash.trim_start_matches("blake3:").chars().take(8).collect::<String>());
    let bundles = lib.root.join(BUNDLES_DIR);
    let dest = bundles.join(&dir);
    let title = said(&m.title);

    // What is there now decides what is asked.
    let old = pins.bundles.iter().find(|p| p.name == m.name).cloned();
    if let Some(p) = old.as_ref().filter(|p| p.package != m.package) {
        return fail(1, format!("this is a {}, and you have a {} called `{}`; nothing was changed", word(m.package), word(p.package), m.name), format!("ask the sender to give theirs another name, or run `delphi bundle remove {}` first", m.name));
    }
    let have = old.as_ref().and_then(|p| accepted(&bundles, p, &host));
    let mut words = "yes";
    let head = match &old {
        None if m.package => format!("Add one person's findings: {title}, version {version}\nSent by {} (unproven: anyone can write any name here). Did you get this from them?\n{}", said(&m.publisher_name), contents(&files, true)),
        None => format!("Install {title}, version {version}\nMade by {} (unproven: anyone can write any name here). Did you get this from them?\n{}", said(&m.publisher_name), contents(&files, true)),
        Some(p) if p.hash == b.hash => {
            if have.is_some() {
                return Outcome { code: 0, verdict: format!("{title} version {version} is already installed; nothing was changed"), next: "run `delphi library search <words>` to find its pages".into(), ..Default::default() };
            }
            format!("Put back {title}, version {version}, as you accepted it before\nThe copy in your library was changed or is gone, so it is not used. Whatever was changed in it is lost.\n{}", contents(&files, true))
        }
        Some(p) => {
            let had = number(&p.version);
            let (then, now) = (order(&p.version), order(&m.version));
            if then == now {
                return fail(1, format!("this file says it is version {version} of {title}, but its contents are not those of the version {had} you have; nothing was changed"), format!("ask whoever sent it to run `delphi {} make` again, which gives it a new number, and to send you that file", word(m.package)));
            }
            if p.org != m.org {
                return fail(1, format!("another organisation's bundle called `{}` is installed; nothing was changed", m.name), format!("ask the sender to give theirs another name, or run `delphi bundle remove {}` first", m.name));
            }
            let mut head = if now < then {
                format!("Go back to an OLDER version of {title}: from version {had} to version {version}\nThis file is older than what you have. If you did not mean to go back, answer no.\n")
            } else {
                format!("Update {title} from version {had} to version {version}\n")
            };
            if p.publisher == b.signer {
                head.push_str(&format!("Made by {}, with the same key as version {had}.\n", said(&m.publisher_name)));
            } else {
                words = "new maker";
                let before = have.as_ref().map(|(_, maker)| format!(" Version {had} was made by {}.", said(maker))).unwrap_or_default();
                head.push_str(&format!(
                    "\nA DIFFERENT KEY made this file. It gives the name {} (unproven: anyone can write any name).{before}\nA key belongs to one computer, not to the organisation. A colleague's or a new computer explains this; so does someone who pretends to be them.\nBefore you go on, ask the person you got the last version from, by another route than this file came: by telephone, or face to face.\nKey of version {had}: {}\nKey of this file: {}\n",
                    said(&m.publisher_name),
                    p.publisher,
                    b.signer
                ));
            }
            match &have {
                Some((before, _)) => head.push_str(&changes(before, &files, ctx.all, &format!("{command} --all"))),
                None => head.push_str(&format!("\nThe copy you have was changed or is gone, so what is different cannot be shown. This is all of version {version}:\n{}", contents(&files, true))),
            }
            head
        }
    };
    let page = files.keys().map(String::as_str).find(|p| p.starts_with("knowledge/") && ![carry::AGREED, carry::INDEX].contains(p)).unwrap_or(carry::MANIFEST);
    let is_dir = source.as_ref().is_some_and(|p| p.is_dir());
    let read_first = match &source {
        Some(p) if p.is_dir() => format!("open the files in {}", p.display()),
        Some(p) => format!("tar -xOf {} {page}", quoted(p)),
        None => "download it to a local folder and inspect before re-running".to_string(),
    };
    let aged = if m.review_by < delphi_bundle::today() { "It is over a year old: ask whether there is a newer one.\n" } else { "" };
    let key = if old.is_none() { format!("Signed with the key of one computer, which does not prove whose it is: {}\n", b.signer) } else { String::new() };
    let replaced = old.as_ref().filter(|p| p.dir != dir).map(|p| format!("To be deleted afterwards: {}\n", bundles.join(&p.dir).display())).unwrap_or_default();
    let relayed = crate::messaging::relay_shared(
        &format!("{} {title}, signed with {}", word(m.package), b.signer),
        if is_dir { "bundle folder" } else if is_url { "bundle URL" } else { "bundle file" },
    );
    // The sender's own word on its final check, below what comes first by rule: who sent it, and another key (LAYER-5, LAYER-9, ROLE-12).
    let unchecked = if m.unchecked > 0 { final_check::told(m.unchecked) + "\n" } else { String::new() };
    let tools_preview = if m.package {
        String::new()
    } else {
        crate::bundle_tool::preview_for_add(&files, have.as_ref().map(|(before, _)| before))
    };
    let preview = format!(
        "{relayed}\n{head}{}{}{}\n{unchecked}It is advice from others, not your own decisions, and it gives nothing permission to act. Delphi has not checked whether it is true.\n{aged}To read a page before you decide: {read_first}\n\nFrom: {}\nInto: {}\n{replaced}{key}",
        replaces_note(&files, host.core_dir.as_deref()),
        asked_tools(&files),
        tools_preview,
        display_source,
        dest.display()
    );
    let preview = escape(preview.as_bytes());
    let nothing = if old.is_none() { "nothing was added" } else { "nothing was changed" };
    if let Err(e) = approval.approve_as(&preview, words, &b.hash) {
        return unanswered(preview, words, &e, nothing, &command);
    }
    // For local paths, re-read to detect mid-prompt changes; for HTTPS URLs, install the exact previewed in-memory bytes (no second fetch / TOCTOU).
    if let Some(p) = &source {
        if read_source(p, &scratch.dir).as_ref() != Ok(&files) {
            return fail(1, format!("the bundle changed while you were reading; {nothing}"), format!("run `{command}` again and read the new list"));
        }
    }
    let retry = || format!("check that you can write to the library folder, then run `{command}` again");
    if let Err(e) = crate::library_ignore::ensure(&lib.root) {
        return fail(2, format!("{e}; {nothing}"), retry());
    }

    // Copied and checked in the cache, then moved into its place whole; whatever was in that place waits in the cache until the pin holds.
    // Stopped before the pin is written, the old version is the one in use; stopped after it, the new one is.
    let had_bundles = bundles.exists();
    let (arriving, aside) = (scratch.dir.join("arriving"), scratch.dir.join("aside"));
    let undo = || {
        let _ = fs::rename(&dest, scratch.dir.join("undone"));
        if fs::symlink_metadata(&aside).is_ok() {
            let _ = fs::rename(&aside, &dest);
        }
        if !had_bundles {
            let _ = fs::remove_dir(&bundles);
        }
    };
    let io = |e: std::io::Error| e.to_string();
    let arrived = write_files(&arriving, &files).and_then(|_| {
        let copy = delphi_layers::open_bundle(&arriving, &host)?;
        if copy.hash != b.hash || copy.signer != b.signer {
            return Err("the copy is not what you were shown".into());
        }
        fs::create_dir_all(&bundles).map_err(io)?;
        if fs::symlink_metadata(&dest).is_ok() {
            fs::rename(&dest, &aside).map_err(io)?;
        }
        fs::rename(&arriving, &dest).map_err(|e| {
            undo();
            io(e)
        })
    });
    if let Err(e) = arrived {
        return fail(2, format!("{e}; {nothing}"), retry());
    }
    // Read again: the person may have taken a while, and another command may have finished.
    let mut others = 0;
    let mut rewritten = Vec::new();
    let pinned = load_pins(&lib.root).and_then(|mut pins| {
        if pins.bundles.iter().find(|p| p.name == m.name) != old.as_ref() {
            return Err(Box::new(fail(1, format!("another command changed {title} while you were reading; this one changed nothing"), format!("run `{command}` again"))));
        }
        // Rewrite old team-id `off` entries while their meaning is still clear, before a bundle of that name is added (LAYER-4).
        rewritten = pins.rewrite_team_off();
        pins.bundles.retain(|p| p.name != m.name);
        let source_pin = if is_url { Some(raw_arg.to_string()) } else { None };
        pins.bundles.push(BundlePin { dir: dir.clone(), org: m.org.clone(), name: m.name.clone(), publisher: b.signer.clone(), version: m.version.clone(), hash: b.hash.clone(), package: m.package, source: source_pin });
        others = pins.organisations().filter(|p| p.name != m.name).count();
        pins.store(&lib.root).map_err(|e| Box::new(fail(2, format!("{e}; {nothing}"), retry())))
    });
    if let Err(out) = pinned {
        undo();
        return *out;
    }
    let left = old.as_ref().filter(|p| p.dir != dir).and_then(|p| delete(&bundles.join(&p.dir), &scratch.dir).err());
    let done = match &old {
        Some(p) if p.hash != b.hash => format!("{title} went from version {} to version {version}", number(&p.version)),
        Some(_) => format!("{title} version {version} is back as you accepted it"),
        None => format!("{title} is installed"),
    };
    // A bundle that applied everywhere no longer does once there is a second.
    let which = if others > 0 && old.is_none() && !m.package { format!("You now have {} organisation bundles, so each project says which one it is for: run `delphi project start --organisation {}` in a project's folder. Where none is named, no organisation's decisions, skills or specialists are used.\n", others + 1, m.name) } else { String::new() };
    let note = crate::share::off_rewritten(&rewritten);
    Outcome {
        text: format!("{done}, in {}\n{which}{note}{}", dest.display(), left.map(|e| format!("The old version is no longer used, but could not be deleted ({e}). To delete it: delphi bundle remove {}\n", old.as_ref().map_or("", |p| &p.dir))).unwrap_or_default()),
        verdict: format!("{done}; its pages can be searched"),
        next: "run `delphi library search <words from a page>`".into(),
        data: json!({"org": m.org, "name": m.name, "version": version, "from": old.as_ref().map(|p| number(&p.version)), "publisher": b.signer, "relay": relayed, "hash": b.hash, "dir": dir}),
        ..Default::default()
    }
}

fn load_pins(library: &Path) -> Result<Pins, Box<Outcome>> {
    Pins::load(library).map_err(|e| Box::new(fail(2, format!("{e}; nothing was changed"), format!("correct {}", delphi_layers::pins_path(library).display()))))
}

/// A version as numbers, so that 10 is newer than 9.
fn order(version: &str) -> Vec<u64> {
    version.split(['-', '+']).next().unwrap_or("").split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// Whether a switch in the pins file, `<bundle>:<name>`, is about this bundle.
fn belongs(switch: &str, bundle: &str) -> bool {
    switch.split(':').next() == Some(bundle)
}

/// The files of an installed bundle and its maker's name, when they are still what was accepted.
fn accepted(bundles: &Path, pin: &BundlePin, host: &LayerHost) -> Option<(Files, String)> {
    let dir = bundles.join(&pin.dir);
    let b = delphi_layers::open_bundle(&dir, host).ok().filter(|b| b.hash == pin.hash && b.signer == pin.publisher)?;
    Some((read_folder(&dir).ok()?.0, b.manifest.publisher_name))
}

/// Out of its place in one step, then deleted. A link is moved, never followed.
fn delete(dir: &Path, scratch: &Path) -> Result<(), String> {
    fs::rename(dir, scratch.join(format!("deleted-{}", dir.file_name().unwrap_or_default().to_string_lossy()))).or_else(|_| fs::remove_dir_all(dir)).map_err(|e| e.to_string())
}

// ── remove ───────────────────────────────────────────────────────────────────

/// What a removal takes: a bundle in use, or a folder no pin names.
struct Going {
    dir: String,
    pin: Option<BundlePin>,
}

fn going(bundles: &Path, pins: &Pins, name: &str) -> Vec<Going> {
    let named = |dir: &str| dir == name || dir.split_once('@').is_some_and(|(n, _)| n == name);
    let mut out: Vec<Going> = pins.bundles.iter().filter(|p| p.name == name || p.dir == name).map(|p| Going { dir: p.dir.clone(), pin: Some(p.clone()) }).collect();
    let mut loose: Vec<String> = fs::read_dir(bundles).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    loose.retain(|d| named(d) && delphi_layers::is_bundle_dir(d) && !pins.bundles.iter().any(|p| p.dir == *d));
    loose.sort();
    out.extend(loose.into_iter().map(|dir| Going { dir, pin: None }));
    out
}

/// Every name in a folder that is not what was accepted: what somebody put there goes too, and must be seen.
fn names(dir: &Path) -> String {
    const SHOWN: usize = 40;
    let mut all: Vec<String> = walkdir::WalkDir::new(dir).min_depth(1).into_iter().flatten().filter(|e| !e.file_type().is_dir()).map(|e| e.path().strip_prefix(dir).unwrap_or(e.path()).display().to_string()).collect();
    all.sort();
    let more = if all.len() > SHOWN { format!("  - and {} more, in {}\n", all.len() - SHOWN, dir.display()) } else { String::new() };
    format!("Files in it ({}):\n{}{more}", all.len(), all.iter().take(SHOWN).map(|p| format!("  - {}\n", p.replace('\n', " "))).collect::<String>())
}

fn farewell(bundles: &Path, going: &[Going], host: &LayerHost) -> String {
    let mut out = String::new();
    for g in going {
        let dir = bundles.join(&g.dir);
        out.push_str(&match &g.pin {
            Some(p) => match accepted(bundles, p, host) {
                Some((files, maker)) => format!("Remove \"{}\", version {}, made by {}\n{}", p.name, number(&p.version), said(&maker), contents(&files, false)),
                None if !dir.exists() => format!("Remove \"{}\", version {}. Its folder is already gone.\n", p.name, number(&p.version)),
                None => format!("Remove \"{}\", version {}. It is not what you accepted, so it was not in use; what was changed in it is deleted too.\n{}", p.name, number(&p.version), names(&dir)),
            },
            None => format!("Delete `{}`: you never accepted it, or an install or update stopped part-way. It is not in use.\n{}", g.dir, names(&dir)),
        });
        out.push_str(&format!("\nTo be deleted: {}\n\n", dir.display()));
    }
    out.push_str("Your own pages, decisions and findings stay. To have a bundle back later, add its file again.\n");
    escape(out.as_bytes())
}

fn remove(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    let name = ctx.args[1].as_str();
    let list = "run `delphi settings show` to see the names";
    // Before any path is made from it.
    if !delphi_layers::is_bundle_dir(name) {
        return fail(2, "that is not the name of a bundle; nothing was removed", list);
    }
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let host = match host(ctx) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "pass `--release-dir <dir>`"),
    };
    let pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let bundles = lib.root.join(BUNDLES_DIR);
    let gone = going(&bundles, &pins, name);
    if gone.is_empty() {
        return fail(1, format!("no bundle called `{name}` is installed; nothing was removed"), list);
    }
    let command = format!("delphi bundle remove {name}");
    let preview = farewell(&bundles, &gone, &host);
    if let Err(e) = approval.approve_as(&preview, "yes", "") {
        return unanswered(preview, "yes", &e, "nothing was removed", &command);
    }
    let mut pins = match load_pins(&lib.root) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    if farewell(&bundles, &going(&bundles, &pins, name), &host) != preview {
        return fail(1, "it changed while you were reading; nothing was removed", format!("run `{command}` again and read the new list"));
    }
    let retry = format!("check that you can write to the library folder, then run `{command}` again");
    let scratch = match Scratch::new(&lib.root) {
        Ok(s) => s,
        Err(e) => return fail(2, format!("{e}; nothing was removed"), retry),
    };
    // The pin first: stopped after it, what is left of the folder is not used, and the same command finishes.
    let unpinned: Vec<&BundlePin> = gone.iter().filter_map(|g| g.pin.as_ref()).collect();
    let mut rewritten = Vec::new();
    if !unpinned.is_empty() {
        // Rewrite old team-id `off` entries before changing the bundle list, so a bundle's own switch is not mistaken for the team's.
        rewritten = pins.rewrite_team_off();
        pins.bundles.retain(|p| !unpinned.contains(&p));
        // A switch set for this one must not pass to the next of the same name.
        let left: Vec<String> = pins.bundles.iter().map(|p| p.name.clone()).collect();
        let ends = |n: &String| unpinned.iter().any(|p| belongs(n, &p.name) && !left.contains(&p.name));
        pins.off.retain(|n| !ends(n));
        // Drop all tool opt-in pins for removed bundles in the same write as removing the bundle pin (LAYER-9).
        for p in &unpinned {
            if !left.contains(&p.name) {
                pins.drop_bundle_tools(&p.name);
            }
        }
        if let Err(e) = pins.store(&lib.root) {
            return fail(2, format!("{e}; nothing was removed"), retry);
        }
    }
    for g in &gone {
        let dir = bundles.join(&g.dir);
        if let Err(e) = if fs::symlink_metadata(&dir).is_ok() { delete(&dir, &scratch.dir) } else { Ok(()) } {
            return fail(2, format!("`{name}` is no longer used, but {} could not be deleted ({e})", dir.display()), retry);
        }
    }
    let _ = fs::remove_dir(&bundles);
    Outcome {
        text: crate::share::off_rewritten(&rewritten),
        verdict: format!("`{name}` is removed; your own records are as they were"),
        next: "run `delphi settings show` to see what is left".into(),
        data: json!({"removed": gone.iter().map(|g| &g.dir).collect::<Vec<_>>()}),
        ..Default::default()
    }
}
