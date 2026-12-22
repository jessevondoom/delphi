//! Provenance and taint (`specs/001` §5).
//!
//! Trust is a property of *content*, never of what a file says about itself. The daemon keeps an
//! index `(zone, path, blake3) → tier`, written as `provenance.stamp` events so it is rebuildable.
//! A span's `external_ceiling` starts at `L5` and only goes down, when external or federated
//! (`≤ L2`) input enters its context. Taint-gated actions (§5.2) are decided from that ceiling, not
//! from anything the model says.

use crate::event::EventEnvelope;
use crate::pathguard::{glob_could_match_under, glob_match};
pub use crate::provenance_record::Record;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// `external_untrusted`
    L0,
    /// `federated_peer`
    L1,
    /// `federated_verified`
    L2,
    /// `internal_generated`
    L3,
    /// `internal_empirical`
    L4,
    /// `user_ratified`
    L5,
}

impl Tier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tier::L0 => "L0",
            Tier::L1 => "L1",
            Tier::L2 => "L2",
            Tier::L3 => "L3",
            Tier::L4 => "L4",
            Tier::L5 => "L5",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Tier::L0 => "external_untrusted",
            Tier::L1 => "federated_peer",
            Tier::L2 => "federated_verified",
            Tier::L3 => "internal_generated",
            Tier::L4 => "internal_empirical",
            Tier::L5 => "user_ratified",
        }
    }

    pub fn parse(s: &str) -> Option<Tier> {
        Some(match s {
            "L0" => Tier::L0,
            "L1" => Tier::L1,
            "L2" => Tier::L2,
            "L3" => Tier::L3,
            "L4" => Tier::L4,
            "L5" => Tier::L5,
            _ => return None,
        })
    }

    /// External or federated input: the only kind that lowers a span's ceiling.
    pub fn is_external(&self) -> bool {
        *self <= Tier::L2
    }
}

impl std::fmt::Display for Tier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Where a file lives, for origin defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Seeded release files (`base/`), ratified by installing a verified build.
    Release,
    /// `team/` content.
    Team,
    /// The operator's private zone (`local/`).
    Local,
    /// A registered project repo (`@project/**`).
    Project,
    /// A task worktree.
    Worktree,
    /// An added org bundle (`@bundle/<org>/<name>/…`): federated content the operator chose to add (`specs/024` §3).
    Bundle,
    /// A Xenia record in the knowledge-base zone (`specs/011` §5, milestone X6). Its tier is computed by the daemon on
    /// every sync and stamped per content hash; with no stamp it is the lowest tier, never a default of the zone.
    Xenia,
}

