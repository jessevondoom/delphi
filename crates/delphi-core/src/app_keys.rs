//! The desktop app's keys and grants (`specs/120`).
//!
//! The app is the one client that may ask the daemon for something without a terminal, so what it may ask is written down
//! in one place and nothing here widens on its own:
//!
//! * a **key** is an Ed25519 public key the daemon recorded when a terminal started the app with a pairing ticket. The
//!   record is `<home>/operator/app-keys.json`: under `operator/`, which no agent can read or write
//!   ([`crate::pathguard`]). The private key never reaches the daemon;
//! * a **grant** is a named list of methods ([`GRANTS`]). A method listed under no grant cannot be called on the app
//!   socket at all, and a key calls only the methods of the grants its own record holds. The record is read on every
//!   call, so a grant given or taken away applies to the next one;
//! * a key's grants are what was **written at pairing or given by the operator** (`delphi app grant`). They are never
//!   worked out from the table, so a release that adds a grant gives it to no existing key (§5 item 2).

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The key record, relative to the Delphi home.
pub const KEYS_FILE: &str = "operator/app-keys.json";
/// What a key holds when it is paired from a terminal (§2 item 5) where the carrier sandbox is off: a setup whose unattended seats
/// do not all run under 137 S3's carrier profile ([`terminal_pairing_grants`]).
pub const PAIRING_GRANTS: [&str; 2] = ["read", "request"];
/// What a key paired from a terminal holds where 137 S3's carrier sandbox denies unattended seats `<home>/app/**` and `<home>/run/**`
/// (`specs/138a` §2.1 item 1, AC-2): pairing locally is the operator, so `answer` and `control` come with it. The default changed in code
/// with 138a A1, which merged after 137 S3; nothing at pairing time probes the sandbox. `review` comes with them too (`specs/138b` §3,
/// "`settings` and `review` are given at terminal pairing where the carrier guards the key"; P2, red-team read of #1068).
pub const TERMINAL_PAIRING_GRANTS: [&str; 5] = ["read", "request", "answer", "control", "review"];

/// The grants a key paired from a terminal is given: [`TERMINAL_PAIRING_GRANTS`] where every unattended seat runs under the carrier
/// sandbox (`carrier_sandbox_on`, decided by the daemon from its configuration), else [`PAIRING_GRANTS`]. A key paired by code holds
/// [`CODE_GRANTS`] either way, and a key paired earlier keeps what its record holds.
pub fn terminal_pairing_grants(carrier_sandbox_on: bool) -> &'static [&'static str] {
    if carrier_sandbox_on {
        &TERMINAL_PAIRING_GRANTS
    } else {
        &PAIRING_GRANTS
    }
}
/// What a key holds when the operator approves it by a code (`specs/120` §13.1 item 5): `read` only. `request` comes from the
/// approval's own flag or a later `delphi app grant`.
pub const CODE_GRANTS: [&str; 1] = ["read"];
/// The characters of a pairing code: no `0`, `O`, `1`, `I` or `L`, so a code read off a window is typed as it was meant.
pub const CODE_ALPHABET: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// A pairing code's length without its dash: `K7Q-4M2` is seven characters as shown, six that are typed.
pub const CODE_LEN: usize = 6;
/// A key unused for this long is removed (§2 item 8).
pub const UNUSED_SECS: i64 = 180 * 86_400;
/// More keys than this are not recorded: one operator has a handful of machines' worth of windows, not hundreds.
pub const MAX_KEYS: usize = 16;

/// A named list of methods.
pub struct Grant {
    pub name: &'static str,
    pub methods: &'static [&'static str],
}

/// **The grant table.** One row per method, on purpose: adding a row is a decision that an approved spec names (§5 item 1), and
/// the gate file of §4 (`crates/delphi/tests/app_grants.toml`, slice K4) is checked against exactly this table.
///
/// * `read`: what the narrator socket reads ([`crate::server::NARRATOR_METHODS`]), and the encyclopedia's eleven reads of spec 117 §3
///   ([`ENCYCLOPEDIA_READS`]); a test holds the grant equal to the two together. Nothing here writes: each of the eleven is proved to
///   leave a workspace byte-identical (`delphi-engine`'s `every_encyclopedia_read_leaves_the_workspace_byte_identical_and_calls_no_model`).
///   They are not narrator methods: the narrator socket's list is unchanged, so a private source's text reaches the app only on a key
///   the operator paired.
/// * `request`: the first acting grant (§4.2), four methods ([`REQUEST_METHODS`]). Each asks the daemon to start something the operator
///   could start from a terminal without being asked anything; each takes ids and typed text only. They are answered by
///   [`crate::server::Extension::app_request`] and by nothing else, so no other socket reaches them.
/// * `update` (§13.2): one method, `app.update_apply`, no parameters. Without the key's standing `--auto` it makes a pending request that
///   the operator approves at a terminal; with it, the daemon goes on at once. Answered by `app_request` as `request`'s are.
/// * `jobs` (`specs/143` §2.8 item 2, slice F part 3): the four methods behind the app's buttons for the jobs the single-turn bridge can
///   serve ([`JOB_METHODS`]): what a job would meet now, and the three jobs the operator can start (the due topic pages, a consolidation
///   pass, the claims waiting for the validator), each as the operator's command, held to the bridge's limits, past the daily cap only
///   with `confirmed` (the app's typed dialog) and never past the ceiling. Never given at pairing; `delphi app grant <name> jobs` gives it.
/// * `answer` (`specs/138a` §2.1, §2.2): one method, `app.approval_resolve`, the console's answer to a card through the same bound check
///   ([`ANSWER_METHODS`]).
/// * `control` (`specs/138a` §2.1, §2.3, §2.5): stopping and driving work ([`CONTROL_METHODS`]), and the driver seat. `answer` and `control` are answered by
///   [`crate::server::Extension::app_act`], which keeps the per-call read of the key's grants and the `app.request` record and skips only
///   the request grant's rate tally (§2.1 item 6).
/// * `private` (`specs/138b` §3, OD-4): the operator's private records ([`PRIVATE_METHODS`]); reads, answered by the engine for the app scope.
/// * `review` (`specs/138b` §3, OD-3; its name added by slice P2, as 138a A1 added `control` before C1): the acts that write rules, the
///   index or memory, or start a capture, from a review ([`REVIEW_METHODS`]). Answered by [`crate::server::Extension::app_act`] as `answer`
///   and `control` are. Never given at pairing by this slice; `delphi app grant <name> review` gives it.
/// * `ratify` (`specs/138b` §19.9, 138b-A8 and E1; GOVERNANCE §5.7 v0.10; slice R1): a preview of a change to a `config.toml` key or a
///   governed file, and its apply by the preview's id and the daemon's hash ([`RATIFY_METHODS`]). Answered by `app_act` as the other
///   acting grants are. Given **only** by `delphi app grant <name> ratify` at a terminal: in no pairing list, never derived.
pub const GRANTS: [Grant; 9] = [
    Grant {
        name: "read",
        methods: &[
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
            // `specs/117` §3: the encyclopedia's reads, each proved to write nothing.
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
            // `specs/098` §20.3 R4, R6 (slice A1-S3): the open source cards (counts and fixed labels only) and the rejected hosts.
            "sources.cards",
            "sources.blocked",
            // `specs/098` §20.11 F1: an open source card's claims, marked untrusted, paged; URLs never fetched.
            "sources.claims",
            // `specs/138b` §2.2 P1 item 1: what the operator owes, as kinds, ids, ages, counts and daemon-built labels; no body.
            "app.owed_list",
            // `specs/138b` §2.2 P3 items 1 and 4: the host handoffs waiting for the mission's project and the missions; ids, a host word,
            // times, sizes and the daemon's hashes; no body and no operator text.
            "app.handoff_list",
            "app.missions_list",
            // `specs/152` AC-1: read-only host connect status and `--dry-run` plans.
            "app.connect_status",
            "app.connect_plan",
            // `specs/138b` §2.2 P7: the organization (026 §7.1), read-only: bundles, goals, perspectives and open items.
            "org.view",
            // `specs/138b` §18.2 P8 (138b-A7): what `/settings` shows, each role's tiers, the pace and token use, and a count of the
            // setting proposals waiting; no proposal's text, quote or title.
            "app.settings_get",
            // `specs/138b` §18.2 P9 (138b-A7): the mission's running research, by id, age, state and a daemon-built label; no topic.
            "app.research_running",
            // `specs/138b` §19.6 (V3): every Council across missions as the front page lists it, and the start sheet's token estimate.
            "app.councils_list",
            "app.council_estimate",
            // `specs/138b` §19.7 item 2 (138b-A8, V5): the History timeline's milestones, each a kind, a time, a chapter and a fixed title;
            // no body and no operator text.
            "app.history_timeline",
        ],
    },
    Grant { name: "request", methods: &REQUEST_METHODS },
    Grant { name: "update", methods: &UPDATE_METHODS },
    Grant { name: "jobs", methods: &JOB_METHODS },
    Grant { name: "answer", methods: &ANSWER_METHODS },
    Grant { name: "control", methods: &CONTROL_METHODS },
    Grant { name: "private", methods: &PRIVATE_METHODS },
    Grant { name: "review", methods: &REVIEW_METHODS },
    Grant { name: "ratify", methods: &RATIFY_METHODS },
];

