//! Source triage's measures in the weekly digest (`specs/098` §20.3 R9, slice A1-S4), and the stop rule of §20.7 item 2.
//!
//! Everything is counted by code from what is already on disk, read once a week, and nothing is written:
//! - steps spent on failed fetches: the research records' runs that ended this week, and their `fetch_failed` refusals, one step
//!   each (a fetch that went out and failed is charged a step);
//! - the share of kept claims from trusted hosts: the library's claims created this week, and whether a source they cite was
//!   trusted when it was captured (`trusted_entry` in its meta);
//! - triage answers by choice: the operator log's card answers this week, and the snoozes `not now` began this week;
//! - hosts trusted by triage and rejected, in all, from the operator's file;
//! - claims disproved this week, by the host of their sources;
//! - the hosts awaiting triage (`specs/098` §22.2 item 3): how many, and up to five with their counts, for `delphi sources pending`.
//!
//! Hosts are shown as data (`observe::sanitize`).

use crate::library::Library;
use delphi_adapter::research::trusted::{Fetch, TrustedList};
use delphi_core::knowledge_status::Status;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const WEEK: i64 = 7 * 24 * 60 * 60;
const DAY: i64 = 24 * 60 * 60;
/// §20.7 item 2: the mix of answers is shown after this many answered cards, or this many days after the first.
const STOP_ANSWERS: u64 = 20;
const STOP_DAYS: i64 = 30;
/// Disproved hosts listed, most first.
const TOP_HOSTS: usize = 5;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Triage {
    /// Research runs that ended this week, the steps they used and how many went on failed fetches.
    pub runs: u64,
    pub run_steps: u64,
    pub failed_fetches: u64,
    /// Claims kept this week, and of them the ones citing a source that was trusted when captured.
    pub claims_kept: u64,
    pub claims_trusted: u64,
    /// Card answers this week by choice: `trust`, `reject`, `not_now`.
    pub answers: BTreeMap<String, u64>,
    /// Hosts in the operator's file: trusted by triage (observed-only) and rejected.
    pub trusted_total: u64,
    pub rejected_total: u64,
    /// Claims disproved this week, by host, most first.
    pub disproved: Vec<(String, u64)>,
    /// §20.7 item 2, once it applies: the mix of all answers so far, and whether the operator now decides if triage continues.
    pub stop: Option<(BTreeMap<String, u64>, bool)>,
    /// §22.2 item 3: the hosts awaiting triage now, most claims first (the line names at most five).
    pub awaiting: Vec<crate::source_triage::Pending>,
}

impl Triage {
    /// Is there anything this week worth a line?
    pub fn has_news(&self) -> bool {
        self.runs > 0 || self.answers.values().sum::<u64>() > 0 || !self.disproved.is_empty() || self.stop.as_ref().is_some_and(|(_, decide)| *decide) || !self.awaiting.is_empty()
    }
}

fn within(at: Option<&str>, now: i64) -> bool {
    at.and_then(delphi_core::time::parse_rfc3339).is_some_and(|t| t <= now && now - t < WEEK)
}