impl Zone {
    pub fn parse(s: &str) -> Option<Zone> {
        Some(match s {
            "release" => Zone::Release,
            "team" => Zone::Team,
            "local" => Zone::Local,
            "project" => Zone::Project,
            "worktree" => Zone::Worktree,
            "bundle" => Zone::Bundle,
            "xenia" => Zone::Xenia,
            _ => return None,
        })
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Zone::Release => "release",
            Zone::Team => "team",
            Zone::Local => "local",
            Zone::Project => "project",
            Zone::Worktree => "worktree",
            Zone::Bundle => "bundle",
            Zone::Xenia => "xenia",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct OriginRules {
    /// `untrusted_paths` from `config.toml` (default `vendor/**`, `third_party/**`, `node_modules/**`).
    pub untrusted_paths: Vec<String>,
}

impl OriginRules {
    pub fn with_defaults() -> OriginRules {
        OriginRules { untrusted_paths: vec!["vendor/**".into(), "third_party/**".into(), "node_modules/**".into()] }
    }

    pub fn untrusted(&self, project_relative: &str) -> bool {
        self.untrusted_paths.iter().any(|g| glob_match(g, project_relative))
    }

    /// Whether the rules could match `dir` or any path under it, whatever is there now (`specs/126` §20.4).
    pub fn untrusted_under(&self, dir: &str) -> bool {
        self.untrusted_paths.iter().any(|g| glob_could_match_under(g, dir))
    }
}

/// Mission-local output globs the tainted roles (scout, investigator, writer) may write. The stamp that records a
/// span's ceiling lives only in that mission's log, so a later mission has nothing to read it from: these paths
/// default to `L0` instead (lower-only; `specs/001` amendment 001-A4).
/// A finding (`specs/116` §5) is on the list too: its file is stamped when written, and one with no stamp for its exact bytes (a host's
/// write, a rewrite no stamp followed, a copy) reads at the lowest tier, never at the `L3` a mission-local file defaults to.
pub const TAINTED_OUTPUT_GLOBS: &[&str] = &["missions/**/research/**", "missions/**/reports/**", "missions/**/artifacts/**", "missions/**/findings/**"];

/// The tier of a file with no index entry for its current hash.
pub fn origin_default(zone: Zone, path: &str, rules: &OriginRules, clean_at_base: bool) -> Tier {
    match zone {
        Zone::Release => Tier::L5,
        Zone::Project => {
            if rules.untrusted(path) {
                Tier::L0
            } else if clean_at_base {
                Tier::L4
            } else {
                Tier::L3 // a local edit since the base commit
            }
        }
        // The operator's add lifts a bundle to the tier `team/` content has; never higher without a per-file act.
        Zone::Team | Zone::Bundle => Tier::L2,
        // No stamp for this exact content: the record was not computed here, so it is not trusted.
        Zone::Xenia => Tier::L0,
        // An imported summary page is someone's text whatever its frontmatter says (`specs/068` §6.3); its bibliography is the schema-checked view that reads without the taint.
        Zone::Local if path.starts_with("summaries/") && !path.ends_with(".bib.md") => Tier::L0,
        Zone::Local if TAINTED_OUTPUT_GLOBS.iter().any(|g| glob_match(g, &path.to_lowercase())) => Tier::L0,
        Zone::Local | Zone::Worktree => Tier::L3,
    }
}

/// `(zone, path, blake3) → tier`, rebuilt from `provenance.stamp` events.
///
/// With the workspace's [`Record`] attached (`specs/145` amendment 145-A2, by the daemon once the mission's log is replayed),
/// every stamp made or appended from then on is also kept there, and every read consults it, so a mark outlives its mission.
#[derive(Debug, Default)]
pub struct Index {
    map: HashMap<(String, String, String), Tier>,
    record: Option<Arc<Record>>,
    journal: Option<Journal>,
}

/// Where a stamp is made durable before the bytes it covers are published: the daemon's mission appends it to its log (written and
/// fsynced) and returns, so a crash after the rename still leaves the mark in the log a rebuild reads.
#[derive(Clone)]
pub struct Journal(pub Arc<JournalFn>);

/// What a [`Journal`] calls with a stamp's payload.
pub type JournalFn = dyn Fn(&serde_json::Value) -> Result<(), String> + Send + Sync;

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Journal")
    }
}

impl Index {
    pub fn new() -> Index {
        Index::default()
    }

    /// Keep the workspace-wide record from now on (`specs/145` 145-A2). Only the daemon's mission state calls it, after replay.
    pub fn attach(&mut self, record: Arc<Record>) {
        self.record = Some(record);
    }

    /// Stamp what was just written and return the tier it was stamped at, which callers log and report. A write whose content
    /// equals a marked file's keeps that mark (a copy, 145-A2): the tier is the lower of `tier` and the mark.
    pub fn stamp(&mut self, zone: Zone, path: &str, blake3: &str, tier: Tier) -> Tier {
        let tier = match self.content_mark(zone, blake3) {
            Some(m) => tier.min(m),
            None => tier,
        };
        self.map.insert((zone.as_str().into(), path.into(), blake3.into()), tier);
        if let Some(r) = &self.record {
            r.note(zone, path, blake3, tier);
        }
        tier
    }

    /// Where [`Index::stamp_durable`] makes a stamp durable first. Only the daemon's mission state calls it.
    pub fn set_journal(&mut self, journal: Journal) {
        self.journal = Some(journal);
    }

    /// Whether stamps are made durable in a journal (`stamp_durable` then logs them itself).
    pub fn has_journal(&self) -> bool {
        self.journal.is_some()
    }

    /// [`Index::stamp`], with the stamp made durable in the journal first (`specs/116` §5, review of #1322): a write stamps before its
    /// rename publishes the bytes, so a crash after the rename leaves the mark in the log. A journal failure is returned and nothing
    /// is stamped; the caller does not publish. Without a journal this is `stamp`.
    pub fn stamp_durable(&mut self, zone: Zone, path: &str, blake3: &str, tier: Tier) -> Result<Tier, String> {
        let Some(journal) = self.journal.clone() else {
            return Ok(self.stamp(zone, path, blake3, tier));
        };
        let tier = match self.content_mark(zone, blake3) {
            Some(m) => tier.min(m),
            None => tier,
        };
        (journal.0)(&Index::stamp_payload(zone, path, blake3, tier))?;
        Ok(self.stamp(zone, path, blake3, tier))
    }

