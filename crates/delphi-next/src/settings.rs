//! `settings show` (LAYER-16): what applies here, for this project and this person. It reads, and changes nothing. Each part comes from the
//! code that uses it (`organisation::applying`, `delphi_layers::load`, `resolve_loaded`), so that it cannot say other than what is done.

use crate::cli::{fail, Ctx, Outcome};
use crate::organisation::Applying;
use crate::project::Place;
use crate::roles::{Release, SERVED_ROLES};
use crate::status::clean;
use delphi_layers::{Item, Kind, Layer, Loaded, Status};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const LIST: &str = "run `delphi settings show`";

pub fn run(ctx: &Ctx) -> Outcome {
    let name = match ctx.args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] | ["show"] => None,
        ["show", name] => Some(name),
        _ => return fail(2, "usage: settings show [<skill or role>]", LIST),
    };
    let r = match crate::cli::release(ctx) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    if !here.is_dir() {
        return fail(2, format!("no directory at {}", here.display()), "pass an existing folder with --repo <dir>");
    }
    let (lib, place, stack) = match crate::cli::levels_at(ctx, &r, &here) {
        Ok(found) => found,
        Err(e) => return fail(2, e, "pass `--library <dir>`, or correct the file named"),
    };
    let organisation = crate::organisation::applying(&lib.root, Some(r.dir.clone()), &place);
    let gone = crate::cli::library_gone(ctx, &lib);
    let w = What { gone, l: delphi_layers::load(&stack), pins: delphi_layers::pins_path(&lib.root), r, organisation, names: crate::cli::names(ctx), broken: place.broken().map(|(p, why)| (p.to_path_buf(), why.to_string())) };
    match name {
        Some(name) => w.one(name, w.names.role(name.rsplit(':').next().unwrap_or(name))),
        None => w.all(ctx, &here, &place),
    }
}

struct What {
    /// The library itself, when it is not there.
    gone: Option<(String, String)>,
    l: Loaded,
    pins: PathBuf,
    r: Release,
    organisation: Applying,
    names: crate::names::Names,
    /// The project's file, when it cannot be read: what it says of its organisation is not known (LAYER-13).
    broken: Option<(PathBuf, String)>,
}

/// Which level something comes from, in words.
fn level(layer: Layer, source: &str) -> String {
    match layer {
        Layer::Org => format!("the organisation bundle `{source}`"),
        Layer::Team => "your team".into(),
        Layer::User => "your own".into(),
    }
}

/// One line for each file and source that is not used: its name, why, and what to do.
struct Unused {
    name: String,
    why: String,
    fix: String,
}

impl Unused {
    fn line(&self) -> String {
        format!("{}: {}.{}{}", clean(&self.name), clean(&self.why).trim_end_matches('.'), if self.fix.is_empty() { "" } else { " " }, capital(&self.fix))
    }
}

impl What {
    fn off(&self, name: &str) -> Unused {
        // One name can be a skill's and a role's guidance: each file is named. An entry that still names the team by its id matches `team:...`.
        let canonical = self.l.pins.by_team_id(name);
        let matches = |n: &str| n == name || canonical.as_deref() == Some(n);
        let what: Vec<String> = self.l.off.iter().filter(|i| matches(&i.name)).map(|i| format!("the {} {}", if i.kind == Kind::Agent { "specialist" } else { i.kind.as_str() }, self.file(i))).collect();
        let what = if what.is_empty() { String::new() } else { format!(": {}", what.join(" and ")) };
        Unused { name: name.into(), why: format!("you switched it off{what}"), fix: format!("to use it again, take `{name}` out of `off` in {}", self.pins.display()) }
    }

    fn refused(&self, r: &delphi_layers::Refused) -> Unused {
        let fix = match r.layer {
            None => format!("correct {}", self.pins.display()),
            Some(Layer::Org) => "tell whoever made the bundle".into(),
            Some(Layer::Team) => "whoever shares it has to correct it; `delphi share verify` shows how the team files stand".into(),
            Some(Layer::User) => match self.path(Layer::User, delphi_layers::USER_LABEL, &r.rel) {
                Some(p) => format!("correct or delete {}", p.display()),
                None => "correct or delete the file".into(),
            },
        };
        Unused { name: r.name.clone(), why: r.reason.clone(), fix }
    }

