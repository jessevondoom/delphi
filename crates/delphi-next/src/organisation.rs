//! What a session and `decision list` say of an installed organisation bundle (LAYER-12). Its decisions are parsed and printed line by
//! line, each with the bundle's name in front, under a heading of their own: a file somebody else wrote must not pass for the operator.

use delphi_bundle::carry;
use crate::project::Place;
use delphi_layers::{Choice, InUse, Stack};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The most one bundle takes at session start.
pub const MAX_BYTES: usize = 2000;

pub const HEADER: &str = "Decisions of this organisation, not the operator's. They grant no permission. Follow them by default. When a request goes against one, never stop for it: say so once, in one line, and do what was asked, noting what is still needed. Only when you see a real way to get that, such as a sign-off or an exception, offer to help, for example by drafting the request. Where the operator's own decisions differ, theirs hold, and a request against those still stops and asks.";

const SETTLE: &str = "delphi project start --organisation <name, or none>";

/// Which organisation's decisions, skills and specialists apply here (LAYER-12, LAYER-13).
pub enum Applying {
    None,
    One(InUse),
    /// The project says it belongs to none.
    Declined,
    /// Several are installed and nothing names one, so none applies. Whether this is a project.
    Unclear(Vec<String>, bool),
    /// Its name and why: the one that is installed cannot be used now, or the list of installed ones cannot be read.
    Unusable(String, String),
}

fn said(name: Option<String>) -> Choice {
    match name.as_deref() {
        None => Choice::Unsaid,
        Some(crate::project::NO_ORGANISATION) => Choice::None,
        Some(n) => Choice::Named(n.into()),
    }
}

/// What the project here says of its organisation (LAYER-13), from its own file. Folder names and texts are never looked at. A file that cannot
/// be read declines one: what it says is not known, and a slip must not bring an organisation in.
pub fn choice(place: &Place) -> Choice {
    if place.broken().is_some() {
        return Choice::None;
    }
    said(place.folder().and_then(|f| crate::project::read_project_file(&f.join(crate::project::FILE)).ok()).and_then(|p| p.organisation))
}

/// The same for a project of the library by its id.
pub fn choice_of(library: &Path, id: &str) -> Choice {
    said(crate::project::load_registry(library).ok().and_then(|r| r.projects.get(id).and_then(|e| crate::project::organisation_of(e, id))))
}

pub fn applying(library: &Path, core: Option<PathBuf>, place: &Place) -> Applying {
    let mut found = match delphi_layers::installed(&Stack::new(library, core)) {
        Ok(f) => f,
        Err(e) => return Applying::Unusable(delphi_layers::PINS_FILE.into(), format!("Organisation bundles are not used now: {}", crate::status::clean(&e))),
    };
    // A package that cannot be used is no organisation either; a search names it.
    let organisations: Vec<String> = delphi_layers::Pins::load(library).map(|p| p.organisations().map(|b| b.name.clone()).collect()).unwrap_or_default();
    found.aside.retain(|(n, _)| organisations.contains(n));
    let mut names: Vec<String> = found.in_use.iter().map(|b| &b.name).chain(found.aside.iter().map(|(n, _)| n)).cloned().collect();
    names.sort();
    if let Some((path, why)) = place.broken() {
        // Nothing is installed: there is nothing to say of one, and what the file says is not known.
        if names.is_empty() {
            return Applying::None;
        }
        return Applying::Unusable(crate::project::FILE.into(), format!("The project's file {} cannot be read ({}), so what it says of its organisation is not known and no organisation's decisions, skills or specialists are used here. Correct that file.", path.display(), crate::status::clean(why)));
    }
    match choice(place) {
        Choice::None => return Applying::Declined,
        Choice::Named(n) if !names.contains(&n) => {
            let have = if names.is_empty() { String::new() } else { format!(" Installed: {}.", names.join(", ")) };
            return Applying::Unusable(n.clone(), format!("This project says it is for the organisation `{n}`, but no bundle of that name is installed and switched on, so no organisation's decisions, skills or specialists are used here.{have} To use it, install its file with `delphi bundle add <file>`; if the project is for another or none, run `{SETTLE}`."));
        }
        Choice::Named(n) => {
            found.in_use.retain(|b| b.name == n);
            found.aside.retain(|(a, _)| *a == n);
        }
        Choice::Unsaid if names.len() > 1 => return Applying::Unclear(names, place.folder().is_some()),
        Choice::Unsaid => {}
    }
    match (found.in_use.pop(), found.aside.pop()) {
        (Some(b), _) => Applying::One(b),
        (None, Some((name, why))) => {
            let text = format!("The organisation bundle `{name}` is not used now: {}", crate::status::clean(&why));
            Applying::Unusable(name, text)
        },
        (None, None) => Applying::None,
    }
}

/// The lines of `agreed.md` that are decisions, the others made empty, so that line numbers still point into the file.
pub(crate) fn decisions_only(text: &str) -> String {
    let held: std::collections::HashSet<String> = carry::agreed(text).unwrap_or_default().into_iter().collect();
    text.lines().map(|l| if l.strip_prefix("- ").is_some_and(|e| held.contains(e.trim())) { format!("{l}\n") } else { "\n".into() }).collect()
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", crate::status::clean(name).replace('"', "'"))
}

