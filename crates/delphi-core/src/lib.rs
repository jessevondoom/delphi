//! `delphi-core`: the daemon's durable foundation (`specs/005` §2.2–§2.3).
//!
//! * [`event`]: the versioned `EventEnvelope` and its validation.
//! * [`redact`]: the deterministic redactor, including the signed-reasoning rules (`[H-003]`).
//! * [`log`]: the single-writer, segmented, fsync-before-act event log.
//! * [`ledger`]: the SQLite usage ledger, always rebuildable from the log (`specs/005` §2.4).
//! * [`budget`]: pre-dispatch reservations and the halt-on-ceiling rule (`specs/003` §3.2).

pub mod app_keys;
pub mod app_refusals;
pub mod artifact;
pub mod ascii_badge;
pub mod budget;
pub mod bundle_trust;
pub mod bundles;
pub mod canonical;
pub mod client;
pub mod daemon_env;
pub mod durable;
pub mod elog;
pub mod event;
pub mod handoff;
pub mod home_path;
pub mod hub;
pub mod knowledge_status;
pub mod ledger;
pub mod lock;
pub mod log;
pub mod messenger;
pub mod pathguard;
pub mod peer;
pub mod presence;
pub mod project_marker;
pub mod project_scope;
pub mod proto;
pub mod provenance;
pub mod provenance_record;
pub mod redact;
pub mod registry_lock;
pub mod research;
pub mod seat;
pub mod secret;
pub mod share_check;
pub mod server;
pub mod sessions;
pub mod settings_narrow;
pub mod source_hosts;
pub mod spawn;
pub mod specdoc;
pub mod starter;
pub mod tempname;
pub mod theme_names;
pub mod time;
pub mod totp;
pub mod usage;
pub mod workspaces;
pub mod xenia_action;
pub mod xenia_admin;
pub mod xenia_admin_card;
pub mod xenia_admin_console;
pub mod xenia_bundle;
#[cfg(any(test, feature = "test-support"))]
pub mod xenia_fixture;
pub mod xenia_help;
pub mod xenia_index;
pub mod xenia_ingress;
pub mod xenia_member;
pub mod xenia_publish;
pub mod xenia_scan;
pub mod xenia_status;
pub mod xenia_store;
pub mod xenia_sync;
#[cfg(any(test, feature = "test-support"))]
pub mod xenia_testkit;
