//! The app's own client of the daemon (spec 111 §2, §3.2): newline-delimited JSON-RPC 2.0 over a Unix socket. It can send
//! only the methods of [`Method`]: twenty reads and, since spec 120 K5, the four requests of the daemon's `request` grant
//! ([`Method::REQUESTS`]), the update, and since spec 143 §2.8 the four methods of its `jobs` grant ([`Method::JOBS`]). No other
//! method that acts can be named from here, let alone from the window.
//!
//! It attaches in one of two ways, and each fixes what it attached as:
//! * on the **narrator** socket, with the token that socket issues ([`Client::attach`]): scope `narrator` and nothing else;
//! * on the **app** socket (spec 120 §3), with no token: the daemon sends a challenge and the app answers with a signature by
//!   its paired key ([`Client::attach_app`]); or, once, with the ticket a terminal handed it ([`Client::pair`]); or, with no
//!   key and no ticket, by asking to be approved with a code its operator types at a terminal ([`Client::pair_request`], spec 120
//!   §13.1). The app can show the code and wait; it cannot approve.
//!
//! `auth.issue`, `hello`, `app.pair`, `app.pair_request` and `app.hello` are sent by those functions only. They are how a connection begins, not
//! methods the app can call, and [`Method`] does not grow by them.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

/// The protocol major the daemon speaks (`delphi_core::proto::PROTOCOL_MAJOR`).
pub const PROTOCOL_MAJOR: u64 = 1;
/// A reply or notification longer than this is refused instead of read into memory without end.
const MAX_LINE: usize = 64 * 1024 * 1024;

