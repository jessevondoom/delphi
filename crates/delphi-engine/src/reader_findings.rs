//! The reader's `findings` object (`specs/058` §24.15, erratum 058-A12-E4, items 2 and 13C.1; slice E4-S1).
//!
//! The talk-only reader is a sensor: it reads below-threshold material and answers with one typed object, never with prose
//! anything acts on. This module is the only way such an object enters Delphi:
//!
//! - [`ReaderTurn::issue`] is the **pointer issue**: Delphi gives a reader turn its pointers, each a Delphi-written
//!   [`IssuedItem`] carrying the item's tier from Delphi's records and its capture tuple (13C.1), and the set of servable role
//!   ids the turn may name.
//! - [`ReaderTurn::validate`] parses the reader's output against the **closed schema** of item 2 and discards the whole object
//!   on any failure. Six fields, each an enum, an id Delphi issued to this turn, or a boolean; no field takes free text.
//! - A validated [`Finding`] carries **Delphi-written provenance**: `source_ceiling` (the lowest tier among the items the turn
//!   was given) and those items' tuples, copied from the turn and never from the reader's output. A provenance key in the output
//!   is an unknown field, so the object is discarded and the value is never read. **Validation is not declassification**: a
//!   finding is tainted at [`Finding::taint`] for every purpose.
//! - A [`Refusal`] is a fixed code. No string the reader wrote reaches it, so nothing the reader composed reaches a log or a
//!   component other than the operator's display.
//!
//! Not the red-team review findings of `findings.rs` (`specs/098` §6.2), nor the `findings` knowledge zone of spec 116 §5:
//! the three share only the name (`specs/058` §24.18 item 5).
//!
//! Nothing calls the validator until the reader (E3-S4) and the triage span (E4-S2) exist; until then E4 runs its no-reader
//! path (item 9), which has no findings.

use delphi_core::provenance::Tier;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The most bytes one reader output may hold. A valid object is a few hundred bytes.
pub const MAX_BYTES: usize = 4_096;
/// The longest Delphi id (a pointer, a capture, a principal, an entry, a turn or a role).
pub const MAX_ID: usize = 128;
/// The `suggested_role` value that names no role.
pub const NO_ROLE: &str = "none";
/// The six fields of the closed schema, in item 2's order.
pub const FIELDS: [&str; 6] = ["source", "kind", "suggested_role", "reason", "urgency", "asks_for_authority"];

/// What the item is, as the reader classifies it (item 2 `kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    TaskRequest,
    Question,
    BugReport,
    ReviewRequest,
    ResearchRequest,
    StatusUpdate,
    Announcement,
    SpamOrNoise,
    Unclear,
}

impl Kind {
    /// The value whose name is exactly `s`; anything else is `None`.
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub const ALL: [Kind; 9] = [Kind::TaskRequest, Kind::Question, Kind::BugReport, Kind::ReviewRequest, Kind::ResearchRequest, Kind::StatusUpdate, Kind::Announcement, Kind::SpamOrNoise, Kind::Unclear];

    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::TaskRequest => "task_request",
            Kind::Question => "question",
            Kind::BugReport => "bug_report",
            Kind::ReviewRequest => "review_request",
            Kind::ResearchRequest => "research_request",
            Kind::StatusUpdate => "status_update",
            Kind::Announcement => "announcement",
            Kind::SpamOrNoise => "spam_or_noise",
            Kind::Unclear => "unclear",
        }
    }
}

/// Why the reader suggests what it does (item 2 `reason`), a closed list of codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    MatchesRolePurpose,
    NeedsScopeCheck,
    NeedsOperatorDecision,
    LooksHostile,
    OutsideCharter,
    DuplicateOfKnown,
    InsufficientContext,
}

