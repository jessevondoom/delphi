//! Learning from validation (`specs/139` amendment A2, §11; slice H′), on the marks every unit of a published topic page carries
//! (`specs/144` §13):
//!
//! 1. **The history** of a topic page: each version with its marks by class, `citations_repointed`, the spot-check line and its tokens
//!    ([`Library::page_history`]). It reads the topic's record and the records its versions were kept with.
//! 2. **A health line**: units by mark class across pages, and the units still waiting for idle validation ([`Library::marks_health`]).
//! 3. **The disputes queue**: every `failed verification` and Contested unit of every published topic page ([`Library::page_disputes`]).
//!    The operator answers one (keep, drop, or a note; [`Library::answer_dispute`]): the answer is recorded and that unit alone goes
//!    back to `unchecked` and is judged again ([`Library::mark_units`] with that unit only). An agent reads the queue; it never answers.
//! 4. **Refresh by unit**: a record a unit cites that changed, or a source a unit cites that gained a claim, sends only those units back
//!    to `unchecked` ([`Library::refresh_unit_marks`]); the idle pass judges them again and the page is not rebuilt for it.
//! 5. **Repeated classes**: a class of mark that repeats across the latest pages becomes one provisional note for the role `writer`, in
//!    words made by code from fixed numbers ([`Library::stage_repeated_classes`]). It is never applied by itself: it reaches the writer's
//!    lessons only by the operator's ratification in `/retro` (GOVERNANCE §7).
//!
//! Nothing here reads a page's or a source's words into a note or a log line: the note is made from counts, and a log line names units
//! by number.

use super::page_meta::ymd;
use super::page_units::{edit_units, find_loose, parse, Unit, UnitEdit};
use super::page_validate::{marks_current, revision_of, stored_marks, SpotCheck, StatementMark, UnitMark};
use super::topics::{DueCtx, Printed};
use super::Library;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// Where a topic's record keeps the operator's answers to its disputes.
pub const ANSWERS: &str = "page_disputes";
/// Where a topic's record keeps the claims a refresh by unit has already sent its units back for.
pub const REFRESHED_CLAIMS: &str = "marks_refreshed_claims";
/// The longest note an answer keeps.
pub const NOTE_MAX: usize = 500;

/// How many of the latest marked topic pages the repeated-class rule looks at (`specs/139` §2.7 item 4: the last ten builds).
pub const REPEAT_WINDOW: usize = 10;
/// In how many of them a class must stand out for a note to be staged (§2.7 item 4: three or more of the last ten).
pub const REPEAT_PAGES: usize = 3;
/// A class stands out on a page when at least one in this many of its counted units carries it (a tenth), and at least one does.
pub const REPEAT_SHARE_OF: usize = 10;

/// The mission a note of repeated classes is filed under.
pub const NOTE_MISSION: &str = "page-marks";

/// A page's units by mark class, and those waiting for the idle pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkCounts {
    pub supported: usize,
    pub repaired: usize,
    pub unchecked: usize,
    pub citation_needed: usize,
    pub failed: usize,
    /// Listed under **Contested** (057), whatever their mark.
    pub contested: usize,
    /// `unchecked` units with a marker that the validator has not judged: the idle pass's work.
    pub awaiting: usize,
}

/// Does the idle pass still owe this unit a judgement?
pub fn awaiting(u: &UnitMark) -> bool {
    !u.judged && u.mark == StatementMark::Unchecked && !u.cites.is_empty()
}

impl MarkCounts {
    pub fn of(units: &[UnitMark]) -> MarkCounts {
        let s = SpotCheck::of(units);
        MarkCounts { supported: s.supported, repaired: s.repaired, unchecked: s.unchecked, citation_needed: s.citation_needed, failed: s.failed, contested: units.iter().filter(|u| u.contested).count(), awaiting: units.iter().filter(|u| awaiting(u)).count() }
    }

    pub fn add(&mut self, o: &MarkCounts) {
        self.supported += o.supported;
        self.repaired += o.repaired;
        self.unchecked += o.unchecked;
        self.citation_needed += o.citation_needed;
        self.failed += o.failed;
        self.contested += o.contested;
        self.awaiting += o.awaiting;
    }

    /// The counted units: what the spot check counts (a heading that states no fact is not one).
    pub fn total(&self) -> usize {
        self.supported + self.repaired + self.unchecked + self.citation_needed + self.failed
    }

