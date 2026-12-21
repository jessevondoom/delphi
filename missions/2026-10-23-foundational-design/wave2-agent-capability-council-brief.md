# Deferred Wave 2/3 Agent Capability Plan (Post-Reset Reference)

**Status:** Saved for post-`0.7.6` consideration after wider testing and org-bundle feedback.
**What moved into `0.7.6` (`specs/158`):** `corroboration.rs` wiring in `fact_check.rs`, `fix_hint`s in `checks.rs`, `spec-driven-build` on `writer`, `red-team`/`strategist` turn-budget bumps, and `app/` updates to `tui-design` & `accessibility-audit`.
**Council / Unaudited Agenda Guardrails (must hold in any future Wave 2/3 spec):**
- Never add a caller-controlled `mode` parameter to `check`; keep `scope`/`schema`/`provenance` hard-failing.
- Never grant `verify_source` to `validator` (`specs/040` §7.2 blindness).
- Never grant `red-team` writable `shell-worktree-scoped` without a dedicated `SandboxMode::Required` + escape-canary spec.
- Never batch Red-tier outbound actions or mix trust tiers in Decision cards (`GOVERNANCE.md` §5.4).

---

## Friction-Reduction Design Options (No Capability Loss)

1. **One parameterized `check(kind, target)` daemon tool instead of 10 separate MCP tools:**
   - Avoids tool-schema bloat in agent context and prevents tool-selection confusion.
   - Supports `mode: "advisory" | "enforce"` and skips exploratory/scratch paths (`scratch/**`), firing only on committed/submitted artifacts (`specs/`, `missions/**/comms/**`, `record_research`, `validate_claims`).
2. **Machine-actionable `fix_hint` on every `check` refusal:**
   - Every deterministic refusal returns `{ok: false, rule, line, fix_hint}` so agents fix formatting/pointer/quote errors in 1 turn instead of burning retries guessing why a check failed.
3. **Graduated enforcement (`advisory` first during wider testing):**
   - Run new `check` kinds (`schema`, `mermaid`, `findings`, `scope`, `map`, `brief`, `draft`) in `advisory` mode (logged + shown as non-blocking warnings) for one release cycle before enabling hard blocks, catching false-positive friction before it hits operators.
4. **Zero-new-plumbing `red-team` sandbox:**
   - Reuse `investigator`'s existing `shell-worktree-scoped` (read-only, no-network throwaway copy) for `red-team` (`Ares`) instead of inventing a new sandbox primitive.
5. **Batched Decision cards (no per-item card fatigue):**
   - Group `messenger` outbound sends, `builder` pitfalls, and `validator` ratification into batched cards (reusing `/retro` and existing card surfaces); attach `strategist` tripwires to existing mission timers rather than creating standalone reminder cards.

## Core Wave 2 Proposals for Council Deliberation

- **A. Unified read-only `check(kind, target)` tool for shell-less roles** (`architect`, `strategist`, `writer`, `validator`, `messenger`, `assistant`, `advocate`):
  - Exposes existing CLI checks (`kb`, `tui`, `brief`) + new deterministic checks (`schema`, `mermaid`, `findings`, `scope`, `map`, `draft`, `bench`, `doc-sync`).
- **B. `red-team` throwaway sandbox + `ast_search`:**
  - Grant `red-team` `investigator`'s no-network throwaway sandbox to turn theoretical findings into runnable PoCs (`confidence: high`), and back `ast-code-search` with a lazy tree-sitter/ripgrep symbol index.
- **C. `validator` `verify_source` + origin-clustering metadata, and `scout` `repo_map`/`dep_inventory`:**
  - Close the quote-anchor and syndicated-mirror gaps mechanically before operator ratification.

## Wave 3 (Deferred Until Post-Wider-Testing Signal)

- `routing_stats` telemetry tool for `orchestrator` (`dynamic-model-scaling` closed loop).
- `specs/124` §11 staged Red-tier outbound cards for `messenger`.
- `strategist` tripwire registry, `assistant` commitment-ledger diff, and `advocate` `capture_ux_artifact` for `app/`.
