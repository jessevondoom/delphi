---
id: spec-148-copilot-cli-first-class-host
title: "148: GitHub Copilot CLI as a First-Class Host"
author: architect
timestamp: "2026-12-09T05:40:00Z"
status: approved
approved_by: operator (2026-12-09)   # "the spec is approved. build the rest"; amended 2026-12-09: "go, approved"
reviewed_by: []
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, hosts, mcp, copilot]
---

# Spec 148: GitHub Copilot CLI as a First-Class Host

**Approved by the operator, 2026-12-09.** The probe results in §4 were recorded before approval; S1 below extends them.

## 1. Scope & Objectives

Copilot CLI is a partial peer of Claude Code today. Spec 110 recorded, on Copilot CLI 1.0.111, that MCP connects (42 tools) and headless `copilot -p` works, but that no Copilot plugin ships in `ecosystem/`, no skills or hooks ship, hook output does not reach the model, role workers are named `delphi-<role>-worker` rather than `delphi:<role>`, and themed the orchestrator's themed `@<alias>` resolution was never live-verified. This spec proposes closing those gaps, each claim backed by a live probe on the current Copilot CLI (1.0.123 at drafting) before it is built.

It builds on [`specs/071`](071-host-plugin-marketplace-and-durable-mcp-enablement.md), [`specs/077`](077-host-mention-routing-and-themed-alias-resolution.md), [`specs/106`](106-compact-packs-and-role-subagents-a-charter-excerpt-a-hash-check-and-a-worker-file-for-every-role.md), [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md) and follows the shape of [`specs/147`](147-antigravity-first-class-host.md).

Objectives:
1. Re-probe Copilot CLI and record results (§4).
2. Ship a generated, drift-tested native plugin under `ecosystem/copilot/delphi/`.
3. Name role workers consistently and document any difference from `delphi:<role>`.
4. Deliver the session brief reliably, with a `session_brief` tool fallback.
5. Verify the orchestrator's `@<alias>` / `@delphi` themed alias routing live.

### 1.1 Non-Goals

- No widening of authority. Host integrations are advice only; no hook emits an approval, allow or override (`GOVERNANCE.md` §5.13, specs 011, 092, 094).
- No change to the Claude Code plugin.
- No Copilot-specific merge, audit or trust path; a Copilot host gets no authority a Claude host lacks.
- No transcript ingest from Copilot sessions in this spec.

## 2. Observed state (2026-12-09)

| Area | Claude Code | Copilot CLI |
| :-- | :-- | :-- |
| Plugin | shipped, `ecosystem/claude-code/` | install command specified only |
| Skills / hooks | 2 skills, 4 hooks | none shipped; probe hooks fired |
| Role workers | `delphi:<role>` | `delphi-<role>-worker` (`agents/*.agent.md`) |
| Session brief | reaches model | hook printed; model did not receive it (1.0.111) |
| the orchestrator's themed `@<alias>` | specified | not live-verified |

Sources: `ecosystem/README.md`, `crates/delphi-engine/src/mcp_hosts.rs`, `docs/reference/host-subagents.md`, spec 110 §8.

## 3. Proposed slices

> **Amended by 062 §3.3.1 (062-A2, approved 2026-12-16).** Section 4 records the documentation check for MCP `roots` and `${PWD}` substitution. The live Copilot probe (062 test 16) is pending; the documentation check alone does not establish runtime behavior.

| Slice | Content |
| :-- | :-- |
| S0 | This spec, reviewed and approved. |
| S1 | Probe: re-run `dev/hosts/copilot.sh`; add modes for plugin manifest layout, agent labelling, hook-output delivery and an the orchestrator's themed `@<alias>` prompt. Record results in §4. |
| S2 | RETIRED (2026-12-09, operator: "we can skip it and alter the spec if probes prove your approach", then "go, approved"). The `s148p` probe showed the Claude Code plugin loads in Copilot 1.0.123 through `--plugin-dir`: MCP connects (48 tools), its hooks fire, `delphi:architect` resolves, its skills load. No separate `ecosystem/copilot/` tree is built. |
| S3 | Copilot hooks file in the export (built). The `delphi:<role>` naming half is retired: the plugin already supplies `delphi:<role>`. |
| S4 | Already built: `delphi mcp --check copilot` and the `copilot plugin install delphi@delphi` hint exist (`mcp_hosts.rs`). The brief fallback chain stays as is. No new code. |
| S5 | Covered by the S1 probes (themed alias works); no further slice. |

Each slice is claimed with `delphi forge claim` and carries `Implements-Spec: specs/148-*.md` once this spec is approved on `main`.

### 3.1 Options considered

| Option | Design | How it would be tested |
| :-- | :-- | :-- |
| A (conventional) | Mirror the Claude plugin layout under `ecosystem/copilot/`. | Drift test against the generator; live `copilot -p` probe. |
| B (removes a constraint) | No shipped plugin: instruction-only export plus the `session_brief` tool, removing the dependence on hooks reaching the model. | `copilot -p` probe that the brief is obtained without a hook. |
| C (named method: probe-first, spec 147 style) | Gate each primitive on a recorded live probe; ship only what passes. | Probe log recorded in §4 before each slice. |

Recommended: C applied to A, with B as the fallback for any primitive that fails its probe.

## 4. Probe results

Operator-run `dev/hosts/copilot.sh` (`DELPHI_PROBE_MODE=final`), Copilot CLI 1.0.123, 2026-12-09, three `copilot -p` calls. Scratch logs are on the operator's machine only.

