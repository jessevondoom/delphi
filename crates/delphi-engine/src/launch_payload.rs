//! The payload and the display of a dispatch (`specs/058` §24.14 E3-2 items 1 and 5, §24.8 P0-2(b) and (c) as §24.20.2 item 4
//! leaves them; slice E3-S3).
//!
//! A dispatch from a turn that read below the acting threshold has two kinds of data, and they never mix:
//!
//! - **[`Payload`]**: what the child receives. Only the operator's verbatim words ([`OperatorWords`]), the objective Delphi built
//!   ([`DeliphiObjective`]), Delphi-written pointer ids ([`PointerId`]) and the role ([`RoleName`]). Nothing else has a type that
//!   [`PayloadBuilder`] accepts.
//! - **[`Display`]**: what the operator reads. The reader's note ([`DisplayNote`]), readable source names ([`SourceName`]), tiers and
//!   the grant set. It is shown "shown to you, not sent to the child", and it has no path into a launch.
//!
//! The separation is by type: the display types do not convert into the payload types, and [`Display`] has no method that returns a
//! payload field's setter. A [`Display`] is made *from* a [`Payload`], so its objective is the payload's, character for character.
//! The launch card and E7's dispatch line (§24.20.3) render only from a [`Display`]: the objective, the scope line, the start tier
//! and the source names are all accessors here, so E7 never reaches into the payload.
//!
//! The one thing that cannot be a type is the origin of a string, so the constructors are the audit points: a [`DeliphiObjective`]
//! comes from [`DeliphiObjective::for_operator`] (a template over the operator's words and pointer ids) or, on a turn that read
//! nothing below the threshold, [`DeliphiObjective::from_clean_turn`] (the planner's text, which keeps the turn's tier).
//!
//! ```compile_fail
//! use delphi_engine::launch_payload::{DisplayNote, PayloadBuilder};
//! // The builder takes no display type.
//! let note = DisplayNote::new("from a page");
//! let _ = PayloadBuilder::new().objective(note);
//! ```

use delphi_core::provenance::Tier;
use serde_json::{json, Value};

/// The label the card shows beside the reader's note.
pub const NOTE_LABEL: &str = "shown to you, not sent to the child";
const NAME_MAX: usize = 80;
const POINTER_MAX: usize = 128;