/// The `ratify` grant's methods (`specs/138b` §19.9 item 1, slice R1): `app.ratify_preview {kind, target, proposed}`, which writes nothing,
/// and `app.ratify_apply {preview_id, hash}`. No pairing list names the grant ([`PAIRING_GRANTS`], [`TERMINAL_PAIRING_GRANTS`],
/// [`CODE_GRANTS`], [`pairing_grants_with`]); `delphi app grant <name> ratify` gives it, `--remove` and `delphi app revoke` take it away.
pub const RATIFY_METHODS: [&str; 2] = ["app.ratify_preview", "app.ratify_apply"];

/// The `private` grant's methods (`specs/138b` §3, OD-4; slice P1): the operator's private records and every body that can quote the
/// operator. P1 adds the history (`history.view`, 102 §5.1) and the mission notebook (`app.notes_get`); later slices add the rest of
/// §3's row, each with its gate-file row. Never given by an upgrade or at pairing by code; terminal pairing on a setup whose carrier guards
/// the key offers it with a question that defaults to yes ([`pairing_grants_with`]); `delphi app grant <name> private` gives it to any key.
/// P2 adds `app.decision_get`: a raised or digest decision's body, which an agent wrote and which can quote the operator. P4a adds
/// `app.export`: the daemon-built export of a session or a mission, which holds the operator's prompts and the replies (§2.2 P4a item 1).
/// P3 adds `app.handoff_get` (a host handoff's body, which a host wrote and which can quote the operator) and `app.session_context` (what
/// the next task would be told of the conversation: the operator's prompts and the replies). C2 adds `app.rules_list`: the proposed rules and
/// the accepted lessons, which can quote the operator. C3 adds `app.pending_list`: the research held back from the knowledge base, each
/// entry by its id, which carries the topic the operator typed.
pub const PRIVATE_METHODS: [&str; 8] = ["history.view", "app.notes_get", "app.decision_get", "app.export", "app.handoff_get", "app.session_context", "app.rules_list", "app.pending_list"];

/// The `review` grant's methods (`specs/138b` §3, OD-3). P2 adds `app.digest_review`: the digest picks whose answer starts a capture (an
/// acquisition), moves memory (a consolidation proposal, a provisional note) or changes validation (the accept-all card's reject). It needs
/// no driver seat (`specs/138a` §13.2 item 3). C2 adds `/retro`'s answers, a proposed rule accepted (bound by the daemon's hash of the rule
/// drawn, into its proposed scope or `workspace` only) or rejected, and an accepted lesson unteached or a typed one taught. None needs the
/// seat (`specs/138a` §13.2 items 1 and 3: the app never holds it). C3 adds the rest of §3's row: held research run through the validator's
/// pass, ratified by its entry id and hash (noted, not validated) or discarded, and a provisional decision kept or reverted by its payload
/// hash, under `review` only. No seat either.
pub const REVIEW_METHODS: [&str; 9] = ["app.digest_review", "app.retro_accept", "app.retro_reject", "app.lesson_unteach", "app.lesson_teach", "app.pending_pass", "app.pending_ratify", "app.pending_discard", "app.decisions_review"];

/// The grant terminal pairing offers with a question (`specs/138b` OD-4, option B).
pub const OFFERED_GRANT: &str = "private";

/// The grants a key paired from a terminal is given, with the operator's answer to the `private` offer (`specs/138b` OD-4): the offer is
/// made only where the carrier guards the key, so `private` is added only there and only on a yes. A key paired by code, or paired before,
/// never gains it here.
pub fn pairing_grants_with(carrier_sandbox_on: bool, private_yes: bool) -> Vec<&'static str> {
    let mut out = terminal_pairing_grants(carrier_sandbox_on).to_vec();
    if carrier_sandbox_on && private_yes {
        out.push(OFFERED_GRANT);
    }
    out
}

/// The `answer` grant's methods: a card answered as the console answers it, bound by `Broker::resolve_bound` (`specs/138a` §2.2); and
/// (`specs/138b` §2.2 P2) a raised decision answered as `decision.resolve` answers it, and a digest pick whose choices only record a
/// reading, each bound by the daemon's hash of what the app drew. `specs/138b` §19.5 item 4 (V1) adds `app.decision_snooze`: it hides a
/// raised decision or a digest item until later, bound by the same hash, and answers, expires and delays nothing; a Red one is refused.
pub const ANSWER_METHODS: [&str; 4] = ["app.approval_resolve", "app.decision_resolve", "app.digest_answer", "app.decision_snooze"];

/// The `control` grant's methods (`specs/138a` §2.3, slice C1): cancel a task (or every running one, or a mission's) and stop the daemon;
/// and send a turn (§13.2 item 2), ordered per mission. None needs the driver seat: the app never drives (`specs/138a` §13.2 item 1),
/// and `app.seat_release` is gone with it. `specs/138b` §2.2 P2 adds starting a Council and following its verdict; P4a adds a pin to the
/// mission notebook; P3 adds resuming a host handoff, starting a new session and reopening an earlier mission (each changes what the app
/// works in, never what a console works in); P6 adds, after a daemon restart, resuming the tasks it left and leaving them paused. P4b adds
/// a save to the knowledge base (a reply, or a file dropped on the window). §21.2 item 2 (A10-S2) adds opening a registered project: it
/// selects among the projects the operator registered, and grants and registers nothing. Each keeps the checks its own section gives it.
pub const CONTROL_METHODS: [&str; 14] = [
    "app.task_cancel",
    "app.daemon_stop",
    "app.task_submit",
    "app.council_start",
    "app.council_follow",
    "app.notes_pin",
    "app.handoff_resume",
    "app.session_new",
    "app.mission_open",
    "app.connect_run",
    "app.recovery_resume",
    "app.recovery_pause",
    "app.kb_save",
    "app.project_open",
];

