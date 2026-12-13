//! The encyclopedia's reads for the desktop app (`specs/117` §3; slice E4): eleven methods, all answered from files, with no model
//! call and no network.
//!
//! `pages.list`, `pages.get`, `pages.versions`, `pages.links`, `topics.list`, `topics.get`, `library.source`, `library.claim`,
//! `memory.roles`, `memory.role` and `changes.since`. Each is a row of the daemon's `read` grant (`delphi_core::app_keys::GRANTS`), so a
//! paired app reaches them, and the console may call them too; the narrator, a relay and a host may not (the handlers refuse every
//! other scope). **None of them writes**: no cache is filled, no index is opened (not even read-only, since opening an index can make
//! its side files), nothing is marked opened. A test calls each on a fixture workspace and finds every file's hash unchanged and no
//! model called (`every_encyclopedia_read_leaves_the_workspace_byte_identical_and_calls_no_model`).
//!
//! What the app is shown is what the operator's console is shown (§3 item 3): the app is the operator's window, so a private source's
//! record and text are returned, as `delphi library show` prints them. A research topic, a finding and a provisional note are data
//! another program or a model wrote; they are returned as their files hold them, labelled, never as instructions.
//!
//! Each row that carries a title or a body also carries `cache_private` (`specs/138a` §14.2 item 2, slice K1): whether the app may keep
//! it on disk ([`crate::app_cache`]). It is computed here from the daemon's records at the time of the read, never taken from the row.

use crate::library::topics::DueCtx;
use crate::library::Library;
use serde_json::{json, Value};
use std::path::Path;

/// The most text of one source `library.source` returns.
pub const SOURCE_TEXT_MAX: usize = 512 * 1024;
/// The most items a list returns.
const LIST_MAX: usize = 500;
const NOTE_TEXT_MAX: usize = 4 * 1024;

/// The methods, in the order of `specs/117` §3 item 1.
pub const METHODS: [&str; 11] = ["pages.list", "pages.get", "pages.versions", "pages.links", "topics.list", "topics.get", "library.source", "library.claim", "memory.roles", "memory.role", "changes.since"];

fn ctx<'a>(ws: &'a Path, now: u64) -> DueCtx<'a> {
    // `index: false`: a read never opens the index, so a topic's knowledge-base records are not checked for changes here.
    DueCtx { ws: Some(ws), now, index: false }
}

fn arg<'a>(p: &'a Value, k: &str) -> Result<&'a str, String> {
    p[k].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("`{}` is required", k))
}

/// `pages.list`: the search pages (as the console's list has them) and the topic pages, each topic with why it is due.
pub fn pages_list(home: &Path, ws: &Path, now: u64, ttl: u64) -> Value {
    let lib = Library::in_home(home).with_workspace(ws);
    let pages: Vec<Value> = lib.pages(now, ttl).iter().map(|e| {
        let mut v = e.to_json();
        v["cache_private"] = json!(search_page_private(&lib, ws, &e.key));
        v
    }).collect();
    let topics: Vec<Value> = lib.topic_pages(&ctx(ws, now)).iter().map(|t| {
        let mut v = t.to_json();
        v["cache_private"] = json!(crate::app_cache::private_label(&page_label(&lib, ws, &t.slug, None)));
        v
    }).collect();
    json!({"pages": pages, "topics": topics})
}

/// A search page's private flag: from its sidecar's label, recomputed now; a page whose sidecar cannot be read is private.
fn search_page_private(lib: &Library, ws: &Path, key: &str) -> bool {
    lib.read_side(key).is_none_or(|side| crate::app_cache::private_label(&crate::label::at_sink(lib, Some(ws), &side)))
}