/// Every daemon method the app may call. Three kinds; the first two are reads:
/// * the nine of spec 111 §2.2 ([`Method::NARRATOR`]), a subset of the daemon's narrator allowlist, sent on either socket;
/// * the encyclopedia's eleven of spec 117 §3 ([`Method::PAIRED_ONLY`]): rows of the daemon's `read` grant that are **not**
///   narrator methods, because `library.source` returns a private source's text. They are sent only on a connection that
///   proved a paired key: [`Client::call`] refuses them on any other, before a byte is written;
/// * the four requests of spec 120 §4.2 ([`Method::REQUESTS`]): the daemon's `request` grant, each asking the daemon to
///   start something the operator could start at a terminal. Sent only on a connection that proved a paired key, as the
///   encyclopedia's reads are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Ping,
    Subscribe,
    SessionSnapshot,
    ObserveState,
    ObserveSnapshot,
    KbSearch,
    KbGet,
    UsageGet,
    ApprovalList,
    PagesList,
    PagesGet,
    PagesVersions,
    PagesLinks,
    TopicsList,
    TopicsGet,
    LibrarySource,
    LibraryClaim,
    MemoryRoles,
    MemoryRole,
    ChangesSince,
    ResearchContinue,
    ResearchAsk,
    PageRebuild,
    PageDispute,
    /// The one method of the daemon's `update` grant (spec 120 §13.2): it takes no parameters.
    UpdateApply,
    /// The daemon's `jobs` grant (spec 143 §2.8 item 2): what a job would meet at the bridge now, and the three jobs the app has a
    /// button for. Sent only on a connection whose key holds `jobs`.
    BridgePreflight,
    PagesRebuild,
    MemoryConsolidate,
    ValidationPending,
    /// The daemon's `control` grant (spec 138a §2.3): stop one task or every running task, and stop the daemon. Sent only on a
    /// connection whose key holds `control`. The buttons that send them are slices L1 and W1.
    TaskCancel,
    DaemonStop,
    /// The same grant's turn (spec 138a §13.2 item 2, slice D3): send a turn, with no driver seat, ordered by the mission's own
    /// sequence. The app never claims the seat, and `app.seat_release` is gone.
    TaskSubmit,
    /// The one method of the daemon's `answer` grant (spec 138a §2.2): the console's answer to a card, bound to the card's id, its
    /// workspace and the hash of the action it showed. Sent only on a connection whose key holds `answer`, and only by the card view.
    ApprovalResolve,
    /// `sources.cards` (spec 138b §2.4 K1; `delphi_core::app_keys::SOURCE_READS`): the open `source` cards, counts and fixed labels
    /// only, a row of the daemon's `read` grant that is not a narrator method. Sent only on a connection that proved a paired key.
    SourcesCards,
    /// `sources.claims {host, cursor?}` (spec 098 §20.11 F1, spec 138b K1b): the claims that cite an open source card's exact host, a
    /// page at a time, marked untrusted. A row of the same `SOURCE_READS`; paired-only. It writes and fetches nothing.
    SourcesClaims,
    /// `sources.blocked` (spec 098-A1 S3, spec 138b K3): the hosts the operator rejected, ASCII, each covering its subdomains; the
    /// window marks links to them. A row of the same `SOURCE_READS`; paired-only. It writes and fetches nothing.
    SourcesBlocked,
    /// `specs/138b` §2.2 P1: what the operator owes besides the cards, by kind, id, label, age and count (the `read` grant); and the
    /// operator's private records, the project history and the mission notebook (the `private` grant). Reads, sent only on a connection
    /// that proved a paired key; the private ones only when that key holds `private` ([`crate::bridge::Bridge::private_read`]).
    OwedList,
    HistoryView,
    NotesGet,
    /// `specs/138b` §2.2 P2: one raised or digest decision's body (`private`, a read sent only when the key holds it); a raised decision
    /// answered and a digest pick's record-only answer (`answer`); the digest picks whose answer acts (`review`, with the seat); starting
    /// and following a Council (`control`, with the seat). The acts are sent only by the decision card and the Council view.
    DecisionGet,
    DecisionResolve,
    DigestAnswer,
    /// Spec 138b §19.5 item 4 (V1): a snooze of a decision, under `answer`. The window does not send it yet (V2).
    DecisionSnooze,
    DigestReview,
    CouncilStart,
    CouncilFollow,
    /// `specs/138b` §2.2 P4a: the daemon-built export of a session or the mission (`private`, a read sent only when the key holds it and
    /// written by the bridge, unchanged, into Downloads); and a pin to the mission notebook (`control`, no seat), sent only by its buttons.
    Export,
    NotesPin,
    /// `specs/138b` §2.2 P3: the host handoffs waiting and the missions (`read`, lists with no body); a handoff's body and the session's
    /// context (`private`); resuming an opened handoff, a new session and reopening a mission (`control`, with the seat). The acts are
    /// sent only by the Handoff and Missions views.
    HandoffList,
    MissionsList,
    HandoffGet,
    SessionContext,
    HandoffResume,
    SessionNew,
    MissionOpen,
    /// `specs/138b` §2.2 P7: `org.view` (026 §7.1), the added bundles, their goals and perspectives and the open items, a row of the
    /// daemon's `read` grant that is not a narrator method (`delphi_core::app_keys::ORG_READS`). Paired-only; it writes nothing.
    OrgView,
    /// `specs/152` AC-1 / AC-2: read-only host connect status and `--dry-run` plans (`read`), and executing a verified plan (`control`).
    ConnectStatus,
    ConnectPlan,
    ConnectRun,
    /// `specs/138b` §2.2 P6: after a daemon restart, resuming the tasks the banner drew (`control`, with the seat) and leaving them
    /// paused (`control`, no seat). Sent only by the restart banner.
    RecoveryResume,
    RecoveryPause,
    /// `specs/138b` §2.2 P4b: save a finished reply (by its id and the daemon's hash) or a file dropped on the window (by the path the
    /// bridge kept for its own drop token) to the knowledge base (`control`, no seat). Sent only by `lib.rs`'s `kb_save`.
    KbSave,
    /// `specs/138b` §21.2 item 2 (A10-S2): open a registered project by its id and take its mission (`control`, no seat). Listed because the
    /// daemon grants it; no act of the window sends it until `specs/151` S13's list of projects.
    ProjectOpen,
    /// `specs/138b` §18.2 P8: `app.settings_get`, what `/settings` shows (each role's tiers, the pace, token use) and a count of the
    /// setting proposals waiting, never their text; a row of the daemon's `read` grant (`OWED_READS`). Paired-only; it writes nothing.
    SettingsGet,
    /// `specs/138b` §18.2 P9: `app.research_running`, the mission's running research by id, age, state and a daemon-built label, never
    /// its topic; a row of the daemon's `read` grant (`OWED_READS`). Paired-only; it writes nothing.
    ResearchRunning,
    /// `specs/138b` §19.6 (V3): `app.councils_list`, every Council across the missions that are not held, and `app.council_estimate
    /// {seats?}`, the start sheet's token range; rows of the daemon's `read` grant (`OWED_READS`). Paired-only; neither writes anything.
    CouncilsList,
    CouncilEstimate,
    /// `specs/138b` §19.7 item 2 (V5): `app.history_timeline {zoom, before?, limit?}`, the History timeline's milestones, each a kind, a
    /// time, a chapter and a fixed title; no body, no operator text. A row of the daemon's `read` grant (`OWED_READS`). Paired-only; it
    /// writes nothing.
    HistoryTimeline,
    /// `specs/138b` §18.2 P9: `app.research_cancel {run_id}`, stop one running research of the mission by its exact id (`request`, no
    /// seat, no nonce). The window's Cancel sends it, through `ask::request`.
    ResearchCancel,
    /// `specs/138b` §19.9 item 1 (slice R2): the `ratify` grant's two methods, given only by `delphi app grant <name> ratify` at a
    /// terminal. A preview computes the change and writes nothing; an apply takes the preview's id and the daemon's hash, with the drawn
    /// preview's nonce (H2). Sent only by `lib.rs`'s `ratify_preview` and `ratify_apply`, through `Bridge::ratify_call`.
    RatifyPreview,
    RatifyApply,
    /// `specs/138b` §2.3 C2: the proposed rules and the accepted lessons (`private`), read by `work_read("rules")`.
    RulesList,
    /// `specs/138b` §2.3 C2: `/retro`'s answers, unteach and the typed lesson (`review`), sent by `work_act` through `review::act`.
    RetroAccept,
    RetroReject,
    LessonUnteach,
    LessonTeach,
    /// `specs/138b` §2.3 C3: the held research (`private`), read by `work_read("held")`.
    PendingList,
    /// `specs/138b` §2.3 C3: a provisional decision's review and held research's ratify, discard and pass (`review`).
    PendingPass,
    PendingRatify,
    PendingDiscard,
    DecisionsReview,
}