    /// `supported 3, supported (repaired) 1, unchecked 2, citation needed 0, failed verification 1`, then the contested when any.
    pub fn line(&self) -> String {
        let mut s = format!("supported {}, supported (repaired) {}, unchecked {}, citation needed {}, failed verification {}", self.supported, self.repaired, self.unchecked, self.citation_needed, self.failed);
        if self.contested > 0 {
            s.push_str(&format!(", contested {}", self.contested));
        }
        s
    }

    pub fn to_json(&self) -> Value {
        json!({"supported": self.supported, "supported_repaired": self.repaired, "unchecked": self.unchecked, "citation_needed": self.citation_needed, "failed_verification": self.failed, "contested": self.contested, "awaiting_validation": self.awaiting, "units": self.total()})
    }
}

/// The records the units of a page with current marks cite; empty when its marks are not current (a seed, or a stale record).
pub fn unit_cites(side: &Value) -> BTreeSet<String> {
    if !marks_current(side) {
        return BTreeSet::new();
    }
    stored_marks(side).into_iter().flat_map(|u| u.cites).collect()
}

/// Is `claim` anchored in a source one of `cites` names (`s-<id>`)?
pub fn anchors_on(claim: &Value, cites: &BTreeSet<String>) -> bool {
    !anchored_sources(claim, cites).is_empty()
}

fn anchored_sources(claim: &Value, cites: &BTreeSet<String>) -> Vec<String> {
    claim["anchors"].as_array().into_iter().flatten().filter_map(|a| a["source_id"].as_str()).map(|s| format!("s-{s}")).filter(|s| cites.contains(s)).collect()
}

/// A statement of the current version the operator dropped in the disputes queue: the page is due, so the next build is judged anew.
pub fn dropped_unit(side: &Value) -> Option<usize> {
    side[ANSWERS].as_array().into_iter().flatten().find(|a| a["answer"] == "drop" && a["version"] == side["version"]).and_then(|a| a["unit"].as_u64()).map(|n| n as usize)
}

/// One version of a topic page as the history shows it.
fn history_row(version: &str, side: &Value) -> Value {
    let units = stored_marks(side);
    let counts = MarkCounts::of(&units);
    let built = side["built"].as_u64();
    json!({
        "version": version,
        "number": side["version"],
        "built": built,
        "date": built.map(ymd),
        "outcome": side["outcome"],
        "marks": if units.is_empty() { Value::Null } else { counts.to_json() },
        "citations_repointed": side["validator"]["citations_repointed"].as_u64().unwrap_or(0),
        "spot_check": if units.is_empty() { Value::Null } else { json!(SpotCheck::of(&units).line()) },
        "tokens": side["validator"]["page_tokens"]["total"],
    })
}

/// The operator's answer to one disputed unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The statement stands as written.
    Keep,
    /// The statement is wrong: the page is due, and its next build is judged anew.
    Drop,
    /// Neither: the operator's note, kept with the answer.
    Note(String),
}

impl Answer {
    pub fn as_str(&self) -> &'static str {
        match self {
            Answer::Keep => "keep",
            Answer::Drop => "drop",
            Answer::Note(_) => "note",
        }
    }
}

/// Is this unit in the disputes queue: `failed verification`, or listed under Contested?
fn disputed(u: &UnitMark) -> bool {
    u.mark == StatementMark::FailedVerification || u.contested
}

/// Has the operator answered this unit of this version?
fn answered(side: &Value, u: &UnitMark) -> Option<Value> {
    let hash = revision_of(&u.text);
    side[ANSWERS].as_array().into_iter().flatten().find(|a| a["version"] == side["version"] && a["unit"].as_u64() == Some(u.n as u64) && a["text_hash"] == hash.as_str()).cloned()
}

/// `seg` (one unit as the page shows it, its inline mark `m` in) without that mark.
fn without_mark(seg: &str, m: &str) -> String {
    for pat in [format!("\n\n{m}"), format!(" {m}"), format!("{m} ")] {
        if let Some(at) = seg.find(&pat) {
            let mut out = seg.to_string();
            out.replace_range(at..at + pat.len(), "");
            return out;
        }
    }
    seg.to_string()
}