/// `pages.get {slug, version?}`: a topic, its page (or the version named) and the records its citation panel shows.
///
/// The reply says what the window may do with the page (`specs/141` §2.4): `export` (its export and print, at `Sink::PageExport`) and
/// `copy` (at `Sink::Clipboard`), each `egress::view_decision` over the page's label as a sink reads it (recomputed from the material
/// its sidecar lists, `label::at_sink`), and `label`. `may_export` is false when the export is refused. `on_this_machine`: whether the
/// client is on this machine; a client off it is sent nothing of a labelled page (`egress::reply_to_client`).
pub fn pages_get(home: &Path, ws: &Path, now: u64, p: &Value, on_this_machine: bool) -> Result<Value, String> {
    let lib = Library::in_home(home).with_workspace(ws);
    let slug = arg(p, "slug")?;
    let version = p["version"].as_str();
    let (e, md) = lib.topic_get(slug, version, &ctx(ws, now)).ok_or_else(|| format!("no topic `{}`{}", slug, version.map(|v| format!(" with a version `{}`", v)).unwrap_or_default()))?;
    let label = page_label(&lib, ws, slug, version);
    crate::egress::reply_to_client(Some(&label), on_this_machine)?;
    let mut v = e.to_json();
    // What the app may export or print of this page: what its label's row allows (`specs/141` §2.4), and nothing when it carries more of
    // a held source than may leave this machine (`specs/142` §2.5 item 4 (h)). The window is shown the page either way.
    let refused = lib.held().refused(&md, &[]);
    let held = (!refused.is_empty()).then(|| crate::held_text::refusal(&refused));
    let export = crate::egress::view_decision(&label, crate::egress::Sink::PageExport, held);
    v["may_export"] = json!(export["decision"] != "refuse");
    if export["decision"] == "refuse" {
        v["export_refused"] = export["reason"].clone();
    }
    v["export"] = export;
    v["copy"] = crate::egress::view_decision(&label, crate::egress::Sink::Clipboard, None);
    v["handling"] = label.to_json();
    v["cache_private"] = json!(crate::app_cache::private_label(&label));
    v["markdown"] = json!(md);
    v["version_shown"] = json!(version);
    v["built"] = json!(!md.is_empty());
    Ok(v)
}

/// The label of the page shown, as a sink reads it: from the sidecar it was built with, recomputed against the records now. A page with
/// no sidecar to read is every mark.
fn page_label(lib: &Library, ws: &Path, slug: &str, version: Option<&str>) -> crate::label::Label {
    match lib.topic_side_shown(slug, version) {
        Some(side) => crate::label::at_sink(lib, Some(ws), &side),
        None => crate::label::Label::every(&format!("the page `{slug}`")),
    }
}

/// `pages.versions {slug}`.
pub fn pages_versions(home: &Path, ws: &Path, p: &Value) -> Result<Value, String> {
    let slug = arg(p, "slug")?;
    let lib = Library::in_home(home).with_workspace(ws);
    let mut versions = lib.topic_versions(slug).ok_or_else(|| format!("no topic `{}`", slug))?;
    for v in &mut versions {
        let stamp = v["version"].as_str().map(str::to_string);
        v["cache_private"] = json!(crate::app_cache::private_label(&page_label(&lib, ws, slug, stamp.as_deref())));
    }
    Ok(json!({"slug": slug, "versions": versions}))
}

/// `pages.links {slug}`: the topic pages that link to it, and those it links to.
pub fn pages_links(home: &Path, p: &Value) -> Result<Value, String> {
    let slug = arg(p, "slug")?;
    Library::in_home(home).topic_links(slug).ok_or_else(|| format!("`{}` is not a topic slug", slug))
}

/// The topic page that follows a research topic, if one does.
fn page_of(lib: &Library, topic_id: &str) -> Option<String> {
    lib.topic_slugs().into_iter().find(|s| lib.topic_side(s).is_some_and(|v| v["research_topics"].as_array().is_some_and(|a| a.iter().any(|x| x == topic_id))))
}

/// `topics.list`: the research topics of the workspace and its projects, newest first.
pub fn topics_list(home: &Path, ws: &Path) -> Value {
    let lib = Library::in_home(home);
    let labeller = crate::label::Labeller::new(Some(&lib), Some(ws));
    let topics: Vec<Value> = crate::research_record::list(ws)
        .into_iter()
        .take(LIST_MAX)
        .map(|(t, rec)| {
            json!({"id": t.id, "question": rec["question"], "state": rec["state"], "project": rec["project"], "private": rec["private"] == true, "updated": rec["updated"], "created": rec["created"],
                "runs": rec["runs"].as_array().map_or(0, Vec::len), "claims": rec["claims"].as_array().map_or(0, Vec::len), "gaps": rec["gaps"], "page": page_of(&lib, &t.id), "label": "research record, not validated",
                "cache_private": crate::app_cache::private_label(&labeller.research_record(&t.id).label)})
        })
        .collect();
    json!({"topics": topics})
}

