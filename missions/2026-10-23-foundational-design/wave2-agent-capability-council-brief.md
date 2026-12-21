---
id: wave2-agent-capability-council-brief
title: "Deferred Wave 2/3 agent capability plan (proposals only)"
author: architect
timestamp: 2026-12-21T16:00:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-10-23-foundational-design
tags: [agents, deferred, proposals]
---

# Deferred Wave 2/3 Agent Capability Plan (Post-Reset Reference)

**Status:** Proposals only, kept for consideration after `0.7.6`, wider testing and org-bundle feedback. Nothing here is approved.

**Proposed later (removed from `specs/158` in revision 2, after red-team read t_0094):**
- `corroboration.rs` wiring in `fact_check.rs`. Needs allowed before/after verdict changes and a blind-boundary contract (`specs/040` §7.2), with tests.
- `fix_hint`s in `checks.rs`. Needs bounded text owned by the check, no excerpts of the input, pass/fail unchanged, and an optional field for compatibility.
- `spec-driven-build` on `writer` (a skill grant: ratification plus a test that it gives no build or approval authority), the `red-team` and `strategist` turn budgets, `architect` skill trimming, the `tui-design` and `accessibility-audit` coverage of `app/`, orchestrator `plan_making`, the writer floor, and the scout's `prefer_wide`.
- Each is a manifest, skill or policy change, approved by its own spec and merged through `delphi merge`; a release that ships it ratifies it on `delphi update` (`specs/126` §18).

**Guardrails (must hold in any future Wave 2/3 spec):**
- Never add a caller-controlled `mode` parameter to `check`; keep `scope`/`schema`/`provenance` hard-failing.
- Never grant `verify_source` to `validator` (`specs/040` §7.2 blindness).
- Never grant `red-team` writable `shell-worktree-scoped` without a dedicated `SandboxMode::Required` + escape-canary spec.
- Never batch Red-tier outbound actions or mix trust tiers in Decision cards (`GOVERNANCE.md` §5.4).

---

## Friction-reduction design options

1. **One parameterized `check(kind, target)` daemon tool instead of 10 separate MCP tools.** Open, but without a mode parameter.
   - Avoids tool-schema bloat in agent context and tool-selection confusion.
   - **Rejected part:** `mode: "advisory" | "enforce"` breaks the first guardrail.
   - Skipping `scratch/**` and firing only on committed or submitted artifacts stays open.
2. **`fix_hint` on every `check` refusal.** Open, under the contract above.
   - Returns `{ok: false, rule, line, fix_hint}` so a fix takes one turn.
   - `fix_hint` is owned by the check, bounded in length, and never quotes the checked input.
3. **Graduated enforcement.** Partly rejected.
   - **Rejected** for `schema` and `scope`, which stay hard-failing (first guardrail).
   - Open for new kinds that are not hard-failing today (`mermaid`, `findings`, `map`, `brief`, `draft`), staged by release rather than by caller.
4. **Rejected: a "zero-new-plumbing" `red-team` sandbox.** Reusing the investigator's `shell-worktree-scoped` for `red-team` breaks the third guardrail. It needs its own `SandboxMode::Required` and escape-canary spec.
5. **Batched Decision cards.** Partly rejected.
   - **Rejected** for Red-tier outbound `messenger` sends, and for any card mixing trust tiers (fourth guardrail).
   - Open for batching same-tier, non-outbound items (`builder` pitfalls); `strategist` tripwires on existing mission timers.

## Core Wave 2 proposals for Council deliberation

- **A. Unified read-only `check(kind, target)` tool for shell-less roles** (`architect`, `strategist`, `writer`, `validator`, `messenger`, `assistant`, `advocate`). Open.
  - Exposes the existing CLI checks (`kb`, `tui`, `brief`) and new deterministic checks (`schema`, `mermaid`, `findings`, `scope`, `map`, `draft`, `bench`, `doc-sync`).
  - `kb`/`tui` directory traversal needs the `pathguard` refactor first.
- **B. `red-team` sandbox and `ast_search`.**
  - **Rejected** as written: the sandbox grant breaks the third guardrail and goes only through a dedicated `SandboxMode::Required` spec.
  - Open: backing `ast-code-search` with a lazy tree-sitter/ripgrep symbol index.
- **C. Origin-clustering metadata, and `scout` `repo_map`/`dep_inventory`.**
  - **Rejected:** `verify_source` on `validator` (second guardrail).
  - Open: origin clustering under the blind-boundary contract above, and the scout tools.

## Wave 3 (deferred until there is signal from wider testing)

- `routing_stats` telemetry tool for `orchestrator` (`dynamic-model-scaling` closed loop).
- `specs/124` §11 staged Red-tier outbound cards for `messenger`, one card per action (never batched).
- `strategist` tripwire registry, `assistant` commitment-ledger diff, and `advocate` `capture_ux_artifact` for `app/`.
