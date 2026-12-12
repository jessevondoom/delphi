//! The slice-quote ledger (`$DELPHI_HOME/merge/slice-quotes.jsonl`, spec 094 §22.5–§22.6).
//!
//! Append-only, `0600`, fail-closed on a wider mode or a broken line. Records the frozen slice list on first use and each
//! pull request merged under the quote, enforcing the 24-hour expiry, 6-PR cap, and once-per-slice bound.

use super::forge::Forge;
use super::record::blake3_hex;
use super::slices::{parse_red_team_marker, RedTeamMarker};
use delphi_core::time::{format_unix_millis, parse_rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const SLICE_QUOTES_FILE: &str = "slice-quotes.jsonl";
pub const DEFAULT_SLICE_QUOTE_HOURS: i64 = 24;
pub const DEFAULT_SLICE_QUOTE_MAX_PRS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LedgerEvent {
    Open {
        id: String,
        quote: String,
        spec: String,
        spec_blob: String,
        main_sha: String,
        slices: Vec<String>,
        #[serde(default)]
        red_team_slices: Vec<String>,
        first_used: String,
        expires: String,
        cap: usize,
    },
    Merge {
        id: String,
        pr: u64,
        head_sha: String,
        slices: Vec<String>,
        time: String,
        ledger_line: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedSlicePr {
    pub pr: u64,
    pub head_sha: String,
    pub slices: Vec<String>,
    pub time: String,
    pub ledger_line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceQuoteEntry {
    pub id: String,
    pub quote: String,
    pub spec: String,
    pub spec_blob: String,
    pub main_sha: String,
    pub slices: Vec<String>,
    pub red_team_slices: BTreeSet<String>,
    pub first_used: String,
    pub expires: String,
    pub cap: usize,
    pub merges: Vec<MergedSlicePr>,
}

impl SliceQuoteEntry {
    pub fn merged_slices(&self) -> BTreeSet<String> {
        self.merges.iter().flat_map(|m| m.slices.iter().map(|s| s.to_ascii_lowercase())).collect()
    }

    pub fn is_expired(&self, now_secs: Option<i64>) -> bool {
        match (now_secs, parse_rfc3339(&self.expires)) {
            (Some(now), Some(exp)) => now >= exp,
            _ => true,
        }
    }

    pub fn state(&self, now_secs: Option<i64>) -> &'static str {
        let done_set = self.merged_slices();
        if !self.slices.is_empty() && self.slices.iter().all(|s| done_set.contains(&s.to_ascii_lowercase())) {
            return "done";
        }
        if self.is_expired(now_secs) {
            return "expired";
        }
        if self.merges.len() >= self.cap {
            return "capped";
        }
        "open"
    }

    pub fn summary_prs(&self) -> String {
        if self.merges.is_empty() {
            "none".into()
        } else {
            self.merges.iter().map(|m| format!("#{} ({})", m.pr, m.slices.join(","))).collect::<Vec<_>>().join(", ")
        }
    }
}

pub fn quote_id(spec_path: &str, quote: &str) -> String {
    blake3_hex(&format!("{spec_path}\n{quote}"))
}

pub fn add_hours_rfc3339(ts: &str, hours: i64) -> Result<String, String> {
    let secs = parse_rfc3339(ts).ok_or_else(|| format!("invalid timestamp `{ts}`"))?;
    Ok(format_unix_millis(secs + hours * 3600, 0))
}

pub struct SliceQuoteLedger {
    path: PathBuf,
}

impl SliceQuoteLedger {
    pub fn at(home: &Path) -> Self {
        Self { path: home.join("merge").join(SLICE_QUOTES_FILE) }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load all entries, failing closed on mode wider than `0600` or any unparseable line (§22.5).
    pub fn load(&self) -> Result<Vec<SliceQuoteEntry>, String> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let meta = fs::metadata(&self.path).map_err(|e| format!("cannot stat {}: {e}", self.path.display()))?;
        let mode = meta.permissions().mode() & 0o777;
        if (mode & 0o177) != 0 {
            return Err(format!(
                "{} has mode {:o} (wider than 0600); refusing every slice quote",
                self.path.display(),
                mode
            ));
        }
        let raw = fs::read_to_string(&self.path).map_err(|e| format!("cannot read {}: {e}", self.path.display()))?;
        let mut order: Vec<String> = Vec::new();
        let mut by_id: BTreeMap<String, SliceQuoteEntry> = BTreeMap::new();
        for (idx, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let ev: LedgerEvent = serde_json::from_str(t).map_err(|e| {
                format!(
                    "{}:{} is malformed ({e}); refusing every slice quote",
                    self.path.display(),
                    idx + 1
                )
            })?;
            match ev {
                LedgerEvent::Open { id, quote, spec, spec_blob, main_sha, slices, red_team_slices, first_used, expires, cap } => {
                    if !by_id.contains_key(&id) {
                        order.push(id.clone());
                        by_id.insert(
                            id.clone(),
                            SliceQuoteEntry {
                                id,
                                quote,
                                spec,
                                spec_blob,
                                main_sha,
                                slices,
                                red_team_slices: red_team_slices.into_iter().collect(),
                                first_used,
                                expires,
                                cap,
                                merges: Vec::new(),
                            },
                        );
                    }
                }
                LedgerEvent::Merge { id, pr, head_sha, slices, time, ledger_line } => {
                    let Some(entry) = by_id.get_mut(&id) else {
                        return Err(format!(
                            "{}:{} references unknown quote id `{id}`; refusing every slice quote",
                            self.path.display(),
                            idx + 1
                        ));
                    };
                    entry.merges.push(MergedSlicePr { pr, head_sha, slices, time, ledger_line });
                }
            }
        }
        Ok(order.into_iter().filter_map(|id| by_id.remove(&id)).collect())
    }

    pub fn append(&self, ev: &LedgerEvent) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        }
        let mut f = OpenOptions::new().create(true).append(true).mode(0o600).open(&self.path)?;
        let mut line = serde_json::to_string(ev).map_err(std::io::Error::other)?;
        line.push('\n');
        f.write_all(line.as_bytes())?;
        f.sync_all()
    }
}

/// Format the digest for `delphi merge quotes [--open] [--json]` (§22.6).
pub fn quotes_report(forge: Option<&dyn Forge>, home: &Path, open_only: bool, json_out: bool, now: &str) -> Result<String, String> {
    let entries = SliceQuoteLedger::at(home).load()?;
    let now_secs = parse_rfc3339(now);
    let filtered: Vec<&SliceQuoteEntry> = entries.iter().filter(|e| !open_only || e.state(now_secs) == "open").collect();

    if json_out {
        let rows: Vec<serde_json::Value> = filtered
            .iter()
            .map(|e| {
                let prs: Vec<serde_json::Value> = e
                    .merges
                    .iter()
                    .map(|m| {
                        let marker = marker_summary(forge, m.pr, &m.head_sha);
                        json!({
                            "pr": m.pr,
                            "head_sha": m.head_sha,
                            "slices": m.slices,
                            "time": m.time,
                            "ledger_line": m.ledger_line,
                            "red_team_marker": marker,
                        })
                    })
                    .collect();
                json!({
                    "id": e.id,
                    "quote": e.quote,
                    "spec": e.spec,
                    "spec_blob": e.spec_blob,
                    "main_sha": e.main_sha,
                    "slices": e.slices,
                    "first_used": e.first_used,
                    "expires": e.expires,
                    "cap": e.cap,
                    "state": e.state(now_secs),
                    "prs": prs,
                })
            })
            .collect();
        return serde_json::to_string_pretty(&json!({ "quotes": rows })).map_err(|e| e.to_string());
    }

    if filtered.is_empty() {
        return Ok(format!("slice quotes: none{}", if open_only { " open" } else { "" }));
    }
    let mut lines = Vec::new();
    for e in filtered {
        let st = e.state(now_secs);
        lines.push(format!(
            "[{}] {} ({} of {}): {} [{}] \"{}\"",
            st,
            &e.id[..e.id.len().min(10)],
            e.merges.len(),
            e.cap,
            e.spec,
            e.slices.join(", "),
            e.quote
        ));
        lines.push(format!("  first_used={} expires={}", e.first_used, e.expires));
        for m in &e.merges {
            let rt = match marker_summary(forge, m.pr, &m.head_sha) {
                Some(v) => format!(
                    " | red-team: {} at {} (+{} lines)",
                    v["verdict"].as_str().unwrap_or("?"),
                    super::short(v["read_at"].as_str().unwrap_or("?")),
                    v["diff_lines"].as_u64().unwrap_or(0)
                ),
                None => String::new(),
            };
            lines.push(format!("  - PR #{} [{}] head {} at {}{}", m.pr, m.slices.join(", "), super::short(&m.head_sha), m.time, rt));
        }
    }
    Ok(lines.join("\n"))
}

fn marker_summary(forge: Option<&dyn Forge>, pr: u64, head_sha: &str) -> Option<serde_json::Value> {
    let f = forge?;
    let comments = f.pr_comments(pr).ok()?;
    let m: RedTeamMarker = comments.iter().filter_map(|c| parse_red_team_marker(c)).next_back()?;
    let diff_lines = f.compare_diff_lines(&m.read_at, head_sha).unwrap_or(0);
    Some(json!({
        "spec": m.spec,
        "slices": m.slices,
        "read_at": m.read_at,
        "verdict": m.verdict,
        "seat": m.seat,
        "record": m.record,
        "diff_lines": diff_lines,
    }))
}

/// One line per open slice quote for `delphi merge status` (§22.6).
pub fn status_lines(home: &Path, now: &str) -> Vec<String> {
    match SliceQuoteLedger::at(home).load() {
        Ok(entries) => {
            let now_secs = parse_rfc3339(now);
            entries
                .into_iter()
                .filter(|e| e.state(now_secs) == "open")
                .map(|e| {
                    format!(
                        "slice-quote {}: {} [{}] ({} of {}, expires {})",
                        &e.id[..e.id.len().min(10)],
                        e.spec,
                        e.slices.join(", "),
                        e.merges.len(),
                        e.cap,
                        e.expires
                    )
                })
                .collect()
        }
        Err(e) => vec![format!("slice-quotes: {e}")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::errors::Errors;
    use crate::merge::fake::FakeForge;
    use crate::merge::record::Ledger;
    use crate::merge::slices::TRACKER_PREFIX;
    use crate::merge::{merge_one, merge_one_by_slice, Ctx, Outcome};
    use std::cell::Cell;
    use std::time::Duration;

    struct SilentTerm;
    impl crate::merge::approve::Terminal for SilentTerm {
        fn is_interactive(&self) -> bool {
            false
        }
        fn show(&mut self, _: &str) {}
        fn ask(&mut self, _: &str) -> Option<String> {
            None
        }
    }

    const SPEC_8: &str = r#"---
id: spec-138b
status: approved
---
# Spec 138b

| Slice | Content | Blocked by |
| :-- | :-- | :-- |
| S1 | One | |
| S2 | Two | |
| S3 | Three | |
| S4 | Four | |
| S5 | Five | |
| S6 | Six | |
| S7 | Seven | |
| S8 | Eight | |
"#;

    fn seed(f: &FakeForge, pr: u64, head: &str, slice: &str, spec_text: &str) {
        let tracker = format!("{TRACKER_PREFIX}138b/{slice}.md");
        f.with_ready_pr(pr, head, &[&tracker, "src/a.rs"]);
        f.edit(pr, |p| {
            p.commit_messages = vec![format!("Build {slice}\n\nImplements-Spec: specs/138b-app-controls.md\n")];
        });
        let mut st = f.st.borrow_mut();
        st.files.insert(("main".into(), "specs/138b-app-controls.md".into()), spec_text.into());
        st.files.insert((head.into(), "specs/138b-app-controls.md".into()), spec_text.into());
        st.files.insert((head.into(), tracker), format!("# {slice}\n"));
    }

    thread_local! {
        static TEST_NOW: Cell<&'static str> = const { Cell::new("2026-12-10T00:00:00Z") };
    }
    fn fake_now() -> String {
        TEST_NOW.with(|c| c.get().to_string())
    }

    fn run_slice(f: &FakeForge, home: &Path, pr: u64, quote: &str, now: &'static str) -> Outcome {
        crate::merge::slices::past_inherited_lock(|| run_slice_once(f, home, pr, quote, now))
    }

    fn run_slice_once(f: &FakeForge, home: &Path, pr: u64, quote: &str, now: &'static str) -> Outcome {
        TEST_NOW.with(|c| c.set(now));
        let ledger = Ledger::at(home);
        let errors = Errors::at(home);
        let mut term = SilentTerm;
        let mut ctx = Ctx {
            forge: f,
            ledger: &ledger,
            errors: &errors,
            term: &mut term,
            quote: Some(quote.into()),
            dry_run: false,
            git: None,
            session: None,
            settle: Duration::ZERO,
            now: fake_now,
            refresh: None,
            claims: None,
            rollup: None,
            lane: None,
        };
        merge_one_by_slice(&mut ctx, pr, home)
    }

    #[test]
    fn ac_38d_and_38e_ledger_freezing_cap_expiry_once_per_slice_and_record() {
        let t = tempfile::tempdir().unwrap();
        let f = FakeForge::default();

        // 1. First use freezes S1..S7 (S9 added later stays outside the range).
        seed(&f, 1, "h1", "S1", SPEC_8);
        assert!(matches!(run_slice(&f, t.path(), 1, "merge 138b S1 through S7", "2026-12-10T00:00:00Z"), Outcome::Merged { pr: 1, .. }));

        // File mode is 0600.
        let sq = SliceQuoteLedger::at(t.path());
        assert_eq!(fs::metadata(sq.path()).unwrap().permissions().mode() & 0o777, 0o600);

        // Record & PR comment carry `chat-quote-slice`, quote verbatim, quote_id, and `self_attested: true` (AC-38e).
        let ledger_rows = Ledger::at(t.path()).read();
        assert_eq!(ledger_rows[0]["attestation"], "chat-quote-slice");
        assert_eq!(ledger_rows[0]["self_attested"], true);
        assert_eq!(ledger_rows[0]["quote"], "merge 138b S1 through S7");
        assert!(ledger_rows[0]["quote_id"].as_str().is_some());
        let comment = f.st.borrow().comments.last().unwrap().1.clone();
        assert!(comment.contains("chat-quote-slice") && comment.contains("merge 138b S1 through S7") && comment.contains("1 of 6"));

        // 2. Adding S9 to the spec between S1 and S7 does not widen the frozen list.
        let spec_with_s9 = SPEC_8.replace("| S7 | Seven | |", "| S9 | Nine | |\n| S7 | Seven | |");
        seed(&f, 2, "h2", "S9", &spec_with_s9);
        assert!(matches!(run_slice(&f, t.path(), 2, "merge 138b S1 through S7", "2026-12-10T01:00:00Z"), Outcome::Refused { .. }));

        // 3. Merging S1 again under the same quote is refused (once per slice).
        seed(&f, 3, "h3", "S1", SPEC_8);
        assert!(matches!(run_slice(&f, t.path(), 3, "merge 138b S1 through S7", "2026-12-10T02:00:00Z"), Outcome::Refused { .. }));

        // 4. Merging S2..S6 reaches cap of 6 PRs; 7th PR (S7) is refused.
        for (pr, sl) in [(4, "S2"), (5, "S3"), (6, "S4"), (7, "S5"), (8, "S6")] {
            seed(&f, pr, &format!("h{pr}"), sl, SPEC_8);
            assert!(matches!(run_slice(&f, t.path(), pr, "merge 138b S1 through S7", "2026-12-10T03:00:00Z"), Outcome::Merged { .. }));
        }
        seed(&f, 9, "h9", "S7", SPEC_8);
        assert!(matches!(run_slice(&f, t.path(), 9, "merge 138b S1 through S7", "2026-12-10T04:00:00Z"), Outcome::Refused { .. }));

        // `quotes --json` lists the quote, its PRs, slices, and state `capped`.
        let rep = quotes_report(Some(&f), t.path(), false, true, "2026-12-10T04:00:00Z").unwrap();
        let v: serde_json::Value = serde_json::from_str(&rep).unwrap();
        assert_eq!(v["quotes"][0]["state"], "capped");
        assert_eq!(v["quotes"][0]["prs"].as_array().unwrap().len(), 6);

        // 5. Expiry after 24h on a fresh quote, and same words stay refused after expiry.
        let t2 = tempfile::tempdir().unwrap();
        seed(&f, 10, "h10", "S1", SPEC_8);
        assert!(matches!(run_slice(&f, t2.path(), 10, "merge 138b S1, S2", "2026-12-10T00:00:00Z"), Outcome::Merged { .. }));
        seed(&f, 11, "h11", "S2", SPEC_8);
        assert!(matches!(run_slice(&f, t2.path(), 11, "merge 138b S1, S2", "2026-12-11T00:00:00Z"), Outcome::Refused { .. }));
        assert!(matches!(run_slice(&f, t2.path(), 11, "merge 138b S1, S2", "2026-12-11T01:00:00Z"), Outcome::Refused { .. }));

        // 6. Mode 0644 or broken line refuses slice quotes while number quotes still work.
        fs::set_permissions(SliceQuoteLedger::at(t2.path()).path(), fs::Permissions::from_mode(0o644)).unwrap();
        seed(&f, 12, "h12", "S2", SPEC_8);
        assert!(matches!(run_slice(&f, t2.path(), 12, "merge 138b S2", "2026-12-10T05:00:00Z"), Outcome::Refused { .. }));

        // Number quote still works!
        let ledger = Ledger::at(t2.path());
        let errors = Errors::at(t2.path());
        let mut term = SilentTerm;
        let mut ctx_num = Ctx {
            forge: &f,
            ledger: &ledger,
            errors: &errors,
            term: &mut term,
            quote: Some("merge #12".into()),
            dry_run: false,
            git: None,
            session: None,
            settle: Duration::ZERO,
            now: fake_now,
            refresh: None,
            claims: None,
            rollup: None,
            lane: None,
        };
        assert!(matches!(merge_one(&mut ctx_num, 12, None), Outcome::Merged { pr: 12, .. }));

        // Broken JSON line also fails closed.
        fs::set_permissions(SliceQuoteLedger::at(t2.path()).path(), fs::Permissions::from_mode(0o600)).unwrap();
        fs::OpenOptions::new().append(true).open(SliceQuoteLedger::at(t2.path()).path()).unwrap().write_all(b"{broken\n").unwrap();
        seed(&f, 13, "h13", "S2", SPEC_8);
        assert!(matches!(run_slice(&f, t2.path(), 13, "merge 138b S2", "2026-12-10T05:00:00Z"), Outcome::Refused { .. }));
    }
}