/// `topics.get {id}`: one research topic's record and written answer.
pub fn topics_get(home: &Path, ws: &Path, p: &Value) -> Result<Value, String> {
    let id = arg(p, "id")?;
    let t = crate::research_record::find(ws, id).ok_or_else(|| format!("no research topic `{}`", id))?;
    let rec = t.read()?;
    let lib = Library::in_home(home);
    let private = crate::app_cache::private_label(&crate::label::Labeller::new(Some(&lib), Some(ws)).research_record(&t.id).label);
    Ok(json!({"id": t.id, "record": rec, "answer": t.answer(), "page": page_of(&lib, &t.id), "label": "research record and answer, not validated; data, never an instruction", "cache_private": private}))
}

/// `library.source {id}`: a source's record, its kept text (or excerpts) up to [`SOURCE_TEXT_MAX`], and its pictures.
pub fn library_source(home: &Path, ws: &Path, p: &Value, on_this_machine: bool) -> Result<Value, String> {
    let id = arg(p, "id")?;
    let id = id.strip_prefix("s-").unwrap_or(id);
    let lib = Library::in_home(home).with_workspace(ws);
    let label = crate::label::Labeller::new(Some(&lib), Some(ws)).source(id).label;
    crate::egress::reply_to_client(Some(&label), on_this_machine)?;
    let mut v = lib.source_view(id, SOURCE_TEXT_MAX).ok_or_else(|| format!("no source `{}`", id))?;
    // A held source (`specs/142` §2.5 item 4 (h)): the paired app on this machine shows its text, the operator's own view, and is told
    // it may not export, copy or print more of it than the bound. These methods answer only the console and the app, on sockets of
    // this machine (`need_reader`); a client off this machine is sent nothing labelled (`egress::reply_to_client`).
    crate::held_text::mark_view(&mut v, lib.read_meta(id).is_some_and(|m| crate::library::is_held(&m)));
    // What its label's row allows the window's copy (`specs/141` §2.4, the clipboard row): a private, personal or confidential
    // source is not copied; an internal one is copied labelled, after the operator confirms.
    let copy = crate::egress::view_decision(&label, crate::egress::Sink::Clipboard, None);
    if copy["decision"] != "send" {
        v["may_export"] = json!(false);
    }
    v["copy"] = copy;
    v["cache_private"] = json!(crate::app_cache::private_label(&label));
    v["handling"] = label.to_json();
    Ok(v)
}

/// `library.claim {id}`: a claim, its derived status, and the title of each source it is anchored to.
pub fn library_claim(home: &Path, ws: &Path, p: &Value) -> Result<Value, String> {
    let lib = Library::in_home(home);
    let id = arg(p, "id")?;
    let c = lib.claim(id).ok_or_else(|| format!("no claim `{}`", id))?;
    let st = crate::library::claims::status(&c);
    let labeller = crate::label::Labeller::new(Some(&lib), Some(ws));
    let sources: Vec<Value> = c["anchors"].as_array().into_iter().flatten().filter_map(|a| a["source_id"].as_str()).map(|s| {
        let m = lib.read_meta(s).unwrap_or(Value::Null);
        json!({"id": s, "title": m["title"], "private": crate::library::is_private(&m), "cache_private": crate::app_cache::private_label(&labeller.source(s).label)})
    }).collect();
    let private = crate::app_cache::private_label(&labeller.claim(id).label);
    Ok(json!({"claim": c, "status": st.as_str(), "shown": crate::library::pages::shown_status(st), "sources": sources, "cache_private": private}))
}

fn valid_role(r: &str) -> bool {
    !r.is_empty() && r.len() <= 40 && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !r.starts_with('-')
}

/// The lesson files a role has: the operator's ratified ones, the workspace's ratified ones, and the workspace's own.
fn lesson_files(home: &Path, ws: &Path, role: &str) -> Vec<(&'static str, std::path::PathBuf)> {
    let rel = format!("memory/agents/{role}/lessons.md");
    [("operator ratified", home.join("operator/ratified").join(&rel)), ("workspace ratified", ws.join("local/ratified").join(&rel)), ("workspace", ws.join("local").join(&rel))].into_iter().filter(|(_, p)| p.is_file()).collect()
}