/// Is `method` one of the `answer`, `control`, `review` or `ratify` grants' methods, answered by [`crate::server::Extension::app_act`]?
pub fn is_act_method(method: &str) -> bool {
    ANSWER_METHODS.contains(&method) || CONTROL_METHODS.contains(&method) || REVIEW_METHODS.contains(&method) || RATIFY_METHODS.contains(&method)
}

/// The `jobs` grant's methods (`specs/143` §2.8 item 2): the bridge's preflight and the three jobs the app has a button for. The daemon
/// answers them for the console and for an app key that holds `jobs`, and for no other client. Never given at pairing ([`PAIRING_GRANTS`],
/// [`CODE_GRANTS`]).
pub const JOB_METHODS: [&str; 4] = ["bridge.preflight", "pages.rebuild", "memory.consolidate", "validation.pending"];

/// The `request` grant's methods (`specs/120` §4.2): the only methods of the app socket that start anything.
/// `specs/138b` §18.2 P9 adds `app.research_cancel {run_id}`: it stops one running research of the key's mission, named by its exact id,
/// with no seat and no nonce (the twin of `/research cancel`). It starts nothing; it is the request grant's because it changes work.
pub const REQUEST_METHODS: [&str; 5] = ["app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute", "app.research_cancel"];

/// Features a daemon names in `app.hello`'s `methods` beside a method it serves, when the method alone is no proof of the form the app
/// sends (`specs/138b` §18.2 P9 item 3): `research_ask.topic`, a new question typed in the app's form, fenced by the seat.
pub const FEATURES: [(&str, &str); 1] = [("app.research_ask", "research_ask.topic")];

/// `app.hello`'s `methods`: [`app_methods`], then the features of the methods named.
pub fn hello_methods(held: &[String]) -> Vec<&'static str> {
    let mut out = app_methods(held);
    let features: Vec<&'static str> = FEATURES.iter().filter(|(m, _)| out.contains(m)).map(|(_, f)| *f).collect();
    out.extend(features);
    out
}

/// The `update` grant's one method (`specs/120` §13.2 item 2): it takes no parameter, so the app cannot name a version, a URL, a channel
/// or a path. Never given at pairing ([`PAIRING_GRANTS`], [`CODE_GRANTS`]) and never derived: `delphi app grant <name> update` gives it.
pub const UPDATE_METHODS: [&str; 1] = ["app.update_apply"];

/// The encyclopedia's reads (`specs/117` §3 item 1), rows of the `read` grant and of no other list.
/// `specs/098` §20.3 R4 and R6 (slice A1-S3): the app lists the open source cards it answers and the hosts the operator rejected. Both
/// write nothing, and the daemon refuses them to a host seat, a relay and the narrator.
pub const SOURCE_READS: [&str; 3] = ["sources.cards", "sources.blocked", "sources.claims"];

/// `specs/138b` §2.2 P1 item 1: the `read` grant's list of what the operator owes, with no body; and P3's two lists, the host handoffs
/// waiting for the mission's project and the missions, with no body and no operator text. Answered by the engine for the app alone.
/// `specs/138b` §18.2 P8 adds `app.settings_get`: the values `/settings` shows, and a count of the proposals waiting, never their text.
/// `specs/138b` §18.2 P9 adds `app.research_running`: each running research run of the mission, by id, age, state and a daemon-built label;
/// never its topic, which is the operator's typed text.
/// `specs/138b` §19.6 (V3) adds `app.councils_list` (every Council across missions: its question, state, one-line ruling and where it was
/// chosen) and `app.council_estimate` (a token range for the seats asked); neither starts or writes anything.
/// `specs/138b` §19.7 item 2 (V5) adds `app.history_timeline`: the workspace's milestones, a kind, a time, a chapter and a fixed title each;
/// no body and no operator text.
pub const OWED_READS: [&str; 10] =
    ["app.owed_list", "app.handoff_list", "app.missions_list", "app.connect_status", "app.connect_plan", "app.settings_get", "app.research_running", "app.councils_list", "app.council_estimate", "app.history_timeline"];

/// `specs/138b` §2.2 P7 (row 26): the `read` grant's view of the organization, `org.view` (026 §7.1), as the console's `/org` reads it:
/// the added bundles, their goals and perspectives and the open items. A read that writes nothing and starts no model call; the engine
/// answers it for the console and the app, and refuses the narrator, a relay and a host. Changes stay with `delphi bundle`.
pub const ORG_READS: [&str; 1] = ["org.view"];

pub const ENCYCLOPEDIA_READS: [&str; 11] = ["pages.list", "pages.get", "pages.versions", "pages.links", "topics.list", "topics.get", "library.source", "library.claim", "memory.roles", "memory.role", "changes.since"];

/// Every method the app socket can reach, with its grant, in the table's order: what the gate file is held equal to.
pub fn all_methods() -> Vec<(&'static str, &'static str)> {
    GRANTS.iter().flat_map(|g| g.methods.iter().map(move |m| (g.name, *m))).collect()
}

/// The `app.*` methods a key holding `held` may call on this daemon (`specs/138b` §2.5 H3 item 1), in the table's order: what
/// `app.hello`'s reply names as `methods`. A method this daemon does not serve is absent, so the app can say "update this daemon"
/// for a button whose method is missing. The reads that are not `app.*` (`session.ping`, the encyclopedia's) are not named: `grants`
/// says who holds `read`.
pub fn app_methods(held: &[String]) -> Vec<&'static str> {
    GRANTS.iter().filter(|g| held.iter().any(|h| h == g.name)).flat_map(|g| g.methods.iter().copied()).filter(|m| m.starts_with("app.")).collect()
}

/// Is `name` a grant the table defines?
pub fn is_grant(name: &str) -> bool {
    GRANTS.iter().any(|g| g.name == name)
}

