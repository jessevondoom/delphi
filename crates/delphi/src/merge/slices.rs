//! Slice-quote merge parsing, binding, and refusals (spec 094 §22, Amendment 094-A1).
//!
//! A slice quote (`delphi merge <PR> --operator-said "<words>" --by-slice`) lets the operator approve a set of slices of one
//! spec in advance, bounded to one PR at a time, green CI, no gate paths, no `specs/` edits, bundle size limits (OQ-38-4),
//! red-team markers where required, and `$DELPHI_HOME/merge/slice.lock`.

use super::approve::quote_ok;
use super::check::Verdict;
use super::forge::Forge;
use super::gates;
use super::record::{spec_approval, spec_links};
use crate::machine;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const TRACKER_PREFIX: &str = "missions/2026-10-23-foundational-design/tracker/";
pub const SLICE_LOCK_FILE: &str = "slice.lock";
/// OQ-38-4: bundle rule's bounds for a slice-quote merge.
pub const MAX_SLICES_PER_PR: usize = 5;
pub const MAX_HANDWRITTEN_LINES: u64 = 1200;

/// One row of a spec's `Slice` table on `origin/main` (or a frozen copy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecSlice {
    pub id: String,
    pub needs_red_team_read: bool,
}

/// A parsed and resolved slice quote against `SPEC` on `origin/main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceQuote {
    pub quote: String,
    pub spec_num: String,
    pub spec_path: String,
    pub slices: Vec<String>,
    /// Slices in `slices` whose row in `SPEC` requires a `red-team read`.
    pub red_team_slices: BTreeSet<String>,
}

/// A parsed `delphi-red-team-read:` PR comment marker (§22.4 item 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedTeamMarker {
    pub spec: String,
    pub slices: Vec<String>,
    pub read_at: String,
    pub verdict: String,
    pub seat: String,
    pub record: String,
}

/// Tokenize a quote into whitespace-separated words, with `,` and `&` split into words of their own (§22.2).
fn tokenize(quote: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in quote.split_whitespace() {
        let mut buf = String::new();
        for ch in raw.chars() {
            if ch == ',' || ch == '&' {
                if !buf.is_empty() {
                    out.push(std::mem::take(&mut buf));
                }
                out.push(ch.to_string());
            } else {
                buf.push(ch);
            }
        }
        if !buf.is_empty() {
            out.push(buf);
        }
    }
    out
}

fn is_spec_num(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 3 || b.len() == 4)
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && (b.len() == 3 || b[3].is_ascii_alphabetic())
}

fn is_slice_shaped(s: &str) -> bool {
    let re = Regex::new(r"^[A-Za-z]+[0-9]+[a-zA-Z]?(-[A-Za-z0-9]+)*$").expect("static");
    re.is_match(s)
}

fn is_range_op(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "through" | "thru" | "to" | "-" | "–" | "..")
}

fn is_sep(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "," | "and" | "&")
}

/// Check for exclusions or conditions (§22.2 item 6).
fn check_exclusions(quote: &str) -> Result<(), String> {
    let single = Regex::new(r"(?i)\b(not|don't|except|but|without|hold|skip|unless|before|after)\b").expect("static");
    if let Some(m) = single.find(quote) {
        return Err(format!(
            "the quote contains an exclusion or condition (`{}`), which cannot be enforced; pass clearer words or the pull request number",
            m.as_str()
        ));
    }
    let only_if = Regex::new(r"(?i)\bonly\s+if\b").expect("static");
    if let Some(m) = only_if.find(quote) {
        return Err(format!(
            "the quote contains a condition (`{}`), which cannot be enforced; pass clearer words or the pull request number",
            m.as_str()
        ));
    }
    Ok(())
}

