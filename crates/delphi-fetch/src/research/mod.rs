//! Research for the archives pane (`specs/028` §10): trusted-source lists, web search with a privacy-friendly fallback order, and
//! the allow-checked fetch of a page. Deterministic code only; the job that drives it and the scout's decision call are E3.

pub mod fetch;
pub mod html;
pub mod images;
pub mod search;
pub mod transport;
pub mod trusted;

// Cut (delphi, notes/PROVENANCE.md "Fetch and readers"): `ProviderSettings`, `SearchConfig` and their five tests. They parse the old
// `[search]` table of config.toml and check credentials through the adapter's `credential` module, which did not move; the config is
// rewritten small (plan/INVENTORY.md §7).
