//! The user layer (LAYER-1, LAYER-4): the operator's own files, nearest of all. It sits at `<library>/.local/user/` unless the pins
//! file names another directory (where the team and user layers sit is open in spec/OPEN-ISSUES.md item 1; this is the default
//! proposed here). The layout is the same as the team repository's: `roles/<role>.md` is guidance for a role, `skills/<name>/SKILL.md`
//! a skill (its frontmatter `roles` names the roles it extends), and every other Markdown file is a library record for search.
//!
//! A user file is local and unsigned: its origin is `agent` (GUARD-4). The file is still served, as labelled advice, like every layer section.

use crate::pins::Pins;
use crate::scan;
use crate::{Item, Kind, Layer, Origin, Record, Refused, Source, Status};
use std::path::Path;

pub const DEFAULT_USER_DIR: &str = ".local/user";
pub const USER_LABEL: &str = "user";

/// What a path in a team or user layer offers: guidance for a role, or a skill. `None` for a library record.
pub(crate) fn classify(rel: &str) -> Option<(Kind, String)> {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts.as_slice() {
        ["roles", f] => f.strip_suffix(".md").filter(|r| scan::safe_name(r)).map(|r| (Kind::Guidance, r.to_string())),
        ["skills", name, "SKILL.md"] if scan::safe_name(name) => Some((Kind::Skill, name.to_string())),
        _ => None,
    }
}

/// The name of a refused file: the one it would have if it were accepted, so that `off` finds it.
pub(crate) fn name_of(source: &str, rel: &str) -> String {
    format!("{source}:{}", classify(rel).map_or(rel.to_string(), |(_, bare)| bare))
}

/// The roles a refused file was meant for, by its path or, for a skill, its frontmatter; `*` when it is the folder of them all.
pub(crate) fn meant_for(rel: &str, text: Option<&str>) -> Vec<String> {
    match classify(rel) {
        Some((Kind::Guidance, role)) => vec![role],
        // A skill that cannot be read says nothing of its roles: it is meant for any of them.
        Some(_) => match text.map(|t| scan::split(&t.replace("\r\n", "\n")).map(|(fm, _)| fm.map(|fm| scan::skill_roles(&fm)).unwrap_or_default())) {
            Some(Ok(roles)) => roles,
            _ => vec!["*".into()],
        },
        None => {
            let folder = rel.split(": ").next().unwrap_or_default();
            if ["roles", "skills"].contains(&folder) || folder.starts_with("roles/") || folder.starts_with("skills/") || Path::new(folder).is_absolute() { vec!["*".into()] } else { Vec::new() }
        }
    }
}

/// The same for a file or link in the folder `dir`: one beside a skill's `SKILL.md` is meant for the roles that skill names, and only the
/// skill's own folder, or a `SKILL.md` that cannot be read, is meant for every role.
pub(crate) fn meant_in(dir: &Path, rel: &str, text: Option<&str>) -> Vec<String> {
    let path = rel.split(": ").next().unwrap_or_default();
    if let ["skills", name, rest @ ..] = path.split('/').collect::<Vec<_>>().as_slice() {
        if !rest.is_empty() && *rest != ["SKILL.md"] && scan::safe_name(name) {
            let skill = format!("skills/{name}/SKILL.md");
            // Read as the walk does: no link on the way, and only a regular file, so that nothing outside the folder is read or waited for.
            let real = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
            let text = (real(&dir.join("skills")) && real(&dir.join("skills").join(name))).then(|| scan::regular_bytes(&dir.join(&skill)).ok()).flatten().and_then(|b| String::from_utf8(b).ok());
            return meant_for(&skill, text.as_deref());
        }
    }
    meant_for(rel, text)
}

