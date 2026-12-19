//! `delphi sources pending` and `delphi sources not-now <host>` (`specs/098` §22.2, amendment 098-A3 Part T): source triage as a
//! list. With `[research] triage = "list"` (the default) a research run raises no card; the hosts past R8's thresholds are listed
//! here, counts only, and the operator answers each with `delphi sources trust <host> --kind <kind>`, `delphi sources reject <host>`
//! (`sources_trust_cmd`, the only list-mode writer of the operator's file) or `delphi sources not-now <host>`, which has the effect of
//! a card's `not now`: the host is silenced for `[research] triage_snooze_days`, and nothing is written to the operator's file.

use delphi_engine::source_triage::{self as st, Pending, Thresholds};
use std::path::Path;

const USAGE: &str = "usage: delphi sources pending [--json] | not-now <host> [--workspace <name>] [--home <dir>]";

/// The workspace's R8 thresholds, as its `config.toml` sets them (the defaults when it cannot be read).
fn thresholds(ws_dir: &Path) -> Thresholds {
    std::fs::read_to_string(ws_dir.join("config.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()).map(|v| delphi_engine::boot::settings_from(&v).triage).unwrap_or_default()
}

/// The hosts awaiting triage now: noted, past the thresholds, not snoozed, and on no trusted list and not rejected. With lists that
/// cannot be read, nothing is left out.
pub fn pending_now(home: &Path, ws_dir: &Path, now: &str) -> Vec<Pending> {
    let lists = delphi_engine::research_setup::lists(ws_dir, home).ok();
    let untrusted = |h: &str| lists.as_ref().is_none_or(|l| l.lookup(h).is_none() && !l.blocks(h));
    st::pending(&st::State::load(ws_dir), now, &thresholds(ws_dir), &untrusted)
}

/// `not now` for `host` (`specs/098` §22.2 item 1): the host's open card, if any, is closed and the host is silenced for the snooze,
/// as a card's `not_now` answer does. A host that is not noted is refused and nothing is written.
pub fn not_now(ws_dir: &Path, host: &str, now: &str) -> Result<(String, String), String> {
    let h = st::host_of(&format!("https://{}/", host.trim())).ok_or_else(|| format!("`{}` is not a host name", st::inert(host)))?;
    let t = thresholds(ws_dir);
    st::update(ws_dir, |state| {
        if !state.hosts.contains_key(&h) {
            return (false, Err(format!("{h} is not awaiting triage (`delphi sources pending` lists the hosts that are)")));
        }
        state.snooze(&h, now, &t);
        let until = state.hosts[&h].snoozed_until.clone().unwrap_or_default();
        (true, Ok((h.clone(), until)))
    })
    .map_err(|e| format!("the triage state cannot be written: {e}"))?
}

pub fn cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    let now = delphi_core::time::now_rfc3339();
    match args.first().map(String::as_str) {
        Some("pending") => {
            let list = pending_now(home, ws_dir, &now);
            if args.iter().any(|a| a == "--json") {
                let rows: Vec<serde_json::Value> = list.iter().map(|p| serde_json::json!({"host": p.host, "host_unicode": st::unicode_of(&p.host).map(|u| st::inert(&u)), "runs": p.runs, "claims": p.claims})).collect();
                println!("{}", serde_json::json!({"hosts": rows}));
                return 0;
            }
            if list.is_empty() {
                println!("No host awaits triage.");
                return 0;
            }
            for line in st::pending_lines(&list) {
                println!("{line}");
            }
            println!("Answer each at a terminal: delphi sources trust <host> --kind <kind> | reject <host> | not-now <host>");
            0
        }
        Some("not-now") => {
            let (mut hosts, mut i) = (Vec::new(), 1);
            while i < args.len() {
                match args[i].as_str() {
                    "--home" | "--workspace" => i += 2,
                    a if a.starts_with('-') => {
                        eprintln!("delphi sources not-now: unknown option {a}\n{USAGE}");
                        return 2;
                    }
                    a => {
                        hosts.push(a);
                        i += 1;
                    }
                }
            }
            let [host] = hosts.as_slice() else {
                eprintln!("delphi sources not-now: one host at a time\n{USAGE}");
                return 2;
            };
            match not_now(ws_dir, host, &now) {
                Ok((h, until)) => {
                    println!("not now: {} is not listed again before {until}; nothing was written to your source list", st::shown(&h));
                    0
                }
                Err(e) => {
                    eprintln!("delphi sources not-now: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// `specs/098` AC 098-A3-11: `not-now` takes the host off the list and the digest as a card's `not_now` answer does (the same
    /// snooze), and writes nothing to the operator's file or its log.
    #[test]
    fn not_now_in_list_mode_matches_the_card_answer() {
        let (home, ws) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (home, ws) = (home.path(), ws.path());
        let counts = BTreeMap::from([
            ("a.example".to_string(), st::HostCount { pages: 2, claims: 4, ..Default::default() }),
            ("b.example".to_string(), st::HostCount { pages: 1, claims: 3, ..Default::default() }),
        ]);
        let t = Thresholds::default();
        let now = "2026-12-18T00:00:00Z";
        st::update(ws, |s| (true, st::after_run(s, "r-1", &counts, now, &t, &|_| true))).unwrap();
        assert_eq!(pending_now(home, ws, now).iter().map(|p| p.host.as_str()).collect::<Vec<_>>(), ["a.example", "b.example"]);

        // The card's answer, on a copy of the same state.
        let mut card = st::State::load(ws);
        card.snooze("a.example", now, &t);

        assert!(not_now(ws, "nobody.example", now).is_err(), "a host that is not noted");
        assert!(not_now(ws, "10.0.0.1", now).is_err(), "not a host name");
        let (h, until) = not_now(ws, "user@A.Example:8443", now).unwrap();
        assert_eq!((h.as_str(), until.as_str()), ("a.example", "2027-01-17T00:00:00.000Z"), "normalized, silenced for 30 days");
        assert_eq!(st::State::load(ws), card, "the same state a card's `not now` leaves");
        assert_eq!(pending_now(home, ws, now).iter().map(|p| p.host.as_str()).collect::<Vec<_>>(), ["b.example"], "off the list");
        let digest = delphi_engine::research_digest_triage::collect(ws, home, delphi_core::time::parse_rfc3339(now).unwrap(), &t);
        assert_eq!(digest.awaiting.iter().map(|p| p.host.as_str()).collect::<Vec<_>>(), ["b.example"], "and off the digest");
        assert_eq!(digest.answers.get("not_now"), Some(&1), "counted as a not-now answer, as a card's is");
        assert!(!delphi_engine::operator_sources::file(home).exists() && !delphi_engine::operator_sources::log_file(home).exists(), "nothing written to the operator's file");
        assert_eq!(pending_now(home, ws, "2027-01-18T00:00:00Z").len(), 2, "listed again after the snooze");
    }
}