impl Method {
    /// The requests of spec 120 §4.2 (`delphi_core::app_keys::REQUEST_METHODS`), in the daemon's order.
    /// `specs/138b` §18.2 P9 adds the cancel of one running research.
    pub const REQUESTS: [Method; 5] = [Method::ResearchContinue, Method::ResearchAsk, Method::PageRebuild, Method::PageDispute, Method::ResearchCancel];
    /// The `update` grant's methods (spec 120 §13.2): one, and it carries no parameter.
    pub const UPDATES: [Method; 1] = [Method::UpdateApply];
    /// The `jobs` grant's methods (spec 143 §2.8 item 2; `delphi_core::app_keys::JOB_METHODS`), in the daemon's order.
    pub const JOBS: [Method; 4] = [Method::BridgePreflight, Method::PagesRebuild, Method::MemoryConsolidate, Method::ValidationPending];
    /// The `control` grant's methods (spec 138a §2.3; `delphi_core::app_keys::CONTROL_METHODS`), in the daemon's order.
    pub const CONTROLS: [Method; 14] = [
        Method::TaskCancel,
        Method::DaemonStop,
        Method::TaskSubmit,
        Method::CouncilStart,
        Method::CouncilFollow,
        Method::NotesPin,
        Method::HandoffResume,
        Method::SessionNew,
        Method::MissionOpen,
        Method::ConnectRun,
        Method::RecoveryResume,
        Method::RecoveryPause,
        Method::KbSave,
        Method::ProjectOpen,
    ];
    /// The `answer` grant's methods (spec 138a §2.2, spec 138b P2; `delphi_core::app_keys::ANSWER_METHODS`).
    pub const ANSWERS: [Method; 4] = [Method::ApprovalResolve, Method::DecisionResolve, Method::DigestAnswer, Method::DecisionSnooze];
    /// The `review` grant's methods (spec 138b §3, P2; `delphi_core::app_keys::REVIEW_METHODS`).
    pub const REVIEWS: [Method; 9] = [Method::DigestReview, Method::RetroAccept, Method::RetroReject, Method::LessonUnteach, Method::LessonTeach, Method::PendingPass, Method::PendingRatify, Method::PendingDiscard, Method::DecisionsReview];
    /// The reads of spec 111 §2.2: narrator methods.
    pub const NARRATOR: [Method; 9] = [Method::Ping, Method::Subscribe, Method::SessionSnapshot, Method::ObserveState, Method::ObserveSnapshot, Method::KbSearch, Method::KbGet, Method::UsageGet, Method::ApprovalList];
    /// The encyclopedia's reads (spec 117 §3 item 1; `delphi_core::app_keys::ENCYCLOPEDIA_READS`), in the daemon's order.
    pub const PAIRED_ONLY: [Method; 11] = [
        Method::PagesList,
        Method::PagesGet,
        Method::PagesVersions,
        Method::PagesLinks,
        Method::TopicsList,
        Method::TopicsGet,
        Method::LibrarySource,
        Method::LibraryClaim,
        Method::MemoryRoles,
        Method::MemoryRole,
        Method::ChangesSince,
    ];
    /// The source reads the app makes (spec 138b K1, K1b and K3), of the daemon's `SOURCE_READS`: paired-only, as the encyclopedia's are.
    pub const SOURCE_READS: [Method; 3] = [Method::SourcesCards, Method::SourcesClaims, Method::SourcesBlocked];
    /// `specs/138b` §2.2 P1 item 1: the `read` grant's owed list (`delphi_core::app_keys::OWED_READS`).
    /// P3 adds the host handoffs waiting and the missions, lists with no body; `specs/152` adds host connect status and `--dry-run` plans;
    /// P8 (§18.2) adds what `/settings` shows, proposals as a count; P9 the running research, with no topic.
    /// V3 (§19.6) adds the Councils across missions and the start sheet's estimate; V5 (§19.7) the History timeline's milestones.
    pub const OWED: [Method; 10] = [Method::OwedList, Method::HandoffList, Method::MissionsList, Method::ConnectStatus, Method::ConnectPlan, Method::SettingsGet, Method::ResearchRunning, Method::CouncilsList, Method::CouncilEstimate, Method::HistoryTimeline];
    /// `specs/138b` §3: the `private` grant's methods (`delphi_core::app_keys::PRIVATE_METHODS`), in the daemon's order.
    pub const PRIVATE: [Method; 8] = [Method::HistoryView, Method::NotesGet, Method::DecisionGet, Method::Export, Method::HandoffGet, Method::SessionContext, Method::RulesList, Method::PendingList];
    /// `specs/138b` §2.2 P7: the organization's read (`delphi_core::app_keys::ORG_READS`), paired-only.
    pub const ORG: [Method; 1] = [Method::OrgView];
    /// `specs/138b` §19.9 item 1: the `ratify` grant's methods (`delphi_core::app_keys::RATIFY_METHODS`), in the daemon's order.
    pub const RATIFY: [Method; 2] = [Method::RatifyPreview, Method::RatifyApply];
    pub const ALL: [Method; 81] = [
        Method::Ping,
        Method::Subscribe,
        Method::SessionSnapshot,
        Method::ObserveState,
        Method::ObserveSnapshot,
        Method::KbSearch,
        Method::KbGet,
        Method::UsageGet,
        Method::ApprovalList,
        Method::PagesList,
        Method::PagesGet,
        Method::PagesVersions,
        Method::PagesLinks,
        Method::TopicsList,
        Method::TopicsGet,
        Method::LibrarySource,
        Method::LibraryClaim,
        Method::MemoryRoles,
        Method::MemoryRole,
        Method::ChangesSince,
        Method::ResearchContinue,
        Method::ResearchAsk,
        Method::PageRebuild,
        Method::PageDispute,
        Method::UpdateApply,
        Method::BridgePreflight,
        Method::PagesRebuild,
        Method::MemoryConsolidate,
        Method::ValidationPending,
        Method::TaskCancel,
        Method::DaemonStop,
        Method::TaskSubmit,
        Method::ApprovalResolve,
        Method::SourcesCards,
        Method::SourcesClaims,
        Method::SourcesBlocked,
        Method::OwedList,
        Method::HistoryView,
        Method::NotesGet,
        Method::DecisionGet,
        Method::DecisionResolve,
        Method::DigestAnswer,
        Method::DecisionSnooze,
        Method::DigestReview,
        Method::CouncilStart,
        Method::CouncilFollow,
        Method::Export,
        Method::NotesPin,
        Method::HandoffList,
        Method::MissionsList,
        Method::HandoffGet,
        Method::SessionContext,
        Method::HandoffResume,
        Method::SessionNew,
        Method::MissionOpen,
        Method::OrgView,
        Method::ConnectStatus,
        Method::ConnectPlan,
        Method::ConnectRun,
        Method::RecoveryResume,
        Method::RecoveryPause,
        Method::KbSave,
        Method::ProjectOpen,
        Method::SettingsGet,
        Method::ResearchRunning,
        Method::CouncilsList,
        Method::CouncilEstimate,
        Method::ResearchCancel,
        Method::RatifyPreview,
        Method::RatifyApply,
        Method::HistoryTimeline,
        Method::RulesList,
        Method::RetroAccept,
        Method::RetroReject,
        Method::LessonUnteach,
        Method::LessonTeach,
        Method::PendingList,
        Method::PendingPass,
        Method::PendingRatify,
        Method::PendingDiscard,
        Method::DecisionsReview,
    ];

