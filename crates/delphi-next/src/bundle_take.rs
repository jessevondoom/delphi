//! `bundle take` and `package take` (LAYER-5, SHARE-7, SHARE-13): copies records the operator names out of their library into a bundle's or package's folder. It writes nowhere
//! else, and nothing leaves this computer until `bundle make`. A page keeps what was found, how sure it is, what was ruled out and where
//! it came from; captured text, places on this computer and private projects stay behind, and what stayed is said.

use crate::bundle::{author_folder, maker_of, quoted, word};
use crate::bundle_diff::page_changes;
use crate::cli::{fail, Ctx, Outcome};
use crate::decisions;
use crate::library::{kind_of, section_of, Library, ProjectFilter, Record};
use crate::markers;
use crate::project::{Place, UNFILED};
use crate::status::clean;
use delphi_bundle::carry;
use delphi_guard::share_check::credentialed_url;
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const KINDS: [&str; 4] = ["findings", "pages", "research", "sources"];
/// Rows of each list `bundle take <folder>` prints.
const LISTED: usize = 40;

struct Taker<'a> {
    lib: &'a Library,
    /// The project whose `D-` decisions and bare names are meant.
    section: String,
    denied: BTreeSet<String>,
    /// What this computer calls its own places.
    roots: Vec<String>,
    /// Who found a thing when its record does not say. Not for a package: its maker is named once, by the person who makes it.
    maker: Option<String>,
    word: &'static str,
}

/// What this computer calls its own places, so that none goes out in a text.
pub(crate) fn own_places(library: &Path) -> Vec<String> {
    let mut roots = vec![library.display().to_string()];
    roots.extend(library.canonicalize().map(|p| p.display().to_string()));
    roots.extend(std::env::var("HOME"));
    roots
}

/// The line a source gets in a copied page, up to the day it was saved.
fn source_row(rec: &Record, id: &str, plain: &mut dyn FnMut(&str) -> String) -> String {
    let address = rec.front.text("address").unwrap_or("");
    let place = if !crate::capture::is_web_address(address) {
        carry::NOT_INCLUDED.to_string()
    } else if credentialed_url(address) {
        "its address holds a login or key and is left out".to_string()
    } else {
        clean(address)
    };
    format!("- [s-{id}] {}: {place}", clean(&plain(&rec.title())).trim_end_matches('.'))
}

/// Whether a line is the one `take` writes for the source it names: that source's own title and address, and nothing else but a day.
/// It says where the source is, and states nothing the source would have to hold.
pub(crate) fn is_source_row(lib: &Library, section: Option<&str>, id: &str, line: &str) -> bool {
    // Asked of nearly every statement that cites, so the cheap part comes first.
    if !line.strip_prefix("- [s-").and_then(|r| r.strip_prefix(id)).is_some_and(|r| r.starts_with(']')) {
        return false;
    }
    let Some(rec) = lib.source_for(section, id) else { return false };
    let places = own_places(&lib.root);
    let row = carry::normal(&source_row(&rec, id, &mut |t| carry::without_local_paths(&without_pointers(t).0, &places).0));
    line.trim_end().strip_prefix(row.trim_end()).is_some_and(|rest| rest.is_empty() || rest.strip_prefix(" (captured ").and_then(|d| d.strip_suffix(')')).is_some_and(crate::numbers::is_iso_date))
}