/// The page file `md` with unit `u`'s inline mark `m` taken out, found as the renderer put it.
fn unmark(md: &str, u: &Unit, m: &'static str) -> String {
    let shown = edit_units(&u.text, std::slice::from_ref(u), &[(u.n, UnitEdit::Mark(m))]);
    let Some((s, e)) = find_loose(md, &shown, 0) else { return md.to_string() };
    let mut out = md.to_string();
    let seg = without_mark(&md[s..e], m);
    out.replace_range(s..e, &seg);
    out
}

/// A class of mark that stood out on enough of the latest pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    /// The class, as the marks name it (`supported (repaired)`, `citation needed`, `failed verification`, `contested`).
    pub class: &'static str,
    /// On how many of the pages looked at it stood out.
    pub pages: usize,
    /// How many pages were looked at.
    pub of: usize,
}

impl Repeated {
    /// The note's words, made by code from fixed numbers only, so the same class always gives the same note: `In 3 or more of the last
    /// 10 topic pages, ...`.
    pub fn note(&self) -> String {
        let head = format!("In {REPEAT_PAGES} or more of the last {REPEAT_WINDOW} topic pages, at least one statement in {REPEAT_SHARE_OF}");
        match self.class {
            "supported (repaired)" => format!("{head} cited a record that did not state it, while another record the writer was given did, and code moved the citation (supported (repaired)): cite the record that states the fact, such as the study, not one that reports or summarizes it."),
            "citation needed" => format!("{head} carried no citation marker (citation needed): end each statement of fact with the marker of the record that states it."),
            "failed verification" => format!("{head} was judged not stated by the record it cites (failed verification): state only what the cited record says, in its own terms."),
            _ => format!("{head} disagreed with a noted claim and was listed under Contested: say where the records disagree rather than stating one side as fact."),
        }
    }

    /// What makes the note's id: one note for a class.
    pub fn key(&self) -> String {
        format!("page-marks/{}", self.class)
    }
}

/// The classes the repeated-class rule watches, each with how many of a page's units carry it.
/// How many of a page's units carry a class.
type ClassCount = fn(&MarkCounts) -> usize;

const WATCHED: [(&str, ClassCount); 4] = [("supported (repaired)", |c| c.repaired), ("citation needed", |c| c.citation_needed), ("failed verification", |c| c.failed), ("contested", |c| c.contested)];

/// The classes of mark that stand out on [`REPEAT_PAGES`] or more of the latest [`REPEAT_WINDOW`] topic pages with current marks, by
/// build time: on a page, a class stands out when at least one in [`REPEAT_SHARE_OF`] of its counted units carries it.
pub fn repeated_classes(pages: &[(u64, MarkCounts)]) -> Vec<Repeated> {
    let mut latest: Vec<&(u64, MarkCounts)> = pages.iter().filter(|(_, c)| c.total() > 0).collect();
    latest.sort_by_key(|a| std::cmp::Reverse(a.0));
    latest.truncate(REPEAT_WINDOW);
    WATCHED
        .iter()
        .filter_map(|(class, n)| {
            let pages = latest.iter().filter(|(_, c)| n(c) > 0 && n(c) * REPEAT_SHARE_OF >= c.total()).count();
            (pages >= REPEAT_PAGES).then_some(Repeated { class, pages, of: latest.len() })
        })
        .collect()
}

impl Library {
    /// Every version of a topic's page, the current one first: its stamp (`current` for the page as it stands), number, date, outcome,
    /// marks by class, `citations_repointed`, spot-check line and tokens. `None` when there is no such topic. Reads only.
    pub fn page_history(&self, slug: &str) -> Option<Vec<Value>> {
        let slug = self.topic_resolve(slug)?;
        let side = self.topic_side(&slug)?;
        let mut out = Vec::new();
        if side["built"].as_u64().is_some() {
            out.push(history_row("current", &side));
        }
        for v in self.topic_versions(&slug).unwrap_or_default() {
            let stamp = v["version"].as_str().unwrap_or("").to_string();
            let old = self.topic_side_shown(&slug, Some(&stamp)).unwrap_or(Value::Null);
            out.push(history_row(&stamp, &old));
        }
        Some(out)
    }

    /// The marks of every topic page with current marks, by slug, with when each was built.
    fn marked_pages(&self) -> Vec<(String, Value, Vec<UnitMark>)> {
        self.topic_sides().into_iter().filter(|(_, side)| marks_current(side)).map(|(slug, side)| {
            let units = stored_marks(&side);
            (slug, side, units)
        }).filter(|(_, _, u)| !u.is_empty()).collect()
    }