    /// Whether this read is sent only on a connection that proved a paired key.
    pub fn paired_only(self) -> bool {
        Method::PAIRED_ONLY.contains(&self) || Method::SOURCE_READS.contains(&self) || Method::OWED.contains(&self) || Method::PRIVATE.contains(&self) || Method::ORG.contains(&self)
    }

    /// Whether this is one of the four requests, the update or a job: a method that asks the daemon to start something (the preflight
    /// is sent the same way, since only a key that holds `jobs` may send it).
    pub fn asks(self) -> bool {
        Method::REQUESTS.contains(&self) || Method::UPDATES.contains(&self) || Method::JOBS.contains(&self) || Method::CONTROLS.contains(&self) || Method::ANSWERS.contains(&self) || Method::REVIEWS.contains(&self) || Method::RATIFY.contains(&self)
    }

    /// The grant a key must hold for this method to be sent at all (the daemon holds the same line): `update` for the update, `jobs`
    /// for a job, else `request`.
    pub fn grant(self) -> &'static str {
        if Method::UPDATES.contains(&self) {
            "update"
        } else if Method::JOBS.contains(&self) {
            "jobs"
        } else if Method::CONTROLS.contains(&self) {
            "control"
        } else if Method::ANSWERS.contains(&self) {
            "answer"
        } else if Method::REVIEWS.contains(&self) {
            "review"
        } else if Method::RATIFY.contains(&self) {
            "ratify"
        } else {
            "request"
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Method::Ping => "session.ping",
            Method::Subscribe => "events.subscribe",
            Method::SessionSnapshot => "session.snapshot",
            Method::ObserveState => "observe.state",
            Method::ObserveSnapshot => "observe.snapshot",
            Method::KbSearch => "kb.search",
            Method::KbGet => "kb.get",
            Method::UsageGet => "usage.get",
            Method::ApprovalList => "approval.list",
            Method::PagesList => "pages.list",
            Method::PagesGet => "pages.get",
            Method::PagesVersions => "pages.versions",
            Method::PagesLinks => "pages.links",
            Method::TopicsList => "topics.list",
            Method::TopicsGet => "topics.get",
            Method::LibrarySource => "library.source",
            Method::LibraryClaim => "library.claim",
            Method::MemoryRoles => "memory.roles",
            Method::MemoryRole => "memory.role",
            Method::ChangesSince => "changes.since",
            Method::ResearchContinue => "app.research_continue",
            Method::ResearchAsk => "app.research_ask",
            Method::PageRebuild => "app.page_rebuild",
            Method::PageDispute => "app.page_dispute",
            Method::UpdateApply => "app.update_apply",
            Method::BridgePreflight => "bridge.preflight",
            Method::PagesRebuild => "pages.rebuild",
            Method::MemoryConsolidate => "memory.consolidate",
            Method::ValidationPending => "validation.pending",
            Method::TaskCancel => "app.task_cancel",
            Method::DaemonStop => "app.daemon_stop",
            Method::TaskSubmit => "app.task_submit",
            Method::ApprovalResolve => "app.approval_resolve",
            Method::SourcesCards => "sources.cards",
            Method::SourcesClaims => "sources.claims",
            Method::SourcesBlocked => "sources.blocked",
            Method::OwedList => "app.owed_list",
            Method::HistoryView => "history.view",
            Method::NotesGet => "app.notes_get",
            Method::DecisionGet => "app.decision_get",
            Method::DecisionResolve => "app.decision_resolve",
            Method::DigestAnswer => "app.digest_answer",
            Method::DecisionSnooze => "app.decision_snooze",
            Method::DigestReview => "app.digest_review",
            Method::CouncilStart => "app.council_start",
            Method::CouncilFollow => "app.council_follow",
            Method::Export => "app.export",
            Method::NotesPin => "app.notes_pin",
            Method::HandoffList => "app.handoff_list",
            Method::MissionsList => "app.missions_list",
            Method::HandoffGet => "app.handoff_get",
            Method::SessionContext => "app.session_context",
            Method::HandoffResume => "app.handoff_resume",
            Method::SessionNew => "app.session_new",
            Method::MissionOpen => "app.mission_open",
            Method::OrgView => "org.view",
            Method::ConnectStatus => "app.connect_status",
            Method::ConnectPlan => "app.connect_plan",
            Method::ConnectRun => "app.connect_run",
            Method::RecoveryResume => "app.recovery_resume",
            Method::RecoveryPause => "app.recovery_pause",
            Method::KbSave => "app.kb_save",
            Method::ProjectOpen => "app.project_open",
            Method::SettingsGet => "app.settings_get",
            Method::ResearchRunning => "app.research_running",
            Method::CouncilsList => "app.councils_list",
            Method::CouncilEstimate => "app.council_estimate",
            Method::HistoryTimeline => "app.history_timeline",
            Method::ResearchCancel => "app.research_cancel",
            Method::RatifyPreview => "app.ratify_preview",
            Method::RatifyApply => "app.ratify_apply",
            Method::RulesList => "app.rules_list",
            Method::RetroAccept => "app.retro_accept",
            Method::RetroReject => "app.retro_reject",
            Method::LessonUnteach => "app.lesson_unteach",
            Method::LessonTeach => "app.lesson_teach",
            Method::PendingList => "app.pending_list",
            Method::PendingPass => "app.pending_pass",
            Method::PendingRatify => "app.pending_ratify",
            Method::PendingDiscard => "app.pending_discard",
            Method::DecisionsReview => "app.decisions_review",
        }
    }
}

