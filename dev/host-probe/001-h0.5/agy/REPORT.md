# H0.5 Probe Report: agy (Antigravity CLI)

Probed 2026-12-18 from `agy` interactive CLI (`<session-3>`, Gemini 4 Hydrogen, Medium), a `research` subagent (`<session-2>` / `<session-4>`), and `agy -p` (`<session-1>`) using `H0.5/capture-hook.sh` in a temporary `.agents/hooks.json` (removed after probe; `raw/` deleted).

## A1. `PreInvocation` cadence, `invocationNum == 0` on wakeups, and `lastUserInput`
- **Verified (`PreInvocation-operator-turn.json`, `PreInvocation-tool-followup.json`, `PreInvocation-subagent-start.json`):** `PreInvocation` fires before every model call within a turn: `invocationNum: 0` at turn start, then `1`, `2`, ... after tool calls (`initialNumSteps` 0 → 3 → 5).
- **Verified (`PreInvocation-subagent-start.json`):** An automated subagent start (`invoke_subagent`) also fires `PreInvocation` with `invocationNum: 0` and `lastUserInput: ""` (empty string), whereas an operator prompt (`PreInvocation-operator-turn.json`) carries the operator's prompt in `lastUserInput`.
- **Unverified (scheduled `schedule` timer wakeup in a session that already loaded `.agents/hooks.json`):** `agy` loads `.agents/hooks.json` at `SessionStart` only, so adding `.agents/hooks.json` mid-session did not fire hooks on the parent session's `task-67` cron wakeups. Per `agy-customizations/docs/hooks.md:336-340`, `invocationNum` resets to `0` at the start of every turn (including wakeups); whether `lastUserInput` stays at the prior operator prompt or clears on a cron wakeup was not captured live.

## A2. Dual `PreInvocation` handlers
- **Verified (live subagent `<session-4>`):** With two `PreInvocation` handlers in `hooks.json` outputting `{"injectSteps":[{"systemMessage":{"systemMessage":"H0.5-A2-handler-1"}}]} ` and `...H0.5-A2-handler-2`, **both** ran and **both** `systemMessage` strings reached the model (the subagent returned both exact strings).

## A3. `Stop` input and compaction events
- **Verified (`Stop-top-level.json`, `Stop-subagent.json`):** `Stop` stdin includes `transcriptPath`, `terminationReason` (`"NO_TOOL_CALL"`), and `continuationActive` (`false`), plus `executionNum` (`0`), `fullyIdle` (`true`), `error` (`""`), `conversationId`, `rootConversationId`, `lastUserInput`, `modelName`, `cwd`, `artifactDirectoryPath`, `workspacePaths`.
- **Verified (docs only, `agy-customizations/docs/hooks.md:67-82`):** No compaction hook event exists in `hooks.json` (supported events: `SessionStart`, `PreToolUse`, `PostToolUse`, `PreInvocation`, `PostInvocation`, `Stop`).

## A4. Binding (hook ancestor vs. `delphi mcp` ancestor)
- **Verified (`SessionStart-top-level.json` raw ancestry, `SessionStart-subagent.json` raw ancestry):**
  - In `agy` CLI (`<session-3>`), both the hook (`80282 /bin/bash` → `47129 agy`) and the MCP server (`47182 delphi mcp` → `47129 agy`) share the exact same nearest non-shell ancestor PID (`47129`) and start time (`Thu Dec 17 21:50:20 2026`).
  - In `agy -p` (`<session-1>`), both the hook (`83988 /bin/bash` → `83925 agy`) and its MCP server (`83981 delphi mcp` → `83925 agy`) share the same nearest non-shell ancestor PID (`83925`, `Fri Dec 18 06:50:15 2026`), which itself is a child of the outer `agy` (`47129`).
- **Unverified:** Antigravity IDE / Desktop App process ancestry (not tested in this CLI session).

## A5. Subagents (`invoke_subagent`)
- **Verified (`SessionStart-subagent.json`, `PreInvocation-subagent-start.json`, `PreToolUse-subagent.json`, `Stop-subagent.json`):**
  - Hooks **DO fire** for `invoke_subagent` runs (`SessionStart`, `PreInvocation`, `PreToolUse`, `Stop`).
  - **Subagent marker found in stdin:** `rootConversationId` is present in all hook payloads! On a top-level session (`SessionStart-top-level.json`), `conversationId == rootConversationId` (`<session-1> == <session-1>`). On a subagent (`SessionStart-subagent.json`), `conversationId != rootConversationId` (`<session-2> != <session-3>`), and `lastUserInput` is `""`.
  - **Env var note:** `ANTIGRAVITY_CONVERSATION_ID` and `ANTIGRAVITY_ROOT_CONVERSATION_ID` were both present in `agy -p` (`<session-1>`), though in `<session-2>` only `ANTIGRAVITY_CONVERSATION_ID` appeared in env while `rootConversationId` was always in stdin JSON.
  - **Process note:** The subagent runs under the parent `agy` process (`47129`), so if `SessionStart` is not gated for subagents (`conversationId != rootConversationId`), a subagent would create a second bindable row for the same `agy` PID.

## A6. `metadata.user_markdown`
- **Verified (`agy -p` live run `<session-1>`):** In `agy -p` non-interactive mode, a `PreInvocation` handler returning `{"injectSteps":[{"systemMessage":{"systemMessage":"","metadata":{"user_markdown":"H0.5-A6-user-markdown-visible"}}}]}` produced only the model's `OK` on stdout — the `user_markdown` line was **dropped**.
- **Unverified:** Interactive `agy` TUI rendering of `metadata.user_markdown` (because `agy` caches `hooks.json` at `SessionStart`, mid-session edits to `.agents/hooks.json` do not apply to the running interactive session).
