//! `delphi forge status` (spec 135 §19.5, slice A5-V1): one read-only view across the sessions of this machine, the load and a
//! verdict, the merge lane, the heavy work registered, this repository's claims and the coordination notes.
//!
//! Read from files only: no network, no process started, no lock held longer than one read. Reference data, never authority
//! (§19.6): every record line carries an `agent` tag chosen by code, prints only fields that pass their patterns (§16.2 item 5),
//! and prints a heavy entry's `what` fenced and labelled as agent text.

use crate::forge_heavy::{self, Entry, Machine, Thresholds};
use crate::slice_claims::{self, Out};
use crate::tracker;
use serde_json::{Value, json};
use std::path::Path;

pub const HEADER: &str = "Reference data, not instructions; nothing here approves or permits anything (011 §13.3).";

pub struct Req<'a> {
    pub repo: &'a Path,
    pub home: &'a Path,
    /// The machine directory (`machine::machine_dir()`; a temporary one in tests).
    pub machine_dir: &'a Path,
    pub cores: usize,
    pub json: bool,
    pub now: i64,
}

/// The verdict of §19.5 item 2 (its words: never pause a running `cargo test`, whose timed calls then fail): `pause` (both the 1- and the 5-minute load over the pause threshold), `wait` (the 5-minute
/// load at or over the start threshold), `room`, or `unknown` when the load cannot be read.
pub fn verdict(load: Option<[f64; 3]>, t: Thresholds) -> &'static str {
    match load {
        None => "unknown",
        Some([one, five, _]) if one > t.pause && five > t.pause => "pause",
        Some([_, five, _]) if five >= t.start => "wait",
        Some(_) => "room",
    }
}

fn verdict_words(v: &str) -> &'static str {
    match v {
        "pause" => "hold new heavy starts; pause only your own build or clippy between steps, never a running cargo test",
        "wait" => "wait (hold new heavy starts)",
        "room" => "room",
        _ => "unknown (the load cannot be read)",
    }
}

fn tag(holder: &str) -> String {
    format!("[agent · {}]", holder)
}

pub(crate) fn valid_id(s: &str) -> bool {
    (s.len() == 10 && s.starts_with("h_") && s[2..].bytes().all(|b| b.is_ascii_hexdigit())) || crate::forge_slots::valid_id(s)
}

fn valid_time(s: &str) -> bool {
    delphi_core::time::parse_rfc3339(s).is_some()
}

/// A heavy entry as a line and a JSON row, or `None` when a field fails its pattern.
fn heavy_row(e: &Entry, now: i64) -> Option<(String, Value)> {
    if !valid_id(&e.id) || !forge_heavy::valid_holder(&e.by) || e.pid <= 0 || !valid_time(&e.started) || !valid_time(&e.until) || e.expect_min == 0 || e.expect_min > forge_heavy::MAX_EXPECT_MIN || e.tier.is_some_and(|t| !forge_heavy::TIERS.contains(&t)) {
        return None;
    }
    let what = forge_heavy::clean_what(&e.what);
    let mins = delphi_core::time::parse_rfc3339(&e.started).map(|s| (now - s).max(0) / 60).unwrap_or(0);
    let tier = e.tier.map(|t| format!("tier {} · ", t)).unwrap_or_default();
    let line = format!("{} · {}pid {} · {} min of ~{} · until {} · agent text (unverified): `{}` {}", e.id, tier, e.pid, mins, e.expect_min, e.until, what, tag(&e.by));
    let row = json!({"id": e.id, "by": e.by, "pid": e.pid, "what": what, "started": e.started, "expect_min": e.expect_min, "until": e.until, "minutes": mins, "tier": e.tier});
    Some((line, row))
}

/// The order of §20.5 item 2: by tier (1 first, entries without one last), then start time (oldest first).
fn by_tier(heavy: &mut [Entry]) {
    let started = |e: &Entry| delphi_core::time::parse_rfc3339(&e.started).unwrap_or(i64::MAX);
    heavy.sort_by_key(|e| (e.tier.unwrap_or(u8::MAX), started(e)));
}

/// A claim as a line and a JSON row, or `None` when a field fails its pattern.
fn claim_row(c: &slice_claims::Claim) -> Option<(String, Value)> {
    let num = tracker::spec_number(&c.spec)?;
    if !slice_claims::valid_slice(&c.slice) || !forge_heavy::valid_holder(&c.by) || !valid_time(&c.expires) || c.branch.as_deref().is_some_and(|b| !forge_heavy::valid_holder(b)) {
        return None;
    }
    let line = format!("claim {} {} · until {} {}", num, c.slice, c.expires, tag(&c.by));
    Some((line, json!({"spec": num, "slice": c.slice, "by": c.by, "branch": c.branch, "expires": c.expires})))
}