/// What the window is told when it asks for an encyclopedia read without a paired key.
pub const NOT_PAIRED: &str = "the encyclopedia is read with a paired key: run `delphi app` in a terminal once";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The daemon answered with an error: its code, its words, and its `data` (`Null` when it sent none). A seat refusal names
    /// the holder there (`driver_seat_held`: `{pid, tty, since}`, spec 138a §2.5).
    Rpc { code: i64, message: String, data: Value },
    /// The daemon closed the connection (a restart, a refused token).
    Closed,
    /// Something on the wire was not the protocol.
    Protocol(String),
    /// A paired-only read was asked for on a connection that proved no key. Nothing was sent.
    NotPaired,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Rpc { code, message, .. } => write!(f, "the daemon refused ({code}): {message}"),
            Error::Closed => write!(f, "the daemon closed the connection"),
            Error::Protocol(m) => write!(f, "{m}"),
            Error::NotPaired => write!(f, "{NOT_PAIRED}"),
        }
    }
}

impl Error {
    /// Whether the connection is gone, as opposed to one call having been refused.
    pub fn is_disconnect(&self) -> bool {
        matches!(self, Error::Io(_) | Error::Closed | Error::Protocol(_))
    }
}

/// What the daemon sends first on its app socket: a nonce made for this connection, and the id of this daemon process.
#[derive(Debug, Clone)]
pub struct Challenge {
    pub nonce: String,
    pub instance: String,
}