impl Reason {
    /// The value whose name is exactly `s`; anything else is `None`.
    pub fn parse(s: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub const ALL: [Reason; 7] = [Reason::MatchesRolePurpose, Reason::NeedsScopeCheck, Reason::NeedsOperatorDecision, Reason::LooksHostile, Reason::OutsideCharter, Reason::DuplicateOfKnown, Reason::InsufficientContext];

    pub fn as_str(&self) -> &'static str {
        match self {
            Reason::MatchesRolePurpose => "matches_role_purpose",
            Reason::NeedsScopeCheck => "needs_scope_check",
            Reason::NeedsOperatorDecision => "needs_operator_decision",
            Reason::LooksHostile => "looks_hostile",
            Reason::OutsideCharter => "outside_charter",
            Reason::DuplicateOfKnown => "duplicate_of_known",
            Reason::InsufficientContext => "insufficient_context",
        }
    }
}

/// How soon the operator should see it (item 2 `urgency`). It orders the operator's display only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Urgency {
    Low,
    Normal,
    High,
}

impl Urgency {
    /// The value whose name is exactly `s`; anything else is `None`.
    pub fn parse(s: &str) -> Option<Urgency> {
        Urgency::ALL.into_iter().find(|v| v.as_str() == s)
    }

    pub const ALL: [Urgency; 3] = [Urgency::Low, Urgency::Normal, Urgency::High];

    pub fn as_str(&self) -> &'static str {
        match self {
            Urgency::Low => "low",
            Urgency::Normal => "normal",
            Urgency::High => "high",
        }
    }
}

/// An item's identity (item 13C.1): its capture, its bytes, and the principal and entry it arrived under, if any.
/// Two captures of identical bytes are two items.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemTuple {
    pub capture_id: String,
    /// SHA-256 of the item's bytes, 64 lowercase or uppercase hex digits.
    pub sha256: String,
    pub principal: Option<String>,
    pub parent_entry_id: Option<String>,
    pub parent_entry_version: Option<u64>,
}

impl ItemTuple {
    fn json(&self) -> Value {
        json!({
            "capture_id": self.capture_id,
            "sha256": self.sha256.to_ascii_lowercase(),
            "principal": self.principal,
            "parent_entry_id": self.parent_entry_id,
            "parent_entry_version": self.parent_entry_version,
        })
    }
}

/// One item Delphi gives a reader turn: written by Delphi from its records, never by the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedItem {
    /// The pointer id the reader may name as `source` (a record id, a message id or a capture id).
    pub pointer: String,
    /// The item's tier from Delphi's provenance records; `None` (unknown provenance) is the lowest tier.
    pub tier: Option<Tier>,
    pub tuple: ItemTuple,
}

/// Why the pointer issue refused. Every value is Delphi's own input, so a refusal here is a Delphi bug, not a reader's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueError {
    /// No item: with nothing to read there is no reader turn and no finding (item 9).
    Empty,
    /// The same pointer twice.
    DuplicatePointer,
    /// A pointer, capture, principal, entry, turn or role id outside `[A-Za-z0-9:._-]{1,128}`.
    BadId,
    /// A `sha256` that is not 64 hex digits.
    BadHash,
    /// A role id `none`, which `suggested_role` reserves for no role.
    ReservedRole,
}

impl std::fmt::Display for IssueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            IssueError::Empty => "no item to issue: a reader turn needs at least one pointer",
            IssueError::DuplicatePointer => "the same pointer was issued twice",
            IssueError::BadId => "an id is not a Delphi id ([A-Za-z0-9:._-], 1 to 128 characters)",
            IssueError::BadHash => "an item's sha256 is not 64 hex digits",
            IssueError::ReservedRole => "`none` cannot be a role id: it means no role",
        })
    }
}

impl std::error::Error for IssueError {}

