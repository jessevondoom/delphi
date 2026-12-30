//! The org layer (LAYER-5, LAYER-6, LAYER-8, LAYER-9): added bundles under `<library>/bundles/<dir>/`, each verified by the copied
//! bundle crate and then against its pin. Nothing here verifies a signature itself: `delphi_bundle::validate` runs every step,
//! the signature included, and names the signer; this file only compares that answer with the pin.

use crate::pins::Pins;
use crate::scan;
use crate::{Item, Kind, Layer, Origin, Record, Refused, Source, Status};
use delphi_bundle::carry::{AGREED, FILES_JSON, SIG_JSON};
use std::collections::BTreeSet;
use std::path::Path;

pub const BUNDLES_DIR: &str = "bundles";
/// Names the levels use themselves, which no bundle can have: `user:press` stays the operator's own skill, and `team` the team (LAYER-4).
pub const RESERVED: [&str; 6] = ["core", "org", "team", "user", "delphi", "none"];

pub(crate) struct Org {
    pub sources: Vec<Source>,
    pub items: Vec<Item>,
    pub refused: Vec<Refused>,
    pub records: Vec<Record>,
    pub in_use: Vec<InUse>,
}

fn skip(dir: &str, label: &str, path: &Path, why: String) -> Source {
    Source { layer: Layer::Org, label: label.to_string(), detail: format!("bundles/{}", dir), dir: path.to_path_buf(), signer: None, hash: None, status: Status::Skipped(why) }
}

/// A bundle that holds together by itself: whether it is the accepted one is the pin's question.
pub struct Bundle {
    pub manifest: delphi_bundle::Manifest,
    pub signer: String,
    pub hash: String,
    pub files: Vec<scan::File>,
}

/// Every check a bundle must pass to be served, short of its pin. `bundle make` and `bundle add` ask the same question, so what they
/// accept is what a later read serves.
pub fn open(path: &Path, host: &crate::host::LayerHost) -> Result<Bundle, String> {
    // The copied crate's full validation: tree, manifest, file manifest, signature, frontmatter, skills, agents, `[extends]` (LAYER-5).
    let report = delphi_bundle::validate(path, &delphi_bundle::Options::default(), host);
    let Some(manifest) = report.manifest.clone().filter(|_| report.passed()) else {
        let why: Vec<String> = report.fails.iter().take(3).map(|f| format!("{}{}", if f.at.is_empty() { String::new() } else { format!("{}: ", f.at) }, f.msg)).collect();
        return Err(why.join("; "));
    };
    let (Some(signer), Some(hash)) = (report.signer, report.bundle_hash) else {
        return Err("it is unsigned: its maker's key has not signed it".into());
    };
    let (files, errors) = scan::walk(path, &[]);
    let declared_tools: BTreeSet<String> = if manifest.package {
        BTreeSet::new()
    } else {
        manifest.tools.iter().map(|t| t.entry.clone()).collect()
    };
    if let Some(why) = errors.first().map(|e| format!("unreadable entry or symbolic link: {e}")).or_else(|| files.iter().find_map(|f| scan::path_refusal_with_tools(&f.rel, &f.path, &declared_tools).map(|why| format!("{}: {}", f.rel, why)))) {
        return Err(why);
    }
    // The validator leaves a few machine-written names out of its comparison; here a file is listed or the bundle is refused.
    let listed = scan::regular_bytes(&path.join(FILES_JSON)).ok().and_then(|b| serde_yaml::from_slice::<serde_yaml::Value>(&b).ok()).unwrap_or_default();
    if let Some(f) = files.iter().find(|f| f.rel != FILES_JSON && f.rel != SIG_JSON && listed["files"].get(&f.rel).is_none()) {
        return Err(format!("`{}` is not in the bundle's list of files", f.rel));
    }
    Ok(Bundle { manifest, signer, hash, files })
}

const NOT_USED: &str = "so nothing in it is used";
const AGAIN: &str = "Add it again from the original file: `delphi bundle add <the file>`";