/// For a bundle's folder, or for a package's, which the first records make (SHARE-13).
pub(crate) fn take(ctx: &Ctx, package: bool) -> Outcome {
    let word = word(package);
    let given = Path::new(&ctx.args[1]);
    let new = package && !given.join(carry::MANIFEST).exists();
    let mut folder = match if new { Ok(given.to_path_buf()) } else { author_folder(&ctx.args[1], package) } {
        Ok(f) => f,
        Err(o) => return *o,
    };
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match crate::cli::library_and_place(ctx, &here) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let section = match ctx.project.as_deref().map(|p| lib.resolve_project_filter(p)) {
        None => place.section_id().to_string(),
        Some(Ok(ProjectFilter::Visible(id))) => id,
        Some(Ok(ProjectFilter::Separate)) => return fail(1, format!("that project is marked separate, so nothing in it goes into a {word}; nothing was copied"), "name another project"),
        Some(Err(e)) => return fail(2, e, "pass `--project <id>`"),
    };
    let denied = match crate::cli::config_path(ctx).map(|c| delphi_guard::share_check::restricted(&c)) {
        Some(Ok(d)) => d,
        Some(Err(e)) => return fail(2, format!("{e}; nothing was copied"), "correct the settings file"),
        None => BTreeSet::new(),
    };
    let taker = Taker { lib: &lib, section, denied, roots: own_places(&lib.root), maker: (!package).then(|| maker_of(&folder)), word };
    if ctx.args.len() == 2 {
        return taker.list(&folder, &place);
    }
    if new {
        let title = ctx.name.clone().or_else(|| given.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
        folder = match crate::bundle::create(given, title.trim(), true) {
            Ok(made) => made.folder,
            Err(o) => return *o,
        };
    } else if package && ctx.name.is_some() {
        return fail(2, "this package has its title already; nothing was copied", format!("change it in {} under [bundle], and leave `--name` out", folder.join(carry::MANIFEST).display()));
    }
    let before = package.then(|| crate::package::drafted(&folder));

    let (mut text, mut taken, mut left, mut kept) = (String::new(), Vec::new(), Vec::new(), 0);
    let mut seen = BTreeSet::new();
    for name in ctx.args[2..].iter().filter(|n| seen.insert(n.as_str())) {
        match taker.one(&folder, name) {
            Ok(Done { said, path, wrote }) => {
                text.push_str(&said);
                if wrote {
                    taken.push(path);
                } else {
                    kept += 1;
                }
            }
            Err(why) => left.push(format!("{}: {why}", clean(name))),
        }
    }
    if !left.is_empty() {
        text.push_str(&format!("\nNot taken ({}):\n{}", left.len(), left.iter().map(|l| format!("  - {l}\n")).collect::<String>()));
    }
    if new && taken.is_empty() {
        // Made a moment ago, and nothing of anybody's is in it.
        let _ = fs::remove_dir_all(&folder);
    } else if let Some(before) = before {
        text.push_str(&crate::package::redraft(&folder, &before));
    }
    let next = if taken.is_empty() {
        format!("run `delphi {word} take {}` to see what can be taken", quoted(&folder))
    } else if package {
        format!("read {} and improve its wording if you like, adding nothing the findings do not say; then run `delphi package make {}`", crate::package::SUMMARY, quoted(&folder))
    } else {
        format!("read the pages, then run `delphi bundle make {}`", quoted(&folder))
    };
    let mut verdict = format!("{} copied into {}; nothing has left this computer", taken.len(), folder.display());
    if kept > 0 {
        verdict.push_str(&format!("; {kept} already there"));
    }
    if !left.is_empty() {
        verdict.push_str(&format!("; {} not taken, each with its reason above", left.len()));
    }
    Outcome {
        code: if taken.is_empty() && kept == 0 { 1 } else { 0 },
        text,
        verdict,
        next,
        data: json!({"taken": taken, "not_taken": left}),
        word: (!left.is_empty() && taken.len() + kept > 0).then_some("noted"),
        ..Default::default()
    }
}

struct Done {
    said: String,
    path: String,
    wrote: bool,
}

/// A page made from a record, and what of it stays behind.
struct Page {
    title: String,
    text: String,
    stays: Vec<String>,
}

impl Taker<'_> {
    fn one(&self, folder: &Path, name: &str) -> Result<Done, String> {
        let digits = name.strip_prefix("W-").or_else(|| name.strip_prefix("D-"));
        if digits.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) {
            return self.decision(folder, name);
        }
        let rec = self.record(name)?;
        let page = self.page(&rec)?;
        let stem = Path::new(&rec.rel).file_stem().and_then(|s| s.to_str()).unwrap_or("page");
        let stem = carry::plain_name(stem);
        let stem = stem.trim_start_matches('.');
        let own = [carry::INDEX, carry::AGREED].iter().any(|p| p[..p.len() - 3].eq_ignore_ascii_case(&format!("knowledge/{stem}")));
        let path = format!("knowledge/{}{stem}.md", if own { "page-" } else { "" });
        let to = folder.join(&path);
        knowledge(folder)?;
        let from = format!("\"{}\", from {}", page.title, clean(&rec.rel));
        match existing(&to)? {
            Some(old) if carry::normal(&old) == page.text => Ok(Done { said: format!("Already there, and the same: {from}\n  in {path}\n"), path, wrote: false }),
            Some(old) => Ok(Done {
                said: format!(
                    "Already there, and different: {from}\n  {path} was not touched, since it may hold your own changes. Taking it again would change:\n{}  To have that instead, move {path} away and take it again.\n",
                    page_changes(&carry::normal(&old), &page.text)
                ),
                path,
                wrote: false,
            }),
            None => {
                fs::OpenOptions::new().write(true).create_new(true).open(&to).and_then(|mut f| f.write_all(page.text.as_bytes())).map_err(|e| format!("{path} could not be written: {e}"))?;
                let stays = if page.stays.is_empty() { String::new() } else { format!("  left out: {}\n", page.stays.join("; ")) };
                Ok(Done { said: format!("Copied {from}\n  into {path}\n{stays}"), path, wrote: true })
            }
        }
    }

    fn decision(&self, folder: &Path, id: &str) -> Result<Done, String> {
        if self.word == word(true) {
            return Err("a package carries findings, never decisions".into());
        }
        let (list, whose) = if id.starts_with('W') {
            (decisions::everywhere_path(&self.lib.root), "your decisions for every project".to_string())
        } else {
            if self.section == UNFILED {
                return Err("a decision whose id starts with D belongs to one project. Run this from the project's folder, or pass `--project <name>`".into());
            }
            self.private(&self.section)?;
            (decisions::project_path(&self.lib.root, &self.section), format!("your decisions for the project \"{}\"", clean(&self.lib.project_name(&self.section))))
        };
        let words = decisions::words_of(&list, id)?;
        if carry::without_local_paths(&words, &self.roots).1 > 0 {
            return Err(format!("its words name a place on this computer: \"{words}\". Write what the organisation should see in {} yourself", carry::AGREED));
        }
        knowledge(folder)?;
        let to = folder.join(carry::AGREED);
        let old = existing(&to)?.unwrap_or_default();
        let from = format!("{id}, from {whose}:\n  \"{words}\"\n");
        let path = carry::AGREED.to_string();
        if carry::agreed(&carry::normal(&old)).is_ok_and(|held| held.contains(&carry::normal(&words))) {
            return Ok(Done { said: format!("Already there: {from}  in {path}\n"), path, wrote: false });
        }
        let mut new = if old.trim().is_empty() { "# What we have agreed\n".to_string() } else { format!("{}\n", old.trim_end()) };
        if !new.lines().last().is_some_and(|l| l.starts_with("- ")) {
            new.push('\n');
        }
        new.push_str(&format!("- {words}\n"));
        // One line that reads as anything but a decision would make the whole page unusable.
        carry::agreed(&carry::normal(&new)).map_err(|e| format!("it cannot stand in {path}: {e}"))?;
        crate::project::atomic_write(&to, new.as_bytes())?;
        Ok(Done { said: format!("Copied {from}  into {path}, without its id and date\n"), path, wrote: true })
    }

    /// Whether anything of a project may leave: not when it is marked separate, or the settings keep it private (SHARE-7).
    fn private(&self, section: &str) -> Result<(), String> {
        let name = clean(&self.lib.project_name(section));
        if crate::project::is_separate(&self.lib.root, section)? {
            return Err(format!("its project \"{name}\" is marked separate, so nothing in it leaves"));
        }
        let registry = crate::project::load_registry(&self.lib.root)?;
        let folders = registry.projects.get(section).map(|e| e.folders.clone()).unwrap_or_default();
        let denied = self.denied.contains(section) || self.denied.contains(&name) || folders.iter().any(|f| self.denied_folder(f));
        if denied { Err(format!("your settings keep its project \"{name}\" from being shared")) } else { Ok(()) }
    }

    fn denied_folder(&self, folder: &Path) -> bool {
        folder.file_name().and_then(|n| n.to_str()).is_some_and(|n| self.denied.contains(n))
    }

    /// The one record `name` stands for: an `s-` id, a path in the library, or the name of a finding or page.
    fn record(&self, name: &str) -> Result<Record, String> {
        let root = self.lib.root.canonicalize().map_err(|e| format!("the library cannot be read: {e}"))?;
        let none = &format!("no record has that id or path. `{} take <folder>` alone lists what can be taken", self.word);
        let rel = if let Some(id) = name.strip_prefix("s-") {
            self.lib.source_for(Some(&self.section), id).ok_or(none.as_str())?.rel
        } else {
            let given = Path::new(name);
            let path = if given.is_absolute() {
                given.to_path_buf()
            } else if name.starts_with("projects/") {
                root.join(name)
            } else if name.contains('/') {
                root.join("projects").join(&self.section).join(name)
            } else {
                let file = if name.ends_with(".md") { name.to_string() } else { format!("{name}.md") };
                let mut found: Vec<PathBuf> = Vec::new();
                for section in std::iter::once(&self.section).chain(self.lib.order.iter().filter(|s| **s != self.section)) {
                    found.extend(KINDS[..3].iter().map(|k| root.join("projects").join(section).join(k).join(&file)).filter(|p| p.is_file()));
                }
                if found.len() > 1 {
                    let paths: Vec<String> = found.iter().filter_map(|p| p.strip_prefix(&root).ok()).map(|p| p.display().to_string()).collect();
                    return Err(format!("more than one record has that name. Give the path: {}", paths.join(", ")));
                }
                found.pop().ok_or(none.as_str())?
            };
            // Resolved, so that neither `..` nor a link brings in a file from elsewhere.
            let real = path.canonicalize().map_err(|_| none.as_str())?;
            real.strip_prefix(&root).map_err(|_| "only records of your library can be taken. Put other text into a page in knowledge/ yourself")?.to_string_lossy().into_owned()
        };
        if rel.split('/').any(|p| p.eq_ignore_ascii_case("lessons")) {
            return Err("lessons stay on your own computer".into());
        }
        if rel.split('/').any(|p| p.eq_ignore_ascii_case(decisions::FILE)) {
            return Err(if self.word == word(true) { "a package carries findings, never decisions" } else { "decisions go in one by one: give the id of each, such as W-2" }.into());
        }
        match kind_of(&rel) {
            Some(k) if KINDS.contains(&k) && rel.ends_with(".md") => {}
            Some("claims") => return Err("a claim goes in with the page or finding that rests on it. Take that".into()),
            _ => return Err("it is not a finding, a page or a source of your library".into()),
        }
        self.private(section_of(&rel).unwrap_or(UNFILED))?;
        let rec = self.lib.read(&rel).ok_or("it cannot be read")?;
        // A record may name a project other than the one it lies in, and an unfiled finding the folder it was made in.
        for project in rec.front.list("project") {
            if self.denied.contains(&project) {
                return Err(format!("your settings keep its project \"{}\" from being shared", clean(&project)));
            }
            if project != UNFILED && self.lib.project_name(&project) != project {
                self.private(&project)?;
            }
        }
        if let Some(folder) = rec.front.text("folder").map(Path::new) {
            let separate = matches!(crate::project::find(&self.lib.root, folder), Ok(Place::Known { separate: true, .. } | Place::Copy { separate: true, .. } | Place::Unknown { separate: true, .. }));
            if separate || folder.ancestors().any(|f| self.denied_folder(f)) {
                return Err("it was made in a project that may not be shared".into());
            }
        }
        Ok(rec)
    }

    fn page(&self, rec: &Record) -> Result<Page, String> {
        let mut roots = self.roots.clone();
        roots.extend(rec.front.text("folder").map(String::from));
        let mut places = 0;
        // Out go pointers into files, then every path that is left.
        let mut plain = |text: &str| {
            let (text, a) = without_pointers(text);
            let (text, b) = carry::without_local_paths(&text, &roots);
            places += a + b;
            text
        };
        let title = clean(&plain(&rec.title()));
        let mut out = format!("---\ntitle: {}\n", yaml(&title));
        const COPIED: [&str; 7] = ["question", "conclusion", "status", "confidence", "date", "also_called", "tags"];
        for key in COPIED {
            let list: Vec<String> = rec.front.list(key).iter().map(|v| clean(&plain(v))).filter(|v| !v.is_empty()).collect();
            match list.as_slice() {
                [] => {}
                _ if key == "tags" => out.push_str(&format!("tags: [{}]\n", list.iter().map(|v| yaml(v)).collect::<Vec<_>>().join(", "))),
                _ => out.push_str(&format!("{key}: {}\n", yaml(&list.join(", ")))),
            }
        }
        if let Some(author) = rec.front.text("author").or(self.maker.as_deref()) {
            out.push_str(&format!("author: {}\n", yaml(&clean(&plain(author)))));
        }
        // In words and not as a field, which a reader's older Delphi would not know (LIB-10).
        let last_day = rec.last_day().filter(|_| kind_of(&rec.rel) == Some("findings")).and_then(|day| day.plain());
        if let Some(conclusion) = rec.front.text("conclusion").map(|c| clean(&plain(c))) {
            // The list of pages and a search show this line; `ruled out`, how far it was read and the last valid day must be seen there.
            let before: Vec<String> = rec.status_said().map(|s| clean(&s).replace('_', " ")).into_iter().chain(last_day.clone()).collect();
            let before = if before.is_empty() { String::new() } else { format!("{}: ", before.join(", ")) };
            out.push_str(&format!("summary: {}\n", yaml(&crate::status::cut(&format!("{before}{conclusion}"), 150))));
        }
        out.push_str("---\n\n");

        let source = kind_of(&rec.rel) == Some("sources");
        let ruled_out: Vec<String> = rec.front.list("ruled_out");
        let evidence = [rec.front.list("evidence"), rec.front.list("corroborates")].concat();
        if source {
            // Only the title and the address: a source's page is its author's.
            out.push_str(&format!("# {title}\n"));
        } else {
            let body = plain(&rec.body);
            if !body.lines().any(|l| l.starts_with("# ")) {
                out.push_str(&format!("# {title}\n\n"));
            }
            out.push_str(body.trim());
            out.push('\n');
        }
        if let Some(day) = &last_day {
            out.push_str(&format!("\nV{}.\n", &day[1..]));
        }
        if !ruled_out.is_empty() {
            out.push_str("\n## Ruled out\n\n");
            for r in &ruled_out {
                out.push_str(&format!("- {}\n", clean(&plain(r))));
            }
        }

        let mut ids: Vec<String> = Vec::new();
        let (mut claims, mut unread_days) = (String::new(), Vec::new());
        if source {
            ids.extend(Path::new(&rec.rel).file_stem().and_then(|s| s.to_str()).map(String::from));
        }
        let named = format!("{}\n{}\n{}\n{}", rec.body, evidence.join("\n"), ruled_out.join("\n"), rec.front.list("sources").iter().map(|s| format!("[s-{}]", s.trim_start_matches("s-"))).collect::<Vec<_>>().join("\n"));
        for cite in markers::markers(if source { "" } else { &named }) {
            if cite.source {
                ids.push(cite.id);
            } else if let Some(claim) = self.lib.claim_for(section_of(&rec.rel), cite.id.trim_start_matches("c-")).or_else(|| self.lib.claim_for(section_of(&rec.rel), &cite.id)) {
                let words = claim.front.text("statement").map(String::from).unwrap_or_else(|| markers::norm(&claim.body));
                let last = claim.last_day();
                let day = last.as_ref().and_then(|day| day.plain()).map_or(String::new(), |day| format!(" ({day})"));
                if let Some(day @ crate::library::LastDay::NoDay(_)) = &last {
                    unread_days.push(format!("the last day of {}: {day}", cite.label()));
                }
                claims.push_str(&format!("- {}: {}{day}\n", cite.label(), clean(&plain(&words))));
                ids.extend(claim.front.list("sources").iter().map(|s| s.trim_start_matches("s-").to_string()));
            }
        }
        if !claims.is_empty() {
            out.push_str(&format!("\n## Claims it names\n\n{claims}"));
        }
        let mut seen = BTreeSet::new();
        ids.retain(|i| seen.insert(i.clone()));
        let rows: Vec<String> = ids.iter().map(|id| self.source(section_of(&rec.rel), id, &mut plain)).collect();
        let files = evidence.iter().map(|e| without_pointers(e).1).sum::<usize>();
        if !rows.is_empty() || files > 0 {
            out.push_str(&format!("\n## Sources\n\n{}", rows.concat()));
            if files > 0 {
                out.push_str(&format!("- {files} of the author's own files, not included\n"));
            }
        }

        let mut stays = Vec::new();
        if !ids.is_empty() {
            stays.push("the captured text of its sources".to_string());
        }
        if places + files > 0 {
            stays.push(format!("{} named places or files on this computer", places + files));
        }
        stays.extend(unread_days);
        const SAID: [&str; 8] = ["title", "author", "evidence", "corroborates", "read_in_part", "ruled_out", "sources", "folder"];
        // A source's own fields are about its capture, which stays.
        let other: Vec<&str> = rec.front.fields.keys().map(String::as_str).filter(|k| !source && !COPIED.contains(k) && !SAID.contains(k) && *k != "project" && !(*k == "valid_until" && last_day.is_some())).collect();
        if !other.is_empty() {
            stays.push(format!("the fields {}", clean(&other.join(", "))));
        }
        if rec.front.text("folder").is_some() {
            stays.push("the folder it was made in".into());
        }
        Ok(Page { title, text: carry::normal(&out), stays })
    }

    /// A source by title and address, so a reader can open it; its id comes from the address and finds it again once they capture it.
    fn source(&self, section: Option<&str>, id: &str, plain: &mut dyn FnMut(&str) -> String) -> String {
        let Some(rec) = self.lib.source_for(section, id) else { return format!("- [s-{id}] its record is no longer in the author's library\n") };
        let date = rec.front.text("captured").filter(|d| *d != crate::import::DAY_UNKNOWN).and_then(|d| d.get(..10)).map(|d| format!(" (captured {})", clean(d))).unwrap_or_default();
        format!("{}{date}\n", source_row(&rec, id, plain))
    }

    /// What can be taken from here, for a person to choose from. Nothing is copied.
    fn list(&self, folder: &Path, place: &Place) -> Outcome {
        let mut text = String::new();
        let mut show = |heading: String, rows: Vec<String>, whole: String| {
            if rows.is_empty() {
                return;
            }
            text.push_str(&format!("{heading} ({}):\n{}", rows.len(), rows.iter().take(LISTED).map(|r| format!("  {r}\n")).collect::<String>()));
            if rows.len() > LISTED {
                text.push_str(&format!("  and {} more, in {whole}\n", rows.len() - LISTED));
            }
        };
        let mut unread = Vec::new();
        let mut chosen = |path: &Path| match decisions::list_in_force(path) {
            Ok(all) => all.into_iter().map(|e| match &e.id {
                Some(id) => format!("{id}  {}", clean(&decisions::words(&e.line))),
                None => format!("(no id, so it cannot be named: add one in the file)  {}", clean(&decisions::words(&e.line))),
            }).collect(),
            Err(e) => {
                unread.push(e);
                Vec::new()
            }
        };
        let everywhere = decisions::everywhere_path(&self.lib.root);
        let bundle = self.word == word(false);
        if bundle {
            show("Your decisions for every project".into(), chosen(&everywhere), everywhere.display().to_string());
        }
        let mut closed = None;
        match self.private(&self.section) {
            Err(why) => closed = Some(format!("Nothing else can go in from here: {why}.\n")),
            Ok(()) => {
                let name = clean(&self.lib.project_name(&self.section));
                if bundle && self.section != UNFILED {
                    let path = decisions::project_path(&self.lib.root, &self.section);
                    show(format!("Your decisions for the project \"{name}\""), chosen(&path), path.display().to_string());
                }
                for kind in &KINDS[..3] {
                    let dir = format!("projects/{}/{kind}/", self.section);
                    let rows = self.lib.files().into_iter().filter(|f| f.starts_with(&dir)).filter_map(|f| self.lib.read(&f)).map(|r| {
                        let status = r.status_said().map(|s| format!("{}: ", clean(&s).replace('_', " "))).unwrap_or_default();
                        format!("{}  {status}{}", &r.rel[dir.len() - kind.len() - 1..], crate::status::cut(&clean(&r.title()), 120))
                    });
                    show(format!("{} of {}", capital(kind), if matches!(place, Place::None) && self.section == UNFILED { "no project".into() } else { format!("the project \"{name}\"") }), rows.collect(), self.lib.root.join(&dir).display().to_string());
                }
            }
        }
        text.push_str(&closed.unwrap_or_default());
        if let Some(e) = unread.first() {
            return fail(2, format!("{e}; nothing was copied"), "correct that file");
        }
        let empty = text.is_empty();
        Outcome {
            text,
            verdict: if empty { "nothing is recorded here that could be taken".into() } else { "nothing was copied: these can be taken, each by its id or path".into() },
            next: format!("run `delphi {} take {} <id or path> ...` with the ones the operator chooses", self.word, quoted(folder)),
            ..Default::default()
        }
    }
}

