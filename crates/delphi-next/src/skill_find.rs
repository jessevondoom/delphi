//! `skill find` and `skill list` (SKILL-14, SKILL-15): how a person or an orchestrator finds a skill among many. Plain word match in code:
//! no model, no network, no cache. The words come from `recall::words`, the same splitter `recall brief` uses; this module adds only a
//! list of sentence words to skip and a light suffix strip, so that "promised" meets "promise". A result is a suggestion, never a
//! trigger row (SKILL-3, SKILL-6).

use crate::cli::{fail, Ctx, Outcome};
use crate::roles::{Release, Skill, SERVED_ROLES};
use delphi_layers::{Choice, Kind, Layer};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The most skills one search prints.
pub const MAX_FOUND: usize = 5;

/// Words of an ordinary request that say nothing about the task. `recall::words` has removed the articles and prepositions already.
pub(crate) const SENTENCE_WORDS: &str = "
about after again all already also am another any anybody are because been before being between but can could did didn do does
doesn don each every everything get give go had has have he help her here him his how if into its just keep let like make makes
making many may me might more most much must my need needs next no nobody not now once one only other our out over own please
really same say see several she should so some someone something still such take tell than that their them then there these they
thing this those three through too two up us use used uses using very want was we were what when where which while who why will
without would you your
";

/// Where a word was found, best first, with its weight.
const FIELDS: [(&str, usize); 3] = [("name", 3), ("description", 2), ("when to use", 1)];

/// A word without its common English ending, so that forms of one word meet. Deliberately small: it never looks up anything.
pub(crate) fn stem(word: &str) -> String {
    let mut w = word;
    for (end, least) in [("ations", 4), ("ation", 4), ("ings", 4), ("ing", 4), ("ies", 3), ("ed", 3), ("es", 3), ("ly", 4), ("s", 3), ("e", 3), ("y", 3)] {
        if let Some(rest) = word.strip_suffix(end) {
            if rest.len() >= least && !(end == "s" && rest.ends_with('s')) {
                w = rest;
                break;
            }
        }
    }
    let b = w.as_bytes();
    // "planned" and "plan": undo the doubled consonant an ending added.
    if w.len() < word.len() && b.len() > 3 && b[b.len() - 1] == b[b.len() - 2] && !matches!(b[b.len() - 1], b'l' | b's' | b'e') {
        w = &w[..w.len() - 1];
    }
    w.trim_end_matches(['e', 'y']).to_string()
}

/// A "When to use" section without its "Not for ..." items: what a skill is not for must not attract that work.
fn wanted(when: &str) -> String {
    when.lines().skip(1).filter(|l| !l.trim_start_matches(['-', '*', ' ']).starts_with("Not ")).collect::<Vec<_>>().join("\n")
}

/// The words of `text` that can match, by stem, each with the form it was written in.
fn terms(text: &str) -> BTreeMap<String, String> {
    crate::recall::words(text).into_iter().filter(|w| !SENTENCE_WORDS.split_whitespace().any(|s| s == w)).map(|w| (stem(&w), w)).collect()
}