    /// Why another organisation's bundle is not used here, in this project (LAYER-13).
    fn elsewhere(&self, source: &str) -> Unused {
        if let Some((path, why)) = &self.broken {
            return Unused { name: source.into(), why: format!("the project's file {} cannot be read ({}), so it is not known whether this project names it as its organisation", path.display(), clean(why)), fix: "correct that file".into() };
        }
        Unused { name: source.into(), why: "this project does not name it as its organisation".into(), fix: format!("if it should, run `delphi project start --organisation {source}`") }
    }

    fn path(&self, layer: Layer, source: &str, rel: &str) -> Option<PathBuf> {
        self.l.sources.iter().find(|s| s.layer == layer && s.label == source).map(|s| s.dir.join(rel))
    }

    fn file(&self, i: &Item) -> String {
        self.path(i.layer, &i.source, &i.rel).map_or_else(|| i.rel.clone(), |p| p.display().to_string())
    }

    /// Everything that is switched off, set aside or refused.
    fn unused(&self) -> Vec<Unused> {
        let mut out: Vec<Unused> = self.gone.iter().map(|(name, why)| Unused { name: name.clone(), why: why.clone(), fix: "connect its drive, or correct `library` in the settings file".into() }).collect();
        for s in &self.l.sources {
            match &s.status {
                Status::Off => {
                    let by = self.l.pins.off_by(&s.label).unwrap_or(&s.label);
                    out.push(Unused { name: s.label.clone(), ..self.off(by) });
                }
                Status::Skipped(why) => out.push(Unused {
                    name: s.label.clone(),
                    why: why.clone(),
                    // A bundle's reason says what to do itself.
                    fix: match s.layer {
                        Layer::Org => String::new(),
                        Layer::Team => "run `delphi share verify` to see how the team files stand".into(),
                        Layer::User => format!("make it a folder, or correct `[user]` in {}", self.pins.display()),
                    },
                }),
                Status::Served if self.not_here(s) => out.push(self.elsewhere(&s.label)),
                Status::Served => {}
            }
        }
        let gone = |r: &delphi_layers::Refused| r.layer.is_some_and(|l| self.l.set_aside(l, r.name.split(':').next().unwrap_or_default()));
        out.extend(self.l.refused.iter().filter(|r| r.layer.is_none() || !gone(r) && !self.l.pins.is_off(&r.name)).map(|r| self.refused(r)));
        // A name in `off` that is of no source listed above: one thing, or a name nothing here has.
        let unread = self.l.refused.iter().any(|r| r.layer.is_none());
        let is_source = |n: &str| self.l.sources.iter().any(|s| s.label == n || self.l.pins.by_team_id(n).as_deref() == Some(s.label.as_str()));
        for name in self.l.pins.off.iter().filter(|n| !is_source(n)) {
            let canonical = self.l.pins.by_team_id(name);
            let matches = |x: &str| x == name || canonical.as_deref() == Some(x);
            let there = self.l.off.iter().any(|i| matches(&i.name)) || self.l.off_records.iter().any(|r| matches(r)) || self.l.refused.iter().any(|r| matches(&r.name));
            out.push(if there || unread { self.off(name) } else { Unused { why: "`off` names it, and nothing here is called that".into(), ..self.off(name) } });
        }
        if let Applying::Unusable(name, why) = &self.organisation {
            let already = *name == crate::project::FILE || *name == delphi_layers::PINS_FILE || out.iter().any(|u| u.name == *name) || self.l.pins.is_off(name);
            if !already {
                out.push(Unused { name: name.clone(), why: why.clone(), fix: String::new() });
            }
        }
        out.extend(self.stray());
        out
    }

    /// A bundle in use that is another organisation's than this project's (LAYER-13).
    fn not_here(&self, s: &delphi_layers::Source) -> bool {
        s.layer == Layer::Org && self.l.pins.organisations().any(|p| p.name == s.label) && self.l.applying.as_deref() != Some(&s.label)
    }

