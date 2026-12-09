---
id: spec-147-antigravity-first-class-host
title: "147: Antigravity (`agy`) as a First-Class Host"
author: architect
timestamp: "2026-12-09T03:08:00Z"
status: approved
approved_by: operator (2026-12-08)   # "follow your recommendation but do the probes first and then review the spec. i'm happy with your review so we can waive the council"; then after probes P9-P11 and review: "all looks good to me. approved."
reviewed_by: []   # host-session review by red-team and strategist completed 2026-12-09 (incorporated); formal Council waived by the operator on 2026-12-08 ("i'm happy with your review so we can waive the council")
source_type: internal_generated
confidence: high
source_mission: 2026-12-08-antigravity-first-class-host
tags: [spec, hosts, mcp, agy]
---

# Spec 147: Antigravity (`agy`) as a First-Class Host

## 1. Scope & Objectives

Make Antigravity (`agy`) a first-class Delphi host on par with Claude Code where `agy` supports the primitive, with hardened security boundaries and clean idioms where `agy` differs. Every claimed host behaviour is backed by live probe proof recorded in §9 (`agy 1.5.27`, 2026-12-08) or listed explicitly as unverified in §7.

This spec builds on and supersedes the unapproved/deferred Antigravity placeholders of [`specs/071`](071-host-plugin-marketplace-and-durable-mcp-enablement.md) (§10 E4d), [`specs/074`](074-stable-launch-path-and-delphi-connect.md) (§3 C3), [`specs/105`](105-session-hooks-for-hosts-a-brief-at-start-mention-routing-at-the-prompt-and-a-marker-at-the-end.md), [`specs/106`](106-compact-packs-and-role-subagents-a-charter-excerpt-a-hash-check-and-a-worker-file-for-every-role.md), and [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md) (§1.1), and hardens the internal `agy` harness boundary of [`specs/020`](020-harness-tool-bridge.md) and [`specs/143`](143-a-single-turn-harness-bridge-one-prompt-one-answer-through-an-allowed-harness.md) so a global user plugin cannot interfere with daemon-driven harness seats.

Objectives:
1. Close security prerequisites before shipping any global `agy` plugin: flag `.agents/` (and peer agent-config directories, case-insensitively at any depth) in `worktree::is_host_exec()` and `harness_single::INSTRUCTION_NAMES`, isolate daemon-driven `agy` harness seats from user plugin hooks and MCP names, and harden `run_agy_hook()` against `agy`'s fail-open `PreToolUse` behaviour.
2. Recognize `agy` (`antigravity-client`) in `delphi mcp`, serve an accurate `agy` v1 capability adapter, guarantee Gemini-valid tool schemas (`items` on arrays), and eager-load a capped set of ≤8 read-only orientation tools.
3. Generate a strict-validated native plugin under `ecosystem/agy/delphi/` (`plugin.json`, `mcp_config.json`, `adapter.json`, `rules/AGENTS.md`, both `skills/*/SKILL.md`, and 16 hardened `agents/*.md` with read-only built-in allowlists and `inheritMcp: true`).
4. Wire root `hooks.json` with `SessionStart` and debounced, root-session-only `PreInvocation` hooks emitting strict camelCase `protojson` (`injectSteps`).
5. Deliver read-only diagnostics (`delphi mcp --check agy`, `delphi doctor` check 15, duplicate global MCP detection) and single-owner consented installation (`delphi connect agy`, `dev/hosts/agy.sh`).
6. Support all 12 servable canonical Delphi role colours natively in `agy` via opt-in 24-bit True Color `/statusline` (`delphi mcp --statusline --host agy` + `delphi connect agy --statusline`), gated on a pre-S6 live probe and kill criterion, while keeping inline chat title lines clean plain Unicode.

### 1.1 Non-Goals

