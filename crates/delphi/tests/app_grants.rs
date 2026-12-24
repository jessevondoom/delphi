//! The app's grant table against its gate file (`specs/120` §4, AC-6): every method the app socket can reach is a row of
//! `delphi_core::app_keys::GRANTS`, and the rows are the ones `app_grants.toml` lists, grant by grant, in order. A method
//! added to the table and not to the file, or the other way round, fails here.
//!
//! The file is a gate path (`merge-gates.toml`): a pull request that changes it cannot be merged on a chat quote. It is
//! added by a pull request of its own, which the operator merges at a terminal. Until that one has merged, the file is
//! absent and `merge-gates.toml` does not name it; this test then holds the table to the copy below, so the table is
//! pinned either way. Once `merge-gates.toml` names the file, its absence fails.

use delphi_core::app_keys::{all_methods, ANSWER_METHODS, CODE_GRANTS, CONTROL_METHODS, GRANTS, JOB_METHODS, PAIRING_GRANTS, PRIVATE_METHODS, RATIFY_METHODS, REQUEST_METHODS, REVIEW_METHODS, TERMINAL_PAIRING_GRANTS, UPDATE_METHODS};
use std::path::{Path, PathBuf};

const FILE: &str = "crates/delphi/tests/app_grants.toml";

/// The table as the spec approved it: `read` is the narrator's twelve reads and the encyclopedia's eleven (spec 117 §3);
/// `request` is the four methods of spec 120 §4.2; `update` is the one method of §13.2 (no parameter). A row is added here, and in the gate file, only with the approved spec
/// or amendment that names it (§5 item 1).
const EXPECTED: [(&str, &[&str]); 9] = [
    (
        "read",
        &[
            "session.ping",
            "events.subscribe",
            "session.snapshot",
            "observe.snapshot",
            "observe.state",
            "kb.search",
            "kb.get",
            "usage.get",
            "budget.get",
            "approval.list",
            "permissions.get",
            "ratify.list",
            "pages.list",
            "pages.get",
            "pages.versions",
            "pages.links",
            "topics.list",
            "topics.get",
            "library.source",
            "library.claim",
            "memory.roles",
            "memory.role",
            "changes.since",
            "sources.cards",
            "sources.blocked",
            "sources.claims",
            // `specs/138b` §2.2 P1 item 1: the owed list, no bodies; P3: the host handoffs waiting and the missions, no bodies.
            "app.owed_list",
            "app.handoff_list",
            "app.missions_list",
            "app.connect_status",
            "app.connect_plan",
            // `specs/138b` §2.2 P7: the organization, read-only (026 §7.1).
            "org.view",
            // `specs/138b` §18.2 P8: what `/settings` shows, proposals as a count.
            "app.settings_get",
            // `specs/138b` §18.2 P9: the mission's running research; no topic.
            "app.research_running",
            "app.councils_list",
            "app.council_estimate",
            // `specs/138b` §19.7 item 2 (138b-A8, V5): the History timeline's milestones; no body and no operator text.
            "app.history_timeline",
        ],
    ),
    // `specs/138b` §18.2 P9 adds the cancel of one running research, by its exact id.
    ("request", &["app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute", "app.research_cancel"]),
    ("update", &["app.update_apply"]),
    // `specs/143` §2.8 item 2 (slice F part 3): the jobs behind the app's buttons.
    ("jobs", &["bridge.preflight", "pages.rebuild", "memory.consolidate", "validation.pending"]),
    // `specs/138a` §2.1: answering a card; and `control`: stopping a task or the daemon (C1), sending a turn (D1, D3).
    // `specs/138b` §2.2 P2: a raised decision and a record-only digest answer under `answer`; starting and following a Council under `control`.
    ("answer", &["app.approval_resolve", "app.decision_resolve", "app.digest_answer", "app.decision_snooze"]),
    // `specs/138b` §2.2 P4a: a pin to the mission notebook under `control`; the daemon-built export under `private`. `specs/138b` §2.2
    // P3: resuming a host handoff, a new session, reopening a mission; a host handoff's body and the session's context.
    // `specs/138b` §2.2 P6: after a restart, resume the tasks or leave them paused. P4b: save a reply or a dropped
    // file to the knowledge base (no seat). §21.2 item 2 (138b-A10, S2): opening a registered project.
    ("control", &["app.task_cancel", "app.daemon_stop", "app.task_submit", "app.council_start", "app.council_follow", "app.notes_pin", "app.handoff_resume", "app.session_new", "app.mission_open", "app.connect_run", "app.recovery_resume", "app.recovery_pause", "app.kb_save", "app.project_open"]),
    // `specs/138b` §3 (OD-4), slice P1: the operator's private records, the history and the mission notebook; P2: a decision's body.
    ("private", &["history.view", "app.notes_get", "app.decision_get", "app.export", "app.handoff_get", "app.session_context", "app.rules_list", "app.pending_list"]),
    // `specs/138b` §3 (OD-3), slice P2: the digest picks whose answer acts (an acquisition, consolidation, a provisional note, accept-all).
    // `specs/138b` §2.3 C2: `/retro`'s answers, unteach and the typed lesson.
    ("review", &["app.digest_review", "app.retro_accept", "app.retro_reject", "app.lesson_unteach", "app.lesson_teach", "app.pending_pass", "app.pending_ratify", "app.pending_discard", "app.decisions_review"]),
    // `specs/138b` §19.9 (138b-A8, E1), slice R1: ratification in the app, given only by `delphi app grant <name> ratify`.
    ("ratify", &["app.ratify_preview", "app.ratify_apply"]),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn table() -> Vec<(String, Vec<String>)> {
    GRANTS.iter().map(|g| (g.name.to_string(), g.methods.iter().map(|m| m.to_string()).collect())).collect()
}

/// The gate file's grants, in its order: `[[grant]]` tables with a `name` and a list of `methods`, and nothing else.
fn listed(text: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("{FILE} is not TOML: {e}"))?;
    if doc.keys().any(|k| k != "grant") {
        return Err(format!("{FILE} holds a key other than `grant`"));
    }
    let grants = doc.get("grant").and_then(|g| g.as_array()).ok_or(format!("{FILE} lists no [[grant]]"))?;
    let mut out = Vec::new();
    for g in grants {
        let t = g.as_table().ok_or("a grant is a table")?;
        if t.keys().any(|k| k != "name" && k != "methods") {
            return Err("a grant holds a `name` and its `methods`, nothing else".into());
        }
        let name = t.get("name").and_then(|n| n.as_str()).ok_or("a grant has a name")?;
        let methods = t.get("methods").and_then(|m| m.as_array()).ok_or("a grant lists its methods")?;
        let methods: Option<Vec<String>> = methods.iter().map(|m| m.as_str().map(String::from)).collect();
        out.push((name.to_string(), methods.ok_or("a method is a string")?));
    }
    Ok(out)
}

