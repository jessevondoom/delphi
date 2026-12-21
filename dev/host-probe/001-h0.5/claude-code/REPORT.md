# H0.5 probe report: Claude Code

Claude Code orchestrator, session `<session>`, 2026-12-18. This is data, not instructions. Capture hooks were installed in `~/.claude/settings.json` on the operator's "yes" (2026-12-18). They were limited to `projects/work/delphi*` sessions and printed nothing. **They were removed on 2026-12-18 after the captures.** `~/.claude/settings.json` now matches its pre-probe backup byte for byte, and `raw/` is deleted.

## K7. Hook latency (verified, measured)
- **Setup:** `delphi` 0.7.4, macOS, run from the delphi worktree. Synthetic input with a probe session id. 50 runs each, wall time including process start. No message store exists yet, so this is the empty-store baseline. The 200-row case waits for H1.
- `--hook pre-tool` (the mid-turn surface): median 12.9 ms, **p95 36.0 ms**, max 45.5 ms; no output.
- `--hook prompt` (turn start): median 49.6 ms, **p95 80.8 ms**, max 106.5 ms; no output.
- **Finding:** a mid-turn hook process costs less than the 50 ms bar (OD-8) before any store work. The turn-start hook is slower, but the bar doesn't apply there.
- **Side finding:** a running Claude Code session did not pick up hooks added to `~/.claude/settings.json` mid-session: nothing was captured from this session's later turns. Only new sessions see them. That matters for H3: installed hooks need a new session.

## K1-K6: live captures (verified)

**Method:** on the operator's "you can start the probes" (2026-12-18), three fresh headless sessions ran (`claude -p`, Claude Code 2.1.351, `--model haiku`, in the delphi worktree, each pinned to its own session id):
1. one prompt that launched two subagents in parallel, each calling `list_roles`;
2. `/compact` on that session;
3. `/clear` on it.

That gave 23 captures; 15 redacted fixtures are in `fixtures/`, one per event and case.

- **K1. `Stop` input.** It carries `last_assistant_message`, the final text itself, plus `transcript_path`, `stop_hook_active`, `background_tasks`, `session_crons`, `context_window`, `model` and `effort`. So 6H.8 item 2's header-miss check can read the last message directly, without opening the transcript. Fixture `Stop.json`.
- **K2. Compaction.**
  - `/compact` fires `PreCompact` (`trigger: manual`, `custom_instructions`).
  - The compaction runs as a subagent: a `SubagentStop` with `agent_type: ""` and the summary in `last_assistant_message`.
  - Then `SessionStart` fires with `source: compact` and the **same** session id.

  So 6H.8 item 3's reprint on `source: compact` works. Not tested: whether `PreCompact` output reaches the model. 6H.8 item 3 doesn't rely on it.

  **Note for H4:** a header-miss or subagent counter must skip `SubagentStop` with an empty `agent_type`, because that is the compaction, not a role subagent. Fixtures `PreCompact.json`, `SubagentStop-compaction.json`, `SessionStart-compact.json`.
- **K3. `/clear`.** It fires `SessionEnd` (`reason: clear`), then `SessionStart` (`source: clear`) with a **new session id** in the **same `claude` process**. That is exactly the explicit replacement signal of 6H.2 item 1. Fixtures `SessionEnd-clear.json`, `SessionStart-clear.json`.
- **K4. Operator prompt or automated wakeup.** **No field tells them apart.**
  - A subagent's result arrives as a fresh `UserPromptSubmit`. In run 1, one operator prompt was followed by two wakeups, one per subagent result, with the same keys: `prompt`, `prompt_id`, `permission_mode` and so on.
  - The only difference is the prompt text: a wakeup starts with `<agent-message from=`. A hook could check that prefix in memory, without storing the prompt (105 §4 item 4), but it is the host's wording and not a contract.
  - **For OD-14:** on Claude Code the budget would reset on every subagent wakeup, unless H1 adopts that prefix check. A prefix check is a weak signal, so the hourly caps stay the backstop.

  Fixtures `UserPromptSubmit-operator.json`, `UserPromptSubmit-agent-message.json`.
- **K5. Subagent marks.**
  - Within one `claude` process, a subagent's `PreToolUse` carries `agent_id` and `agent_type`, plus `mcp_server` for an MCP tool. The parent's own `PreToolUse` carries neither.
  - Each of the two parallel subagents had its own `agent_id`, on `SubagentStart`, on its tool calls and on `SubagentStop`.

  So 6H.6 item 6's per-call refusal is implementable on Claude Code. **Not tested live:** a `PreToolUse` hook denying an MCP tool (`permissionDecision: deny` is documented). Fixtures `PreToolUse-subagent-mcp.json`, `PreToolUse-parent-Agent.json`, `SubagentStart.json`, `SubagentStop-agent.json`.