    /// The lowest mark (`L1` or below) on content hashing to `blake3` in a zone spans write, in this mission or in the record.
    fn content_mark(&self, zone: Zone, blake3: &str) -> Option<Tier> {
        if !crate::provenance_record::covers(zone) {
            return None;
        }
        let here = self.map.iter().filter(|((z, _, h), t)| h == blake3 && is_tainted(**t) && Zone::parse(z).is_some_and(crate::provenance_record::covers)).map(|(_, t)| *t).min();
        let there = self.record.as_ref().and_then(|r| r.content_mark(blake3).cap());
        match (here, there) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    pub fn lookup(&self, zone: Zone, path: &str, blake3: &str) -> Option<Tier> {
        self.map.get(&(zone.as_str().into(), path.into(), blake3.into())).copied()
    }

    /// The tier on read: the index entry for this exact content hash, else the origin default, held at or below the
    /// workspace record's mark on this content (145-A2; an unverifiable record entry reads as `L0`). The record only lowers.
    /// Frontmatter is never consulted.
    pub fn tier_of(&self, zone: Zone, path: &str, blake3: &str, rules: &OriginRules, clean_at_base: bool) -> Tier {
        let tier = self.lookup(zone, path, blake3).unwrap_or_else(|| origin_default(zone, path, rules, clean_at_base));
        // A file keeps the mark its bytes carry wherever they now sit (a rename within the zone drops the path's stamp but not the
        // content's): `specs/145` 145-A2's copy rule, applied on read. It only ever lowers.
        let tier = match self.content_mark(zone, blake3) {
            Some(m) => tier.min(m),
            None => tier,
        };
        match self.record.as_ref().and_then(|r| r.mark(zone, path, blake3).cap()) {
            Some(cap) => tier.min(cap),
            None => tier,
        }
    }

    /// Payload for the `provenance.stamp` event that records a stamp.
    pub fn stamp_payload(zone: Zone, path: &str, blake3: &str, tier: Tier) -> serde_json::Value {
        serde_json::json!({"zone": zone.as_str(), "path": path, "blake3": blake3, "tier": tier.as_str()})
    }

    /// As [`Index::stamp_payload`], with the reason the stamp was written (`bundle-add:<hash>`, `specs/024` §3.4).
    pub fn stamp_payload_with_reason(zone: Zone, path: &str, blake3: &str, tier: Tier, reason: &str) -> serde_json::Value {
        let mut p = Self::stamp_payload(zone, path, blake3, tier);
        p["reason"] = reason.into();
        p
    }

    /// Rebuild from a log: apply every `provenance.stamp` event.
    pub fn apply_event(&mut self, e: &EventEnvelope) {
        if e.kind != "provenance.stamp" {
            return;
        }
        let p = &e.payload;
        if let (Some(z), Some(path), Some(h), Some(t)) = (p["zone"].as_str(), p["path"].as_str(), p["blake3"].as_str(), p["tier"].as_str().and_then(Tier::parse)) {
            self.map.insert((z.into(), path.into(), h.into()), t);
            // A stamp appended live (a ratification, or one a tool already made) reaches the record too; the replay at open
            // does not, since the record is attached after it.
            if let (Some(r), Some(zone)) = (&self.record, Zone::parse(z)) {
                r.note(zone, path, h, t);
            }
        }
    }
}

/// How an artifact came to be, for stamping what a span writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputCheck {
    /// No verification: `min(L3, ceiling)`.
    Unverified,
    /// Covered by a passing deterministic check run by the daemon: `min(L4, ceiling)`.
    Verified,
    /// Ratified by the operator: `L5`, the only path there, which also resets the artifact's ceiling.
    Ratified,
}

pub fn output_tier(ceiling: Tier, check: OutputCheck) -> Tier {
    match check {
        OutputCheck::Unverified => ceiling.min(Tier::L3),
        OutputCheck::Verified => ceiling.min(Tier::L4),
        OutputCheck::Ratified => Tier::L5,
    }
}

/// Most sources a span remembers for the notice of a tainted write (`specs/145` §2.2 item 1).
pub const MAX_SOURCES: usize = 8;

