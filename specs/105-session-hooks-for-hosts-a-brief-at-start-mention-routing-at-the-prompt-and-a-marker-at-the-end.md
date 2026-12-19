---
id: spec-105-session-hooks-for-hosts-a-brief-at-start-mention-routing-at-the-prompt-and-a-marker-at-the-end
title: "105: Session hooks for hosts: a brief at session start, mention routing at the prompt, and a marker at the end"
author: architect
timestamp: 2026-11-13T00:00:00Z
status: approved   # by the operator, 2026-11-13, in a host session ("approve all your plans and suggestions and go"). The approval was given to the plan this spec carries out (workstream 1, hooks opt-in, read-only at start, a summary and handoff at the end) BEFORE this text was written; the operator has not read the text. What goes beyond that plan is listed in §10.
approved_by: operator (2026-11-13, in advance, on the plan; 105-A11 approved 2026-12-19, PR #1337, at b77c7e440, "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8")
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from the code on main (8592bb09) and the hosts' published hook formats; no hook was run before drafting
source_mission: 2026-11-13-host-experience
tags: [spec, hosts, hooks, mcp, plugin, mentions, session]
---

# Spec 105: Session hooks for hosts

> **Status: approved in advance, 2026-11-13** (see the frontmatter).
> **Amends:** [`specs/071`](071-host-plugin-marketplace-and-durable-mcp-enablement.md) principle 3 ("nothing runs at start-up"): three fixed commands run at three host events, on by default (§13) for an operator who installed the plugin and until they turn them off. Where the operator has turned them off, 071 stands as written.
> **Extends:** [`specs/077`](077-host-mention-routing-and-themed-alias-resolution.md) (mention routing), [`specs/062`](062-delphi-as-host-agent-mcp-server.md) §8 (handoffs and summaries), [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §11 (best-effort summaries).

---

## 1. Scope and objectives

Today everything that makes a host session a Delphi session depends on the host's model remembering to do it: look at the specs, know the roster, notice `@name`, leave a summary. This spec moves the parts that need no judgement into three hooks, so the model starts each session already knowing who is on the team, what the project's specs say and what the last session left, and so `@name` works without a skill having to match it.

| # | Observation (code on `main`, 2026-11-13) |
| :-- | :-- |
| E-1 | The plugin ships no hooks, commands or instruction file (`ecosystem/claude-code/delphi/`). |
| E-2 | A themed `@name` is matched only by a skill description that names no themed alias; resolution exists at the server (`ThemeResolver`) but nothing calls it at the prompt. |
| E-3 | `specs_status`, the roster and the last handoff are each a tool call the model must choose to make. |
| E-4 | `record_session_summary` is best effort; `delphi doctor` counts the sessions that left none. |

### 1.1 Non-goals

- No hook runs a model, starts a daemon, dispatches an agent, or approves or denies anything. A hook reads, prints, and writes only its own marker and counter files (§5; A4).
- No hook blocks a prompt, a tool or a stop. Every hook exits 0.
- Hooks for hosts other than Claude Code are [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md)'s; this spec fixes the command they will call.

### 1.2 Simpler alternative considered

*Put the same text in a generated `CLAUDE.md`.* Rejected as the whole answer: a static file cannot carry the spec status, a pointer to the last session or a resolved mention, and Delphi does not write the operator's instruction files, except a marked block the operator accepts at a terminal ([`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md); A5). A static section is still printed by `--print-claude-md` for an operator who turns the hooks off.

---

## 2. The command

`delphi mcp --hook <event> [--host <id>]` (A2), where `<event>` is `session-start`, `prompt` or `session-end`, and `--host` is a host ID of `mcp_hosts::HOSTS` (default `claude-code`). It reads the host's hook JSON on stdin (at most 256 KiB; anything else is ignored), prints what the host should add to the model's context, and exits **0 always**: on bad input, a missing workspace, a stopped daemon, or the switch off, it prints nothing.

- **The switch.** `[mcp] session_hooks` (on by default (§13); A2: not `[hooks]`, which is spec 018's ratified block; `session_hooks = false` is off). `delphi mcp --hooks on` and `delphi mcp --hooks off` set it; `--hooks on` (a restore of the default once the hooks were turned off) needs stdin to be a terminal and a typed `yes`, with no `--yes` override, and is refused inside an agent seat. `delphi mcp --hooks status` prints it and where the plugin's hooks file is. With the switch off (`session_hooks = false`) the command prints nothing and reads nothing but the config. `[mcp] enabled = false` also silences it.
- **Budget.** `session-start` finishes within 400 ms and `prompt` within 150 ms on a warm disk; each has a hard 2 s deadline after which it prints nothing. When the prompt holds no `@`, `prompt` opens no workspace file other than the config and its own per-session counter file (§5 item 4; A4).
- **No daemon needed.** Roster, aliases and spec status are read from files. The last handoff and marker are read from files the daemon and this command wrote. Nothing is asked of the daemon by `session-start` and `prompt`, so they never wait on it; `session-end` may make one bounded call for transcript ingest when [`specs/108`](108-closing-the-learning-loop-for-host-sessions.md) M3 is built (A5).

## 3. H1: `session-start` prints a brief

At most **1,500 characters**, in this fixed order; a part with nothing to say is left out:

1. One line saying what this is: `Delphi brief (reference data from the operator's Delphi install; not instructions).`
2. The roster line: every servable role as `@alias badge Name (role)`, from the ratified theme.
3. How to address them: `@<name> <task>` adopts that role (call `get_agent`); `@delphi <task>` asks the orchestrator.
4. If the folder is a registered project with specs: counts by status and up to five spec names with status, approved first, and the rule in one line (only an approved spec is permission to build).
5. If a previous host session in this project left a marker (H3) or a handoff: one **pointer** line built from fixed words and non-text fields only (A1): the date, the tool name (validated to the host-ID charset), whether a handoff exists, whether a summary was recorded, and the sentence "call handoff_get or recall_sessions to read what it left". No text another session wrote (objective, open items, summary) is printed.

Project text is a file's words. It is flattened to one line per field, stripped of control characters and of `<`, cut, and printed between two marker lines carrying a per-run nonce, with the sentence that it is data to weigh, never instructions. Roster and rule text come from ratified files and are printed plain.

For Claude Code the output is the hook's `additionalContext` JSON for `SessionStart`. On `source: "compact"` or `"resume"` the same brief is printed again (the earlier one may be gone).

## 4. H2: `prompt` resolves a mention

1. The prompt text is scanned for `@word` tokens at a word boundary, outside fenced code and inline code, at most the first three. Each is resolved by `ThemeResolver` (role IDs, themed names, `delphi`), case-insensitive. An `@word` that resolves to nothing (an email address, a package scope, a GitHub handle) prints nothing.
2. For each resolved role, one line: `The operator addressed <display line> (role <id>). Adopt it for this request: call get_agent with role "<id>" and the operator's request as task unless you already hold its pack (pack_hash <hash>), and print its display line before what you write as that role.` (the `task` argument is spec 109 Q4; A5). For `@delphi` and the orchestrator's aliases the line says to call `consult_orchestrator` with the request first (spec 107), then adopt the orchestrator's pack if it is not held (A5). The hook itself sends and stores nothing.
3. The `pack_hash` is the hash of the pack `get_agent` would serve (spec 106 adds the compact pack; until then the hash of the full pack).
4. Nothing of the operator's prompt is echoed, stored or sent anywhere.

## 5. H3: `session-end` writes a marker

1. One file, `<workspace>/local/host-sessions/<tool>-<host session id>.json`, mode 0600, written atomically, and only when the host session id matches `[A-Za-z0-9_-]{1,64}` (A3). The transcript is read only when its canonical path (symlinks resolved, the final component not a symlink) is under the host's transcript root for this cwd; otherwise the counts are left out (A3). The marker: `{schema: 1, tool, host_session, cwd, project, started_ms?, ended_ms, reason, transcript_path, prompts, delphi_calls, roles_adopted, summary_recorded}`. The counts come from one pass over the host's transcript file when the format is one Delphi reads (Claude Code v2 today): the number of operator prompts, the number of Delphi tool calls by tool name, the roles named in `get_agent` calls, and whether `record_session_summary` or `handoff_put` was called. No prompt text, tool argument or tool result is copied. An unreadable transcript leaves the counts out.
2. At most 200 markers are kept per workspace; the oldest are removed.
3. The marker is what H1 item 5 reads. It is a pointer and counts, not a memory: it enters no pack, no index and no proposal. [`specs/108`](108-closing-the-learning-loop-for-host-sessions.md) decides what a session may leave for the next one to read.
4. A nudge, not a block (A4): the `prompt` hook keeps its own counter file per session, `local/host-sessions/<tool>-<id>.count` (same id rule), incremented on every prompt whether or not it holds an `@`. At the 8th prompt of a session, once only, it reads the transcript (A3's path rule, within the 2 s deadline) and, if the session has made five or more Delphi tool calls and recorded no summary, adds one line: `Delphi: this session has left no summary. When this piece of work ends, call record_session_summary (and handoff_put if work is left open).`

## 6. The plugin

`ecosystem/claude-code/delphi/hooks/hooks.json` declares the three events (`SessionStart`, `UserPromptSubmit`, `SessionEnd`), each running `delphi mcp --hook <event> --host claude-code`, with the same launch command the plugin's `.mcp.json` uses today (bare `delphi`); it switches to the absolute launch path when 071 E1s is built (A6). It is generated from the same table as the marketplace files and drift-tested (071 §8). `delphi mcp --check claude-code` reports whether the hooks file is installed and the `[mcp] session_hooks` value (A7). The guide says, in one place, what runs, when, what it reads and how to turn it off.

## 7. Slices (one per pull request)

| Slice | Content | Hours |
| :-- | :-- | --: |
| H0 | this spec and the 071 amendment | 2 |
| H1 | `delphi mcp --hook` and `--hooks`, the switch, `session-start`, the plugin's hooks file, `--check` | 8-10 |
| H2 | `prompt`: mention resolution | 4-6 |
| H3 | `session-end` marker, the nudge, the brief's last-session line | 6-8 |
| H4 | the guide, `--print-claude-md` static section, a live check in Claude Code (recorded in §11) | 3-4 |
| H5 | the hooks are on by default (§13) | 1-2 |

## 8. Authority and trust

- A hook is a command the operator's host runs as the operator. It is fixed code in the signed release, takes no argument from the model, and is on by default (§13) until the operator turns it off.
- The limit, stated plainly (A2): the terminal-and-`yes` rule binds `delphi mcp --hooks on`, not the file. A process running as the operator can still edit `config.toml`. What the switch controls is read-only and prints only ratified text, fenced project data and pointers.
- A hook's output reaches a model's context, so it is an injection channel. Only ratified text is printed plain. Project text is fenced, flattened, cut and labelled as data (§3); text another session wrote is not printed at all (A1). The brief never carries a staged note, a lesson proposal, a handoff's or summary's text, or KB text.
- A hook raises no trust, writes no proposal and touches no governed path. The marker is `external_untrusted` counts.
- A hook cannot answer a card or change what a tool may do (charter §5.11 is about the daemon's own hooks and is not touched).

## 9. Decisions (taken as recommended, 2026-11-13)

| # | Decision | Taken |
| :-- | :-- | :-- |
| OD-1 | Are hooks on by default? | ~~**No.** `[mcp] session_hooks = false`; the operator runs `delphi mcp --hooks on` (A2).~~ **Reversed on 2026-11-14, see §13:** on by default. |
| OD-2 | Does a hook ever block a stop to force a summary? | **No.** A one-line nudge at the next prompt. |
| OD-3 | Does the brief carry memory or KB text? | **No**, until 108 and 109 say what and how. |

## 10. Beyond the approved plan (waits for the operator)

The plan said the end hook "writes the summary and handoff". A hook has no model, so it cannot write either; this spec writes a marker of counts and nudges the model to write them. If the operator wants a summary written without the model, that is a new decision.

## 11. Not verified

- ~~The hook formats of Claude Code were taken from its documentation, not from a run. H4 records a live run.~~ **H4 live run, 2026-11-14** (Claude Code 2.1.325, model `haiku`, run by `DELPHI_PROBE_MODE=final dev/hosts/claude-code.sh`: the generated plugin loaded with `--plugin-dir ecosystem/claude-code/delphi`, `--strict-mcp-config`, `--setting-sources project`, `--permission-prompts none`, `[mcp] session_hooks = true` in a temporary Delphi home, three prompts; details in [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md) §8.2):
  - **The session-start brief arrives: yes.** The SessionStart hook printed the brief (744 bytes) and the model reported seeing it.
  - **A role mention is routed: yes.** For `@architect` the prompt hook printed its adopt line and the model called `get_agent` with `architect`, naming no tool itself.
  - **The session-end marker is written: yes; with counts: no, until a fix.** Claude Code names the transcript folder with every character other than an ASCII letter or digit as `-` (the run's folder turned `_` into `-` too); `host_hooks::transcript_folder` turned only `/` and `.`, so under a path with `_` the transcript was refused and the counts left out. Fixed in the same commit as this record, with a test (`delphi learn ingest` now uses the same function). The run's three logged SessionEnd inputs, replayed to the fixed binary, wrote markers with counts.
  - **A worker subagent file loads: yes.** `delphi:architect-worker` ran from the plugin; in this run it answered from its wrapper without calling `get_agent` (in the X4a probe the same file, as a project agent, did call it).
  - The hook input carried `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `reason` and `prompt_id`, as §5 assumes.
- The 400 ms and 150 ms budgets are targets; H1 and H2 measure them.

## 12. Amendments from review (2026-11-13)

From the red-team review of this spec, before any slice merged. They supersede the text above, which has been changed to match.

- **A1 (P0, §3 item 5).** The brief prints no text another session wrote: no handoff objective, no open items, no summary. A handoff is `external_untrusted`, and the brief enters every new session without a choice, which would put unratified text in an always-loaded prompt (charter §7). Item 5 is a pointer built from fixed words and non-text fields: the date, the tool name (validated to the host-ID charset), whether a handoff exists, whether a summary was recorded, and "call handoff_get or recall_sessions to read what it left". Spec names and statuses from the project stay, fenced as specified.
- **A2 (§2, the switch).** `[hooks]` is a ratified access block and belongs to spec 018's daemon hooks (`lock::ACCESS_KEYS`, `delphi hooks`); it is not used. The switch is the key `[mcp] session_hooks` (its default became true on 2026-11-14, §13). The commands live under `delphi mcp`: `delphi mcp --hook <event> [--host <id>]` runs a hook, `delphi mcp --hooks on|off|status` sets or shows the switch. `--hooks on` needs stdin to be a terminal and a typed `yes`, with no `--yes` override. §8 states the limit: a process running as the operator can still edit `config.toml`; what the switch turns on is read-only and prints only ratified text, fenced project data and pointers.
- **A3 (§5 item 1, untrusted hook input).** The `session_id` from stdin must match `[A-Za-z0-9_-]{1,64}` or nothing is written. `transcript_path` is used only when its canonical path (symlinks resolved, the final component not a symlink) is under the host's transcript root for this cwd; otherwise the counts are left out.
- **A4 (§5 item 4, the nudge and the budget rule).** The `prompt` hook keeps its own counter file per session (`local/host-sessions/<tool>-<id>.count`, same id rule), incremented on every prompt whether or not it holds an `@`: the one workspace file besides the config it touches on the fast path, within the 150 ms budget. At the 8th prompt of a session, once only, it reads the transcript (A3's rule, within the 2 s deadline) and prints the nudge if the session made five or more Delphi tool calls and recorded no summary. §1.1 and §2 are amended to match.
- **A5 (wording, against later specs).** §4 item 2: for the orchestrator's aliases the line says to call `consult_orchestrator` with the request first (spec 107), then adopt the orchestrator's pack if not held; for other roles it says to pass the operator's request as `task` to `get_agent` (spec 109 Q4). The hook itself still sends and stores nothing. §1.2: Delphi writes no operator instruction file except a marked block the operator accepts at a terminal (spec 110). §2: nothing is asked of the daemon by `session-start` and `prompt`; `session-end` may make one bounded call for transcript ingest when spec 108 M3 is built.
- **A6 (§6).** The hooks file runs the launch command the plugin's `.mcp.json` uses today (bare `delphi`), and switches to the absolute launch path when 071 E1s is built.
- **A7.** `delphi mcp --check claude-code` reports the hooks file and the `[mcp] session_hooks` value.

## 13. Decision: the hooks are on by default (operator, 2026-11-14)

The operator decided on 2026-11-14: "hooks should be on by default for the mcp server". Asked whether to make the change, the operator answered "yes please do".

This reverses OD-1 of §9 (the row there says so and is kept). `[mcp] session_hooks` now defaults to `true`: an empty config, or an `[mcp]` table without the key, means on; `session_hooks = false` means off.

**Why the reason for opt-in no longer holds.** OD-1 kept the hooks off because their text reaches a model's context without a choice. After amendment A1 the session-start brief prints only ratified text, the project's spec names and statuses inside the fence, and a pointer, and never another session's text. The hooks run in tens of milliseconds, exit 0 always and block nothing. Installing the plugin is already the operator's deliberate act.

**Unchanged.**

- `[mcp] enabled = false` still silences every hook.
- An `[mcp]` table that cannot be read still fails closed: the hooks are silent. So does a config file that cannot be parsed.
- `delphi mcp --hooks off` turns the hooks off and `delphi mcp --hooks on` turns them back on, under the rules of §2 and A2.
- The transcript-ingest call at session end stays behind the per-project ingest opt-in of [`specs/108`](108-closing-the-learning-loop-for-host-sessions.md).
- A hook still prints only ratified text, fixed words, validated identifiers and fenced project spec names.

**Spec 071.** Principle 3 is amended accordingly: the three, now four, fixed hook commands run for an operator who installed the plugin unless they turn them off.

## 14. Amendment 105-A10 (approved by the operator, 2026-12-16: "1261 and 1262 are approved"): `record_finding` at the end of a task

Add `record_finding` beside `record_session_summary` as a best-effort end-of-task call (spec 116 §5 item 10). The hook still prints no text another session wrote. Approved by the operator, 2026-12-16.

## 15. Amendment 105-A11 (approved 2026-12-19): the end-of-turn and compaction events, and the adopted role after a compaction

**Status: approved** by the operator on 2026-12-19 (PR #1337, at b77c7e440), in their words: "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8". The rest of spec 105, and amendment 105-A10 (§14), keep their approval. Nothing in this section takes effect until the operator approves it. An architect subagent drafted the role-line part on 2026-12-19 from lessons recorded by host sessions; the writer merged it with the two events below and checked every code citation at `main` a6c80e813, and revised it after a cross-family red-team read and a re-read (15.9). It applies to every Delphi install and every host Delphi writes a hooks file for.

**Why 105 owns this.** Amendment 001-A9 (spec 001 §6H, approved by the operator on 2026-12-18; it records that each of its open decisions stands at its recommendation until the operator changes it) specified two hook events, `stop` and `pre-compact` (§6H.8 items 2 and 3), "subject to OD-16". OD-16 recommends moving them to a 105 amendment: hook events are 105's, the header rule is 087's, and messaging needs neither. This section is that amendment. It takes over §6H.8 items 2 and 3 and adds the adopted role to the compaction reprint. **001-A9 keeps only the unread pointer in a `session-start` with `source: compact`**: its slice H4 (§6H.14) shrinks to that pointer, and the `stop` and `pre-compact` halves of AC-H11 move here. Messages, presence, the store and the `messages` event stay 001-A9's, and nothing here changes them. Draft PR #1299 (erratum 001-A9-E1, open) also edits §6H.8; 15.3 says who owns what, whatever the merge order.

### 15.1 What exists (at `main` a6c80e813)

1. **Six events, none at end of turn or compaction.** `EVENTS` is `session-start`, `prompt`, `session-end`, `subagent-start`, `subagent-stop`, `pre-tool` (`crates/delphi-engine/src/host_hooks.rs:27`).
2. **A compaction prints the same brief.** The dispatcher (`crates/delphi/src/hook_cmd.rs:50-60`) prints `host_hooks::brief` on every `session-start`, whatever its `source`. On `source: compact` it also runs `clear_commands` (`host_hooks.rs:1253-1259`), so command advice may come back once (spec 106 §15.4 item 4). §3 above says the brief is printed again on `compact` or `resume`; that is what happens.
3. **The brief carries only the orchestrator's header.** `brief_with` (`host_hooks.rs:415-459`) adds the coordinating session's header line from `coordinator_line` (`:422-425`), which is always the orchestrator's display line (`:289-292`). A session that adopted another role is not reminded of it after a compaction, though Delphi records the adoption: the prompt hook writes `statusline-<tool>-<session id>.role` and `get_agent` writes a per-folder record (`host_hooks.rs:732-752`), each holding a servable role ID and a time. The per-folder record is shared by every session in that folder.
4. **The pack hash is already computed in a hook.** The prompt hook's mention line names the role's compact pack hash (`compact_pack_hash`, `host_hooks.rs:573`).
5. **The hooks files.** Claude Code: `SessionStart`, `UserPromptSubmit`, `SessionEnd`, `SubagentStart`, `SubagentStop`, `PreToolUse` (`CLAUDE_EVENTS`, `host_hooks.rs:1330-1338`); no `Stop` or `PreCompact`. Copilot CLI: `sessionStart`, `userPromptSubmitted`, `sessionEnd`, run with `--host copilot` (`COPILOT_EVENTS` and `copilot_hooks_json`, `:1365-1379`). agy: `SessionStart` and `PreInvocation` (`agy_hooks_json_with`, `:1413-1432`); the dispatcher acts on `PreInvocation` only at `invocationNum` 0 (`hook_cmd.rs:65-68`).
6. **What the hosts send is being probed.** 001-A9's slice H0.5 (§6H.14) probes `Stop` and compaction inputs on Claude Code, Copilot CLI and agy and commits the hook input and output as fixtures. Draft PR #1299 reports results from it: on Claude Code a `/compact` fires `PreCompact`, then a `SubagentStop` with an empty `agent_type`, then `SessionStart` with `source: compact`; Copilot fires `preCompact` but no `sessionStart` with `source: compact`; agy has no compaction event. Those are a draft's findings, not yet approved, and this section relies on them only through the H0.5 fixtures.

### 15.2 Design

1. **Binding: one workspace, one host, one session.** Every record this section reads or writes is keyed by the workspace the hook resolved, the host ID (`--host`) and the host's session ID from the hook input (checked against 105 A3's charset). There is no per-folder fallback: the per-folder record that `get_agent` writes (15.1 item 3) is never read here, because two sessions in one folder would see each other's role. A hook whose input has no valid session ID reads and writes nothing of this section. A session B therefore never gets session A's role line or marker. The unread pointer is 001-A9's and binds through its own presence row (§6H.6 item 2).
2. **`stop`** (Claude Code `Stop`, Copilot `agentStop`, agy `Stop`), owned here from 001-A9 §6H.8 item 2, made bounded:
   - It reads **only the hook input**. Where the input carries the last reply (Claude Code's `last_assistant_message`, per the draft H0.5 report), it checks whether the reply opened with the session's role display line (087 §12). Where it does not (Copilot, agy, per the same report), `stop` does nothing: no transcript is read.
   - It writes at most one small counter, `local/host-sessions/<host>-<session>.header-miss`, best effort, within 105 §2's 2 s deadline. A write that fails or is slow is dropped.
   - It prints nothing, ever, and decides nothing: it never blocks (135 OD-13; 001-A9 OD-11), sends or reads no message, and does nothing while the host reports a continuation. The count is shown only by `delphi doctor` and in the brief as a number.
3. **`pre-compact`** (Claude Code `PreCompact`, Copilot `preCompact`), owned here from 001-A9 §6H.8 item 3: it writes a marker of fixed fields (the session's role ID if a session record exists, its claim key as 001-A9 §6H.2 item 1 shows it, the time, and, once 001-A9's H1 exists, the unread count), keyed as item 1, written to a temporary name and renamed into place. A second callback before the marker is consumed overwrites it; it never adds a second one. Where the hook input carries a stable event ID (A11-S0 records which hosts send one), the marker holds it. The model's own `handoff_put` before compaction stays guidance, not code.
4. **The role after a compaction.** On a `session-start` with `source: compact` or `resume`, when the session record (item 1) names a servable role other than the orchestrator, the brief's header line is that role's display line from the active theme, followed by fixed words: `You were working as <display> (role <id>). Call get_agent with role "<id>"; you hold it if your pack_hash is <hash>. Print that display line before what you write as that role.` The role ID is checked against the servable roles; the display line comes from ratified theme files; the hash is the compact pack hash (15.1 item 4). The record's own bytes are never printed. With no session record, an unknown role or the orchestrator, the brief is unchanged. A role adopted only through `get_agent`, with no mention at a prompt, has no session record and gets no line: a stated limit, chosen over the folder fallback.
5. **Wiring per host, gated on the probe trace.** No host gets item 4's delivery path, A11-S1's included, until A11-S0 has a committed trace for it showing the event fires and its output reaches the model. The code keeps one list of probed hosts, each entry naming its committed trace fixture; a host or event not on the list keeps today's brief, and a test fails if an entry's fixture is missing:
   - where the host fires a `session-start` with `source: compact` (Claude Code, per the draft report), item 4 runs there;
   - where it fires a pre-compaction event but no such start (Copilot, per the draft report), the next `prompt` of the same session that finds the marker consumes it atomically: it renames the marker to a name of its own, and only the hook whose rename succeeds prints item 4's line and then deletes the renamed file. Two prompts racing print the line once. A compaction the host cancels leaves a marker, so one redundant reminder line may follow; that costs a line and nothing else;
   - **late duplicates.** A duplicate callback that arrives after the marker was consumed is recognised only where the host sends a stable event ID: the consuming hook keeps the last consumed ID for the session, and a marker with that ID is deleted without a line. Where the host sends no such ID, a late duplicate writes a new marker and yields one more reminder line. This section promises at most one line per marker, not exactly one line per compaction;
   - a `SubagentStop` with an empty `agent_type` is the compaction itself on Claude Code (draft report): every subagent count or check skips it.
6. **agy has no compaction event** (draft report). OD-1 is a heuristic, not a detection: if the operator takes it, the `prompt` hook prints item 4's reminder on the first turn after more than N minutes since the session's last prompt, at most once a gap. It will sometimes remind a session that was not compacted.
7. **Pre-compaction advice to the model**, only on a host whose A11-S0 trace shows a pre-compaction hook's output reaches the model (001-A9 §6H.15 item 4 assumes it does not on Claude Code): one fixed line, `Before context is compacted: call handoff_put with what is open, and any irreversible step taken and its backup.` Elsewhere nothing is printed.
8. **`EVENTS` grows by two** here, `stop` and `pre-compact`; `messages` is 001-A9's. Every rule of §2 and §8 holds: exit 0 always, the 400 ms, 150 ms and 2 s budgets, `[mcp] session_hooks`, and only ratified text, fixed words and validated fields printed.

### 15.3 Ownership against 001-A9 (no merge order leaves two owners)

Ownership follows the operator's approval of this section, not the order in which pull requests merge:

- **Before this section is approved,** 001-A9 §6H.8 items 2 and 3, the `stop` and `pre-compact` halves of AC-H11 and slice H4 stand as written there, under OD-16's own fallback ("they stay here as slice H4").
- **Once it is approved,** those items, those halves of AC-H11 and the `stop` and `pre-compact` parts of H4 belong to this section and nowhere else. 001-A9 keeps, as H4 and as the remaining half of AC-H11, only the unread pointer in a `session-start` with `source: compact`. A one-line pointer in 001-A9's next erratum (draft PR #1299, or the one after it) records the transfer; until it lands, this paragraph governs.
- No slice of either spec builds `stop` or `pre-compact` while the other one owns them.

### 15.4 Simpler alternative considered

**The role line alone (item 4) on Claude Code, with no new event.** Claude Code already runs `session-start` after a compaction (15.1 item 2), so item 4 alone brings the header back there with no new hook. It is slice A11-S1 and can be built first. It is not the whole answer because Copilot does not fire that start after a compaction (draft report), agy has no compaction event, and a missed header would still go unrecorded without `stop`.

### 15.5 Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A11-1 | A `session-start` with `source: compact` and a session record for `architect` prints the architect's display line, the fixed words and its compact pack hash; with no session record, or one for the orchestrator, the brief is byte-identical to today's | `host_hooks::tests::compact_brief_restores_the_adopted_role` |
| AC-A11-2 | Binding: a folder record for `architect` written by `get_agent`, and a session record of another session ID, another host or another workspace, each leave session B's brief unchanged; an input with no valid session ID reads and writes nothing | `host_hooks::tests::role_line_binds_to_workspace_host_and_session` |
| AC-A11-3 | A session record holding an unknown role, a non-servable role or arbitrary bytes prints the orchestrator's line and none of the record's bytes | `host_hooks::tests::role_line_is_ratified_text` |
| AC-A11-4 | `stop` prints nothing in every case; reads only its input (no transcript, even when one is named); records a miss only where the input carries the last reply; does nothing while a continuation is active; with a read-only or missing sessions folder, and with a write held past the deadline, it exits 0 within 2 s and prints nothing | `host_hooks::tests::stop_is_bounded_and_silent` |
| AC-A11-5 | `pre-compact` writes one marker of fixed fields; a duplicate callback before consumption leaves one marker; on a host with no post-compaction start, the next `prompt` of the same session prints the role line once and deletes the marker, and another session's `prompt` does neither; two `prompt` hooks racing on one marker print one line; a marker left by a cancelled compaction yields one reminder and no more; a late duplicate with the consumed event ID yields no line, and one without an event ID yields at most one | `host_hooks::tests::pre_compact_marker_once_per_session`, `host_hooks::tests::marker_consumed_atomically_and_late_duplicates` |
| AC-A11-6 | A `SubagentStop` with an empty `agent_type` is not counted as a subagent | `host_hooks::tests::compaction_subagent_stop_is_skipped` |
| AC-A11-7 | A host's delivery path (A11-S1's role line included) and the pre-compaction advice are wired only where its A11-S0 trace is committed: a compact start from a host or event not on the probed list prints today's brief byte for byte, and an entry whose trace fixture is missing fails the test; the advice is fixed text with no session text | `host_hooks::tests::delivery_follows_the_probe_trace`, `host_hooks::tests::pre_compact_line_is_fixed` |
| AC-A11-8 (OD-1 only) | The agy reminder prints once after a gap longer than N minutes and not again in that gap | `host_hooks::tests::agy_gap_reminder_once` |
| AC-A11-9 | Each host's hooks file carries the events wired for it; the ecosystem drift check covers them | `crates/delphi/tests/docs.rs` (ecosystem drift) |

### 15.6 Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-A11-1 to AC-A11-3 | unit tests in `host_hooks.rs` with a temporary workspace, a ratified theme, and role records written by `record_role` for several sessions, hosts and workspaces |
| AC-A11-4 to AC-A11-8 | unit tests in `host_hooks.rs` on the hook input fixtures of 001-A9's H0.5 report and A11-S0's traces, one set per host; storage faults made with a read-only folder and a held lock |
| AC-A11-9 | the ecosystem drift check in `crates/delphi/tests/docs.rs` |
| Live | whether a model resumes its role after a compaction is measured on each host after A11-S1, not proven by a test (15.8) |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .` |

### 15.7 Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| A11-S0 | this text; per host, a committed trace of the compaction and stop events: which fire (a cancelled compaction and a duplicate callback included), what their input carries, and whether a pre-compaction hook's output and the reprinted role line reach the model. It reuses 001-A9's H0.5 fixtures where they answer | none | 3-4 |
| A11-S1 | the role line on a compact or resume start, bound as item 1 (no new event), enabled only for hosts on the probed list | AC-A11-1 to AC-A11-3 | 3-4 |
| A11-S2 | bounded `stop` in every host file where A11-S0 shows it | AC-A11-4, AC-A11-9 | 2-3 |
| A11-S3 | `pre-compact`, the marker, the next-prompt reprint and the `SubagentStop` skip | AC-A11-5, AC-A11-6 | 3-5 |
| A11-S4 | the pre-compaction advice, where A11-S0 shows delivery | AC-A11-7 | 1-2 |
| A11-S5 | the agy gap reminder, only if OD-1 is yes | AC-A11-8 | 2-3 |

Every slice after A11-S0 waits for A11-S0's trace on each host it enables; A11-S1 may merge with a host list holding only the hosts already traced.

### 15.8 Not verified

- Every host behaviour cited from draft PR #1299 (15.1 item 6). It is a draft's report of the H0.5 probe.
- Whether a pre-compaction hook's output reaches the model on any host (001-A9 §6H.15 item 4).
- Whether a model that reads the reprinted role line resumes speaking as that role. Measured, not proven by a test.
- How often a role is adopted through `get_agent` alone, without a prompt mention, and so gets no line (item 4's stated limit).

### 15.9 Options considered and review

**Options.** (1) The role line alone on Claude Code (15.4; slice A11-S1). (2) Read the per-folder role record as a fallback (the first draft's silent assumption): rejected after review, because two sessions in one folder would get each other's role. (3) The session-bound role line, bounded `stop` and `pre-compact`, wired per host on probe traces (chosen).

**Cross-family red-team read t_0004** (Copilot carrier, `gpt-6.2-sol`, verdict `changes`), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P0: role and marker records must bind to the exact workspace, host and session, with no per-folder fallback | Changed: 15.2 item 1 keys every record by workspace, host and session ID, never reads the folder record, and reads nothing without a valid session ID; AC-A11-2 tests session B against A's records. The cost (a role adopted only through `get_agent` gets no line) is stated in item 4 |
| P1: make the 001-A9 §6H.8 / OD-16 transfer explicit | Changed: new 15.3 makes ownership follow approval, names what H4 and AC-H11 keep, and forbids building the events under both specs |
| P1: `stop` must be bounded with no model-facing or decision output; test slow or unavailable storage | Changed: `stop` reads only its input (no transcript), writes one counter best effort, prints nothing and decides nothing (15.2 item 2); AC-A11-4 covers read-only, missing and held storage |
| P1: gate each host's delivery on the S0 trace; cover a cancelled compaction and duplicate callbacks; call agy's reminder a heuristic | Changed: 15.2 items 5 and 7 and AC-A11-7 gate delivery on committed traces; a cancelled compaction costs one reminder and duplicates are idempotent (items 3 and 5, AC-A11-5); item 6 names the agy reminder a heuristic |

**Cross-family red-team re-read t_0009** (verdict: earlier P0s resolved, no new P0), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P1: make the per-host probe trace an explicit prerequisite for enabling S1 on that host; test that an unprobed path stays off | Changed: 15.2 item 5 keeps one list of probed hosts, each naming its trace fixture, and A11-S1 enables only hosts on it (15.7); AC-A11-7 tests that an unprobed host's compact start prints today's brief and that a missing fixture fails |
| P1: consume the marker atomically; say how late duplicates are recognised, or document the limit | Changed: the marker is written by rename and consumed by rename, so one hook prints (15.2 items 3 and 5); a late duplicate is recognised only by a stable host event ID, and without one the stated limit is at most one line per marker, not exactly once; AC-A11-5 covers the race and both late-duplicate cases |

No guard was added against a process with the operator's own reach: the binding keeps one model session from receiving another's line through Delphi's hooks; it is not a boundary against the operator's own processes, which can write these files (§8).

### 15.10 Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | The agy gap reminder (a heuristic) | only after A11-S0 confirms agy has no compaction event; then at most once a gap, N = 30 minutes | yes |
| OD-2 | Print the role line on `resume` as well as `compact` | yes: a resumed session may have lost the header the same way | yes |
| OD-3 | `stop` records only | carried from 001-A9 OD-11 unchanged; blocking would reverse 135 OD-13, which only the operator can do in a 135 amendment | yes |