/// Why a call on the app socket is refused.
#[derive(Debug, PartialEq, Eq)]
pub enum CallRefused {
    /// The method is listed under no grant: it cannot be reached on this socket by any key.
    NoGrant,
    /// The method belongs to this grant, which the key does not hold.
    Lacks(&'static str),
}

/// May a key holding `held` call `method`, by `table`? The table is a parameter so a test can ask the question of a table
/// that has grown (AC-11).
pub fn check_call(table: &[Grant], held: &[String], method: &str) -> Result<(), CallRefused> {
    let Some(grant) = table.iter().find(|g| g.methods.contains(&method)) else {
        return Err(CallRefused::NoGrant);
    };
    if held.iter().any(|h| h == grant.name) {
        Ok(())
    } else {
        Err(CallRefused::Lacks(grant.name))
    }
}

/// A key's short name: `app-` and six hex digits, made by the daemon and printed by the terminal that paired it.
pub fn is_name(s: &str) -> bool {
    s.len() == 10 && s.starts_with("app-") && s[4..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Lowercase hex of exactly `N` bytes, and nothing else.
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// The app's version as it may be recorded: a short version string, or nothing. What the app sends is not trusted text.
pub fn clean_version(s: &str) -> String {
    if !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')) {
        s.to_string()
    } else {
        String::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppKey {
    pub name: String,
    /// The Ed25519 public key, 64 lowercase hex digits.
    pub public_key: String,
    pub paired_at: String,
    pub last_used: String,
    #[serde(default)]
    pub app_version: String,
    pub grants: Vec<String>,
    /// The operator's standing authorization for `app.update_apply` (`specs/120` §13.2 item 6): set at a terminal by
    /// `delphi app grant <name> update --auto`, ended by `--remove` or by revoking the key. It is a field of the record, never
    /// worked out from the table, and covers nothing but that one method.
    #[serde(default, skip_serializing_if = "is_false")]
    pub update_auto: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl AppKey {
    /// Does `signature` (128 hex digits) by this key cover this connection: the daemon's nonce, its instance id, the protocol
    /// major and the socket it bound (§3 item 2)? Strict Ed25519, the same check as every other signature in the workspace.
    pub fn signed(&self, nonce: &str, instance: &str, protocol: u32, socket: &str, signature: &str) -> bool {
        let (Some(public), Some(sig)) = (unhex::<32>(&self.public_key), unhex::<64>(signature)) else {
            return false;
        };
        let Ok(domain) = delphi_xenia::sig::Domain::app_handshake(nonce, instance, protocol, socket) else {
            return false;
        };
        delphi_xenia::sig::verify_key(&public, &domain, &sig).is_ok()
    }
}

#[derive(Serialize, Deserialize)]
struct KeyFile {
    version: u32,
    keys: Vec<AppKey>,
}

/// `<home>/operator/app-keys.json`. The daemon is its only writer, under one lock ([`crate::server::Daemon`]).
pub struct KeyStore {
    path: PathBuf,
}

impl KeyStore {
    pub fn at(home: &Path) -> KeyStore {
        KeyStore { path: home.join(KEYS_FILE) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The recorded keys. No file is no keys. A file that cannot be read as this build writes it is an error, and the caller
    /// then trusts no key and records none: a damaged record is never treated as empty and written over.
    pub fn load(&self) -> Result<Vec<AppKey>, String> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{} cannot be read: {}", KEYS_FILE, e)),
        };
        let file: KeyFile = serde_json::from_str(&text).map_err(|e| format!("{} is not a key record: {}", KEYS_FILE, e))?;
        if file.version != 1 {
            return Err(format!("{} is version {}, which this build does not read", KEYS_FILE, file.version));
        }
        if file.keys.iter().any(|k| !is_name(&k.name) || unhex::<32>(&k.public_key).is_none()) {
            return Err(format!("{} holds a key with a bad name or public key", KEYS_FILE));
        }
        Ok(file.keys)
    }

    /// Write the record: a new file readable by the operator only, moved into place, in a directory of the same kind.
    pub fn save(&self, keys: &[AppKey]) -> Result<(), String> {
        let io = |e: std::io::Error| format!("{} cannot be written: {}", KEYS_FILE, e);
        let dir = self.path.parent().ok_or("the key record has no folder")?;
        if !dir.exists() {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(io)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let _ = std::fs::remove_file(&tmp);
        let mut text = serde_json::to_string_pretty(&KeyFile { version: 1, keys: keys.to_vec() }).map_err(|e| e.to_string())?;
        text.push('\n');
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(io)?;
        f.write_all(text.as_bytes()).map_err(io)?;
        f.sync_all().map_err(io)?;
        drop(f);
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).map_err(io)?;
        std::fs::rename(&tmp, &self.path).map_err(io)
    }
}

/// Drop every key unused for [`UNUSED_SECS`] (or whose last use cannot be read as a time) and return the names dropped.
pub fn prune(keys: &mut Vec<AppKey>, now: i64) -> Vec<String> {
    let stale = |k: &AppKey| crate::time::parse_rfc3339(&k.last_used).is_none_or(|t| now - t >= UNUSED_SECS);
    let gone: Vec<String> = keys.iter().filter(|k| stale(k)).map(|k| k.name.clone()).collect();
    keys.retain(|k| !stale(k));
    gone
}

/// Tests only: the public key of `seed` and its signature for one connection, both as hex.
#[cfg(any(test, feature = "test-support"))]
pub fn test_sign(seed: &[u8; 32], nonce: &str, instance: &str, protocol: u32, socket: &str) -> (String, String) {
    let domain = delphi_xenia::sig::Domain::app_handshake(nonce, instance, protocol, socket).unwrap();
    let (public, sig) = delphi_xenia::sig::sign_seed(seed, &domain);
    (hex(&public), hex(&sig))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str, grants: &[&str], last_used: &str) -> AppKey {
        let (public_key, _) = test_sign(&[1u8; 32], &"00".repeat(32), &"00".repeat(16), 1, "/s");
        AppKey { name: name.into(), public_key, paired_at: "2026-11-01T00:00:00.000Z".into(), last_used: last_used.into(), app_version: "0.1.0".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false }
    }

    /// §4.1: `read` is what the narrator socket reads and the encyclopedia's eleven reads (spec 117 §3), no more and no less,
    /// `request` is the four methods of §4.2, `update` is the one of §13.2, and nothing else is reachable.
    #[test]
    fn the_read_grant_is_the_narrator_list_and_request_is_its_four_methods() {
        let mut read: Vec<&str> = GRANTS[0].methods.to_vec();
        let mut narrator: Vec<&str> = crate::server::NARRATOR_METHODS.iter().chain(ENCYCLOPEDIA_READS.iter()).chain(SOURCE_READS.iter()).chain(OWED_READS.iter()).chain(ORG_READS.iter()).copied().collect();
        read.sort();
        narrator.sort();
        assert!(
            ENCYCLOPEDIA_READS.iter().chain(SOURCE_READS.iter()).chain(OWED_READS.iter()).chain(ORG_READS.iter()).chain(PRIVATE_METHODS.iter()).all(|m| !crate::server::NARRATOR_METHODS.contains(m)),
            "the encyclopedia's, the source and the owed reads and the private records are not narrator methods"
        );
        assert_eq!(read.len(), 37, "`specs/138b` §18.2 P8 adds `app.settings_get`, P9 `app.research_running`, §19.6 V3 `app.councils_list` and `app.council_estimate`, §19.7 V5 `app.history_timeline`");
        assert_eq!((GRANTS[0].name, read), ("read", narrator));
        assert_eq!((GRANTS[1].name, GRANTS[1].methods), ("request", &["app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute", "app.research_cancel"][..]));
        // No acting method is a read, and none answers a card, changes a setting, a grant or a key (§5 item 3, §8).
        for m in GRANTS[1].methods {
            assert!(m.starts_with("app.") && !crate::server::NARRATOR_METHODS.contains(m) && !ENCYCLOPEDIA_READS.contains(m), "{m}");
            assert!(!["approval", "settings", "budget", "permissions", "grant", "revoke", "pair", "key"].iter().any(|w| m.contains(w)), "{m}");
        }
        assert_eq!((GRANTS[2].name, GRANTS[2].methods), ("update", &["app.update_apply"][..]));
        assert!(!PAIRING_GRANTS.contains(&"update") && !CODE_GRANTS.contains(&"update"), "a key never starts with `update` (§13.2 item 1)");
        // `specs/143` §2.8 item 2: the jobs behind the app's buttons, never given at pairing.
        assert_eq!((GRANTS[3].name, GRANTS[3].methods), ("jobs", &JOB_METHODS[..]));
        assert!(!PAIRING_GRANTS.contains(&"jobs") && !CODE_GRANTS.contains(&"jobs"), "a key never starts with `jobs`");
        for m in JOB_METHODS {
            assert!(!crate::server::NARRATOR_METHODS.contains(&m) && !ENCYCLOPEDIA_READS.contains(&m) && !REQUEST_METHODS.contains(&m), "{m}");
            assert!(!["approval", "settings", "budget", "permissions", "grant", "revoke", "pair", "key"].iter().any(|w| m.contains(w)), "{m}");
        }
        // `specs/138a` §2.1: the answer, and the control grant that C1 fills.
        assert_eq!((GRANTS[4].name, GRANTS[4].methods, GRANTS[5].name), ("answer", &ANSWER_METHODS[..], "control"));
        // `specs/138b` §2.2 P2: the answer grant also answers raised decisions and the digest's record-only picks.
        assert_eq!(ANSWER_METHODS, ["app.approval_resolve", "app.decision_resolve", "app.digest_answer", "app.decision_snooze"]);
        assert_eq!(GRANTS[5].methods, &CONTROL_METHODS[..]);
        // `specs/138b` §3 (P1): the seventh grant, `private`, and the owed list under `read`.
        assert_eq!((GRANTS[6].name, GRANTS[6].methods), ("private", &PRIVATE_METHODS[..]));
        assert_eq!(
            all_methods().len(),
            84,
            "37 reads (138b P8 adds `app.settings_get`, P9 `app.research_running`, V3 `app.councils_list` and `app.council_estimate`, 138b-A8 V5 `app.history_timeline`), 5 requests (P9 adds `app.research_cancel`), 1 update, 4 jobs, 4 answers (138b-A8 V1 adds `app.decision_snooze`), 14 controls (138a §13.2 item 1 removes `app.seat_release`, 138b-A10 S2 adds `app.project_open`), 8 private reads (138b C2 adds `app.rules_list`, C3 `app.pending_list`), 9 reviews (C2 and C3 add four each) and 2 ratify (138b R1); another method needs an approved spec and the gate file"
        );
        // specs/138b AC-25: the ninth grant, `ratify`, is in no pairing list, whatever the carrier and the answer to the `private` offer.
        assert_eq!((GRANTS[8].name, GRANTS[8].methods), ("ratify", &RATIFY_METHODS[..]));
        for (carrier, private) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(!pairing_grants_with(carrier, private).contains(&"ratify") && !terminal_pairing_grants(carrier).contains(&"ratify"));
        }
        assert!(!CODE_GRANTS.contains(&"ratify") && RATIFY_METHODS.iter().all(|m| is_act_method(m)));
        assert_eq!(GRANTS.len(), 9, "a tenth grant needs an approved spec (specs/120 §5 item 1); the ninth is 138b-A8's `ratify`");
        // No method is listed twice, under one grant or two: a method has exactly one grant.
        let all: Vec<&str> = GRANTS.iter().flat_map(|g| g.methods.iter().copied()).collect();
        let mut once = all.clone();
        once.sort();
        once.dedup();
        assert_eq!(all.len(), once.len());
        for g in PAIRING_GRANTS {
            assert!(is_grant(g));
        }
        assert!(is_grant("answer") && is_grant("control") && !is_grant("drive") && !is_grant("") && !is_grant("Read"));
    }

    /// AC-6 as a rule: a method under no grant is refused for every key, and one under a grant the key lacks is refused.
    #[test]
    fn a_call_needs_a_listed_method_and_the_grant_it_is_listed_under() {
        let held = |g: &[&str]| g.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(check_call(&GRANTS, &held(&["read"]), "observe.state"), Ok(()));
        assert_eq!(check_call(&GRANTS, &held(&["request"]), "observe.state"), Err(CallRefused::Lacks("read")));
        assert_eq!(check_call(&GRANTS, &held(&[]), "session.ping"), Err(CallRefused::Lacks("read")));
        assert_eq!(check_call(&GRANTS, &held(&["read", "request"]), "app.update_apply"), Err(CallRefused::Lacks("update")));
        assert_eq!(check_call(&GRANTS, &held(&["update"]), "app.update_apply"), Ok(()));
        assert_eq!(check_call(&GRANTS, &held(&["update"]), "app.page_rebuild"), Err(CallRefused::Lacks("request")), "update is not request");
        for m in REQUEST_METHODS {
            assert_eq!(check_call(&GRANTS, &held(&["request"]), m), Ok(()));
            assert_eq!(check_call(&GRANTS, &held(&["read"]), m), Err(CallRefused::Lacks("request")), "{m}: reading is not asking");
        }
        for m in ["approval.resolve", "budget.set", "settings.set", "task.submit", "daemon.shutdown", "auth.pair_ticket", "app.revoke", "app.grant", "app.keys", "app.pair", "hello", "auth.issue", ""] {
            assert_eq!(check_call(&GRANTS, &held(&["read", "request", "answer", "control", "*"]), m), Err(CallRefused::NoGrant), "{m}");
        }
    }

    /// `specs/138a` AC-2: `app.approval_resolve` is listed only under `answer`; a key without `answer` is refused it, whatever else it
    /// holds. Pairing from a terminal gives `answer` and `control` with `read` and `request` where 137 S3's carrier sandbox is on, and
    /// `read` and `request` only where it is off; pairing by code gives `read`. (The daemon's half: `app_socket.rs`.)
    #[test]
    fn spec_138a_ac_2_terminal_pairing_gives_answer_and_control_and_code_pairing_does_not() {
        assert_eq!(terminal_pairing_grants(true), ["read", "request", "answer", "control", "review"]);
        assert_eq!(terminal_pairing_grants(false), ["read", "request"]);
        assert!(terminal_pairing_grants(true).iter().all(|g| is_grant(g)));
        assert!(!TERMINAL_PAIRING_GRANTS.contains(&"update") && !TERMINAL_PAIRING_GRANTS.contains(&"jobs"), "never at pairing (`specs/120` §13.2 item 1, `specs/143`)");
        let held = |g: &[&str]| g.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(GRANTS.iter().filter(|g| g.methods.contains(&"app.approval_resolve")).map(|g| g.name).collect::<Vec<_>>(), ["answer"]);
        assert_eq!(check_call(&GRANTS, &held(&["answer"]), "app.approval_resolve"), Ok(()));
        assert_eq!(check_call(&GRANTS, &held(&["read", "request", "update", "jobs", "control"]), "app.approval_resolve"), Err(CallRefused::Lacks("answer")));
        assert!(is_act_method("app.approval_resolve") && !is_act_method("approval.resolve") && !is_act_method("app.page_rebuild"));
        assert_eq!((PAIRING_GRANTS, CODE_GRANTS), (["read", "request"], ["read"]));
        for g in ["answer", "control"] {
            assert!(is_grant(g) && !PAIRING_GRANTS.contains(&g) && !CODE_GRANTS.contains(&g), "{g}");
        }
    }

    /// `specs/138a` AC-7: `app.task_cancel` and `app.daemon_stop` are `control`'s and nobody else's; a key without `control` is refused
    /// both, whatever else it holds, and `answer` is not `control`. `app.task_submit` is `control`'s too; `app.seat_release` is
    /// gone (`specs/138a` §13.2 item 1).
    #[test]
    fn spec_138a_ac_7_control_is_needed() {
        let held = |g: &[&str]| g.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            CONTROL_METHODS,
            [
                "app.task_cancel",
                "app.daemon_stop",
                "app.task_submit",
                "app.council_start",
                "app.council_follow",
                "app.notes_pin",
                "app.handoff_resume",
                "app.session_new",
                "app.mission_open",
                "app.connect_run",
                "app.recovery_resume",
                "app.recovery_pause",
                "app.kb_save",
                "app.project_open"
            ],
            "138b P2 adds the Councils, P4a the pin, P3 the handoff, the session and the mission, P6 resuming or pausing after a restart, P4b the save, A10-S2 opening a project"
        );
        for m in CONTROL_METHODS {
            assert!(is_act_method(m), "{m}");
            assert_eq!(GRANTS.iter().filter(|g| g.methods.contains(&m)).map(|g| g.name).collect::<Vec<_>>(), ["control"], "{m}");
            assert_eq!(check_call(&GRANTS, &held(&["control"]), m), Ok(()));
            assert_eq!(check_call(&GRANTS, &held(&["read", "request", "update", "jobs", "answer"]), m), Err(CallRefused::Lacks("control")), "{m}");
        }
        assert_eq!(check_call(&GRANTS, &held(&["control"]), "app.approval_resolve"), Err(CallRefused::Lacks("answer")));
        assert!(!PAIRING_GRANTS.contains(&"control") && !CODE_GRANTS.contains(&"control"));
    }

    /// `specs/138b` AC-1 (P1's rows): each method P1 adds is listed under the grant §3 names and under no other, and a key without that
    /// grant is refused it, whatever else it holds.
    #[test]
    fn spec_138b_ac_1_each_method_is_under_its_grant_only() {
        let held = |g: &[&str]| g.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let under = |m: &str| GRANTS.iter().filter(|g| g.methods.contains(&m)).map(|g| g.name).collect::<Vec<_>>();
        assert_eq!(under("app.owed_list"), ["read"]);
        assert_eq!(PRIVATE_METHODS, ["history.view", "app.notes_get", "app.decision_get", "app.export", "app.handoff_get", "app.session_context", "app.rules_list", "app.pending_list"]);
        for m in PRIVATE_METHODS {
            assert_eq!(under(m), ["private"], "{m}");
            assert_eq!(check_call(&GRANTS, &held(&["read", "request", "update", "jobs", "answer", "control", "review"]), m), Err(CallRefused::Lacks("private")), "{m}");
            assert_eq!(check_call(&GRANTS, &held(&["private"]), m), Ok(()));
            assert!(!is_act_method(m), "{m} is a read");
        }
        assert_eq!(check_call(&GRANTS, &held(&["private"]), "app.owed_list"), Err(CallRefused::Lacks("read")), "`private` is not `read`");
        assert!(is_grant("private") && !PAIRING_GRANTS.contains(&"private") && !TERMINAL_PAIRING_GRANTS.contains(&"private") && !CODE_GRANTS.contains(&"private"));
        // P2 (§3): a raised decision and a record-only digest answer under `answer`; Councils under `control`; the digest picks that act
        // under `review`, a grant no pairing gives. Each act is answered by `app_act`.
        // P4a: the pin under `control`, an act; the export under `private`, a read (`specs/138b` §3, 138b-A1 item 4).
        for (m, g) in [
            ("app.decision_resolve", "answer"),
            ("app.digest_answer", "answer"),
            ("app.council_start", "control"),
            ("app.council_follow", "control"),
            ("app.digest_review", "review"),
            ("app.notes_pin", "control"),
            ("app.kb_save", "control"),
            ("app.retro_accept", "review"),
            ("app.retro_reject", "review"),
            ("app.lesson_unteach", "review"),
            ("app.lesson_teach", "review"),
            ("app.pending_pass", "review"),
            ("app.pending_ratify", "review"),
            ("app.pending_discard", "review"),
            ("app.decisions_review", "review"),
        ] {
            assert_eq!(under(m), [g], "{m}");
            assert!(is_act_method(m), "{m}");
            let others: Vec<&str> = ["read", "request", "update", "jobs", "answer", "control", "private", "review"].into_iter().filter(|o| *o != g).collect();
            assert_eq!(check_call(&GRANTS, &held(&others), m), Err(CallRefused::Lacks(g)), "{m}");
        }
        // P3 (§3): the two lists under `read`; resuming a handoff, a new session and reopening a mission under `control`; the handoff's
        // body and the session's context under `private` (checked in the loop above).
        for (m, g) in [("app.handoff_list", "read"), ("app.missions_list", "read"), ("app.handoff_resume", "control"), ("app.session_new", "control"), ("app.mission_open", "control")] {
            assert_eq!(under(m), [g], "{m}");
            assert_eq!(is_act_method(m), g == "control", "{m}");
            let others: Vec<&str> = ["read", "request", "update", "jobs", "answer", "control", "private", "review"].into_iter().filter(|o| *o != g).collect();
            assert_eq!(check_call(&GRANTS, &held(&others), m), Err(CallRefused::Lacks(g)), "{m}");
        }
        // P6 (§3): resuming after a restart and leaving it paused are `control`'s. No timer method is the app's (the operator's decision
        // of 2026-12-11).
        for m in ["app.recovery_resume", "app.recovery_pause"] {
            assert_eq!(under(m), ["control"], "spec 138b AC-1: {m}");
            assert!(is_act_method(m), "{m}");
            let others: Vec<&str> = ["read", "request", "update", "jobs", "answer", "private", "review"].into_iter().collect();
            assert_eq!(check_call(&GRANTS, &held(&others), m), Err(CallRefused::Lacks("control")), "{m}");
        }
        // A10-S2 (§21.2 item 2): opening a project is `control`'s, an act, and no other grant reaches it (AC-A10-4).
        assert_eq!(under("app.project_open"), ["control"], "spec 138b AC-1: app.project_open");
        assert!(is_act_method("app.project_open"));
        assert_eq!(check_call(&GRANTS, &held(&["read", "request", "update", "jobs", "answer", "private", "review"]), "app.project_open"), Err(CallRefused::Lacks("control")));
        // P8 (§18.2, 138b-A7): what `/settings` shows is `read`'s alone, a read, and no other grant reaches it.
        assert_eq!(under("app.settings_get"), ["read"], "spec 138b AC-1: app.settings_get");
        assert!(!is_act_method("app.settings_get"));
        let others: Vec<&str> = ["request", "update", "jobs", "answer", "control", "private", "review"].into_iter().collect();
        assert_eq!(check_call(&GRANTS, &held(&others), "app.settings_get"), Err(CallRefused::Lacks("read")));
        // P9 (§18.2): the running list is `read`'s, a read; the cancel is `request`'s, not an act method (no `app.request` of the act path).
        assert_eq!(under("app.research_running"), ["read"], "spec 138b AC-1: app.research_running");
        for m in ["app.councils_list", "app.council_estimate"] {
            assert_eq!(under(m), ["read"], "spec 138b §19.6 V3: {m}");
            assert!(!is_act_method(m));
            assert_eq!(check_call(&GRANTS, &held(&others), m), Err(CallRefused::Lacks("read")));
        }
        assert_eq!(under("app.research_cancel"), ["request"], "spec 138b AC-1: app.research_cancel");
        assert!(!is_act_method("app.research_running") && !is_act_method("app.research_cancel"));
        assert_eq!(check_call(&GRANTS, &held(&others), "app.research_running"), Err(CallRefused::Lacks("read")));
        // V5 (§19.7 item 2, 138b-A8): the History timeline is `read`'s alone, a read; `ratify` does not reach it either.
        assert_eq!(under("app.history_timeline"), ["read"], "spec 138b AC-31: app.history_timeline");
        assert!(!is_act_method("app.history_timeline"));
        let not_read: Vec<&str> = ["request", "update", "jobs", "answer", "control", "private", "review", "ratify"].into_iter().collect();
        assert_eq!(check_call(&GRANTS, &held(&not_read), "app.history_timeline"), Err(CallRefused::Lacks("read")));
        let no_request: Vec<&str> = ["read", "update", "jobs", "answer", "control", "private", "review"].into_iter().collect();
        assert_eq!(check_call(&GRANTS, &held(&no_request), "app.research_cancel"), Err(CallRefused::Lacks("request")));
        for m in ["timer.list", "timer.set", "timer.cancel", "app.timer_set", "app.timer_cancel", "app.timer_get"] {
            assert!(under(m).is_empty(), "spec 138b P6: no app timers: {m}");
        }
        // `specs/138b` §3: `review` is given at terminal pairing where the carrier guards the key, and never by code or elsewhere.
        assert!(is_grant("review") && !PAIRING_GRANTS.contains(&"review") && TERMINAL_PAIRING_GRANTS.contains(&"review") && !CODE_GRANTS.contains(&"review"));
        assert!(pairing_grants_with(true, false).contains(&"review") && !pairing_grants_with(false, true).contains(&"review"));
    }

    /// `specs/138b` AC-1: a key record written before this spec holds none of the new grants after an upgrade; its grants are its record's.
    #[test]
    fn spec_138b_ac_1_an_old_key_record_gains_no_new_grant_on_upgrade() {
        let t = tempfile::tempdir().unwrap();
        let store = KeyStore::at(t.path());
        // A record as a 138a release wrote it: every grant a terminal pairing gave in its day.
        store.save(&[key("app-00000b", &["read", "request", "answer", "control"], "2026-12-01T00:00:00.000Z")]).unwrap();
        let keys = store.load().unwrap();
        assert_eq!(keys[0].grants, ["read", "request", "answer", "control"]);
        for m in PRIVATE_METHODS {
            assert_eq!(check_call(&GRANTS, &keys[0].grants, m), Err(CallRefused::Lacks("private")), "{m}");
        }
        for m in REVIEW_METHODS {
            assert_eq!(check_call(&GRANTS, &keys[0].grants, m), Err(CallRefused::Lacks("review")), "{m}");
        }
        // What it inherits under `answer` and `control` (§3): raised decisions, the digest's record-only answers, and the Councils.
        // P4a adds the pin; P3 the handoff, the session and the mission under `control`, and the two lists under `read`.
        // P6 adds resuming or pausing after a restart under `control`.
        for m in [
            "app.decision_resolve",
            "app.digest_answer",
            "app.council_start",
            "app.council_follow",
            "app.notes_pin",
            "app.handoff_resume",
            "app.session_new",
            "app.mission_open",
            "app.handoff_list",
            "app.missions_list",
            "app.recovery_resume",
            "app.recovery_pause",
            "app.kb_save",
            "app.project_open",
        ] {
            assert_eq!(check_call(&GRANTS, &keys[0].grants, m), Ok(()), "{m}");
        }
        // The export is `private`'s (`specs/138b` §2.2 P4a item 1): a key with `control` and no `private` is refused it.
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.export"), Err(CallRefused::Lacks("private")));
        assert!(!is_act_method("app.export"));
        // What it holds under `read` grows with the table (§3, "What existing keys inherit"): the owed list, which carries no body.
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.owed_list"), Ok(()));
        // P8 (§18.2, the table of what existing keys gain): the values `/settings` shows and a count of waiting proposals.
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.settings_get"), Ok(()));
        // P9: the running list under `read`, the cancel under `request` (§18.2's table).
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.research_running"), Ok(()));
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.research_cancel"), Ok(()));
        // V5 (§19.7): the History timeline's milestones under `read`.
        assert_eq!(check_call(&GRANTS, &keys[0].grants, "app.history_timeline"), Ok(()));
    }

    /// `specs/138b` AC-1, OD-4 option B: terminal pairing offers `private` only where the carrier guards the key; a yes (the default) gives
    /// it, a no does not; where the carrier is off it is never given, whatever the answer.
    #[test]
    fn spec_138b_ac_1_pairing_offers_private_only_on_an_explicit_yes() {
        assert_eq!(pairing_grants_with(true, true), ["read", "request", "answer", "control", "review", "private"]);
        assert_eq!(pairing_grants_with(true, false), ["read", "request", "answer", "control", "review"]);
        assert_eq!(pairing_grants_with(false, true), ["read", "request"]);
        assert_eq!(pairing_grants_with(false, false), ["read", "request"]);
        assert_eq!(OFFERED_GRANT, "private");
        assert!(!CODE_GRANTS.contains(&OFFERED_GRANT));
    }

    /// AC-11: a table that grows gives the new grant to no recorded key. The key's grants are the ones written in its record.
    #[test]
    fn a_grant_added_to_the_table_is_held_by_no_existing_key() {
        let t = tempfile::tempdir().unwrap();
        let store = KeyStore::at(t.path());
        store.save(&[key("app-00000a", &["read", "request"], "2026-11-10T00:00:00.000Z")]).unwrap();
        // The release after: the table has a third grant with a method of its own.
        let grown = [Grant { name: "read", methods: GRANTS[0].methods }, Grant { name: "request", methods: GRANTS[1].methods }, Grant { name: "update", methods: GRANTS[2].methods }, Grant { name: "curate", methods: &["app.topic_pin"] }];
        let keys = store.load().unwrap();
        assert_eq!(keys[0].grants, ["read", "request"], "the record is unchanged by a new table");
        // The `update` grant itself is such a row: a key paired before it existed does not hold it (§13.2 item 1).
        assert_eq!(check_call(&grown, &keys[0].grants, "app.update_apply"), Err(CallRefused::Lacks("update")));
        assert!(!keys[0].update_auto, "and holds no standing authorization");
        assert_eq!(check_call(&grown, &keys[0].grants, "app.topic_pin"), Err(CallRefused::Lacks("curate")));
        assert_eq!(check_call(&grown, &keys[0].grants, "observe.state"), Ok(()));
    }

    #[test]
    fn the_record_is_private_strict_and_never_written_over_when_damaged() {
        let t = tempfile::tempdir().unwrap();
        let store = KeyStore::at(t.path());
        assert_eq!(store.load().unwrap(), Vec::<AppKey>::new(), "no file is no keys");
        let k = key("app-0000ff", &["read"], "2026-11-10T00:00:00.000Z");
        store.save(std::slice::from_ref(&k)).unwrap();
        assert_eq!(store.load().unwrap(), vec![k.clone()]);
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(store.path()), mode(store.path().parent().unwrap())), (0o600, 0o700));
        assert!(store.path().ends_with("operator/app-keys.json"));
        for bad in ["", "{", "[]", r#"{"version":2,"keys":[]}"#, r#"{"version":1,"keys":[{"name":"../x","public_key":"00","paired_at":"","last_used":"","grants":["read"]}]}"#] {
            std::fs::write(store.path(), bad).unwrap();
            assert!(store.load().is_err(), "{bad:?} must not load");
        }
    }