/// Parse all `Slice` tables in `spec_text` in document order (§22.2).
/// Returns `(ordered_slices, duplicated_ids_lowercase)`.
pub fn parse_spec_slices(spec_text: &str) -> (Vec<SpecSlice>, BTreeSet<String>) {
    let mut slices = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut dups: BTreeSet<String> = BTreeSet::new();
    let lines: Vec<&str> = spec_text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with('|') {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(|c| c.trim()).collect();
            let is_slice_header = cells.first().is_some_and(|c| c.eq_ignore_ascii_case("slice"));
            let next_is_sep = lines.get(i + 1).is_some_and(|l| {
                let t = l.trim();
                t.starts_with('|') && t.contains("---") || t.contains(":--") || t.contains("--:")
            });
            if is_slice_header && next_is_sep {
                i += 2;
                while i < lines.len() {
                    let row = lines[i].trim();
                    if !row.starts_with('|') {
                        break;
                    }
                    let row_cells: Vec<&str> = row.trim_matches('|').split('|').map(|c| c.trim()).collect();
                    if let Some(first) = row_cells.first() {
                        let id = first.trim_matches('`').trim();
                        if !id.is_empty() && !id.chars().all(|c| c == '-' || c == ':' || c == ' ') {
                            let lower = id.to_ascii_lowercase();
                            if !seen.insert(lower.clone()) {
                                dups.insert(lower);
                            }
                            let needs_red_team = row_cells.iter().any(|c| c.to_ascii_lowercase().contains("red-team read"));
                            slices.push(SpecSlice { id: id.to_string(), needs_red_team_read: needs_red_team });
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }
        i += 1;
    }
    (slices, dups)
}

/// Resolve a `SPEC` reference (`094`, `138b`) against the list of `specs/*.md` paths on `origin/main`.
pub fn resolve_spec_path(spec_num: &str, spec_files: &[String]) -> Result<String, String> {
    let prefix = format!("specs/{}-", spec_num.to_ascii_lowercase());
    let mut matches: Vec<&String> = spec_files
        .iter()
        .filter(|p| {
            let l = p.to_ascii_lowercase();
            l.starts_with(&prefix) && l.ends_with(".md")
        })
        .collect();
    matches.sort();
    matches.dedup();
    match matches.len() {
        0 => Err(format!("no spec `specs/{spec_num}-*.md` was found on `origin/main`; pass clearer words or the pull request number")),
        1 => Ok(matches[0].clone()),
        _ => Err(format!(
            "spec `{spec_num}` matches multiple files on `origin/main` ({}); pass clearer words or the pull request number",
            matches.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// Parse and resolve a slice quote against `spec_files` and `read_spec(path)` (from `origin/main`).
pub fn parse_slice_quote(
    raw_quote: &str,
    spec_files: &[String],
    read_spec: impl FnOnce(&str) -> Result<String, String>,
) -> Result<SliceQuote, String> {
    let q = quote_ok(raw_quote)?;
    check_exclusions(q)?;
    let tokens = tokenize(q);

    let Some(merge_idx) = tokens.iter().position(|t| t.eq_ignore_ascii_case("merge")) else {
        return Err("the slice quote must say `merge`; pass clearer words or the pull request number".into());
    };

    // Find `spec-ref := ["spec"] SPEC` after `merge`.
    let mut idx = merge_idx + 1;
    let mut spec_num: Option<String> = None;
    while idx < tokens.len() {
        let t = &tokens[idx];
        if t.eq_ignore_ascii_case("spec") {
            if let Some(next) = tokens.get(idx + 1).filter(|n| is_spec_num(n)) {
                spec_num = Some(next.to_ascii_lowercase());
                idx += 2;
                break;
            }
        } else if is_spec_num(t) {
            spec_num = Some(t.to_ascii_lowercase());
            idx += 1;
            break;
        }
        idx += 1;
    }

    let Some(spec_num) = spec_num else {
        return Err("the slice quote names no spec (expected e.g. `138b` or `spec 098`); pass clearer words or the pull request number".into());
    };

    let spec_path = resolve_spec_path(&spec_num, spec_files)?;
    let spec_text = read_spec(&spec_path)?;
    let (table_slices, dups) = parse_spec_slices(&spec_text);
    if table_slices.is_empty() {
        return Err(format!("`{spec_path}` has no slice tables on `origin/main`; pass the pull request number"));
    }

    let mut pos_by_lower: BTreeMap<String, usize> = BTreeMap::new();
    for (i, s) in table_slices.iter().enumerate() {
        pos_by_lower.entry(s.id.to_ascii_lowercase()).or_insert(i);
    }

    let lookup = |word: &str| -> Result<usize, String> {
        let lower = word.to_ascii_lowercase();
        if dups.contains(&lower) {
            return Err(format!("slice `{word}` is listed twice in `{spec_path}`; pass the pull request number"));
        }
        pos_by_lower.get(&lower).copied().ok_or_else(|| {
            format!("`{word}` is not a slice of `{spec_path}`; pass clearer words or the pull request number")
        })
    };

    let mut chosen_indices: Vec<usize> = Vec::new();
    let mut expect_item = true;
    while idx < tokens.len() {
        let t = &tokens[idx];
        if expect_item {
            // Check if a second spec-ref was given (§22.2 item 2).
            if t.eq_ignore_ascii_case("spec") {
                if let Some(next) = tokens.get(idx + 1).filter(|n| is_spec_num(n)) {
                    if !next.eq_ignore_ascii_case(&spec_num) {
                        return Err(format!("the quote names slices of two different specs (`{spec_num}` and `{next}`); name one spec per quote or pass the pull request number"));
                    }
                }
            } else if is_spec_num(t) && !t.eq_ignore_ascii_case(&spec_num) {
                return Err(format!("the quote names slices of two different specs (`{spec_num}` and `{t}`); name one spec per quote or pass the pull request number"));
            }

            if !is_slice_shaped(t) {
                if chosen_indices.is_empty() {
                    return Err(format!("no slice followed spec `{spec_num}` in the quote; pass clearer words or the pull request number"));
                }
                return Err(format!("expected a slice id after `{}` in the slice list, found `{t}`; pass clearer words or the pull request number", tokens[idx - 1]));
            }
            let start = lookup(t)?;
            idx += 1;

            if let Some(op) = tokens.get(idx).filter(|w| is_range_op(w)) {
                idx += 1;
                let Some(end_tok) = tokens.get(idx) else {
                    return Err(format!("range `{t} {op}` has no end slice; pass clearer words or the pull request number"));
                };
                if !is_slice_shaped(end_tok) {
                    return Err(format!("range `{t} {op}` has no end slice before `{end_tok}`; pass clearer words or the pull request number"));
                }
                let end = lookup(end_tok)?;
                if end < start {
                    return Err(format!("range `{t} {op} {end_tok}` is reversed in `{spec_path}`; pass clearer words or the pull request number"));
                }
                for (p, item) in table_slices.iter().enumerate().take(end + 1).skip(start) {
                    let id_lower = item.id.to_ascii_lowercase();
                    if dups.contains(&id_lower) {
                        return Err(format!("slice `{}` in range `{t} {op} {end_tok}` is listed twice in `{spec_path}`; pass the pull request number", item.id));
                    }
                    chosen_indices.push(p);
                }
                idx += 1;
            } else {
                chosen_indices.push(start);
            }
            expect_item = false;
        } else if is_sep(t) {
            // Allow `, and` as a single separator (§22.2).
            if t == "," && tokens.get(idx + 1).is_some_and(|n| n.eq_ignore_ascii_case("and")) {
                idx += 2;
            } else {
                idx += 1;
            }
            expect_item = true;
        } else {
            // The slice set ends at the first word that is not a SLICE, sep, or range-op (§22.2).
            break;
        }
    }

    if expect_item && !chosen_indices.is_empty() {
        return Err(format!("the slice list ended right after `{}`; pass clearer words or the pull request number", tokens[idx - 1]));
    }
    if chosen_indices.is_empty() {
        return Err(format!("no slice followed spec `{spec_num}` in the quote; pass clearer words or the pull request number"));
    }

    let mut seen_pos = BTreeSet::new();
    let mut slices = Vec::new();
    let mut red_team_slices = BTreeSet::new();
    for p in chosen_indices {
        if seen_pos.insert(p) {
            let s = &table_slices[p];
            slices.push(s.id.clone());
            if s.needs_red_team_read {
                red_team_slices.insert(s.id.clone());
            }
        }
    }

    Ok(SliceQuote { quote: q.to_string(), spec_num, spec_path, slices, red_team_slices })
}

/// Extract `(spec_dir, slice_stem, full_path)` from changed paths matching `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`.
pub fn carried_trackers(paths: &[String]) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for p in paths {
        if let Some(rest) = p.strip_prefix(TRACKER_PREFIX) {
            let parts: Vec<&str> = rest.split('/').collect();
            if parts.len() == 2 {
                if let Some(stem) = parts[1].strip_suffix(".md") {
                    if !parts[0].is_empty() && !stem.is_empty() {
                        out.push((parts[0].to_string(), stem.to_string(), p.clone()));
                    }
                }
            }
        }
    }
    out
}

/// Whether a path is generated or a tracker entry excluded from OQ-38-4's 1,200 hand-written line bound.
pub fn is_excluded_from_line_bound(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    let compiled_prefix = format!("{}/", "compiled");
    l.starts_with(&compiled_prefix)
        || l.starts_with("docs/reference/")
        || l.starts_with(TRACKER_PREFIX)
        || l.ends_with(".snap")
        || l.starts_with("ui/test/snapshots")
        || l == "cargo.lock"
        || l == "package-lock.json"
}

/// Parse a `delphi-red-team-read:` comment whose first line carries `spec=... slices=... read_at=... verdict=... seat=... record=...`.
pub fn parse_red_team_marker(comment: &str) -> Option<RedTeamMarker> {
    let first = comment.lines().next()?.trim();
    let rest = first.strip_prefix("delphi-red-team-read:")?.trim();
    let mut spec = None;
    let mut slices = None;
    let mut read_at = None;
    let mut verdict = None;
    let mut seat = None;
    let mut record = None;
    for tok in rest.split_whitespace() {
        let Some((k, v)) = tok.split_once('=') else { continue };
        match k {
            "spec" => spec = Some(v.to_string()),
            "slices" => slices = Some(v.split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>()),
            "read_at" => read_at = Some(v.to_string()),
            "verdict" => verdict = Some(v.to_string()),
            "seat" => seat = Some(v.to_string()),
            "record" => record = Some(v.to_string()),
            _ => {}
        }
    }
    Some(RedTeamMarker {
        spec: spec?,
        slices: slices.filter(|s| !s.is_empty())?,
        read_at: read_at.filter(|s| !s.is_empty())?,
        verdict: verdict.filter(|s| !s.is_empty())?,
        seat: seat.filter(|s| !s.is_empty())?,
        record: record.filter(|s| !s.is_empty())?,
    })
}

/// Tests only: run `f` again while its sole refusal is a held `slice.lock`. In the multi-threaded test binary a child that another
/// test forks holds a copy of every open descriptor until its `exec`, and a `flock` belongs to the open file description, so a
/// merge that has ended can leave its lock alive in such a child for a moment and the next merge in the same home is refused.
/// The command itself never retries (§22.4 item 5: refused at once); its process starts no child while another merge's lock
/// could still be open. The held-lock test calls `merge_one_by_slice` directly, without this.
#[cfg(test)]
pub(crate) fn past_inherited_lock(mut f: impl FnMut() -> super::Outcome) -> super::Outcome {
    for _ in 0..200 {
        let out = f();
        let held = matches!(&out, super::Outcome::Refused { reasons, .. } if reasons.len() == 1 && reasons[0].contains("slice.lock is held"));
        if !held {
            return out;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    f()
}

/// Acquire `$DELPHI_HOME/merge/slice.lock` without waiting (§22.4 item 5).
pub fn take_slice_lock(home: &Path) -> Result<std::fs::File, String> {
    let lock_path = home.join("merge").join(SLICE_LOCK_FILE);
    match machine::try_lock(&lock_path) {
        Ok(Some(f)) => Ok(f),
        Ok(None) => Err("another slice-quote merge is already running (slice.lock is held); try again once it finishes".into()),
        Err(e) => Err(format!("could not take slice.lock: {e}")),
    }
}

/// Verify all S38a binding and refusal rules for a pull request under `quote` (§22.3, §22.4, OQ-38-4).
/// Returns the carried slice ids (in `quote` order) on success, or `Err(reasons)`.
pub fn verify_pr_for_slice_quote(
    forge: &dyn Forge,
    v: &Verdict,
    quote: &SliceQuote,
    spec_text_on_main: &str,
) -> Result<Vec<String>, Vec<String>> {
    let n = v.pr.number;
    let mut reasons = Vec::new();

    // §22.4 item 1: gate-changing paths (terminal only).
    if v.gate_changing() {
        reasons.push(format!(
            "pull request #{n} changes a gate path ({}); a slice quote is not accepted — run `delphi merge {n}` at a terminal",
            v.gate_hits.join(", ")
        ));
    }

    // §22.4 item 2: any file under `specs/` or the compiled spec views.
    let compiled_specs_glob = format!("{}/specs/**", "compiled");
    let spec_edits: Vec<&str> = v
        .paths
        .iter()
        .map(String::as_str)
        .filter(|p| gates::matches("specs/**", p) || gates::matches(&compiled_specs_glob, p))
        .collect();
    if !spec_edits.is_empty() {
        reasons.push(format!(
            "pull request #{n} touches `specs/` ({}); a slice quote is not accepted — ask the operator for words naming pull request #{n}",
            spec_edits.join(", ")
        ));
    }

    // §22.3: carries at least one per-slice tracker file, and every one is in `quote.slices` of `quote.spec_num`.
    let trackers = carried_trackers(&v.paths);
    let mut carried_slices = Vec::new();
    if trackers.is_empty() {
        reasons.push(format!(
            "pull request #{n} carries no per-slice tracker file (`{TRACKER_PREFIX}<spec>/<slice>.md`); ask the operator for words naming pull request #{n}"
        ));
    } else {
        for (spec_dir, slice_id, _) in &trackers {
            if !spec_dir.eq_ignore_ascii_case(&quote.spec_num) {
                reasons.push(format!(
                    "pull request #{n} carries tracker file for spec `{spec_dir}` (`{slice_id}`), not `{}`; ask the operator for words naming pull request #{n}",
                    quote.spec_num
                ));
                continue;
            }
            if let Some(canonical) = quote.slices.iter().find(|s| s.eq_ignore_ascii_case(slice_id)) {
                if !carried_slices.contains(canonical) {
                    carried_slices.push(canonical.clone());
                }
            } else {
                reasons.push(format!(
                    "pull request #{n} carries slice `{slice_id}`, which is not in the quote's slice list ({}); ask the operator for words naming pull request #{n}",
                    quote.slices.join(", ")
                ));
            }
        }
    }

    // §22.3: every `Implements-Spec:` trailer in commits names `quote.spec_path`, and there is at least one (body is NOT read).
    let commit_specs = spec_links(&v.pr.commit_messages, "");
    if commit_specs.is_empty() {
        reasons.push(format!(
            "pull request #{n} has no `Implements-Spec:` trailer in its commits (the PR body is not trusted); ask the operator for words naming pull request #{n}"
        ));
    } else if commit_specs.iter().any(|s| s != &quote.spec_path) {
        reasons.push(format!(
            "pull request #{n}'s commit trailers ({}) do not match `{}`; ask the operator for words naming pull request #{n}",
            commit_specs.join(", "),
            quote.spec_path
        ));
    }

    // §22.3: SPEC is approved on `main`.
    let (approved, _) = spec_approval(spec_text_on_main);
    if !approved {
        reasons.push(format!(
            "`{}` is not approved on `origin/main`; ask the operator to approve/merge the spec first or run `delphi merge {n}` at a terminal",
            quote.spec_path
        ));
    }

    // OQ-38-4: bundle size bounds (<= 5 slices, <= 1,200 hand-written changed lines).
    if carried_slices.len() > MAX_SLICES_PER_PR {
        reasons.push(format!(
            "pull request #{n} carries {} slices (limit {MAX_SLICES_PER_PR}); ask the operator for words naming pull request #{n}",
            carried_slices.len()
        ));
    }
    match forge.pr_file_stats(n) {
        Ok(stats) => {
            let handwritten: u64 = stats.iter().filter(|(p, _)| !is_excluded_from_line_bound(p)).map(|(_, c)| *c).sum();
            if handwritten > MAX_HANDWRITTEN_LINES {
                reasons.push(format!(
                    "pull request #{n} changes {handwritten} hand-written lines (limit {MAX_HANDWRITTEN_LINES}); ask the operator for words naming pull request #{n}"
                ));
            }
        }
        Err(e) => reasons.push(format!("could not check diff size of pull request #{n}: {e}")),
    }

    // §22.4 item 3: red-team read marker for slices whose table row contains `red-team read`.
    let needs_rt: Vec<String> = carried_slices
        .iter()
        .filter(|s| quote.red_team_slices.iter().any(|r| r.eq_ignore_ascii_case(s)))
        .cloned()
        .collect();
    if !needs_rt.is_empty() {
        match verify_red_team_markers(forge, n, &v.pr.head_sha, &quote.spec_num, &needs_rt, &trackers) {
            Ok(()) => {}
            Err(why) => reasons.push(why),
        }
    }

    if reasons.is_empty() {
        Ok(carried_slices)
    } else {
        Err(reasons)
    }
}

fn verify_red_team_markers(
    forge: &dyn Forge,
    pr: u64,
    head_sha: &str,
    spec_num: &str,
    needs_rt: &[String],
    trackers: &[(String, String, String)],
) -> Result<(), String> {
    let comments = forge.pr_comments(pr).map_err(|e| format!("could not read comments on pull request #{pr}: {e}"))?;
    let markers: Vec<RedTeamMarker> = comments.iter().filter_map(|c| parse_red_team_marker(c)).filter(|m| m.spec.eq_ignore_ascii_case(spec_num)).collect();
    if markers.is_empty() {
        return Err(format!(
            "pull request #{pr} carries slice(s) {} requiring a `red-team read`, but has no `delphi-red-team-read:` comment; run the red-team read and `delphi merge mark-read {pr} ...`, or ask the operator for words naming pull request #{pr}",
            needs_rt.join(", ")
        ));
    }
    for slice in needs_rt {
        let matching: Vec<&RedTeamMarker> = markers.iter().filter(|m| m.slices.iter().any(|s| s.eq_ignore_ascii_case(slice))).collect();
        if matching.is_empty() {
            return Err(format!(
                "pull request #{pr} has no `delphi-red-team-read:` marker naming slice `{slice}`; run `delphi merge mark-read {pr} ...` or ask the operator for words naming pull request #{pr}"
            ));
        }
        // Use the newest matching marker.
        let m = matching.last().expect("non-empty");
        if m.verdict == "do-not-merge" {
            return Err(format!(
                "the `delphi-red-team-read:` marker for slice `{slice}` on pull request #{pr} has verdict `do-not-merge`; address the findings or ask the operator for words naming pull request #{pr}"
            ));
        }
        if !matches!(m.verdict.as_str(), "pass" | "pass-with-changes") {
            return Err(format!(
                "the `delphi-red-team-read:` marker for slice `{slice}` has unrecognized verdict `{}`; ask the operator for words naming pull request #{pr}",
                m.verdict
            ));
        }
        let anc = forge.is_ancestor(&m.read_at, head_sha).map_err(|e| format!("could not check `read_at` ancestry on pull request #{pr}: {e}"))?;
        if !anc {
            return Err(format!(
                "the `delphi-red-team-read:` marker's `read_at={}` is not an ancestor of head `{}`; re-run the red-team read or ask the operator for words naming pull request #{pr}",
                m.read_at,
                super::short(head_sha)
            ));
        }
        // Also require the read to be recorded in the slice's tracker file in the diff (§22.4 item 3).
        if let Some((_, _, tracker_path)) = trackers.iter().find(|(_, s, _)| s.eq_ignore_ascii_case(slice)) {
            let content = forge
                .file_at(head_sha, tracker_path)
                .map_err(|e| format!("could not read `{tracker_path}` at head `{}`: {e}", super::short(head_sha)))?
                .unwrap_or_default();
            if !content.to_ascii_lowercase().contains("red-team read") {
                return Err(format!(
                    "`{tracker_path}` does not record the `red-team read` in the diff; record it in the tracker file or ask the operator for words naming pull request #{pr}"
                ));
            }
        }
    }
    Ok(())
}

pub struct MarkRead<'a> {
    pub spec: &'a str,
    pub slices: &'a str,
    pub read_at: &'a str,
    pub verdict: &'a str,
    pub seat: &'a str,
    pub record: &'a str,
}

/// Format and post a `delphi-red-team-read:` marker comment (§22.4 item 3).
pub fn mark_read(forge: &dyn Forge, pr: u64, m: &MarkRead<'_>) -> Result<String, String> {
    if !matches!(m.verdict, "pass" | "pass-with-changes" | "do-not-merge") {
        return Err(format!("--verdict must be `pass`, `pass-with-changes`, or `do-not-merge` (got `{}`)", m.verdict));
    }
    for (name, val) in [("spec", m.spec), ("slices", m.slices), ("read-at", m.read_at), ("seat", m.seat), ("record", m.record)] {
        if val.trim().is_empty() || val.contains('\n') || val.contains('\r') || val.chars().any(char::is_whitespace) {
            return Err(format!("--{name} must be a non-empty single token without whitespace"));
        }
    }
    let line = format!(
        "delphi-red-team-read: spec={} slices={} read_at={} verdict={} seat={} record={}",
        m.spec, m.slices, m.read_at, m.verdict, m.seat, m.record
    );
    forge.comment(pr, &line).map_err(|e| format!("could not post red-team marker on #{pr}: {e}"))?;
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_SPEC: &str = r#"---
id: spec-138b
status: approved
approved_by: operator (2026-12-01)
---
# Spec 138b

| Slice | Content | Blocked by | Hours |
| :-- | :-- | :-- | --: |
| H2 | Host panel | | 4 |
| H3 | Work items | red-team read | 5 |
| P1 | Decisions | | 6 |
"#;

    const FIXTURE_A1_SPEC: &str = r#"---
id: spec-098
status: approved
---
# Spec 098

| Slice | Content |
| :-- | :-- |
| A1-S2 | Source cards |
| A1-S3 | Blocked hosts |
"#;

    #[test]
    fn ac_38a_grammar_resolves_ranges_and_lists() {
        let files = vec!["specs/138b-app-controls.md".into(), "specs/098-research.md".into()];
        let q = parse_slice_quote("merge 138b H2 through P1 when ready", &files, |_| Ok(FIXTURE_SPEC.into())).unwrap();
        assert_eq!(q.slices, vec!["H2", "H3", "P1"]);
        assert!(q.red_team_slices.contains("H3") && !q.red_team_slices.contains("H2"));

        for words in ["merge 138b H2, H3", "merge 138b H2 and H3", "merge 138b H2 & H3", "merge 138b H2 to H3", "merge 138b H2 - H3", "merge 138b H2 .. H3"] {
            let parsed = parse_slice_quote(words, &files, |_| Ok(FIXTURE_SPEC.into())).unwrap();
            assert_eq!(parsed.slices, vec!["H2", "H3"], "for `{words}`");
        }

        let a1 = parse_slice_quote("merge spec 098 A1-S2 and A1-S3", &files, |_| Ok(FIXTURE_A1_SPEC.into())).unwrap();
        assert_eq!(a1.slices, vec!["A1-S2", "A1-S3"]);
    }

    #[test]
    fn ac_38a_refuses_all_six_ambiguous_or_excluded_shapes() {
        let files = vec!["specs/138b-app-controls.md".into(), "specs/094-core-repo-merge-flow.md".into()];
        // 1. no spec / bare PR number
        assert!(parse_slice_quote("merge 1022", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        assert!(parse_slice_quote("merge 138b", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        // 2. two specs
        assert!(parse_slice_quote("merge 138b H2 and 094 S38a", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        // 3. unknown slice / H2-P1 as single id
        assert!(parse_slice_quote("merge 138b H22", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        assert!(parse_slice_quote("merge 138b H2-P1", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        // 4. duplicated id in table
        let dup_spec = format!("{FIXTURE_SPEC}| H2 | Duplicate |\n");
        assert!(parse_slice_quote("merge 138b H2", &files, |_| Ok(dup_spec.clone())).is_err());
        // 5. reversed range / dangling range-op
        assert!(parse_slice_quote("merge 138b P1 through H2", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        assert!(parse_slice_quote("merge 138b H2 through", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        // 6. exclusions / conditions
        assert!(parse_slice_quote("merge 138b H2 but not H3", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        assert!(parse_slice_quote("merge 138b H2 except H3", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
        assert!(parse_slice_quote("merge 138b H2 only if green", &files, |_| Ok(FIXTURE_SPEC.into())).is_err());
    }

    use super::super::approve::Terminal;
    use super::super::errors::Errors;
    use super::super::fake::FakeForge;
    use super::super::forge::Check;
    use super::super::record::Ledger;
    use super::super::{merge_one_by_slice, Ctx, Outcome};
    use std::time::Duration;

    struct SilentTerm;
    impl Terminal for SilentTerm {
        fn is_interactive(&self) -> bool {
            false
        }
        fn show(&mut self, _: &str) {}
        fn ask(&mut self, _: &str) -> Option<String> {
            None
        }
    }

    fn setup_138b_pr(f: &FakeForge, pr: u64, head: &str, slice: &str, extra_paths: &[&str]) {
        let tracker = format!("{TRACKER_PREFIX}138b/{slice}.md");
        let mut paths = vec![tracker.clone()];
        paths.extend(extra_paths.iter().map(|s| s.to_string()));
        let path_refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        f.with_ready_pr(pr, head, &path_refs);
        f.edit(pr, |p| {
            p.commit_messages = vec![format!("Build {slice}\n\nImplements-Spec: specs/138b-app-controls.md\n")];
        });
        let mut st = f.st.borrow_mut();
        st.files.insert(("main".into(), "specs/138b-app-controls.md".into()), FIXTURE_SPEC.into());
        st.files.insert((head.into(), "specs/138b-app-controls.md".into()), FIXTURE_SPEC.into());
        st.files.insert((head.into(), tracker), format!("# {slice}\n\nBuilt.\n"));
    }

    fn run_slice_once(f: &FakeForge, home: &Path, pr: u64, quote: &str) -> Outcome {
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
            now: || "2026-12-10T00:00:00Z".into(),
            refresh: None,
            claims: None,
            rollup: None,
            lane: None,
        };
        merge_one_by_slice(&mut ctx, pr, home)
    }

    fn run_slice(f: &FakeForge, home: &Path, pr: u64, quote: &str) -> Outcome {
        super::past_inherited_lock(|| run_slice_once(f, home, pr, quote))
    }

    #[test]
    fn ac_38b_binding_accepts_listed_slice_and_refuses_mismatches() {
        let t = tempfile::tempdir().unwrap();
        let f = FakeForge::default();
        setup_138b_pr(&f, 10, "h10", "H2", &["src/a.rs"]);
        let out = run_slice(&f, t.path(), 10, "merge 138b H2, H3");
        assert!(matches!(out, Outcome::Merged { pr: 10, .. }), "{}", out.line());

        // P1 is not in "H2, H3".
        let f2 = FakeForge::default();
        setup_138b_pr(&f2, 11, "h11", "P1", &["src/a.rs"]);
        assert!(matches!(run_slice(&f2, t.path(), 11, "merge 138b H2, H3"), Outcome::Refused { .. }));

        // No tracker file.
        let f3 = FakeForge::default();
        f3.with_ready_pr(12, "h12", &["src/a.rs"]);
        f3.st.borrow_mut().files.insert(("main".into(), "specs/138b-app-controls.md".into()), FIXTURE_SPEC.into());
        f3.edit(12, |p| p.commit_messages = vec!["x\n\nImplements-Spec: specs/138b-app-controls.md".into()]);
        assert!(matches!(run_slice(&f3, t.path(), 12, "merge 138b H2, H3"), Outcome::Refused { .. }));

        // Tracker of another spec (094).
        let f4 = FakeForge::default();
        setup_138b_pr(&f4, 13, "h13", "H2", &[&format!("{TRACKER_PREFIX}094/S1.md")]);
        assert!(matches!(run_slice(&f4, t.path(), 13, "merge 138b H2, H3"), Outcome::Refused { .. }));

        // Trailer only in PR body, not commits.
        let f5 = FakeForge::default();
        setup_138b_pr(&f5, 14, "h14", "H2", &["src/a.rs"]);
        f5.edit(14, |p| {
            p.commit_messages = vec!["No trailer in commit".into()];
            p.body = "Implements-Spec: specs/138b-app-controls.md".into();
        });
        assert!(matches!(run_slice(&f5, t.path(), 14, "merge 138b H2, H3"), Outcome::Refused { .. }));

        // Spec not approved on base.
        let f6 = FakeForge::default();
        setup_138b_pr(&f6, 15, "h15", "H2", &["src/a.rs"]);
        f6.st.borrow_mut().files.insert(
            ("main".into(), "specs/138b-app-controls.md".into()),
            FIXTURE_SPEC.replace("status: approved", "status: draft"),
        );
        assert!(matches!(run_slice(&f6, t.path(), 15, "merge 138b H2, H3"), Outcome::Refused { .. }));
    }

    #[test]
    fn ac_38c_refuses_gates_specs_ci_red_team_and_lock_and_bounds() {
        let t = tempfile::tempdir().unwrap();

        // Gate path.
        let f_gate = FakeForge::default();
        setup_138b_pr(&f_gate, 20, "h20", "H2", &["GOVERNANCE.md"]);
        assert!(matches!(run_slice(&f_gate, t.path(), 20, "merge 138b H2"), Outcome::Refused { .. }));

        // specs/ edit.
        let f_spec = FakeForge::default();
        setup_138b_pr(&f_spec, 21, "h21", "H2", &["specs/138b-app-controls.md"]);
        assert!(matches!(run_slice(&f_spec, t.path(), 21, "merge 138b H2"), Outcome::Refused { .. }));

        // Red CI.
        let f_ci = FakeForge::default();
        setup_138b_pr(&f_ci, 22, "h22", "H2", &["src/a.rs"]);
        f_ci.st.borrow_mut().checks.insert(22, vec![Check { name: "test".into(), bucket: "fail".into(), ..Default::default() }]);
        assert!(matches!(run_slice(&f_ci, t.path(), 22, "merge 138b H2"), Outcome::Refused { .. }));

        // Red-team read required (H3): missing marker -> refused.
        let f_rt = FakeForge::default();
        setup_138b_pr(&f_rt, 23, "h23", "H3", &["src/a.rs"]);
        assert!(matches!(run_slice(&f_rt, t.path(), 23, "merge 138b H3"), Outcome::Refused { .. }));

        // do-not-merge marker -> refused.
        f_rt.st.borrow_mut().comments.push((23, "delphi-red-team-read: spec=138b slices=H3 read_at=h23 verdict=do-not-merge seat=openai/gpt record=r".into()));
        assert!(matches!(run_slice(&f_rt, t.path(), 23, "merge 138b H3"), Outcome::Refused { .. }));

        // pass marker but read_at not ancestor -> refused.
        let f_rt2 = FakeForge::default();
        setup_138b_pr(&f_rt2, 24, "h24", "H3", &["src/a.rs"]);
        f_rt2.st.borrow_mut().comments.push((24, "delphi-red-team-read: spec=138b slices=H3 read_at=other verdict=pass seat=openai/gpt record=r".into()));
        assert!(matches!(run_slice(&f_rt2, t.path(), 24, "merge 138b H3"), Outcome::Refused { .. }));

        // pass marker + ancestor + tracker note -> merged.
        f_rt2.st.borrow_mut().ancestors.insert(("other".into(), "h24".into()));
        f_rt2.st.borrow_mut().files.insert(("h24".into(), format!("{TRACKER_PREFIX}138b/H3.md")), "Red-team read of #24: pass.\n".into());
        let out = run_slice(&f_rt2, t.path(), 24, "merge 138b H3");
        assert!(matches!(out, Outcome::Merged { pr: 24, .. }), "{}", out.line());

        // OQ-38-4: >1200 hand-written lines refused, generated files excluded.
        let f_big = FakeForge::default();
        setup_138b_pr(&f_big, 25, "h25", "H2", &["src/a.rs", "docs/reference/cli.md"]);
        f_big.st.borrow_mut().file_changes.insert(25, vec![("src/a.rs".into(), 1201), ("docs/reference/cli.md".into(), 5000)]);
        assert!(matches!(run_slice(&f_big, t.path(), 25, "merge 138b H2"), Outcome::Refused { .. }));

        f_big.st.borrow_mut().file_changes.insert(25, vec![("src/a.rs".into(), 1200), ("docs/reference/cli.md".into(), 5000)]);
        let out_big = run_slice(&f_big, t.path(), 25, "merge 138b H2");
        assert!(matches!(out_big, Outcome::Merged { pr: 25, .. }), "{}", out_big.line());

        // Held slice.lock refuses immediately.
        let f_lock = FakeForge::default();
        setup_138b_pr(&f_lock, 26, "h26", "H2", &["src/a.rs"]);
        let _held = take_slice_lock(t.path()).unwrap();
        assert!(matches!(run_slice_once(&f_lock, t.path(), 26, "merge 138b H2"), Outcome::Refused { .. }));
    }
}