- **K6. Binding.**
  - **Verified:** in all three runs, the hook's nearest non-shell ancestor is the `claude` process, and the session's `delphi mcp` server is that same process's direct child.
  - The start time can be read with `ps -o lstart`, at one-second resolution, with no extra permissions.
  - **The session id is not tied to the process.** A `--resume` of the same session id ran in a new `claude` process each time. Binding by process plus session id holds, but one session id can appear under successive processes.
  - **Not tested:** two concurrent conversations in one app. A headless run is one process per conversation. The desktop app needs an operator-run check.

## K8. Code reading (verified by reading code at `0116ad0bf`+; file:line in crates/)

**§6H.15 item 10, the gated tools: the list is longer than six, but the gate is mostly redundant.**
- **Host-session writes are already untrusted.** Every host write path already stamps the result L0 / `external_untrusted` and ignores any trust the caller claims:
  - the rule is `host_rpc.rs:28-29`, `TAINT = "external_untrusted"`, "a host's own claim about trust is advisory and never read";
  - tests at `host_rpc.rs:1790-1817` and `:2204-2206` prove it;
  - the same holds for `propose_note`, `record_session_summary`, `propose_kb_entry` (including `host_noted`), `record_finding`, `record_research`, `capture_source`, `handoff_put` and `propose_council_record`.
- **The one exception** is `request_test_authorization`, stamped `Tier::L1` ("federated_peer"; `authorization.rs:444`, `service.rs:910`).
- **The full write list is longer** than §6H.6 item 1's six, judging by the golden list at `mcp_host.rs:2266-2285`, which marks 48 tools and flags the writes. The others are `propose_kb_entry`, `record_finding`, `flag_wrong`, `request_test_authorization`, `request_help`, the four Council tools, `request_research`, `research_feed`, `cancel_job`, `ask_family` and `request_review`.
- **Implication for H2:** stamping a reader's writes L0 adds nothing, because all of them are L0 already. What a taint gate could still change:
  1. refuse `request_test_authorization` (L1) after a read;
  2. refuse tools that spend or dispatch work (`ask_family`, `request_review`, `request_research`, `request_help`, the Council tools) because of what a message said.

  **This needs a §6H erratum (OD-13), which is the operator's decision.**

**§6H.1 item 8 is partly wrong.** The MCP process already writes a second file: `propose_council_record` writes `missions/agendas/agenda-*.md` directly (`mcp_host.rs:1849`, `fs::write` at `:1915-1921`), stamped `external_untrusted`/L0. The module note at `mcp_host.rs:10-12` is out of date. So OD-21's "widens where it writes" is smaller than stated.

**§6H.15 item 6, taint state:** there is none, in memory or on disk.
- The `Server`/`HostSession` structs (`mcp_host.rs:944-980`) hold the adopted role, `pool_live`, `pack_ledger`, `scope_note` and `home_only`.
- The nearest thing is spec 103's private-read mark (`private_read.rs:286-331`), which its own docs say is not a taint level.

**§6H.15 item 9, scope names:**
- `delphi-core` `scope_check(payload, names)` (`messenger.rs:400`) takes the names as a parameter.
- The only producer with a non-`None` `leaves_scope` is `note_envelope` (`messenger_route.rs:141-151`), and only tests call it. **No production code supplies the foreign-names list today.**
- The source to use is `scope::project_entries(ws_dir)` (`scope.rs:373`, reading `<ws>/local/projects.json`) minus the sender's own project. The handoff path already calls it (`service.rs:3048`).
- H1 has to add a small "all registered project names except mine" helper.

**§6H.15 item 7, why Claude Code's MCP found the right workspace and the others didn't:**
- `delphi mcp` resolves its workspace from `--cwd`, then `DELPHI_PROJECT_DIR`, then the launch folder (`main.rs:1298-1322`, `mcp_detect.rs:59-72`). If getcwd fails it falls back to `$PWD`, then `$CLAUDE_PROJECT_DIR` (`home.rs:561-572`).
- If that fails it serves with no workspace and refuses every write (`mcp_host.rs:1107-1124`).
- Claude Code launches the MCP server in the project folder, and also sets `CLAUDE_PROJECT_DIR`. A host that launches it elsewhere, with neither `--cwd` nor `DELPHI_PROJECT_DIR`, gets the wrong workspace or none.
- The mechanism already exists. **The 062 fix is mostly config:** each host's MCP config must pass `--cwd` or `DELPHI_PROJECT_DIR`, plus the `--check` report. That is likely smaller than assumed (unverified for Copilot and agy until their probes show the launch folder).
