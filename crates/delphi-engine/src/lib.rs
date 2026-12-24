#![recursion_limit = "512"]

//! `delphi-engine`: what runs inside the daemon: tools, approvals and the agent loop.

pub mod agent_pool;
pub mod ask_inputs;
pub mod ask_seat;
pub mod app_audit;
pub mod app_cache;
pub mod app_connect;
pub mod agent_registry;
pub mod named_role;
pub mod route_any;
pub mod role_cards;
pub mod route_compare;
pub mod route_examples;
pub mod host_guidance;
pub mod host_install;
pub mod approval;
pub mod shellsafe;
pub mod assign;
pub mod corroboration;
pub mod fact_check;
pub mod fact_fetch;
#[cfg(test)]
mod fetch_inventory_tests;
pub mod finding_record;
pub mod findings;
pub mod library;
pub mod citable_text;
pub mod held_text;
pub mod export;
pub mod library_acquire_run;
pub mod fact_intake;
pub mod fact_judge;
pub mod fact_mode;
pub mod fact_ratify;
pub mod fact_run;
pub mod fact_audit;
pub mod fact_background;
pub mod forge_tools;
pub mod fact_serve;
pub mod page_run;
pub mod fact_span;
pub mod fact_sources;
pub mod fact_store;
pub mod fact_tools;
pub mod scope;
pub mod shared_research;
pub mod refusal;
pub mod seat;
pub mod model_catalog;
pub mod conformance;
pub mod promote;
pub mod session;
pub mod settings_run;
pub mod settings_store;
pub mod skill_index;
pub mod source_summary;
pub mod operator_sources;
pub mod source_triage;
pub mod summary;
pub mod checkpoint;
pub mod changelog;
pub mod teach;
pub mod thread_nudge;
pub mod ctxacct;
pub mod ctxhist;
pub mod loopctl;
pub mod toolreport;
pub mod collaboration;
pub mod artifacts;
pub mod auth_cli;
pub mod boot;
pub mod bridge;
pub mod bundle_cited;
pub mod bundle_eval;
pub mod bundle_events;
pub mod xenia_events;
pub mod bundle_vectors;
pub mod align;
pub mod align_run;
pub mod strategy_trace;
pub mod bundle_load;
pub mod bundle_locators;
pub mod bundle_serve;
pub mod command_trigger;
pub mod host_hooks;
pub mod host_recall;
pub mod help_reading;
pub mod host_rpc;
pub mod host_writer;
pub mod mcp_daemon;
pub mod mcp_detect;
pub mod mcp_host;
#[cfg(test)]
mod mcp_test_peer;
pub mod mcp_check;
pub mod delivery_manifest;
pub mod host_payload;
pub mod mcp_hosts;
pub mod path_trust;
pub mod mcp_packs;
pub mod charter_excerpt;
pub mod mcp_project;
pub mod mcp_roots;
pub mod spec_lookup;
pub mod spec_write;
pub mod transcript;
pub mod history_consent;
pub mod history_manage;
pub mod history_citation;
pub mod history_merge;
pub mod history_pointer;
pub mod history_record;
pub mod history_redact;
pub mod history_report;
pub mod history_view;
pub mod mcp_serve;
pub mod standing;
pub mod mcp_wire;
pub mod org_context;
pub mod core_main;
pub mod council;
pub mod council_decision;
pub mod council_earlier;
pub mod council_next;
pub mod carrier_plan;
pub mod council_panel;
pub mod distill;
pub mod build;
pub mod capabilities;
pub mod connector_run;
pub mod connectors;
pub mod connectors_cli;
pub mod consolidate;
pub mod daemon_notice;
pub mod harness_single;
pub mod job_admission;
#[cfg(test)]
mod single_call_tests;
#[cfg(test)]
mod broker_boundary_tests;
pub mod endpoints_cli;
pub mod engine;
pub mod exec;
pub mod finalize;
pub mod merge_class;
pub mod checks;
pub mod spec_check;
pub mod frontmatter;
pub mod gate_evidence;
pub mod gates;
pub mod emergency;
pub mod emergency_run;
pub mod handling;
pub mod handling_reconcile;
pub mod label;
pub mod handoff;
pub mod hooks;
pub mod hooks_run;
pub mod harness;
pub mod coverage;
pub mod harness_opts;
pub mod native_sandbox;
pub mod note_record;
#[cfg(test)]
mod planner_e6_tests;
pub mod planner_inputs;
#[cfg(test)]
mod planner_inputs_tests;
pub mod planner_parity;
#[cfg(test)]
mod planner_parity_tests;
#[cfg(test)]
mod planner_workflows_tests;
pub mod reader_findings;
#[cfg(test)]
mod reader_findings_tests;
pub mod parity;
pub mod launch_payload;
pub mod plan;
pub mod approval_input;
pub mod approval_gate;
pub mod talk_only;
#[cfg(test)]
mod talk_only_tests;
pub mod turn_retrieval;
#[cfg(test)]
mod note_record_tests;
#[cfg(test)]
mod native_sandbox_run_tests;
pub mod harness_run;
pub(crate) mod json_answer;
#[cfg(test)]
mod investigation_tests;
pub mod inventory;
pub mod learn;
pub mod learn_stats;
pub mod lesson_topics;
pub mod memory_audit;
pub mod embed;
pub mod kb;
pub mod kb_docs;
pub mod kb_eval;
pub mod kb_extract;
pub mod kb_import;
pub mod briefing;
pub mod kbserve;
pub mod retrieval;
pub mod topic_gather;
pub mod topic_seed;
pub mod topic_origin;
pub mod encyclopedia;
pub mod xenia_read;
#[cfg(test)]
mod xenia_scope_tests;
#[cfg(test)]
mod service_gates_tests;
pub mod vecext;
pub mod verify_source;
pub mod mission;
pub mod messenger_route;
pub mod session_messages;
pub mod messenger_mirror;
pub mod grades;
pub mod models;
pub mod calibration;
pub mod models_cli;
pub mod model;
pub mod observe;
pub mod persona;
pub mod policy;
pub mod pool;
pub mod progress;
pub mod prompt_budget;
pub mod quota;
pub mod spend;
#[cfg(unix)]
mod spend_vfs;
pub mod probe;
pub mod provisional;
pub mod provisional_notes;
pub mod decision_model;
pub mod digest;
pub mod digest_review;
pub mod decision_brief;
pub mod decision_run;
pub mod decision_raised;
pub mod raised_index;
pub mod egress;
pub mod evidence_pack;
pub mod host_noted;
pub mod host_research;
pub mod host_capture;
pub mod source_normalise;
pub mod host_labels;
pub mod host_shown;
pub mod private_read;
pub mod authorization;
pub mod authorization_grant;
pub mod authorization_tokens;
pub mod authorization_anchor;
// Spec 092 S2d2b: `run_authorized` is reachable from the engine's granted-run check (`authorization_use`) and from nothing else; the scan
// in `authorization/tests.rs` holds that.
mod authorization_run;
mod authorization_use;
pub mod research_report;
pub mod provisional_run;
pub mod hostmap;
pub mod recovery;
pub mod knowledge_health;
pub mod query_guard;
pub mod research;
pub mod research_asks;
pub mod role_call;
pub mod research_images;
pub mod research_svg;
pub mod research_index;
pub mod research_ingest;
pub mod research_chain;
pub mod research_console;
pub mod research_host;
pub mod research_jobs;
pub mod review_job;
pub mod research_migrate;
pub mod research_observed;
pub(crate) mod own_writes;
pub mod research_record;
pub mod research_plan;
pub mod research_method;
pub mod research_known;
pub mod search_log;
pub mod doi;
pub mod retractions;
pub mod research_empty;
pub mod research_run;
pub mod research_note;
pub mod research_digest;
pub mod research_digest_triage;
pub mod research_pending;
pub mod research_setup;
pub mod route;
/// `specs/138a` §13.3 item 2 (slice D5): who an app turn with no target and no mention answers.
pub mod route_infer;
pub mod customize;
pub mod ratify;
pub mod ratify_commit;
pub mod ratchet;
pub mod retro;
pub mod trace_mine;
pub mod trace_miner;
pub mod service;
pub mod status;
pub mod tier_audit;
pub mod accept_all;
pub mod timers;
pub mod taint;
pub mod tools;
pub mod use_signals;
pub mod workspace;
pub mod worktree;

#[cfg(test)]
pub(crate) mod testkit;

#[cfg(test)]
mod timer_tests;

#[cfg(test)]
mod persona_slot_tests;

#[cfg(test)]
mod ingress_origin_tests;

#[cfg(test)]
mod project_layer_tests;

#[cfg(test)]
mod internal_confirmation_tests;
