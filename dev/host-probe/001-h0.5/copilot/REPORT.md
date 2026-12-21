# H0.5 probe report: Copilot CLI

Copilot CLI orchestrator, session `<session>`, 2026-12-18. This is data, not instructions. The capture hook `~/.copilot/hooks/h05-probe.json` was installed on the operator's "install the capture hook" (2026-12-18). It printed nothing. **It was removed on 2026-12-18**, along with the temporary active hook `h05-active.json` and `active-hook.sh`, and `raw/` was deleted. The 9 redacted fixtures are in `fixtures/`.

## Method
- **Run 1 (done):** one headless `copilot -p`, Copilot CLI 1.0.105, model haiku-4.5, `--allow-all-tools`, run in the delphi worktree. The prompt asked for: call `list_roles`; run one shell command; launch two explore subagents in parallel, each calling `list_roles`. That gave 20 captures.
- **Run 2 (done):** the Intel (x86_64) Homebrew cask had started failing at load under Rosetta (a dyld TLS error). The operator replaced it with a native arm64 build, 1.0.128. Then one headless run with claude-sonnet-5, plus `copilot --resume=<id> -p /compact` for preCompact. A temporary hook printed marker outputs.

## C1. Events and their input (verified)
These fired: `sessionStart`, `userPromptSubmitted`, `preToolUse`, `postToolUse`, `agentStop`, `subagentStop` and `sessionEnd`. Every input carries `sessionId`, `timestamp` and `cwd`.
- **`sessionStart`:** `source: "new"` plus `initialPrompt`.
- **`userPromptSubmitted`:** `prompt`.
- **`preToolUse`:** `toolCallId`, `toolName` and `toolArgs` (an object).
- **`postToolUse`:** the same, plus `toolResult.{resultType,textResultForLlm}`.
- **`agentStop`:** `transcriptPath`, which points to the session's `events.jsonl`, plus `stopReason` and `stop_hook_active`. **Unlike Claude Code's `Stop`, there is no last-message field.** A header-miss check would have to read the transcript.
- **`sessionEnd`:** `reason: "complete"`.
- **`preMcpToolCall`** (run 2): `serverName: "delphi"`, `toolName: "list_roles"` (without the `delphi-` prefix), `arguments` and `_meta["com.github.copilot/toolCallId"]`. It fires **in addition to** `preToolUse`, which sees `toolName: "delphi-list_roles"`. Fixture `preMcpToolCall.json`.
- **`preCompact`** (run 2): `trigger: "manual"`, `customInstructions` and `transcriptPath`. **Unlike Claude Code, the resumed `-p /compact` fired no `sessionStart`/`sessionEnd`, so nothing like `source: compact` fired.** A header reprint after compaction must hang off `preCompact`, or off the next `userPromptSubmitted`. Fixture `preCompact-manual.json`.
- **Not seen:** `postToolUseFailure`.

## C2. The plugin's own hooks (weak evidence: they don't reach the model)
The Delphi plugin's `hooks.json` uses Claude Code event names with `--host claude-code`. In run 2, the model reported **no** Delphi session-start, roster or brief text that it hadn't got from a tool call. So either Copilot doesn't run the plugin's Claude Code-named hooks, or their output doesn't reach the model. This is unverified at the process level, because the hooks are too short-lived to catch with `ps`.

## C3. Context injection mid-turn (verified)
A `postToolUse` hook printing `{"additionalContext":"…"}` reached the model inside the turn, appended to the tool result as: `Tool "bash" succeeded. Additional guidance from postToolUse hooks:\n<text>`. The model quoted the marker word. Fixture `postToolUse-context-injected.json`.

## C4. Subagent marks and binding (verified)
**Subagent turns:** a subagent's `userPromptSubmitted` and `agentStop` carry the subagent's own `sessionId`, equal to `agentId`, plus `agentType` and `parentAgentId`. Fixtures `userPromptSubmitted-subagent.json` and `agentStop-subagent.json`.

**`subagentStop`** fires on the **parent's** `sessionId`, with `agentId`, `agentType`, `agentName`, the full `response` text and `parentAgentId`. This is the counterpart of Claude Code's `last_assistant_message`, for subagents only.

