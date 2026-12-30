//! A research package (SHARE-13): one person's findings as two files made together, a page anyone can open and a bundle for another
//! library. The bundle is `bundle.rs`'s, held to knowledge pages; what is here is the summary for people, whose text is
//! `delphi_bundle::package`: a draft in the pages' own words, which the person may edit. No model runs.

use crate::bundle::{read_folder, text};
use crate::cli::{fail, Ctx, Outcome};
use crate::share::{Approval, AskPerson};
use crate::status::clean;
use delphi_bundle::carry;
pub(crate) use delphi_bundle::package::{closing, html, SUMMARY};
use delphi_bundle::package::{draft, missing};
use delphi_guard::share_check::Files;
use std::fs;
use std::path::Path;


pub fn command(ctx: &Ctx) -> Outcome {
    command_with(ctx, &mut AskPerson)
}

pub fn command_with(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    match (ctx.args.first().map(String::as_str), ctx.args.len()) {
        (Some("take"), 2..) => crate::bundle_take::take(ctx, true),
        (Some("make"), 2) => crate::bundle::make(ctx, approval, true),
        (Some("add" | "remove"), _) => fail(2, "a package is added and removed as a bundle is", format!("run `delphi bundle {}`", ctx.args.join(" "))),
        _ => fail(2, "usage: package take <folder> [<id or path>...] [--name \"<title>\"] | package make <folder>", "run `delphi help package`"),
    }
}

fn title_of(files: &Files) -> String {
    text(files, carry::MANIFEST).parse::<toml::Table>().ok().and_then(|t| t.get("bundle")?.get("title")?.as_str().map(String::from)).unwrap_or_default()
}

/// The summary code would write for the folder as it is.
pub(crate) fn drafted(folder: &Path) -> String {
    read_folder(folder).map(|(files, _)| draft(&title_of(&files), &files)).unwrap_or_default()
}

/// After records were copied in: a new draft, unless a person has worked on the old one. `before` is what code would have written then.
pub(crate) fn redraft(folder: &Path, before: &str) -> String {
    let (path, new) = (folder.join(SUMMARY), drafted(folder));
    let old = fs::read_to_string(&path).ok();
    if fs::symlink_metadata(&path).is_ok() && old.as_deref().map(carry::normal).as_deref() != Some(before) {
        return if new == before { String::new() } else { format!("\n{SUMMARY} was edited, so it was not touched. Add what is new to it, or delete it and `package make` drafts it again.\n") };
    }
    match crate::project::atomic_write(&path, new.as_bytes()) {
        Ok(()) => format!("\nThe summary for people, drafted from these findings: {}\n", path.display()),
        Err(e) => format!("\nThe summary could not be written ({e}). `package make` drafts it again.\n"),
    }
}

// ── what goes out ────────────────────────────────────────────────────────────

/// The summary that goes out: the person's draft, or a new one. Refused, with the line, when it or a page names a place on this computer.
pub(crate) fn words(edited: Option<&[u8]>, title: &str, files: &Files, places: &[String]) -> Result<String, Vec<String>> {
    let words = match edited {
        None => draft(title, files),
        Some(bytes) => carry::normal(std::str::from_utf8(bytes).map_err(|_| vec![format!("{SUMMARY}: it is not plain text. Save it again as UTF-8 text")])?),
    };
    let words: String = words.lines().map(|l| format!("{}\n", clean(l))).collect();
    if words.trim().is_empty() {
        return Err(vec![format!("{SUMMARY}: it is empty. Delete it, and it is drafted again")]);
    }
    let pages = files.keys().filter(|p| p.starts_with("knowledge/")).map(|p| (p.as_str(), text(files, p)));
    let mut bad = Vec::new();
    for (path, body) in pages.chain([(SUMMARY, words.as_str())]) {
        bad.extend(body.lines().enumerate().filter(|(_, l)| carry::without_local_paths(l, places).1 > 0).map(|(i, _)| format!("{path}, line {}: it names a place on this computer. Take that out", i + 1)));
    }
    if bad.is_empty() { Ok(words) } else { Err(bad) }
}

/// Both files in full, for the person who decides whether they go out.
pub(crate) fn preview(words: &str, closing: &[String; 2], files: &Files, page: &Path, file: &Path) -> String {
    let bars = |s: &str| s.lines().map(|l| format!("  | {l}\n")).collect::<String>();
    let mut out = format!("\nTwo files, from the same findings:\n  {}\n  {}\n\n1. For people, a page that opens in any browser. Its whole text:\n{}  |\n{}", page.display(), file.display(), bars(words), bars(&closing.join("\n")));
    let gone = missing(words, files);
    if !gone.is_empty() {
        out.push_str(&format!("\nIn the findings, and not in the summary word for word ({}). Is that what you want?\n{}", gone.len(), gone.iter().map(|g| format!("  - {g}\n")).collect::<String>()));
    }
    let pages: Vec<&String> = files.keys().filter(|p| p.starts_with("knowledge/") && *p != carry::INDEX).collect();
    out.push_str(&format!("\n2. For another Delphi library, {} and a list of them:\n", if pages.len() == 1 { "one finding".to_string() } else { format!("{} findings", pages.len()) }));
    for p in pages {
        out.push_str(&crate::bundle_diff::whole(files, p));
    }
    out.push_str("\nNever in it: the captured text of a source, a lesson, a decision, a skill. `package take` said what else it left out.\nMaking the files sends nothing: you do that.\n");
    out
}