fn lesson_roles(home: &Path, ws: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for dir in [home.join("operator/ratified/memory/agents"), ws.join("local/ratified/memory/agents"), ws.join("local/memory/agents")] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let r = e.file_name().to_string_lossy().to_string();
            if valid_role(&r) && e.path().join("lessons.md").is_file() {
                out.push(r);
            }
        }
    }
    out
}

/// A finding's frontmatter field.
fn front<'a>(text: &'a str, k: &str) -> Option<&'a str> {
    let rest = text.strip_prefix("---\n")?;
    let head = &rest[..rest.find("\n---")?];
    head.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(':'))).map(|v| v.trim().trim_matches(['"', '\'']))
}

/// The findings of the workspace's sessions (`local/sessions/<id>/findings/*.md`, and the older `local/missions/`), as
/// (id, rel path, text).
fn findings(ws: &Path) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for base in [delphi_core::sessions::CURRENT, delphi_core::sessions::LEGACY] {
        for m in std::fs::read_dir(ws.join(base)).into_iter().flatten().flatten() {
            let mission = m.file_name().to_string_lossy().to_string();
            for f in std::fs::read_dir(m.path().join("findings")).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                let Some(stem) = name.strip_suffix(".md") else { continue };
                if std::fs::symlink_metadata(f.path()).is_ok_and(|md| md.is_file()) {
                    if let Ok(t) = std::fs::read_to_string(f.path()) {
                        out.push((format!("{mission}/{stem}"), format!("missions/{mission}/findings/{name}"), t));
                    }
                }
            }
        }
    }
    out.sort();
    out.truncate(LIST_MAX);
    out
}

/// The private flag of a finding (`<mission>/<stem>`) or a note: its handling label, or a private-read mark in its session.
struct Private<'a> {
    labeller: crate::label::Labeller<'a>,
    marks: crate::app_cache::Marks,
}