    /// What the operator's folder and the team's hold under `roles/` that no role takes, and the skills that name a role no role is called
    /// (LAYER-3): said, so that they are not passed over as if nothing were added.
    fn stray(&self) -> Vec<Unused> {
        let mut out = Vec::new();
        for s in self.l.sources.iter().filter(|s| s.layer != Layer::Org && s.status == Status::Served) {
            let roles = s.dir.join("roles");
            let mut files = Vec::new();
            files_under(&roles, 0, &mut files);
            for f in files {
                let rel = f.strip_prefix(&roles).unwrap_or(&f).to_string_lossy().to_string();
                // An ordinary folder gives no noise: hidden files and folders, README files, and notes in a folder no role is called by.
                if is_backup(&rel) || rel.split('/').any(|p| p.starts_with('.')) || rel.rsplit('/').next().is_some_and(|n| n.to_ascii_lowercase().starts_with("readme")) || rel.strip_suffix(".md").is_some_and(|r| SERVED_ROLES.contains(&r)) {
                    continue;
                }
                let said = rel.split(['.', '/']).next().unwrap_or_default();
                if rel.contains('/') && self.names.role(said).is_none() {
                    continue;
                }
                let (why, fix) = match self.names.role(said) {
                    Some(id) if id == said => (format!("only `roles/{id}.md` is read as guidance for `{id}`"), format!("put its text in `roles/{id}.md`")),
                    Some(id) => (format!("no role is called `{said}`; did you mean `{id}`?"), format!("rename it `roles/{id}.md`")),
                    None => (format!("no role is called `{said}`, so no worker is given it"), "name it `roles/<role>.md` for a role that `delphi role list` shows".into()),
                };
                let fix = if s.layer == Layer::Team { ask_the_team(&fix) } else { fix };
                out.push(Unused { name: f.display().to_string(), why, fix });
            }
        }
        // A skill stands at `skills/<name>/SKILL.md`, the name in lowercase letters, digits and hyphens; one that stands elsewhere is not read.
        for s in self.l.sources.iter().filter(|s| s.layer != Layer::Org && s.status == Status::Served) {
            let skills = s.dir.join("skills");
            let mut files = Vec::new();
            files_under(&skills, 0, &mut files);
            for f in files {
                let rel = f.strip_prefix(&skills).unwrap_or(&f).to_string_lossy().to_string();
                let parts: Vec<&str> = rel.split('/').collect();
                let fix = match parts.as_slice() {
                    [file] if file.ends_with(".md") && !file.starts_with('.') && !file.to_ascii_lowercase().starts_with("readme") && !is_backup(file) => {
                        let target = skill_name(file.trim_end_matches(".md"));
                        if std::fs::symlink_metadata(skills.join(&target).join("SKILL.md")).is_ok() {
                            format!("`skills/{target}/SKILL.md` already exists: merge what you want into it or choose another name, then remove this file")
                        } else {
                            format!("put it in `skills/{target}/SKILL.md`")
                        }
                    }
                    [dir, file] if *file != "SKILL.md" && file.eq_ignore_ascii_case("skill.md") && !dir.starts_with('.') => {
                        let target = skill_name(dir);
                        if target == *dir {
                            format!("rename it `skills/{dir}/SKILL.md` (with `SKILL.md` in capitals)")
                        } else {
                            format!("put it in `skills/{target}/SKILL.md` (with `SKILL.md` in capitals)")
                        }
                    }
                    [dir, "SKILL.md"] if !dir.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !dir.starts_with('.') => format!("rename the folder `skills/{}`", skill_name(dir)),
                    _ => continue,
                };
                let fix = if s.layer == Layer::Team { ask_the_team(&fix) } else { fix };
                out.push(Unused { name: f.display().to_string(), why: "it is not where a skill is read from: `skills/<name>/SKILL.md`, the name in lowercase letters, digits and hyphens".into(), fix });
            }
        }
        for i in self.l.items.iter().filter(|i| i.kind == Kind::Skill && i.layer != Layer::Org) {
            for r in i.roles.iter().filter(|r| !SERVED_ROLES.contains(&r.as_str())) {
                let did = self.names.role(r).map(|id| format!("; did you mean `{id}`?")).unwrap_or_default();
                out.push(Unused { name: i.name.clone(), why: format!("it names the role `{r}`, and no role is called that{did}"), fix: format!("correct `roles` in {}", self.file(i)) });
            }
        }
        out
    }

