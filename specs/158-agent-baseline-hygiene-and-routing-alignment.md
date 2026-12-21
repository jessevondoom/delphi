---
id: spec-158
title: "158: Agent Baseline Hygiene, Model Routing Alignment & Manifest Drift Cleanup (Wave 1)"
author: architect
timestamp: "2026-12-21T03:18:00Z"
status: draft
release: "0.7.6"
source_type: internal_generated
confidence: high
source_mission: 2026-10-23-foundational-design
tags: [agents, model-routing, manifests, baseline, 0.7.6]
---

# Spec 158: Agent Baseline Hygiene, Model Routing Alignment & Manifest Drift Cleanup (Wave 1)

> **Release:** `0.7.6`. **Author:** `architect` (Daedalus). **Scope:** Wave 1 baseline reset before wider testing and org bundles.

## 1. Scope & Objectives

Close the verified baseline drift across `agents/*/AGENT.md`, `crates/delphi-engine/src/model_classes.toml`, `skills/CATALOG.md`, `context/model-capabilities.md`, `context/model-selection-evidence.md`, and `$DELPHI_HOME` ratified role manifests so every built-in role routes to its intended model class, holds an accurate write/skill scope, and has no orphaned roster entries before org bundles layer on top.

### Non-Goals
- Adding `red-team` shell/sandbox execution (requires a dedicated `SandboxMode::Required` + escape-canary spec), `kb`/`tui` directory traversal in daemon `check` (requires `pathguard` refactor), `repo_map`, `ast_search`, `routing_stats`, `messenger` §11 outbound cards, or `commitment-ledger-diff` (saved in `missions/2026-10-23-foundational-design/wave2-agent-capability-council-brief.md` for post-reset consideration).

## 2. Requirements

### 2.1 `model_classes.toml` Role Alignment
In `crates/delphi-engine/src/model_classes.toml`:
1. Add explicit entries for the three omitted roles:
   - `[roles.administrator]`: `floor = "steady"`, `preferred = "steady"`.
   - `[roles.advocate]`: `floor = "steady"`, `preferred = "steady"`.
   - `[roles.assistant]`: `floor = "quick"`, `preferred = "quick"`, `plan_following = true`.
2. Fix `[roles.investigator]`: change from `preferred = "quick"` to `floor = "quick"`, `preferred = "steady"`, `plan_following = true` (matching `agents/investigator/AGENT.md` `default_tier: workhorse` while allowing quick triage).
3. Fix `[roles.scout]`: `crates/delphi-engine/src/models.rs` has no `Wide` variant on `Class` (`wide: bool` lives on `Candidate` and `RoleRule` has no `class_preference` field). Add `prefer_wide: bool` (default `false`) to `RoleRule` in `models.rs` / `model_classes.toml` (falling back to `preferred = "steady"` / `floor = "quick"` when no wide-eligible candidate is available), and set `prefer_wide = true` on `[roles.scout]` so `high-context-discovery` routes to wide-context models.
4. Fix `[roles.writer]`: raise `floor = "steady"`, `preferred = "steady"` so prose/documentation synthesis does not ratchet down to `quick`.
5. Fix `[roles.orchestrator]`: set `plan_making = true` for decomposition/Council spans while keeping `preferred = "steady"`.

### 2.2 Manifest & Skill Drift Fixes
1. **`agents/administrator/AGENT.md`:** Replace stale `write: ["missions/**/roadmap.md", "missions/**/councils/**"]` with `write: ["missions/**/admin/**"]` so frontmatter matches §2 item 4 (*"sequencing and roadmaps belong to the strategist; a Council is moderated by the orchestrator"*).
2. **`load-aware-scheduling` reconciliation:** Align `skills/CATALOG.md` §3 and `agents/{orchestrator,builder,investigator}/AGENT.md` (either keep `load-aware-scheduling` in `ON_DEMAND_SKILLS` and remove the false claim in `CATALOG.md`, or add it to the three manifests — keeping pack sizes under `BASE_PACK_CAP`).
3. **`agents/architect/AGENT.md`:** Remove `repo-cartography` (delegated to `scout` per §2.4) and fold `oblique-strategies` trigger guidance into `divergent-options` so `architect` drops from 14 to 12 sharper skills without losing capability.

### 2.3 Context Docs & `$DELPHI_HOME` Orphan Cleanup
1. **`context/model-capabilities.md` & `context/model-selection-evidence.md`:** Remove references to non-existent `skills/*/scripts/*.py|.sh` (`collect_mission_telemetry.py`, `manage_worktree.sh`, `audit_kb_links.py`, `gh_sync.py`), remove the superseded `⬇️ DOWNSCALE` flowchart arrow in §3, and refresh `model-selection-evidence.md` past its `2026-12-01` review date.
2. **Orphaned ratified role manifests (`delphi doctor`):** When `$DELPHI_HOME` contains a ratified role manifest whose `id` no longer exists in the bundled `agents/*/AGENT.md` set (specifically `@integrator`, replaced by `messenger`), `delphi doctor` reports it clearly and `delphi update` / `delphi doctor --fix` offers to archive/remove the orphaned manifest so `delphi_roster` matches the 13 canonical roles.