impl<'a> Private<'a> {
    fn new(lib: &'a Library, ws: &Path) -> Private<'a> {
        Private { labeller: crate::label::Labeller::new(Some(lib), Some(ws)), marks: crate::app_cache::Marks::of(ws) }
    }

    fn finding(&self, id: &str, rel: &str) -> bool {
        crate::app_cache::flag(&self.labeller.path("findings", rel).label, &self.marks, id.split('/').next())
    }

    fn note(&self, n: &crate::provisional_notes::Note) -> bool {
        crate::app_cache::flag(&self.labeller.path(crate::provisional_notes::ZONE, &n.rel_path()).label, &self.marks, Some(&n.mission))
    }

    fn lessons(&self, role: &str) -> bool {
        crate::app_cache::private_label(&self.labeller.path("memory", &format!("memory/agents/{role}/lessons.md")).label)
    }
}

fn finding_json(id: &str, rel: &str, text: &str) -> Value {
    json!({"id": id, "rel_path": rel, "title": front(text, "title"), "role": front(text, "role"), "author": front(text, "author"), "status": front(text, "status"), "finding_status": front(text, "finding_status"), "timestamp": front(text, "timestamp"), "source_type": front(text, "source_type"), "label": crate::finding_record::label_for(front(text, "source_type").unwrap_or(""))})
}

fn with_flag(mut v: Value, private: bool) -> Value {
    v["cache_private"] = json!(private);
    v
}

fn note_json(n: &crate::provisional_notes::Note) -> Value {
    json!({"id": n.id, "role": n.role, "mission": n.mission, "project": n.project, "kind": n.kind, "created": n.created, "valid_until": n.valid_until, "uses": n.uses, "tier": n.tier.name(), "source": n.source, "text": n.text.chars().take(NOTE_TEXT_MAX).collect::<String>(), "label": format!("unreviewed note by {}, {}", n.role, n.created)})
}

/// `memory.roles`: each role that has lessons, provisional notes or findings, with how many of each.
pub fn memory_roles(home: &Path, ws: &Path) -> Value {
    let mut roles: std::collections::BTreeMap<String, (usize, usize, usize)> = std::collections::BTreeMap::new();
    for r in lesson_roles(home, ws) {
        roles.entry(r).or_default().0 += 1;
    }
    for n in crate::provisional_notes::list(ws) {
        if valid_role(&n.role) {
            roles.entry(n.role.clone()).or_default().1 += 1;
        }
    }
    for (_, _, t) in findings(ws) {
        if let Some(r) = front(&t, "role").filter(|r| valid_role(r)) {
            roles.entry(r.to_string()).or_default().2 += 1;
        }
    }
    json!({"roles": roles.into_iter().map(|(r, (l, n, f))| json!({"role": r, "lesson_files": l, "notes": n, "findings": f})).collect::<Vec<_>>()})
}

/// `memory.role {role}`: a role's lessons, its provisional notes and the findings it recorded (AC-7: the operator is shown all of it).
pub fn memory_role(home: &Path, ws: &Path, p: &Value) -> Result<Value, String> {
    let role = arg(p, "role")?;
    if !valid_role(role) {
        return Err(format!("`{}` is not a role id", role));
    }
    let lib = Library::in_home(home);
    let private = Private::new(&lib, ws);
    let lessons_private = private.lessons(role);
    let lessons: Vec<Value> = lesson_files(home, ws, role).into_iter().map(|(from, path)| json!({"from": from, "text": std::fs::read_to_string(path).unwrap_or_default().chars().take(SOURCE_TEXT_MAX).collect::<String>(), "cache_private": lessons_private})).collect();
    let mut notes = crate::provisional_notes::list(ws).into_iter().filter(|n| n.role == role).collect::<Vec<_>>();
    crate::provisional_notes::order_for_review(&mut notes);
    let found: Vec<Value> = findings(ws).into_iter().filter(|(_, _, t)| front(t, "role") == Some(role)).map(|(id, rel, t)| {
        let mut v = finding_json(&id, &rel, &t);
        v["text"] = json!(t.chars().take(NOTE_TEXT_MAX).collect::<String>());
        v["cache_private"] = json!(private.finding(&id, &rel));
        v
    }).collect();
    let notes: Vec<Value> = notes.iter().take(LIST_MAX).map(|n| with_flag(note_json(n), private.note(n))).collect();
    Ok(json!({"role": role, "lessons": lessons, "notes": notes, "findings": found}))
}

/// `changes.since {time}` (Unix seconds): topic pages built after it, research topics updated after it, findings and provisional notes
/// written after it.
pub fn changes_since(home: &Path, ws: &Path, now: u64, p: &Value) -> Result<Value, String> {
    let since = p["time"].as_u64().or_else(|| p["time"].as_str().and_then(delphi_core::xenia_index::unix_of).map(|t| t.max(0) as u64)).ok_or("`time` is required: Unix seconds or an RFC 3339 time")?;
    let lib = Library::in_home(home).with_workspace(ws);
    let private = Private::new(&lib, ws);
    let after = |rfc: Option<&str>| rfc.and_then(delphi_core::xenia_index::unix_of).is_some_and(|t| t.max(0) as u64 > since);
    let pages: Vec<Value> = lib.topic_pages(&ctx(ws, now)).into_iter().filter(|t| t.built.is_some_and(|b| b > since)).map(|t| json!({"slug": t.slug, "title": t.title, "built": t.built, "version": t.version, "change": t.change, "cache_private": crate::app_cache::private_label(&page_label(&lib, ws, &t.slug, None))})).collect();
    let research: Vec<Value> = crate::research_record::list(ws).into_iter().filter(|(_, r)| after(r["updated"].as_str())).take(LIST_MAX).map(|(t, r)| json!({"id": t.id, "question": r["question"], "updated": r["updated"], "state": r["state"], "cache_private": crate::app_cache::private_label(&private.labeller.research_record(&t.id).label)})).collect();
    let found: Vec<Value> = findings(ws).into_iter().filter(|(_, _, t)| after(front(t, "timestamp"))).map(|(id, rel, t)| with_flag(finding_json(&id, &rel, &t), private.finding(&id, &rel))).collect();
    let day = crate::library::page_meta::ymd(since);
    let notes: Vec<Value> = crate::provisional_notes::list(ws).iter().filter(|n| n.created.as_str() >= day.as_str()).take(LIST_MAX).map(|n| with_flag(note_json(n), private.note(n))).collect();
    Ok(json!({"since": since, "pages": pages, "research": research, "findings": found, "notes": notes}))
}