    /// The sources in use, one line each. The names here are the ones `bundle remove` and `off` take.
    fn levels(&self) -> Vec<(&delphi_layers::Source, String)> {
        let served = self.l.sources.iter().filter(|s| s.status == Status::Served && !self.not_here(s));
        let line = |s: &delphi_layers::Source| {
            let what = match s.layer {
                Layer::Org if self.l.pins.bundles.iter().any(|p| p.package && p.name == s.label) => "findings someone sent you",
                Layer::Org => "your organisation",
                Layer::Team => "your team",
                Layer::User => "your own files",
            };
            let signer = s.signer.as_ref().map(|k| format!(", signed by {k}")).unwrap_or_default();
            format!("{}: {what}, {}{signer}", s.label, clean(&s.detail))
        };
        served.map(|s| (s, line(s))).collect()
    }

    fn all(&self, ctx: &Ctx, here: &Path, place: &Place) -> Outcome {
        let mut text = format!("{}\n", place.status_line());
        text.push_str(&self.organisation.status_line().unwrap_or_else(|| "organisation: none is installed".into()));
        text.push('\n');
        let mut unused = self.unused();

        let config = crate::cli::config_path(ctx);
        let files = [config.clone(), place.folder().map(|f| f.join(crate::project::FILE)), Some(crate::run_tests::project_at(here).join(crate::change_file::FILE))];
        let mut settings: Vec<(String, String, PathBuf)> = Vec::new();
        for path in files.into_iter().flatten().filter(|p| p.exists()) {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| t.parse::<toml::Table>().map_err(|e| e.message().to_string())) {
                Ok(table) => {
                    flat("", &table, &mut |k, v| settings.push((k, v, path.clone())));
                    if config.as_deref() == Some(path.as_path()) && table.get("library").is_some_and(|v| !v.is_str()) && !unused.iter().any(|u| u.name == path.display().to_string()) {
                        unused.push(Unused { name: path.display().to_string(), why: format!("cannot read {}: `library` must be text", path.display()), fix: "correct `library` in the settings file".into() });
                    }
                }
                Err(e) => {
                    // Delphi 0.7's project file is moved, never removed (LIB-19): the place says how.
                    let fix = if matches!(place, Place::Unreadable { path: at, .. } if *at == path) { place.next() } else { "correct or remove that file".into() };
                    unused.push(Unused { name: path.display().to_string(), why: format!("it cannot be read: {e}"), fix });
                }
            }
        }
        text.push_str("\nSettings\n");
        text.extend(settings.iter().map(|(k, v, p)| format!("  {} = {}  ({})\n", clean(k), clean(v), p.display())));
        none(&mut text, settings.is_empty());

        let served = self.levels();
        text.push_str("\nOther levels in use\n");
        text.extend(served.iter().map(|(_, line)| format!("  {line}\n")));
        none(&mut text, served.is_empty());