### 2.4 Pulled-Forward High-Leverage Improvements (Low-Risk, Existing Primitives)
1. **Unify `fact_check.rs::cluster_origins` onto `corroboration.rs::support`:** Reuse `crates/delphi-engine/src/corroboration.rs` (DOI normalization `work`, `same_registrant`, `burst_hours`, `derived` exclusion) inside `fact_check.rs::cluster_origins` so syndicated mirrors cannot inflate corroboration, while keeping `specs/040` §7.2 blindness intact (no `verify_source` on `validator`).
2. **Structured `fix_hint` in `checks.rs::Outcome`:** Enrich `crates/delphi-engine/src/checks.rs` (`Outcome` formatting for existing `TEXT_KINDS`: `dag`, `handoff`, `provenance`, `rules`, `review-md`, `spec`, `brief`) with concise, one-line actionable `fix_hint` strings (no new tool parameters or `mode` flag).
3. **Manifest & skill alignment for `writer`, `red-team`, `strategist`, and `advocate`:**
   - Authorize `spec-driven-build` on `agents/writer/AGENT.md` so `writer` can verify `approved` vs `draft` spec/tracker status before documenting features as working.
   - Raise `max_turn_budget` on `agents/red-team/AGENT.md` (`20 -> 30`) and `agents/strategist/AGENT.md` (`20 -> 28`) so multi-crate reviews do not starve.
   - Update `skills/tui-design/SKILL.md` and `skills/accessibility-audit/SKILL.md` to cover `app/` (`specs/146`) rather than frozen `ui/`/`Ratatui` alone.

## 3. Slices

| Slice | Summary | Est. Lines | Depends On |
| :--- | :--- | :--- | :--- |
| `W1-S1` | `model_classes.toml` + `models.rs` `prefer_wide` role alignment + unit tests for all 13 roles | 80–130 | — |
| `W1-S2` | `AGENT.md` manifest (`administrator`, `architect`, `writer`, `red-team`, `strategist`), `CATALOG.md`, `skills/{tui-design,accessibility-audit}`, & `context/` drift cleanup | 110–170 | — |
| `W1-S3` | `delphi doctor` orphaned ratified role manifest check (`@integrator`) + test | 90–150 | — |
| `W1-S4` | Unify `fact_check.rs::cluster_origins` onto `corroboration.rs::support` + tests | 60–110 | — |
| `W1-S5` | Add one-line `fix_hint` to `checks.rs::Outcome` + unit tests | 60–100 | — |

## 4. Acceptance Criteria & Verification

| Criterion | Test or Check |
| :--- | :--- |
| Every canonical role in `agents/*/AGENT.md` has an explicit `[roles.<id>]` entry in `model_classes.toml` and `scout` sets `prefer_wide = true` | `cargo test -p delphi-engine model_classes` |
| `administrator` manifest `write` scope excludes `roadmap.md`/`councils/**`; `writer` authorizes `spec-driven-build`; `delphi lint` passes | `cargo run -q --locked -p delphi -- lint --repo .` |
| `delphi doctor` detects an orphaned role manifest (e.g. `integrator`) in a temp `$DELPHI_HOME` and reports it | `cargo test -p delphi doctor` |
| `fact_check::cluster_origins` collapses same-DOI / same-registrant / burst mirrors via `corroboration::support` | `cargo test -p delphi-engine fact_check` |
| `checks.rs` `Outcome` includes actionable `fix_hint` on failing `TEXT_KINDS` checks | `cargo test -p delphi-engine checks` |
| All existing workspace tests and clippy pass | `cargo test --workspace --locked && cargo clippy --workspace --all-targets --locked -- -D warnings` |

## 5. Premise Check & Simpler Alternative Considered

### Premise Check
- Verified `crates/delphi-engine/src/model_classes.toml` omits `administrator`, `advocate`, and `assistant`, and routes `investigator` and `scout` to `preferred = "quick"`.
- Verified `agents/administrator/AGENT.md` grants `write: ["missions/**/roadmap.md", "missions/**/councils/**"]` contradicting §2 item 4.
- Verified `delphi_roster` returns `@integrator` alongside `@messenger`, while `agents/integrator/AGENT.md` does not exist in the repository.

### Simpler Alternative Considered
- *Alternative:* Fix only `model_classes.toml` and leave `AGENT.md` / `CATALOG.md` / `delphi doctor` untouched until Wave 2.
- *Why rejected:* Leaving `administrator` with `councils/**` write scope and leaving `@integrator` in live `$DELPHI_HOME` rosters causes immediate confusion during wider testing and org-bundle layering.

### Verification Plan
- Run `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo run -q --locked -p delphi -- lint --repo .` across `W1-S1..W1-S3`.