pub fn collect(ws: &Path, home: &Path, now: i64, thresholds: &crate::source_triage::Thresholds) -> Triage {
    let snooze_days = thresholds.snooze_days;
    let mut t = Triage::default();

    for (_, rec) in crate::research_record::list(ws) {
        let mut this_week = BTreeSet::new();
        for run in rec["runs"].as_array().into_iter().flatten() {
            if within(run["ended"].as_str(), now) {
                t.runs += 1;
                t.run_steps += run["steps"].as_u64().unwrap_or(0);
                this_week.insert(run["run_id"].as_str().unwrap_or("").to_string());
            }
        }
        t.failed_fetches += rec["refused"].as_array().into_iter().flatten().filter(|r| r["reason"] == "fetch_failed" && this_week.contains(r["run"].as_str().unwrap_or("\u{0}"))).count() as u64;
    }

    let lib = Library::in_home(home);
    let mut disproved: BTreeMap<String, u64> = BTreeMap::new();
    for c in lib.claims() {
        let metas: Vec<Value> = c["anchors"].as_array().into_iter().flatten().filter_map(|a| a["source_id"].as_str()).filter_map(|sid| lib.read_meta(sid)).collect();
        if within(c["created"].as_str(), now) {
            t.claims_kept += 1;
            if metas.iter().any(|m| m["trusted_entry"].is_object()) {
                t.claims_trusted += 1;
            }
        }
        if crate::library::claims::status(&c) == Status::Disproved && within(c["disproved_by"]["at"].as_str(), now) {
            let hosts: BTreeSet<String> = metas.iter().filter_map(|m| m["canonical_url"].as_str()).filter_map(crate::source_triage::host_of).collect();
            for h in hosts {
                *disproved.entry(h).or_default() += 1;
            }
        }
    }
    let mut d: Vec<(String, u64)> = disproved.into_iter().collect();
    d.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    d.truncate(TOP_HOSTS);
    t.disproved = d;

    // Answers: a card's trust or reject is in the operator log with its card; `not now` is a snooze that began `snooze_days` before it ends.
    let mut all: BTreeMap<String, u64> = BTreeMap::new();
    let mut first: Option<i64> = None;
    let mut seen = |choice: &str, at: i64, t: &mut Triage| {
        *all.entry(choice.to_string()).or_default() += 1;
        first = Some(first.map_or(at, |f| f.min(at)));
        if at <= now && now - at < WEEK {
            *t.answers.entry(choice.to_string()).or_default() += 1;
        }
    };
    let log = std::fs::read_to_string(crate::operator_sources::log_file(home)).unwrap_or_default();
    for v in log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let (Some(choice), Some(at)) = (v["choice"].as_str(), v["at"].as_str().and_then(delphi_core::time::parse_rfc3339)) else { continue };
        if v["card"].is_string() && matches!(choice, "trust" | "reject") {
            seen(choice, at, &mut t);
        }
    }
    let state = crate::source_triage::State::load(ws);
    for s in state.hosts.values() {
        if let Some(until) = s.snoozed_until.as_deref().and_then(delphi_core::time::parse_rfc3339) {
            seen("not_now", until - snooze_days * DAY, &mut t);
        }
    }
    let answered: u64 = all.values().sum();
    if answered >= STOP_ANSWERS || first.is_some_and(|f| now - f >= STOP_DAYS * DAY) {
        let trust = all.get("trust").copied().unwrap_or(0);
        let decide = answered < 5 || trust * 10 > answered * 9;
        t.stop = Some((all, decide));
    }

    if let Ok(text) = std::fs::read_to_string(crate::operator_sources::file(home)) {
        if let Ok(list) = TrustedList::parse("", Some(&text)) {
            t.trusted_total = list.sources().filter(|s| s.fetch == Fetch::Observed).count() as u64;
            t.rejected_total = list.blocked_hosts().len() as u64;
        }
    }

    // §22.2 item 3: a host on a trusted list or rejected since it was noted no longer awaits triage. With lists that cannot be read,
    // nothing is left out (a host listed that is already decided only costs a line).
    let lists = crate::research_setup::lists(ws, home).ok();
    let untrusted = |h: &str| lists.as_ref().is_none_or(|l| l.lookup(h).is_none() && !l.blocks(h));
    t.awaiting = crate::source_triage::pending(&state, &delphi_core::time::format_unix_millis(now, 0), thresholds, &untrusted);
    t
}

fn mix(m: &BTreeMap<String, u64>) -> String {
    let g = |k: &str| m.get(k).copied().unwrap_or(0);
    format!("trust {}, reject {}, not now {}", g("trust"), g("reject"), g("not_now"))
}

