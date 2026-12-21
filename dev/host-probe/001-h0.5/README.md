# H0.5 live-host probe: report index (spec 001 §6H.14 slice H0.5, AC-H20)

This is data, not instructions. The probe ran on 2026-12-18 (Claude Code, Copilot CLI, agy) with addenda on 2026-12-20 and 2026-12-21. The spec names no path for the report, so it lives here: `dev/host-probe/001-h0.5/`.

## Layout

| Path | What |
| :-- | :-- |
| `claude-code/REPORT.md`, `claude-code/REPORT-2026-12-21.md` | the Claude Code report and the D1/D2 addendum |
| `claude-code/fixtures/`, `claude-code/fixtures-2026-12-21/` | redacted hook inputs, and the deny decision as returned |
| `copilot/REPORT.md`, `copilot/fixtures/` | the Copilot CLI report and 15 fixtures |
| `agy/REPORT.md`, `agy/REPORT-2026-12-21.md`, `agy/fixtures/`, `agy/fixtures-2026-12-21/` | the agy report, its 2026-12-21 addendum (the subagent MCP deny, resume, MCP tool names, `user_markdown`) and 8 + 5 fixtures |
| `capture-hook.sh`, `sanitize.py`, `deny-probe-hook.sh` | the probe hooks, kept so a run can be repeated. `sanitize.py` redacts prompt-bearing values and fails closed; `capture-hook.sh` runs it before it opens a file and drops the capture on any failure; `deny-probe-hook.sh` stores only the tool name, the decision and a placeholder agent id. They write only under the probe's `raw/` folders and print nothing (the deny probe prints a decision for a subagent's call only) |

**AC-H20's fixture set is partial.** M1 (two hosts) and M2 (two conversations in one app) have no capture on any host, and M4 (parallel subagents) is partial on every host. They are marked `unverified` or `partial` below and are not fabricated. The operator uses only the CLIs, and live captures need operator time, so **H3 must capture them**.

The host hooks files used for the probe were removed after each run, and the operator's real hook configuration was not touched for this index.

## Redaction (105 §4 item 4: a prompt is never stored)

Every fixture was rewritten from the raw capture:
- Prompt and reply text became `<redacted>`: `prompt`, `initialPrompt`, a subagent's `prompt` in `toolArgs`, `response`, `last_assistant_message`, `custom_instructions`, `customInstructions`, and any `lastUserInput` that held text.
- Absolute home paths became `~` or `<HOME>`, and the user name in Claude Code's transcript-folder names became `<HOME>`. The worktree's name became `<worktree>`.
- Session, conversation, agent, prompt, tool-call and tool-use ids became numbered placeholders (`<session-1>`, `<agent-1>`, `<prompt-id-1>`, `<tool-use-id-1>`). The numbering is stable within one fixture folder, so two files that name the same id still match, and the equal and unequal pairs the findings rely on survive. Copilot's older fixtures already carried `<PARENT_SESSION>` and `<SUBAGENT_1>`.
- Epoch timestamps became `0`.
- The eight-character id prefixes that the reports quoted became placeholders, and the settings and hooks-file hashes were dropped.
- agy's `fixtures-2026-12-21/` arrived already redacted (`<redacted-path>`, `<root_conv_id>`, `<redacted-prompt>`); they were checked, not rewritten. A scan found no home path, real id or prompt text.

In agy's fixtures `<session-1>` is the `agy -p` top-level conversation, `<session-2>` the subagent and `<session-3>` the interactive root that started it.

## How to read the tables

Status is `verified` (observed live, or measured), `partial` (some of it observed; the answer says what) or `unverified` (6H.9 item 5: not observed, so nothing may rely on it). A fixture column names files under that host's folder. A `verified` item with no fixture says `none (evidence: <type>)`, where the type is `measurement`, `process listing`, `environment listing`, `live model reply` or `screenshot`; the test refuses any other. Items of §6H.15 that no host probe can answer (6 taint state, 7, 9 and 10 by code reading, 8 uptake) are not in the tables. Items 6, 7, 9 and 10 are answered by code reading in `claude-code/REPORT.md` section K8, and item 8 stays unmeasured.