/// What the daemon answered to `app.pair_request`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairAsked {
    pub code: String,
    pub name: String,
    pub expires_in: u64,
}

/// What a proven `app.hello` said: the grants the key holds, and (spec 138b §2.5 H3 item 1) the `app.*` methods this daemon serves
/// that those grants list. `methods` is `None` from a daemon that predates the field: the window then knows only that the daemon is
/// older than the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hello {
    pub grants: Vec<String>,
    pub methods: Option<Vec<String>>,
}

/// The most methods the window keeps from one hello; the daemon's table holds far fewer.
const METHODS_MAX: usize = 128;
/// The features a daemon may name in `app.hello`'s `methods` (`delphi_core::app_keys::FEATURES`), passed to the window as they are:
/// `research_ask.topic`, a new research question typed in the app's form (`specs/138b` §18.2 P9 item 3).
pub const FEATURES: [&str; 1] = ["research_ask.topic"];

impl Hello {
    /// Read a hello's reply. A method name not of its form (`app.` and lower-case letters and `_`) is left out: the names are
    /// compared, never called from here.
    pub fn of(hello: &Value) -> Hello {
        // A method, or one of the features the daemon names beside one (`specs/138b` §18.2 P9 item 3, [`FEATURES`]).
        let method = |s: &&str| FEATURES.contains(s) || (s.len() <= 48 && s.strip_prefix("app.").is_some_and(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')));
        let grants = hello["grants"].as_array().map(|g| g.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let methods = hello["methods"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).filter(method).take(METHODS_MAX).map(String::from).collect());
        Hello { grants, methods }
    }
}

/// A pairing code as the daemon shows it, `K7Q-4M2`: what the window is willing to print, whatever it was sent.
pub fn is_code(s: &str) -> bool {
    let ok = |c: char| c.is_ascii_uppercase() && !matches!(c, 'I' | 'L' | 'O') || ('2'..='9').contains(&c);
    s.len() == 7 && s.as_bytes()[3] == b'-' && s.chars().enumerate().all(|(i, c)| i == 3 || ok(c))
}

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// A line being read when a timeout struck: `read_until` keeps what arrived, and the next read goes on from it.
    partial: Vec<u8>,
    /// Notifications that arrived while a call waited for its reply.
    pending: VecDeque<Value>,
    /// Whether this connection proved a paired key (`app.hello` answered with scope `app` and the key's own name). Set only
    /// by [`Client::prove`]; a narrator connection never has it.
    proved: bool,
}

impl Client {
    pub fn connect(path: &Path) -> io::Result<Client> {
        let stream = UnixStream::connect(path)?;
        Ok(Client { reader: BufReader::new(stream.try_clone()?), writer: stream, next_id: 1, partial: Vec::new(), pending: VecDeque::new(), proved: false })
    }

