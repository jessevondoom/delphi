//! The trusted planner's inputs (`specs/058` §24.15, erratum 058-A12-E4, item 4; slice E4-S2 part 2a).
//!
//! The trusted planner is the orchestrator's attended chat turn (decided 2026-12-19: the orchestrator's chat only). Two things live
//! here:
//!
//! - **The input record.** At the start of each such turn Delphi writes one [`EVENT`] listing every input the turn is given, each
//!   with a class and its tier; each admitted child result adds one more entry. The record is what the tests read ("the planner's
//!   recorded input set").
//! - **Final-taint admission.** [`admit`] decides from a child's *final* computed ceiling whether its result reaches the planner as
//!   text. Below the acting threshold, or with no recorded ceiling, it goes to the operator's display only, and the planner is told
//!   one Delphi-written line.
//!
//! In 2a the record classifies and counts what is outside item 4's closed list; it does not withhold it. Withholding below-threshold
//! text the planner is given today (for example a path the operator typed to an untrusted file) changes behaviour on `main` and waits
//! for the coordinator's ruling (tracker `058/E4-S2.md`, "Open in 2a").

use crate::session::ACTING_THRESHOLD;
use delphi_adapter::ipr::ContextSlice;
use delphi_core::provenance::Tier;
use serde_json::{json, Value};

/// The event that records the planner's inputs.
pub const EVENT: &str = "planner.inputs";
/// The event that records a child result's admission decision.
pub const ADMISSION: &str = "planner.admission";

/// The daemon's own runtime slices: every field in them is Delphi's (an inventory, a count, a fixed note, a status).
const DELPHI_RUNTIME: [&str; 8] = [
    "@runtime/tool-inventory",
    "@runtime/unnamed-threads",
    "@runtime/agent-domains",
    "@runtime/bundle-agents",
    "@runtime/change-log",
    "@runtime/workspace",
    "@runtime/project-layer-count",
    "@runtime/research-results",
];

/// What an input to the trusted planner is (item 4's closed list, as read in the tracker's "Readings").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// The operator's typed words, and their answers to raised decisions.
    OperatorWords,
    /// An operator-authored handoff record (item 6A; built in 2b).
    HandoffRecord,
    /// Text Delphi wrote that is not derived from any untrusted item.
    DelphiText,
    /// Material the operator or the organization ratified (`L5`, such as the organization's stated context).
    RatifiedItem,
    /// Workspace knowledge at or above the acting threshold (not derived from untrusted material, by provenance).
    Knowledge,
    /// Earlier turns of the session, at or above the threshold; a turn below it is already a Delphi-written pointer (A12-S4).
    Conversation,
    /// A Delphi-written pointer: an id, never the text behind it.
    Pointer,
    /// A child's result whose final ceiling is at or above the threshold.
    ChildResult,
    /// Text below the acting threshold: outside the closed list.
    BelowThreshold,
    /// An input whose tier or kind Delphi cannot place: outside the closed list.
    Unclassified,
}

impl Class {
    pub fn as_str(&self) -> &'static str {
        match self {
            Class::OperatorWords => "operator_words",
            Class::HandoffRecord => "handoff_record",
            Class::DelphiText => "delphi_text",
            Class::RatifiedItem => "ratified_item",
            Class::Knowledge => "knowledge",
            Class::Conversation => "conversation",
            Class::Pointer => "pointer",
            Class::ChildResult => "child_result",
            Class::BelowThreshold => "below_threshold",
            Class::Unclassified => "unclassified",
        }
    }

    /// Whether the class is on item 4's closed list.
    pub fn closed(&self) -> bool {
        !matches!(self, Class::BelowThreshold | Class::Unclassified)
    }
}

/// The class of a context slice the turn is given, from its label and its tier (never from its text).
pub fn classify(label: &str, tier: &str) -> Class {
    if tier == "pointer" || label.starts_with(crate::library::claims::POINTER_PREFIX) {
        return Class::Pointer;
    }
    if tier == "unavailable" {
        // Delphi's own "(could not be read: …)" line; the text behind the pointer was not given.
        return Class::DelphiText;
    }
    let Some(t) = Tier::parse(tier) else { return Class::Unclassified };
    if t < ACTING_THRESHOLD {
        return Class::BelowThreshold;
    }
    match label {
        "@runtime/decision-answers" => Class::OperatorWords,
        "@runtime/org-context" if t == Tier::L5 => Class::RatifiedItem,
        l if DELPHI_RUNTIME.contains(&l) => Class::DelphiText,
        _ => Class::Knowledge,
    }
}

/// One entry of the record. The text itself is never recorded, only its size.
fn entry(label: &str, class: Class, tier: &str, chars: usize) -> Value {
    json!({"label": label, "class": class.as_str(), "tier": tier, "chars": chars, "closed": class.closed()})
}

/// The payload of the turn-start [`EVENT`]: the operator's words, the conversation at `conversation_tier`, and every slice.
pub fn turn_record(objective: &str, conversation: &str, conversation_tier: Tier, slices: &[ContextSlice]) -> Value {
    let mut inputs = vec![entry("@runtime/operator-words", Class::OperatorWords, "L5", objective.chars().count())];
    if !conversation.is_empty() {
        let class = if conversation_tier >= ACTING_THRESHOLD { Class::Conversation } else { Class::BelowThreshold };
        inputs.push(entry("@runtime/conversation", class, conversation_tier.as_str(), conversation.chars().count()));
    }
    for s in slices {
        inputs.push(entry(&s.label, classify(&s.label, &s.tier), &s.tier, s.text.chars().count()));
    }
    let outside = inputs.iter().filter(|e| e["closed"] == false).count();
    json!({"at": "turn_start", "inputs": inputs, "outside_closed_list": outside})
}

/// The payload of the [`EVENT`] for an admitted child result.
pub fn child_record(role: &str, tier: Tier, chars: usize) -> Value {
    json!({"at": "child_result", "inputs": [entry(&format!("child:{role}"), Class::ChildResult, tier.as_str(), chars)], "outside_closed_list": 0})
}

/// How a child's result is admitted (item 4, AC-E4-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// The result reaches the planner as text, tagged with its final tier.
    Planner(Tier),
    /// The result goes to the operator's display only; the planner gets the line.
    Display { tier: Tier, line: String },
}

/// Decide by the child's final ceiling. `recorded` is false when the child's ceiling could not be read from its record (a resumed
/// child whose start event carried none): then the result is treated as the lowest tier.
pub fn admit(role: &str, final_ceiling: Tier, recorded: bool) -> Admission {
    let tier = if recorded { final_ceiling } else { Tier::L0 };
    if tier >= ACTING_THRESHOLD {
        Admission::Planner(tier)
    } else {
        let why = if recorded { "its result is below the acting threshold" } else { "its taint record could not be read, so its result is treated as untrusted" };
        Admission::Display {
            tier,
            line: format!("The dispatched `{role}` reported to the operator directly; {why} and is not shown to you. Do not guess at what it said. If the operator wants you to act on it, they will hand it to you."),
        }
    }
}

/// What the operator's display shows for a result the planner did not get.
pub fn display_block(role: &str, tier: Tier, text: &str) -> String {
    format!("**{role}** reported (untrusted, {}: below the acting threshold, so the orchestrator did not read it):\n{text}", tier.as_str())
}