    #[test]
    fn a_key_unused_for_180_days_is_dropped() {
        let now = crate::time::parse_rfc3339("2026-11-15T00:00:00Z").unwrap();
        let mut keys =
            vec![key("app-000001", &["read"], "2026-11-14T00:00:00.000Z"), key("app-000002", &["read"], "2026-05-20T00:00:00.000Z"), key("app-000003", &["read"], "2026-05-19T00:00:00.000Z"), key("app-000004", &["read"], "never")];
        assert_eq!(prune(&mut keys, now), ["app-000003", "app-000004"], "180 days to the second, and a time that cannot be read");
        assert_eq!(keys.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["app-000001", "app-000002"]);
    }

    #[test]
    fn a_signature_covers_one_connection_and_names_and_versions_are_data() {
        let (nonce, inst) = ("1f".repeat(32), "2e".repeat(16));
        let (public_key, sig) = test_sign(&[9u8; 32], &nonce, &inst, 1, "/h/run/a.app.sock");
        let k = AppKey { public_key, ..key("app-00000b", &["read"], "2026-11-10T00:00:00.000Z") };
        assert!(k.signed(&nonce, &inst, 1, "/h/run/a.app.sock", &sig));
        assert!(!k.signed(&"1e".repeat(32), &inst, 1, "/h/run/a.app.sock", &sig), "another nonce: a replay");
        assert!(!k.signed(&nonce, &inst, 1, "/h/run/a.sock", &sig), "another socket");
        assert!(!k.signed(&nonce, &"2f".repeat(16), 1, "/h/run/a.app.sock", &sig), "another daemon");
        assert!(!k.signed(&nonce, &inst, 1, "/h/run/a.app.sock", &sig.to_uppercase()) && !k.signed(&nonce, &inst, 1, "/h/run/a.app.sock", ""));
        assert!(is_name("app-0a1b2c") && !is_name("app-0A1B2C") && !is_name("app-0a1b2") && !is_name("app-0a1b2c\n") && !is_name("../../x"));
        assert_eq!((clean_version("0.6.2-rc.1+b7"), clean_version("1.0\n<script>"), clean_version(&"9".repeat(40))), ("0.6.2-rc.1+b7".to_string(), String::new(), String::new()));
    }