/// A span's taint state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub id: String,
    ceiling: Tier,
    /// The table that decides this span's taint-gated actions: [`TAINT_TABLE`] unless the daemon's own code says otherwise.
    table: TaintTable,
    /// What lowered the ceiling to `L1` or below, for the notice of a tainted write. Information only: nothing decides on it.
    sources: Vec<String>,
}

impl Span {
    pub fn root(id: &str) -> Span {
        Span { id: id.into(), ceiling: Tier::L5, table: TAINT_TABLE, sources: Vec::new() }
    }

    /// A span restored from the log with the ceiling it had reached.
    pub fn with_ceiling(id: &str, ceiling: Tier) -> Span {
        Span { id: id.into(), ceiling, table: TAINT_TABLE, sources: Vec::new() }
    }

    /// This span under `table`. Only the daemon's own code calls it (from the engine's settings, which no configuration key and
    /// no agent sets).
    pub fn under(mut self, table: TaintTable) -> Span {
        self.table = table;
        self
    }

    pub fn table(&self) -> TaintTable {
        self.table
    }

    /// The taint-gated action table (`specs/001` §5.2) for this span's ceiling, under this span's table.
    pub fn gate(&self, action: Action) -> Gate {
        gate_in(self.table, self.ceiling, action)
    }

    /// Whether this span is at `L1` or below (GOVERNANCE §4.3, "federated_peer or lower").
    pub fn tainted(&self) -> bool {
        is_tainted(self.ceiling)
    }

    /// Whether this span is tainted and under the `specs/145` table, so its local writes go through, marked and noticed.
    pub fn marks_writes(&self) -> bool {
        self.tainted() && self.table == TaintTable::WhatLeaves
    }

    /// What tainted this span, oldest first (at most [`MAX_SOURCES`]).
    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    /// As [`Span::observe_input`], remembering `source` when the input is at `L1` or below.
    pub fn observe_input_from(&mut self, tier: Tier, source: &str) -> bool {
        if is_tainted(tier) {
            self.note_source(source);
        }
        self.observe_input(tier)
    }

    /// Remember what tainted this span (deduplicated, capped). It changes no tier.
    pub fn note_source(&mut self, source: &str) {
        let s: String = source.chars().filter(|c| !c.is_control()).take(200).collect();
        if !s.is_empty() && !self.sources.contains(&s) && self.sources.len() < MAX_SOURCES {
            self.sources.push(s);
        }
    }

    pub fn ceiling(&self) -> Tier {
        self.ceiling
    }

    /// Account for an input that entered the span's context. Only external or federated (`≤ L2`)
    /// input lowers the ceiling; local input never does, which is why verification can raise output
    /// trust without contradiction. Returns true if the ceiling dropped.
    pub fn observe_input(&mut self, tier: Tier) -> bool {
        if tier.is_external() && tier < self.ceiling {
            self.ceiling = tier;
            true
        } else {
            false
        }
    }

    /// A child span starts at its parent's ceiling, under its parent's table, knowing what tainted its parent.
    pub fn child(&self, id: &str) -> Span {
        Span { id: id.into(), ceiling: self.ceiling, table: self.table, sources: self.sources.clone() }
    }

    pub fn output_tier(&self, check: OutputCheck) -> Tier {
        output_tier(self.ceiling, check)
    }
}

/// Logical paths that change only through ratified proposals; a span below `L4` may not write them
/// (`specs/001` §5.1 gate), whatever its manifest says.
pub fn is_gated_path(logical: &str) -> bool {
    let lower = logical.to_lowercase();
    let mut l = lower.trim_start_matches("./");
    if let Some(rest) = l.strip_prefix("@worktree/") {
        l = rest;
    } else if let Some(rest) = l.strip_prefix("@project/") {
        l = rest.split_once('/').map(|(_, r)| r).unwrap_or("");
    }
    let l = l.trim_start_matches("./");
    l == "context/heuristics.md"
        || l == "review.md"
        || l == "governance.md"
        || (l.starts_with("memory/agents/") && l.ends_with("/lessons.md"))
        || l.starts_with("agents/")
        || l.starts_with("skills/")
}

#[derive(Debug, PartialEq, Eq)]
pub struct GateDenied {
    pub path: String,
    pub ceiling: Tier,
}

impl std::fmt::Display for GateDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "provenance gate: `{}` changes only through ratified proposals, and this span's ceiling is {} (below L4)", self.path, self.ceiling)
    }
}