/// Whether `dir` is a name `bundle add` could have made, or a person could have copied a bundle under: `<name>` or `<name>@<hash8>`.
/// Checked before a path is built from it.
pub fn is_bundle_dir(dir: &str) -> bool {
    let (name, hash) = dir.split_once('@').map_or((dir, None), |(n, h)| (n, Some(h)));
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    (1..=48).contains(&name.len()) && plain(name.as_bytes()[0]) && name.bytes().all(|c| plain(c) || c == b'-') && hash.is_none_or(|h| h.len() == 8 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
}

/// Why a pinned bundle that is not the accepted one is not used, for a person: which files differ, when the accepted list is still there.
fn changed(path: &Path, pin: &crate::pins::BundlePin, why: &str) -> String {
    let list = scan::regular_bytes(&path.join(FILES_JSON)).unwrap_or_default();
    if delphi_bundle::bundle_hash(&list) != pin.hash {
        return format!("it is not the version you accepted, {NOT_USED}. {AGAIN}");
    }
    let listed = serde_yaml::from_slice::<serde_yaml::Value>(&list).unwrap_or_default();
    let (files, odd) = scan::walk(path, &[]);
    let hash = |rel: &str| listed["files"].get(rel).and_then(|f| f["blake3"].as_str());
    let mut names: BTreeSet<String> = odd.into_iter().collect();
    names.extend(files.iter().filter(|f| f.rel != FILES_JSON && f.rel != SIG_JSON).filter(|f| !scan::regular_bytes(&f.path).is_ok_and(|b| hash(&f.rel).is_some_and(|h| h.trim_start_matches("blake3:") == scan::hash(&b).trim_start_matches("blake3:")))).map(|f| f.rel.clone()));
    names.extend(listed["files"].as_mapping().into_iter().flatten().filter_map(|(k, _)| k.as_str()).filter(|k| !files.iter().any(|f| f.rel == *k)).map(String::from));
    if !path.join(SIG_JSON).is_file() {
        names.insert(SIG_JSON.into());
    }
    if names.is_empty() {
        // Nobody touched it: this release checks more, or the signature file was replaced.
        return format!("Delphi does not accept it ({}), {NOT_USED}. Ask whoever made it for a new file", one_line(why));
    }
    let more = names.len().saturating_sub(3);
    let shown: Vec<String> = names.iter().take(3).map(|n| one_line(n)).collect();
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("files were changed, added or removed after you accepted it ({}{more}), {NOT_USED}. {AGAIN}", shown.join(", "))
}

/// A file name or reason from the bundle, kept to one line.
fn one_line(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// One accepted bundle in use, as a session is told of it (LAYER-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    pub name: String,
    pub title: String,
    pub version: String,
    pub maker: String,
    pub dir: std::path::PathBuf,
    /// The organisation's decisions, one line each, or why the page that holds them cannot be read.
    pub agreed: Result<Vec<String>, String>,
}

/// The accepted bundles that are not switched off: those in use (a package is none: it applies to no project), and those set aside, each with a plain reason (LAYER-10).
#[derive(Debug, Clone, Default)]
pub struct Installed {
    pub in_use: Vec<InUse>,
    pub aside: Vec<(String, String)>,
}

pub fn installed(stack: &crate::Stack) -> Result<Installed, String> {
    let mut pins = Pins::load(&stack.library)?;
    pins.bundles.retain(|p| !pins.off.contains(&p.name));
    if pins.bundles.is_empty() {
        return Ok(Installed::default());
    }
    let org = load(&stack.library, &pins, &crate::LayerHost { core_dir: stack.core_dir.clone() });
    let accepted = |s: &Source| pins.bundles.iter().any(|p| s.detail == format!("{BUNDLES_DIR}/{}", p.dir));
    let aside = org.sources.iter().filter(|s| accepted(s)).filter_map(|s| if let Status::Skipped(why) = &s.status { Some((s.label.clone(), why.clone())) } else { None }).collect();
    let mut in_use = org.in_use;
    for b in in_use.iter_mut().filter(|b| pins.off.contains(&format!("{}:{AGREED}", b.name))) {
        b.agreed = Ok(Vec::new());
    }
    Ok(Installed { in_use, aside })
}

pub(crate) fn load(library: &Path, pins: &Pins, host: &crate::host::LayerHost) -> Org {
    let mut org = Org { sources: Vec::new(), items: Vec::new(), refused: Vec::new(), records: Vec::new(), in_use: Vec::new() };
    let root = library.join(BUNDLES_DIR);
    let mut dirs: Vec<String> = std::fs::read_dir(&root).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    dirs.sort();
    for pin in &pins.bundles {
        if !dirs.contains(&pin.dir) {
            org.sources.push(skip(&pin.dir, &pin.name, &root.join(&pin.dir), format!("its folder is gone. {AGAIN}")));
        }
    }
    let mut names: BTreeSet<String> = BTreeSet::new();
    for dir in dirs {
        let path = root.join(&dir);
        let Some(pin) = pins.bundles.iter().find(|p| p.dir == dir) else {
            let end = if is_bundle_dir(&dir) { format!("run `delphi bundle remove {dir}`") } else { "delete the folder yourself".into() };
            org.sources.push(skip(&dir, &dir, &path, format!("you have not accepted it, or an install or update stopped part-way, {NOT_USED}. To be rid of it, {end}")));
            continue;
        };
        let Bundle { manifest: m, signer, hash, files } = match open(&path, host) {
            Ok(b) => b,
            Err(why) => {
                org.sources.push(skip(&dir, &pin.name, &path, changed(&path, pin, &why)));
                continue;
            }
        };
        let origin = format!("{}/{}", m.org, m.name);
        if signer != pin.publisher {
            org.sources.push(skip(&dir, &pin.name, &path, format!("it was replaced by one made with another key, {NOT_USED}. {AGAIN}")));
            continue;
        }
        if m.package != pin.package || m.org != pin.org || m.name != pin.name || hash != pin.hash || m.version != pin.version {
            org.sources.push(skip(&dir, &pin.name, &path, format!("it is not the version you accepted, {NOT_USED}. {AGAIN}")));
            continue;
        }
        if RESERVED.contains(&m.name.as_str()) {
            org.sources.push(skip(&dir, &pin.name, &path, format!("a bundle cannot be called `{}`: Delphi uses that word itself, {NOT_USED}. To be rid of it, run `delphi bundle remove {dir}`", m.name)));
            continue;
        }
        if !names.insert(m.name.clone()) {
            org.sources.push(skip(&dir, &pin.name, &path, format!("another bundle in use is already named `{}`, {NOT_USED}. To be rid of it, run `delphi bundle remove {dir}`", m.name)));
            continue;
        }
        let detail = format!("{}@{}", origin, m.version);
        // Age never stops a bundle being used: `make` sets the date a year on.
        let old = if m.review_by < delphi_bundle::today() { ", over a year old: ask its maker whether there is a newer one" } else { "" };
        org.sources.push(Source { layer: Layer::Org, label: m.name.clone(), detail: format!("{detail}{old}"), dir: path.clone(), signer: Some(signer.clone()), hash: Some(hash), status: Status::Served });

        let mut add = |kind: Kind, bare: &str, role: Option<&str>, rel: String, agent_role: Option<String>| {
            let name = format!("{}:{}", m.name, bare);
            if let Some(existing) = org.items.iter_mut().find(|i| i.kind == kind && i.name == name) {
                if let Some(role) = role.filter(|role| !existing.roles.iter().any(|r| r == role)) {
                    existing.roles.push(role.to_string());
                }
                return;
            }
            let roles: Vec<String> = role.map(String::from).into_iter().collect();
            let file = path.join(&rel);
            let Ok(text) = std::fs::read_to_string(&file) else {
                org.refused.push(Refused { layer: Some(Layer::Org), name, reason: format!("`{}` cannot be read", rel), rel, roles });
                return;
            };
            if let Some(why) = scan::path_refusal(&rel, &file) {
                org.refused.push(Refused { layer: Some(Layer::Org), name, rel, reason: why, roles });
                return;
            }
            let (fm, body) = match scan::split(&text) {
                Ok((fm, body)) => (fm.unwrap_or_default(), body.trim().to_string()),
                Err(e) => {
                    org.refused.push(Refused { layer: Some(Layer::Org), name, reason: format!("`{}`: {}", rel, e), rel, roles });
                    return;
                }
            };
            if let Some(why) = scan::frontmatter_refusal(&fm, kind == Kind::Agent) {
                org.refused.push(Refused { layer: Some(Layer::Org), name, rel, reason: why, roles });
                return;
            }
            org.items.push(Item {
                layer: Layer::Org,
                source: m.name.clone(),
                source_detail: detail.clone(),
                kind,
                bare: bare.to_string(),
                name,
                roles,
                rel,
                hash: scan::hash(text.as_bytes()),
                declared_tools: crate::declared_tools(&text),
                host_role: agent_role,
                body,
                text,
                signer: Some(signer.clone()),
                origin: Origin::Team,
            });
        };
        for (role, ext) in &m.extends {
            if let Some(g) = &ext.guidance {
                add(Kind::Guidance, role, Some(role), g.clone(), None);
            }
            for s in &ext.skills {
                add(Kind::Skill, s, Some(role), format!("skills/{}/SKILL.md", s), None);
            }
            for a in &ext.team {
                add(Kind::Agent, a, Some(role), format!("agents/{}.md", a), m.agents.get(a).cloned());
            }
        }
        // A skill that names no role is still found and printed.
        for f in &files {
            if let Some(name) = f.rel.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md")).filter(|n| !n.contains('/')) {
                add(Kind::Skill, name, None, f.rel.clone(), None);
            }
        }
        let agreed = match files.iter().find(|f| f.rel == AGREED) {
            Some(f) => std::fs::read_to_string(&f.path).map_err(|e| e.to_string()).and_then(|t| delphi_bundle::carry::agreed(&t)),
            None => Ok(Vec::new()),
        };
        if !m.package {
            org.in_use.push(InUse { name: m.name.clone(), title: m.title.clone(), version: m.version.clone(), maker: m.publisher_name.clone(), dir: path.clone(), agreed });
        }
        // Library content for search (LAYER-11): the bundle's knowledge, labelled with its layer and origin.
        // A package's list of its findings only repeats them.
        for f in files.into_iter().filter(|f| f.rel.starts_with("knowledge/") && f.rel.ends_with(".md") && !(m.package && f.rel == delphi_bundle::carry::INDEX)) {
            match std::fs::read_to_string(&f.path) {
                Ok(text) => org.records.push(Record { layer: Layer::Org, source: m.name.clone(), rel: f.rel, path: f.path, origin: Origin::Team, sender: m.package.then(|| m.publisher_name.clone()), text }),
                Err(e) => org.refused.push(Refused { layer: Some(Layer::Org), name: format!("{}:{}", m.name, f.rel), rel: f.rel, reason: e.to_string(), roles: Vec::new() }),
            }
        }
    }
    org
}