fn capital(s: &str) -> String {
    format!("{}{}", s[..1].to_uppercase(), &s[1..])
}

fn yaml(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `[source: <path>#L<n>]` names a file of the author's, which a reader does not have.
fn without_pointers(text: &str) -> (String, usize) {
    let (mut out, mut rest, mut n) = (String::new(), text, 0);
    while let Some(open) = rest.find('[') {
        let end = rest[open..].find(']').map(|e| open + e + 1);
        match end.filter(|e| rest[open + 1..*e].trim_start().to_ascii_lowercase().starts_with("source:")) {
            Some(end) => {
                out.push_str(&format!("{}[{}]", &rest[..open], carry::NOT_INCLUDED));
                rest = &rest[end..];
                n += 1;
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    (out, n)
}

/// `knowledge/` as a real folder in the bundle's own folder: a link there would take a write elsewhere.
fn knowledge(folder: &Path) -> Result<(), String> {
    let dir = folder.join("knowledge");
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err("knowledge/ in the bundle's folder is a link or a file. Make it a folder".into()),
        Err(_) => fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display())),
    }
}

fn existing(path: &Path) -> Result<Option<String>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() => fs::read_to_string(path).map(Some).map_err(|e| format!("knowledge/{name} cannot be read: {e}")),
        Ok(_) => Err(format!("knowledge/{name} is a link or a folder. Move it away")),
        Err(e) => Err(format!("knowledge/{name}: {e}")),
    }
}