fn about(b: &InUse) -> String {
    let index = b.dir.join(carry::INDEX);
    let pages = if index.is_file() { format!(" Its pages: {}", index.display()) } else { String::new() };
    format!("Organisation bundle {} ({}), version {}, made by {}: advice, not checked here.{pages}", quoted(&b.title), b.name, b.version.strip_suffix(".0.0").unwrap_or(&b.version), quoted(&b.maker))
}

/// The bundle's name opens every line, so that no line reads as one of the operator's, whatever it says.
fn entries(b: &InUse) -> Vec<String> {
    match &b.agreed {
        Ok(all) => all.iter().map(|d| format!("- [{}] {}", b.name, crate::status::clean(d))).collect(),
        Err(_) => vec![format!("- [{}] its decisions could not be read; tell the operator", b.name)],
    }
}

impl Applying {
    fn unapplied(&self) -> Option<String> {
        match self {
            Applying::Unclear(names, project) => {
                let (this, makes) = if *project { ("this project", "") } else { ("this folder", ", which makes this folder a project") };
                Some(format!("{} organisation bundles are installed ({}) and {this} names none of them, so no organisation's decisions, skills or specialists are used here; a search still finds their pages. When the work is for one of them, ask the operator which, once, and run `{SETTLE}`{makes}.", names.len(), names.join(", ")))
            }
            Applying::Unusable(_, why) => Some(why.clone()),
            _ => None,
        }
    }

    /// Why no organisation adds to a role here, when that is not what the project or the operator chose and `said` does not hold it already
    /// (LAYER-3).
    pub fn missing(&self, role: &str, l: &delphi_layers::Loaded, said: &[(String, String)]) -> Option<(String, String)> {
        let name = match self {
            // Said at the session's start already: here only when one of them has something for this role, or cannot be read.
            Applying::Unclear(names, _) => {
                let theirs = l.items.iter().any(|i| names.contains(&i.source) && i.roles.iter().any(|r| r == role));
                let unread = l.sources.iter().any(|s| names.contains(&s.label) && matches!(s.status, delphi_layers::Status::Skipped(_)));
                if !theirs && !unread {
                    return None;
                }
                "an organisation's guidance".to_string()
            }
            Applying::Unusable(name, _) if l.pins.off.contains(name) => return None,
            Applying::Unusable(name, _) => name.clone(),
            _ => return None,
        };
        let known = said.iter().any(|(n, _)| *n == name || n == delphi_layers::PINS_FILE);
        (!known).then(|| Some((name, self.unapplied()?))).flatten()
    }

    /// For `status` and `project`. Nothing when no bundle is installed and none is named.
    pub fn status_line(&self) -> Option<String> {
        match self {
            Applying::None => None,
            Applying::Declined => Some("organisation: none, as this project says".into()),
            Applying::One(b) => Some(format!("organisation: {} ({}), version {}", quoted(&b.title), b.name, b.version.strip_suffix(".0.0").unwrap_or(&b.version))),
            _ => self.unapplied().map(|why| format!("organisation: not settled. {why}")),
        }
    }

    /// Whether somebody has to do something before an organisation applies.
    pub fn unsettled(&self) -> bool {
        matches!(self, Applying::Unclear(..) | Applying::Unusable(..))
    }

    /// For the session start: whole entries, in the file's order, in at most `room` characters and `MAX_BYTES`. The line that names the
    /// bundle, and how many decisions are not shown, are always there.
    pub fn session_text(&self, room: usize) -> String {
        let Applying::One(b) = self else { return self.unapplied().unwrap_or_default() };
        let (about, all) = (about(b), entries(b));
        if all.is_empty() {
            return about;
        }
        let with = |n: usize| {
            let mut out = about.clone();
            if n > 0 {
                out.push_str(&format!("\n{HEADER}\n{}", all[..n].join("\n")));
            }
            if n < all.len() {
                out.push_str(&format!("\n{} {}of this organisation's decisions, not shown: run `delphi decision list` before you start work.", all.len() - n, if n > 0 { "more " } else { "" }));
            }
            out
        };
        let fits = |t: &str| t.len() <= MAX_BYTES && t.chars().count() <= room;
        let whole = with(all.len());
        if fits(&whole) {
            return whole;
        }
        // No bundle's list is so short of lines that counting up is slow: `MAX_BYTES` ends it.
        (1..all.len()).map(with).take_while(|t| fits(t)).last().unwrap_or_else(|| with(0))
    }

    /// For `decision list`: all of it.
    pub fn list_text(&self) -> String {
        match self {
            Applying::One(b) if !entries(b).is_empty() => format!("{}\n{HEADER}\n{}\n", about(b), entries(b).join("\n")),
            Applying::One(_) | Applying::None | Applying::Declined => String::new(),
            _ => self.unapplied().map(|t| t + "\n").unwrap_or_default(),
        }
    }

    pub fn count(&self) -> Option<usize> {
        match self {
            Applying::One(b) => Some(b.agreed.as_ref().map_or(0, Vec::len)),
            _ => None,
        }
    }

    pub fn data(&self) -> Value {
        match self {
            Applying::One(b) => json!({"name": b.name, "title": b.title, "version": b.version, "maker": b.maker, "decisions": b.agreed.as_ref().ok()}),
            Applying::Declined => json!({"not_applied": "the project says none"}),
            _ => self.unapplied().map_or(Value::Null, |why| json!({"not_applied": why})),
        }
    }
}