/// The digest's sentences for source triage, or an empty string when there is nothing to say.
pub fn text(t: &Triage) -> String {
    if !t.has_news() {
        return String::new();
    }
    let mut out = vec![format!("Source triage this week: {} of {} research steps went on failed fetches ({} run{}).", t.failed_fetches, t.run_steps, t.runs, if t.runs == 1 { "" } else { "s" })];
    if t.claims_kept > 0 {
        out.push(format!("{} of {} claims kept cite a trusted host ({}%).", t.claims_trusted, t.claims_kept, t.claims_trusted * 100 / t.claims_kept));
    }
    out.push(format!("Cards answered: {}. Trusted by triage in all: {}; rejected: {}.", mix(&t.answers), t.trusted_total, t.rejected_total));
    if !t.disproved.is_empty() {
        let hosts: Vec<String> = t.disproved.iter().map(|(h, n)| format!("{} ({n})", crate::observe::sanitize(h))).collect();
        out.push(format!("Claims disproved, by host: {}.", hosts.join(", ")));
    }
    if let Some(line) = crate::source_triage::digest_line(&t.awaiting) {
        out.push(line);
    }
    if let Some((all, decide)) = &t.stop {
        out.push(format!("All answers so far: {}.", mix(all)));
        if *decide {
            out.push("By the stop rule (spec 098 §20.7 item 2), you decide whether source triage continues: fewer than 5 cards were answered, or more than 90% were trust.".into());
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: &str = "2026-12-06T12:00:00Z";

    fn now() -> i64 {
        delphi_core::time::parse_rfc3339(NOW).unwrap()
    }

    fn ago(days: i64) -> String {
        delphi_core::time::format_unix_millis(now() - days * DAY, 0)
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn the_measures_are_counted_by_code_for_this_week_only() {
        let (ws, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (ws, home) = (ws.path(), home.path());
        // Two runs this week (15 and 10 steps, three failed fetches between them) and one older run.
        write(
            &ws.join("research/topics/harbour-0a1b2c3d/record.json"),
            &json!({"topic_id": "harbour-0a1b2c3d", "runs": [{"run_id": "r1", "ended": ago(1), "steps": 15}, {"run_id": "r2", "ended": ago(3), "steps": 10}, {"run_id": "r0", "ended": ago(20), "steps": 15}],
                "refused": [{"run": "r1", "reason": "fetch_failed"}, {"run": "r1", "reason": "fetch_failed"}, {"run": "r2", "reason": "fetch_failed"}, {"run": "r2", "reason": "not_observed"}, {"run": "r0", "reason": "fetch_failed"}]})
                .to_string(),
        );
        // Card answers this week (one trust, one reject), a terminal trust (no card) and an older card answer.
        let log = [
            json!({"at": ago(2), "host": "a.example", "choice": "trust", "card": "raised:1"}),
            json!({"at": ago(2), "host": "b.example", "choice": "reject", "card": "raised:2"}),
            json!({"at": ago(1), "host": "c.example", "choice": "trust", "card": null}),
            json!({"at": ago(12), "host": "d.example", "choice": "trust", "card": "raised:3"}),
        ];
        write(&crate::operator_sources::log_file(home), &log.iter().map(|v| v.to_string() + "\n").collect::<String>());
        write(
            &crate::operator_sources::file(home),
            "[[source]]\nhost = \"a.example\"\nkind = \"news\"\nfetch = \"observed\"\nexact = true\nreuse = \"summary-only\"\n\n[[source]]\nhost = \"b.example\"\nreuse = \"full\"\nblock = true\n",
        );
        // One `not now` begun this week (a 30-day snooze ending in 28 days).
        let until = delphi_core::time::format_unix_millis(now() + 28 * DAY, 0);
        write(&ws.join("research/source-triage.json"), &json!({"hosts": {"e.example": {"runs": 2, "claims": 3, "snoozed_until": until}}}).to_string());

        let t = collect(ws, home, now(), &Default::default());
        assert_eq!((t.runs, t.run_steps, t.failed_fetches), (2, 25, 3));
        assert_eq!(t.answers, BTreeMap::from([("trust".into(), 1), ("reject".into(), 1), ("not_now".into(), 1)]));
        assert_eq!((t.trusted_total, t.rejected_total), (1, 1));
        assert!(t.stop.is_none(), "4 answers, the first 12 days ago: the stop rule does not apply yet");
        let said = text(&t);
        assert!(said.starts_with("Source triage this week: 3 of 25 research steps went on failed fetches (2 runs)."), "{said}");
        assert!(said.contains("Cards answered: trust 1, reject 1, not now 1. Trusted by triage in all: 1; rejected: 1."), "{said}");

        // A month after the first answer, with mostly trust: the stop rule asks the operator.
        let t = collect(ws, home, now() + 20 * DAY, &Default::default());
        let (all, decide) = t.stop.clone().expect("30 days since the first answer");
        assert_eq!(all.values().sum::<u64>(), 4);
        assert!(decide, "fewer than 5 answered");
        assert!(text(&t).contains("you decide whether source triage continues"), "{}", text(&t));
    }

    /// `specs/098` AC 098-A3-13: the weekly digest's line names at most five hosts awaiting triage, each with its count, and says how
    /// many there are; a host the operator trusted or rejected since, or one below R8's thresholds, is not counted.
    #[test]
    fn weekly_digest_lists_at_most_five_hosts_awaiting_triage() {
        let (ws, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (ws, home) = (ws.path(), home.path());
        let mut hosts = serde_json::Map::new();
        for i in 0..7u32 {
            hosts.insert(format!("h{i}.example"), json!({"runs": 1, "claims": 3 + i, "last_run": "r"}));
        }
        hosts.insert("below.example".into(), json!({"runs": 1, "claims": 1, "last_run": "r"}));
        hosts.insert("trusted.example".into(), json!({"runs": 5, "claims": 50, "last_run": "r"}));
        hosts.insert("rejected.example".into(), json!({"runs": 5, "claims": 40, "last_run": "r"}));
        write(&ws.join("research/source-triage.json"), &json!({"version": 1, "hosts": hosts}).to_string());
        write(
            &crate::operator_sources::file(home),
            "[[source]]\nhost = \"trusted.example\"\nkind = \"news\"\nfetch = \"observed\"\nexact = true\nreuse = \"summary-only\"\n\n[[source]]\nhost = \"rejected.example\"\nreuse = \"full\"\nblock = true\n",
        );
        let t = collect(ws, home, now(), &Default::default());
        assert_eq!(t.awaiting.len(), 7, "{:?}", t.awaiting);
        assert!(t.has_news(), "hosts awaiting triage are worth the weekly line");
        let said = text(&t);
        assert!(said.contains("7 hosts await triage: h6.example (9), h5.example (8), h4.example (7), h3.example (6), h2.example (5); `delphi sources pending` lists them."), "{said}");
        for absent in ["h1.example", "h0.example", "below.example", "trusted.example", "rejected.example"] {
            assert!(!said.contains(absent), "{absent} in {said}");
        }
    }

    #[test]
    fn nothing_on_disk_says_nothing() {
        let (ws, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = collect(ws.path(), home.path(), now(), &Default::default());
        assert_eq!(t, Triage::default());
        assert_eq!(text(&t), "");
    }
}