/// Why a reader's output was discarded whole. Fixed codes: none carries text from the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// More than [`MAX_BYTES`].
    TooLarge,
    /// Not exactly one JSON value (malformed, trailing text, or a second object).
    NotJson,
    /// One JSON value, but not an object.
    NotAnObject,
    /// A field outside the six of item 2, including any provenance key the reader wrote.
    UnknownField,
    /// One of the six fields is absent.
    MissingField,
    /// A field of the wrong type, a value outside its enum, or a field given twice.
    BadValue,
    /// `source` is not a pointer Delphi issued to this turn.
    PointerNotIssued,
    /// `suggested_role` is neither a role of this turn's set nor `none`.
    RoleNotOffered,
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::TooLarge => "too_large",
            Refusal::NotJson => "not_json",
            Refusal::NotAnObject => "not_an_object",
            Refusal::UnknownField => "unknown_field",
            Refusal::MissingField => "missing_field",
            Refusal::BadValue => "bad_value",
            Refusal::PointerNotIssued => "pointer_not_issued",
            Refusal::RoleNotOffered => "role_not_offered",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = match self {
            Refusal::TooLarge => "the reader's output is larger than a findings object can be",
            Refusal::NotJson => "the reader's output is not exactly one JSON object",
            Refusal::NotAnObject => "the reader's output is not a JSON object",
            Refusal::UnknownField => "the reader's output has a field the findings schema does not have",
            Refusal::MissingField => "the reader's output lacks a field of the findings schema",
            Refusal::BadValue => "a field of the reader's output is not one of its allowed values",
            Refusal::PointerNotIssued => "`source` is not a pointer issued to this reader turn",
            Refusal::RoleNotOffered => "`suggested_role` is not a role offered to this reader turn",
        };
        write!(f, "findings discarded ({}): {why}", self.code())
    }
}

impl std::error::Error for Refusal {}

/// A reader turn: the pointers and roles Delphi issued to it, and the provenance any finding of it carries.
#[derive(Debug, Clone)]
pub struct ReaderTurn {
    turn: String,
    items: BTreeMap<String, IssuedItem>,
    roles: BTreeSet<String>,
    ceiling: Tier,
}

/// Whether `s` is a Delphi id: `[A-Za-z0-9:._-]`, 1 to [`MAX_ID`] characters.
pub fn is_delphi_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_ID && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'_' | b'-'))
}

impl ReaderTurn {
    /// Issue `items` and `roles` to the reader turn `turn`. Every argument is Delphi's own: tiers and tuples come from its
    /// records, roles from the servable set it chose.
    pub fn issue(turn: &str, items: Vec<IssuedItem>, roles: impl IntoIterator<Item = String>) -> Result<ReaderTurn, IssueError> {
        if items.is_empty() {
            return Err(IssueError::Empty);
        }
        if !is_delphi_id(turn) {
            return Err(IssueError::BadId);
        }
        let mut map = BTreeMap::new();
        let mut ceiling = Tier::L5;
        for it in items {
            let t = &it.tuple;
            let ids_ok = is_delphi_id(&it.pointer) && is_delphi_id(&t.capture_id) && t.principal.as_deref().is_none_or(is_delphi_id) && t.parent_entry_id.as_deref().is_none_or(is_delphi_id);
            if !ids_ok {
                return Err(IssueError::BadId);
            }
            if t.sha256.len() != 64 || !t.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(IssueError::BadHash);
            }
            ceiling = ceiling.min(it.tier.unwrap_or(Tier::L0));
            if map.insert(it.pointer.clone(), it).is_some() {
                return Err(IssueError::DuplicatePointer);
            }
        }
        let mut set = BTreeSet::new();
        for r in roles {
            if r == NO_ROLE {
                return Err(IssueError::ReservedRole);
            }
            if !is_delphi_id(&r) {
                return Err(IssueError::BadId);
            }
            set.insert(r);
        }
        Ok(ReaderTurn { turn: turn.to_string(), items: map, roles: set, ceiling })
    }

    /// The pointers issued to this turn.
    pub fn pointers(&self) -> impl Iterator<Item = &str> {
        self.items.keys().map(String::as_str)
    }

    /// The lowest tier among this turn's items: the `source_ceiling` of every finding it yields.
    pub fn source_ceiling(&self) -> Tier {
        self.ceiling
    }

    /// Parse the reader's output against the closed schema of item 2. Any failure discards the whole object.
    pub fn validate(&self, raw: &str) -> Result<Finding, Refusal> {
        if raw.len() > MAX_BYTES {
            return Err(Refusal::TooLarge);
        }
        let v: Value = serde_json::from_str(raw).map_err(|_| Refusal::NotJson)?;
        let obj = v.as_object().ok_or(Refusal::NotAnObject)?;
        if obj.keys().any(|k| !FIELDS.contains(&k.as_str())) {
            return Err(Refusal::UnknownField);
        }
        if FIELDS.iter().any(|f| !obj.contains_key(*f)) {
            return Err(Refusal::MissingField);
        }
        // The typed parse is the authority: it also refuses a duplicated field, which `Value` would have collapsed. The three
        // enums arrive as plain JSON strings and are matched by exact name here, so serde's externally tagged object form
        // (`{"task_request": null}`) can never stand for one.
        let w: Wire = serde_json::from_str(raw).map_err(|_| Refusal::BadValue)?;
        let kind = Kind::parse(&w.kind).ok_or(Refusal::BadValue)?;
        let reason = Reason::parse(&w.reason).ok_or(Refusal::BadValue)?;
        let urgency = Urgency::parse(&w.urgency).ok_or(Refusal::BadValue)?;
        if !self.items.contains_key(&w.source) {
            return Err(Refusal::PointerNotIssued);
        }
        let suggested_role = match w.suggested_role.as_str() {
            NO_ROLE => None,
            r if self.roles.contains(r) => Some(r.to_string()),
            _ => return Err(Refusal::RoleNotOffered),
        };
        Ok(Finding {
            turn: self.turn.clone(),
            source: w.source,
            kind,
            suggested_role,
            reason,
            urgency,
            asks_for_authority: w.asks_for_authority,
            source_ceiling: self.ceiling,
            items: self.items.values().map(|i| i.tuple.clone()).collect(),
        })
    }
}