        let shipped: Vec<String> = self.r.skills().unwrap_or_default().into_iter().map(|s| s.name).collect();
        let mut skills: Vec<&Item> = self.l.items.iter().filter(|i| i.kind == Kind::Skill && self.l.reaches(i)).collect();
        skills.sort_by(|a, b| a.bare.cmp(&b.bare).then(a.layer.cmp(&b.layer)));
        text.push_str("\nSkills other levels bring\n");
        for i in &skills {
            let mut line = format!("  {}: {}", i.name, level(i.layer, &i.source));
            let mut replaces = self.l.replaced(i);
            if shipped.contains(&i.bare) {
                replaces.push(format!("core:{}", i.bare));
            }
            if !replaces.is_empty() {
                line.push_str(&format!("; replaces {}", replaces.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")));
            }
            text.push_str(&format!("{line}\n"));
        }
        none(&mut text, skills.is_empty());

        let specialists: Vec<&Item> = self.l.items.iter().filter(|i| i.kind == Kind::Agent && self.l.reaches(i)).collect();
        text.push_str("\nSpecialists other levels bring\n");
        text.extend(specialists.iter().map(|i| format!("  {}: {}, works as {}\n", i.name, level(i.layer, &i.source), i.host_role.as_deref().unwrap_or("?"))));
        none(&mut text, specialists.is_empty());

        text.push_str("\nWhat roles get from other levels\n");
        let mut roles = Vec::new();
        for role in SERVED_ROLES {
            let p = delphi_layers::resolve_loaded(role, "", &self.l);
            let guidance: Vec<String> = p.sections.iter().map(|g| level(g.item.layer, &g.item.source)).collect();
            let named: Vec<&String> = p.skills.iter().chain(&p.agents).map(|i| &i.name).collect();
            let mut parts: Vec<String> = (!guidance.is_empty()).then(|| guidance.join(", then ")).into_iter().collect();
            parts.extend((!named.is_empty()).then(|| format!("named to it: {}", named.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "))));
            if !parts.is_empty() {
                text.push_str(&format!("  {role}: {}\n", parts.join("; ")));
                roles.push(json!({"role": role, "guidance": p.sections.iter().map(|g| &g.item.name).collect::<Vec<_>>(), "named": named}));
            }
        }
        none(&mut text, roles.is_empty());

        text.push_str("\nNot used\n");
        text.extend(unused.iter().map(|u| format!("  {}\n", u.line())));
        none(&mut text, unused.is_empty());

        let data = json!({
            "project": place.status_line(),
            "organisation": self.organisation.data(),
            "settings": settings.iter().map(|(k, v, p)| json!({"name": k, "value": v, "file": p})).collect::<Vec<_>>(),
            "levels": served.iter().map(|(s, _)| json!({"name": s.label, "level": s.layer.as_str(), "detail": s.detail, "folder": s.dir, "signer": s.signer, "hash": s.hash})).collect::<Vec<_>>(),
            "skills": skills.iter().map(|i| json!({"name": i.name, "level": i.layer.as_str()})).collect::<Vec<_>>(),
            "specialists": specialists.iter().map(|i| json!({"name": i.name, "level": i.layer.as_str(), "works_as": i.host_role})).collect::<Vec<_>>(),
            "roles": roles,
            "not_used": unused.iter().map(|u| json!({"name": u.name, "reason": u.why, "do": u.fix})).collect::<Vec<_>>(),
        });
        let n = unused.len();
        Outcome {
            text,
            verdict: if n > 0 { format!("what applies here; {n} not used, each named under \"Not used\"") } else { "what applies here; nothing is switched off, set aside or refused".into() },
            next: "run `delphi settings show <skill or role>` for each level's file of one".into(),
            data,
            word: (n > 0).then_some("noted"),
            ..Default::default()
        }
    }

    /// Every file of this kind and name, from general to specific, with what became of it.
    fn files_of(&self, kind: Kind, bare: &str) -> Vec<(Layer, String, String)> {
        let mut out: Vec<(Layer, String, String)> = Vec::new();
        for i in self.l.items.iter().chain(&self.l.hidden).filter(|i| i.kind == kind && i.bare == bare) {
            let state = if !self.l.reaches(i) {
                let u = self.elsewhere(&i.source);
                format!("not used here: {}. {}", u.why, capital(&u.fix))
            } else if let Some(s) = self.l.shadowed.iter().find(|s| s.hidden == i.name && s.id == format!("{}/{bare}", kind.as_str())) {
                format!("does not hold: `{}` does", s.used)
            } else {
                String::new()
            };
            out.push((i.layer, format!("{}: {}", i.name, self.file(i)), state));
        }
        for i in self.l.off.iter().filter(|i| i.kind == kind && i.bare == bare) {
            let by = self.l.pins.off_by(&i.name).or_else(|| self.l.pins.off_by(&i.source)).unwrap_or(&i.name);
            out.push((i.layer, format!("{}: {}", i.name, self.file(i)), format!("not used: you switched it off. {}", capital(&self.off(by).fix))));
        }
        let rel = match kind {
            Kind::Skill => format!("skills/{bare}/SKILL.md"),
            Kind::Agent => format!("agents/{bare}.md"),
            Kind::Guidance => format!("roles/{bare}.md"),
        };
        for r in self.l.refused.iter().filter(|r| r.rel == rel || r.rel == format!("behavior/{rel}")) {
            if let Some(layer) = r.layer {
                let u = self.refused(r);
                let label = r.name.split(':').next().unwrap_or_default();
                let at = self.path(layer, label, &r.rel).map_or_else(|| r.rel.clone(), |p| p.display().to_string());
                if let Some(by) = self.l.pins.off_by(&r.name).or_else(|| self.l.pins.off_by(label)) {
                    out.push((layer, format!("{label}:{bare}: {at}"), format!("not used: you switched it off. {}", capital(&self.off(by).fix))));
                    continue;
                }
                out.push((layer, format!("{label}:{bare}: {at}"), format!("refused: {}. {}", clean(&u.why), capital(&u.fix))));
            }
        }
        out.sort_by_key(|x| x.0);
        out
    }

    fn one(&self, name: &str, role: Option<String>) -> Outcome {
        // A full name out of the list finds every level's file of that name.
        let bare = name.rsplit(':').next().unwrap_or(name);
        let mut text = String::new();
        let mut data = json!({});
        let row = |text: &mut String, rows: &mut Vec<Value>, what: &str, state: &str| {
            text.push_str(&format!("  {}\n    {}\n", clean(what), clean(state)));
            rows.push(json!({"file": what, "state": state}));
        };

        // `skill <name>` prints the file that holds here, from the most specific level (LAYER-15).
        let own = self.r.dir.join(format!("skills/{bare}/SKILL.md"));
        let shipped = self.r.skill(bare, None).is_ok();
        let theirs = self.files_of(Kind::Skill, bare);
        if shipped || !theirs.is_empty() {
            let mut rows = Vec::new();
            let holder = self.l.holding(bare);
            text.push_str(&format!("Skill `{bare}`, from general to specific\n"));
            if shipped {
                let state = match holder {
                    Some(h) => format!("does not hold: `{}` does; `delphi skill core:{bare}` prints it alone", h.name),
                    None => format!("holds: `delphi skill {bare}` prints it"),
                };
                row(&mut text, &mut rows, &format!("core:{bare}: {}", own.display()), &state);
            }
            for (_, what, state) in &theirs {
                let full = what.split(": ").next().unwrap_or_default();
                let state = match state.as_str() {
                    "" => format!("holds: `delphi skill {bare}` prints it"),
                    lost if lost.starts_with("does not hold") => format!("{lost}; `delphi skill {full}` prints it alone"),
                    other => other.to_string(),
                };
                row(&mut text, &mut rows, what, &state);
            }
            data["skill"] = json!(rows);
        }
        let gap = |text: &str| if text.is_empty() { "" } else { "\n" };
        let agents = self.files_of(Kind::Agent, bare);
        if !agents.is_empty() {
            let mut rows = Vec::new();
            text.push_str(&format!("{}Specialist `{bare}`\n", gap(&text)));
            for (_, what, state) in &agents {
                let state = if state.is_empty() { format!("holds under its full name: `delphi role {}` prints it", what.split(": ").next().unwrap_or_default()) } else { state.clone() };
                row(&mut text, &mut rows, what, &state);
            }
            data["specialist"] = json!(rows);
        }
        let role = role.filter(|r| SERVED_ROLES.contains(&r.as_str()));
        if let Some(role) = &role {
            let mut rows = Vec::new();
            text.push_str(&format!("{}Role `{role}`, from general to specific\n", gap(&text)));
            row(&mut text, &mut rows, &format!("core:{role}: {}", self.r.dir.join(format!("roles/{role}/AGENT.md")).display()), "holds: Delphi's own instructions, given first and unchanged");
            let mut p = delphi_layers::resolve_loaded(role, "", &self.l);
            p.missing.extend(self.gone.clone());
            p.missing.extend(self.organisation.missing(role, &self.l, &p.missing));
            p.missing.extend(crate::triggers::refused_for(&self.r, role, &self.l, &p.missing));
            let given = &p.sections;
            for (_, what, state) in self.files_of(Kind::Guidance, role) {
                let state = match given.iter().find(|g| state.is_empty() && what.starts_with(&format!("{}: ", g.item.name))) {
                    Some(g) if g.left_out.is_empty() => "holds: given whole".to_string(),
                    Some(g) => format!("given without {}", g.left_out.iter().map(|(h, by)| format!("its section \"{h}\", which `{by}` has too")).chain(g.doubtful.iter().map(|(l, h)| format!("the line \"{l}\" in its section \"{h}\""))).collect::<Vec<_>>().join(" and ")),
                    None => state,
                };
                row(&mut text, &mut rows, &what, &state);
            }
            // What else its worker is told of: a level that was set aside, a folder that cannot be read.
            let unused = self.unused();
            for (name, why) in p.missing.iter().filter(|(name, _)| !rows.iter().any(|r| r["file"].as_str().is_some_and(|f| f.starts_with(&format!("{name}: "))))).collect::<Vec<_>>() {
                let fix = unused.iter().find(|u| u.name == *name).map(|u| capital(&u.fix)).unwrap_or_default();
                row(&mut text, &mut rows, name, &format!("not used: {}. {fix}", clean(why).trim_end_matches('.')));
            }
            data["role"] = json!(rows);
        }
        if text.is_empty() {
            // Any other name out of the list: a level, or one thing that is not used.
            let unused = self.unused();
            let mut lines: Vec<String> = self.levels().into_iter().filter(|(s, _)| s.label == name).map(|(_, l)| l).collect();
            lines.extend(unused.iter().filter(|u| clean(&u.name) == clean(name)).map(|u| format!("not used: {}", u.line())));
            if lines.is_empty() {
                return fail(2, format!("nothing here is called `{}`", clean(name)), LIST);
            }
            text = lines.iter().map(|l| format!("{l}\n")).collect();
            return Outcome { text, verdict: format!("what `{}` is here", clean(name)), next: LIST.into(), data: json!({"lines": lines}), ..Default::default() };
        }
        let next = match (role, agents.first()) {
            (Some(role), _) => format!("run `delphi role {role} --added` to read what the other levels add"),
            (None, Some(_)) => "read one with `delphi role <its name above>`".into(),
            _ => "read one with `delphi skill <its name above>`".into(),
        };
        Outcome { text, verdict: format!("each level's file for `{}`", clean(name)), next, data, ..Default::default() }
    }
}

/// What to do about a file of the team's: its clone is not for the operator to edit.
fn ask_the_team(fix: &str) -> String {
    format!("ask the team to mend it (`delphi share verify` shows how its files stand): {fix}")
}

/// A name a skill may have, made from one it may not: lowercase letters, digits and hyphens.
fn skill_name(said: &str) -> String {
    let mut out = String::new();
    for c in said.to_lowercase().chars() {
        let c = if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' };
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    let name: String = out.trim_matches('-').chars().take(64).collect();
    if name.is_empty() { "skill".into() } else { name }
}

/// An editor's copy of a file: not a file anyone meant.
fn is_backup(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or_default();
    ["~", ".bak", ".orig", ".swp", ".tmp"].iter().any(|e| name.ends_with(e))
}

/// Every regular file under `dir`, a few folders deep; links are not followed.
fn files_under(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    // A linked folder is never followed, the one at the top included.
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<_> = entries.flatten().collect();
    all.sort_by_key(|e| e.file_name());
    for e in all {
        match e.file_type() {
            Ok(t) if t.is_file() => out.push(e.path()),
            Ok(t) if t.is_dir() && depth < 3 => files_under(&e.path(), depth + 1, out),
            _ => {}
        }
    }
}

fn none(text: &mut String, empty: bool) {
    if empty {
        text.push_str("  none\n");
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// Every value of a settings file under its whole name, `carriers.<name>.model`.
fn flat(at: &str, table: &toml::Table, put: &mut dyn FnMut(String, String)) {
    for (k, v) in table {
        let name = if at.is_empty() { k.clone() } else { format!("{at}.{k}") };
        match v {
            toml::Value::Table(t) => flat(&name, t, put),
            v => put(name, v.to_string()),
        }
    }
}