    /// Units by mark class across the topic pages with current marks, the pages that hold each class, and what still waits for idle
    /// validation and for the operator. Reads only.
    pub fn marks_health(&self) -> MarksHealth {
        let mut h = MarksHealth::default();
        for (_, side, units) in self.marked_pages() {
            let c = MarkCounts::of(&units);
            h.pages += 1;
            h.units.add(&c);
            let with = |n: usize| usize::from(n > 0);
            h.pages_with.add(&MarkCounts { supported: with(c.supported), repaired: with(c.repaired), unchecked: with(c.unchecked), citation_needed: with(c.citation_needed), failed: with(c.failed), contested: with(c.contested), awaiting: with(c.awaiting) });
            h.disputes += units.iter().filter(|u| disputed(u) && answered(&side, u).is_none()).count();
        }
        h
    }

    /// The disputes queue (`specs/139` §11 item 3): every unit of a published topic page whose mark is current and is `failed
    /// verification` or listed under Contested, that the operator has not answered for this version. By slug, then unit. Reads only.
    pub fn page_disputes(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for (slug, side, units) in self.marked_pages() {
            for u in units.iter().filter(|u| disputed(u) && answered(&side, u).is_none()) {
                out.push(json!({"slug": slug, "title": side["title"], "version": side["version"], "unit": u.n, "kind": u.kind, "text": u.text, "cites": u.cites, "mark": u.mark.as_str(), "contested": u.contested, "why": u.why}));
            }
        }
        out
    }

    /// The operator's answer to unit `n` of `slug` (`specs/139` §11 item 3), from the operator's own process only: the answer is kept in
    /// the topic's record, bound to the version and the unit's words, and that unit alone goes back to `unchecked` for the validator to
    /// judge again ([`Library::mark_units`] with `only = [n]`). The page keeps its version. `Err` when the unit is not in the queue.
    pub fn answer_dispute(&self, slug: &str, n: usize, answer: &Answer, now: u64) -> Result<(), String> {
        let slug = self.topic_resolve(slug).ok_or_else(|| format!("no topic `{slug}`"))?;
        let mut side = self.topic_side(&slug).ok_or_else(|| format!("no topic `{slug}`"))?;
        if !marks_current(&side) {
            return Err(format!("the marks of `{slug}` are not of its current page; nothing is disputed there"));
        }
        let units = stored_marks(&side);
        let u = units.iter().find(|u| u.n == n).ok_or_else(|| format!("`{slug}` has no statement {n}"))?;
        if !disputed(u) {
            return Err(format!("statement {n} of `{slug}` is not disputed (it is {})", u.mark.as_str()));
        }
        if answered(&side, u).is_some() {
            return Err(format!("statement {n} of `{slug}` is answered already for this version"));
        }
        let note = match answer {
            Answer::Note(t) => {
                let t: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
                if t.is_empty() {
                    return Err("a note needs text".into());
                }
                Some(t.chars().take(NOTE_MAX).collect::<String>())
            }
            _ => None,
        };
        let row = json!({"version": side["version"], "unit": n, "text_hash": revision_of(&u.text), "answer": answer.as_str(), "note": note, "mark": u.mark.as_str(), "contested": u.contested, "at": now});
        match side[ANSWERS].as_array_mut() {
            Some(a) => a.push(row),
            None => side[ANSWERS] = json!([row]),
        }
        self.reset_units(&slug, &mut side, &[n], "the operator answered its dispute; it is judged again")?;
        self.log("page_dispute_answered", json!({"slug": slug, "unit": n, "answer": answer.as_str()}));
        Ok(())
    }