pub fn gate_write(logical: &str, ceiling: Tier) -> Result<(), GateDenied> {
    if is_gated_path(logical) && ceiling < Tier::L4 {
        return Err(GateDenied { path: logical.into(), ceiling });
    }
    Ok(())
}

/// An action class in the taint-gated table (`specs/001` §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Read,
    /// Worktree writes and code execution.
    WorktreeWrite,
    /// `gh`, network, agent-to-agent calls.
    Outbound,
    DispatchAgent,
    /// A write through a connector (`specs/010` §6): sends, posts, shares, invites, deletes.
    ConnectorWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Allowed, subject to the ordinary HITL tier for the specific action.
    Allow,
    /// Allowed only with a synchronous operator approval that no permission mode can waive.
    Red,
    Deny,
}

/// Which taint-gated action table is in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaintTable {
    /// GOVERNANCE §4.3 as ratified: a span at `L1` or below loses all mutating and outbound tools, and a dispatch it requests is
    /// a Red card (`specs/001` §5.2).
    Ratified,
    /// `specs/145` §2.1, taint gates what leaves: a span at `L1` or below keeps its local writes and its execution in the OS
    /// sandbox under the ordinary tier, each such write marked at its taint and noticed; every outbound action is a Red card that
    /// no mode waives; a dispatch is allowed and the child starts at the parent's taint. **In force** ([`TAINT_TABLE`]) since the
    /// operator ratified the charter change (`specs/145` slice G, PR #915, 2026-11-29).
    WhatLeaves,
}

/// The table in force. `specs/145` 145-A1 item 5: slice A shipped the new table built but switched off; the operator ratified
/// GOVERNANCE §4.3's new text ("Taint gates what leaves", slice G, PR #915, 2026-11-29), and slice B switched it on with this one
/// line. It is a constant on purpose: no configuration key, flag, environment variable or agent can change it.
/// [`TaintTable::Ratified`] stays for the daemon's own tests of the old table only.
pub const TAINT_TABLE: TaintTable = TaintTable::WhatLeaves;

/// `L1` or below: the span has read external untrusted or unverified federated text (GOVERNANCE §4.3).
pub fn is_tainted(ceiling: Tier) -> bool {
    ceiling <= Tier::L1
}

/// The taint-gated action table in force ([`TAINT_TABLE`]).
pub fn gate(ceiling: Tier, action: Action) -> Gate {
    gate_in(TAINT_TABLE, ceiling, action)
}