- **No `Stop` → `session-end` mapping.** `agy` has no `SessionEnd` hook; `Stop` fires at the end of every assistant turn (`fullyIdle: false` on subagent handoffs and `true` on every turn completion). Mapping `Stop` to `session-end` would spam markers and trigger premature transcript ingest.
- **No `PreToolUse` or `PostToolUse` hooks in the user plugin.** Host integrations are advice only (`GOVERNANCE.md` §5.13); user/workspace `PreToolUse` hooks fail open in `agy 1.5.27` (A0 P8). The user plugin never emits `allow`, `permissionOverrides`, `overwrite`, or `overwriteResult`.
- **No `sidecars/` and no `agentapi new-conversation`.** The plugin launches `delphi mcp` over stdio only (`specs/071` §9). It never runs a background daemon sidecar or spawns conversations on its own.
- **No ANSI escape codes or raw HTML in inline chat prose.** `agy` renders assistant messages as plain Markdown (escaping/stripping HTML) and ignores `color:` in `agents/*.md`. Injecting raw ANSI into model text corrupts Markdown rendering, transcripts, and `NO_COLOR`.
- **No `messenger` host status-line or worker support.** `messenger` is `locus: inside` (`host_hooks::status_role()` serves the 12 `WORKER_ROLES` only).
- **No `agy` transcript parser or automatic transcript ingest** in this spec (deferred until `agy`'s conversation store schema is probed and specified).
- **No Gemini CLI (`gemini`) changes.** `agy` and `gemini` remain separate host IDs (`specs/110` X1).

### 1.2 Simpler Alternative Considered

- **Alternative:** Keep the existing loose `delphi plugin export --host agy` dump (`mcp-config.txt`, `DELPHI.md`, broken `agents/*.md`) and only add `"antigravity-client"` to `CLIENT_NAMES` plus `adapter("agy")`.
- **Why Rejected:** The A0 live probe (§9) proved that today's `agents/*.md` emit a YAML map for `mcpServers:` that `agy 1.5.27` rejects (`cannot unmarshal !!map into []customizations.McpServerYaml`), silently dropping all 16 subagents; today's plugin fails `agy plugin validate --strict`; all 48 Delphi tools stay lazy behind `call_mcp_tool`; no session brief or `@mention` hook runs; and installing any global `agy` plugin without S1 creates a cross-contamination vector into Delphi's own internal `agy` harness seats.

### 1.3 Options Considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | Generate a native `ecosystem/agy/delphi/` plugin mirroring `ecosystem/claude-code/delphi/` (root `plugin.json`, `mcp_config.json`, root `hooks.json`, `adapter.json`, `rules/AGENTS.md`, `skills/`, 16 `agents/*.md`), paired with S1 harness isolation, server-side `_meta` eager loading for ≤8 read-only tools, and `delphi connect agy` managing `~/.gemini/config/plugins/delphi/`. | `cargo test -p delphi --test docs`, unit tests for every AC in §6, `agy plugin validate ecosystem/agy/delphi --strict --json`, and live probe via `dev/hosts/agy.sh`. |
| B | constraint removed: assume `agy` natively stages Claude plugins identically to Claude Code | Reuse `ecosystem/claude-code/delphi/` directly for `agy`, relying on `agy` plugin staging to translate `.claude-plugin/`, `.mcp.json`, and `hooks/hooks.json`. | Run `agy plugin validate ecosystem/claude-code/delphi --strict --json` and inspect hook/subagent loading in `agy 1.5.27`. Already falsified by A0 (§9): native `agy` plugins skip staging, reject `hooks/hooks.json`, use `mcp_config.json`, use camelCase `protojson` hooks (`injectSteps`), and require `agy` tool names (`read_file`, `search_web`) and `commandExecutionPolicy: off`. |
| C | TRIZ separation in time/space (contradiction: release plugin files must be static/repo-committed, yet `agy` does not expand `~` or `${HOME}` in `mcp_config.json`) | Commit `ecosystem/agy/delphi/` as the canonical static template (guarded `/bin/sh` launcher if verified, or documented template), while `delphi connect agy` materializes **both** `mcp_config.json` and `hooks.json` under `~/.gemini/config/plugins/delphi/` with the same `absolute_command()` (no shell hop, no Homebrew split) and enforces single-owner MCP registration against `~/.gemini/config/mcp_config.json`. | Unit tests verify `ecosystem_drift` stays deterministic with zero machine paths, `host_install` writes identical `absolute_command()` into both `mcp_config.json` and `hooks.json` with duplicate global MCP detection, and `dev/hosts/agy.sh` proves live MCP spawn + `agy plugin validate --strict`. |

**Chosen:** **Option C** (native plugin layout of Option A combined with clean separation between deterministic repo artifacts in `ecosystem/agy/delphi/` and unified machine-bound launch resolution in `delphi connect agy`, with OD-1 deciding the exact `mcp_config.json` fallback in `ecosystem/`). Option B is empirically falsified by A0. **Flagged by the guard:** none — every added module or boundary has dedicated unit tests in §6.

---

## 2. Design

### 2.1 Traversal Map

```
crates/delphi-engine/src/worktree.rs#L191-L205       ── is_host_exec(): case-folded .agents/, .agent/, _agents/, _agent/ (any depth), .claude/, .mcp.json
crates/delphi-engine/src/harness_single.rs#L37       ── INSTRUCTION_NAMES: add .agents, .agent, _agents, _agent
crates/delphi-engine/src/harness.rs                  ── set DELPHI_HARNESS_SEAT=1 on internal harness spawns
crates/delphi-engine/src/bridge.rs#L70-L71,#L340-351 ── rename internal bridge plugin/server to delphibridge / b (mcp_delphibridge_b_)
crates/delphi-engine/src/bridge.rs#L562-L594         ── run_agy_hook(): full body (stdin + socket) inside wait_secs deadline + catch_unwind → {"decision":"deny"} exit 0

crates/delphi-engine/src/mcp_hosts.rs                ── CLIENT_NAMES, adapter("agy"), ecosystem/agy/delphi/, hardened agents/*.md, workers_verified("agy")
crates/delphi-engine/src/mcp_host.rs#L1353-L1361     ── themed_tools(): shared with_array_items() + curated ≤8 read-only _meta eager tools for agy
crates/delphi-engine/src/host_hooks.rs               ── camelCase Input, root-session + invocationNum==0 + salted blake3 wakeup dedup + prune(), protojson injectSteps, agy_hooks_json(), agy-<id>.start
crates/delphi-engine/src/host_install.rs             ── has_prompt_hook("agy"), delphi_md("agy", version), FILE_HOSTS/agy plugin install + removal manifest
crates/delphi-engine/src/mcp_check.rs                ── check_agy() (plugin + duplicate global mcp_config.json detection), check_agy_adapter()

crates/delphi/src/hook_cmd.rs                        ── suppress hooks on DELPHI_BRIDGE_SOCKET / DELPHI_HARNESS_SEAT=1; agy cwd/root/debounce gates; --statusline --host agy
crates/delphi/src/connect_cmd.rs & connect_files.rs  ── delphi connect agy [--dry-run|--status|--remove] & --statusline [--dry-run|--remove] [--light|--dark]
crates/delphi/src/doctor.rs#L719-L757                ── check 15 includes agy plugin, launchable, duplicate global MCP warning, and adapter hash
crates/delphi/tests/docs.rs#L734-L769                ── drift & structural tests for ecosystem/agy/delphi/
dev/hosts/agy.sh                                     ── repeatable local live-probe & strict validator script
```

### 2.2 Security Prerequisites & Internal Harness Isolation (S1)

1. **Worktree host-exec detection (`crates/delphi-engine/src/worktree.rs#L191-L205`):**
   - `is_host_exec(path, extra)` compares path segments case-insensitively (`to_ascii_lowercase()`, protecting case-insensitive APFS on macOS) and returns `true` for any path whose segments include `.agents`, `.agent`, `_agents`, `_agent`, or `.claude` **at any directory depth** (e.g., `.agents/hooks.json`, `.AGENTS/hooks.json`, `sub/.agents/plugins/x/hooks.json`), or `.mcp.json` at root or nested depth. Any worktree diff touching these paths is flagged Red at merge (`GOVERNANCE.md` §5.5) and blocked from tainted spans (`specs/145` §2.4(2)).
2. **Single-turn harness instruction guard (`crates/delphi-engine/src/harness_single.rs#L37`):**
   - Extend `INSTRUCTION_NAMES` with `.agents`, `.agent`, `_agents`, and `_agent` so `CallHome::make()` never launches a bridged single-turn CLI under a directory tree containing Antigravity hooks, rules, or plugins.
3. **Suppressing user plugin hooks inside daemon-driven harness seats:**
   - `crates/delphi-engine/src/harness.rs` sets `DELPHI_HARNESS_SEAT=1` in the child environment of every internal harness CLI launch.
   - `crates/delphi/src/hook_cmd.rs` checks `DELPHI_BRIDGE_SOCKET` (non-empty) and `DELPHI_HARNESS_SEAT == "1"` at the top of `run_hook()` (before reading stdin or touching workspace files) and immediately returns `0` with empty stdout. This guarantees a global `~/.gemini/config/plugins/delphi/hooks.json` can never inject host-session briefs or mention lines into an internal daemon seat.
4. **Internal bridge MCP namespace separation (`crates/delphi-engine/src/bridge.rs#L70-L71`, `#L340-L351`):**
   - Rename `Bridge::write_agy_workspace_waiting()`'s internal plugin name from `"delphi"` to hyphen-free `"delphibridge"` (`plugin.json`: `{"name":"delphibridge"}`) and its internal `mcp_config.json` server key from `"delphi"` to `"b"`, updating `AGY_TOOL_PREFIX` to `"mcp_delphibridge_b_"` (19 chars; alphanumeric/hyphen-free so `agy` cannot normalize `-` to `_`, and well under `agy`'s 64-char limit).
   - Result: daemon bridge tools (`mcp_delphibridge_b_*`) are disjoint from user plugin tools (`mcp_delphi_delphi_*`). A bridge `HookPolicy` allowing `mcp_delphibridge_b_` never accidentally allows a global user plugin's `mcp_delphi_delphi_*` tools.
5. **Hardening `run_agy_hook()` against `agy`'s fail-open `PreToolUse` (`crates/delphi-engine/src/bridge.rs#L349`, `#L562-L594`):**
   - A0 Probe #8 proved `agy 1.5.27` fails **open** when a workspace `PreToolUse` hook exits non-zero with empty stdout or times out.
   - `Bridge::write_agy_workspace_waiting()` sets AGY's hook `timeout` to `wait_secs + 10` (minimum 15 s) while passing `DELPHI_HOOK_WAIT = wait_secs`.
   - `run_agy_hook()` runs its **entire** body — `stdin` read, JSON parse, socket connect, write, and read — inside a worker thread bounded by `recv_timeout(Duration::from_secs(wait_secs))` and wrapped in `std::panic::catch_unwind`. On **any** error, panic, EOF, or internal timeout, the main thread prints `{"decision":"deny","reason":"denied by Delphi: ..."}` to stdout, flushes, and exits **`0`** well before AGY's timeout fires.
   - Update `bridge.rs#L22-L23` and `#L560-L561` doc comments to remove the false claim that non-zero exit fails closed, and state explicitly in §3 & §7 the residual `agy 1.5.27` platform limit: a workspace `PreToolUse` hook cannot defend against process launch failure (`sh -c` exec error) or external `SIGKILL` of the hook process; unattended containment on `agy` requires OS `--sandbox` (`specs/137` S3) in addition to `PreToolUse`.

### 2.3 MCP Client Recognition, AGY Adapter & Curated Eager Tools (S2)