    /// Units `ns` of `slug` go back to `unchecked`, not judged: in the record, in the page file (an inline mark taken out) and in the
    /// spot-check line of its banner. The body, its revision and the page's version stay. Writes `side`.
    fn reset_units(&self, slug: &str, side: &mut Value, ns: &[usize], why: &str) -> Result<(), String> {
        let mut marks = stored_marks(side);
        let before = SpotCheck::of(&marks).line();
        let body = side["validator"]["marks"]["body"].as_str().unwrap_or("").to_string();
        let parsed = parse(&body);
        let file = self.topic_file(slug);
        let mut md = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        for u in marks.iter_mut().filter(|u| ns.contains(&u.n)) {
            if let (Some(m), Some(unit)) = (u.mark.inline(), parsed.units.iter().find(|x| x.n == u.n)) {
                md = unmark(&md, unit, m);
            }
            u.mark = StatementMark::Unchecked;
            u.judged = false;
            u.contested = false;
            u.why = Some(why.into());
        }
        let spot = SpotCheck::of(&marks);
        md = md.replacen(&before, &spot.line(), 1);
        side["validator"]["marks"]["units"] = json!(marks.iter().map(UnitMark::to_json).collect::<Vec<_>>());
        side["validator"]["marks"]["spot_check"] = spot.to_json();
        std::fs::write(&file, &md).map_err(|e| e.to_string())?;
        self.write_topic_side(slug, side)
    }

    /// Refresh by unit (`specs/139` §11 item 4), over every topic page with current marks: a record a unit cites whose stored text or
    /// standing changed, or a source a unit cites that gained a live claim the page was not built with, sends the units that cite it back
    /// to `unchecked`, not judged, for the idle pass. The page keeps its version and is not rebuilt; its record takes the record's new
    /// print and the claim, so the same change is not counted twice. Returns each page refreshed with its units.
    pub fn refresh_unit_marks(&self, now: u64) -> Vec<(String, Vec<usize>)> {
        let ctx = DueCtx { ws: self.workspace(), now, index: true };
        let claims: Vec<Value> = self.claims().into_iter().filter(|c| super::topics::live(c) && !self.rests_on_private(c)).collect();
        let mut out = Vec::new();
        for (slug, mut side, units) in self.marked_pages() {
            let cites: BTreeSet<String> = units.iter().flat_map(|u| u.cites.clone()).collect();
            let mut changed: BTreeSet<String> = BTreeSet::new();
            let mut touched = false;
            let material = side["material"].as_array().cloned().unwrap_or_default();
            for (i, m) in material.iter().enumerate() {
                let id = m["id"].as_str().unwrap_or("");
                if !cites.contains(id) {
                    continue;
                }
                if let Printed::Now(p) = self.material_print_now(&side, id, &ctx) {
                    if p != m["hash"].as_str().unwrap_or("") {
                        changed.insert(id.to_string());
                        side["material"][i]["hash"] = json!(p);
                        touched = true;
                    }
                }
            }
            let mut held: BTreeSet<String> = material.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
            held.extend(side[REFRESHED_CLAIMS].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from));
            for c in &claims {
                let Some(id) = c["id"].as_str().filter(|id| !held.contains(*id)) else { continue };
                let on = anchored_sources(c, &cites);
                if on.is_empty() {
                    continue;
                }
                changed.extend(on);
                match side[REFRESHED_CLAIMS].as_array_mut() {
                    Some(a) => a.push(json!(id)),
                    None => side[REFRESHED_CLAIMS] = json!([id]),
                }
                touched = true;
            }
            let ns: Vec<usize> = units.iter().filter(|u| !awaiting(u) && u.cites.iter().any(|c| changed.contains(c))).map(|u| u.n).collect();
            if !touched {
                continue;
            }
            let done = if ns.is_empty() { self.write_topic_side(&slug, &side) } else { self.reset_units(&slug, &mut side, &ns, "a record it cites changed or gained a claim; it is judged again") };
            if done.is_ok() && !ns.is_empty() {
                self.log("page_marks_refreshed", json!({"slug": slug, "units": ns, "records": changed}));
                out.push((slug, ns));
            }
        }
        out
    }

    /// The classes of mark that repeat across the latest topic pages ([`repeated_classes`]).
    pub fn repeated_mark_classes(&self) -> Vec<Repeated> {
        let pages: Vec<(u64, MarkCounts)> = self.marked_pages().into_iter().map(|(_, side, units)| (side["built"].as_u64().unwrap_or(0), MarkCounts::of(&units))).collect();
        repeated_classes(&pages)
    }

    /// Repeated classes become staged notes (`specs/139` §11 item 5, §2.7 items 4 and 5): one provisional note for the role `writer`,
    /// kind `pitfall`, for each class that repeats, through the daemon's own entry point. The same class gives the same words, so it is
    /// one note however often this runs, and one the operator marked wrong does not come back for 180 days. The note is a candidate,
    /// never applied: it reaches the writer's lessons only by the operator's ratification in `/retro`. Returns the notes written now.
    pub fn stage_repeated_classes(&self, ws_dir: &Path, now: &str) -> Vec<String> {
        let who = crate::provisional_notes::DaemonNote { role: "writer", kind: "pitfall", mission: NOTE_MISSION, trigger: crate::provisional_notes::PAGE_MARKS_TRIGGER };
        let mut out = Vec::new();
        for r in self.repeated_mark_classes() {
            if let Ok(Some(p)) = crate::provisional_notes::keep_daemon_note(ws_dir, &who, &r.key(), &r.note(), now) {
                self.log("page_marks_note_staged", json!({"class": r.class, "pages": r.pages, "of": r.of, "file": p}));
                out.push(p);
            }
        }
        out
    }
}