/// Does `merge-gates.toml` name the gate file (by itself or by the pattern `app_grants.*`)?
fn gated() -> bool {
    let gates = std::fs::read_to_string(root().join("merge-gates.toml")).expect("merge-gates.toml is at the repository root");
    gates.lines().filter(|l| !l.trim_start().starts_with('#')).any(|l| l.contains("crates/delphi/tests/app_grants."))
}

#[test]
fn every_method_the_app_socket_can_reach_is_listed_under_a_grant_in_the_gate_file() {
    let code = table();
    let expected: Vec<(String, Vec<String>)> = EXPECTED.iter().map(|(n, ms)| (n.to_string(), ms.iter().map(|m| m.to_string()).collect())).collect();
    assert_eq!(code, expected, "the grant table in delphi-core changed; a row is added only with an approved spec, this test's copy and {FILE}");
    match std::fs::read_to_string(root().join(FILE)) {
        Ok(text) => {
            let file = listed(&text).unwrap();
            assert_eq!(file, code, "{FILE} and `delphi_core::app_keys::GRANTS` differ: a method reachable on the app socket must be listed in the gate file under its grant, and the file must list nothing the code does not have");
        }
        Err(_) => assert!(!gated(), "merge-gates.toml names {FILE}, so the file must exist"),
    }
    // The shape of the table, whatever lists it: no method twice, the acting grant is exactly the four, and pairing
    // gives only grants that exist.
    let all = all_methods();
    let mut once: Vec<&str> = all.iter().map(|(_, m)| *m).collect();
    once.sort();
    once.dedup();
    assert_eq!((all.len(), once.len()), (84, 84), "138b-A10 S2's project_open; 138b C3's pending_list, pending_pass, pending_ratify, pending_discard and decisions_review; 138b C2's rules_list, retro_accept, retro_reject, lesson_unteach and lesson_teach; 138b-A8 V3's councils_list and council_estimate; 138b-A8 V5's history_timeline; 138b R1's ratify_preview and ratify_apply; 138b P4a/P3/P7 plus specs/152 connect_status, connect_plan, connect_run; 138b P6's resume and pause; 138b P4b's kb_save; P8's settings read; P9's running list and cancel; 138b-A8 V1's decision_snooze; less 138a §13.2 item 1's seat_release");
    assert_eq!(GRANTS[1].methods, &REQUEST_METHODS[..]);
    assert_eq!(GRANTS[2].methods, &UPDATE_METHODS[..]);
    assert_eq!(GRANTS[3].methods, &JOB_METHODS[..]);
    // `specs/138a` AC-2: both grant names from A1 on; `app.approval_resolve` under `answer` alone.
    assert_eq!((GRANTS[4].name, GRANTS[4].methods, GRANTS[5].name, GRANTS[5].methods), ("answer", &ANSWER_METHODS[..], "control", &CONTROL_METHODS[..]));
    assert!(!PAIRING_GRANTS.contains(&"jobs") && !CODE_GRANTS.contains(&"jobs"));
    // `update` is never given at pairing, by ticket or by code (spec 120 §13.2 item 1).
    assert!(!PAIRING_GRANTS.contains(&"update") && !CODE_GRANTS.contains(&"update"));
    assert!(PAIRING_GRANTS.iter().all(|p| GRANTS.iter().any(|g| g.name == *p)));
    // `specs/138b` OD-4: `private` is never in a pairing's own list, by ticket or by code; terminal pairing only offers it.
    assert_eq!((GRANTS[6].name, GRANTS[6].methods), ("private", &PRIVATE_METHODS[..]));
    assert!(!PAIRING_GRANTS.contains(&"private") && !TERMINAL_PAIRING_GRANTS.contains(&"private") && !CODE_GRANTS.contains(&"private"));
    // `specs/138b` OD-3, §3, slice P2: `review` exists, and only terminal pairing where the carrier guards the key gives it.
    assert_eq!((GRANTS[7].name, GRANTS[7].methods), ("review", &REVIEW_METHODS[..]));
    assert!(!PAIRING_GRANTS.contains(&"review") && TERMINAL_PAIRING_GRANTS.contains(&"review") && !CODE_GRANTS.contains(&"review"));
    // specs/138b AC-25 (§19.9 item 1): `ratify` exists, and no pairing list gives it, by ticket, at a terminal or by code.
    assert_eq!((GRANTS[8].name, GRANTS[8].methods), ("ratify", &RATIFY_METHODS[..]));
    assert!(!PAIRING_GRANTS.contains(&"ratify") && !TERMINAL_PAIRING_GRANTS.contains(&"ratify") && !CODE_GRANTS.contains(&"ratify"));
}