    /// The app is another program with its own dependency tree (`app/src-tauri`), so the two share no code. This vector is
    /// what keeps the signed text the same on both sides: the app's test (`app/src-tauri/src/key.rs`) signs the same
    /// challenge with the same seed and must produce the signature in `app_handshake.vector`, which this daemon accepts.
    #[test]
    fn the_handshake_vector_the_app_also_holds_verifies_here() {
        let (nonce, inst, socket) = ("ab".repeat(32), "cd".repeat(16), "/h/run/0123456789ab.app.sock");
        let vector = include_str!("app_handshake.vector").trim();
        let (public_key, sig) = test_sign(&[7u8; 32], &nonce, &inst, 1, socket);
        assert_eq!(public_key, "ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c");
        assert_eq!(sig, vector);
        let k = AppKey { public_key, ..key("app-00000c", &["read"], "2026-11-10T00:00:00.000Z") };
        assert!(k.signed(&nonce, &inst, 1, socket, vector));
    }
}

/// A pairing code (`specs/120` §13.1 item 1) from random bytes: six characters of [`CODE_ALPHABET`], shown as seven with a dash, `K7Q-4M2`. A byte that
/// would make some characters likelier than others (248 and up) is skipped, so every character is equally likely. `None` when the
/// bytes ran out before six characters were found; the caller asks for more.
pub fn code_from(random: &[u8]) -> Option<String> {
    let chars: Vec<char> = random.iter().filter(|b| (**b as usize) < CODE_ALPHABET.len() * 8).map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char).take(CODE_LEN).collect();
    (chars.len() == CODE_LEN).then(|| format!("{}-{}", chars[..3].iter().collect::<String>(), chars[3..].iter().collect::<String>()))
}