## Items

Common ids: 5.1 the nearest non-shell ancestor of a hook is the MCP server's parent; 5.2 and 5.3 its start time readable on macOS and on Linux without new permissions; 8.1 `Stop` input; 8.2 compaction events; 8.3 adding context mid-turn; 11.1 replacement signal (`/clear`); 11.2 two concurrent conversations in one host app; 11.3 subagent signal; 11.4 operator prompt against automated prompt; 11.5 a call from the old conversation after a replacement; 11.6 the IDE or desktop app's process tree; 12.1 a subagent's tool call is marked; 12.2 a pre-tool hook may refuse an MCP call. Host ids: 2.x Copilot hooks, 3.x agy hooks, 4.x Claude Code, 12.3 Copilot `preMcpToolCall` metadata.

| id | host | item | status | answer | fixtures |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 4.1 | claude-code | `Stop` carries the last assistant message | verified | Yes: `last_assistant_message`, plus `transcript_path` and `stop_hook_active`. The header check needs no transcript read | `fixtures/Stop.json` |
| 4.2 | claude-code | `PreCompact` can add context | unverified | Not tested. 6H.8 item 3 relies on `SessionStart` with `source: compact` instead | `fixtures/PreCompact.json` |
| 4.3 | claude-code | hook input tells operator from automated prompt | verified | No field does. A subagent result arrives as a `UserPromptSubmit` with the same keys; only the prompt text starts with `<agent-message from=` | `fixtures/UserPromptSubmit-operator.json`, `fixtures/UserPromptSubmit-agent-message.json` |
| 4.4 | claude-code | latency of a hook on every tool call | verified | `--hook pre-tool`: p95 36.0 ms over 50 runs, empty store (table below) | none (evidence: measurement) |
| 5.1 | claude-code | hook and MCP server share the nearest non-shell ancestor | verified | In 3 headless runs the ancestor was the `claude` process and the MCP server its direct child. The session id is not tied to the process: `--resume` ran in a new process each time | none (evidence: process listing) |
| 5.2 | claude-code | start time readable on macOS | verified | `ps -o lstart`, one second (Claude report K6). `proc_pidinfo` gives microseconds, measured 2026-12-20 on 50 children and on this shell's ancestors, all readable; the `claude` process itself was not queried | none (evidence: measurement) |
| 5.3 | claude-code | start time readable on Linux | unverified | Not run on Linux. `peer::start_time` reads `/proc/<pid>/stat` field 22 (clock ticks); never measured here | none |
| 8.1 | claude-code | `Stop` input | verified | See 4.1 | `fixtures/Stop.json` |
| 8.2 | claude-code | compaction events | verified | `/compact` fires `PreCompact` (`trigger: manual`), then a `SubagentStop` with `agent_type: ""` and the summary, then `SessionStart` with `source: compact` and the same session id. Whether `PreCompact` output reaches the model is unverified (4.2) | `fixtures/PreCompact.json`, `fixtures/SubagentStop-compaction.json`, `fixtures/SessionStart-compact.json` |
| 8.3 | claude-code | context added mid-turn | unverified | No output of a `PreToolUse` hook was tried; `SessionStart` and `UserPromptSubmit` are not mid-turn | none |
| 11.1 | claude-code | replacement signal | verified | `/clear` fires `SessionEnd` (`reason: clear`), then `SessionStart` (`source: clear`) with a new session id in the same `claude` process | `fixtures/SessionEnd-clear.json`, `fixtures/SessionStart-clear.json` |
| 11.2 | claude-code | two concurrent conversations in one app | unverified | A headless run is one process per conversation. The desktop app was not tested | none |
| 11.3 | claude-code | subagent signal | verified | `agent_id` and `agent_type` on `SubagentStart`, on the subagent's `PreToolUse` and on `SubagentStop`. Each of two parallel subagents had its own id. The parent's own `PreToolUse` carries neither | `fixtures/SubagentStart.json`, `fixtures/SubagentStop-agent.json`, `fixtures/PreToolUse-parent-Agent.json` |
| 11.4 | claude-code | operator against automated prompt | verified | See 4.3 | `fixtures/UserPromptSubmit-operator.json`, `fixtures/UserPromptSubmit-agent-message.json` |
| 11.5 | claude-code | call from the old conversation after `/clear` or an in-process resume | unverified | It needs an in-flight call held across a replacement, which a headless run cannot stage. AC-H24 refuses a stale call either way | none |
| 11.6 | claude-code | desktop app process tree | unverified | Unchanged since the 2026-12-18 report | none |
| 12.1 | claude-code | a subagent's tool call is marked | verified | `agent_id` and `agent_type` on the subagent's `PreToolUse`, and `mcp_server` for an MCP tool; absent on the parent's. Re-confirmed on 2.1.353 | `fixtures/PreToolUse-subagent-mcp.json`, `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.json`, `fixtures-2026-12-21/PreToolUse-mcp-parent-allowed.json` |
| 12.2 | claude-code | a pre-tool hook may refuse an MCP call | verified | A `permissionDecision: deny` for a subagent's `list_roles` was refused with the reason shown to the subagent; the parent's identical call ran | `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.hook-output.json`, `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.json` |
| 2.1 | copilot | which events run | verified | `sessionStart`, `userPromptSubmitted`, `preToolUse`, `postToolUse`, `postToolUseFailure`, `agentStop`, `subagentStop`, `sessionEnd`, `preMcpToolCall` (in addition to `preToolUse`) and `preCompact`. Every input has `sessionId`, `timestamp`, `cwd` | `fixtures/sessionStart.json`, `fixtures/userPromptSubmitted-operator.json`, `fixtures/postToolUse.json`, `fixtures/copilot-postToolUseFailure-view.json`, `fixtures/agentStop-parent.json`, `fixtures/subagentStop.json`, `fixtures/sessionEnd.json`, `fixtures/preMcpToolCall.json`, `fixtures/preCompact-manual.json` |
| 2.2 | copilot | accepts Claude Code event names with Claude Code fields | partial | Copilot's own inputs are camelCase with its own fields. The Claude Code plugin's `--host claude-code` `pre-tool` hook was seen running under a Copilot process (a 20 ms `ps` poll), so Copilot runs the plugin's file. Whether Copilot feeds it Claude-shaped fields is unverified | none |
| 2.3 | copilot | `postToolUse` can add context to the model | verified | `{"additionalContext":"…"}` reached the model inside the turn, appended to the tool result. Whether `userPromptSubmitted` delivers `additionalContext` to the model is **unverified**: only `postToolUse` was tried | `fixtures/postToolUse-context-injected.json` |
| 2.4 | copilot | lowercase tool names match the `Bash` and `WebFetch` matcher | unverified | Names are lowercase (`bash`, `view`, `task`, `delphi-list_roles`). No matcher was run, so whether a Claude-style matcher matches them is not known | `fixtures/postToolUse.json` |
| 2.5 | copilot | one `copilot` process per session is the MCP server's parent; `sessionId`, `agentId`, `parentAgentId` on input | verified | The hook's parent and the `delphi mcp` server's parent were the same `copilot` process. A subagent's `userPromptSubmitted` and `agentStop` carry its own `sessionId` (equal to `agentId`) and `parentAgentId`. `subagentStop` fires on the parent's `sessionId` | `fixtures/userPromptSubmitted-subagent.json`, `fixtures/agentStop-subagent.json`, `fixtures/subagentStop.json` |
| 2.6 | copilot | a separate hooks file replaces the Claude Code one, or both run | partial | Two separate facts. Seen: the plugin's `--host claude-code` `pre-tool` hook running under a Copilot process (a 20 ms `ps` poll). Seen: the probe's own file capturing events in run 3. **Not shown:** that both files ran in the same session; no capture holds the two together. The guard of 6H.8 item 1 is still needed | none |
| 5.1 | copilot | hook and MCP server share the nearest non-shell ancestor | verified | The hook's parent and the session's `delphi mcp` parent were both the `copilot` process. Other sessions' servers sat under their own `copilot` parents | none (evidence: process listing) |
| 5.2 | copilot | start time readable on macOS | verified | `proc_pidinfo` (`PROC_PIDTBSDINFO`): microsecond resolution. Measured 2026-12-20: 50 children started back to back gave 50 distinct values, the smallest gap 1.0 ms, and every one had a non-zero sub-second part. This session's own `copilot` ancestor and its shells were readable by the same user; `login` (root-owned) is not, as `peer.rs` says. `ps -o lstart` has one second | none (evidence: measurement) |
| 5.3 | copilot | start time readable on Linux | unverified | Not run on Linux | none |
| 8.1 | copilot | `Stop` input | verified | `agentStop`: `transcriptPath` (the session's `events.jsonl`), `stopReason`, `stop_hook_active`. No last-message field, so a header check must read the transcript. A subagent's reply is in `subagentStop.response` | `fixtures/agentStop-parent.json`, `fixtures/subagentStop.json` |
| 8.2 | copilot | compaction events | partial | `preCompact` fires (`trigger`, `customInstructions`, `transcriptPath`). A resumed `-p /compact` fired no `sessionStart`, so nothing like `source: compact` exists. Whether `preCompact` output reaches the model is unverified | `fixtures/preCompact-manual.json` |
| 8.3 | copilot | context added mid-turn | verified | See 2.3 | `fixtures/postToolUse-context-injected.json` |
| 11.1 | copilot | replacement signal | unverified | `/clear` was not run. `sessionEnd` gave `reason: complete` at the end of a run | `fixtures/sessionEnd.json` |
| 11.2 | copilot | two concurrent conversations in one app | unverified | Not tested | none |
| 11.3 | copilot | subagent signal | verified | `parentAgentId` and `agentType` on the subagent's own prompt and stop; `subagentStop` on the parent. The parent's `preToolUse` for `task` has no agent fields | `fixtures/userPromptSubmitted-subagent.json`, `fixtures/agentStop-subagent.json`, `fixtures/subagentStop.json`, `fixtures/preToolUse-parent-task.json` |
| 11.4 | copilot | operator against automated prompt | partial | A prompt without `parentAgentId` is an operator's. The parent got no prompt for a subagent result in a headless run. A wakeup from a background agent in an interactive session was not tested | `fixtures/userPromptSubmitted-operator.json`, `fixtures/userPromptSubmitted-subagent.json` |
| 11.5 | copilot | call from the old conversation after a replacement | unverified | Not tested | none |
| 11.6 | copilot | an IDE host's process tree | unverified | Only the CLI was probed | none |
| 11.7 | copilot | how a hook tells it is in a Copilot process | verified | `COPILOT_CLI`, `COPILOT_CLI_BINARY_VERSION`, `COPILOT_HOOK_DIR`, `COPILOT_HOOK_DEPTH`, `COPILOT_LOADER_PID`, `COPILOT_HOME` and `COPILOT_PROJECT_DIR` are set in hooks; `CLAUDE_PROJECT_DIR` is set too, so it cannot be the test. `COPILOT_AGENT_SESSION_ID` is inherited from an outer session: use `sessionId` from stdin | none (evidence: environment listing) |
| 12.1 | copilot | a subagent's tool call is marked | partial | The subagent's prompt and stop carry `agentId` and `parentAgentId`. A subagent's own `preToolUse` was not captured: the explore subagents had no MCP tools | `fixtures/userPromptSubmitted-subagent.json`, `fixtures/agentStop-subagent.json` |
| 12.2 | copilot | a pre-tool hook may refuse an MCP call | partial | A `preToolUse` deny on `delphi-search_kb` blocked the call; the model saw `Denied by preToolUse hook: <reason>`. Done on the parent only; a subagent's call was not tried | `fixtures/preToolUse-mcp-denied.json` |
| 12.3 | copilot | `preMcpToolCall` metadata reaches the MCP server | unverified | The hook runs and sees `serverName`, `toolName`, `arguments` and `_meta`. Output under five key names never reached the server's `_meta`. The output format is undocumented in this build, so treat tagging as unavailable | `fixtures/preMcpToolCall.json`, `fixtures/copilot-preMcpToolCall-run3.json` |
| 3.1 | agy | `PreInvocation` runs before every model call and accepts `injectSteps` | verified | `invocationNum` is 0 at a turn's start, then 1, 2 after tool calls. `injectSteps` messages reached the model (marker strings quoted back) | `fixtures/PreInvocation-operator-turn.json`, `fixtures/PreInvocation-tool-followup.json`, `fixtures/PreInvocation-subagent-start.json` |
| 3.2 | agy | two `PreInvocation` handlers both run and both inject | verified | Both marker strings reached the model in a live subagent | none (evidence: live model reply) |
| 3.3 | agy | `Stop` receives `transcriptPath`, `terminationReason`, `continuationActive` | verified | Also `executionNum`, `fullyIdle`, `error`, `lastUserInput`, `rootConversationId`. No last-message field | `fixtures/Stop-top-level.json`, `fixtures/Stop-subagent.json` |
| 3.4 | agy | any compaction event | partial | The hook documentation lists none (`SessionStart`, `PreToolUse`, `PostToolUse`, `PreInvocation`, `PostInvocation`, `Stop`). Not tested live | none |
| 3.5 | agy | `metadata.user_markdown` | verified | Dropped in `agy -p` (147 §2.5 item 4) and in an interactive `agy --no-server` run (2026-12-21 addendum, from a screenshot of the operator's run, no fixture): only the model's replies appeared. The `user_markdown` field was not rendered in those two CLI modes. Whether another hook output reaches the operator was not tried, and a shared `agy server` was not tried. Until H3 shows a visible path, treat the model's context (`injectSteps` `systemMessage`, 3.1) as the only one | none (evidence: screenshot) |
| 5.1 | agy | hook and MCP server share the nearest non-shell ancestor | verified | In the CLI and in `agy -p`, both had the same `agy` ancestor and start time (second resolution). The IDE and app were not tested (11.6). A resume with `--no-server -r` starts a new `agy` process (new pid and start time) for the same conversation id | `fixtures/SessionStart-top-level.json`, `fixtures/SessionStart-subagent.json`, `fixtures-2026-12-21/SessionStart-parent.json`, `fixtures-2026-12-21/PreToolUse-mcp-resumed-parent.json` |
| 5.2 | agy | start time readable on macOS | verified | See Copilot 5.2: the OS call is the same for any process of the same user. agy's own process was not queried with `proc_pidinfo`; `ps -o lstart` gave its start time | none (evidence: measurement) |
| 5.3 | agy | start time readable on Linux | unverified | Not run on Linux | none |
| 8.1 | agy | `Stop` input | verified | See 3.3 | `fixtures/Stop-top-level.json`, `fixtures/Stop-subagent.json` |
| 8.2 | agy | compaction events | partial | See 3.4 | none |
| 8.3 | agy | context added mid-turn | verified | `PreInvocation` `injectSteps` (3.1, 3.2) | `fixtures/PreInvocation-tool-followup.json` |
| 11.1 | agy | replacement signal | partial | `/clear` and a new conversation were not run. A resume (`--no-server -r <conversation id>`) gave a new process and **no `SessionStart`**: the first hook of the resumed run was a `PreToolUse`. This is a gap for the spec to resolve (finding 3), not a solved case | `fixtures-2026-12-21/PreToolUse-mcp-resumed-parent.json`, `fixtures-2026-12-21/SessionStart-parent.json` |
| 11.2 | agy | two concurrent conversations in one app | unverified | Not tested. In the Antigravity IDE and app a language server spawns the MCP servers and runs several conversations; whether hooks and servers share an ancestor is unknown | none |
| 11.3 | agy | subagent signal | verified | Hooks fire for a subagent. `rootConversationId` is in every payload: equal to `conversationId` at top level, different in a subagent, whose `lastUserInput` is empty. The subagent runs under the parent's `agy` process, so an ungated `SessionStart` would add a second row for it | `fixtures/SessionStart-top-level.json`, `fixtures/SessionStart-subagent.json`, `fixtures/PreInvocation-subagent-start.json`, `fixtures/Stop-subagent.json` |
| 11.4 | agy | operator against automated prompt | partial | An operator turn has `lastUserInput` text; a subagent start has `""`. A scheduled wakeup in a session with hooks loaded was not captured, so whether `lastUserInput` stays unchanged is unverified | `fixtures/PreInvocation-operator-turn.json`, `fixtures/PreInvocation-subagent-start.json` |
| 11.5 | agy | call from the old conversation after a replacement | unverified | Not tested | none |
| 11.6 | agy | IDE and app tab lifecycle and process tree | unverified | Unverified and out of scope: the operator uses only the CLI, so no IDE probe will run. How a tab opens, closes or switches conversations, and whether its hooks and MCP servers share a non-shell ancestor, are unknown | none |
| 12.1 | agy | a subagent's tool call is marked | verified | `PreToolUse` carries `rootConversationId` different from `conversationId`. The tool's name is in `toolCall.name`: an eager MCP tool is `mcp_<server>_<tool>`; a lazy one is `call_mcp_tool` with the tool in `toolCall.args.ToolName` and the server in `args.ServerName` | `fixtures/PreToolUse-subagent.json`, `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.json`, `fixtures-2026-12-21/PreToolUse-mcp-parent-allowed.json` |
| 12.2 | agy | a pre-tool hook may refuse an MCP call | verified | Per call: a hook gated on `conversationId != rootConversationId` returned `{"decision":"deny","reason":…}` for a subagent's `list_roles` and the call was blocked (`tool call denied by pre-tool hook: <reason>`); the parent's identical call ran. The subagent did not retry. Headless `--no-server` only | `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.json`, `fixtures-2026-12-21/PreToolUse-mcp-subagent-denied.hook-output.json`, `fixtures-2026-12-21/PreToolUse-mcp-parent-allowed.json` |

## `--hook messages` and hook latency (p95)

`delphi mcp --hook messages` does not exist at `bb8e01059`: spec 001 §6H.8 item 4 adds it in H3. Its p95 cannot be measured before then, so AC-H20's number is unverified for now. The rows with `n/a` carry that, and the existing hooks give the only baseline. Wall time including process start, `delphi` 0.7.4, macOS, synthetic input, no message store. The run was done on 2026-12-18 for Claude Code (report section K7). It measures the `delphi` process, so it does not depend on the host, but no Copilot or agy hook run was timed.

| hook | host | store | runs | p95_ms | status |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `pre-tool` | claude-code | empty | 50 | 36.0 | measured (median 12.9, max 45.5) |
| `prompt` | claude-code | empty | 50 | 80.8 | measured (median 49.6, max 106.5) |
| `messages` | any | empty | 0 | n/a | unverified (event does not exist before H3) |
| `messages` | any | 200 rows | 0 | n/a | unverified (needs H1's store and H3's event) |

Against the 50 ms bar (OD-8), `pre-tool` is under it and `prompt` is not, as the Claude report says.

## Findings for H2 and H3

These follow from the rows above and are not new measurements. Each is a constraint for the slice named.

1. **H2, the agy `inbox` refusal.** A subagent's refusal in the `pre-tool` hook must match both shapes of an MCP call on agy: `toolCall.name == "mcp_<server>_inbox"` (eager) and `toolCall.name == "call_mcp_tool"` with `toolCall.args.ToolName == "inbox"` (lazy; the server is `args.ServerName`). A match on the tool name alone misses the lazy form, and the same holds for `send_message` and `sessions`. Row 12.2 proved only that a subagent's `list_roles` call can be blocked; it does **not** verify `inbox` isolation. The `inbox` refusal must be tested on its own, and `send_message` and `sessions` must still pass (rows 12.1, 12.2).
2. **H2 and H3, the workspace on agy.** agy runs a hook with `$PWD` set to the folder of the `hooks.json` that defines it (here the plugin's folder), not the workspace. The workspace must be read from the stdin `cwd` (or `workspacePaths`), never from `$PWD` (row 12.2).
3. **H1, binding on agy: a gap for the spec to resolve.** `SessionStart` does not fire on a resume (`-r`), and the resumed run is a new process (row 11.1). Spec 001 §6H.2 and §6H.6 require a presence row at the start of a session, and on a resumed agy run nothing delivers one. This report does not offer a fallback: binding on the first tool call is one candidate, but it is not shown to meet the presence-row requirement, so the spec must decide. `SessionStart` also stays gated to `conversationId == rootConversationId`, since a subagent's fires too (row 11.3).
4. **H3, which hooks run on agy.** Under `--no-server` only the plugin's `hooks.json` fired; `~/.gemini/config/hooks.json` did not. Without `--no-server` the CLI attaches to a shared `agy server`, which caches hooks from its own start, so a hooks file added later reaches only a server started after it. The agy file H3 ships must be the plugin's, and a change to it needs a server restart (rows 3.1, 3.5).
5. **H3, what the operator sees on agy.** The finding is narrow: the `user_markdown` field was not rendered in `agy -p` or in interactive `agy --no-server` (a shared `agy server` was not tried). No other hook output was tried, so this does not show that no hook output is visible. Until H3 finds a visible path, the pointer and every other agy notice (6H.5, 6H.7) should go through the model's context, as an `injectSteps` `systemMessage` from `PreInvocation` (rows 3.1, 3.2, 3.5), where the model's own reply is the place they surface.

## Multi-session cases

| case | host | status | outcome | fixtures |
| :-- | :-- | :-- | :-- | :-- |
| M1 two sessions in two hosts | claude-code | unverified | No run held two hosts at once | none |
| M1 two sessions in two hosts | copilot | unverified | Other sessions' MCP servers were seen under their own `copilot` parents, but no two-host capture was made | none |
| M1 two sessions in two hosts | agy | unverified | An `agy -p` run sat under the outer `agy` with its own hook and server, but no two-host capture was made | none |
| M2 two conversations in one host app | claude-code | unverified | Desktop app not tested | none |
| M2 two conversations in one host app | copilot | unverified | Not tested | none |
| M2 two conversations in one host app | agy | unverified | IDE and app not tested | none |
| M3 `/clear` | claude-code | verified | Same `claude` process, new session id, `SessionEnd` then `SessionStart` | `fixtures/SessionEnd-clear.json`, `fixtures/SessionStart-clear.json` |
| M3 `/clear` | copilot | unverified | Not run | none |
| M3 `/clear` | agy | unverified | Not run | none |
| M4 parallel subagents | claude-code | partial | Two parallel subagents each had their own `agent_id` on start, tool calls and stop in the live run, but the committed fixtures are not one correlated capture: the start fixture's id (`<agent-2>`) differs from the tool-call and stop fixtures' (`<agent-1>`). Fixture coverage is partial | `fixtures/SubagentStart.json`, `fixtures/PreToolUse-subagent-mcp.json`, `fixtures/SubagentStop-agent.json` |
| M4 parallel subagents | copilot | partial | Two explore subagents ran in parallel in the live run, each with its own `sessionId` equal to `agentId`; the committed fixtures hold only one subagent's id, so the distinct-id pair is not shown by a fixture. Fixture coverage is partial | `fixtures/userPromptSubmitted-subagent.json`, `fixtures/agentStop-subagent.json`, `fixtures/subagentStop.json` |
| M4 parallel subagents | agy | partial | One subagent, with hooks and its own `conversationId`. Two in parallel were not run | `fixtures/SessionStart-subagent.json`, `fixtures/PreToolUse-subagent.json`, `fixtures/Stop-subagent.json` |

AC-H10 to AC-H12 run on these fixtures. AC-H20 is met in form here (every answer filled, every named fixture present), not in substance: the `messages` p95 and the unverified rows above must be answered by a later run before a slice relies on them.
