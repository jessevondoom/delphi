//! Role cards (`specs/041` §14 items 1 to 3): a short card for each candidate of `search_agent_registry`, so the orchestrator can
//! choose among near neighbours without reading a whole pack.
//!
//! A card is built only from the agent's front matter: its `role:` line (`purpose`), its `dispatch_when`, its `not_for` list and
//! at most [`SKILLS`] skill names in manifest order. It is at most [`MAX_BYTES`] bytes as JSON; a longer field is cut and the cut
//! is marked (`cut: true`, the text ending in [`CUT`]). A card is quoted, length-capped untrusted data like a summary (§4.2): it
//! carries no instructions, no scope and no tool list, and a bundle agent's card names its bundle.
//!
//! **A card steers choice, never eligibility.** What the orchestrator may dispatch, and what a dispatched agent receives, are
//! decided by `dispatch_agent`'s registry check, the agent's host role and the daemon's taint rules (§4.3, I-1). None of those
//! read this module (a test in `role_cards_tests.rs` holds it).

use crate::agent_registry::{self as ar, Query, RegEntry};
use crate::embed::Embedder;
use crate::route_any::RoleRow;
use crate::workspace::WorkspacePaths;
use delphi_bundle::{load, registry as reg};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The most bytes a card takes, as the JSON object it is returned as.
pub const MAX_BYTES: usize = 400;
/// The most skill names a card lists.
pub const SKILLS: usize = 3;
/// The mark at the end of a cut field.
pub const CUT: &str = "…";
/// A field is never cut below this many characters; past that, list items go first.
const MIN_FIELD: usize = 16;

/// One card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// The `role:` line.
    pub purpose: String,
    pub dispatch_when: String,
    pub not_for: Vec<String>,
    /// At most [`SKILLS`], in manifest order.
    pub skills: Vec<String>,
    /// The bundle a bundle agent comes from; `None` for a canonical role.
    pub bundle: Option<String>,
}

/// A Unicode format character (general category Cf): zero-width, joiners, the bidi embeddings, overrides and isolates, the byte
/// order mark, the interlinear and tag characters. Invisible on screen, so a card or a summary drops them (red-team read t_0212).
pub fn is_format_char(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2 | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
        | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}