/// What a typed code is compared as: upper case, with dashes and spaces dropped. `None` unless what is left is a code's length of
/// the alphabet's characters.
pub fn normalize_code(typed: &str) -> Option<String> {
    let s: String = typed.chars().filter(|c| !matches!(c, '-' | ' ')).map(|c| c.to_ascii_uppercase()).collect();
    (s.len() == CODE_LEN && s.bytes().all(|b| CODE_ALPHABET.contains(&b))).then_some(s)
}

/// A key's fingerprint as the terminal shows it beside a pending request: the first twelve hex digits of the BLAKE3 hash of the
/// public key's bytes. `None` for something that is not a public key.
pub fn fingerprint(public_key_hex: &str) -> Option<String> {
    let bytes = unhex::<32>(public_key_hex)?;
    Some(blake3::hash(&bytes).to_hex()[..12].to_string())
}

#[cfg(test)]
mod code_tests {
    use super::*;

    #[test]
    fn a_code_is_six_characters_without_look_alikes_and_skips_biased_bytes() {
        assert_eq!(code_from(&[0, 1, 2, 3, 4, 5]).unwrap(), "ABC-DEF");
        for bad in *b"0O1IL" {
            assert!(!CODE_ALPHABET.contains(&bad));
        }
        // 248 and up would favor the first characters; those bytes are not used.
        assert_eq!(code_from(&[255, 250, 248, 0, 0, 0, 0, 0, 0]).unwrap(), "AAA-AAA");
        assert!(code_from(&[255, 255, 255]).is_none());
        assert!(code_from(&[1, 2, 3]).is_none(), "too few bytes");
    }