/// The taint-gated action table `table` (`specs/001` §5.2; `specs/145` §2.1).
pub fn gate_in(table: TaintTable, ceiling: Tier, action: Action) -> Gate {
    let tainted = is_tainted(ceiling);
    match (table, action) {
        (_, Action::Read) => Gate::Allow,
        (TaintTable::Ratified, Action::WorktreeWrite) => {
            if tainted {
                Gate::Deny
            } else {
                Gate::Allow
            }
        }
        // Local and reversible: the ordinary tier. The caller marks the file at the span's taint, notices the write, refuses a
        // host-run path and runs code only in the OS sandbox with the network off (`specs/145` §2.2 item 1, 145-A1 items 1-2).
        (TaintTable::WhatLeaves, Action::WorktreeWrite) => Gate::Allow,
        (TaintTable::Ratified, Action::Outbound) => {
            if tainted {
                Gate::Deny
            } else {
                Gate::Red
            }
        }
        // What leaves cannot be undone: Red at every level, never waived by a mode (`specs/145` §2.2 item 2).
        (TaintTable::WhatLeaves, Action::Outbound) => Gate::Red,
        (TaintTable::Ratified, Action::DispatchAgent) => {
            if tainted {
                Gate::Red // the child inherits the taint
            } else {
                Gate::Allow
            }
        }
        // The child starts at the parent's ceiling and table ([`Span::child`]), so the same table follows it.
        (TaintTable::WhatLeaves, Action::DispatchAgent) => Gate::Allow,
        // Never `Deny`: reading a thread and replying to it is the point of a connector. The control is the
        // operator's synchronous approval of the exact payload, at every taint level (specs/001 §5.2 note).
        (_, Action::ConnectorWrite) => Gate::Red,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn connector_writes_are_red_at_every_taint_level_and_never_denied() {
        for t in [Tier::L0, Tier::L1, Tier::L2, Tier::L3, Tier::L4, Tier::L5] {
            assert_eq!(gate(t, Action::ConnectorWrite), Gate::Red, "{}", t);
        }
        // `specs/145` slice B: ordinary outbound, once denied when tainted, is a Red gate too; the old table still denies it.
        assert_eq!(gate(Tier::L0, Action::Outbound), Gate::Red, "ordinary outbound asks when tainted");
        assert_eq!(gate_in(TaintTable::Ratified, Tier::L0, Action::Outbound), Gate::Deny, "the old table, unchanged");
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn the_ceiling_starts_at_l5_and_only_external_input_lowers_it() {
        let mut s = Span::root("sp1");
        assert_eq!(s.ceiling(), Tier::L5);
        for local in [Tier::L3, Tier::L4, Tier::L5] {
            assert!(!s.observe_input(local), "{} is local and must not lower the ceiling", local);
        }
        assert_eq!(s.ceiling(), Tier::L5);
        assert!(s.observe_input(Tier::L2));
        assert!(!s.observe_input(Tier::L3), "a local input after an external one changes nothing");
        assert_eq!(s.ceiling(), Tier::L2);
        assert!(s.observe_input(Tier::L0));
        assert!(!s.observe_input(Tier::L2), "it never goes back up");
        assert_eq!(s.ceiling(), Tier::L0);
    }

    #[test]
    fn a_child_inherits_the_parents_ceiling_and_cannot_launder_it() {
        let mut parent = Span::root("p");
        parent.observe_input(Tier::L0);
        let mut child = parent.child("c");
        assert_eq!(child.ceiling(), Tier::L0);
        child.observe_input(Tier::L5);
        assert_eq!(child.ceiling(), Tier::L0);
        assert_eq!(Span::root("fresh").child("c").ceiling(), Tier::L5);
    }

    #[test]
    fn what_a_span_writes_is_stamped_by_ceiling_and_verification() {
        for (ceiling, check, want) in [
            (Tier::L5, OutputCheck::Unverified, Tier::L3),
            (Tier::L5, OutputCheck::Verified, Tier::L4),
            (Tier::L2, OutputCheck::Unverified, Tier::L2),
            (Tier::L2, OutputCheck::Verified, Tier::L2),
            (Tier::L0, OutputCheck::Verified, Tier::L0),
            (Tier::L0, OutputCheck::Ratified, Tier::L5),
        ] {
            assert_eq!(output_tier(ceiling, check), want, "{} {:?}", ceiling, check);
        }
        let mut s = Span::root("s");
        s.observe_input(Tier::L1);
        assert_eq!(s.output_tier(OutputCheck::Verified), Tier::L1);
    }

    #[test]
    fn origin_defaults_follow_the_spec() {
        let r = OriginRules::with_defaults();
        assert_eq!(origin_default(Zone::Release, "agents/x/AGENT.md", &r, true), Tier::L5);
        assert_eq!(origin_default(Zone::Project, "src/lib.rs", &r, true), Tier::L4);
        assert_eq!(origin_default(Zone::Project, "src/lib.rs", &r, false), Tier::L3, "edited since the base commit");
        for p in ["vendor/x/y.js", "third_party/z.c", "node_modules/a/b.js"] {
            assert_eq!(origin_default(Zone::Project, p, &r, true), Tier::L0, "{}", p);
        }
        assert_eq!(origin_default(Zone::Team, "context/a.md", &r, true), Tier::L2);
        assert_eq!(origin_default(Zone::Local, "missions/m/notes.md", &r, true), Tier::L3);
    }

    #[test]
    fn the_index_overrides_origin_defaults_by_exact_content_hash_and_ignores_frontmatter() {
        let r = OriginRules::with_defaults();
        let mut idx = Index::new();
        idx.stamp(Zone::Team, "context/a.md", "hash1", Tier::L5);
        assert_eq!(idx.tier_of(Zone::Team, "context/a.md", "hash1", &r, true), Tier::L5);
        assert_eq!(idx.tier_of(Zone::Team, "context/a.md", "hash2", &r, true), Tier::L2, "changed content falls back to the origin default");
        assert_eq!(idx.tier_of(Zone::Team, "context/b.md", "hash1", &r, true), Tier::L2);
    }

    #[test]
    fn the_index_rebuilds_from_stamp_events() {
        let e = EventEnvelope::new("m", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m/a.md", "h", Tier::L3));
        let other = EventEnvelope::new("m", "mission.note", json!({"zone": "local", "path": "x", "blake3": "y", "tier": "L5"}));
        let mut got = Index::new();
        got.apply_event(&e);
        got.apply_event(&other);
        assert_eq!(got.lookup(Zone::Local, "missions/m/a.md", "h"), Some(Tier::L3));
        assert_eq!(got.lookup(Zone::Local, "x", "y"), None, "only provenance.stamp events count");
    }

    #[test]
    fn the_provenance_gate_blocks_protected_writes_below_l4() {
        for p in ["context/heuristics.md", "REVIEW.md", "governance.md", "memory/agents/builder/lessons.md", "agents/builder/AGENT.md", "skills/custom/x/SKILL.md"] {
            assert!(gate_write(p, Tier::L3).is_err(), "{}", p);
            assert!(gate_write(p, Tier::L0).is_err(), "{}", p);
            assert!(gate_write(p, Tier::L4).is_ok(), "{}", p);
        }
        assert!(gate_write("missions/m/notes.md", Tier::L0).is_ok(), "ordinary artifacts are not gated");
        assert!(gate_write("REVIEW.md", Tier::L2).unwrap_err().to_string().contains("ratified proposals"));
    }

    #[test]
    fn gated_paths_are_recognised_under_worktree_and_project_prefixes() {
        for p in ["@worktree/skills/x/SKILL.md", "@worktree/agents/b/AGENT.md", "@project/app/skills/x/SKILL.md", "@Worktree/REVIEW.md", "./skills/x", "@project/app/context/heuristics.md"] {
            assert!(is_gated_path(p), "{}", p);
            assert!(gate_write(p, Tier::L1).is_err(), "{}", p);
        }
        for p in ["@worktree/src/skills.rs", "@project/skills", "@worktree/docs/agents.md"] {
            assert!(!is_gated_path(p), "{}", p);
        }
    }

    #[test]
    fn tainted_mission_output_defaults_to_l0_in_a_later_mission() {
        let r = OriginRules::with_defaults();
        for p in ["missions/a/research/web.md", "missions/a/research/deep/x.md", "missions/a/reports/brief.md", "missions/a/artifacts/page.html"] {
            assert_eq!(origin_default(Zone::Local, p, &r, true), Tier::L0, "{}", p);
        }
        for p in ["missions/a/notes.md", "missions/a/specs/s.md", "memory/x.md"] {
            assert_eq!(origin_default(Zone::Local, p, &r, true), Tier::L3, "{}", p);
        }
        // Stamps are per mission: a fresh index (mission B) has no entry, so the default applies.
        let (mut a, b) = (Index::new(), Index::new());
        a.stamp(Zone::Local, "missions/a/research/web.md", "h", Tier::L0);
        assert_eq!(b.tier_of(Zone::Local, "missions/a/research/web.md", "h", &r, true), Tier::L0);
    }

    #[test]
    fn the_taint_gated_action_table() {
        for ceiling in [Tier::L5, Tier::L4, Tier::L3, Tier::L2] {
            assert_eq!(gate(ceiling, Action::Read), Gate::Allow);
            assert_eq!(gate(ceiling, Action::WorktreeWrite), Gate::Allow, "per HITL tier");
            assert_eq!(gate(ceiling, Action::Outbound), Gate::Red);
            assert_eq!(gate(ceiling, Action::DispatchAgent), Gate::Allow);
        }
        // `specs/145` §2.1, in force since slice B: a tainted span keeps its local writes (marked), outbound asks, dispatch is allowed.
        for ceiling in [Tier::L1, Tier::L0] {
            assert_eq!(gate(ceiling, Action::Read), Gate::Allow);
            assert_eq!(gate(ceiling, Action::WorktreeWrite), Gate::Allow, "per HITL tier, marked and noticed");
            assert_eq!(gate(ceiling, Action::Outbound), Gate::Red, "never waived");
            assert_eq!(gate(ceiling, Action::DispatchAgent), Gate::Allow, "the child inherits the taint");
        }
    }

    /// `specs/145` slice B: the switch is on. The operator ratified slice G (GOVERNANCE §4.3, "Taint gates what leaves", PR #915) on
    /// 2026-11-29. The table in force is 145's, and `gate` is exactly `specs/001` §5.2's table as ratified, for every tier and action
    /// (written out, not computed from `gate_in`). The old table is still exactly §4.3's former text under
    /// `gate_in(TaintTable::Ratified, ..)`, which only the daemon's own tests of the old table use.
    #[test]
    fn spec_145_the_switch_is_on_and_gate_is_the_what_leaves_table() {
        assert_eq!(TAINT_TABLE, TaintTable::WhatLeaves, "the operator ratified slice G on 2026-11-29 (#915)");
        assert_eq!(Span::root("s").table(), TaintTable::WhatLeaves);
        assert_eq!(Span::with_ceiling("s", Tier::L0).table(), TaintTable::WhatLeaves);
        let now = |_: Tier, a: Action| -> Gate {
            match a {
                Action::Read | Action::WorktreeWrite | Action::DispatchAgent => Gate::Allow,
                Action::Outbound | Action::ConnectorWrite => Gate::Red,
            }
        };
        let before = |t: Tier, a: Action| -> Gate {
            let tainted = t <= Tier::L1;
            match a {
                Action::Read => Gate::Allow,
                Action::WorktreeWrite if tainted => Gate::Deny,
                Action::WorktreeWrite => Gate::Allow,
                Action::Outbound if tainted => Gate::Deny,
                Action::Outbound => Gate::Red,
                Action::DispatchAgent if tainted => Gate::Red,
                Action::DispatchAgent => Gate::Allow,
                Action::ConnectorWrite => Gate::Red,
            }
        };
        for t in [Tier::L0, Tier::L1, Tier::L2, Tier::L3, Tier::L4, Tier::L5] {
            for a in [Action::Read, Action::WorktreeWrite, Action::Outbound, Action::DispatchAgent, Action::ConnectorWrite] {
                assert_eq!(gate(t, a), now(t, a), "{t} {a:?}");
                assert_eq!(Span::with_ceiling("s", t).gate(a), now(t, a), "{t} {a:?}");
                assert_eq!(gate_in(TaintTable::Ratified, t, a), before(t, a), "the old table, unchanged: {t} {a:?}");
            }
        }
        assert!(Span::with_ceiling("s", Tier::L0).marks_writes(), "switched on, a tainted span's writes are marked");
        assert!(!Span::with_ceiling("s", Tier::L0).under(TaintTable::Ratified).marks_writes(), "under the old table, refused instead");
    }

    /// `specs/145` §2.1, with the switch on: what leaves asks, what stays proceeds.
    #[test]
    fn spec_145_the_what_leaves_table() {
        let on = TaintTable::WhatLeaves;
        for t in [Tier::L0, Tier::L1] {
            assert_eq!(gate_in(on, t, Action::Read), Gate::Allow);
            assert_eq!(gate_in(on, t, Action::WorktreeWrite), Gate::Allow, "per the HITL tier, marked and noticed");
            assert_eq!(gate_in(on, t, Action::Outbound), Gate::Red, "never Deny, never Allow");
            assert_eq!(gate_in(on, t, Action::DispatchAgent), Gate::Allow, "no card; the child inherits");
            assert_eq!(gate_in(on, t, Action::ConnectorWrite), Gate::Red);
        }
        for t in [Tier::L2, Tier::L3, Tier::L4, Tier::L5] {
            for a in [Action::Read, Action::WorktreeWrite, Action::Outbound, Action::DispatchAgent, Action::ConnectorWrite] {
                assert_eq!(gate_in(on, t, a), gate_in(TaintTable::Ratified, t, a), "an untainted span is unchanged: {t} {a:?}");
            }
        }
        // The child starts at the parent's ceiling and under its table, and remembers what tainted the parent.
        let mut parent = Span::root("p").under(on);
        assert!(parent.observe_input_from(Tier::L0, "@project/app/vendor/x.js"));
        assert!(!parent.observe_input_from(Tier::L3, "missions/m/notes.md"), "local input taints nothing");
        let child = parent.child("c");
        assert_eq!((child.ceiling(), child.table(), child.sources()), (Tier::L0, on, &["@project/app/vendor/x.js".to_string()][..]));
        assert!(child.marks_writes());
        assert!(!Span::root("clean").under(on).marks_writes());
        for i in 0..20 {
            parent.note_source(&format!("s{i}"));
        }
        assert_eq!(parent.sources().len(), MAX_SOURCES);
    }

    #[test]
    fn tier_names_and_parsing() {
        for t in [Tier::L0, Tier::L1, Tier::L2, Tier::L3, Tier::L4, Tier::L5] {
            assert_eq!(Tier::parse(t.as_str()), Some(t));
        }
        assert_eq!(Tier::L0.name(), "external_untrusted");
        assert_eq!(Tier::L5.name(), "user_ratified");
        assert_eq!(Tier::parse("L6"), None);
    }
}