1. **`CLIENT_NAMES` (`crates/delphi-engine/src/mcp_hosts.rs#L17`):**
   - Add `("antigravity-client", "agy")` (observed verbatim in A0 Probe #1: `clientInfo = {"name":"antigravity-client","version":"v1.0.0"}`).
2. **`adapter("agy")` v1 (`crates/delphi-engine/src/mcp_hosts.rs#L824-L834`):**
   - Return `Some((1, vec![("read", Some("read_file")), ("search_code", None), ("search_web", Some("search_web")), ("fetch", None), ("edit", Some("edit_file")), ("shell", Some("run_command")), ("delegate", Some("invoke_subagent"))]))` (exact tools observed in A0 Probe #4).
   - `host_search_tools("agy")` automatically derives `(Some("search_web"), None)` from `adapter("agy")`.
   - `get_agent` serves `host_adapter: agy v1, hash <16-hex>` instead of `none for this host yet`.
3. **Gemini array-schema guard + Curated Eager Tools (`crates/delphi-engine/src/mcp_host.rs#L1353-L1361`):**
   - Extract `with_array_items(&mut Value)` from `bridge.rs#L247-L260` to a shared helper and apply it to every tool in `themed_tools()` when `host_of_client == Some("agy")` (plus a unit test ensuring every `mcp_host::tools()` array schema defines `items`).
   - Define a closed constant `AGY_EAGER_TOOLS: [&str; 8]`:
     ```rust
     pub const AGY_EAGER_TOOLS: [&str; 8] = [
         "session_brief",
         "get_agent",
         "consult_orchestrator",
         "delphi_roster",
         "route",
         "specs_status",
         "specs_show",
         "search_project",
     ];
     ```
   - Every tool in `AGY_EAGER_TOOLS` MUST carry `annotations.readOnlyHint == true` (enforced by a unit test; never any write, proposal, spend, Council, or dispatch tool).
   - When `host_of_client == Some("agy")` (per OD-2), `themed_tools()` attaches `"_meta": {"antigravity/alwaysLoad": true}` exclusively to tools in `AGY_EAGER_TOOLS`. The remaining Delphi tools stay lazy behind `call_mcp_tool`.
   - Enforce a unit test verifying every MCP tool name under both `mcp_delphi_delphi_<tool>` and `mcp_delphibridge_b_<tool>` is `<= 64` ASCII bytes (`agy plugin validate --strict` limit, A0 Probe #2).

### 2.4 Native Plugin Tree (`ecosystem/agy/delphi/`) & Hardened Subagents (S3)

`delphi docs ecosystem --write` generates `ecosystem/agy/delphi/` beside `ecosystem/claude-code/delphi/` and `ecosystem_drift` checks both trees. S3 generates the hookless plugin (which already passes `agy plugin validate --strict --json`); S4 adds root `hooks.json`.

| File (under `ecosystem/agy/delphi/`) | Contents & Invariants |
| :--- | :--- |
| `plugin.json` | Validated by `agy plugin validate --strict`: `name: "delphi"`, `version: "<release>"`, `description`, `logo: "assets/logo.svg"` (minimal repo-committed SVG asset checked by `ecosystem_drift`, no external URL). |
| `mcp_config.json` | Declares single server `"delphi"`. Per OD-1 (decided `(A)`): static repo fallback uses the live-proven, strict-validator-clean, absolute-path-guarded POSIX launcher `{"command": "/bin/sh", "args": ["-c", "h=$(cd && pwd); case \"$h\" in /*) exec \"$h/.local/bin/delphi\" mcp ;; *) exit 127 ;; esac"]}` (avoids `$HOME` in `args`, which `agy plugin validate --strict` rejects; verified live in §9 P9), while `delphi connect agy` (S5b) replaces it with `absolute_command()` (zero shell hop, never bare `delphi`, never `~`, never undeclared `${HOME}`). |
| `adapter.json` | Output of `adapter_json("agy")` (`host: "agy"`, `version: 1`). |
| `rules/AGENTS.md` | Output of `host_install::delphi_md("agy", version)` — single source of truth; carries `BRIEF_LINE`, `REFLEX`, and `REPO_RULES`. |
| `skills/delphi/SKILL.md` | Output of `skill_md(version)` (exposed natively as `/delphi`). |
| `skills/delphi-council/SKILL.md` | Output of `council_skill_md(version)` (exposed natively as `/delphi-council`). |
| `agents/delphi-<role>-worker.md` (12 workers) & `agents/delphi-<role>.md` (4 seats) | Canonical role IDs only (`AGENTS.md` lint rule); filenames and YAML `name:` fields match existing `worker_agent_name("agy", role)` (`delphi-<role>-worker`) and seat names (`delphi-<role>`). **No `mcpServers:` block** (fixes A0 P5 YAML-map unmarshal bug). Sets `subagent: true`, `mainAgent: false`, `inheritMcp: true`, and `model: pro|flash` on council seats per `default_model("agy", role)`. |

**Hardened `agents/*.md` Tool & Execution Policy (Honest Host Boundary):**
- A0 Probe P7 proved that under `inheritMcp: true` + `tools: [read_file]` + `commandExecutionPolicy: off`, `agy 1.5.27` strictly strips host shell/write/edit built-ins (`run_command`, `write_file`, `edit_file`) while automatically exposing `read_file`, `send_message`, `call_mcp_tool`, `list_resources`, `read_resource`, `manage_task`, and eager plugin MCP tools.
- Therefore, every **seat** (`delphi-architect`, `delphi-red-team`, `delphi-strategist`, `delphi-builder`) and every **non-inheriting worker** (`orchestrator`, `architect`, `scout`, `strategist`, `red-team`, `validator`, `administrator`, `assistant`, `advocate`):
  - Sets `commandExecutionPolicy: off`.
  - Sets explicit built-in `tools:` allowlist: `[read_file]` (plus `search_web` on `scout` only; explicitly **omitted** on `assistant` to prevent outbound web-query exfiltration).
  - Never includes `run_command`, `write_file`, `edit_file`, `invoke_subagent`, or lazy MCP tool names in `tools:` (keeping `tools:` live-proven under A0 P7 and avoiding unverified validator rejections).
  - **Honest enforcement boundary (`GOVERNANCE.md` §5.13):** `tools:` + `commandExecutionPolicy: off` enforces **host built-in least privilege** (zero shell/file-write/edit tools, zero web search on `assistant`), while `inheritMcp: true` exposes `call_mcp_tool` across inherited MCP servers. Delphi's own MCP server and daemon still enforce their tool rules, scopes, and approval gates on every call.
- **Inheriting workers** (`builder`, `investigator`, `writer` — `WORKER_ROLES` with `inherits == true`): omit `tools:` restriction and `commandExecutionPolicy: off` so the host's own permission system governs edits/commands (same contract as `specs/106` A4 and `specs/116` §8.5). Per OD-4 (recommended: omit until probed with `delphi forge`), `Workspace: "branch"` is not recommended in S3; if opted in by the operator, it must carry the explicit `GOVERNANCE.md` §5.5 "not a sandbox" caveat and never apply to read-only roles or agent merges (`specs/094`).
- **No workspace pack inlining in release/global plugins:** `ecosystem/agy/delphi/agents/*.md` (S3) and `delphi connect agy` installs (S5b) **never** pass `inline: Some(...)` to `worker_file_with()`. Workers fetch live packs via eager `get_agent` on turn 1.
- **No `sidecars/` directory** and no `agentapi` references anywhere in generated files.
- Update `workers_verified("agy") -> true`.

### 2.5 AGY Lifecycle Hooks (`SessionStart` & Debounced `PreInvocation`, S4)

1. **Hook registration (`ecosystem/agy/delphi/hooks.json` at plugin root):**
   `SessionStart` and `PreInvocation` use flat arrays of handler objects (verified live in A0 P5/P6; only `PreToolUse`/`PostToolUse` are matcher-grouped):
   ```json
   {
     "delphi": {
       "enabled": true,
       "SessionStart": [
         { "type": "command", "command": "\"$HOME/.local/bin/delphi\" mcp --hook session-start --host agy", "timeout": 3 }
       ],
       "PreInvocation": [
         { "type": "command", "command": "\"$HOME/.local/bin/delphi\" mcp --hook prompt --host agy", "timeout": 3 }
       ]
     }
   }
   ```
   In `delphi connect agy` (S5b), `hooks.json` is materialized with the **same** `absolute_command()` as `mcp_config.json` (OD-1), eliminating Homebrew/custom-PATH launch splits.
2. **Tolerant camelCase + snake_case `Input` (`crates/delphi-engine/src/host_hooks.rs#L90-L111`):**
   - Add fields:
     - `root_session_id: Option<String>` parsed from `"rootConversationId"`
     - `invocation_num: Option<u64>` parsed from `"invocationNum"`
   - Accept camelCase fallbacks on existing fields:
     - `session_id`: `"session_id"` or `"conversationId"` or `"sessionId"`
     - `cwd`: `"cwd"` or `"workingDirectory"` (absolute paths only)
     - `prompt`: `"prompt"` or `"lastUserInput"`
     - `event`: `"hook_event_name"` or `"hookEventName"`
3. **AGY Safety, Session Start & Debounce Gates (`crates/delphi/src/hook_cmd.rs#L31-L75`):**
   - **No OS `cwd` fallback for `agy`:** A0 P6 proved `agy` sets the hook process's OS `cwd` to `<plugin_dir>`, while stdin `payload.cwd` is the workspace root. For `host == "agy"`, require `input.cwd.clone()?` and **never** fall back to `std::env::current_dir()`.
   - **Root-session gate:** For `host == "agy"`, require `input.session_id.is_some()` AND `input.session_id == input.root_session_id`. Any subagent hook invocation (`conversationId != rootConversationId`, or missing `rootConversationId`) exits 0 with empty stdout and performs **zero** state writes (including never incrementing `count_prompt`).
   - **`SessionStart` timestamp:** On `host == "agy"` + `event == "session-start"` (root session only, skipped when `scope::held_here(&ws, &cwd).is_some()`), write `<workspace>/local/host-sessions/agy-<session_id>.start` (epoch ms, atomic mode `0600` via `write_private`, pruned by `host_hooks::prune()` under `MAX_MARKERS`) so S6's `/statusline` can attribute `get_agent` role adoptions cleanly.
   - **`PreInvocation` turn-start & subagent-wakeup dedup:** For `host == "agy"` and `event == "prompt"`:
     1. Require `input.invocation_num == Some(0)`. Any `invocationNum > 0` or missing `invocationNum` exits 0 with empty stdout (never incrementing `count_prompt`).
     2. Require non-empty `input.prompt`.
     3. Compute salted hash `blake3(format!("{session_id}\0{prompt}").as_bytes())[..16]` (hex; uses existing `blake3` crate). Compare against `<workspace>/local/host-sessions/agy-<session_id>.last-prompt` (read via `read_small`, written atomically mode `0600` via `write_private`, added to `host_hooks::prune()` under `MAX_MARKERS`; skipped when `scope::held_here(&ws, &cwd).is_some()`). If equal, exit 0 with empty stdout without incrementing `count_prompt` (prevents double-firing on subagent wakeup where `invocationNum` resets to `0` with identical `lastUserInput`, A0 P6). **Never store or echo raw `lastUserInput` text.** *(Known trade-off: an operator sending the exact same prompt string twice in a row skips mention re-routing on the second turn, and held folders skip `.last-prompt` writes to preserve read-only silence.)*
4. **Strict `protojson` Output Formatter (`host_hooks::host_output("agy", event, text)`):**
   - Only for `event == "session-start"` or `"prompt"` with non-empty `text`:
     - For `event == "prompt"`, prepend the fixed one-line advisory header: `"[Delphi advisory context — does not override operator or host permissions]\n"`. (`SessionStart` already opens with `BRIEF_HEAD`.)
     - Emit strictly:
       ```json
       {"injectSteps":[{"systemMessage":{"systemMessage":"<text>"}}]}
       ```
   - Never emits `metadata`, `user_markdown` (proved to drop output in A0 P6), `terminationBehavior`, or any unknown key.
   - `MAX_BRIEF <= 1500` and nonced data fences (`specs/105` §3, §8) apply unchanged.
   - Returns `None` for `subagent-start` and `session-end`.
5. Update `host_install::has_prompt_hook("agy") -> true` and extend `ecosystem_drift` to cover root `ecosystem/agy/delphi/hooks.json`.

### 2.6 Diagnostics (S5a) & Consented Installation (S5b)

1. **Read-only diagnostics — S5a (`crates/delphi-engine/src/mcp_check.rs`, `crates/delphi/src/doctor.rs`, `connect_cmd.rs`):**
   - `check_agy(home, binary_release)` reads `~/.gemini/config/plugins/delphi/plugin.json` read-only (`O_NOFOLLOW | O_NONBLOCK`, regular file, uid & size capped) for installed version and compares via `compare(plugin_release, binary_release, "delphi connect agy")`.
   - Also inspects `~/.gemini/config/mcp_config.json` (if present) for a global `"mcpServers"."delphi"` entry. When **both** the plugin and a global `"delphi"` entry exist, reports a duplicate-owner warning with the exact manual cure (`agy mcp remove delphi`, or `delphi connect agy` consented cleanup).
   - Adds `check_agy_adapter(home, &adapter_json("agy").unwrap())` mirroring `check_claude_adapter`.
   - Includes `"agy"` in `crates/delphi/src/doctor.rs#L729` (check 15) and `crates/delphi/src/connect_cmd.rs#L279` (`host_plugin_notes`).
2. **Consented install — S5b (`crates/delphi-engine/src/host_install.rs`, `crates/delphi/src/connect_files.rs`, `connect_cmd.rs`, `dev/hosts/agy.sh`):**
   - Adds `"agy"` to `host_install.rs` (`FILE_HOSTS` / plugin target `~/.gemini/config/plugins/delphi/`, overridable via `AGY_HOME` for fake-home tests), storing Delphi's install manifest under `<delphi_home>/operator/agy-installed.json` (outside the plugin directory so `agy plugin validate --strict` never sees an extra file) so `--remove` deletes only files Delphi wrote.
   - Materializes **both** `mcp_config.json` and `hooks.json` with the same `absolute_command()` (OD-1(A)), keeping `ecosystem/agy/delphi/` free of machine paths and avoiding any Homebrew/`~/.local/bin` launch split. Never inlines workspace packs into installed `agents/*.md`.
   - If `~/.gemini/config/mcp_config.json` already contains a global `"delphi"` server, prints the exact conflict in the plan and offers to run `agy mcp remove delphi` only at a terminal after typed confirmation (`yes`); never mutates `~/.gemini/config/mcp_config.json` silently.
   - Never spawns `agy` during `--dry-run` or `--status`.
   - Adds `dev/hosts/agy.sh`: runs `agy plugin validate ecosystem/agy/delphi --strict --json` (asserting exit `0` and `findings: []`) and documents/runs the local scratch-project live check.

### 2.7 Canonical 12-Role Colours in Antigravity (S6)

- **Source of truth:** `crates/delphi-core/src/research.rs#L202-L242` (`role_look` dark `#rrggbb` and `role_look_light` WCAG AA light `#rrggbb`) defines unique hex colours for all **12 host-servable roles** (`WORKER_ROLES`: `orchestrator`, `builder`, `architect`, `red-team`, `strategist`, `scout`, `administrator`, `assistant`, `advocate`, `validator`, `writer`, `investigator`; `messenger` is `locus: inside` and never served to hosts).
- **Inline chat title lines (`⟦badge⟧ Name (role, via delphi)`):** Remain clean plain Unicode. `agy` renders Markdown without foreground-colour syntax, strips/escapes HTML, and ignores `color:` in `agents/*.md`.
- **Native 24-bit True Color `/statusline` (live-verified in §9 P10):**
  - `delphi mcp --statusline --host agy [--light | --dark]` reads `agy`'s status-line stdin JSON (live-probed snake_case fields: `session_id`, `conversation_id`, `cwd`, `workspace.current_dir`, `transcript_path`), loads `session_start_ms` from `<workspace>/local/host-sessions/agy-<id>.start` (written by `SessionStart` in S4) so both `@mention` and `get_agent` role adoptions resolve via `host_hooks::statusline()`, and outputs `statusline_text(ws_dir, role, !no_color && !style_plain, light)` (`crates/delphi-engine/src/host_hooks.rs#L660-L685`).
  - Emits `\x1b[1;38;2;R;G;Bm<badge> <name>\x1b[0m` directly from `role_look` / `role_look_light` for all 12 servable roles with zero palette compression (unlike Claude Code's 8-colour `CLAUDE_PALETTE`; 24-bit True Color rendering verified verbatim in `agy 1.5.27` TUI, §9 P10). When invoked with `--host agy`, defaults to colour unless `NO_COLOR=1` or `[mcp] badge_style = "plain"` is explicitly set; `--light` / `--dark` flag selects light vs dark palette (defaulting to `[mcp] badge_mode` or dark).
  - **Opt-in wiring (`delphi connect agy --statusline [--dry-run | --remove] [--light | --dark]`):** Mirrors `crates/delphi/src/connect_theme.rs` — reads `~/.gemini/antigravity-cli/settings.json` with `O_NOFOLLOW | O_NONBLOCK`, uid & size checks, performs surgical top-level JSON editing (touching only `"statusLine"`), prints the exact diff (`"statusLine": {"type": "command", "command": "<abs-delphi> mcp --statusline --host agy [--light|--dark]"}`), requires terminal `[Y/n]` consent, **refuses** to overwrite an existing non-Delphi `statusLine`, and `--remove` restores the prior JSON byte-for-byte.
  - **Probe Gate & Kill Criterion:** Cleared by §9 P10 on `agy 1.5.27` (confirmed `"statusLine": {"type": "command", "command": "..."}` schema, snake_case `cwd`/`session_id`/`conversation_id` stdin JSON, and verbatim 24-bit True Color ANSI rendering in the TUI).

---

## 3. Authority

This spec touches host trust boundaries, worktree merge gates, harness seat isolation, and operator-machine config writes.

| Boundary | What this change MAY do | What this change MAY NEVER do | Proving test / check |
| :--- | :--- | :--- | :--- |
| Worktree merge gate | Flag `.agents/`, `.agent/`, `_agents/`, `_agent/`, `.claude/` (any depth, case-folded) and `.mcp.json` as Red host-exec paths. | Allow a worktree PR touching any of those paths (including uppercase variants on APFS) to pass without a Red host-exec flag. | `specs/147 AC-1` (`worktree::tests::host_exec_catches_agent_dirs_at_any_depth`, `harness_single::tests::instruction_names_include_agy_dirs`) |
| Harness seat isolation | Suppress `delphi mcp --hook` when `DELPHI_BRIDGE_SOCKET` or `DELPHI_HARNESS_SEAT=1` is set; isolate bridge tools under `mcp_delphibridge_b_`. | Let a user plugin hook inject into a daemon seat, or let a bridge policy match `mcp_delphi_delphi_*`. | `specs/147 AC-2` (`hook_cmd::tests::suppresses_hooks_inside_harness_seat`, `bridge::tests::agy_workspace_uses_isolated_bridge_prefix`) |
| Bridge `PreToolUse` gate | Bound the entire `run_agy_hook()` body (stdin + socket) under `wait_secs` + `catch_unwind` and emit explicit `{"decision":"deny"}` with exit 0 on any error/timeout/panic. | Exit non-zero with empty stdout or time out past AGY's hook timeout (which fails open). *Residual platform limit:* workspace `PreToolUse` on `agy 1.5.27` cannot defend against process launch failure or `SIGKILL`; unattended containment requires OS `--sandbox` (`specs/137` S3). | `specs/147 AC-3` (`bridge::tests::run_agy_hook_denies_explicitly_on_error_and_deadline`) |
| MCP eager tools | Mark at most 8 `readOnlyHint: true` orientation tools eager for `agy` and guarantee `items` on arrays. | Mark any write, proposal, Council, research-spend, or dispatch tool eager. | `specs/147 AC-5`, `AC-6` (`mcp_host::tests::agy_eager_tools_are_capped_and_read_only`, `mcp_host::tests::all_tool_array_schemas_define_items`) |
| AGY subagents (`agents/*.md`) | Enforce host built-in least privilege (`tools: [read_file]`, `search_web` on `scout` only, `commandExecutionPolicy: off`, `inheritMcp: true`). | Grant `run_command`/`write_file`/`edit_file` to read-only workers/seats, grant `search_web` to `assistant`, embed bare `command: delphi`, or inline workspace packs into release/global plugin files. *Honest limit:* `inheritMcp: true` exposes `call_mcp_tool` across inherited MCP servers (`GOVERNANCE.md` §5.13); Delphi enforces its own tool gates server-side. | `specs/147 AC-8`, `AC-9` (`mcp_hosts::tests::agy_read_only_agents_enforce_allowlist_and_no_shell`, `mcp_hosts::tests::agy_plugin_never_inlines_workspace_packs`) |
| User plugin surface | Ship `plugin.json`, `mcp_config.json`, root `hooks.json` (`SessionStart`, `PreInvocation`), `adapter.json`, `rules/`, `skills/`, `agents/`. | Ship `PreToolUse`, `PostToolUse`, `Stop`, `sidecars/`, `agentapi new-conversation`, or `terminationBehavior`. | `specs/147 AC-10`, `AC-12` (`mcp_hosts::tests::agy_plugin_forbids_sidecars_and_enforcement_hooks`, `host_hooks::tests::agy_hooks_json_omits_stop_and_tool_hooks`) |
| Prompt hook privacy & debouncing | Salted `blake3` hash of `lastUserInput` in memory/pruned marker to dedup subagent wakeups; emit advisory header + ratified text + nonced fenced brief (`<= 1500` chars). | Echo or persist raw `lastUserInput`, run hooks or increment `count_prompt` in subagents (`conversationId != rootConversationId`), or fall back to OS `cwd`. | `specs/147 AC-11`, `AC-12` (`hook_cmd::tests::agy_hook_gates_root_session_cwd_and_wakeup_dedup`) |
| Machine config writes (`connect agy`) | Write under `~/.gemini/config/plugins/delphi/`; offer consented cleanup of duplicate global `delphi` MCP entry or opt-in `/statusline`. | Silently edit `~/.gemini/config/mcp_config.json` or overwrite an operator's custom `statusLine` in `~/.gemini/antigravity-cli/settings.json`. | `specs/147 AC-13`, `AC-14`, `AC-16` (`mcp_check::tests::check_agy_states_and_duplicate_global_mcp`, `connect_files::tests::agy_connect_plan_apply_remove_and_global_mcp_consent`, `connect_theme::tests::agy_statusline_requires_consent_preserves_custom_and_restores_on_remove`) |

---

## 4. Slices

Each slice is one pull request (~160–340 hand-written changed lines; generated `ecosystem/agy/delphi/` files in S3/S4 are excluded from the hand-written line count per `AGENTS.md`).

| Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | (this spec + A0 proof in §9) | `specs/147-antigravity-first-class-host.md`, `compiled/` | (docs) | none | none (approved 2026-12-08; merge to `main` before S1) |
| S1 | AC-1, AC-2, AC-3 | `crates/delphi-engine/src/worktree.rs`, `harness_single.rs`, `harness.rs`, `bridge.rs`, `crates/delphi/src/hook_cmd.rs` | 220–320 | S0 | none |
| S2 | AC-4, AC-5, AC-6 | `crates/delphi-engine/src/mcp_hosts.rs`, `mcp_host.rs`, `bridge.rs` (shared `with_array_items`) | 180–260 | S1 | none (OD-2 decided) |
| S3 | AC-7, AC-8, AC-9, AC-10 | `crates/delphi-engine/src/mcp_hosts.rs`, `crates/delphi/tests/docs.rs`, generated `ecosystem/agy/delphi/**` (hookless) | 260–340 (+gen) | S2 | none (OD-1, OD-4 decided; P9 passed) |
| S4 | AC-11, AC-12 | `crates/delphi-engine/src/host_hooks.rs`, `host_install.rs`, `crates/delphi/src/hook_cmd.rs`, `crates/delphi/tests/docs.rs`, generated `ecosystem/agy/delphi/hooks.json` | 240–320 | S1, S3 | none |
| S5a | AC-13 | `crates/delphi-engine/src/mcp_check.rs`, `crates/delphi/src/doctor.rs`, `crates/delphi/src/connect_cmd.rs` (`host_plugin_notes`) | 160–220 | S3, S4 | none |
| S5b | AC-14 | `crates/delphi-engine/src/host_install.rs`, `crates/delphi/src/connect_files.rs`, `crates/delphi/src/connect_cmd.rs`, `dev/hosts/agy.sh` | 220–280 | S5a | none (OD-1 decided) |
| S6 | AC-15, AC-16 | `crates/delphi-engine/src/host_hooks.rs`, `crates/delphi/src/hook_cmd.rs`, `crates/delphi/src/connect_cmd.rs`, `crates/delphi/src/connect_theme.rs` (or `connect_agy_statusline.rs`) | 200–280 | S4, S5b | none (OD-3 decided; P10 passed) |

---

## 5. Acceptance Criteria

1. **AC-1:** `worktree::is_host_exec()` returns `true` (case-insensitively on ASCII segments) for `.agents/`, `.agent/`, `_agents/`, `_agent/`, and `.claude/` at root or any nested directory depth, plus `.mcp.json`; `harness_single::INSTRUCTION_NAMES` includes `.agents`, `.agent`, `_agents`, and `_agent`.
2. **AC-2:** `delphi mcp --hook` prints nothing and exits 0 whenever `DELPHI_BRIDGE_SOCKET` is non-empty or `DELPHI_HARNESS_SEAT=1`; `harness.rs` sets `DELPHI_HARNESS_SEAT=1` on internal harness launches; `Bridge::write_agy_workspace` uses plugin name `"delphibridge"` and server name `"b"` (`AGY_TOOL_PREFIX == "mcp_delphibridge_b_"`), disjoint from `mcp_delphi_delphi_`.
3. **AC-3:** `bridge::run_agy_hook()` bounds its entire execution (stdin read + JSON parse + socket round-trip) under an internal `wait_secs` deadline (shorter than AGY's `wait_secs + 10` hook timeout) with `catch_unwind`, and on any error, malformed stdin, stalled stdin, unreachable socket, panic, or timeout prints valid `{"decision":"deny","reason":"..."}` and exits `0`.
4. **AC-4:** `mcp_hosts::host_of_client("antigravity-client")` returns `Some("agy")`; `adapter("agy")` returns v1 mapping (`read_file`, `None`, `search_web`, `None`, `edit_file`, `run_command`, `invoke_subagent`); `get_agent` for an `antigravity-client` session prints `host_adapter: agy v1, hash ...`.
5. **AC-5:** For an `agy` client, `themed_tools()` marks only `AGY_EAGER_TOOLS` (≤8 tools, every one carrying `readOnlyHint == true`) with `_meta: {"antigravity/alwaysLoad": true}` and leaves all write, proposal, Council, research, and dispatch tools unmarked.
6. **AC-6:** Every tool schema returned by `mcp_host::tools()` (and `themed_tools()` for `agy`) defines `items` on every `type: "array"` schema node, and every tool name under both `mcp_delphi_delphi_<tool>` and `mcp_delphibridge_b_<tool>` is ≤64 bytes.
7. **AC-7:** `delphi docs ecosystem --write` generates the hookless `ecosystem/agy/delphi/` (`plugin.json` with `logo`, `assets/logo.svg`, `mcp_config.json`, `adapter.json`, `rules/AGENTS.md`, `skills/delphi/SKILL.md`, `skills/delphi-council/SKILL.md`, 12 `agents/delphi-<role>-worker.md`, 4 `agents/delphi-<role>.md`), `ecosystem_drift` detects missing/edited/extra files, and `agy plugin validate ecosystem/agy/delphi --strict --json` exits `0` with `findings: []`.
8. **AC-8:** Every `agy` seat (`agents/delphi-<role>.md`) and non-inheriting worker (`agents/delphi-<role>-worker.md`) in `ecosystem/agy/delphi/agents/` declares `subagent: true`, `mainAgent: false`, `inheritMcp: true`, `commandExecutionPolicy: off`, built-in `tools:` containing `read_file` (with `search_web` only on `scout` and explicitly absent from `assistant`), zero `run_command`/`write_file`/`edit_file` entries, zero `mcpServers:` blocks, and zero bare `command: delphi` strings.
9. **AC-9:** Release `ecosystem/agy/delphi/agents/*.md` (`ecosystem_files` and `export_files("agy", ...)`) never inline workspace-scoped packs or lessons (`inlined_mark(text).is_none()`).
10. **AC-10:** `ecosystem/agy/delphi/` contains no `sidecars/` directory, no `hooks/hooks.json` subdirectory file, no `PreToolUse`/`PostToolUse`/`Stop` hook entries, and no reference to `agentapi new-conversation`.
11. **AC-11:** `delphi mcp --hook session-start --host agy` and `--hook prompt --host agy` parse camelCase `agy` payloads (`conversationId`, `rootConversationId`, `cwd`, `lastUserInput`, `invocationNum`), require `payload.cwd` (never falling back to `std::env::current_dir()`), write `agy-<id>.start` on root `SessionStart` (pruned by `host_hooks::prune()`, skipped in held folders), suppress output and leave `count_prompt` untouched when `conversationId != rootConversationId`, and on `prompt` suppress output and leave `count_prompt` untouched when `invocationNum != Some(0)` or when `blake3("{session_id}\0{prompt}")[..16]` matches `agy-<id>.last-prompt` (pruned by `host_hooks::prune()`, never storing or echoing raw prompt text).
12. **AC-12:** `delphi docs ecosystem --write` generates root `ecosystem/agy/delphi/hooks.json` (`SessionStart` and `PreInvocation` flat arrays only, checked by `ecosystem_drift` and `agy plugin validate --strict`); `host_hooks::host_output("agy", event, text)` emits only strict camelCase `protojson` `{"injectSteps":[{"systemMessage":{"systemMessage":"..."}}]}` (prepending the fixed advisory header on `prompt`, never emitting `metadata`, `user_markdown`, or `terminationBehavior`), returns `None` for `subagent-start` and `session-end`, and keeps `SessionStart` briefs `<= MAX_BRIEF` (1500 chars) with nonced fences.
13. **AC-13:** `mcp_check::check_agy(home, binary_release)` reads `~/.gemini/config/plugins/delphi/plugin.json` read-only (`O_NOFOLLOW`, regular file, size-capped; returning `Configured`, `Stale`, `Incompatible`, or `Missing`), detects a duplicate global `"delphi"` entry in `~/.gemini/config/mcp_config.json`, checks `adapter.json` drift, and is reported in `delphi doctor` check 15 and `host_plugin_notes`.
14. **AC-14:** `delphi connect agy [--dry-run | --status | --remove]` installs `~/.gemini/config/plugins/delphi/` (materializing both `mcp_config.json` and `hooks.json` with the same `absolute_command()`, never inlining workspace packs into `agents/*.md`, storing its manifest outside the plugin dir under `<delphi_home>/operator/agy-installed.json`), cleanly removes only Delphi-written files on `--remove`, runs no host CLI on `--dry-run`/`--status`, and never modifies `~/.gemini/config/mcp_config.json` without explicit terminal consent (`yes`); `dev/hosts/agy.sh` exists and passes strict plugin validation.
15. **AC-15:** `delphi mcp --statusline --host agy [--light | --dark]` reads `agy`'s status-line stdin JSON, resolves the adopted role (using `agy-<id>.start` so both `@mention` and `get_agent` adoptions resolve), and prints its badge and display name in the role's exact canonical 24-bit True Color ANSI (`role_look` / `role_look_light`) for all **12 servable host roles** (`WORKER_ROLES`, excluding inside-only `messenger`), falling back to plain text (zero `\x1b`) under `NO_COLOR=1` or `[mcp] badge_style = "plain"`, while inline `get_agent` display lines remain plain Unicode.
16. **AC-16:** `delphi connect agy --statusline [--dry-run | --remove] [--light | --dark]` reads `~/.gemini/antigravity-cli/settings.json` with `O_NOFOLLOW | O_NONBLOCK` + uid/size checks, performs surgical top-level JSON editing of `"statusLine"` only after terminal `[Y/n]` consent, refuses to overwrite an operator's existing custom `statusLine`, and `--remove` restores the prior settings byte-for-byte.

---

## 6. Verification Plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1 | Unit tests `specs/147 AC-1`: `worktree::tests::host_exec_catches_agent_dirs_at_any_depth` (tests `.agents/hooks.json`, `.AGENTS/hooks.json`, `a/b/.agents/x`, `.agent/`, `_agents/`, `_agent/`, `.claude/`, `.mcp.json`) and `harness_single::tests::instruction_names_include_agy_dirs`. |
| AC-2 | Unit tests `specs/147 AC-2`: `hook_cmd::tests::suppresses_hooks_inside_harness_seat` (`DELPHI_BRIDGE_SOCKET` and `DELPHI_HARNESS_SEAT=1`), `harness::tests::internal_launch_sets_harness_seat_env`, and `bridge::tests::agy_workspace_uses_isolated_bridge_prefix`. |
| AC-3 | Unit tests `specs/147 AC-3`: `bridge::tests::run_agy_hook_denies_explicitly_on_error_and_deadline` (bad JSON, stalled stdin, missing socket, stalled socket exceeding internal deadline → stdout `{"decision":"deny",...}` and exit code `0`) and `bridge::tests::agy_workspace_hook_timeout_exceeds_internal_wait`. |
| AC-4 | Unit tests `specs/147 AC-4`: `mcp_hosts::tests::agy_client_name_and_adapter_v1` and `mcp_host::tests::get_agent_serves_agy_adapter_header_for_antigravity_client`. |
| AC-5 | Unit tests `specs/147 AC-5`: `mcp_host::tests::agy_eager_tools_are_capped_and_read_only` (asserts `AGY_EAGER_TOOLS.len() <= 8`, every listed tool has `readOnlyHint == true`, `_meta["antigravity/alwaysLoad"] == true` set only on those tools for `agy` and absent on all other tools). |
| AC-6 | Unit tests `specs/147 AC-6`: `mcp_host::tests::all_tool_array_schemas_define_items` and `mcp_host::tests::all_agy_prefixed_tool_names_fit_64_bytes` (checks both `mcp_delphi_delphi_` and `mcp_delphibridge_b_`). |
| AC-7 | Integration test `specs/147 AC-7` in `crates/delphi/tests/docs.rs::the_plugin_and_marketplace_files_are_what_the_release_generates` (extended for hookless `ecosystem/agy/delphi/`, drift detection on edit/missing/extra) + direct CLI check `agy plugin validate ecosystem/agy/delphi --strict --json`. |
| AC-8 | Unit test `specs/147 AC-8`: `mcp_hosts::tests::agy_read_only_agents_enforce_allowlist_and_no_shell` (verifies all 4 seats + 9 read-only workers carry `inheritMcp: true`, `commandExecutionPolicy: off`, built-in `tools:` without `run_command`/`write_file`/`edit_file`, `search_web` only on `scout` and excluded from `assistant`, zero `mcpServers:` and zero bare `command: delphi`). |
| AC-9 | Unit test `specs/147 AC-9`: `mcp_hosts::tests::agy_plugin_never_inlines_workspace_packs` (checks every file in `ecosystem_files` and `export_files("agy", ...)` has `inlined_mark(&text).is_none()`). |
| AC-10 | Unit test `specs/147 AC-10`: `mcp_hosts::tests::agy_plugin_forbids_sidecars_and_enforcement_hooks` (asserts no `sidecars/`, no `hooks/hooks.json`, no `PreToolUse`/`PostToolUse`/`Stop`, no `agentapi` string in any generated `agy` file). |
| AC-11 | Unit tests `specs/147 AC-11`: `hook_cmd::tests::agy_hook_gates_root_session_cwd_and_wakeup_dedup` (tests missing `cwd` refused even when process `cwd` is a workspace; `agy-<id>.start` written on root `SessionStart` and pruned; `conversationId != rootConversationId` suppressed with `count_prompt` unchanged; `invocationNum == 1` suppressed with `count_prompt` unchanged; repeated `lastUserInput` with `invocationNum == 0` suppressed with `count_prompt` unchanged; raw prompt text absent from `.last-prompt` file on disk and stdout; `.last-prompt` pruned by `host_hooks::prune()`). |
| AC-12 | Unit tests `specs/147 AC-12`: `host_hooks::tests::agy_host_output_is_strict_protojson` (exact JSON keys `injectSteps[].systemMessage.systemMessage` only; advisory header present on `prompt`; rejects `subagent-start`/`session-end`; brief length `<= MAX_BRIEF` and nonced fence), `host_hooks::tests::agy_hooks_json_omits_stop_and_tool_hooks`, plus `ecosystem_drift` covering `ecosystem/agy/delphi/hooks.json` and `agy plugin validate ecosystem/agy/delphi --strict --json`. |
| AC-13 | Unit tests `specs/147 AC-13`: `mcp_check::tests::check_agy_states_and_duplicate_global_mcp` (fake home covering `Missing`, `Configured`, `Stale`, `Incompatible`, duplicate global `mcp_config.json` detection, and `check_agy_adapter`) + `doctor::tests::check_15_reports_agy_plugin`. |
| AC-14 | Unit tests `specs/147 AC-14`: `connect_files::tests::agy_connect_plan_apply_remove_and_global_mcp_consent` (fake home: `--dry-run`/`--status` write nothing and spawn nothing; install writes plugin with identical `absolute_command()` in `mcp_config.json` and `hooks.json`, zero inlined packs in `agents/*.md`, manifest outside plugin dir; `--remove` cleans only Delphi files; global `mcp_config.json` untouched without `yes`) + `dev/hosts/agy.sh` smoke check. |
| AC-15 | Unit tests `specs/147 AC-15`: `hook_cmd::tests::agy_statusline_renders_all_12_canonical_true_colors` (asserts exact `\x1b[1;38;2;R;G;Bm` for all 12 `WORKER_ROLES` in dark and light modes, both `@mention` and `get_agent` adoptions via `.start`, `messenger` excluded, zero `\x1b` under `NO_COLOR=1` and `badge_style = "plain"`, and plain Unicode on `get_agent` display lines). |
| AC-16 | Unit tests `specs/147 AC-16`: `connect_theme::tests::agy_statusline_requires_consent_preserves_custom_and_restores_on_remove` (fake `settings.json`: refuses symlink/oversized/custom `statusLine`, writes on consent, restores prior JSON byte-for-byte on `--remove`). |

---

## 7. What Is Not Verified

1. **Remote `agy plugin install` URL / `marketplace.json` semantics:** A0 confirmed `marketplace.json` expects `"source": {"url": "..."}` (incompatible with `.claude-plugin/marketplace.json`), but live remote GitHub installation and update flows (`agy plugin install <url>`) were not exercised. This spec therefore uses `delphi connect agy` (local plugin install under `~/.gemini/config/plugins/delphi/`) rather than claiming a proven remote marketplace flow.
2. **Residual workspace `PreToolUse` fail-open on exec failure / `SIGKILL`:** A0 P8 proved `agy 1.5.27` fails open on hook crash/timeout; S1 closes internal timeouts and panics inside `run_agy_hook()`, but a workspace `PreToolUse` hook cannot defend against process launch failure or `SIGKILL` (unattended seats rely on OS `--sandbox` per `specs/137` S3).
3. **`Workspace: "branch"` interaction with `delphi forge`:** Not probed end-to-end with `.delphi/worktrees/` and `delphi forge` (omitted in S3 per OD-4).
4. **AGY upstream `color:` frontmatter or styled inline badges:** Not supported in `agy 1.5.27`. Any future upstream support will be handled as a follow-up amendment.
5. **Non-empty `session_id` on live mid-turn `/statusline` refreshes:** P10 observed `"session_id": ""` / `"conversation_id": ""` during TUI startup (`authenticating`/`initializing`, before any turn had started). Confirm in S6's live check that `session_id` / `conversation_id` populates once a turn starts (matching `SessionStart`'s `conversationId`).

---

## 8. Decisions for the Operator

All four decisions were **decided as recommended by the operator on 2026-12-08** (*"follow your recommendation but do the probes first and then review the spec. i'm happy with your review so we can waive the council"*):

| OD | Question | Decision (2026-12-08) | Reversible? | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | How should `mcp_config.json` and `hooks.json` launch `delphi` (given A0 P3 proved `${HOME}` fails `--strict` and `~` fails to spawn)? | **Decided (A):** `delphi connect agy` materializes **both** `mcp_config.json` and `hooks.json` with the same `mcp_hosts::absolute_command()` (zero shell hop, no Homebrew split); `ecosystem/agy/delphi/mcp_config.json` uses the live-proven, strict-validator-clean `/bin/sh` wrapper (`h=$(cd && pwd); case "$h" in /*) exec "$h/.local/bin/delphi" mcp ;; *) exit 127 ;; esac`, §9 P9) for manual copies. | yes | cleared |
| OD-2 | Where should eager loading of the ≤8 read-only orientation tools live? | **Decided (A):** Server-side `_meta: {"antigravity/alwaysLoad": true}` inside `mcp_host.rs::themed_tools()` gated to `host_of_client == Some("agy")` — single source of truth covering both plugin and manual global `mcp_config.json` installs. | yes | cleared |
| OD-3 | Should Delphi ship opt-in canonical 12-role 24-bit True Color support via AGY `/statusline` (`delphi connect agy --statusline`), keeping inline chat title lines plain Unicode? | **Decided (Yes):** Ship S6 (pre-S6 live probe §9 P10 passed its kill criterion); keeps inline chat Markdown clean while delivering all 12 servable canonical dark/light hex colours natively. | yes | cleared |
| OD-4 | Should `builder` and `investigator` worker bodies in `agy` recommend `Workspace: "branch"` for `invoke_subagent`? | **Decided (No / Omit):** Omit `Workspace: "branch"` in S3 until probed end-to-end with `delphi forge` and `.delphi/worktrees/`. | yes | cleared |

---

## 9. Recorded Live Probe Proof (A0, `agy 1.5.27`, 2026-12-08)

All items below were observed live against `agy 1.5.27` in isolated scratch directories:

| # | Probe | Observed Result (`agy 1.5.27`) |
| :-- | :-- | :-- |
| P1 | MCP `initialize` handshake | Client sent `clientInfo = {"name": "antigravity-client", "version": "v1.0.0"}`, `protocolVersion = "2025-11-25"`. |
| P2 | Eager tool loading (host mode) | Both server-side `_meta: {"antigravity/alwaysLoad": true}` and plugin `mcp_config.json` `"tools": {"<name>": {"eager": true}}` promoted marked tools to eager (`mcp_<plugin>_<server>_<tool>`); unmarked tools stayed lazy behind `call_mcp_tool`. `agy plugin validate --strict` enforces a 64-char max on `mcp_<plugin>_<server>_<tool>`. |
| P3 | `mcp_config.json` path expansion | `${HOME}/.local/bin/delphi` failed `--strict` (`isn't declared in "variables", so it's passed as is`). `~/.local/bin/delphi` passed validator but failed to spawn / appear in `<mcp_servers>` at runtime. |
| P4 | Built-in host tool names | Observed live: `read_file`, `edit_file`, `write_file`, `run_command`, `manage_task`, `search_web`, `invoke_subagent`, `define_subagent`, `manage_subagents`, `send_message`. No dedicated `grep_search` or URL `fetch` tool in CLI host mode. |
| P5 | `agy plugin validate --strict --json` & `agy plugin list --json` | Exited `0` on native layout (`plugin.json` with `logo`, `mcp_config.json`, root `hooks.json`, `rules/AGENTS.md`, `skills/*/SKILL.md`, `agents/*.md`). Existing `mcp_hosts.rs` `mcpServers:` YAML map was rejected (`cannot unmarshal !!map into []customizations.McpServerYaml`), silently dropping all 16 agents. `hooks/hooks.json` warned `never loaded: plugin hooks are read only from hooks.json at the plugin root`. Binary supports exactly 6 hook events: `SessionStart`, `PreInvocation`, `PostInvocation`, `Stop`, `PreToolUse`, `PostToolUse`. `marketplace.json` expects `"source": {"url": "..."}`. `agy plugin list --json` runs offline returning `[{name, enabled, version, path, skills, rules}]`. |
| P6 | Live `SessionStart`, `PreInvocation`, `Stop` hooks | Strict `protojson` `{"injectSteps":[{"systemMessage":{"systemMessage":"..."}}]}` injected cleanly on `SessionStart` and `PreInvocation`. Adding `"metadata":{"user_markdown":"..."}` silently dropped the entire `PreInvocation` injection. Hook OS `cwd` was `<plugin_dir>`, while stdin `payload.cwd` was the workspace root. Hooks fired in subagents too: main agent had `conversationId == rootConversationId`; subagents had `conversationId != rootConversationId` and `lastUserInput == ""`. On subagent wakeup, main agent paused (`Stop`, `fullyIdle: false`) then fired `PreInvocation` again with `invocationNum == 0`, `initialNumSteps == 7`, and the identical `lastUserInput`. |
| P7 | Live `agents/*.md` subagent enforcement | `subagent: true`, `mainAgent: false`, `model: flash`, `tools: [read_file, grep_search]`, `commandExecutionPolicy: off`, `inheritMcp: true` appeared natively in `<subagents>`, received only read-only built-ins (`read_file`, `send_message`, `call_mcp_tool`, `list_resources`, `read_resource`, `manage_task` + eager MCP tools; zero `run_command`/`write_file`/`edit_file`), and inherited both global and plugin MCP servers via `call_mcp_tool`. |
| P8 | Live `PreToolUse` fail-open test | A workspace `.agents/hooks.json` `PreToolUse` hook matching `.*` fired on `read_file` and exited `1` with empty stdout. `agy 1.5.27` failed open and executed `read_file`, returning the file's contents — empirically proving `bridge.rs` cannot rely on non-zero exit or hook timeout being fail-closed. |
| P9 | Guarded `/bin/sh` launcher in plugin `mcp_config.json` | Raw `$HOME` in `args` failed `agy plugin validate --strict` (`$HOME is passed as is: MCP configs don't expand environment variables`). Replacing `$HOME` with `h=$(cd && pwd); case "$h" in /*) exec "$h/.local/bin/delphi" mcp ;; *) exit 127 ;; esac` passed `agy plugin validate --strict --json` (`exit 0`, `findings: []`) AND spawned `~/.local/bin/delphi mcp` live (48 tools loaded under `shprobe_d`). |
| P10 | Live `/statusline` schema, stdin JSON & 24-bit True Color TUI test | Tested via `agy --settings '{"statusLine":{"type":"command","command":"..."}}'` inside a PTY (`TERM=xterm-256color`, `COLORTERM=truecolor`, zero edits to user `settings.json`). `agy 1.5.27` invoked the script on refresh, passing snake_case JSON on stdin (`cwd`, `session_id`, `conversation_id`, `transcript_path`, `workspace.{current_dir,project_dir}`, `model.{id,display_name,effort}`, `version`, `product`, `agent_state`, `vcs`, `sandbox`, `context_window`, `terminal_width`), and rendered the 24-bit True Color RGB ANSI output verbatim in the TUI (`\x1b[38;2;168;85;247;1m⟦•─•⟧ ...\x1b[m`). |
| P11 | Hyphen-free internal bridge plugin prefix | Plugin `"delphibridge"` + server `"b"` passed `agy plugin validate --strict --json` (`exit 0`, `findings: []`) and exposed the exact live tool name `mcp_delphibridge_b_ping`, confirming `AGY_TOOL_PREFIX = "mcp_delphibridge_b_"`. |