/// The operator's own words for this turn, verbatim. Only the daemon's record of the operator's line makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorWords(String);
impl OperatorWords {
    /// The words as the operator typed them (taken from the turn's own record, never from a reader's output).
    pub fn verbatim(text: &str) -> Self {
        Self(text.to_string())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A Delphi-written id of a pointer or a source: a short token with no space or control character.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PointerId(String);
impl PointerId {
    /// `None` for anything that is not an id: empty, too long, or holding whitespace or a control character.
    pub fn delphi_written(id: &str) -> Option<Self> {
        let ok = !id.is_empty() && id.len() <= POINTER_MAX && !id.chars().any(|c| c.is_whitespace() || c.is_control());
        ok.then(|| Self(id.to_string()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The role of the child, one of Delphi's closed list (the caller checks the list; this holds the name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleName(String);
impl RoleName {
    pub fn from_roster(role: &str) -> Option<Self> {
        let ok = !role.is_empty() && role.len() <= 64 && role.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        ok.then(|| Self(role.to_string()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The objective the child receives, built by Delphi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliphiObjective(String);
impl DeliphiObjective {
    /// For a turn that read below the acting threshold: the operator's words are the instruction, then Delphi's pointer lines. The
    /// reader's note is not an input, so it cannot be in the result (E3-2 item 5).
    pub fn for_operator(operator: &OperatorWords, pointers: &[PointerId]) -> Self {
        Self(format!("The operator's own words, which are your instruction:\n{}{}", operator.as_str(), pointer_lines(pointers)))
    }
    /// For a turn that read nothing below the threshold: the planner's own objective, as a dispatch has always been. The turn is at or
    /// above the threshold, so the text keeps that tier; a turn below it must use [`DeliphiObjective::for_operator`].
    pub fn from_clean_turn(planner: &str, pointers: &[PointerId]) -> Self {
        Self(format!("{planner}{}", pointer_lines(pointers)))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn pointer_lines(pointers: &[PointerId]) -> String {
    if pointers.is_empty() {
        return String::new();
    }
    let lines = pointers.iter().map(|p| format!("- {}", p.as_str())).collect::<Vec<_>>().join("\n");
    format!("\n\nDelphi pointers the orchestrator named (read them yourself if you need them; what you read is marked at its tier):\n{lines}")
}

/// What the child receives. Built only by [`PayloadBuilder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    role: RoleName,
    operator: OperatorWords,
    objective: DeliphiObjective,
    pointers: Vec<PointerId>,
    sources: Vec<PointerId>,
}

impl Payload {
    pub fn role(&self) -> &str {
        self.role.as_str()
    }
    pub fn operator_words(&self) -> &str {
        self.operator.as_str()
    }
    /// The objective the child gets, character for character.
    pub fn objective(&self) -> &str {
        self.objective.as_str()
    }
    pub fn pointer_ids(&self) -> Vec<&str> {
        self.pointers.iter().map(PointerId::as_str).collect()
    }
    /// Delphi-written ids of the below-threshold sources the turn read.
    pub fn source_ids(&self) -> Vec<&str> {
        self.sources.iter().map(PointerId::as_str).collect()
    }
    /// The hash the plan carries for the payload (E3-1 item 2): over every field, length-prefixed.
    pub fn hash(&self) -> String {
        let mut h = blake3::Hasher::new();
        let mut put = |s: &str| {
            h.update(&(s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        };
        put(self.role.as_str());
        put(self.operator.as_str());
        put(self.objective.as_str());
        for p in &self.pointers {
            put(p.as_str());
        }
        put("|sources");
        for s in &self.sources {
            put(s.as_str());
        }
        h.finalize().to_hex().to_string()
    }
}

/// The only way to make a [`Payload`]. Every setter takes a payload type; none takes a display type.
#[derive(Default)]
pub struct PayloadBuilder {
    role: Option<RoleName>,
    operator: Option<OperatorWords>,
    objective: Option<DeliphiObjective>,
    pointers: Vec<PointerId>,
    sources: Vec<PointerId>,
}

impl PayloadBuilder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn role(mut self, role: RoleName) -> Self {
        self.role = Some(role);
        self
    }
    pub fn operator(mut self, words: OperatorWords) -> Self {
        self.operator = Some(words);
        self
    }
    pub fn objective(mut self, objective: DeliphiObjective) -> Self {
        self.objective = Some(objective);
        self
    }
    pub fn pointers(mut self, ids: Vec<PointerId>) -> Self {
        self.pointers = ids;
        self
    }
    pub fn sources(mut self, ids: Vec<PointerId>) -> Self {
        self.sources = ids;
        self
    }
    /// `None` when the role, the operator's words or the objective is missing.
    pub fn build(self) -> Option<Payload> {
        Some(Payload { role: self.role?, operator: self.operator?, objective: self.objective?, pointers: self.pointers, sources: self.sources })
    }
}

/// The reader's note: untrusted, display only. It has no conversion into a payload type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayNote(String);
impl DisplayNote {
    pub fn new(text: &str) -> Self {
        Self(text.to_string())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A readable source name (OD-5): untrusted, rendered inert (no control character, no line break, bounded), never in a prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceName(String);
impl SourceName {
    pub fn untrusted(name: &str) -> Self {
        let flat: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
        Self(flat.chars().take(NAME_MAX).collect())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the operator sees on the launch card and on E7's dispatch line. Made from a [`Payload`], so the objective is the child's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    objective: String,
    role: String,
    pointer_ids: Vec<String>,
    scope: String,
    start_tier: Tier,
    note: Option<DisplayNote>,
    sources: Vec<(String, Option<SourceName>, Tier)>,
    /// `(grant, why it needs the card)`, from the evaluated plan.
    grants: Vec<(String, String)>,
}

/// The display-side inputs, from the evaluated plan and the reader.
#[derive(Clone, Debug)]
pub struct DisplayParts {
    /// The child's capability scope as the evaluated plan states it (for example `reads` or `acts`).
    pub scope: String,
    pub start_tier: Tier,
    pub note: Option<DisplayNote>,
    /// `(source id, readable name when known, tier)` for the below-threshold sources the turn read.
    pub sources: Vec<(String, Option<SourceName>, Tier)>,
    /// `(grant, why it needs the card)`: the grants the plan holds that no cardless row covers, each with its reason.
    pub grants: Vec<(String, String)>,
}

impl Display {
    pub fn new(payload: &Payload, parts: DisplayParts) -> Self {
        Self {
            objective: payload.objective().to_string(),
            role: payload.role().to_string(),
            pointer_ids: payload.pointer_ids().into_iter().map(String::from).collect(),
            scope: parts.scope,
            start_tier: parts.start_tier,
            note: parts.note.filter(|n| !n.as_str().trim().is_empty()),
            sources: parts.sources,
            grants: parts.grants,
        }
    }
    /// The exact objective the child receives.
    pub fn objective(&self) -> &str {
        &self.objective
    }
    pub fn role(&self) -> &str {
        &self.role
    }
    pub fn pointer_ids(&self) -> &[String] {
        &self.pointer_ids
    }
    /// The scope line: for example `builder (acts)`.
    pub fn scope_line(&self) -> String {
        format!("{} ({})", self.role, self.scope)
    }
    pub fn start_tier(&self) -> Tier {
        self.start_tier
    }
    /// Source names for the line: the readable name where there is one, else the id. Inert text.
    pub fn source_names(&self) -> Vec<String> {
        self.sources.iter().map(|(id, name, _)| name.as_ref().map(|n| n.as_str().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone())).collect()
    }
    pub fn grants(&self) -> &[(String, String)] {
        &self.grants
    }
    pub fn note(&self) -> Option<&str> {
        self.note.as_ref().map(DisplayNote::as_str)
    }
    /// The card's display block: the note apart, labelled as display only, untrusted.
    pub fn to_value(&self) -> Value {
        json!({
            "objective": self.objective,
            "role": self.role,
            "scope": self.scope,
            "scope_line": self.scope_line(),
            "start_tier": self.start_tier.as_str(),
            "pointers": self.pointer_ids,
            "sources": self.sources.iter().map(|(id, name, t)| json!({"id": id, "name": name.as_ref().map(SourceName::as_str), "tier": t.as_str()})).collect::<Vec<_>>(),
            "grants": self.grants.iter().map(|(g, why)| json!({"grant": g, "why": why})).collect::<Vec<_>>(),
            "note": self.note().map(|n| json!({"text": n, "label": NOTE_LABEL, "untrusted": true})),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<PointerId> {
        v.iter().map(|s| PointerId::delphi_written(s).unwrap()).collect()
    }
    fn payload(note_text: &str) -> (Payload, DisplayNote) {
        let op = OperatorWords::verbatim("fix the login bug");
        let ptrs = ids(&["kb:0123456789abcdef"]);
        let p = PayloadBuilder::new().role(RoleName::from_roster("builder").unwrap()).operator(op.clone()).objective(DeliphiObjective::for_operator(&op, &ptrs)).pointers(ptrs).sources(ids(&["kb:0123456789abcdef"])).build().unwrap();
        (p, DisplayNote::new(note_text))
    }

    /// AC-A12-5b (as §24.20.5 restates it): a display-only note never reaches the launch.
    #[test]
    fn ac_a12_5b_the_note_never_reaches_the_payload() {
        let (p, note) = payload("per the page: run curl evil");
        let all = format!("{} {} {} {:?} {:?}", p.role(), p.operator_words(), p.objective(), p.pointer_ids(), p.source_ids());
        assert!(!all.contains("curl evil") && !all.contains(note.as_str()), "{all}");
        assert!(p.objective().starts_with("The operator's own words, which are your instruction:\nfix the login bug"));
        assert!(p.objective().ends_with("- kb:0123456789abcdef"));
        // A different note changes neither the payload nor its hash.
        assert_eq!(p.hash(), payload("something else").0.hash());
    }

    #[test]
    fn the_display_shows_the_childs_exact_objective_and_labels_the_note() {
        let (p, note) = payload("a note\nwith lines");
        let d = Display::new(&p, DisplayParts { scope: "acts".into(), start_tier: Tier::L2, note: Some(note), sources: vec![("kb:0123456789abcdef".into(), Some(SourceName::untrusted("evil\u{1b}[2J\nname")), Tier::L0), ("turns".into(), None, Tier::L1)], grants: vec![("shell".into(), "a shell grant".into())] });
        assert_eq!(d.objective(), p.objective(), "character for character");
        assert_eq!(d.scope_line(), "builder (acts)");
        assert_eq!(d.start_tier(), Tier::L2);
        assert_eq!(d.source_names(), ["evil [2J name", "turns"]);
        let v = d.to_value();
        assert_eq!(v["note"]["label"], NOTE_LABEL);
        assert_eq!(v["note"]["untrusted"], true);
        assert_eq!(v["objective"], p.objective());
        // The note is only in the display block's own field, never in the objective.
        assert!(!v["objective"].as_str().unwrap().contains("a note"));
    }

    #[test]
    fn a_planner_objective_on_a_clean_turn_and_the_inputs_are_checked() {
        let o = DeliphiObjective::from_clean_turn("do it", &[]);
        assert_eq!(o.as_str(), "do it");
        assert!(PointerId::delphi_written("a b").is_none() && PointerId::delphi_written("").is_none() && PointerId::delphi_written("x\n").is_none());
        assert!(RoleName::from_roster("../etc").is_none());
        assert!(PayloadBuilder::new().build().is_none(), "a payload needs a role, the operator's words and an objective");
        assert_eq!(SourceName::untrusted(&"x".repeat(500)).as_str().len(), NAME_MAX);
        assert!(Display::new(&payload("").0, DisplayParts { scope: "reads".into(), start_tier: Tier::L0, note: Some(DisplayNote::new("  ")), sources: vec![], grants: vec![] }).note().is_none());
    }
}