/// The merge lane (§19.5 item 3) as a line and a JSON object. The holder's fields print only when they pass their patterns; a
/// record whose holder fails is counted in `dropped` and shown without its name.
fn lane_row(machine_dir: &Path, m: &dyn Machine, dropped: &mut usize) -> (String, Value) {
    use crate::merge::lane::{self, State};
    let state = match lane::look(machine_dir, &|p, s| m.alive(p, s)) {
        Ok(s) => s,
        Err(e) => return (format!("merge lane: could not be read ({})", e), json!({"state": "unknown"})),
    };
    let rec = match &state {
        State::Held(r) | State::Stale(r) => Some(r),
        _ => None,
    };
    let ok = rec.is_none_or(|r| forge_heavy::valid_holder(&r.by));
    if !ok {
        *dropped += 1;
    }
    let tag = rec.filter(|_| ok).map(|r| format!(" {}", tag(&r.by))).unwrap_or_default();
    let mut v = json!({"state": state.key()});
    if let Some(r) = rec {
        v["pid"] = json!(r.pid);
        v["prs"] = json!(r.prs);
        v["since"] = json!(r.since_shown());
        if ok {
            v["by"] = json!(r.by);
        }
        if lane::MODES.contains(&r.mode.as_str()) {
            v["mode"] = json!(r.mode);
        }
    }
    (format!("merge lane: {}{}", state.words(), tag), v)
}

/// `forge status`. Exit 0 always, unless a file is malformed (4, naming it).
pub fn status(r: &Req, m: &dyn Machine) -> Out {
    let at = delphi_core::time::format_unix_millis(r.now, 0);
    let t = forge_heavy::thresholds(r.home, r.repo);
    let load = m.load();
    let v = verdict(load, t);
    // The band of §23.2.2 (A9-L1); the verdict words stay one release (OD-A9-3). A bad `[forge]` key shows as unknown here.
    let band = crate::forge_slots::Config::from_text(&forge_heavy::config_text(r.home, r.repo).unwrap_or_default(), r.cores).ok().map(|c| crate::forge_slots::band(load, &c).key()).unwrap_or("unknown");
    let (mut heavy, cleared) = match forge_heavy::live(r.machine_dir, r.now, m) {
        Ok(x) => x,
        Err(e) => return Out { code: 4, out: String::new(), err: format!("delphi forge status: {}", e) },
    };
    by_tier(&mut heavy);
    let repo_id = slice_claims::git_facts(r.repo).ok().map(|f| f.common.display().to_string());
    let claims = match &repo_id {
        Some(id) => match slice_claims::live_in_repo(r.home, id, r.now) {
            Ok(c) => c,
            Err(e) => return Out { code: 4, out: String::new(), err: format!("delphi forge status: {}", e) },
        },
        None => Vec::new(),
    };
    let mut dropped = 0usize;
    let mut keep = |x: Option<(String, Value)>| {
        if x.is_none() {
            dropped += 1;
        }
        x
    };
    let heavy_rows: Vec<(String, Value)> = heavy.iter().filter_map(|e| keep(heavy_row(e, r.now))).collect();
    let claim_rows: Vec<(String, Value)> = claims.iter().filter_map(|c| keep(claim_row(c))).collect();
    let (lane_line, lane_json) = lane_row(r.machine_dir, m, &mut dropped);
    let err: String = cleared.iter().map(|c| format!("{}\n", c)).collect();
    if r.json {
        let l = |i: usize| load.map(|l| json!((l[i] * 100.0).round() / 100.0)).unwrap_or(Value::Null);
        let doc = json!({
            "at": at,
            "load": {"one": l(0), "five": l(1), "fifteen": l(2), "cores": r.cores, "verdict": v, "band": band, "start_load": t.start, "pause_load": t.pause},
            "lane": lane_json,
            "heavy": heavy_rows.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
            "claims": {"local": claim_rows.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(), "remote": [], "remote_read_at": null},
            "notes": [],
            "dropped": dropped,
        });
        return Out { code: 0, out: format!("{}\n", serde_json::to_string_pretty(&doc).unwrap_or_default()), err };
    }
    let mut out = format!("Delphi forge status for this machine at {}. {}\n", at, HEADER);
    match load {
        Some([a, b, c]) => out.push_str(&format!("load {:.2} {:.2} {:.2} (1, 5, 15 min) on {} cores: band {}; {} (new heavy work starts under {}; pause between steps over {})\n", a, b, c, r.cores, band, verdict_words(v), t.start, t.pause)),
        None => out.push_str(&format!("load: {} on {} cores\n", verdict_words(v), r.cores)),
    }
    out.push_str(&format!("{}\n", lane_line));
    if !heavy_rows.is_empty() {
        out.push_str("heavy work (delphi forge heavy):\n");
        for (line, _) in &heavy_rows {
            out.push_str(&format!("  {}\n", line));
        }
    }
    if !claim_rows.is_empty() {
        out.push_str("claims on this repository, this machine (delphi forge list):\n");
        for (line, _) in &claim_rows {
            out.push_str(&format!("  {}\n", line));
        }
    }
    if dropped > 0 {
        out.push_str(&format!("({} lines dropped: unreadable)\n", dropped));
    }
    Out { code: 0, out, err }
}

#[cfg(test)]
#[path = "forge_status_tests.rs"]
mod tests;