| Check | Result |
| :-- | :-- |
| MCP connect | yes; client `copilot-cli 1.0.123`; 48 tools listed (spec 110 recorded 42 on 1.0.111) |
| Instruction files reach the model | yes; both canaries (`copilot-instructions.md`, `AGENTS.md`) seen |
| Session brief | the model saw it and called `session_brief` itself, so the instruction-text fallback works; this was not through a hook |
| Hooks (`final` mode) | none fired: that mode ships no hook file (the export writes none); see the second run |
| Call 2, `@architect` | model called `session_brief` and `get_agent`: role routing works |
| Call 3, `delphi-architect-worker` | works; the worker called `get_agent` |
| Progress notifications | not testable without the daemon |
| Plugin manifest layout | not tested (`COPILOT_PLUGIN_DIR_ONLY=true`, no plugin shipped) |

Second run, `DELPHI_PROBE_MODE=s148` (1.0.123, six calls, probe hooks in Copilot's documented camelCase shape in `.github/hooks/`):

| Check | Result |
| :-- | :-- |
| Hooks fire | yes: `sessionStart`, `userPromptSubmitted`, `sessionEnd` |
| Hook output reaches the model | yes: `CANARY-HOOK-sessionStart` and `CANARY-HOOK-userPromptSubmitted` were quoted back. This reverses spec 110's 1.0.111 finding |
| Session brief in call 1 | model reported `no` (the probe hook printed canaries, not a brief); the model fetched it via `session_brief` in later calls |
| Themed alias | works: the orchestrator alias led to `session_brief`, `route`, `get_agent`, `delphi_roster` and the answer the orchestrator role with its themed display name |
| `@delphi` | does NOT route: no Delphi tool called, the model said it is not a Delphi role |
| Namespaced worker `delphi:architect` | accepted and answered as the architect |
| Skills | project skill `delphi-council` loaded and listed |
| `color:` field in an agent file | file loads and the worker answers; rendering not observable headless |

Consequences: hooks are viable on 1.0.123, so S3 may ship a Copilot hook file (probe first with a real `delphi mcp --hook` command, not canaries); the instruction-text and `session_brief` fallback stays as a safety net; a `delphi:<role>` worker name is allowed, so naming can match Claude; the `@delphi` alias needs a fix or an instruction-text clause; the plugin manifest layout and `color:` rendering are still open.

### 4.0 Plugin probe (`s148p`, 2026-12-09)

The Claude Code plugin copied to a scratch directory and loaded with `--plugin-dir`: its MCP server connected (48 tools), its hooks fired (session-start 928 bytes, subagent-start, subagent-stop, prompt, session-end), `delphi:architect` answered, and the `delphi` and `delphi-council` skills loaded. Copilot therefore installs the existing plugin as is. Not shown: the session brief in a scratch folder with no workspace, and the plugin's own `.mcp.json` alone (the probe also passed `--additional-mcp-config`).

> **Amended by 062 §3.3.1 (062-A2, approved 2026-12-16).** It asks for a probe of whether Copilot CLI offers MCP `roots` and substitutes `${PWD}` in a plugin's `.mcp.json`.

| Check | Result |
|---|---|
| Documentation check, Copilot CLI 1.0.127, 2026-12-17 | `env` and `cwd` are documented for local servers; no `${PWD}` substitution and no `roots` are documented; the live probe (062 test 16) has not been run. |

### 4.1 Canonical role colours

Copilot CLI 1.0.114 documentation (`fetch_copilot_cli_documentation`) lists no `color` field for custom agents. It does document a user-level `statusLine.command` setting (in `~/.copilot/settings.json`, not per project) that prints rows and receives session JSON on stdin (cwd, session_id, model, workspace and others, with no active-role field), `footer.showAgent`, and `renderHexColors` (standalone `#RRGGBB` in text renders as a swatch on 24-bit terminals, plain text under `NO_COLOR`). Claude Code's palette mapping is `CLAUDE_COLORS` in `crates/delphi-engine/src/mcp_hosts.rs`.

Candidate designs, each gated on a probe and none approved: (a) a `color:` field in agent files, if Copilot accepts it (probe call 6 showed the file loads and answers; the operator's manual check (2026-12-09, `/agent`) found the agent but no colour, so Copilot ignores `color:`); (b) an opt-in status line command reading the role marker Delphi already writes in the temporary home (`statusline-folder-*.role`), as spec 147 does for `agy`, which needs a user-level setting and so needs operator consent; (c) none: plain Unicode badge lines. **Decision (operator, 2026-12-09): (c).** Copilot renders no agent colour, so no colour work is in scope; (a) and (b) are dropped. Inline ANSI in model prose is excluded (spec 147 §1.1). Manual check for the operator: after `s148`, start `copilot` interactively in the scratch project, run `/agent`, select `delphi-color-architect`, and note whether any colour shows.

## 5. Open questions

1. Is the plugin manifest layout the one spec 071 recorded, or does Copilot need its own?
2. Does a real Delphi hook (not a canary) deliver the brief on the current Copilot CLI? Canary output did (§4).
3. Namespaced worker names are accepted (§4); do we switch from `delphi-<role>-worker`?
4. Why does `@delphi` not route when the themed alias does (§4)?
5. Should `AGENTS.md`'s "`delphi:<role>`" rule gain a Copilot clause, or stay Claude-specific?

## 6. Risks

- Same-user host shells can write audit files; hash chains detect, not prevent (spec 092). A Copilot host needs the same containment as Claude.
- Trust mapping (spec 011) is not bound to Copilot's host identity; this spec adds none and must not imply one.
- Spec 092's operator-authorized tests are Claude-specific; Copilot is out of scope for them here.