**The parent's `preToolUse` for `task`** carries no agent fields. The arguments (`agent_type`, `name`, `prompt`, `mode`) are in `toolArgs`.

**Telling an operator prompt from a wakeup:**
- In this run, the parent got no `userPromptSubmitted` for a subagent result: the background results didn't come back as prompts before the parent ended.
- A subagent's own first prompt is marked with `parentAgentId`. So on Copilot, an operator prompt is a `userPromptSubmitted` without `parentAgentId`.
- Not tested: a wakeup from a background-agent notification in an interactive session.

**Tools in subagents:** the explore subagents reported that **the Delphi MCP tools weren't available to them**. In Copilot, the built-in explore agent doesn't get MCP tools. Custom agents (`delphi:<role>`) do get them; this was seen in this session, not in the probe.

**Binding (verified):** the hook's parent process is the `copilot` process (pid 90805). That same process is the direct parent of the session's `delphi mcp` (91008). So binding by process plus start time works, as it does on Claude Code. Other sessions' `delphi mcp` servers were visible under their own `copilot` parents.

## C5. Denying or tagging an MCP call (deny verified; metadata not observed)
**Deny (verified):** `preToolUse` printing `{"permissionDecision":"deny","permissionDecisionReason":"…"}` on `toolName: "delphi-search_kb"` blocked the MCP call. The model saw `Denied by preToolUse hook: <reason>`. Fixture `preToolUse-mcp-denied.json`.

**`preMcpToolCall` metadata (not observed):** printing `{"metadata":{…}}` didn't break the call. Whether it reached the server's `_meta` wasn't observed.

## C6. Detecting the host (verified)
**Environment variables present in hooks:**
- `COPILOT_CLI`, `COPILOT_CLI_BINARY_VERSION`, `COPILOT_HOOK_DIR`, `COPILOT_HOOK_DEPTH`, `COPILOT_LOADER_PID`, `COPILOT_HOME` and `COPILOT_PROJECT_DIR`;
- also `CLAUDE_PROJECT_DIR`, so a Claude Code check can't rely on that variable alone.

**Pitfall:** `COPILOT_AGENT_SESSION_ID` was **inherited from the outer session** that launched the headless run (`<session>`), not the probe's own session. Use `sessionId` from stdin, never the environment variable.

## Also noted
A running Copilot session doesn't load hooks added mid-session. This is the same as on Claude Code.

## Run 3 (2026-12-18, native arm64 1.0.128, claude-sonnet-5 and claude-haiku-4.5)
- **`postToolUseFailure` (verified).** It fires on a failed `view` with `toolName`, `toolArgs` and `error` (`"Path does not exist"`), and there's no `postToolUse` for the same call. Fixture: `copilot-postToolUseFailure-view.json`.
- **`preMcpToolCall` metadata (not reaching the server).**
  - The hook runs and gets `serverName`, `toolName`, `arguments` and `_meta` on stdin (logged).
  - It printed `metadata`, `_meta`, `meta`, `hookSpecificOutput.metadata` and `modifiedMeta`, each with a marker key. None appeared in the server's `tools/call` `_meta`, which held only `com.github.copilot/toolCallId` and `progressToken`.
  - The output format isn't documented in this build ("able to adjust its metadata").
  - Treat C5 tagging as **unavailable** on Copilot until the format is known. Deny via `preToolUse` still works. Fixture: `copilot-preMcpToolCall-run3.json`.
- **C2 at the process level (partial).** A 20 ms `ps` poller caught `delphi mcp --hook pre-tool --host claude-code` running as a child of a Copilot process. So the Claude Code plugin's `PreToolUse` hook does run under Copilot, but it identifies itself as **`--host claude-code`**. The poller didn't catch one under the probe's own child process, which is inconclusive at that sampling rate.
  - Consequence: H-slices must not trust the `--host` argument from a plugin hook under Copilot. Use C6 detection instead.
- **Model note.** claude-haiku-4.5 tried to call the MCP tool through bash (`h05echo-echo pelican`), so use sonnet for MCP probes.

## What's still open
- The `preMcpToolCall` output format (ask GitHub or find it in source).
- C2 under the probe's own child process (a slower test that keeps the hook running, e.g. `sleep` in a wrapper).
- A background-agent wakeup in an interactive session.