    /// Connect and attach as a read-only client: ask the narrator socket for its token, then say hello with it.
    pub fn attach(path: &Path, version: &str) -> Result<Client, Error> {
        Client::attach_hello(path, version, Duration::from_secs(10)).map(|(c, _)| c)
    }

    /// [`Client::attach`] with its own timeout for every read and write, which also returns what the daemon answered to
    /// `hello` (its pid, its version, and its instance when it names one). Discovery (spec 130 §3) uses it to tell a
    /// daemon that is there from a stale file, and to read a summary, over a connection it closes afterwards.
    pub fn attach_hello(path: &Path, version: &str, timeout: Duration) -> Result<(Client, Value), Error> {
        Client::connect(path).map_err(Error::Io)?.hello_within(version, timeout)
    }

    /// The narrator `auth.issue` and `hello` of [`Client::attach_hello`] on a connection already made, each read and write within
    /// `timeout`. Discovery connects first, so it can tell a socket that refuses a connection from one that answers late.
    pub fn hello_within(self, version: &str, timeout: Duration) -> Result<(Client, Value), Error> {
        let mut c = self;
        c.set_read_timeout(Some(timeout));
        let _ = c.writer.set_write_timeout(Some(timeout));
        let issued = c.raw("auth.issue", json!({ "scope": "narrator" }))?;
        let token = issued["token"].as_str().ok_or_else(|| Error::Protocol("the daemon issued no token".into()))?.to_string();
        if issued["scope"].as_str() != Some("narrator") {
            return Err(Error::Protocol("the daemon issued a token for another scope; refusing it".into()));
        }
        let hello = c.raw("hello", json!({ "protocol_version": PROTOCOL_MAJOR, "binary_version": format!("delphi-app {version}"), "token": token }))?;
        if hello["scope"].as_str() != Some("narrator") {
            return Err(Error::Protocol("attached with a scope other than narrator; closing".into()));
        }
        Ok((c, hello))
    }

    /// Connect to the app socket and read what the daemon sends first: its challenge (spec 120 §3 item 2). A daemon that
    /// closes the connection instead (it does for a minute after five refusals) is `Error::Closed`.
    pub fn knock(path: &Path) -> Result<(Client, Challenge), Error> {
        let mut c = Client::connect(path).map_err(Error::Io)?;
        c.set_read_timeout(Some(Duration::from_secs(10)));
        let first = c.next_notification()?.ok_or_else(|| Error::Protocol("the daemon sent no challenge".into()))?;
        if first["method"].as_str() != Some("app.challenge") {
            return Err(Error::Protocol("the daemon's first word was not a challenge".into()));
        }
        let p = &first["params"];
        if p["protocol_version"].as_u64() != Some(PROTOCOL_MAJOR) {
            return Err(Error::Protocol("the daemon speaks another protocol version; update the app or Delphi".into()));
        }
        let text = |k: &str| p[k].as_str().map(String::from).ok_or_else(|| Error::Protocol("the daemon's challenge is incomplete".into()));
        Ok((c, Challenge { nonce: text("nonce")?, instance: text("instance")? }))
    }

    /// `app.pair` (spec 120 §2 item 5): hand the daemon the ticket a terminal gave this app, and the public half of its key.
    /// Returns the key's short name, which the terminal printed. The ticket is spent whatever the answer.
    pub fn pair(&mut self, ticket: &str, public_key: &str, version: &str) -> Result<String, Error> {
        let r = self.raw("app.pair", json!({ "ticket": ticket, "public_key": public_key, "app_version": version }))?;
        let name = r["name"].as_str().unwrap_or("");
        if !crate::key::is_name(name) {
            return Err(Error::Protocol("the daemon did not name the key".into()));
        }
        Ok(name.to_string())
    }

    /// `app.pair_request` (spec 120 §13.1 item 1): ask the daemon to approve this public key by a code its operator types at a
    /// terminal. The daemon answers with the code to show, the name the key will have and how long the request is good for.
    pub fn pair_request(&mut self, public_key: &str, version: &str) -> Result<PairAsked, Error> {
        let r = self.raw("app.pair_request", json!({ "public_key": public_key, "app_version": version }))?;
        let (code, name) = (r["code"].as_str().unwrap_or(""), r["name"].as_str().unwrap_or(""));
        if !crate::key::is_name(name) || !is_code(code) {
            return Err(Error::Protocol("the daemon did not give a code and a name".into()));
        }
        Ok(PairAsked { code: code.to_string(), name: name.to_string(), expires_in: r["expires_in"].as_u64().unwrap_or(120).min(600) })
    }