    #[test]
    fn a_typed_code_is_compared_without_case_dash_or_spaces() {
        assert_eq!(normalize_code("k7q-4m2").as_deref(), Some("K7Q4M2"));
        assert_eq!(normalize_code("K7Q 4M2").as_deref(), Some("K7Q4M2"));
        assert_eq!(normalize_code("K7Q4M"), None, "five characters is not a code");
        assert_eq!(normalize_code("K7Q-4M0"), None, "0 is not in the alphabet");
        assert_eq!(normalize_code(""), None);
    }

    #[test]
    fn a_fingerprint_is_twelve_hex_digits_of_the_keys_hash() {
        let key = hex(&[7u8; 32]);
        let f = fingerprint(&key).unwrap();
        assert_eq!(f.len(), 12);
        assert_eq!(f, blake3::hash(&[7u8; 32]).to_hex()[..12]);
        assert!(fingerprint("zz").is_none());
    }

    /// `specs/138b` AC-18 (the daemon's half): `methods` names the `app.*` methods of the grants held, only those, in the table's
    /// order; a key without `answer` is not told about `app.approval_resolve`, and one with it is.
    #[test]
    fn spec_138b_ac_18_app_methods_are_the_app_methods_of_the_grants_held() {
        let held = |g: &[&str]| app_methods(&g.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            held(&["read"]),
            ["app.owed_list", "app.handoff_list", "app.missions_list", "app.connect_status", "app.connect_plan", "app.settings_get", "app.research_running", "app.councils_list", "app.council_estimate", "app.history_timeline"],
            "`read`'s `app.*` methods are the app's lists (`specs/138b` P1, P3, P8, P9, V3, V5, `specs/152`)"
        );
        assert_eq!(
            held(&["read", "answer"]),
            [
                "app.owed_list",
                "app.handoff_list",
                "app.missions_list",
                "app.connect_status",
                "app.connect_plan",
                "app.settings_get",
                "app.research_running",
                "app.councils_list",
                "app.council_estimate",
                "app.history_timeline",
                "app.approval_resolve",
                "app.decision_resolve",
                "app.digest_answer",
                "app.decision_snooze"
            ]
        );
        assert_eq!(held(&["private"]), ["app.notes_get", "app.decision_get", "app.export", "app.handoff_get", "app.session_context", "app.rules_list", "app.pending_list"], "`history.view` is not an `app.*` method");
        assert_eq!(held(&["review"]), ["app.digest_review", "app.retro_accept", "app.retro_reject", "app.lesson_unteach", "app.lesson_teach", "app.pending_pass", "app.pending_ratify", "app.pending_discard", "app.decisions_review"]);
        assert_eq!(held(&["control", "request"]), [&REQUEST_METHODS[..], &CONTROL_METHODS[..]].concat());
        assert!(held(&["no-such-grant"]).is_empty());
        let all: Vec<String> = GRANTS.iter().map(|g| g.name.to_string()).collect();
        let every = app_methods(&all);
        assert!(every.iter().all(|m| m.starts_with("app.")));
        assert_eq!(every.len(), all_methods().iter().filter(|(_, m)| m.starts_with("app.")).count());
        // `specs/138b` §18.2 P9 item 3: hello names the feature beside the method that has it, and only there.
        let hello = |g: &[&str]| hello_methods(&g.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(hello(&["request"]).last(), Some(&"research_ask.topic"));
        assert!(!hello(&["read", "control"]).contains(&"research_ask.topic"), "a key without `request` is not told of it");
        assert_eq!(hello(&["read"]), held(&["read"]));
    }
}