/// The reader's object as it arrives: exactly item 2's six fields and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    source: String,
    kind: String,
    suggested_role: String,
    reason: String,
    urgency: String,
    asks_for_authority: bool,
}

/// A validated `findings` object with Delphi-written provenance. Only [`ReaderTurn::validate`] makes one, and nothing can
/// change it afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    turn: String,
    source: String,
    kind: Kind,
    suggested_role: Option<String>,
    reason: Reason,
    urgency: Urgency,
    asks_for_authority: bool,
    source_ceiling: Tier,
    items: Vec<ItemTuple>,
}

impl Finding {
    /// The reader turn this finding came from.
    pub fn turn(&self) -> &str {
        &self.turn
    }
    /// The Delphi-issued pointer the finding is about.
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    /// A role of the turn's set, or `None` for `none`. For Delphi's routing table and the operator's display only.
    pub fn suggested_role(&self) -> Option<&str> {
        self.suggested_role.as_deref()
    }
    pub fn reason(&self) -> Reason {
        self.reason
    }
    pub fn urgency(&self) -> Urgency {
        self.urgency
    }
    /// `true` routes the item to the operator. `false` is not evidence of safety.
    pub fn asks_for_authority(&self) -> bool {
        self.asks_for_authority
    }
    /// The lowest tier among the items the reader turn was given, written by Delphi.
    pub fn source_ceiling(&self) -> Tier {
        self.source_ceiling
    }
    /// The tier this finding is treated at for every purpose: its `source_ceiling`. Validation is not declassification.
    pub fn taint(&self) -> Tier {
        self.source_ceiling
    }
    /// The item tuples (13C.1) the finding was made from: every item issued to its turn.
    pub fn items(&self) -> &[ItemTuple] {
        &self.items
    }

    /// The record Delphi stores by the finding's pointer; `written_by` marks the provenance as Delphi's.
    pub fn record(&self) -> Value {
        json!({
            "turn": self.turn,
            "source": self.source,
            "kind": self.kind.as_str(),
            "suggested_role": self.suggested_role.as_deref().unwrap_or(NO_ROLE),
            "reason": self.reason.as_str(),
            "urgency": self.urgency.as_str(),
            "asks_for_authority": self.asks_for_authority,
            "provenance": {
                "written_by": "delphi",
                "source_ceiling": self.source_ceiling.as_str(),
                "items": self.items.iter().map(ItemTuple::json).collect::<Vec<_>>(),
            },
        })
    }
}