/// Text as a card shows it: one plain line, control characters turned to spaces, format characters dropped, and a trailing
/// [`CUT`] mark the author wrote spelled `...`, so only a cut this module makes ends in the mark (the `cut` flag stays the
/// authority either way).
fn plain(text: &str) -> String {
    let t: String = text.chars().filter(|c| !is_format_char(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    match t.strip_suffix(CUT) {
        Some(head) => format!("{head}..."),
        None => t,
    }
}

/// Bundle text as the card shows it: one plain line, or nothing when it fails the registry's text check (withheld, never used).
fn bundle_text(text: &str) -> String {
    let t = plain(text);
    if reg::refuse_text(&t).is_some() {
        String::new()
    } else {
        t
    }
}

/// `s` cut to `chars` characters, the last of them the mark.
fn cut(s: &str, chars: usize) -> String {
    let mut out: String = s.chars().take(chars.saturating_sub(1)).collect();
    out.push_str(CUT);
    out
}

impl Card {
    fn render(&self, was_cut: bool) -> Value {
        let mut v = json!({"purpose": self.purpose, "dispatch_when": self.dispatch_when, "not_for": self.not_for, "skills": self.skills});
        if let Some(b) = &self.bundle {
            v["bundle"] = json!(b);
        }
        if was_cut {
            v["cut"] = json!(true);
        }
        v
    }

    /// The card as returned: at most [`MAX_BYTES`] bytes of JSON. When it would be longer, the longest text is shortened, one
    /// step at a time, down to [`MIN_FIELD`] characters, then `not_for` items and skill names are dropped from the end; a cut text
    /// ends in [`CUT`], and a card that lost anything says `cut: true`.
    pub fn to_json(&self) -> Value {
        let full = self.render(false);
        if full.to_string().len() <= MAX_BYTES {
            return full;
        }
        let mut c = self.clone();
        loop {
            let v = c.render(true);
            let len = v.to_string().len();
            if len <= MAX_BYTES {
                return v;
            }
            let over = len - MAX_BYTES;
            if c.shorten_longest(over, MIN_FIELD) || c.not_for.pop().is_some() || c.skills.pop().is_some() || c.shorten_longest(over, 1) {
                continue;
            }
            // Every text is one character: nothing more can go. Not reached with the field limits the registry sets.
            return v;
        }
    }

    /// Shorten the longest text above `floor` characters by about `over` (at least one character, never below `floor`).
    /// Only called on a card being cut; a source text never ends in [`CUT`] ([`plain`]), so a field ending in it was cut here.
    fn shorten_longest(&mut self, over: usize, floor: usize) -> bool {
        let mut fields: Vec<&mut String> = vec![&mut self.purpose, &mut self.dispatch_when];
        fields.extend(self.not_for.iter_mut());
        let Some(f) = fields.into_iter().filter(|f| f.chars().count() > floor).max_by_key(|f| f.chars().count()) else { return false };
        let n = f.chars().count();
        let to = n.saturating_sub(over).max(floor).min(n - 1);
        let base: String = f.strip_suffix(CUT).unwrap_or(f.as_str()).to_string();
        *f = cut(&base, to);
        true
    }
}

/// A canonical role's card, from its manifest's front matter as `list_roles` reads it.
pub fn of_role(r: &RoleRow) -> Card {
    Card {
        purpose: plain(&r.purpose),
        dispatch_when: plain(&r.dispatch_when),
        not_for: r.not_for.iter().map(|t| plain(t)).filter(|t| !t.is_empty()).collect(),
        skills: r.skills.iter().take(SKILLS).map(|s| plain(s)).collect(),
        bundle: None,
    }
}

/// The front matter of a Markdown document as YAML, if it has any. The body is never read.
fn front_matter(text: &str) -> Option<serde_yaml::Mapping> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n").or_else(|| rest.strip_suffix("\n---").map(|s| s.len()))?;
    match serde_yaml::from_str::<serde_yaml::Value>(&rest[..end]).ok()? {
        serde_yaml::Value::Mapping(m) => Some(m),
        _ => None,
    }
}

fn fm_str(m: &serde_yaml::Mapping, k: &str) -> Option<String> {
    m.get(serde_yaml::Value::String(k.into())).and_then(|v| v.as_str()).map(String::from)
}

fn fm_list(m: &serde_yaml::Mapping, k: &str) -> Vec<String> {
    match m.get(serde_yaml::Value::String(k.into())) {
        Some(serde_yaml::Value::Sequence(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(serde_yaml::Value::String(s)) => s.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        _ => Vec::new(),
    }
}

/// A bundle agent's card, from the front matter of its verified `agents/<name>.md` (`role:`, `dispatch_when`, `skills`, and
/// the first line of `description` when there is no `role:`) and the `not_for` the registry already checked. Text that fails the
/// registry's check is withheld. The document's body, its `tools` and its `delphi-role` never reach a card.
pub fn of_bundle_agent(doc: Option<&str>, e: &RegEntry) -> Card {
    let fm = doc.and_then(front_matter).unwrap_or_default();
    let purpose = fm_str(&fm, "role").or_else(|| fm_str(&fm, "description").map(|d| reg::first_line(&d).to_string())).unwrap_or_default();
    Card {
        purpose: bundle_text(&purpose),
        dispatch_when: bundle_text(&fm_str(&fm, "dispatch_when").unwrap_or_default()),
        not_for: e.not_for.iter().map(|t| bundle_text(t)).filter(|t| !t.is_empty()).collect(),
        skills: fm_list(&fm, "skills").iter().map(|s| bundle_text(s)).filter(|s| !s.is_empty() && reg::tag_problem(s).is_none()).take(SKILLS).collect(),
        bundle: Some(e.bundle.clone()),
    }
}

/// The cards of `entries`, read from the active bundles' verified caches; an agent whose document cannot be read gets a card
/// from what the registry holds (its `not_for` and its bundle).
pub fn bundle_cards(ws: &WorkspacePaths, entries: &[&RegEntry]) -> BTreeMap<String, Card> {
    let active = delphi_core::bundles::active_entries(&ws.dir);
    entries
        .iter()
        .map(|e| {
            let doc = active.iter().find(|b| b.name == e.bundle).and_then(|b| load::read_verified(&crate::bundle_load::cache_of(ws, b), &b.hash, &format!("agents/{}.md", e.agent)).ok());
            (e.target.clone(), of_bundle_agent(doc.as_deref(), e))
        })
        .collect()
}

/// One canonical role's card in a `role_cards: "canonical"` answer.
#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalCard {
    pub target: String,
    pub role: String,
    /// The ranking's score when a query was given and the role scored; `None` otherwise.
    pub score: Option<f32>,
    /// The example part, when example scoring is on.
    pub example: Option<f32>,
    pub card: Card,
}

/// One card for every canonical role (§14 item 3): ranked by `query` when one is given (roles the query does not reach follow,
/// in roster order), in roster order when it is not. No limit applies.
pub fn canonical(roles: &[RoleRow], query: Option<&str>, emb: Option<&dyn Embedder>, examples: Option<&crate::route_examples::Examples>) -> Vec<CanonicalCard> {
    let place = |e: &RegEntry| roles.iter().position(|r| r.id == e.host_role).unwrap_or(usize::MAX);
    let mut order: Vec<(String, Option<f32>, Option<f32>)> = Vec::new();
    if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
        let pool = crate::route_any::canonical_entries(roles);
        let text = crate::route_any::normal_query(q);
        let ranked = ar::rank_upto(&pool, &Query { text: &text, limit: usize::MAX, ..Default::default() }, emb, &place, usize::MAX);
        match examples {
            Some(set) => {
                let scorer = crate::route_examples::Scorer::new(set, &text, emb);
                for (c, p) in crate::route_examples::apply(ranked, &pool, &text, &scorer, &place, usize::MAX) {
                    order.push((c.entry.host_role.clone(), Some(c.score), Some(p)));
                }
            }
            None => order.extend(ranked.into_iter().map(|c| (c.entry.host_role.clone(), Some(c.score), None))),
        }
    }
    for r in roles {
        if !order.iter().any(|(id, _, _)| *id == r.id) {
            order.push((r.id.clone(), None, examples.map(|_| 0.0)));
        }
    }
    order
        .into_iter()
        .filter_map(|(id, score, example)| {
            let r = roles.iter().find(|r| r.id == id)?;
            Some(CanonicalCard { target: format!("role:{}", r.id), role: r.id.clone(), score, example, card: of_role(r) })
        })
        .collect()
}

#[cfg(test)]
#[path = "role_cards_tests.rs"]
mod tests;