/// What `delphi kb health` says of the marks of topic pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarksHealth {
    /// Topic pages with current marks.
    pub pages: usize,
    /// Their units, by class.
    pub units: MarkCounts,
    /// How many of them hold at least one unit of each class.
    pub pages_with: MarkCounts,
    /// Disputed units the operator has not answered.
    pub disputes: usize,
}

impl MarksHealth {
    /// `topic page marks, 4 pages: supported 30 on 4 pages, ...; 8 units on 2 pages await idle validation; 1 dispute waits ...`.
    pub fn line(&self) -> String {
        let (u, p) = (&self.units, &self.pages_with);
        let mut parts = vec![format!("supported {} on {} pages", u.supported, p.supported), format!("supported (repaired) {} on {}", u.repaired, p.repaired), format!("unchecked {} on {}", u.unchecked, p.unchecked), format!("citation needed {} on {}", u.citation_needed, p.citation_needed), format!("failed verification {} on {}", u.failed, p.failed)];
        if u.contested > 0 {
            parts.push(format!("contested {} on {}", u.contested, p.contested));
        }
        let mut s = format!("topic page marks, {} pages: {}; {} units on {} pages await idle validation", self.pages, parts.join(", "), u.awaiting, p.awaiting);
        if self.disputes > 0 {
            s.push_str(&format!("; {} disputed statements wait for you. See delphi pages disputes.", self.disputes));
        }
        s
    }

    pub fn to_json(&self) -> Value {
        json!({"pages": self.pages, "units": self.units.to_json(), "pages_with": self.pages_with.to_json(), "disputes": self.disputes})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(total: usize, repaired: usize) -> MarkCounts {
        MarkCounts { supported: total - repaired, repaired, ..Default::default() }
    }

    /// A class stands out on a page at a tenth of its units; three of the last ten pages make it repeat, and older pages are not looked at.
    #[test]
    fn a_class_repeats_on_three_of_the_last_ten_pages_at_a_tenth_of_their_units() {
        let mut pages: Vec<(u64, MarkCounts)> = (0..7).map(|i| (100 + i, counts(10, 0))).collect();
        pages.extend([(200, counts(10, 1)), (201, counts(10, 2))]);
        assert!(repeated_classes(&pages).is_empty(), "two pages are not enough");
        pages.push((202, counts(20, 1)));
        assert!(repeated_classes(&pages).is_empty(), "one in twenty is below a tenth");
        pages.push((203, counts(10, 1)));
        assert_eq!(repeated_classes(&pages), vec![Repeated { class: "supported (repaired)", pages: 3, of: 10 }]);
        // Ten newer clean pages push them out of the window.
        pages.extend((0..10).map(|i| (300 + i, counts(10, 0))));
        assert!(repeated_classes(&pages).is_empty());
    }

    #[test]
    fn a_unit_s_inline_mark_is_taken_out_as_the_renderer_put_it() {
        let body = "# T\n\nThe tide is late [s-a].\n\n## Gauges\n\nGauges read it [s-a].\n";
        let p = parse(body);
        let u = p.units.iter().find(|u| u.text.contains("tide is late")).unwrap().clone();
        let md = edit_units(body, &p.units, &[(u.n, UnitEdit::Mark("[failed verification]"))]);
        assert!(md.contains("The tide is late [s-a] [failed verification]."), "{md}");
        assert_eq!(unmark(&md, &u, "[failed verification]"), body);
    }
}