/// How much a word tells: the fewer skills use it, the more.
fn rarity(skills_with_it: usize) -> usize {
    match skills_with_it {
        0 => 0,
        1..=2 => 4,
        3..=5 => 3,
        6..=10 => 2,
        11..=20 => 1,
        _ => 0,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub description: String,
    /// Each matched word as the request wrote it, with the best field it was found in.
    pub why: Vec<(String, &'static str)>,
    pub for_role: bool,
    pub score: usize,
    pub layer: Option<Layer>,
}

/// The skills other layers add or replace, for the project at hand (LAYER-13, LAYER-15), and a line for what is left out.
fn added(ctx: &Ctx, r: &Release, shipped: &[Skill]) -> (Vec<Skill>, String) {
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| ".".into());
    // With no library there is nothing to add; the shipped skills need none. Where it cannot be read, that is said.
    let (_, place, stack) = match crate::cli::levels_at(ctx, r, &here) {
        Ok(found) => found,
        Err(e) if e == crate::cli::NO_LIBRARY => return Default::default(),
        Err(e) => return (Vec::new(), format!("Not looked in: added skills, because {}\n", crate::status::clean(&e))),
    };
    let choice = stack.choice.clone();
    let l = delphi_layers::load(&stack);
    let shipped_names: BTreeSet<&str> = shipped.iter().map(|s| s.name.as_str()).collect();
    let mut left: BTreeSet<&str> = BTreeSet::new();
    let mut out = Vec::new();
    for i in l.items.iter().filter(|i| i.kind == Kind::Skill) {
        if !l.reaches(i) {
            left.insert(&i.source);
            continue;
        }
        let (front, body) = crate::frontmatter::split(&i.text);
        let mut replaces = l.replaced(i);
        if shipped_names.contains(i.bare.as_str()) {
            replaces.push(format!("core:{}", i.bare));
        }
        out.push(Skill {
            name: i.name.clone(),
            description: crate::status::clean(front.text("description").unwrap_or("")),
            roles: i.roles.clone(),
            when: crate::roles::section_of(body, crate::roles::WHEN_TO_USE).unwrap_or_default(),
            layer: Some(i.layer),
            replaces,
        });
    }
    out.sort_by(|a, b| bare(&a.name).cmp(bare(&b.name)).then(a.name.cmp(&b.name)));
    let mut note = String::new();
    if let (false, Some((path, why))) = (left.is_empty(), place.broken()) {
        note = format!("Not looked in: the skills of {}, because the project's file {} cannot be read ({}) and it is not known which organisation the project names. Correct that file.\n", left.into_iter().collect::<Vec<_>>().join(", "), path.display(), crate::status::clean(why));
    } else if !left.is_empty() && choice != Choice::None {
        note = format!("Not looked in: the skills of {}, which this project does not name as its organisation (`delphi project start --organisation <name>`).\n", left.into_iter().collect::<Vec<_>>().join(", "));
    }
    for r in l.refused.iter().filter(|r| r.layer.is_none()) {
        note.push_str(&format!("Not looked in: added skills, because {}\n", crate::status::clean(&r.reason)));
    }
    for line in set_aside_in(&l) {
        note.push_str(&format!("Not looked in: {line}\n"));
    }
    (out, note)
}

/// The shipped skills that still hold, those other levels hold (replacing or adding), and any note on what was left out (LAYER-15).
fn effective(ctx: &Ctx, r: &Release) -> Result<(Vec<Skill>, Vec<Skill>, String), String> {
    let mut shipped = r.skills()?;
    let (more, note) = added(ctx, r, &shipped);
    let replaced: BTreeSet<&str> = more.iter().map(|s| bare(&s.name)).collect();
    shipped.retain(|s| !replaced.contains(s.name.as_str()));
    Ok((shipped, more, note))
}

/// One line for each level that is set aside and so adds no skill (LAYER-10): its name and why. A level the operator switched off is
/// not one of them.
pub(crate) fn set_aside_in(l: &delphi_layers::Loaded) -> Vec<String> {
    let mut seen = BTreeSet::new();
    l.sources
        .iter()
        .filter(|s| seen.insert((s.layer, s.label.clone())))
        .filter(|s| l.set_aside(s.layer, &s.label))
        .filter_map(|s| match &s.status {
            delphi_layers::Status::Skipped(why) => {
                let what = match s.layer {
                    Layer::Team => "your team".into(),
                    Layer::User => "your own files".into(),
                    Layer::Org => format!("the bundle `{}`", s.label),
                };
                Some(format!("{what}, which is set aside: {}", crate::status::clean(why)))
            }
            _ => None,
        })
        .collect()
}

/// Whose skill it is, in words.
fn whose(name: &str, layer: Option<Layer>) -> String {
    let source = name.split(':').next().unwrap_or_default();
    match layer {
        None => String::new(),
        Some(Layer::Org) => format!(" [from the organisation bundle `{source}`, not checked here]"),
        Some(Layer::Team) => " [from your team]".into(),
        Some(Layer::User) => " [your own]".into(),
    }
}

/// The name without the source it came from.
fn bare(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The best few skills for the words of a request, best first; equal scores put the named role's skills first, then go by name. How much a
/// word counts is worked out without the bundle's skills; a word only they use counts by how many of them use it (SKILL-14).
pub fn find(skills: &[Skill], text: &str, role: Option<&str>) -> Vec<Found> {
    let basis: Vec<Skill> = skills.iter().filter(|s| s.layer != Some(Layer::Org)).cloned().collect();
    find_with_basis(skills, &basis, text, role)
}

fn find_with_basis(skills: &[Skill], basis: &[Skill], text: &str, role: Option<&str>) -> Vec<Found> {
    let terms_of = |s: &Skill| [bare(&s.name).to_string(), s.description.clone(), wanted(&s.when)].map(|t| terms(&t).into_keys().collect::<BTreeSet<String>>());
    let fields: Vec<[BTreeSet<String>; 3]> = skills.iter().map(terms_of).collect();
    let base_fields: Vec<[BTreeSet<String>; 3]> = basis.iter().map(terms_of).collect();
    let asked: Vec<(String, String, usize)> = terms(text)
        .into_iter()
        .map(|(key, word)| {
            let base = base_fields.iter().filter(|f| f.iter().any(|set| set.contains(&key))).count();
            let org = || skills.iter().zip(&fields).filter(|(s, f)| s.layer == Some(Layer::Org) && f.iter().any(|set| set.contains(&key))).count();
            let n = if base > 0 { base } else { org() };
            (key, word, rarity(n))
        })
        .filter(|(_, _, weight)| *weight > 0)
        .collect();
    let mut out: Vec<Found> = skills
        .iter()
        .zip(&fields)
        .filter_map(|(s, f)| {
            let mut hits: Vec<(usize, String, &'static str)> = asked.iter().filter_map(|(key, word, weight)| f.iter().position(|set| set.contains(key)).map(|k| (weight * FIELDS[k].1, word.clone(), FIELDS[k].0))).collect();
            hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let score: usize = hits.iter().map(|h| h.0).sum();
            // One word found only in "When to use" is a stray shared word, not a suggestion.
            let enough = hits.len() > 1 || hits.first().is_some_and(|h| h.2 != FIELDS[2].0);
            enough.then(|| Found { name: s.name.clone(), description: s.description.clone(), why: hits.into_iter().map(|h| (h.1, h.2)).collect(), for_role: role.is_some_and(|r| s.roles.iter().any(|x| x == r)), score, layer: s.layer })
        })
        .collect();
    out.sort_by(|a, b| b.score.cmp(&a.score).then(b.for_role.cmp(&a.for_role)).then(a.name.cmp(&b.name)));
    out.truncate(MAX_FOUND);
    out
}

/// The refusal when `--role` names a role that is not served.
fn bad_role(role: Option<&str>) -> Option<Outcome> {
    role.filter(|r| !SERVED_ROLES.contains(r)).map(|r| fail(2, format!("no role `{}`", r), "run `delphi role list`"))
}

/// `skill find [--role <role>] [--task-file <file>] [--path <path>...] [<words>...]`.
pub fn run(ctx: &Ctx, r: &Release) -> Outcome {
    if let Some(o) = bad_role(ctx.role.as_deref()) {
        return o;
    }
    let mut text = ctx.args[1..].join(" ");
    if let Some(file) = &ctx.task_file {
        match std::fs::read_to_string(file) {
            Ok(t) => text = format!("{}\n{}", text, t),
            Err(e) => {
                return fail(2, format!("cannot read the task file {}: {}", file.display(), e), "pass a readable --task-file, or the task's words");
            }
        }
    }
    for p in &ctx.paths {
        text.push('\n');
        text.push_str(p);
    }
    if text.trim().is_empty() {
        return fail(2, "no task given to match", "run `delphi skill find <words of the task>` or pass --task-file <file>");
    }
    let all_shipped = match r.skills() {
        Ok(s) => s,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let (more, note) = added(ctx, r, &all_shipped);
    let replaced_non_org: BTreeSet<&str> = more.iter().filter(|s| s.layer != Some(Layer::Org)).map(|s| bare(&s.name)).collect();
    let basis: Vec<Skill> = all_shipped.iter().filter(|s| !replaced_non_org.contains(s.name.as_str())).cloned().chain(more.iter().filter(|s| s.layer != Some(Layer::Org)).cloned()).collect();
    let replaced: BTreeSet<&str> = more.iter().map(|s| bare(&s.name)).collect();
    let mut skills: Vec<Skill> = all_shipped.into_iter().filter(|s| !replaced.contains(s.name.as_str())).collect();
    skills.extend(more);
    let found = find_with_basis(&skills, &basis, &text, ctx.role.as_deref());
    let data = json!({"found": found.iter().map(|f| json!({"name": f.name, "layer": f.layer.map(Layer::as_str), "description": f.description, "matched": f.why.iter().map(|(w, field)| json!({"word": w, "in": field})).collect::<Vec<_>>(), "for_role": f.for_role, "read": read_command(&f.name)})).collect::<Vec<_>>()});
    if found.is_empty() {
        return Outcome {
            code: 0,
            text: note,
            verdict: "no skill matches these words".into(),
            next: "try the plain name of the work, or read `delphi skill list`; working without a skill is fine".into(),
            data,
            word: Some("noted"),
            exact: false,
        };
    }
    let mut out = String::new();
    for f in &found {
        let why: Vec<String> = f.why.iter().map(|(w, field)| format!("{} ({})", w, field)).collect();
        let role = if f.for_role { format!("; written for {}", ctx.role.as_deref().unwrap_or_default()) } else { String::new() };
        out.push_str(&format!("{}{}: {}\n  matched: {}{}\n  read: {}\n", f.name, whose(&f.name, f.layer), one_line(&f.description), why.join(", "), role, read_command(&f.name)));
    }
    out.push_str(&note);
    Outcome {
        code: 0,
        text: out,
        verdict: format!("{} of {} skills suggested by word match; a suggestion, not a rule", found.len(), skills.len()),
        next: "read the ones that fit, or pass their names to the worker".into(),
        data,
        word: None,
        exact: false,
    }
}

fn read_command(name: &str) -> String {
    format!("delphi skill show {}", name)
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `skill list [--role <role>]`: every skill once, as it holds here (LAYER-15), shipped skills grouped by role and those other levels
/// bring or replace listed with their source.
pub fn list(ctx: &Ctx, r: &Release) -> Outcome {
    let role = ctx.role.as_deref();
    if let Some(o) = bad_role(role) {
        return o;
    }
    let (skills, more, note) = match effective(ctx, r) {
        Ok(s) => s,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let shown: Vec<&Skill> = skills.iter().filter(|s| role.is_none_or(|r| s.roles.iter().any(|x| x == r))).collect();
    let group = |s: &Skill| role.map(str::to_string).or_else(|| s.roles.iter().find(|x| SERVED_ROLES.contains(&x.as_str())).cloned()).unwrap_or_default();
    let mut text = String::new();
    for g in SERVED_ROLES.iter().copied().chain([""]) {
        let mine: Vec<&&Skill> = shown.iter().filter(|s| group(s) == g).collect();
        if mine.is_empty() {
            continue;
        }
        text.push_str(&format!("{} ({})\n", if g.is_empty() { "no role named" } else { g }, mine.len()));
        for s in mine {
            text.push_str(&format!("  {:<34} {}\n", s.name, crate::markers::short(&s.description)));
        }
    }
    let total_shipped = skills.len() + more.iter().filter(|s| s.replaces.iter().any(|x| x.starts_with("core:"))).count();
    let more: Vec<&Skill> = more.iter().filter(|s| role.is_none_or(|r| s.roles.iter().any(|x| x == r))).collect();
    if !more.is_empty() {
        text.push_str(&format!("added ({})\n", more.len()));
        for s in &more {
            let rep = if s.replaces.is_empty() { String::new() } else { format!(" (replaces {})", s.replaces.join(", ")) };
            text.push_str(&format!("  {:<34} {}{}{}\n", s.name, crate::markers::short(&s.description), whose(&s.name, s.layer), rep));
        }
    }
    text.push_str(&note);
    let data = json!({"skills": shown.iter().chain(&more).map(|s| json!({"name": s.name, "layer": s.layer.map(Layer::as_str), "replaces": s.replaces, "description": s.description, "roles": s.roles})).collect::<Vec<_>>()});
    let replaced_core = more.iter().filter(|s| s.replaces.iter().any(|x| x.starts_with("core:"))).count();
    let mut verdict = match role {
        None => format!("{} skills ship", total_shipped),
        Some(r) => format!("{} of {} skills name the role {}", shown.len(), total_shipped, r),
    };
    if !more.is_empty() {
        if replaced_core == 0 {
            verdict.push_str(&format!(", {} more are added", more.len()));
        } else if more.len() == replaced_core {
            verdict.push_str(&format!(", {} replaced by other levels", replaced_core));
        } else {
            verdict.push_str(&format!(", {} replaced and {} more added", replaced_core, more.len() - replaced_core));
        }
    }
    Outcome { code: 0, text, verdict, next: "run `delphi skill find <words of the task>`, or `delphi skill show <name>`".into(), data, word: None, exact: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_14_forms_of_a_word_share_a_stem_and_sentence_words_are_skipped() {
        for (a, b) in [("promised", "promise"), ("tests", "testing"), ("planned", "plan"), ("audiences", "audience"), ("strategy", "strategies"), ("summaries", "summary"), ("decided", "decide")] {
            assert_eq!(stem(a), stem(b), "{a} {b}");
        }
        assert_ne!(stem("press"), stem("pre"));
        assert_ne!(stem("better"), stem("bets"));
        assert!(terms("what should we do about this, please?").is_empty());
    }
}