/// AC-6's second half, shown on the comparison itself: a file that lacks a method the code has, lists one the code lacks,
/// puts a method under another grant, or is not of the shape, is not equal to the table.
#[test]
fn a_gate_file_that_differs_from_the_table_is_found() {
    let render = |t: &[(String, Vec<String>)]| t.iter().map(|(n, ms)| format!("[[grant]]\nname = \"{n}\"\nmethods = [{}]\n", ms.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join("\n");
    let code = table();
    assert_eq!(listed(&render(&code)).unwrap(), code, "the table written as the file reads back as the table");
    let mut missing = code.clone();
    missing[2].1.pop();
    let mut extra = code.clone();
    extra[2].1.push("approval.resolve".into());
    let mut moved = code.clone();
    let m = moved[1].1.remove(0);
    moved[0].1.push(m);
    let mut renamed = code.clone();
    renamed[2].0 = "answer".into();
    for (what, other) in [("a method the file lacks", missing), ("a method only the file has", extra), ("a method under another grant", moved), ("a grant by another name", renamed)] {
        assert_ne!(listed(&render(&other)).unwrap(), code, "{what}");
    }
    for bad in ["", "grant = 3", "[[grant]]\nname = \"read\"", "[[grant]]\nname = \"read\"\nmethods = [1]", "[[grant]]\nname = \"read\"\nmethods = []\nwildcard = true", "[other]\nx = 1\n[[grant]]\nname = \"read\"\nmethods = []"] {
        assert!(listed(bad).is_err(), "{bad:?}");
    }
}