    /// `app.hello` (spec 120 §3 item 2): answer the challenge with the key's name and its signature over this connection.
    /// Returns the grants the key holds now and the methods they reach here. There is no token: the session lasts as long as the connection.
    pub fn prove(&mut self, key: &crate::key::AppKey, challenge: &Challenge, socket: &Path, version: &str) -> Result<Hello, Error> {
        let signature = socket.to_str().and_then(|s| crate::key::sign_challenge(key.seed(), &challenge.nonce, &challenge.instance, PROTOCOL_MAJOR, s)).ok_or_else(|| Error::Protocol("what the daemon sent is not a challenge this app signs".into()))?;
        let hello = self.raw("app.hello", json!({ "name": key.name, "signature": signature, "protocol_version": PROTOCOL_MAJOR, "binary_version": format!("delphi-app {version}") }))?;
        if hello["scope"].as_str() != Some("app") || hello["name"].as_str() != Some(key.name.as_str()) {
            return Err(Error::Protocol("attached as something other than this app's key; closing".into()));
        }
        self.proved = true;
        Ok(Hello::of(&hello))
    }

    /// Connect to the app socket and open a session with a paired key: the challenge, then the signature.
    pub fn attach_app(path: &Path, version: &str, key: &crate::key::AppKey) -> Result<(Client, Hello), Error> {
        let (mut c, challenge) = Client::knock(path)?;
        let hello = c.prove(key, &challenge, path, version)?;
        Ok((c, hello))
    }

    pub fn set_read_timeout(&self, t: Option<Duration>) {
        let _ = self.reader.get_ref().set_read_timeout(t);
    }

    /// Whether this connection proved a paired key.
    pub fn proved(&self) -> bool {
        self.proved
    }

    /// One of the methods the app is allowed. A paired-only read (spec 117 §3) or a request (spec 120 §4.2) on a connection
    /// that proved no key is refused here, with nothing written to the socket: the narrator socket is never asked for the
    /// encyclopedia, and never asked to start anything.
    pub fn call(&mut self, method: Method, params: Value) -> Result<Value, Error> {
        if (method.paired_only() || method.asks()) && !self.proved {
            return Err(Error::NotPaired);
        }
        self.raw(method.name(), params)
    }

    fn raw(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let mut line = serde_json::to_vec(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).map_err(|e| Error::Protocol(e.to_string()))?;
        line.push(b'\n');
        self.writer.write_all(&line).map_err(Error::Io)?;
        loop {
            let msg = self.read_message()?;
            if msg.get("id").is_none() || msg["id"].is_null() {
                self.pending.push_back(msg);
                continue;
            }
            if msg["id"].as_u64() != Some(id) {
                continue;
            }
            if let Some(err) = msg.get("error").filter(|e| !e.is_null()) {
                return Err(Error::Rpc { code: err["code"].as_i64().unwrap_or(0), message: err["message"].as_str().unwrap_or("").to_string(), data: err.get("data").cloned().unwrap_or(Value::Null) });
            }
            return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// The next notification. With a read timeout set, `Ok(None)` means nothing arrived in that time.
    pub fn next_notification(&mut self) -> Result<Option<Value>, Error> {
        if let Some(n) = self.pending.pop_front() {
            return Ok(Some(n));
        }
        loop {
            match self.read_message() {
                Ok(msg) if msg.get("id").is_none() || msg["id"].is_null() => return Ok(Some(msg)),
                Ok(_) => continue,
                Err(Error::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    fn read_message(&mut self) -> Result<Value, Error> {
        loop {
            match self.reader.read_until(b'\n', &mut self.partial) {
                Ok(0) => return Err(Error::Closed),
                Ok(_) if self.partial.ends_with(b"\n") => {
                    let line = std::mem::take(&mut self.partial);
                    if line.iter().all(|b| b.is_ascii_whitespace()) {
                        continue;
                    }
                    return serde_json::from_slice(&line).map_err(|_| Error::Protocol("the daemon sent a line that is not JSON".into()));
                }
                // The stream ended in the middle of a line.
                Ok(_) => return Err(Error::Closed),
                Err(e) => {
                    if self.partial.len() > MAX_LINE {
                        return Err(Error::Protocol("the daemon sent a line too long to read".into()));
                    }
                    return Err(Error::Io(e));
                }
            }
        }
    }
}
