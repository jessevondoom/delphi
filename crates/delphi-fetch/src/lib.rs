//! The guarded fetcher (plan/INVENTORY.md §3.6), moved from the old repository at `dd2107521`:
//!
//! - [`research`]: the adapter's `research/` (trusted lists, fetch by list, page to Markdown, images, search), moved as it is except
//!   for its `[search]` config parser;
//! - [`fact_fetch`], [`fact_sources`], [`operator_sources`], [`fetch_request`]: the engine's guarded fetcher and source lists, moved and
//!   cut where they reached engine modules that did not come;
//! - [`hosts`]: the exact-host helper those files called from the engine's `source_triage`.
//!
//! Every cut is listed in `notes/PROVENANCE.md`, section "Fetch and readers".

pub mod fact_fetch;
pub mod fact_sources;
pub mod fetch_request;
pub mod hosts;
pub mod operator_sources;
pub mod research;