/// One guidance or skill file of the team or user layer, checked against LAYER-7.
#[allow(clippy::too_many_arguments)]
pub(crate) fn item(layer: Layer, source: &str, detail: &str, kind: Kind, bare: &str, rel: &str, text: String, signer: Option<String>, origin: Origin) -> Result<Item, String> {
    let (fm, body) = scan::split(&text).map_err(|e| format!("`{}`: {}", rel, e))?;
    let fm = fm.unwrap_or_default();
    if let Some(why) = scan::frontmatter_refusal(&fm, false) {
        return Err(why);
    }
    let body = body.trim().to_string();
    let roles = match kind {
        Kind::Guidance => vec![bare.to_string()],
        _ => scan::skill_roles(&fm),
    };
    Ok(Item {
        layer,
        source: source.to_string(),
        source_detail: detail.to_string(),
        kind,
        bare: bare.to_string(),
        name: format!("{}:{}", source, bare),
        roles,
        rel: rel.to_string(),
        hash: scan::hash(text.as_bytes()),
        declared_tools: Vec::new(),
        host_role: None,
        body,
        text,
        signer,
        origin,
    })
}

pub(crate) struct User {
    pub sources: Vec<Source>,
    pub items: Vec<Item>,
    pub refused: Vec<Refused>,
    pub records: Vec<Record>,
}

pub(crate) fn load(library: &Path, pins: &Pins) -> User {
    let mut u = User { sources: Vec::new(), items: Vec::new(), refused: Vec::new(), records: Vec::new() };
    let dir = &pins.user_dir.clone().unwrap_or_else(|| library.join(DEFAULT_USER_DIR));
    let mut source = Source { layer: Layer::User, label: USER_LABEL.into(), detail: dir.display().to_string(), dir: dir.to_path_buf(), signer: None, hash: None, status: Status::Served };
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() => u.sources.push(source),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && pins.user_dir.is_none() => return u,
        _ => {
            source.status = Status::Skipped(format!("{} is not a real folder (a link is never followed), so nothing of your own is used", dir.display()));
            u.sources.push(source);
            return u;
        }
    }
    let (files, links) = scan::walk(dir, &[]);
    for l in links {
        u.refused.push(Refused { layer: Some(Layer::User), name: name_of(USER_LABEL, &l), roles: meant_in(dir, &l, None), rel: l, reason: "unreadable entry or symbolic link; never followed".into() });
    }
    for f in files {
        if let Some(why) = scan::path_refusal(&f.rel, &f.path) {
            u.refused.push(Refused { layer: Some(Layer::User), name: name_of(USER_LABEL, &f.rel), roles: meant_in(dir, &f.rel, std::fs::read_to_string(&f.path).ok().as_deref()), rel: f.rel, reason: why });
            continue;
        }
        if !f.rel.ends_with(".md") {
            continue;
        }
        let text = match std::fs::read_to_string(&f.path) {
            Ok(text) => text,
            Err(e) => {
                u.refused.push(Refused { layer: Some(Layer::User), name: name_of(USER_LABEL, &f.rel), roles: meant_in(dir, &f.rel, None), rel: f.rel, reason: e.to_string() });
                continue;
            }
        };
        let Some((kind, bare)) = classify(&f.rel) else {
            u.records.push(Record { layer: Layer::User, source: USER_LABEL.into(), rel: f.rel, path: f.path, origin: Origin::Agent, sender: None, text });
            continue;
        };
        let roles = meant_for(&f.rel, Some(&text));
        match item(Layer::User, USER_LABEL, &dir.display().to_string(), kind, &bare, &f.rel, text, None, Origin::Agent) {
            Ok(i) => u.items.push(i),
            Err(why) => u.refused.push(Refused { layer: Some(Layer::User), name: format!("{}:{}", USER_LABEL, bare), rel: f.rel, reason: why, roles }),
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skill folder that is a link, or a `SKILL.md` that is one, is not read: the file beside it is meant for every role.
    #[test]
    fn a_skill_read_through_a_link_is_not_read() {
        let t = tempfile::tempdir().unwrap();
        let (dir, outside) = (t.path().join("layer"), t.path().join("outside"));
        std::fs::create_dir_all(dir.join("skills")).unwrap();
        std::fs::create_dir_all(dir.join("skills/plain")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("SKILL.md"), "---\nname: mine\ndescription: d\nroles: [builder]\n---\nx\n").unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("skills/mine")).unwrap();
        std::os::unix::fs::symlink(outside.join("SKILL.md"), dir.join("skills/plain/SKILL.md")).unwrap();
        assert_eq!(meant_in(&dir, "skills/mine/run.sh", None), vec!["*".to_string()]);
        assert_eq!(meant_in(&dir, "skills/plain/run.sh", None), vec!["*".to_string()]);
    }
}
