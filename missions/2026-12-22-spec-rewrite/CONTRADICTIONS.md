---
id: rewrite-contradictions
title: "Contradictions found while rewriting the specs"
author: orchestrator
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Contradictions

Two current texts that cannot both hold, or a text that disagrees with the code. The writers logged these and settled none. The recommendations are proposals.

577 in all: 94 high, 245 medium, 238 low.

## High

### X-1. The reminder tells seats that a carrier's file tools run in that carrier's sandbox, but for Claude Code and agy the sandbox covers the shell only.

Chapter: Security posture and authority invariants

- **One text:** Reminder text: 'a carrier's own shell and file tools run in that carrier's sandbox where it is on' [085/3.2#4, 085/3.2#10]; the constant in crates/delphi-adapter/src/ipr.rs says the same.
- **The other:** Claude Code's sandbox 'covers the Bash tool only; the file tools stay under Delphi's permission bridge'; agy: 'shell only' [137/6#5]. The reminder must be true for every agentic span [085/3.3#5].
- **Proposed:** Change the sentence to say the carrier's sandbox covers its shell, and that its file tools stay under Delphi's permission bridge and cards. Extend the test to check it.

### X-2. Working on a remote machine depends on answering Red and merge cards inside tmux over ssh, where a terminal allow is now refused.

Chapter: Approval tiers, cards and answers

- **One text:** Merges, Red cards and reviews are done in the console when you attach (`tmux attach`, then `delphi`) [014/8.1#6]
- **The other:** Inside tmux, screen or ssh, `y` allows nothing; the app's button approves [058/27.3#36, 146/19.1#13]
- **Proposed:** Allow `tty_confirm` in tmux and ssh for ordinary cards, or say plainly that remote work needs the app. An app elsewhere is a relay answer under the charter, so today a remote-only operator may have no way to approve a merge.

### X-3. A terminal-only gate cannot be answered by the terminal, and the text sends it to the app, which by its name cannot answer it either.

Chapter: Approval tiers, cards and answers

- **One text:** The broker refuses a `tty_confirm` allow that answers a terminal-only gate [058/27.3#8]
- **The other:** E4 decisions, standing-policy entries and any terminal-only gate 'stay in the app' [058/27.2#3]
- **Proposed:** List the terminal-only gates and name the one path that answers each, probably a typed command rather than a card.

### X-4. The origin rules leave no place for a relay approval.

Chapter: Approval tiers, cards and answers

- **One text:** Allowing a card is accepted with `app_button` or `tty_confirm` evidence, from an origin list of `app_button`, `app_composer`, `tty_confirm`, `tty_line` [058/27.3#3, 058/27.3#7]
- **The other:** A relay may approve an Amber card, and a Red one with step-up [008/4#8, 014/3#3, 014/3#5]
- **Proposed:** Add a `relay` origin, with the same excluded classes as `run_policy`. The chapter states both rules as they stand.

### X-5. How often an unsandboxed command asks, and whether a permission mode can stop it.

Chapter: Approval tiers, cards and answers

- **One text:** Each command shows a card unless an allow rule matches; no `/permissions` mode approves it on its own [008/4#5]
- **The other:** The same row: sandboxless execution is approved once per task, and `mission-auto` may auto-approve Amber actions [008/4#5]
- **Proposed:** Keep one: once per task, and let `mission-auto` cover it.

### X-6. Whether a Red card under `--on-card relay` is denied by the run or left for the operator

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 016/3#9: a Red card is denied whatever `policy:<file>` or `relay` says
- **The other:** 016/3#6 and 016/3#12: relay answers nothing and leaves a non-merge Red card for the operator, who may approve it with a code. run.rs `decide()` returns None (left) for every non-merge card under relay
- **Proposed:** Keep 016/3#12, which matches the code; the chapter states it. Limit the invariant to `deny` and `policy:<file>`.

### X-7. Whether the record of a use survives the run

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/2#6 and 092/3#7: every use is recorded, and `authorization.used` goes to the append-only event log
- **The other:** 092/6#15: the mission log is discarded with the throwaway home; only stderr output, the summary, the ledger and the audit events survive. GOVERNANCE §5.12 says the daemon keeps the run's output and log before removing the home
- **Proposed:** Copy `authorization.*` events, with both argvs and the purpose, into a durable log in the operator's home before the home is removed.

### X-8. Whether an unvalidated claude bridge may read below-threshold text

Chapter: Taint, provenance and launching a turn

- **One text:** 058/24.16#5 and 143/11#34: an unvalidated claude bridge receives no raw below-threshold input (in force since 2026-12-16)
- **The other:** Code: talk_only.rs sends below-threshold text through the single-turn bridge, and harness_single.rs says there is no OS sandbox behind it; plan.rs and approval_input.rs list the reader's isolation (E3-S4) as not included
- **Proposed:** The approved rule is not in the code read. Build the withholding (route to a keyed API endpoint or to pointers) now, apart from the Linux and macOS isolation, or have the operator say the bridge may stay until the isolation exists.

### X-9. Whether the orchestrator can act on 'do what you just suggested' after a tainted turn

Chapter: What the orchestrator may read and plan from

- **One text:** 'Do what you just said' works because the orchestrator can read every earlier turn; it works as on main (058/24.10#10, 058/24.19.2#5)
- **The other:** The attended orchestrator turn is an acting turn and sees an earlier below-threshold turn only as a pointer; relaxing this is 'not in E6' (058/24.8#18, 058/24.19.7#5)
- **Proposed:** Give the attended orchestrator turn its earlier tainted turns as labelled data with the taint, exactly as it gets a child's result. Otherwise the follow-up depends on a read_untrusted answer that is not built to reach the turn.

### X-10. When a plan is carded

Chapter: What the orchestrator may read and plan from

- **One text:** A dispatch is carded exactly when decide(plan) returns a card, fitted to the parity table; no other rule triggers or waives one, and both launchers also require a start tier below the threshold (058/24.20.2#2, 058/24.20.5#3)
- **The other:** E4's trust and standing-policy items, still in force: a plan with a principal-admitted item is carded whenever its grants are outside E3-1 item 3's closed list, and any builder plan 'is always carded, whatever an entry says' (058/24.15#40, 058/24.15#43, 058/24.15#98)
- **Proposed:** Let decide(plan) and the parity table decide everywhere. Restate E4's text as 'a standing entry never waives this card' rather than 'this is always carded'.

### X-11. Whether a private item may be in a document the operator has permitted. The ask lets the operator include or paraphrase private material and keeps the document labelled private; the sink table refuses every document or deck written out that carries `personal`, with no override.

Chapter: Private, internal and confidential

- **One text:** 121/5#6, 121/5#8: on the operator's answer the document includes the passage and is labelled private
- **The other:** 141/2.4#7, 141/8#7: a document or deck written out with `personal` is R, refuse outright; yet 141/2.6#7 says documents, decks and exports stay under 121 section 5
- **Proposed:** Let a recorded permission turn R into L for the listed items in that output. Otherwise the ask can never produce a file.

### X-12. Whether a web query from a task holding the private-read mark needs the operator.

Chapter: Private, internal and confidential

- **One text:** 103/7.1#5, 103/7.1#9: each query by a marked task asks the operator, and an inherited mark asks too
- **The other:** 141/1#4 and 141/2.5#2: web searches are safe, never refused, no card per query; 119/15#3, 119/15#5: research under the mark uses the web like any other run and is only logged. 141/1.1#3 nevertheless keeps the mark unchanged.
- **Proposed:** Later rulings and their reasons fit the notice. Replace the marked-query card with `planned_under_mark` and `planned_with`, and keep the mark for connector writes, relay and mail. The operator decides.

### X-13. The confidential reader grant and the refused document kinds are current text in the older spec and withdrawn by decision in the newer one, which says the withdrawal is made by an amendment it does not make.

Chapter: Private, internal and confidential

- **One text:** 121/6#2, 121/6#4, 121/6#5, 121/6#6, 121/6#8, 121/4#5, 121/11#8
- **The other:** 141/8#9 (withdraw S3), 141/1.1#5, 141/2.6#6 (nothing is left out for a mark)
- **Proposed:** Treat it as withdrawn, as LABEL-39 does, and have the operator confirm it when approving this chapter, because the amendment itself is not in the sources.

### X-14. The administrator's Council and planning duties

Chapter: Roles, manifests and the registry

- **One text:** Council parliamentarian, delivery methods, dependency sequencing, with skills work-breakdown-structures, critical-path-sequencing and council-parliamentarian [067/1#4, 067/1#5, 067/1#6, 067/2#3, 067/5#3, 067/5#4, 067/5#5]
- **The other:** agents/administrator/AGENT.md (citing specs/124 section 4): sequencing belongs to the strategist, task breakdown to the orchestrator, and this role referees no debate; its only skill is workspace-administration. The catalog has no council-parliamentarian skill and authorizes the other two for the orchestrator and the strategist.
- **Proposed:** Follow the later manifest: delete ROLE-47, and reduce ROLE-48 to 'does not vote and breaks no tie'.

### X-15. Path containment against the operations Tier 2 is for

Chapter: Roles, manifests and the registry

- **One text:** A target path outside DELPHI_HOME and the registered project roots is refused before any card [069/2#4]
- **The other:** Tier 2 covers delphi project init and delphi bundle add <path> [069/4.2#3], whose usual target is a new folder that is not registered yet, or a bundle folder elsewhere
- **Proposed:** Let the card show the outside path instead of refusing it for these two actions, or say that the operator runs them.

### X-16. Whether amendment 107-A4 (duty defaults, retired roles) is approved

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** The spec's banner says 107-A4 is PROPOSED, not approved [107/0#4]
- **The other:** The heading and status line of section 12 of the same spec file say APPROVED by the operator on 2026-12-16 (PR #1266), and the rows are in route_any.rs (DUTY_DEFAULTS). That status line is not among this chapter's sources.
- **Proposed:** Treat it as approved, as the chapter does; the banner is stale. The operator confirms.

### X-17. Whether a changed built-in theme pack waits for ratification on update.

Chapter: Names, badges, headers and personas

- **One text:** On `delphi update` a changed built-in pack is staged like any constitutional change [001/6.4#2, 001/6G.1#13]
- **The other:** GOVERNANCE.md §5.7: the operator running `delphi update` themselves is their approval of the files the signed release ships, exactly as shipped; only customized files wait.
- **Proposed:** Follow GOVERNANCE: an unmodified built-in pack applies with the update; a customized one is staged.

### X-18. Whether spec_commit may write a governed path

Chapter: What a role's worker may read and write

- **One text:** REACH-98: the daemon operation spec_commit, called by the builder, commits text under specs/** [107/12.2#31, 107/12.2#34]
- **The other:** REACH-65 and REACH-66: every dispatched operation that can change a governed file, except propose_spec, is a generic write tool and is denied every governed path [126/16#8, 126/16#10]
- **Proposed:** If the bound commit is kept, name spec_commit as a fourth route class with its own validator; otherwise the guard denies it. If it is dropped (see theater), the conflict goes away.

### X-19. What happens when a spec's base on main changed before the merge

Chapter: What a role's worker may read and write

- **One text:** Changed base spec bytes detected before the call publish nothing [126/15#47, 126/15#50]
- **The other:** When main gained an unrecorded edit to the file, the merge succeeds and nothing is recorded for it [126/18#5, 126/18.1#6]
- **Proposed:** Choose one. The later text (126/18, 2026-12-21) reads as merge, record nothing and say so. Then limit the pre-check refusal to merges that name a spec approval.

### X-20. Who commits the architect's text today

Chapter: What a role's worker may read and write

- **One text:** The builder owns committing it, and the orchestrator writes only mission notes, handoff records and approval lines [107/12.1#4, 107/12.4#3, 107/12.6#2]
- **The other:** While the bound commit is off, the builder never edits specs/** and the operator's own session commits [107/12.2#15]; any role may be the scribe [157/3#3, 157/3#4]; the status block of 157 names the orchestrator as scribe [157/0#2]
- **Proposed:** Say plainly that the session the operator is in commits, labelled as Scribe. Correct the orchestrator manifest, which sends the commit to a builder that must refuse it.

### X-21. Is the project-pointer amendment (062-A2) approved?

Chapter: Where agents run, and the MCP server

- **One text:** Proposed, not approved; no slice may be claimed (062/0#5, 062/17#3)
- **The other:** The amendment's own section in the worktree, specs/062 section 3.3.1, records operator approval on 2026-12-16 (PR #1264). Its slices also appear in 062/11#17 and 062/11#18, and mcp_host.rs already uses crate::scope::Admission and mcp_roots
- **Proposed:** Take the section's own record: approved. The chapter marks the pointer section approved. Fix the two stale lines.

### X-22. What happens to private or close-source material a host proposes

Chapter: Where agents run, and the MCP server

- **One text:** It never reaches a Delphi tool without the operator's say for that item, and a private item gets a refusal text, not a write (098/12#13)
- **The other:** A rung-3 or unverified proposal is stored private with no approval step (098/12#17, 098/16#11, 098/16#13). context/invariant-enforcement.md says the store-private form is what was built, and that no test covers propose_note or handoff_put
- **Proposed:** Keep store-as-private, which matches the operator's direction not to restrict what flows in; decide separately what propose_note and handoff_put do.

### X-23. Two different fixed texts for the same skew notice in the session brief.

Chapter: The plugin, the launch path and delphi connect

- **One text:** One line that names versions and hosts and gives an update command: `Delphi versions differ: program <v>, <host> plugin <v>... Run delphi connect <host> --update.` [157/5#3]
- **The other:** The startup stderr and session_brief notice use fixed text with no version, path or host name, and must not name an update command [074/14#102, 074/14#103, 074/14#104, 074/14#107, 074/14#111]
- **Proposed:** Keep the later 157 line for the brief, with versions shown only after the strict parse of 074/14#105, and keep the fixed text for startup stderr only. The operator should confirm; amend AC-13 to match.

### X-24. What happens when the host has only a destructive deregister, or when files were kept.

Chapter: The plugin, the launch path and delphi connect

- **One text:** If the recheck passes, run the host's deregister; the host's commands also run when recorded as file-preserving [074/14#72, 074/3#14]
- **The other:** If the recheck fails, or the host has only a destructive deregister, run the disable instead; a kept file fails the recheck even for a file-preserving deregister [074/14#71, 074/14#73]
- **Proposed:** State it as a table: nothing kept means deregister, whichever kind; something kept and a file-preserving deregister means deregister; something kept and a destructive one means disable, else leave it with the command.

### X-25. The removal procedure describes Delphi unlinking files itself, but in the code `connect --remove` for Claude Code and Copilot CLI only runs the host's uninstall and marketplace-remove commands and then prints 'Nothing is rolled back.' on failure.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/14#50, 074/14#56, 074/14#61, 074/14#16]
- **The other:** crates/delphi/src/connect_run.rs, fn remove
- **Proposed:** Say which hosts the file procedure governs (probably the file hosts only) and mark it as not in effect for the marketplace hosts.

### X-26. Whether the writer has a worker file on Antigravity (and on Copilot).

Chapter: What differs by host

- **One text:** 147/2.4#10, 147/2.4#18, 147/5#8: 12 workers, the writer inheriting the session's tools.
- **The other:** Code mcp_hosts.rs WRITER_WORKER_HOSTS is empty and RETIRED_WORKER_ROLES holds the writer, citing specs/107 section 12.3: no host gets a writer worker file. The code comment gives the reason: no host's file can be held to propose_kb_page without propose_kb_entry. ecosystem/README.md still says twelve workers.
- **Proposed:** Take the later rule: 11 workers, no writer file on any host, stated once in packs-and-hooks. Then correct HOST-77 and HOST-89 and the generated README text.

### X-27. Whether the Claude-format plugin works on Copilot.

Chapter: What differs by host

- **One text:** 110/1.2#2: rejected for all hosts, because Copilot and Codex get tool names they do not have.
- **The other:** 148/3#6, 148/4.0#2: Copilot loads it and it is the plugin for Copilot.
- **Proposed:** 148 wins for loading. The tool-name problem is still real: a code comment in mcp_hosts.rs records that Copilot ignores the plugin's disallowedTools line, so a worker meant to be read-only holds the shell and edit tools. Decide whether that is accepted.

### X-28. Whether a host hook may block or deny

Chapter: Role packs, worker files and session hooks

- **One text:** No hook approves or denies anything, or blocks a prompt, a tool or a stop (105/1.1#2, 105/1.1#3, 105/8#6)
- **The other:** The code answers subagent-stop with Claude Code's block for an unfinished builder, and pre-tool with web_fetch_block for a WebFetch to a rejected host (crates/delphi/src/hook_cmd.rs, citing spec 135 §16.4 and spec 098 §20.11 F2)
- **Proposed:** Limit the rule to the hooks of this chapter, as PACK-94 does, and name the two exceptions with pointers to their chapters.

### X-29. The reminder to leave a summary: which prompts are counted, and whether it can still appear

Chapter: Role packs, worker files and session hooks

- **One text:** The counter goes up on every prompt, whether or not it holds an @ (105/5#5, 105/12#6)
- **The other:** Only operator turns count (157/2#22), and with no authoritative mapping every turn is unknown (157/2#9, 157/2#10), so on such a host the reminder never appears and every typed mention gets the neutral line
- **Proposed:** Let unknown turns count toward the reminder, or accept that it disappears on unmapped hosts and say so.

### X-30. Compact pack ceiling: pin plus 10 percent, or the size before the last compaction

Chapter: Role packs, worker files and session hooks

- **One text:** Each role's compact pack is held at its pin plus 10 percent (106/10#6, 156/1#5)
- **The other:** Every compact pack except the orchestrator's is at most its pre-A9 size, and the orchestrator's is at most 27,556 (106/18.10#8). The code asserts both, so the builder and writer have no headroom and the 10 percent never matters
- **Proposed:** Treat the pre-A9 comparison as a one-time check of that change and retire it, keeping pin plus 10 percent and the hard cap.

### X-31. Whether a harness seat has Delphi's tools

Chapter: Choosing a model, and failing over

- **One text:** A subscription harness has none of Delphi's tools; the role answers in text (002/4.1#26)
- **The other:** The contents list gives the harness tool bridge its own place in 'Access, credentials and the tool bridge', and route.rs admits an agy seat to mutating roles through mutating_harnesses (specs/020 §8.7)
- **Proposed:** State here only that a harness seat without Delphi's tools is shown and not asked about, as ROUTE-48 does, and let the access chapter say which seats have tools. Confirm the wording against spec 020.

### X-32. Which harnesses may serve a role that writes

Chapter: Choosing a model, and failing over

- **One text:** A harness has an approval bridge only if it is claude (002/4.1#16); agy has no permission bridge (002/5#5)
- **The other:** route.rs, RouteRequest.mutating_harnesses: an agy seat whose gate has been seen to hold for the installed version may serve a mutating request (specs/020 §8.7)
- **Proposed:** Change ROUTE-41 to: an approval bridge, or a gate proven for the installed version. The carriers chapter should own the list.

### X-33. Whether a stale source gives null figures or usable ones

Chapter: Quota meters and session spend

- **One text:** A stale source's numbers are null, never a figure (149/10.2#3, 149/10.9#5).
- **The other:** A stale checkpoint still gives host_total, lower_bound and breached: true (149/10.5#4, 149/10.9#23), and the policy estimate uses rows and checkpoint 'whether or not the checkpoint is live' (149/10.5#18, 149/10.9#25). An idle session with no call for 15 minutes would also lose all its figures although nothing changed.
- **Proposed:** Say that stale figures are shown with their age and marked stale; only missing and unreadable sources give null. Keep 'false needs a live checkpoint'.

### X-34. What one row with a bad created_at does

Chapter: Quota meters and session spend

- **One text:** A value that does not parse, or lies in the future, makes the whole answer invalid_time with null figures (149/10.2#3, 149/10.9#13).
- **The other:** A row that does not parse is counted in invalid_time_rows, the other figures stay, and breached is null with reason invalid_time_rows (149/10.2#4, 149/10.5#6, 149/10.9#23).
- **Proposed:** Keep the per-row count for bad rows. Use the invalid_time error only when no valid row time remains.

### X-35. Whether a Council seat on a harness has tools

Chapter: Access, credentials and the tool bridge

- **One text:** 009/7#14, 009/7B#7, 009/9#17, 020/6#3: Council seats run without tools
- **The other:** 020/8.4#3: a Gemini Council or red-team seat reads the project through Delphi's tools
- **Proposed:** Settle in the Council chapters which rounds have read tools, and make ACCESS-46 point there. The chapter states the tool-less rule.

### X-36. Whether launch is refused when the worktree holds an L0 file

Chapter: Access, credentials and the tool bridge

- **One text:** 009/7#16, 009/7B#10, 020/5#4: launch is refused if the clamp is L1 or lower
- **The other:** 009/9#14: an L1 file causes refusal, but vendor/** at L0 clamps the span to L0, which implies that it launches
- **Proposed:** Decide in taint-and-launch whether vendored L0 files refuse or clamp. As written, any project with vendor/** could never launch. The L0 half of the test is left out of the acceptance table.

### X-37. Whether failover may cross model families

Chapter: Access, credentials and the tool bridge

- **One text:** 009/5#4: failover never crosses families
- **The other:** 009/5#5: a family declared last is reached last, so a local model takes over when the paid endpoints are spent. The [routing.pool] text in config.example.toml also orders models of several families.
- **Proposed:** Say that a span in progress never crosses families, while a new assignment may use the next family in the pool. The routing chapter should own the wording.

### X-38. The shape of a connector's login configuration

Chapter: Access, credentials and the tool bridge

- **One text:** 010/3#3: [connectors.<name>] carries auth, client_id, client_secret, scopes and redirect_port
- **The other:** crates/delphi/config.example.toml: a connector names login = "google" and identity = "google", and the OAuth client is in [auth.google] with flow = "loopback_pkce". Pins are made with `delphi connectors pin drive`.
- **Proposed:** Rewrite ACCESS-116 from the shipped config, which also fits one Google login shared by three connectors.

### X-39. Whether Copilot can be a Builder

Chapter: The carrier contract and each CLI

- **One text:** No Builder on Codex or Copilot, both stay readers (132/1.1#3); a Builder is refused (051/7#4). docs/guides/model-access.md also says 'never as a Builder'.
- **The other:** 132/17.1#3 speaks of an ACP seat as 'a Copilot Builder', 132/17.2#2 gives it edit and create tools, and crates/delphi-engine/coverage/copilot.cov says 'a Builder `--acp`'.
- **Proposed:** State that a Copilot Builder exists over ACP only, and whether it is enabled today or waits for a conformance record; then correct the guide.

### X-40. Kimi and MAI as families

Chapter: The carrier contract and each CLI

- **One text:** They resolve to 'unknown' and never count; recommendation OD-5 is 'not now' (132/5.1#2, 132/8#7, 132/14#6, 132/2#12).
- **The other:** docs/reference/config.md says the shipped family table names claude, gemini, openai, kimi and mai, and the guide says delphi setup offers copilot-kimi and copilot-mai.
- **Proposed:** The code reflects a later decision that is not in these sources. Make kimi and mai families here and close OD-5.

### X-41. What is built

Chapter: The carrier contract and each CLI

- **One text:** 132/0#2 'Nothing is built'; 046/0#4 'Nothing here is built'; the slice tables show most work as open.
- **The other:** The manifests, config reference and guide show built: per-family endpoints, catalog cache, cost class, fractional premium requests, [seats] spread, Copilot L1 flags (C8), ACP confinement (C10), Codex exhaustion parsing (X1). I found no evidence either way for the JSON-in-text fallback (C5) or the full conformance probe (C6).
- **Proposed:** Check C5 and C6 against the tracker before approval and mark them. The chapter leaves them unmarked.

### X-42. The default of [bridge.jobs] pages.

Chapter: The turn loop, context and single-turn calls

- **One text:** 'auto' for every job (143/2.8#13, 143/2.8#14)
- **The other:** docs/reference/config.md gives 'manual' for pages, citing spec 144 §2.7 item 5
- **Proposed:** Use manual for pages and correct TURN-140; the pages chapter should own the reason.

### X-43. Round 1 is blind to earlier Council verdicts, but a Round 1 seat may search for them.

Chapter: The Council

- **One text:** Round 1 seats do not get prior verdicts unless the operator attaches them; earlier rulings are never shown in Round 1 [003/4.1#3, 123/9#4]
- **The other:** Round 1 seats keep kb_search [131/3.5#2], and kb_search returns Council records on purpose [123/15#9]
- **Proposed:** Leave Council records out of kb_search results for a Round 1 seat, or accept the hole and say so.

### X-44. The default foreign-seat budget

Chapter: Panels and seats from other families

- **One text:** Three foreign seats and 200K input tokens per task, 20 foreign seats per mission (091/9#4)
- **The other:** The keys are per Council or per call (104/5#4, 104/12#7), and crates/delphi/config.example.toml shows `max_foreign_seats = 1` and `max_foreign_tokens = 400000`, with no per-mission key
- **Proposed:** State one set of defaults from the code, and either drop the per-mission limit or say it is not built. PANEL-73 states the approved values for now.

### X-45. Scope of No Spec, No Build for outside projects

Chapter: The spec gate and the current set

- **One text:** The class table makes a spec mandatory for guiding any coding project outside Delphi (070/2#3, 070/7a#2), and that is the text in force.
- **The other:** The approved amendment makes it opt-in for outside projects in a host session (070/10#13 to 070/10#41), but it takes effect only after the charter sentence is ratified. In the worktree the brief's RULE_LINE (crates/delphi-engine/src/host_hooks.rs) and the specs_status rule (crates/delphi-engine/src/mcp_project.rs) are still unconditional.
- **Proposed:** Ratify the sentence in GATE-32 and build the slice, or decide against it. Then delete whichever half no longer holds.

### X-46. What evidence approves a spec above 153

Chapter: Writing and approving a spec

- **One text:** GOVERNANCE.md 1.3, the skeleton and skills/spec-authoring step 7 still accept any cited Council or witnessed Panel, or a waiver quoted in the status line (134/2.1#3, 133/2.3#7, 133/2.2#3)
- **The other:** Spec 153, approved, requires a cross-family red-team read or a full Council, a Panel only with the operator's words, and says a prose waiver no longer counts (153/1#5, 153/3.4#3). crates/delphi-engine/src/spec_review.rs does not exist and host_guidance.rs (lines 1-130 read) has no SPEC_REVIEW_RULE
- **Proposed:** State spec 153's rule as the operator's rule applied by hand now, and change the charter, skeleton and skill text together instead of waiting for the last slice.

### X-47. What the host gets when another family than the one asked for served the seat

Chapter: Red-team reads and cross-family review

- **One text:** The answer is returned with `family_substituted: true` and a first sentence naming the family (153/12.2#15, 153/12.6#4)
- **The other:** The answer is not returned as a cross-family answer: receipt outcome `model_mismatch`, seat `unanswered` (135/21#27, later). The live ask_family tool description states both.
- **Proposed:** Keep `model_mismatch` and `unanswered` as the one outcome. Say whether the text is still shown, labelled, and drop `family_substituted` or define it as a field of that outcome.

### X-48. The gate list differs between the specs and the committed file

Chapter: Merging to main

- **One text:** 094/20.4#3 lists the five plus deny.toml and the ratchet tests; the short notes 094/0#14 and 094/3.4#3 list only five
- **The other:** merge-gates.toml in the worktree also holds app/src-tauri/capabilities/** and app/src-tauri/tauri.conf.json, credited there to spec 138a OD-2 (operator, 2026-12-11)
- **Proposed:** Add the two app paths to MERGE-43 if the operator confirms the 138a decision; the file is the live list

### X-49. The cross-session-coordination skill still teaches the retired way to run cargo.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.2.7#22, 135/23.2.7#41 and 135/23.2.1#18: never start cargo and register it afterwards; the skill's step 3 points to the slot recipe, and its stale line that the merge lane is not built is corrected.
- **The other:** skills/cross-session-coordination/SKILL.md step 3 in the worktree: `nice -n 19 cargo test -j 2 ... &` followed by `forge heavy start --pid`, and 'the merge lane ... is not built yet'. The lane is built (crates/delphi/src/merge/lane.rs). The same three roles also hold load-aware-scheduling, which forbids every part of that pattern.
- **Proposed:** Rewrite step 3 of the skill to point at MACH-85 and drop the 'not built' line.

### X-50. AGENTS.md sends agents to the finisher for gates; the slot rules do not.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.2.7#15 and 135/23.7#33: agents run the gate block by hand under a slot; `cargo run ... -- forge finish --gates` was rejected as the route.
- **The other:** AGENTS.md 'Claim, then finish': `cargo run -q -p delphi -- forge finish --body` (add `--gates` to run the gates below).
- **Proposed:** The operator picks one. If the finisher is acceptable where the host already allows it, say so in the skill; otherwise remove the `--gates` hint from AGENTS.md.

### X-51. Where a kept page goes now that there is one runner

Chapter: Running a piece of research

- **One text:** 058/13#3, 058/13#4, 058/19#2, 058/20#4: a run writes page files to knowledge/web/, local/pending/web/ or the project's research/web/ by class and scope
- **The other:** 112/4#2, 112/4#3: the text goes to the library and nothing new is written under local/knowledge/web/. research.rs says the page-writing job is gone and the routing is applied only by the validator pass over held pages
- **Proposed:** State 058/13 as rules for existing files only (done in RES-136 to RES-139) and say plainly whether a Weak source in the library needs any hold beyond `noted`.

### X-52. Whether a run under the private-read mark is local

Chapter: Running a piece of research

- **One text:** 119/13.2#3: a marked session's run is local
- **The other:** 119/16#3: a marked session's own run searches as any other run does (119 section 15 item 1, outside these sources, replaces the first text)
- **Proposed:** Keep 119/16#3, as RES-27 does. Make sure the chapter that holds 119 section 15 agrees.

### X-53. Whether connector text may go into propose_kb_entry

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Host content, rung 3 included, enters the library like any other and is stored private [098/7.2#5, 098/7.2#6, 098/7.3#6]
- **The other:** What a connector returned is never put in a propose_kb_entry body [126/4#5], yet inner-ring material is 'recorded private' [126/5.4#2, 126/10#6]
- **Proposed:** Say which local call records a private source (the scout charter in the code uses record_research and capture_source) and limit the ban to calls that leave the machine. propose_kb_entry is a local write.

### X-54. Which tool returns host-found facts to Delphi

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Only propose_kb_entry [098/7.3#6, 098/7.5#9]
- **The other:** Code read: agents/scout/AGENT.md section 2 item 4 and the scout worker file hand research over with record_research and capture_source. The same charter's section 4 still says 'only through propose_kb_entry'
- **Proposed:** Update SRC-49 to the current hand-over tools and fix the charter's section 4

### X-55. What happens when valid_until passes

Chapter: The validator and the confidence ladder

- **One text:** The fact becomes contested or retired (040/23.3#2); retired includes 'past valid_until' (040/23.1#8) and 'expired' (052/3.1#9)
- **The other:** Moves to a visible 'review due' state, not to retired (052/3.4#3)
- **Proposed:** Use one rule for all claims: 'review due', still visible, queued for re-validation. Section 040/23 says it wins on conflict, but only over 040/7, 15.7 and 22. VALID-142 carries both.

### X-56. Whether one Primary source is enough for a plain fact

Chapter: The validator and the confidence ladder

- **One text:** One is enough (040/6.1#3, 040/7.2#4, 040/27#5)
- **The other:** A known source alone validates only the attribution, except for immutable, version-pinned artifacts or source-of-record statements; mutable, operational, security-relevant or action-guiding claims need corroboration (040/24#6)
- **Proposed:** State that 040/24#6 limits every single-source ratification, not only the known-source shortcut, and make the fact check enforce it.

### X-57. Whether material is held out of the index because of its source

Chapter: The validator and the confidence ladder

- **One text:** Nothing is held back from the library because of its tier (100/1.1#5); everything read is kept and indexed (040/18.1#2); weak claims are searchable (040/27#12)
- **The other:** Held research in local/pending/web and research/web is not indexed until the operator ratifies it, and then reads only 'noted' (058/14#2, 058/14#4)
- **Proposed:** Decide which holds. Indexing held pages as 'noted' at once would fit the ladder and the pointer-only search rule, and would remove a manual step.

### X-58. Whether text of a source with no licence can be refused by a bundle

Chapter: The library: sources, captures and pictures

- **One text:** Licence is a warning, never refused; the one hard refusal is a source flagged private (055/3.3#7, 055/7#4, 055/11.1#3)
- **The other:** A held source's body in a bundle or export is refused past 300 characters or the aggregate cap (142/2.5#7, 142/5#10); 055/7#6 and 055/10.1#5 also bar 'restricted bodies' from every channel
- **Proposed:** Say plainly that licence alone warns, but the body of a source whose rights are held is bounded at every exit. Drop 'never refused for licence' for held text and define 'restricted body' as held text.

### X-59. Private text in prompts to seats of another model family, and the values and default of [library] private_to_models

Chapter: The library: sources, captures and pictures

- **One text:** A private entry is never placed in the prompt of a foreign-family seat; the default is allow (055/10.1#3, 055/10.1#5)
- **The other:** The operator, 2026-11-25: private research may go to all configured model routes (142/1#7, 142/3#7). docs/reference/config.md: values all, allow, deny; default all, foreign families included
- **Proposed:** State the config reference (default all) in the sensitivity-labels chapter and point here. Remove the foreign-family bar.

### X-60. Default of the research switches

Chapter: The library: sources, captures and pictures

- **One text:** search_log, retractions, archive_fallback and citation_chaining default to false until an exit criterion passes (101/1.2#2, 101/8#3, 101/8#4, 101/8#5, 101/8#6)
- **The other:** docs/reference/config.md: retractions, archive_fallback and citation_chaining default to true, search_log is removed because every host research result carries its log
- **Proposed:** State the shipped defaults and drop the exit criterion wording and the search_log key.

### X-61. The excerpt and quotation bounds of 055 against held text

Chapter: The library: sources, captures and pictures

- **One text:** At most 4 KiB an excerpt, 10% or 16 KiB a source, 1 KiB on a page, and a restricted work is never reassembled (055/3.1#7, 055/12#4)
- **The other:** The whole text of a restricted page is kept by default, may be gathered into a page inside the library, and is bounded only at exits at 300 characters a run and 1,200 characters or a tenth in all (142/2.5#3, 142/2.5#7); scout and pinned excerpts are at most 300 characters (119/3#13, 142/2.3#11)
- **Proposed:** Keep one set of bounds, those of 142 at the exits, and retire the 055 bounds, whose purpose is gone when the full text is already held.

### X-62. A topic-page statement that contradicts a VALIDATED claim

Chapter: Pages: search, summary and topic pages

- **One text:** Only four hard lines fail a topic page and none concerns contradictions; only a contradiction with a noted claim is given an outcome (Contested) [144/13#7, 144/13#17]
- **The other:** A contradiction with a validated truth fails and is never shown; an unstated conflict fails the attempt [057/3.3#4, 144/2.3#18]
- **Proposed:** Decide it in PAGE-87. The code marks it `failed verification` and publishes (library_page_validate.rs, classify_units). Either adopt that, or make it a fifth hard line; publishing against a validated record is the weakest point of the marks design.

### X-63. Private material on a topic page

Chapter: Pages: search, summary and topic pages

- **One text:** No private record is on a page; private material fails it [144/13#10, 144/13#36, 139/1.1#2]
- **The other:** A page's label may be private, a page that paraphrases private material is private, and pages wait only for the last label slice to lift the exclusion [144/2.7#7, 139/1.1#2]
- **Proposed:** State whether the label slice has lifted the exclusion. If it has, hard line 3 should refuse only rejected material and let the label guard the exits. The operator already allowed private research on local pages [139/1.1#2].

### X-64. Whether a search may refresh the index before answering

Chapter: Search and retrieval

- **One text:** No reader refreshes; a search never starts a sync; the daemon is the only writer. [064/2#4, 064/3#4]
- **The other:** Every search first brings the index up to date, including the CLI's `kb search` [004/3.7#3]; `host.search_kb` refreshes first, bounded at 2 s [109/3#2].
- **Proposed:** Settle one rule: the daemon may refresh before an operator or host search, agents never trigger one. Say explicitly whether `delphi kb search` writes the index itself when no daemon runs, since it is then a second writer. The chapter splits the rule by caller (RETR-26 to RETR-28).

### X-65. How much a span starts with, and which spans

Chapter: Search and retrieval

- **One text:** At most 3 passages, one per document, 1,500 characters; root spans only; off for child spans. [064/4#3, 064/9#10]
- **The other:** Code (retrieval.rs START_PASSAGES=6, START_CHARS=4000, START_PER_DOC=2, configurable by `[retrieval] start_passages` and `start_chars`; child spans always ask), citing specs/116 section 4, which is not in this chapter's sources.
- **Proposed:** Take the numbers and the child-span rule from spec 116 and correct RETR-91 and RETR-92, or point to the chapter that carries 116 section 4.

### X-66. Whether host notes and session summaries become provisional notes or stay only staged

Chapter: Agent memory

- **One text:** propose_note and record_session_summary are sources of the provisional tier, kept in local/memory/provisional [116/2#3]
- **The other:** propose_note and record_session_summary stay L0-staged [108/12#2], approved later (2026-12-16)
- **Proposed:** Say both plainly: they are stamped L0 and, with the tier on, also kept as provisional notes that only an explicit search finds. Confirm with the operator.

### X-67. Whether the app may take a lesson typed from nothing

Chapter: Learning and teaching

- **One text:** LEARN-52: app.lesson_teach is not in the first cut and waits for its own red-team pass (129/5.1#4, 129/10#4, 129/18#11)
- **The other:** crates/delphi/tests/app_grants.toml lists app.lesson_teach under `review`, citing spec 138b section 2.3 C2: it stores what the operator typed, accepted at once in workspace scope
- **Proposed:** If 138b C2 is approved and later, replace LEARN-52 with its rule and point to the app-actions chapter

### X-68. Whether rules can be accepted in the app

Chapter: Learning and teaching

- **One text:** LEARN-62: rules and skills are not accepted in the app in v1; they stay at a terminal (129/6#8)
- **The other:** app_grants.toml lists app.retro_accept and app.retro_reject under `review`, bound by the daemon's hash (138b C2)
- **Proposed:** Keep the terminal-only text for skills at most; let the app-actions chapter state how rules are accepted

### X-69. The names and scope of the `review` grant's methods

Chapter: Learning and teaching

- **One text:** app.cards_list, app.card_show, app.card_keep, app.card_wrong, app.lesson_unteach (129/10#4)
- **The other:** app_grants.toml `review` holds app.digest_review, app.retro_accept, app.retro_reject, app.lesson_unteach, app.lesson_teach and the pending and decision methods; none of the four card methods is there. Its lists sit under `private` (app.rules_list), not `read` as 129/10#4 and 129/7#3 say
- **Proposed:** Decide whether the lesson-card inbox is still to be built or was replaced by 138b C2, then keep one method list in one chapter

### X-70. Whether private passages are part of a golden-set run

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/2.1#12 and 140/3#5: private and internal passages are in the set, and the eval reads the operator's view, private passages included
- **The other:** 140/10#8 (later amendment): private material is withheld in both views; kb_eval.rs says the same
- **Proposed:** The chapter follows the later amendment. Decide what happens to a case whose only passages are private: it can only miss, which lowers every score for a reason that is not ranking. Leave such cases out and count them, or add an operator view that admits private text.

### X-71. Whether a history purge leaves prompt text behind.

Chapter: Records of work, artifacts and documents

- **One text:** No residual prompt or reply text anywhere under the Delphi home, event logs included [102/11#8, 102/7#8, 102/14#7]
- **The other:** docs/reference/config.md, [history] row: 'the mission logs keep prompts after a purge'. The artifact prompt log is also kept [102/3.5#5], which is stated as an exception in 3.5 but not in invariant 7.
- **Proposed:** Decide which is true and say it in one rule and in the purge output: name every place that still holds the prompt (mission logs, artifact prompt log), or erase them.

### X-72. Whether the session-level outcome exists as a base for the exchange outcome.

Chapter: Records of work, artifacts and documents

- **One text:** The outcome slice is not buildable until the operator answers Q-1, and may be dropped [084/0#2, 084/1.2#2, 084/10#3]
- **The other:** The later approved spec reuses that type and keeps 'the one-per-session rule' for the session-level outcome [102/0#2, 102/3.1#7, 102/10#3, 102/11#3]
- **Proposed:** Ask the operator Q-1 again. Suggested: keep the type for exchange records and drop the session-level argument.

### X-73. What the app may start and do

Chapter: The daemon, one per workspace

- **One text:** The app starts only `delphi daemon where` and `open`/`xdg-open`, the gate lists exactly four sites, and answering and typing stay at a terminal (136/3.8#2, 136/6#26, 130/1.1#2, 136/3.7#2, 136/1#9)
- **The other:** 136/13.1#7 has the app send turns; spawn_sites.toml lists a Start site (app/src-tauri/src/start.rs) and three in lib.rs, five in all, citing spec 138a
- **Proposed:** Let driving-from-the-app own Start, answers and turns. Restate DAEM-83, DAEM-67 and the gate check so that they match the merged code

### X-74. Whether editing governed files can ever be an app grant

Chapter: The app's boundary, key and grants

- **One text:** 120/5#10: merging, releasing and editing governed files are not on the list and are not candidates (APPB-11)
- **The other:** Code: the `ratify` grant in crates/delphi/tests/app_grants.toml previews and applies a change to a config.toml key or a governed file (citing specs/138b §19.9 and GOVERNANCE §5.7 v0.10)
- **Proposed:** Narrow APPB-11 to merging, releasing, specs/, pairing, grants and gate-path merges, as the ratify grant's own comment says.

### X-75. Whether the release checksum file is signature-verified

Chapter: The app's boundary, key and grants

- **One text:** 120/14#29: at approval the app reads the release's signature-verified checksum file, 'the one §13.2 already checks'
- **The other:** 120/13.2#4: the only checks are the SHA-256 against the .sha256 asset and --version; there is no attestation check in the code
- **Proposed:** Say 'the release's checksum file' until release signing is live, and do not call the digests authenticated.

### X-76. Who reads and records the approved digests

Chapter: The app's boundary, key and grants

- **One text:** 120/14#29: 'the app' reads the checksum file at approval
- **The other:** 120/13.2#3, 120/13.2#5 and 111/2#10: the app sends no parameter, loads nothing from the network, and everything in the call is made by the daemon
- **Proposed:** Write that the daemon reads and records them.

### X-77. Whether app methods that start or change work need the driver seat

Chapter: The app's other actions and hardening

- **One text:** 138b/2.1#5, 138b/3#20, 138b/5#3 and 138b/18.2#20: such methods are on SEAT_ONLY and FENCED, refused without the seat
- **The other:** crates/delphi-core/src/seat.rs and crates/delphi/tests/app_grants.toml: no app.* method is on either list, citing specs/138a section 13.2 and specs/136 section 13 item 3 (the app never drives); neither text is in this chapter's sources
- **Proposed:** Take the no-seat rule if 138a section 13.2 is the later approved text. Then rewrite ACT-28, drop the seat column in ACT-23 and the seat check, and point to Driving work from the app.

### X-78. Whether the app may change settings

Chapter: The app's other actions and hardening

- **One text:** 138b/2.3#2 to 138b/2.3#7 and 138b/3#5: a settings grant with app.settings_set, app.settings_accept, app.settings_dismiss and app.session_solo for narrowing moves
- **The other:** 138b/18.2#12 and 138b/18.2#8: Settings changes nothing, those rows stay at a terminal and app.setting_proposals is not built. The gate file has no settings grant, but has a ratify grant whose app.ratify_preview and app.ratify_apply change config.toml keys from the app
- **Proposed:** Retire the settings grant and ACT-95 to ACT-98 if ratification in the app covers the same keys; keep settings_narrow::allowed for delphi chat

### X-79. Who may resolve a decision.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Only a console or relay client [044/1.3#7, 044/6.1#2, 044/10#2]
- **The other:** The app answers decisions and Councils itself [138b/19.5#6, 138b/19.6#5, 138b/19.17#9]
- **Proposed:** Say "only an operator surface: a console, a relay, or an app key holding `answer`", and keep the ban on agents, briefs, readings and timers.

### X-80. How a terminal allows a card: a typed y, or a 4-character code printed on the card.

Chapter: delphi chat and retiring the console

- **One text:** y or yes allows; prompt strings 'allow? [y/N] a = similar, s = this session, d = details' and, on Red, 'allow? [y/N] d = details' (146/2.2#8, 146/2.2#9, 146/2.2#10, 146/6#4)
- **The other:** 146-A7: a card chat can allow carries a 4-character code, and typing the code allows it (146/0#11). The code (chat.rs card_prompt, card_input) and spec 146 section 19, approved 2026-12-19 and not in this chapter's sources, say y again, defer the code, change the prompt to 'allow? y = allow (a = similar, s = this session, d = details, Enter = deny, \ sends a line as chat)' and make a leading backslash send a line as chat.
- **Proposed:** y governs, with the section 19 prompt words. The chapter states y and leaves the exact words, the backslash and the input boundary to approvals-and-cards. Check that that chapter carries sections 18 and 19.

### X-81. Whether ratifying and changing settings can be done in the app.

Chapter: delphi chat and retiring the console

- **One text:** /ratify, settings changes, pace, solo and budget changes stay at a terminal; off-list settings have no app path by design; the app's Settings view is read-only (146/5.1#25, 146/5.1#28, 146/12.2#58, 146/14.2#5, 146/14.4#6, 146/16.1#8)
- **The other:** The contents list has an app-settings chapter for changing every config.toml key and ratifying staged changes from the app, and GOVERNANCE 5.7 allows ratifying in a paired app that holds the ratify grant.
- **Proposed:** The later app text governs what the app may do. The checklist rows stay true as terminal places that count for the gate, and the chapter says only that. Decide whether rows 21, 24, 41 and 43 should now name the app too.

### X-82. What mission-auto allows

Chapter: Frozen: the console and narrator windows

- **One text:** Additionally only dependency installs pinned in a committed lockfile (005/3.1#11)
- **The other:** The note the console posts says 'Amber actions run without asking this mission' (005e/10.3#2, 005e/10.3#3)
- **Proposed:** The operator is told something wider than the rule. Settle the scope in approvals-and-cards, then correct whichever text is wrong.

### X-83. The blanket retirement of the thread design

Chapter: Frozen: the console and narrator windows

- **One text:** All of 005g is marked superseded, 'read what follows as history' (005g/0#1)
- **The other:** Its daemon half is described as built (005g/4) and is still in the code: crates/delphi-engine/src/thread_nudge.rs and thread.named in observe.rs
- **Proposed:** Keep FCON-94 to FCON-100 as live daemon rules, and move them to the-orchestrator and quota-and-spend before ui/ is deleted.

### X-84. Whether an external link to a host that is not on the operator's lists can be opened

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 029/2#9 and 029/4#9: enter on an external link opens it in the browser with no further confirmation; 043/6.2#2: a link to anything outside the archive is opened by the system browser on request
- **The other:** 043/3.4#2: links to hosts not on the operator's allow lists render dim and cannot be followed. ui/src/archives.ts does this and answers 'seen, not read: that address is not on your list'
- **Proposed:** Let the operator's enter open it. Delphi fetches nothing, and the address is shown first. Keep the 'not on your list' words as information. See the theater entry.

### X-85. Which second-tier evidence install.sh accepts when there is no verified attestation

Chapter: Releases, install and update

- **One text:** 076/3.3#4: tier 2 runs the unpacked build's `delphi release status` and accepts `signed by`
- **The other:** install.sh in the tree has no such tier: without gh it looks the build record up on api.github.com and reads its statement (repository, release.yml, tag) without a signature check; with no record it stops, unless DELPHI_SKIP_ATTESTATION=1; it does not run the program before a check passes
- **Proposed:** Rewrite INST-54 to the code's order (verified attestation, looked-up record, skip) after finding the spec that approved it; the code's version avoids running an unchecked program

### X-86. Whether an unsigned release may be installed

Chapter: Releases, install and update

- **One text:** 006/2.2#5, 006/4#2, 006/3.4#4, 006/3.7#7: the installer and updater verify an Ed25519/Minisign signature and refuse unsigned builds unless --allow-unsigned-dev-build
- **The other:** 036/7#2, 036/2#6, 036/8#3: signed or not, a release from the originating repository installs; refusal is opt-in with --require-signed
- **Proposed:** 036 is later and decided by the operator; the chapter states it. Retire .minisig and --allow-unsigned-dev-build

### X-87. Approval of a changed GOVERNANCE.md on update

Chapter: Releases, install and update

- **One text:** 006/3#4 exception and 006/6#5: never fast-forwards silently, always a Red-tier approval with the diff
- **The other:** 006/3.7#3, 036/2#4: running the update, or the signed start-time refresh, ratifies it
- **Proposed:** Keep 3.7 and 036; retire the exception and its test, and check GOVERNANCE.md section 5.7 says the same

### X-88. Whether the pinned admin must be active in the pinned epoch or at the head, and whether a moved head breaks joining

Chapter: Xenia: federation, trust and records

- **One text:** 011/3.3#4: active in the pinned epoch; a later roster change does not break joining. 011/10#32 agrees.
- **The other:** 011/10#6: a chain whose head hash differs from the pinned one is refused, and the pinned admin must be active at the head.
- **Proposed:** Keep 011/3.3#4 (written into XEN-35) and drop those two parts of test 5. Decide whether an admin removed after the pin should at least warn.

### X-89. Whether all of a compromised key's hiding acts are void

Chapter: Xenia: federation, trust and records

- **One text:** 011/8.2#2: after rotate --compromised, records, endorsements and tombstones are all void; nothing the old key signed has standing. 011/10#19 agrees.
- **The other:** 011/3.4#5: an endorsement withdraw or dispute by a non-active DID still takes effect, and voids_tombstones removes the exception only for that DID's tombstones.
- **Proposed:** Make the flag, or the compromise state, void the DID's endorsement withdraw and dispute too.

### X-90. Whether something federated can be unsigned

Chapter: Xenia: federation, trust and records

- **One text:** 011/13.4#4, 011/13.5#5, 011/13.2#9: the federated tier is signed and checked against the roster, bundles included; anything else from outside is L0.
- **The other:** 022/3#15, 022/4.1#5, 022/7#4 and 007/3#10: an unsigned local bundle feeds the index at L2 because the operator added it.
- **Proposed:** Say that a bundle's way into the federated tier is the operator's add, with signing optional; keep the roster check for records only.

### X-91. How source_ceiling is set at publish

Chapter: Xenia: federation, trust and records

- **One text:** 011/5.1#7, 011/7.1#7, 012/2#3: stamped by the publishing daemon from the span's ceilings, carrying the draft's taint.
- **The other:** Code (xenia_action.rs, Action::build): a CLI publish always sets internal_generated, whatever the file's provenance.
- **Proposed:** Derive it from the file's provenance record, and cap at internal_generated only when there is none. Not checked further down the publish path.

### X-92. Effective tier for directory and archive bundles

Chapter: Org bundles: format, trust and use

- **One text:** Behavior is stamped L5 on add and knowledge can be raised to L5, for any bundle (024/3.4#2, 024/3.7#3)
- **The other:** A directory or archive bundle is treated as internal_generated in min(section tier, source ceiling), which taken literally caps both below L5 (024/3.5#2)
- **Proposed:** Say that the ceiling comparison applies to knowledge at its default tier only, or that a bundle with no stamped ceiling has none; the operator's add and raise are the approval of the bytes.

### X-93. Same-name skills or agents in two bundles

Chapter: Org bundles: format, trust and use

- **One text:** The higher order wins and the summary says which (024/5.2#6, 024/8#6)
- **The other:** The same skill or agent name in two bundles fails add unless supersession is declared (024/7.1#2)
- **Proposed:** Decide whether order applies only to a declared supersession; BUND-135 is worded that way so both can hold, but the source does not say it.

### X-94. Provenance levels bundle serve accepts

Chapter: Making bundles, and outside plugins and skills

- **One text:** Only unsigned, signed and known-publisher are served (025/10.2#6)
- **The other:** Store bundles have the levels member-signed and endorsed, both at L2 (027/10.4#5, 027/4.3#4), so a store bundle is not served; 027/10.4#12 lists only a 'hosted' serve of a store bundle as not built
- **Proposed:** Add member-signed and endorsed to the served levels; the reason for the filter is 'below L2'.

## Medium

### X-95. The Codex receipt value and sandbox mode.

Chapter: Security posture and authority invariants

- **One text:** Codex uses '--sandbox workspace-write' [137/4.3#3], and a carrier whose sandbox cannot reach the worktree, scratch and bridge is 'none' [137/4.3#5]; seats read and write their worktree inside the sandbox [137/8#17].
- **The other:** Every Codex seat is '--sandbox read-only' with its shell off, recorded as 'requested' and never widened [137/6#5].
- **Proposed:** Keep read-only as current fact (used in POST-61). Say that the worktree-write condition applies only to seats that are given write tools, or record Codex as its own case.

### X-96. What happens when a carrier's sandbox cannot start.

Chapter: Security posture and authority invariants

- **One text:** When the sandbox is not on, an unattended seat of that carrier still runs and the receipt says so [137/4.3#5].
- **The other:** Claude Code with failIfUnavailable refuses to start rather than run unsandboxed [137/6#5].
- **Proposed:** Say that 'still runs' covers a carrier with no sandbox or an unproven one, and that a Claude Code seat whose sandbox cannot start is a failed launch that names the cause and the 'never' setting.

### X-97. The red-team's list of kept boundaries is wider than the charter clause it cites.

Chapter: Security posture and authority invariants

- **One text:** The manifest attributes to section 5.13 'Delphi's other-family tokens and seats, and records later trusted or reloaded', and merges and spec status [001/6I#9].
- **The other:** The text of section 5.13 does not name those items [137/3#5].
- **Proposed:** Either add them to section 5.13 (operator ratifies) or word the manifest as 'section 5.13 and this list'.

### X-98. Unknown prices counted as zero.

Chapter: Security posture and authority invariants

- **One text:** Calls with an unknown price are excluded from totals and never counted as zero [093/5#3].
- **The other:** Ledger::totals, usage.get and the observer add them as 0 [093/9#11].
- **Proposed:** Fix the totals with a field for excluded calls. Until then keep the known-defect note in POST-103.

### X-99. Scope of deny hooks on harness seats.

Chapter: Security posture and authority invariants

- **One text:** Deny hooks run on 'every card the engine raises (including Red cards such as the merge)' [018/4#5].
- **The other:** They do not cover 'the CLI-harness paths that are already gated by the harness's own bridge' [018/4#6, 018/5#5].
- **Proposed:** Say plainly whether a card raised for a harness seat's native tool call meets the hooks. An operator who writes a freeze hook will expect it to.

### X-100. Whether charter edits and ratification are cards.

Chapter: Approval tiers, cards and answers

- **One text:** Edits to GOVERNANCE.md, REVIEW.md and heuristics.md, including ratifying staged proposals, are Red with a Red modal; a relay may deny such a card [008/4#6, 014/3#4]
- **The other:** Constitution and ratification changes are not approval cards today; they go through `/ratify` [014/10#3]
- **Proposed:** State that they are Red and answered by `/ratify`, and drop them from the relay table.

### X-101. Whether the app's composer words can allow a card.

Chapter: Approval tiers, cards and answers

- **One text:** Allowing is accepted with `app_button` or `tty_confirm` evidence [058/27.3#7]
- **The other:** The app composer's words form is unchanged, and `app_composer` stays an origin [058/27.3#3, 058/27.3#11]
- **Proposed:** Settle it in 'Driving work from the app' and correct the origin table to match.

### X-102. The merge boundary is called the console only, while later text gives the app's button full approval.

Chapter: Approval tiers, cards and answers

- **One text:** The console is the only complete boundary; a merge card is answered only at the console [014/10#3, 014/3#6]
- **The other:** The app's button approves where the terminal does not [058/27.3#27, 146/19.1#13]
- **Proposed:** Say 'the app or a terminal on this machine', in the relay's own messages too.

### X-103. Whether the symbolic-path wording is approved

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/3#4, 092/3#5, 092/3#6, 092/3#7 and 092/6#16 mark the S2d2a text `not ratified`
- **The other:** 092/6#7 and 092/10#3 record S2d2b as ratified on 2026-11-09, and its acceptance depends on the symbolic text and the snapshot pins
- **Proposed:** Ask the operator to confirm that the ratification covered the S2d2a wording, then remove the marks on UNAT-73, 74 and 82 to 86.

### X-104. What a fresh home holds and who makes it

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/2#5, 092/3#6 and 092/5#16: the daemon makes the home. GOVERNANCE §5.12 calls it an empty home the daemon creates, holding no operator configuration
- **The other:** 092/6#15: the launcher makes it and copies in the release and team layers and a rewritten configuration
- **Proposed:** State the built behaviour and correct the wording of GOVERNANCE §5.12 through its own ratification.

### X-105. The denial text in an authorized run is no longer true

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/10#3 admits that `authorized approval is not enabled in this build` misdescribes a daemon that does approve; run.rs `decide()` uses the same words
- **The other:** 092/10#3 and authorization_use.rs: a matching command is approved
- **Proposed:** Reword it to something like `this run's authorization does not cover this action`, still telling the model nothing about the manifest.

### X-106. What a span at the lowest trust may write

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 008/2.1#5: an L0 span has no worktree writes, by the table in specs/001 §5.2
- **The other:** GOVERNANCE §4.3: at `federated_peer` or lower a span keeps local writes, each marked with its taint
- **Proposed:** Keep the read-only rule as the watch's own rule, because the wake is unattended, and stop deriving it from the general table.

### X-107. The form of the script path in an authorized command

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/3#3 and 092/3#5: `/bin/bash <absolute script>`, with pinned files allowed in the protected store or a daemon-installed read-only location
- **The other:** 092/3#5 (S2d2a): a pinned file is `@snapshot/<rel>` and a resolved absolute path matches nothing. GOVERNANCE §5.12: the script lives in the read-only snapshot
- **Proposed:** Say that the script is always `@snapshot/<rel>`, and drop the other two locations until something uses them.

### X-108. single_call_harness = auto read as on for the talk-only turn

Chapter: Taint, provenance and launching a turn

- **One text:** 143/11#5: `auto` is not read as `on`
- **The other:** Code: Engine::talk_only_route in talk_only.rs replaces Auto with On; its comment says this is the operator's own turn, so a harness competes as any endpoint does
- **Proposed:** 143/11#32 lets the reason in the code show the amendment wrong. Ask the operator to choose: keep the code's reading and change TAINT-81, or fix the code.

### X-109. How a tainted child's result may enter a trusted turn

Chapter: Taint, provenance and launching a turn

- **One text:** 145/11#2: only as an operator-displayed item
- **The other:** 020/11#34 (approved 2026-12-20): it reaches the attended chat turn as labelled data, after the turn's ceiling is lowered
- **Proposed:** Keep the later rule for the attended chat turn and limit the 145-A3 sentence to the trusted planner. Reconcile with the planning chapter.

### X-110. State of the companion texts of 058/24.16

Chapter: Taint, provenance and launching a turn

- **One text:** 058/24.16#2 and 143/11#33: in force
- **The other:** 058/24.16#11 and 058/24.16#24: `it is not in force`
- **Proposed:** Treat them as in force: the approval line covers them by name. Check the approving-a-spec chapter does the same for 126 §15 rule 8.

### X-111. When an ordinary terminal yes is accepted

Chapter: Taint, provenance and launching a turn

- **One text:** 058/24.14#294 and 058/24.16#13: one key or a typed yes from a TTY with evidence approves
- **The other:** Code: delphi-engine/src/taint.rs (058 §28) refuses the terminal yes while an unsandboxed launch of this home is alive or in flight
- **Proposed:** 058 §28 is not in these sources. The approvals-and-cards chapter should state it, and TAINT-107 should then point to it.

### X-112. Refusals in chat

Chapter: What the orchestrator may read and plan from

- **One text:** No chat turn ends in a refusal; every case has an answer path (058/24.10#11)
- **The other:** Timers and widening settings are refused in a tainted turn, and a tool-holding child after an L0 or L1 read gets a refusal line with no card (058/24.19.3#21, 058/24.19.3#22, 058/24.20.8#4)
- **Proposed:** State AC-8 as 'the turn still gets a reply'. Decide separately whether the refused launch should become a card (see theater).

### X-113. What suspends a source entry

Chapter: What the orchestrator may read and plan from

- **One text:** Suspended when the sensor marks an item looks_hostile or asks_for_authority: true (058/24.15#72)
- **The other:** Suspended when an item does not pass inspection, which also covers kind unclear and an object that fails validation (058/24.15#87, 058/24.15#88)
- **Proposed:** Suspend only on the two hostile signals. An unclear item should just stay at its prior tier.

### X-114. What a replaced origin item does to an old copy or title.

Chapter: Private, internal and confidential

- **One text:** 141/10.1#7: copies made before an origin item is replaced are every mark, and after a relabel the old title still stays at every mark until a rebuild
- **The other:** 141/11#8, 141/11#18, 141/11#26: no fingerprint or version is compared, and the operator can lower a topic by name; 141/11.1#1 and 141/11.3#2 still require all the older checks to pass
- **Proposed:** Drop the replacement parts of the older check. This chapter keeps only the parts that still hold.

### X-115. Whether agents may search `private_text`.

Chapter: Private, internal and confidential

- **One text:** 121/11#11: an inside agent does not search sources kept as `private_text`, unchanged unless the operator answers otherwise
- **The other:** 141/1#7: models should have access to all of the knowledge base when operating as delphi agents
- **Proposed:** Ask the operator to confirm that the later words settle it, and lift the limit.

### X-116. Trust label of the seed knowledge files

Chapter: Roles, manifests and the registry

- **One text:** Seed files carry source_type: seed_curated and core_curated trust [063/1#6, 063/5#7, 067/4#2]
- **The other:** crates/delphi-engine/src/frontmatter.rs SOURCE_TYPES has no seed_curated value, and context/reference/strategy/case-studies-and-maneuvers.md carries source_type: internal_generated
- **Proposed:** Keep internal_generated and drop seed_curated and core_curated, unless the operator wants a separate label for shipped material; a new tier would have to be placed in the taint chapter.

### X-117. Skills the spec authorizes that do not exist in the skills catalog

Chapter: Roles, manifests and the registry

- **One text:** pipeline-scheduler, fleet-collaboration-metrics, agent-coaching, conceptual-synthesis, protocol-analyzer, frontend-performance-profiling, competitive-swot-analysis, competitive-recon, blind-spot-mapping, audience-code-switching [063/4.1#8, 063/4.2#4, 063/4.3#3, 063/4.5#4, 063/4.6#4, 063/4.7#5, 063/4.8#3]; persona-simulation [067/5#8]
- **The other:** skills/CATALOG.md lists none of them; it says SWOT was retired for advantage-analysis (specs/124 section 9) and persona-simulation is carried by cognitive-walkthrough
- **Proposed:** Drop skill names from this chapter and point to the generated catalog.

### X-118. What the assistant handles

Chapter: Roles, manifests and the registry

- **One text:** It triages communications, manages the calendar, and outbound writes raise a card [067/1#8, 067/1#9, 067/2#4]
- **The other:** agents/assistant/AGENT.md: it holds no calendar, mail or chat tool, works from text it is given or what a host's connectors return, and never sends, posts or changes anything
- **Proposed:** Restate as read and draft only; the host-worker-reach chapter holds connector access.

### X-119. State of the registry work

Chapter: Roles, manifests and the registry

- **One text:** 041/0#2 says nothing here is built
- **The other:** The bundle crate already validates [domains] and the registry keys (delphi-bundle/src/manifest.rs, registry.rs), and config.example.toml documents [routing] registry = flat (default) or auto and search_agent_registry. The same parser does not accept a top-level [extends] table, so extensions are not built.
- **Proposed:** Treat registry entries, domains and search as built and extensions as not built, as the chapter does. A check of the build state of the measures and of request_help is still needed.

### X-120. The name request_help

Chapter: Roles, manifests and the registry

- **One text:** A tool by which a role inside Delphi pauses and asks the orchestrator [041/5.6#3]
- **The other:** The MCP server's request_help is a host asking Delphi to run a role (host-first-and-mcp chapter)
- **Proposed:** Rename one before the inside tool is built.

### X-121. Where the administrative card, /solo, /quarantine and @ addressing live

Chapter: Roles, manifests and the registry

- **One text:** They are drawn in the Ink console [063/6#4, 069/4.2#7, 069/6#2, 069/8#7]
- **The other:** AGENTS.md: ui/ is frozen and will be deleted (specs/146); new operator features go to the app
- **Proposed:** State the behaviour without a surface, and let the app and chat chapters say where it appears. Check that each has a home before ui/ goes.

### X-122. Who may consult whom

Chapter: Roles, manifests and the registry

- **One text:** Only the orchestrator holds agent-dispatch [041/6#4]
- **The other:** Solo mode stops specialists from starting sub-consultations or peer queries [063/3.3#4], which assumes they can; the librarian may start domain readers [013/4#2, 013/2#9]
- **Proposed:** Keep I-1. Restate solo mode as 'no request_help and no extra dispatch while solo is on', and decide the librarian's readers when it is built.

### X-123. A role the operator defines

Chapter: Roles, manifests and the registry

- **One text:** A craft outside every role's scope needs an operator-defined role under specs/001 [041/1.1#2]
- **The other:** The manifest schema has a closed id list [001/2.1#2], overrides may only narrow [001/2.3#4], and a theme must name exactly the canonical roles [013/8#5], so there is no way to define one
- **Proposed:** Decide whether operator-defined roles exist; if not, remove the promise.

### X-124. The architect's charter points at a larger rethink that is not in the skill yet

Chapter: How the architect, strategist and other roles work

- **One text:** 124/20.7#5, 124/20.7#8: the AGENT.md line names spec-authoring's larger rethink, and the skill holds its text
- **The other:** Code: agents/architect/AGENT.md carries the line, but skills/spec-authoring/SKILL.md has no larger-rethink section, and agents/orchestrator/AGENT.md has no read list or finding ledger
- **Proposed:** Build A2-S1, or say in the charter line that the rethink is not available yet. METHOD-42 to METHOD-58 and METHOD-62 are marked approved, not built.

### X-125. Whether load-aware-scheduling will be granted to three roles

Chapter: How the architect, strategist and other roles work

- **One text:** 158/3.2#11, 158/5#7: remove the catalog's claim; no skill grant is intended; the skill stays on demand
- **The other:** Code: skills/CATALOG.md now says the skill's frontmatter authorizes orchestrator, builder and investigator and that 'their manifests list it with A9-L3', a planned grant from another spec
- **Proposed:** The claim 158 removes has already been reworded. Ask whether the A9-L3 grant still stands; if not, delete that clause.

### X-126. The 'Options considered' lint should be an error by now

Chapter: How the architect, strategist and other roles work

- **One text:** 124/7#4: a warning for one release, then an error
- **The other:** Code: spec-authoring says a missing section 'gets a warning now and will fail later'; 158/8#2 shows a repository test already fails main on any such finding, so in practice it blocks
- **Proposed:** Decide one state. Keeping it a warning would match the premise-check rule, which never becomes an error (124/20.2#2).

### X-127. Whether a staged note can reach a prompt before ratification

Chapter: How the architect, strategist and other roles work

- **One text:** 124/2#6 and 124/13#4: a note never loads into a prompt until the operator ratifies it
- **The other:** 124/18#4: an untainted staged note can be retrieved by a later span of the same role for about 30 days, labelled unreviewed
- **Proposed:** The later text wins and METHOD-13 and METHOD-14 say so. The source records that the operator was not asked about it: confirm this is acceptable.

### X-128. Whether the red-team runs code

Chapter: How the architect, strategist and other roles work

- **One text:** 124/4#10, 124/11#3: the red-team has no shell and asks the builder to run the code
- **The other:** toc.md: the red-team chapter covers review of a pull request with read tools and tests
- **Proposed:** Check METHOD-9 and METHOD-10 against the red-team chapter. If a cross-family review seat may run tests, say that the limit is on the role inside Delphi and in host workers.

### X-129. A given inquiry that also asks for a change must carry the No Spec, No Build line and gate lines, yet an inquiry never has them and is never told it needs a spec

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** split: true adds the software constraint, gate lines and done items [107/11.2#13]
- **The other:** Inquiry is always Level 2, 'no spec is needed and no build gate applies', and has no spec or gate line [107/11.2#33, 107/11.2#38]
- **Proposed:** Say that split: true overrides both, and give the split answer its own rationale text. The chapter adds only an exception pointer in ORCH-126.

### X-130. Whether a named role answers when the task is an inquiry

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** A role the operator names answers and leads the roster [107/8.2#12, 107/8.3#4]
- **The other:** In an inquiry the three reserved seats come first, at most two named roles follow, and further named ones are dropped [107/11.2#29, 107/11.2#30]
- **Proposed:** State the inquiry as an explicit exception, or let a named role lead when the operator names one.

### X-131. The open-inquiry output schema refuses the incomplete result it is meant to allow

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** A run that cannot finish Verify or Challenge says outcome: incomplete rather than passing with empty evidence [107/11.6#62]
- **The other:** The schema requires a challenge with at least one objection and at least one load-bearing source with check_result whatever the outcome [107/11.4#3, 107/11.6#60]
- **Proposed:** Apply those minimums only when outcome is complete.

### X-132. The duty matcher in code is stricter than the approved text

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** Strip code and quoted text, and drop only the clauses that hold a negation from a fixed list [107/12.5#20, 107/12.5#22, 107/12.5#26]
- **The other:** Code read in crates/delphi-engine/src/route_any.rs: any markup or quotation mark in the task, or a negation anywhere in it, disables every duty default, and the negation list also has stop, instead, rather, unless, except and cannot
- **Proposed:** Decide which is intended. The code is simpler and fails closed; adopting it means rewriting ORCH-34 and the text of ORCH-38.

### X-133. The bounded exemption against the no-spec line

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** A change of at most 2 files and 100 lines may be built without a spec [003/3.1#7, 003/3.1#8]
- **The other:** The briefing gives every software task a No Spec, No Build line that does not mention the exemption [107/2#8]
- **Proposed:** Settle in the spec gate chapter whether the exemption is still in force, then make the line agree.

### X-134. The routing directive in the envelope

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** The example has provider_preference, fallback_provider, fallback_model_tier and scaling_rationale, and falls back from one provider to another [001/4#3]
- **The other:** schemas/handoff-envelope.schema.json defines model_tier, model_family, tier_reason, thinking_budget_tokens, attempt_number and avoid_families, and says failover never crosses families
- **Proposed:** Take the schema's fields, and let the routing chapter settle failover between families.

### X-135. A pool face blinks to itself, although the text says none does and the lint refuses it.

Chapter: Names, badges, headers and personas

- **One text:** The mechanical blink replaces each eye with `-`; a face whose eyes already are `-` '(none in the pool)' is refused by the lint [087/3.2#4]; every blink differs from idle [087/6.1#4]
- **The other:** pool-08 has the face `-‿-` [087/4.1#11]. It is also the assistant's blink frame [087/3.1#9]. themes/greek/theme.md ships it, and agent_pool::validate has no such check.
- **Proposed:** Give pool-08 another face, or give it its own blink, and add the missing lint check.

### X-136. Hues of the validator and the messenger.

Chapter: Names, badges, headers and personas

- **One text:** Validator emerald, messenger orange [087/3.3#3]
- **The other:** role_look and avatar.rs use green `#22c55e` and lime `#84cc16`, chosen by measured distance.
- **Proposed:** State the measured values as the rule; orange sits too near the builder's amber.

### X-137. `integrator` as a writable role.

Chapter: Names, badges, headers and personas

- **One text:** Nothing Delphi creates carries `integrator` [001/6D#5]
- **The other:** crates/delphi-xenia/src/record.rs still lists Integrator in the one `Role` enum. Whether a writer can still emit it was not checked.
- **Proposed:** Confirm that the follow-through is built, or mark IDENT-4 as not built.

### X-138. Does compaction repeat a pointer that was already announced?

Chapter: Messages between agents and sessions

- **One text:** `session-start` with `source: compact` reprints the unread pointer [001/6H.8#15, 001/6H.13#13] (MSG-107)
- **The other:** A hook on any surface prints only when an unread envelope has a `seq` above `last_announced_seq`; each envelope is announced once per session [001/6H.5#6, 001/6H.13#11] (MSG-103)
- **Proposed:** State compaction as the one exception: it prints the pointer when anything is unread, whatever `last_announced_seq` is, because the earlier pointer may have been lost with the context. Without this a builder following MSG-103 fails the compaction check.

### X-139. Who wraps a message between host sessions

Chapter: Messages between agents and sessions

- **One text:** Every message is wrapped by the daemon [001/6E.2#2] (MSG-1), and `xenia_tier` is written by the daemon [001/6F.1#4]
- **The other:** The store works with no daemon; the in-process MCP server and the hooks write it directly [001/6H.4#21] (MSG-36)
- **Proposed:** Say `Delphi's own code (the daemon, or the MCP server for stored messages), never the sender's model`.

### X-140. Whether the two project items the tools wait for are done

Chapter: Messages between agents and sessions

- **One text:** The 062 amendment holding the two items is not written yet [001/6H.10#6]
- **The other:** 001-A9-E2 records the operator approving 062-A5 on 2026-12-21, and still says the two items gate the tools [001/6H.18#2, 001/6H.18#11]
- **Proposed:** Check whether 062-A5 is that amendment and is built. If so, reword MSG-56 as a satisfied dependency.

### X-141. Who may write an approval record

Chapter: What a role's worker may read and write

- **One text:** delphi merge is the only writer of the record [126/18#5]
- **The other:** delphi merge or the approve step writes it [126/15#35, 126/17#7]; and delphi update writes records in an installed home [126/18#6]
- **Proposed:** List all writers in one rule: delphi merge, the approve step if it is real, and delphi update or the installer for shipped files. REACH-107 currently leaves out the updater, following 126/17#7.

### X-142. A merge made outside delphi merge

Chapter: What a role's worker may read and write

- **One text:** It writes no record and its governed change is not treated as approved [126/18#5]
- **The other:** GOVERNANCE.md section 1.1 (read in the charter excerpt): a native merge by the operator is always valid
- **Proposed:** Either amend the charter to say such a merge is valid but not recorded, or let the next delphi merge record it from the operator's own act.

### X-143. Recovering an unfinished approval record

Chapter: What a role's worker may read and write

- **One text:** An uncertain or contested publication is not approval, and a contested one needs fresh operator approval [126/15#49]
- **The other:** A later run finishes the record write from the reservation with no new approval [126/18#5]
- **Proposed:** Merge the two state machines: replay when the landed commit verifies against the reservation, contested only when it does not.

### X-144. Does the merge check accept a pull request that approves its own spec, or one that touches a governed path?

Chapter: Where agents run, and the MCP server

- **One text:** It rejects a spec added in the same PR and a governed-path diff (098/16#12)
- **The other:** It accepts a spec-only PR that brings its own approval, and a governed-path edit that names an approved spec (098/10#9, 098/10#10, 098/12#18, 098/14#11)
- **Proposed:** Keep the section 10 text, which records the later operator decision; correct the acceptance criterion.

### X-145. Where a spec is written and reviewed

Chapter: Where agents run, and the MCP server

- **One text:** Formalized and reviewed inside, in the daemon, by a Council or a Panel (098/3.1#8, 098/10#4)
- **The other:** A Panel runs in the host (098/3.1#4), and AGENTS.md requires a cross-family red-team read, made with ask_family or request_review
- **Proposed:** State the review requirement once, in Writing and approving a spec, and make the drafting place a preference. Drop the word inside for drafting.

### X-146. Can a host session merge?

Chapter: Where agents run, and the MCP server

- **One text:** The host cannot merge; agents never run gh pr merge (098/10#5)
- **The other:** AGENTS.md lets a host session run delphi merge <PR> when the operator's own turn says so, with their words verbatim
- **Proposed:** Say that a host never merges on its own, and point to the merging chapter.

### X-147. Is the on/off switch the only [mcp] setting?

Chapter: Where agents run, and the MCP server

- **One text:** The toggle is the only setting and no other [mcp] key exists (062/9#2, 062/12#6, 062/15#7, 062/1.1#4)
- **The other:** [mcp] max_packs_per_task and max_packs_per_session (098/9#5) and reserved allow_remote (062/3.2#3); docs/reference/config.md also has badge_style, badge_mode, badge_ascii, session_hooks, command_skills and session_messages
- **Proposed:** Reword to: no key limits how often a host may call.

### X-148. Does the MCP process write files?

Chapter: Where agents run, and the MCP server

- **One text:** It writes nothing (062/2#3, 062/14#2, 098/12#10)
- **The other:** The header comment of crates/delphi-engine/src/mcp_host.rs names three writes: the adopted-role marker in local/host-sessions, the council agenda file, and the message store. The specs_show tool also adds a line to the read counter
- **Proposed:** List the allowed writes by path and test for exactly those.

### X-149. What the host socket may call

Chapter: Where agents run, and the MCP server

- **One text:** Only five methods (062/3.2#4)
- **The other:** The code calls many more, such as host.request_help, host.ask_family, host.review, host.council_brief and host.capture_source; the help, Council and cancel rules need them
- **Proposed:** Define the scope as the registered host.* methods, pinned by a test, not as five names.

### X-150. What inside research may fetch

Chapter: Where agents run, and the MCP server

- **One text:** Only trusted hosts (098/12#11)
- **The other:** Also any URL the search provider returned in the run, decided by the operator (098/14#24, 098/12#19)
- **Proposed:** Use the later decision, as the chapter does; reword the invariant.

### X-151. A second Council at the same time

Chapter: Where agents run, and the MCP server

- **One text:** A second concurrent Council is refused (062/15#5)
- **The other:** max_concurrent_councils is removed and nothing limits calls (062/9#5)
- **Proposed:** Drop the acceptance clause; the guidance not to convene a duplicate stays as advice.

### X-152. Default of private_to_models

Chapter: Where agents run, and the MCP server

- **One text:** Keep allow (098/14#27)
- **The other:** docs/reference/config.md gives the default as all, under which private entries reach every configured family
- **Proposed:** The sensitivity-labels chapter should own the default. MCP-98 is worded for allow only.

### X-153. The delivery-manifest mechanism is approved, but every marketplace host's row in the code has delivery_input None, so no update publishes such a manifest for them.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/14#36, 074/14#28: a rerun publishes a new verified manifest and restores full removal]
- **The other:** crates/delphi/src/connect_cmd.rs, TEMPLATES and CODEX_UPDATE_TEMPLATE
- **Proposed:** Mark PLUG-107 to PLUG-109 as built but switched off, or decide to specify the first host. PLUG-91 and PLUG-106 promise more than happens today.

### X-154. Whether delphi connect may proceed when the host program sits under a folder writable by the macOS admin group.

Chapter: What differs by host

- **One text:** 074/9#7: the safe-path rule refuses /usr/local/bin/copilot because Caskroom is group-writable, and was not loosened.
- **The other:** Code connect_files.rs print_cautions cites 074 section 13.2: a folder that passes only because the admin group may write it now passes with a printed caution.
- **Proposed:** The later rule wins; state it in plugins-and-connect only. HOST-41 already points there.

### X-155. The marketplace source delphi connect copilot adds.

Chapter: What differs by host

- **One text:** 074/9#4: copilot plugin marketplace add jessevondoom/delphi.
- **The other:** Code mcp_hosts.rs prints jessevondoom/delphi#stable, citing 074 section 10.4 (the release channel).
- **Proposed:** Use the #stable form in HOST-36 once plugins-and-connect confirms it.

### X-156. How Codex is connected.

Chapter: What differs by host

- **One text:** 074/9#2, 074/9#5, 074/9#6: a plugin install, with the cached release bound and zero or many releases refused.
- **The other:** 110/3#2, 110/3#3 and code host_install.rs: codex mcp add with an absolute path, plus Delphi's own files.
- **Proposed:** State 110 as the one path and delete HOST-61, unless a plugin path for Codex is still wanted.

### X-157. Whether Delphi's own Antigravity files are written without a question.

Chapter: What differs by host

- **One text:** 147/2.6#1, 147/2.6#7 and 147/1#9 call it consented installation.
- **The other:** 110/9#5 allows writes under Delphi's own directory without a terminal, and code connect_files.rs writes agy's plugin files at once, asking only about the duplicate global server.
- **Proposed:** Say plainly that running the command is the consent for Delphi's own folder and that a yes is needed only for files the operator owns.

### X-158. What dev/hosts/agy.sh does.

Chapter: What differs by host

- **One text:** 147/2.6#12: it validates and also documents or runs the live check in a scratch project.
- **The other:** The script only runs the strict validation; a comment mentions an optional live check but there is none.
- **Proposed:** Add the live check to the script, or say the script only validates.

### X-159. Whether [mcp] enabled = false and session_hooks = false silence every hook

Chapter: Role packs, worker files and session hooks

- **One text:** Both silence every hook, and nothing but the config is read (105/2#3, 105/13#6)
- **The other:** The code answers a pre-tool WebFetch from the home's operator list before it reads the switch, so rejections hold with the hooks off (crates/delphi/src/hook_cmd.rs)
- **Proposed:** State the exception in PACK-100 and in the sources chapter.

### X-160. When a host session may use a role's worker

Chapter: Role packs, worker files and session hooks

- **One text:** The worker's description invites use when work fits this role and deserves its own context (106/4#4)
- **The other:** Adopt or route to a role only for a mention or request in the operator's own message (157/2#26)
- **Proposed:** Clarify that the second line bars only mentions found in delivered text, and does not stop the orchestrator delegating the operator's work to a fitting role.

### X-161. How an AGENTS.md change merges

Chapter: Role packs, worker files and session hooks

- **One text:** AGENTS.md is gate-changing and merges only at a terminal (106/13.2#15, 106/14.7#4)
- **The other:** An AGENTS.md line merges on the operator's words in chat (106/15.6#5, 106/15.9#6)
- **Proposed:** The later text, which cites spec 094 §20.4, most likely holds. The merging chapter should state it once.

### X-162. Whether every servable role has a worker file

Chapter: Role packs, worker files and session hooks

- **One text:** Twelve roles, the writer included (106/13.2#9, 106/13.2#7)
- **The other:** A code comment in host_hooks.rs says a role may have no worker file on a host and names the writer (citing spec 107 §12.3)
- **Proposed:** Check mcp_hosts::has_worker_file against the orchestrator chapter, and name the exception in PACK-34 if it holds.

### X-163. What fills the persona slot

Chapter: Choosing a model, and failing over

- **One text:** A voice line of at most 400 characters from the ratified theme pack (002/2#3)
- **The other:** docs/reference/config.md: [theme] persona is off by default; core gives the role's own clause; theme gives the theme's voice plus that clause
- **Proposed:** Let 'Names, badges, headers and personas' own the content; keep only the slot's position in ROUTE-6.

### X-164. Whether live meters influence routing

Chapter: Choosing a model, and failing over

- **One text:** A live meter feed is not built; near-cap seats come from throttle state and local/seat-headroom.json (056/10#3)
- **The other:** docs/reference/config.md: [quota] routing = off, advise or avoid lets live meters influence the choice (spec 149 §5)
- **Proposed:** Settle against spec 149 when merging with the quota chapter, then rewrite ROUTE-83. Whether 149's meters feed discovered assignment was not checked.

### X-165. Preferred class of scout and investigator

Chapter: Choosing a model, and failing over

- **One text:** Plan-following roles start at steady until evidence says quick will do (056/3.2#3)
- **The other:** The shipped model_classes.toml sets preferred = quick for investigator and scout
- **Proposed:** Say that the shipped role policy sets the preferred class per role, and that steady is the default for roles not listed.

### X-166. Whether an incomplete row sum has a value

Chapter: Quota meters and session spend

- **One text:** rows_total is null if a needed value is NULL, and a NULL makes the unit null (149/10.2#2, 149/10.2#4).
- **The other:** The policy estimate must include 'an incomplete row sum of 70' (149/10.9#25).
- **Proposed:** Add a separate field for the sum of the non-NULL rows, used only by the policy estimate and rows_reach_limit.

### X-167. The doctor line against the one-session rule

Chapter: Quota meters and session spend

- **One text:** delphi doctor shows the newest event age for each host (149/10.7#4). Doctor has no bound session.
- **The other:** Only rows of the one bound session are selected, in the WHERE (149/10.6#5, 149/10.2#11).
- **Proposed:** Allow doctor the store file's modification time, or drop the newest-event age from the line.

### X-168. A meter is never a gate, but can take a pair out

Chapter: Quota meters and session spend

- **One text:** A meter can only lower a seat's preference; it is never a gate (149/5#6), and avoid still proposes a spent seat when no other is left (149/5#4).
- **The other:** A meter that says reached rests the pair until resets_at, like an exhaustion report (149/5#5, 149/7#11).
- **Proposed:** State that a fresh reached reading is a fact about availability, and say which rule wins when it is the only seat.

### X-169. Failover from a harness to an API endpoint

Chapter: Access, credentials and the tool bridge

- **One text:** 009/7B#12 ('as built'): the same span is tried by the family's API endpoints if the CLI has not acted
- **The other:** 009/7B#15 ('as built, Step 3'): failover from a harness endpoint to an API endpoint inside one span is not built
- **Proposed:** Keep 009/7B#12; config.example.toml also describes a move to the family's next endpoint (first_event_secs). Drop the last sentence of 009/7B#15.

### X-170. Unknown keys in a [harness.<cli>] block

Chapter: Access, credentials and the tool bridge

- **One text:** 020/3#11: unknown keys are an error, so that a typo in a pinned block is not silently ignored
- **The other:** 021/1#3: a bad value is skipped with a notice, and keys this feature does not know are left alone because other features share the block
- **Proposed:** One parser that knows every key of the block, and one stated behaviour for an unknown key and for a bad value. The chapter keeps ACCESS-67 for keys and ACCESS-99 for bad values.

### X-171. The scope of subscription_budget_tokens

Chapter: Access, credentials and the tool bridge

- **One text:** 009/7#20: 500,000 per mission and 2,000,000 per Council
- **The other:** 009/7B#15: the span is capped at 500,000
- **Proposed:** State it per span, as built, and check whether the Council figure still applies next to [budget] council_budget_tokens (400,000 in config.example.toml).

### X-172. The classes a connector tool can have

Chapter: Access, credentials and the tool bridge

- **One text:** 010/3#4: a listed tool is read or write
- **The other:** 010/6#4, 010/6#5, 010/6#10, 010/11.1.1#4: there is a third class, draft
- **Proposed:** State the closed list as read, draft and write.

### X-173. Whether the CLI's own shell is off, and whether a Claude Builder is offered `shell`

Chapter: Access, credentials and the tool bridge

- **One text:** 061/7#2 (first half): shell goes to the same seats as run_command, and the CLI's own shell stays off
- **The other:** 061/7#2 (correction) and 020/2#9: a Claude Builder keeps its own Bash, and run_command is not offered beside it
- **Proposed:** State that only an agy Builder gets shell over the bridge, if the code agrees.

### X-174. Tie between two endpoints of one family

Chapter: The carrier contract and each CLI

- **One text:** Fit, then higher measured ceiling, then config order (132/5.4#5).
- **The other:** By measured fit, agy first on a tie (132/14#10, OD-9). 132/11#9 says config order decides when the prompt is under both budgets, skipping the measured ceiling.
- **Proposed:** Keep fit, ceiling, config order; drop 'agy first', since config order already expresses it; correct the acceptance check.

### X-175. Dispositions in 046 that the manifest has overtaken

Chapter: The carrier contract and each CLI

- **One text:** --permission-prompts none and --disallowedTools are planned, --safe-mode is n/a (046/3.1#6, 046/3.1#7, 046/3.1#22).
- **The other:** claude.cov marks all three 'used': --safe-mode and --permission-prompts none for single calls through the bridge, --disallowedTools for launches holding an operator authorization.
- **Proposed:** Say 'used in the single-turn bridge or authorized launches, planned for ordinary spans' in CARR-40 and CARR-43.

### X-176. Codex approval policy that triggers the bridge

Chapter: The carrier contract and each CLI

- **One text:** approvalPolicy 'on-request' with sandbox read-only produced the approval request (047/5.1#5).
- **The other:** Under read-only with on-request the model declined without asking, so only 'untrusted' exercises the bridge (051/6.5#7).
- **Proposed:** Probe again and pin one policy before any Codex Builder work.

### X-177. The name L0

Chapter: The carrier contract and each CLI

- **One text:** L0 is the untrusted taint level (047/0#3, 051/7#5).
- **The other:** L0 is also the 'no tools' level (132/4#9, 132/6.2#3), and 132/6.2#4 uses both senses in one bullet.
- **Proposed:** Rename the tool levels, for example T0 and T1.

### X-178. Which causes a daemon notice can carry.

Chapter: The turn loop, context and single-turn calls

- **One text:** Six causes: no_route, budget, quota, timeout, check_failed, harness_tool (143/2.7#2)
- **The other:** CallError maps one to one onto the notice causes and also has Launch, Empty and Provider (143/2.2#16); AC-24 wants a matching cause for each (143/5#25)
- **Proposed:** Add launch, empty and provider to the list; summary.rs already maps them.

### X-179. Whether codex can become eligible for the bridge.

Chapter: The turn loop, context and single-turn calls

- **One text:** Eligible once probed (143/2.1#7, 143/5#11)
- **The other:** docs/reference/config.md and harness_single.rs: codex cannot be run with its tools off by construction, so it never serves a single call
- **Proposed:** State codex as not eligible, with that reason, until its CLI gains the missing flags.

### X-180. Whether the bridge has a file sandbox.

Chapter: The turn loop, context and single-turn calls

- **One text:** A file profile wherever the CLI signs in under it (143/2.2#13); 'under a file sandbox where one fits' (143/3#3)
- **The other:** harness_single.rs says there is no OS sandbox behind the bridge: the crate has no profile that leaves the network open, and the CLI opens a per-user directory outside its home
- **Proposed:** State the outcome: the bridge has no OS sandbox, as a stated limit.

### X-181. What the count of passages that did not fit counts.

Chapter: The turn loop, context and single-turn calls

- **One text:** The number of other ranked eligible hits left unrepresented (058/25.5#4 part d)
- **The other:** The number of documents with an eligible hit left unrepresented, 'defined once' (058/25.5#5). The approval note says the first slice must fix this before it builds (058/25#2).
- **Proposed:** Use documents in both and fix the fixture of part (d).

### X-182. Whether a session summary writes agent.usage.

Chapter: The turn loop, context and single-turn calls

- **One text:** No agent.usage, not charged to the mission (030/4.3#8, 049/3#7)
- **The other:** Every bridged call records agent.usage with cost_model = subscription (143/2.3#2, 143/5#6), and session summaries are a bridged job
- **Proposed:** Record usage in the bridge ledger and keep it out of the mission budget and the agent views; say so in one rule.

### X-183. What a new session is told about the one before.

Chapter: The turn loop, context and single-turn calls

- **One text:** What is cleared on screen is exactly what the model forgets (030/1#3); a task after /new has none of the earlier exchange (030/9#3)
- **The other:** Up to three earlier digests go first in the preamble (030/4.2#2, 030/2#6)
- **Proposed:** Say that /new drops the turns and keeps one line per earlier session, and tell the operator so at /new.

### X-184. Whether the latest exchange can break the token cap.

Chapter: The turn loop, context and single-turn calls

- **One text:** The preamble never exceeds conversation_tokens (030/9#9)
- **The other:** The most recent exchange is never dropped (030/4.2#4)
- **Proposed:** Decide how a latest exchange larger than the budget is cut, for example its head and tail with a count.

### X-185. Whether a change to the checkout still discards every seat's answer.

Chapter: The Council

- **One text:** A difference that is not in the ledger discards the run [128/3#5, 128/5#9, 128/5#10]
- **The other:** Spec 089 sections 18 and 20 (not in this chapter's sources; read in the repo) keep the answer of a toolless or read-only seat with an advisory, and of a seat whose gate allowed only commands, flagged
- **Proposed:** The later 089 text governs. Put the whole guard in panels-and-foreign-seats and keep only the ledger here, or move the ledger there too.

### X-186. What a host sees when too few seats answer.

Chapter: The Council

- **One text:** State not_decided means too few seats answered [062/7.3#3]
- **The other:** Fewer than two seats heard means the Council escalates [131/3.4#5], and escalated is needs_operator [062/7.3#3]
- **Proposed:** Choose one. not_decided fits, because there are no options to choose between.

### X-187. Does a lone unresolved P1 go to the operator?

Chapter: The Council

- **One text:** The diagram presents a verdict only when there is no unresolved red-team P0/P1 and the recommendations agree [003/4#3]
- **The other:** Escalation needs an unresolved P0 or conflicting recommendations [003/4.1#11]. The code (council.rs, decide) follows this
- **Proposed:** State that a P1 is reported in the Minority Report and does not escalate by itself.

### X-188. Which unreadable Round 2 escalates.

Chapter: The Council

- **One text:** A Council escalates when a seat's Round 2 cannot be read [099/1#2]
- **The other:** In council.rs, decide escalates only for red-team's unreadable Round 2; another seat's becomes a P1 line in the Minority Report. It also escalates when red-team does not concur and lists no P0/P1, which no clause here states
- **Proposed:** Adopt the code's rule in COUN-31 once the operator agrees.

### X-189. A money ceiling is still enforced although the operator's standing rule is tokens or counts, never dollars.

Chapter: The Council

- **One text:** The standing rule is that limits are token shares or counts, never dollars [123/1#7]
- **The other:** council_budget_usd (default 20.0) is kept and still checked [123/4#3, 123/16#6]; the draft scorecard also reports cost_usd [078/1#3]
- **Proposed:** Apply the money key only when a workspace sets it, with no default. Report tokens in the scorecard.

### X-190. charge_by uses a 600 s seat clock that the seat can outlive

Chapter: Panels and seats from other families

- **One text:** A launch is bounded by the seat clock (600 s), and charge_by is reservation time plus 600 s (104/14#56, 104/14#57)
- **The other:** The seat clock is max(600, I + 3F + 60): at least 630 s with Copilot's default idle clock, 1,230 s for a family that also has an agy endpoint, and more if idle_secs is raised (089/19#15, 089/19#16)
- **Proposed:** Define charge_by from the seat's own clock, not a fixed 600 s. Settle this before the cap is built.

### X-191. Does a late reading change a settled entry?

Chapter: Panels and seats from other families

- **One text:** Settling acts only on an entry still marked reserved, so a second or late reading changes nothing (104/14#52, and the check 104/14#73)
- **The other:** A late usable final sets unresolved to false, also on a settled entry, and may raise its amount (104/14#46, 104/14#88)
- **Proposed:** Keep the later rule as the one exception, for unresolved entries only. PANEL-89 says so.

### X-192. What a Panel brief contains

Chapter: Panels and seats from other families

- **One text:** Role pack with hash, memory slice, knowledge base hits and the proposition (086/4.1#5)
- **The other:** Panel::brief in crates/delphi-engine/src/council_panel.rs builds the Round 1 text from the proposition only. The service layer, which may add the rest, was not read.
- **Proposed:** Check what council_brief returns, and mark the missing parts as not built or drop them.

### X-193. Tools and role of an ask_family seat

Chapter: Panels and seats from other families

- **One text:** It is a toolless span (089/18#4), reads only its pointers (091/3#10), and answers as the strategist (104/2#4)
- **The other:** config.example.toml has [forge] ask_family_tools, 'readonly' by default for a probed Claude CLI, and AGENTS.md calls ask_family with seat: red-team
- **Proposed:** Let the chapter red-team-reads own the seat argument and the read tools, and correct PANEL-98 and PANEL-101 to match.

### X-194. How the ratified charter text is recognised

Chapter: The spec gate and the current set

- **One text:** By its phrase "an outside project that is spec-gated (specs/070 §10)" (070/10#40).
- **The other:** By the exact ratified §1.3 rule rather than a phrase match (070/10#25).
- **Proposed:** Use the exact rule. If the rewrite retires the number 070, the quoted sentence (070/10#35) and the ungated string (070/10#26) need a new pointer before they are ratified.

### X-195. How an agent reads the compiled file

Chapter: The spec gate and the current set

- **One text:** Read compiled/specs/data/<stem>.json first (088/10.2#3).
- **The other:** AGENTS.md and skills/spec-driven-build/SKILL.md say to read through delphi specs show or specs_show, not by opening files, so that the read is counted and a stale file is refused.
- **Proposed:** Adopt the skill's wording in GATE-72.

### X-196. A Council as the way out when the asking family is unknown

Chapter: Writing and approving a spec

- **One text:** asking-family-unknown suggests a council or panel (153/4#4)
- **The other:** A Council counts only when its red-team seat differs from asking_family (153/3.3#2); only an unknown author_family is excused
- **Proposed:** Say whether an unknown asking_family also does not stop a Council, or drop council from that suggestion.

### X-197. Whether a foreign red-team record with a host-declared asker counts

Chapter: Writing and approving a spec

- **One text:** A record foreign to both families, with both seats answered and accept, counts (153/9#3); host-declared is merely recorded as such (153/6#6)
- **The other:** No host-declared record counts, so approvals above 153 rest on a waiver (153/14#24, 153/14#26)
- **Proposed:** The later amendment wins: add the provenance condition to the counting list and to AC-2.

### X-198. Whether a waiver must bind a text hash

Chapter: Writing and approving a spec

- **One text:** A waiver needs only said and on; covers_to only for a delta (153/3.4#2, 153/3.4#3, 153/9#6)
- **The other:** Draft 153-A3 always requires covers_to and a clause with a hash (153/13.2#13, 153/13.4#21), against the operator's words that they can waive all of it by saying so (153/1#3)
- **Proposed:** Let the writing session fill covers_to from the committed text and keep the operator's words free.

### X-199. Whether a changed CLI version keeps its read tools until re-probed

Chapter: Red-team reads and cross-family review

- **One text:** 5 days of grace with read tools (135/14.7#6, 135/14.7#11)
- **The other:** Reads turn off when the CLI version changes, until the probe passes (135/21#17, 135/21#47)
- **Proposed:** The chapter keeps grace for forge reviewers and the stricter rule for ask_family seats. The operator should choose one rule for all; the stricter one fits 'the watchdog cannot take back data already sent'.

### X-200. Whether a request_review seat has tools

Chapter: Red-team reads and cross-family review

- **One text:** Rounds run with tools_none, and the note says the reviewer had no tools (135/6.2#5, 135/6.2#7, 135/6.3#4). The live tool description says 'a seat with NO tools'.
- **The other:** Forge reviewers may now use their carrier's read tools on the review copy (135/14.7#3). forge_tools.rs implements this for F2 reviewers.
- **Proposed:** Make the note and the tool description report `tools` as run, as ask_family does.

### X-201. Where an approved native shell call of a forge seat runs

Chapter: Red-team reads and cross-family review

- **One text:** It runs in the sandbox (135/14.7#5, first sentences)
- **The other:** It does not; the carrier runs it on the operator's machine (135/14.7#5, corrected by specs/137). In forge_tools.rs a forge reader has no edit or shell at all: such a call is refused.
- **Proposed:** State plainly that a reviewer seat's edits and shell calls are refused, and keep the bridge rule for future writer seats only.

### X-202. Which rubric a review loads

Chapter: Red-team reads and cross-family review

- **One text:** The operator's ratified copies plus the base's copies, never the branch's (135/21#67, 135/21#68)
- **The other:** skills/review-md-audit/SKILL.md step 1 loads only the base branch's copy, and nothing in it names the ratified one
- **Proposed:** Amend the skill to name the ratified copy first and the base copy second.

### X-203. Two scales for the same red-team role

Chapter: Red-team reads and cross-family review

- **One text:** ask_family: P0/P1/P2 and accept | changes | reject (153/12.2#3)
- **The other:** request_review: high/medium/low and accept | changes | unsure (135/6.3#3)
- **Proposed:** Use one scale. The dispositions depend on P0, which request_review cannot express.

### X-204. Whether refresh settles conflicts in the append-only tracker

Chapter: Merging to main

- **One text:** 094/11.3#9 and 094/13.11#4: spec-tracker.md is on the closed list and is settled as a union (MERGE-59)
- **The other:** docs/guides/merging-core-changes.md: the tracker is not on the list since spec 135 E3, because every slice is its own file; a conflict there goes to merge fix (the code itself was not read)
- **Proposed:** Drop the tracker row from MERGE-59, the tracker sentence in MERGE-61 and the tracker mentions in MERGE-137 and the refresh check, after confirming in refresh.rs

### X-205. The queue is advice, yet the queue label is required, and gate-changing pull requests can never have it

Chapter: Merging to main

- **One text:** 094/3.1#2: the queue is advice and nothing the label implies is trusted; 094/3.4#4: a gate-changing pull request is never queueable but is merged by delphi merge <PR>
- **The other:** 094/3.2#3 and 094/20.2#3: a pull request merges only when it is queued
- **Proposed:** Say that a pull request the operator names at a terminal needs no label, or at least exempt gate-changing ones in words

### X-206. Who can start --auto with a quote

Chapter: Merging to main

- **One text:** 094/3.8#2: agents never run delphi merge --auto
- **The other:** 094/3.5#2 and 094/13.14#15: the session's approval may be a quote asking for automatic merging, a form that exists for agents
- **Proposed:** Make --auto terminal-only, or say who the quote form is for

### X-207. The ruleset call still turns the strict up-to-date policy on, while the later decision is strict off.

Chapter: Tests and CI

- **One text:** 094/12.2#4 and 094/12.2#5: `strict_required_status_checks_policy: true`; a pull request behind main cannot merge
- **The other:** 094/20.3#15: 'Strict off, Linux-only pull request CI ...' adopted by the operator 2026-12-03 (AGENTS.md also says behind is fine)
- **Proposed:** Strict off is current, and CI-11 says so. Print the full call once, in the merging chapter, with strict false: anyone who runs the old text turns strict back on.

### X-208. ci.yml has a job `app` (window and Tauri bridge) that no clause in this chapter's sources lists; it is required by `ci-gate` and never skipped (on the fast path its steps are skipped and it succeeds).

Chapter: Tests and CI

- **One text:** 094/20.3#4 to 094/20.3#9: the closed job table has no `app`
- **The other:** .github/workflows/ci.yml, job `app`, and the `needs` list of `ci-gate`
- **Proposed:** Add `app` to the CI-6 table as never skipped, and to CI-18 as shortened to nothing on the fast path. Also add it to the job list in ci_gate.sh's self-test.

### X-209. There is no second retry, but `delphi ci why` advises rerunning a test that already failed both tries.

Chapter: Tests and CI

- **One text:** 125/10.2#2: a second failure fails the run; there is no second retry
- **The other:** 135/15.4#7: a test that failed both tries here but is flaky elsewhere: `gh run rerun <run> --failed`, once
- **Proposed:** Keep both if meant: the first is automatic, the second is a person's choice. Say so in one sentence, and have the advice show the assertion first, so that a race made worse by the diff is read and not rerun.

### X-210. Whether a tracker state of `approved` counts as finished

Chapter: Claims, preflight, finish and the tracker

- **One text:** The finisher: a file whose state is `not-built` is unfinished; any other state passes (135/14.10#7)
- **The other:** The stop check: the state must be past `not-built` and `approved` (135/16.4#4), although 135/16.4#3 says it applies the rules `forge finish` applies. A builder can pass `forge finish` and still be refused at its stop. stop_check.rs refuses `approved`.
- **Proposed:** Make the finisher treat `approved` as unfinished too: an approved slice is not a built one.

### X-211. Frontmatter keys of a per-slice tracker file

Chapter: Claims, preflight, finish and the tracker

- **One text:** `state`, `date`, `pr`, `title` and no others (135/14.10#4)
- **The other:** crates/delphi/src/finisher.rs reads `eval_before`, `eval_after` and `eval_waived` from the same file, citing specs/140 section 2.4
- **Proposed:** Add the three keys to the table of CLAIM-56 as optional, with a pointer to the chapter on experiments and the golden set.

### X-212. What happens to a pull request that is behind main

Chapter: Claims, preflight, finish and the tracker

- **One text:** `delphi merge` refuses a pull request whose head does not contain the base tip (135/14.4#3), or refreshes it itself (135/15.2#8)
- **The other:** AGENTS.md says behind is fine and only a conflict needs an update; forge_preflight.rs prints that a BEHIND pull request merges on its own green CI (spec 094 section 20)
- **Proposed:** The chapter Merging to main decides. CLAIM-85 says only that BEHIND passes preflight with a note.

### X-213. Slice ids that can be claimed but not tracked, and the reverse

Chapter: Claims, preflight, finish and the tracker

- **One text:** A claim accepts `_` and the section sign, up to 16 characters (135/4.1#4)
- **The other:** A tracker file accepts only letters, digits, `.` and `-`, up to 32 characters (135/14.10#4)
- **Proposed:** Use one grammar: the tracker's characters, with one length for both.

### X-214. The claim fields named in spec 001 section 6H

Chapter: Claims, preflight, finish and the tracker

- **One text:** 6H still describes a self-named session handle and a claim holder field, citing the draft of 135-A7
- **The other:** 135/22.9#8 and 135/22.9#9: there is no handle, the owner is advisory, and the label is never printed by the brief
- **Proposed:** Correct the text in the chapter Messages between agents and sessions.

### X-215. Whether the notes, the brief block and `remote-claims.json` exist

Chapter: Claims, preflight, finish and the tracker

- **One text:** 135-A2 is approved, and other specs' text points at `forge notes` and the brief block
- **The other:** There is no forge_brief.rs or forge_notes.rs, forge_cmd.rs has no `note` or `notes`, hook_cmd.rs adds no forge block, and forge_status.rs always returns empty notes and remote claims. forge_keys.rs is also absent. The chapter marks all of these approved, not built.
- **Proposed:** Confirm on main before approval, then build or drop slices B1 and B2.

### X-216. The gate block carries a prefix the skill forbids.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.2.7#19 and the 'done when' rule 135/23.2.7#33: nothing in front of cargo; every cargo run was literal bare cargo.
- **The other:** 135/23.7#32: agents run AGENTS.md's gate block with its `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` prefix, as the operator wrote it.
- **Proposed:** Write the exception for the operator's own gate block into the skill's Never list and its done-when rule, or move the settings to cargo's configuration and make the block bare.

### X-217. Status can say 'room' while admission refuses.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/19.5#5 with 135/19.4#10: verdict `room` while the 5-minute load is under `heavy_start_load`, default 13.
- **The other:** 135/23.2.2#7 with 135/23.2.1#5: admission needs both loads under `build_load`, 12 on 8 cores. At 12.5, or with only the 1-minute load high, status says `room` and `take` refuses.
- **Proposed:** Remove the verdict words now; the band replaces them and their one release is up or nearly so.

### X-218. The finisher's signal handler.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.2.5#14 and 135/23.2.5#15: a SIGINT/SIGTERM handler releases the slot when no build process of its entry lives.
- **The other:** missions/2026-10-23-foundational-design/tracker/135/A9-L2.md: no handler was built, because writing the register from inside one is not safe; the entry is dropped at the next read because its owner is dead.
- **Proposed:** Adopt the built behaviour and rewrite MACH-101. The outcome is the same apart from a slot staying listed until the next read.

### X-219. How long the finisher defers a gate.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.7#35: the finisher defers its next gate when the band rises, with no bound given.
- **The other:** Tracker A9-L2: it waits up to `--slot-wait`, polling every 10 s and renewing, then that gate and every later one print `not run (band <band>)` and the exit code is 1.
- **Proposed:** Adopt the built bound as a rule.

### X-220. The charge for a `cargo run` that launched a finisher.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/23.2.3#51: every live top-level cargo of a root is charged.
- **The other:** crates/delphi/src/forge_slots.rs `account`: a cargo that is an ancestor of a live finisher owning an entry is not charged, because otherwise with `build_slots` 1 the finisher could never take its slot.
- **Proposed:** Adopt the built exception, with its reason.

### X-221. A slot does not name a target directory.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/24.10#10: builds under the slot rules hold a slot that names their target directory, which keeps the cache.
- **The other:** 135/19.4#3 and 135/23.2.3#5: the entry's fields hold no target directory; only the free text `what`, `repo` and the owner exist.
- **Proposed:** Either record the target directory on an entry, or drop the claim and rely on the idle time and the open-file check.

### X-222. Who can load the cleaning skill.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/24.5#2: any role, the administrator included, can load worktree-isolation.
- **The other:** skills/worktree-isolation/SKILL.md lists only `builder` under authorized_agents.
- **Proposed:** Add at least `administrator` and `orchestrator`; the operator's request named the administrator.

### X-223. How many research jobs run at once, and what happens to the next one

Chapter: Running a piece of research

- **One text:** 058/20#4, 058/20#5, 028/10.6#3: one job at a time; a second is `research.refused` (a job already running)
- **The other:** 066/2#6, 066/6#3, 112/4#7: two at once, the rest queue, one limits table for every caller; docs/reference/config.md says `concurrent` applies whoever asked
- **Proposed:** Keep two and queue for every caller; say what `research.refused` still means.

### X-224. Default depth

Chapter: Running a piece of research

- **One text:** 066/3#4: `quick` is the default
- **The other:** 119/6#4: made the same in code and spec, proposed `survey`; code and config use `survey` for console and inside runs
- **Proposed:** Confirm `survey` for every caller. The chapter states no default.

### X-225. The values and fate of `want` and `context_pointers`

Chapter: Running a piece of research

- **One text:** 066/3#4: `want` is `answer`, `sources` or `both`; 066/3#7: context pointers are named, not read
- **The other:** 119/6#3: `want` is `answer`, `list` or `comparison` and pointers are read as known material, or both are removed
- **Proposed:** Read the live tool schema, keep what it does, and delete the other text.

### X-226. Whether a harness endpoint can serve the scout's single calls

Chapter: Running a piece of research

- **One text:** 119/17#3, 119/17#8: the router never gives a single turn to a harness, and a scout on a harness seat is not built
- **The other:** docs/reference/config.md, `[routing] single_call_harness = "auto"` (spec 143): a toolless harness may serve the scout's calls when no other endpoint can
- **Proposed:** Keep the check of RES-8 to RES-10, defined as `no endpoint can serve a single call`, and drop the claim that a harness never can.

### X-227. Default for text of a source with unknown licence

Chapter: Running a piece of research

- **One text:** 119/12#2: defaults to `excerpts`; 028/10.5#3: summary and facts with a quote of at most one sentence
- **The other:** docs/reference/config.md: `[library] unknown_licence` defaults to `local_text` (spec 142 section 2.5, operator 2026-11-25)
- **Proposed:** The library chapter should state `local_text`. This chapter only points there.

### X-228. The form of the signature

Chapter: Running a piece of research

- **One text:** 066/7#4: `Name (role)`
- **The other:** docs/reference/config.md: `Name (role, via delphi)` (spec 087 section 5)
- **Proposed:** The identity chapter should own the format; reduce RES-153 to RES-158 to a pointer once it does.

### X-229. Picture formats and storage

Chapter: Running a piece of research

- **One text:** 028/11.2#2, 028/11.2#3: only PNG, JPEG and GIF; WebP is refused; pictures sit under knowledge/web/<host>/images/
- **The other:** docs/reference/config.md: `[research] svg` and the WebP format are handled by spec 118; new pictures are kept with library sources
- **Proposed:** Let the library chapter's spec 118 rules decide formats and storage, and keep RES-124 only for what 118 leaves standing.

### X-230. Whether a pre-flight refusal is recorded as fetch_failed

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** 'refused' is only for what was turned away before the network; 'fetch_failed' is only for a fetch that went out [098/20.3#4, 098/20.7#6]
- **The other:** A URL with credentials or port 8443 is recorded as fetch_failed with word url_refused; pre-flight words are included under reason fetch_failed [006/8.2#9, 006/8.3#12]
- **Proposed:** Record pre-flight refusals under reason 'refused' with their word, or say that the run's status and the topic record use different meanings

### X-231. Corroboration when the operator's list is broken

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Corroboration's 'rejects' still refuses on an unparseable and unreadable list, and is an inventory entry point that refuses before any request [098/22.1#16, 098/22.2#17]
- **The other:** Code read: operator_sources::rejects falls back to the last good list and does not refuse, so that a typo cannot demote every claim
- **Proposed:** Adopt the code's behaviour in the text; 'rejects' sends no request

### X-232. Whether a host session's searches count as observations

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** The observed set is never filled by a host's declared searches [098/7.5#11]
- **The other:** A fetch=observed host needs the exact URL a provider returned 'in the current run or host session' [098/20.9#30]
- **Proposed:** Clarify that 'host session' means the daemon's own provider searches made for that session

### X-233. How long the observed set lasts

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Per-run and current-run only [098/7.5#11, 098/20.9#24]
- **The other:** research_observed.rs restores earlier session URLs as 'search:earlier' [098/20.10#61]
- **Proposed:** State the restoration rule and its lifetime, or remove it

### X-234. Whether a terminal proves an operator

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** A TTY is not proof of a human; answers need a channel no subprocess can use; synthetic terminal input is tested [098/20.9#42, 098/20.9#44, 098/20.9#48]
- **The other:** delphi sources at a TTY is accepted and asks nothing more, because a typed confirmation defends nothing against a process with the operator's reach [098/22.2#5]
- **Proposed:** Keep the later text, state the same-user limit plainly, and drop synthetic terminal input as something to be refused

### X-235. Whether results of an approved recall query may be fetched directly

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Results enter that continuation's observed set; only its results become fetchable [098/20.10#9, 098/20.10#40]
- **The other:** A result's URLs go on the next card unless the host is trusted [098/20.10#10]
- **Proposed:** The operator approved the query and the engine chose the URLs, so letting them be fetched as observed fits SRC-62. Drop the second card.

### X-236. Operator label of an attributed statement from a known source

Chapter: The validator and the confidence ladder

- **One text:** Label 'validated', as an attribution only (040/19.3#4, 040/19.3#5)
- **The other:** `attributed` maps to 'not validated' (040/27#6)
- **Proposed:** Keep 'not validated'. It is later and safer, and agrees with excluding attributed records from factual search. VALID-60 states it.

### X-237. Which verdicts are audited

Chapter: The validator and the confidence ladder

- **One text:** All, until volume exceeds 50 a week, then by stratum (040/15.3#4, 040/15.4#9, 040/25#4)
- **The other:** By risk: 100% of multi-secondary claims, about 1 in 5 of primary-source claims, adopted as default plan 'unless the operator objects' (040/22#15, 040/23.5#2)
- **Proposed:** Keep 040/25#4, which is what was built, and ask the operator to drop or confirm audit-by-risk.

### X-238. Who is authorised to use the fact-validation skill

Chapter: The validator and the confidence ladder

- **One text:** `[scout, orchestrator]`, with validator added when the role exists (040/15.5#2, 040/23.4#2)
- **The other:** The shipped skills/fact-validation/SKILL.md lists only `validator`
- **Proposed:** Take the code: a fresh validator runs the checks and the author never does (040/19.4#3). Rewrite VALID-24 as `[validator]`.

### X-239. Whether private_text is indexed for agents

Chapter: The library: sources, captures and pictures

- **One text:** Its text is indexed for the operator's own agents on this machine (119/3#6)
- **The other:** It is in no index and no prompt (142/1#17, citing 119 section 14 item 1); docs/reference/config.md says an inside agent's search does not reach it yet
- **Proposed:** Operator to choose. Since library-private host captures and private summaries are indexed for the operator's own agents, indexing it is the consistent answer.

### X-240. Whether the source text cache is built

Chapter: The library: sources, captures and pictures

- **One text:** Spec 142's header says 'Nothing is built yet' (142/0#2)
- **The other:** crates/delphi-engine/src has library_capture.rs, held_text.rs, host_capture.rs and source_summary.rs implementing it, and docs/reference/config.md documents its keys
- **Proposed:** Treat it as built. The chapter marks no rule of it 'not built'; confirm the late parts (pin commands, reextract) before approval.

### X-241. Archive lookups in research runs, and their logging

Chapter: The library: sources, captures and pictures

- **One text:** Archive lookups stay operator-triggered and are not journalled; no research run makes one (101/5#13)
- **The other:** A research run makes them and records archived, archive_none and archive_failed (119/18#8, 119/18#30)
- **Proposed:** 119 governs runs. Say whether a run's lookup is also an archive: line in the search log and archive: unavailable in the coverage report, as 101/5#13 says it would be.

### X-242. Whether a corrected paper leaves the origin count

Chapter: The library: sources, captures and pictures

- **One text:** Any hit, including corrected and expression_of_concern, drops the citation from every count (101/4#5, 101/4#6)
- **The other:** docs/reference/config.md: retraction and expression of concern stop counting; a correction is only a label
- **Proposed:** Adopt the config text. A corrected paper is still a source.

### X-243. Where the answer to a marked task's card may be given

Chapter: The library: sources, captures and pictures

- **One text:** Red cards that only the console can approve (055/10.1#4)
- **The other:** The console is frozen and due for removal, and the app answers cards (contents list, driving-from-the-app)
- **Proposed:** Point to the approvals chapter for the surface and drop 'only the console' here.

### X-244. replay-failed: does it call a model?

Chapter: Pages: search, summary and topic pages

- **One text:** An integrity-only check with no model call [144/13#31]
- **The other:** One validator call per draft, counted against the page budget [144/11#10, 144/11#11]; crates/delphi/src/pages_cmd.rs describes this older behaviour
- **Proposed:** Keep the later text (no model call), as PAGE-128 does, and correct the code or withdraw the line.

### X-245. Who may resolve a dispute

Chapter: Pages: search, summary and topic pages

- **One text:** The operator or an agent can resolve one [139/11#6]
- **The other:** `delphi pages disputes resolve` is refused inside an agent seat: a dispute's answer is the operator's (pages_cmd.rs)
- **Proposed:** Operator decides. Resolving only has one unit validated again and raises no trust, so the spec's wording looks safe.

### X-246. The exit limit on held text applied to local seed pages

Chapter: Pages: search, summary and topic pages

- **One text:** A seed is cut to 300-character runs and the aggregate cap before it is stored [139/2.2#6]
- **The other:** The same exit limit on a local written page was corrected as a mistake: held text may sit on a local page, and only exits refuse it [144/13#10]
- **Proposed:** Apply the corrected rule to seeds too: show the text locally and check at exits. Keep the letter-for-letter check.

### X-247. What reading a summary page's body does to a span

Chapter: Pages: search, summary and topic pages

- **One text:** Mutating and outbound tools are stripped, and that is a ship condition [068/6.3#5, 068/10#3]
- **The other:** Reading untrusted text no longer takes tools away; it marks what the span writes and outbound actions ask [144/2.6#2]
- **Proposed:** Use the later rule. The chapter keeps the taint and points to the taint chapter for its effect.

### X-248. How a stale summary is refreshed on access

Chapter: Pages: search, summary and topic pages

- **One text:** No model is used, a pass is limited to four minutes, and a changed source only asks for a rewrite [068/7#5]
- **The other:** Refresh is done by a read-only writer that rewrites the page, and refresh on access adds model cost [068/7#6, 068/7#7, 068/12#3]
- **Proposed:** Name two operations: renew (no model, automatic) and rewrite (writer, on request). State which one an access can queue.

### X-249. Late work held until pages pass

Chapter: Pages: search, summary and topic pages

- **One text:** The rebuild on a writer change is not started before half of the last ten written pages pass validation [139/4#14, 139/8#11]
- **The other:** The code already has `pages rebuild --stale-writer`, `built_with` and the whole-skill call (pages_cmd.rs, page_run.rs, library_page_validate.rs)
- **Proposed:** Drop the hold sentence from PAGE-115 if the operator released it. 'Pages pass validation' also has no meaning under the marks design.

### X-250. What passes the trial

Chapter: Pages: search, summary and topic pages

- **One text:** Per-arm floors with 10 to 20 topics, planted errors, validator consistency and 1.2M tokens [144/2.8]
- **The other:** Pages with marks are measured by the operator's reading of 15 pages, at most 2 pages with a material lead error, and under 40,000 tokens a page [144/13#40]
- **Proposed:** Say which result turns automatic builds back on. The older floors judge a whole-page gate that no longer exists; the shorter measure looks sufficient.

### X-251. Whether `about` is returned to a host by default

Chapter: Search and retrieval

- **One text:** `search_kb` never returns `about/` unless `about: true`; AC-3 says never. [064/5#4, 064/7#3, 064/9#4]
- **The other:** `host.search_kb` and `kb_retrieve` return the `about` zone, in its own group. [109/12#6, 109/12#8]
- **Proposed:** The later operator decision (109/12) wins and the chapter states it. Confirm that agents' and the operator's own search still leave `about` out.

### X-252. Why an agent gets bibliography files instead of summaries

Chapter: Search and retrieval

- **One text:** Reading a summary drops the span to L0 and strips its outbound and mutating tools. [075/2.1#2, 075/4.1#3]
- **The other:** Code comment in retrieval.rs (held_by_default): since specs/145 (GOVERNANCE 4.3, 'Taint gates what leaves') reading untrusted text marks what a span writes and leaves its tools in place; held text is now given to every role by default.
- **Proposed:** Restate the reason under the current taint table, or decide whether the substitution is still needed. RETR-97 leaves out the tool-loss reason.

### X-253. Tier of project files in the index

Chapter: Search and retrieval

- **One text:** `external_untrusted` unless their frontmatter names a tier the daemon wrote. [109/11#6]
- **The other:** Code (kb.rs project_sources and upsert_with): always `external_untrusted`, whatever a file says.
- **Proposed:** Adopt the code's rule: it is simpler, and frontmatter cannot prove that the daemon wrote it.

### X-254. What a project's layer holds

Chapter: Search and retrieval

- **One text:** The project files, and the layer's context and knowledge. [109/11#3]
- **The other:** Code also indexes the layer's `memory/agents`, citing specs/058 section 24.12.
- **Proposed:** Add it from 058, with the own-role-only rule.

### X-255. What a default agent search leaves out

Chapter: Search and retrieval

- **One text:** `external_untrusted` and `federated_peer` are filtered out unless asked for. [004/3.4#2]
- **The other:** Code admits held library text, evidence packs and research material to every role by default (specs/142, 144, 145).
- **Proposed:** State the exceptions from 142, 144 and 145 in RETR-61, or point to the chapter that holds them.

### X-256. Only Markdown is indexed

Chapter: Search and retrieval

- **One text:** [004/3.1#6]
- **The other:** Code also indexes topic pages (`research/pages/<slug>.json`) and other document files in `context` (kb_docs). RETR-11 also says generated pages are never indexed into the ranking corpus [064/8#3], while the topic pages of spec 144 are searchable.
- **Proposed:** Widen the list from the owning specs, and say which generated pages are searchable.

### X-257. Provisional notes, episodes and findings retire without a ratified proposal

Chapter: Agent memory

- **One text:** Supersession and expiry only propose; nothing is deleted without ratification; stale entries are flagged, not removed [050/2#2]
- **The other:** An unused note moves out of the index at valid_until [116/2#7]; a later episode supersedes an earlier one automatically [116/6#6]; a finding's supersedes takes effect at once [116/5#5]
- **Proposed:** Limit the ratification rule to always-loaded memory. Retrieved memory may retire by rule, because nothing is deleted.

### X-258. The word kind has two closed lists for notes

Chapter: Agent memory

- **One text:** kind is fact, episode or procedure [050/3#3]
- **The other:** kind is practice, pitfall, fact or preference for provisional notes, and finding for findings [116/2#2, 116/5#3]
- **Proposed:** Use one field name for each list, or one merged list with a stated value set for each store.

### X-259. Repo and project names in operator-scope lessons

Chapter: Agent memory

- **One text:** Operator-scope proposals are rejected if they contain repo names, hosts, paths or listed privacy identifiers [004/5.4#5, 004/6#15]
- **The other:** learn promote rejects home paths and project roots but never a bare folder name, and names no privacy identifier check [006/7.2#12, 006/7.4#10]
- **Proposed:** Decide one rule for both routes. The narrower one fits text the operator promotes; keep listed identifiers for agents' proposals.

### X-260. Red-team review before every operator-scope ratification

Chapter: Agent memory

- **One text:** The red-team reviews every operator-scope, team-scope and override change before it is offered [004/5.2#15]
- **The other:** learn keep, teach and promote write operator scope with deterministic checks only and no red-team read [108/3#2, 006/7.2#12]
- **Proposed:** Limit the red-team read to changes an agent proposes to team files and overrides, or drop it. See theater.

### X-261. The taint gate on recalled episodes

Chapter: Agent memory

- **One text:** The diagram passes an episode when span_ceiling >= source_type [065/2#2], which lets a clean span receive an untrusted episode
- **The other:** The taint lattice prevents an untrusted episode from being returned in clean operator contexts [065/7#2]
- **Proposed:** The diagram's comparison looks inverted. Confirm in recall_memory and state the rule in words.

### X-262. Which roles' host workers inherit the session's tools

Chapter: Agent memory

- **One text:** The investigator's worker inherits the session's tools [116/8.5#2]
- **The other:** docs/reference/cli.md (delphi mcp) says only the builder's and the writer's workers inherit; every other worker gets read tools only
- **Proposed:** Correct the help text or the export table, whichever is behind. The rule itself is owned by host-worker-reach.

### X-263. The value true of [memory] consolidate, and what mechanical does

Chapter: Agent memory

- **One text:** The pass proposes and never applies, and changes no file outside its proposals [116/6#3, 116/9#9]
- **The other:** With consolidate = "mechanical" the pass merges exact and near-exact duplicates and proposes nothing else [116/6#5]; the command reference says the mechanical merge always runs first
- **Proposed:** State that the mechanical merge applies directly, and limit the acceptance check to the model pass.

### X-264. Commands approved but absent from the generated command reference

Chapter: Agent memory

- **One text:** delphi learn candidates and delphi learn promote are approved [006/7.2#8, 006/7.2#9]
- **The other:** docs/reference/cli.md lists neither, nor contribute or operator export
- **Proposed:** The chapter marks them approved, not built (or planned for after v1). The state of the doctor --fix lessons remedy, the archive and lessons_missing was not checked in code and is unmarked.

### X-265. Status of spec 031

Chapter: Learning and teaching

- **One text:** The status line in the text says draft (031/0#2)
- **The other:** The file's frontmatter says approved by the operator on 2026-10-26, with OD-1 to OD-6 following the recommendations
- **Proposed:** The chapter treats it as approved; the operator should confirm

### X-266. What happens when a new lesson duplicates an existing one

Chapter: Learning and teaching

- **One text:** Near-duplicate detection is one of the accept checks, and a lesson that duplicates another is refused (129/6#4, 129/16#7)
- **The other:** On overlap the operator may merge or confirm that both stay (129/6#6)
- **Proposed:** Say that overlap stops the accept until the operator merges or confirms both, or give two thresholds

### X-267. The name of the proposal tool and where proposals are stored

Chapter: Learning and teaching

- **One text:** suggest_rule, stored as events in the mission log (031/7.1#36, 031/7.1#39, 031/7.1#54)
- **The other:** GOVERNANCE.md section 7 says proposals go through the daemon's `propose` tool into local/proposals/<mission-id>/
- **Proposed:** Amend the charter text to name suggest_rule and the log

### X-268. Real and synthetic cases reported apart

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/6.1#3 names 'real and synthetic reported apart' as the response to synthetic questions flattering keyword search
- **The other:** kb_eval.rs `score` and `summary` compute and print one set of metrics over all cases of a path and view
- **Proposed:** Report the two kinds apart, as the rule says.

### X-269. Is a dollar budget required before a training run?

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/8#2 and 037/8#5: a budget in dollars is required; the runner never spends before the operator sets a cap
- **The other:** 037/12#37: --no-session-cap drops the session total on purpose, at the operator's choice
- **Proposed:** Keep the later text: the operator gives a budget or says --no-session-cap.

### X-270. Dollars or tokens

Chapter: Experiments, benchmarks and the golden set

- **One text:** 048/2#5: tokens and counts, not money (operator rule)
- **The other:** 037/8#2, 037/12#22, 037/12#31: budgets, call caps and one of the two frontiers are in dollars, though subscription seats report none
- **Proposed:** Move training caps to tokens; show dollars only where a carrier reports them.

### X-271. No gate on a number, but a test fails on a number

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/1.1#4: nothing is blocked for being lower
- **The other:** 140/2.4#5 and 140/5#11: a cargo test, so CI, fails when the repository set falls by more than 0.02 without the baseline file changing
- **Proposed:** Say that the no-gate rule covers the operator's golden set, and that the repository baseline must be changed on purpose, which is always possible.

### X-272. Reports hidden from seats, against retrieval quality shown to agents

Chapter: Experiments, benchmarks and the golden set

- **One text:** 081/1#6: no seat sees any report and none enters a prompt; 081/0#2: no persisted view (draft)
- **The other:** 140/2.6#23 (approved): a persisted view of retrieval quality that an agent's search finds; 140/2.3#3: an agent may run and compare evals
- **Proposed:** Limit the draft conventions to figures about seats, overrides and rules. The approved golden-set text wins where they meet.

### X-273. Status of the training-experiments text

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/0#2: draft; nothing below has run
- **The other:** 037/12#49, 037/12#61, 037/12#62: built, and run live on research and code cases
- **Proposed:** The operator approves it as built, or says what must change.

### X-274. What a solo arm is

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/2#4: one builder (code) or strategist (research) pinned to a model
- **The other:** 037/12#43: one model on every role and tier of the full team
- **Proposed:** Keep as built, and note that a solo arm then does not remove the team, so question 2 (team or model class) needs a true single-seat arm.

### X-275. Which judgement view reaches a judge

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/12#47: an insight reaches a judge only once the operator has written operator_view
- **The other:** dev/train/README.md: each pack ships baseline views in truth/views.toml that reach a judge, labelled as a default the operator has not set, and an operator views file overrides both
- **Proposed:** The operator chooses. If the baseline stays, write it into the rule, and note that views.toml sits outside the verification fingerprint.

### X-276. Verbatim prompts against redacted prompts in the artifact prompt log.

Chapter: Records of work, artifacts and documents

- **One text:** Verbatim text of the operator prompt [070/3#2]; the scrubber question is open [070/3#7]
- **The other:** The scrubber redacts before writing [102/3.5#4, 070/9.16#5]; PromptLog::append in crates/delphi-core/src/artifact.rs redacts first.
- **Proposed:** State one rule: the operator's words, redacted by the scrubber, otherwise verbatim. Close the open scrubber question.

### X-277. Whether host artifact capture Part B may be built.

Chapter: Records of work, artifacts and documents

- **One text:** Approved by the operator on 2026-12-14; the cross-family read did not run, so approval stands on the operator's words [070/9#2]
- **The other:** Part B slices start only once that read, or a delta read, has no open P0 against Part B [070/9#3, 070/9.12#7]
- **Proposed:** Keep the gate as stated until the operator says whether approval waived it. The draft keeps it as WORK-22.

### X-278. Surfaces that these records rely on are frozen or due for removal.

Chapter: Records of work, artifacts and documents

- **One text:** The recap is shown at the console's session start with new golden screens [084/5#6, 084/9#4]; the changes view, the operator's longer report and the first-run notice live in the console or narrator [032/4#2, 102/5#5, 102/7#9]
- **The other:** toc.md and the repository's AGENTS.md: the Ink console is frozen (bug fixes and protocol upkeep only) and will be deleted.
- **Proposed:** Name the app, or delphi chat where needed, as the surface for the recap, the change log, the operator's report view and the notice. Do not build the console half of the recap.

### X-279. Free-form script is promised on an approval card that may never appear.

Chapter: Records of work, artifacts and documents

- **One text:** Free-form script is shown in full on the approval card [095/7.3#5]; the card shows the size and blake3 [095/7.1#5] and an archive's manifest [095/7.2#8]
- **The other:** Output under missions/<id>/artifacts/ is Green, so no card is raised [095/7.1#3, 095/7.2#9]
- **Proposed:** Say that the card carries these when one is raised, and that Green writes carry them in the tool result or sidecar.

### X-280. Which layer applies to a host session outside every registered project

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** Outside a registered root the home layer plus the persistent default project apply, and learning goes to the default project (058/3.2#5, 058/3.3#3, 058/12#4)
- **The other:** The host resolution's last source is the home layer only, and admission excludes the default project (062/3.3.1#11, 062/3.3.1#23); describe() is recorded as saying 'home layer only' (058/23.1#17)
- **Proposed:** State one rule: either a host session outside a project uses home + default like the terminal, or say why a host gets home only. Until then PROJ-14 and PROJ-108 both stand.

### X-281. What happens when registration cannot write the marker

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** Registration may keep the identity centrally and report that the marker could not be written (058/3.1#5)
- **The other:** The recorded state of the code is that a marker that cannot be written fails the registration (058/23.1#8)
- **Proposed:** Decide which holds. If the code is right, drop PROJ-6.

### X-282. How the console token reaches a launcher

Chapter: The daemon, one per workspace

- **One text:** Tokens go over the spawn pipe or a TTY challenge, never through the environment or a file (005/2.1#10)
- **The other:** 136/3.1#2 replaces the spawn pipe; spawn.rs puts a one-use attempt secret in a 0600 handoff file, and the hello that presents it gets the console token
- **Proposed:** State the attempt-secret exception in DAEM-20 and cite posture-and-invariants

### X-283. The narrator's method list

Chapter: The daemon, one per workspace

- **One text:** 005/2.1#13 lists observe.diff and not kb.get
- **The other:** NARRATOR_METHODS in server.rs lists kb.get and not observe.diff
- **Proposed:** Take the code's list; the test already pins it

### X-284. Remembering the last workspace

Chapter: The daemon, one per workspace

- **One text:** By default the app does not remember it (130/9#3), and it shows the start screen with several daemons (130/3.2#3)
- **The other:** 136 OD-5 recommends reattaching to the last one (136/9#8); no operator answer is recorded
- **Proposed:** The operator decides; DAEM-65 states the default of spec 130

### X-285. Whether the app can answer a card

Chapter: The app's boundary, key and grants

- **One text:** 120/4.2#10 and 120/7#9: the app cannot answer a card and no app method answers one
- **The other:** Code: the `answer` grant has app.approval_resolve
- **Proposed:** Settled in the text as 'no request method answers a card'. Confirm that the driving chapter owns the answer rule.

### X-286. Whether the app starts a daemon

Chapter: The app's boundary, key and grants

- **One text:** 111/3.2#6: it never starts a daemon; 111/7#4: two programs and no other
- **The other:** Code: app/src-tauri/src/start.rs runs `delphi daemon start` on the Start click (spawn_sites.toml, citing spec 138a §2.6)
- **Proposed:** The later rule wins. APPB-10 and APPB-17 point to the driving chapter for Start.

### X-287. Grants given at terminal pairing

Chapter: The app's boundary, key and grants

- **One text:** 120/2#6: read and request
- **The other:** Code: TERMINAL_PAIRING_GRANTS is read, request, answer, control and review where the carrier sandbox is on
- **Proposed:** The driving chapter should carry the full rule; APPB-41 points to it.

### X-288. Files the app writes under the Delphi home

Chapter: The app's boundary, key and grants

- **One text:** 111/2#5: the app writes no file under the Delphi home
- **The other:** 120/12#4 puts key.json there and 120/15#4 consent.json; docs/guides/desktop-app.md also lists app/marks.json and app/exports/
- **Proposed:** State one rule: only <home>/app/, with one list of its files.

### X-289. When restart_pending is set and cleared

Chapter: The app's boundary, key and grants

- **One text:** 120/13.2#13: set after a successful apply, cleared when the daemon starts
- **The other:** 120/14#45: true exactly when installed and running identity differ
- **Proposed:** The later rule wins once section 11 is built. Until then the code follows the first.

### X-290. Whether the old v2 file is read on re-upgrade

Chapter: The app's boundary, key and grants

- **One text:** 120/15#63: the old v2 file is never read as authority again
- **The other:** 120/15#63, same clause: consent data is kept for keys still present in the legacy file, though the export holds none, so it can only come from the old v2 file
- **Proposed:** Decide whether consent data may be read from the exported file, or drop it and enroll again.

### X-291. How `delphi app approve` can replace a consent credential

Chapter: The app's boundary, key and grants

- **One text:** 120/15#74: replacing a credential needs `delphi app approve` for that key
- **The other:** 120/15#38: `delphi app approve` approves a pending pairing request and not a key already in the file
- **Proposed:** Define the replacement act, for example a re-enrollment request that approve lists.

### X-292. Whether terminal pairing gives answer and control today

Chapter: Driving work from the app

- **One text:** Code: crates/delphi-core/src/app_keys.rs gives read, request, answer, control and also review (with an offer of private) where the daemon's configuration says the carrier sandbox is on for every unattended seat
- **The other:** 138a/2.1#7 lists read, request, answer and control only, and the comment in crates/delphi/tests/app_grants.toml says the condition is 'not yet' proved
- **Proposed:** Keep DRIVE-11 as the rule for answer and control; let the chapter app-boundary-and-grants own the full pairing list with review and private; correct the comment in app_grants.toml

### X-293. Which turns count as a short reply

Chapter: Driving work from the app

- **One text:** 138a/13.11#4: D5 is a turn of 5 words or fewer
- **The other:** 138a/13.3#5 and crates/delphi-engine/src/route_infer.rs: five words or fewer, or opening with a listed reply word or phrase
- **Proposed:** Keep the fuller rule; it is what is built and measured. Note that a long instruction starting with 'go' or a number then goes to the latest agent and not to the orchestrator

### X-294. No private text on disk against rows that become private later

Chapter: Driving work from the app

- **One text:** 138a/14.4#2 (AC-21): after a session that read private-read rows, a byte scan of the cache finds none of their titles or bodies
- **The other:** 138a/14.9#11 (5c): a row cached before its session took the private-read mark was written in cleartext and stays until the next connected start
- **Proposed:** Narrow the acceptance check to rows that were private when they were written; the operator approved the accepted risk but AC-21 was never reworded

### X-295. An answer through screen sharing

Chapter: Driving work from the app

- **One text:** 138a/3#17: by charter it is a relay answer, and a relay may not approve Red without the authenticator code
- **The other:** 138a/2.2#5: the app accepts it as a local answer to any card, because Delphi cannot tell
- **Proposed:** Reword the charter so the rule matches what can be enforced: input on this machine's own screen or keyboard is local, whoever moves it

### X-296. What can be pinned

Chapter: The app's other actions and hardening

- **One text:** 138b/16.1#12: pins of a passage, an Encyclopedia page and typed text are not built
- **The other:** The comment on app.notes_pin in crates/delphi/tests/app_grants.toml says it pins a reply, a document or a passage, or typed text; app/src/screens/Pin.tsx offers only replies and documents
- **Proposed:** Check what the daemon accepts and correct the comment, or refuse the unbuilt forms in the daemon

### X-297. How many single keys are ratified, and whether [forge] ask_family_tools is editable

Chapter: Settings and ratification in the app

- **One text:** 138b/20.1#4 and 138b/20.6#3: PINNED_KEYS holds two keys, seats.spread and routing.max_cost_class; 138b/20.5#206 makes [forge]'s other keys `shown`
- **The other:** crates/delphi-core/src/lock.rs: PINNED_KEYS holds three keys, the third being forge.ask_family_tools. 138b/20.5#24 and 138b/20.5#202 say every ratified key stays editable and Red
- **Proposed:** Say the set is whatever PINNED_KEYS holds, name all three keys, and class forge.ask_family_tools as a ratified, Red, editable key

### X-298. What a failed first-unlink fsync does to an app apply

Chapter: Settings and ratification in the app

- **One text:** 138b/20.5#38 and 138b/20.9#75: publish the undo record again, roll back, reply ratify_commit_failed
- **The other:** 138b/20.17.4#7 and 138b/20.17.6#25: a bound apply only ever retries forward. The erratum governs, and the chapter limits the rollback path to unbound commits
- **Proposed:** Confirm that ratify_commit_failed can now come only from an unbound commit, or give the case where an app request sees it

### X-299. Whether the working answers of the last erratum are settled

Chapter: Settings and ratification in the app

- **One text:** 138b/20.17.8#6: the orchestrator's answers 'are not an approval'
- **The other:** 138b/20#2 and 138b/20.17#2: the operator approved the erratum whole on 2026-12-18; the body (138b/20.17.5#33, 138b/20.17.3#30) uses the answers as rules
- **Proposed:** Ask the operator to confirm refuse-at-start, the one lost notice and the pruning policy when approving this chapter

### X-300. How the connection is shown in the title bar.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** A dot and "Connected"; the rest is in a popover on click [138b/19.3#3]
- **The other:** The words `paired · <grants>` / `read-only` / `not attached` stay in the title row, never truncated, because specs 120 and 138a require them [151/9.2#21, 151/9.2#22]; the visual check asserts them [151/9.5#11]
- **Proposed:** Let the newer text win: dot and one state word (Connected, Read-only, Not attached) in the row, grants in the popover and aria-label. Change the visual check to match.

### X-301. The sidebar's groups.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Four groups NOW, KNOWLEDGE, ARCHIVE, TEAM, checked as four groups with Work Output under ARCHIVE [151/2.1#3, 151/9.2#8, 151/5#2, 151/9.5#5, 151/9.5#6]
- **The other:** Three sets of items, Work Output beside Library, Missions and Handoffs gone, no group titles given [138b/19.3#2]. The code draws NOW, KNOWLEDGE, ARCHIVE & TEAM (app/src/components/Chrome.tsx).
- **Proposed:** Adopt the three groups as built, name them in the text, and correct the visual check, which would otherwise fail a correct app.

### X-302. What happens to an answered item in the Decisions list.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** An answered one stays marked in place [151/9.2#16]
- **The other:** Answered items leave the inbox and are found in History; the next item opens [138b/19.5#10, 138b/19.5#2]
- **Proposed:** Keep an answered item marked until the operator moves on or the list is next refreshed, then remove it.

### X-303. What Defer does.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Defer only moves a card down the operator's own list [151/9.2#14]
- **The other:** Defer is a snooze recorded in the daemon that hides the item everywhere; a Red card cannot be snoozed [138b/19.5#7]
- **Proposed:** The snooze governs. Remove Defer from Red cards, or define it there as moving the card down the list.

### X-304. Whether Settings changes anything.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Settings shows and never changes [151/11.3#3]; ratifying needs /ratify or delphi chat [151/1.1#3, 151/3#3]
- **The other:** Settings edits and ratifies in place under `ratify` [138b/19#3, 138b/19#8]. The code has both: RatifySettings is drawn above the sentence "The app shows settings and never changes them" (app/src/screens/Settings.tsx).
- **Proposed:** The newer text governs, as drafted. Correct the stale sentence and the subtitle on the screen.

### X-305. Access shown in Settings.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** The connection words name the key's real grants [151/9.2#22]
- **The other:** The code always shows "Access: read-only (narrator scope)", also for a paired key with grants; recorded as found and not fixed [151/12.8#23], and still present in app/src/screens/Settings.tsx
- **Proposed:** Fix the row to show the grants. It misleads the operator about what the window may do.

### X-306. Work Output pictures.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** A tile shows the kind icon, not the picture, because no read serves it [151/11.2#4, 151/11.5#14]
- **The other:** Images and PDFs preview as images [138b/19.8#4]
- **Proposed:** The newer text governs. Name the read that serves the preview bytes (see gaps).

### X-307. Checklist row number 66 is used twice.

Chapter: delphi chat and retiring the console

- **One text:** Row 66 is /workspace set, show, clear, sessions, proposed and not approved (146/5.1#75)
- **The other:** Row 66 is the decisions pane's other acts, approved (146/12.2#17)
- **Proposed:** Keep 66 for the decisions pane and give /workspace the next free number (72). The ledger lint reads one line per row, so the clash can confuse it.

### X-308. Which key opens tool output

Chapter: Frozen: the console and narrator windows

- **One text:** Ctrl+O opens tool output (005d/3#4, 005d/4#9, 005e/7.2#12, 005e/10.1#3)
- **The other:** ui/src/app.tsx: Ctrl+O is link mode (specs/029) and Ctrl+T expands tool output
- **Proposed:** State Ctrl+T for tool output and Ctrl+O for links, as built; the frozen-console-panes chapter should carry the link key.

### X-309. The approval modes and the Shift+Tab cycle

Chapter: Frozen: the console and narrator windows

- **One text:** default, accept-edits, auto (005/3.1#8-#11, 005d/13#2, 005e/10.3#2)
- **The other:** ui/src/mode.ts and commands.json have four modes: shell-auto sits between accept-edits and mission-auto
- **Proposed:** Take the mode list and what each mode allows from approvals-and-cards and show four stops here.

### X-310. The blanket retirement of the narrator's data

Chapter: Frozen: the console and narrator windows

- **One text:** 005f/7 and 005e/9 are marked history
- **The other:** observe.state still carries started_ms, ended_ms, after and per-task tokens, and comments in observe.rs say the app's Work view reads the task times
- **Proposed:** Move FCON-91 to FCON-93 to the daemons chapter.

### X-311. The document viewer

Chapter: Frozen: the console and narrator windows

- **One text:** The browser path is dropped for a native Rust window (005c/2.2#7, draft)
- **The other:** The chromeless browser viewer stays later work (005e/1#4, approved); the native window stays later work (005d/11#2, approved)
- **Proposed:** Drop both. The app is the main interface, and neither design is built or scheduled.

### X-312. What 'trusted only' means by default, which decides whether untrusted text reaches the summary model

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 028/0#3: every document shows by default and ctrl+t narrows to trusted (ui/src/archives.ts starts with trustedOnly false)
- **The other:** 043/7.2#3 and 043/11.1#9 treat trusted-only as the default that the operator widens; 043/3.6#2 offers ctrl+t to reveal untrusted matches
- **Proposed:** If Summarize is built anywhere, always exclude untrusted passages unless the operator opts in for that summary, and do not tie it to ctrl+t. The nothing-found hint needs the same correction.

### X-313. What the left deck shows

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 096/2#2 to 096/2#5: running spans and recorded changes
- **The other:** Code and ui/README.md: the left deck is the knowledge window, and the activity log is in the desktop app. ui/src/screen.ts names the panes knowledge, chat, decisions
- **Proposed:** Record the knowledge window as the left deck. Check whether any activity rows are still drawn; if none are, drop FPANE-97 to FPANE-99 and keep only 'no reasoning is kept or drawn' (FPANE-96).

### X-314. Whether spec 034 is only history

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 034/0#1: superseded as a whole by spec 111 section 10, read as history
- **The other:** 034/5#11 to 034/5#16 describe daemon events and 'delphi tools' output. crates/delphi/src/toolreport.rs still implements 'delphi tools' and its metrics output
- **Proposed:** Treat only the panes as retired. Move the counters and alerts to a living chapter (quota-and-spend, or work-records).

### X-315. Whether untrusted documents can be linked to

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 029/3#6: untrusted documents are not offered, because the API never serves them
- **The other:** 028/0#3: a person at the window sees every document, untrusted ones included, and kb.get serves them there
- **Proposed:** State that the HTTP API never offers them and that the console opens them tagged. The reason in 029 holds only for the HTTP view.

### X-316. Whether delphi run may cause release files to be ratified

Chapter: Releases, install and update

- **One text:** 006/3.7#5: no `delphi run` can start it; A7.5 (006/9~A7-5-v4-Commit-protoco#45): ratification runs only in a manual terminal `delphi update`
- **The other:** 036/2#4, 036/2#8: in a signed build the first `delphi chat` or `delphi run` after the program changed refreshes and ratifies, while saying A6's rule is kept
- **Proposed:** Say that 3.7#5 and A7.5 govern the update and 036 governs the start-time refresh, and decide on purpose whether a headless or timer-started `delphi run` counts as the operator starting it

### X-317. REVIEW.md's owner and whether an update changes it

Chapter: Releases, install and update

- **One text:** 006/3#5, 006/3.7#4 and 036/7#6: REVIEW.md is a team file, seeded once, not refreshed by an update, and team files are never ratified by it
- **The other:** 006/3.7#3: the update's ratification covers REVIEW.md; 036/3#2 signs it as a release file
- **Proposed:** State that REVIEW.md is ratified only while its bytes equal the release's, and that an update does not rewrite the team copy

### X-318. How delphi update treats a Homebrew install

Chapter: Releases, install and update

- **One text:** 006/2.2#6: does not replace the program, merges core files and points to brew upgrade
- **The other:** 006/9~A7-7-v4-Symlink-and-ma#7 and #15: Cask and Cellar installs fall under the consent rule, so after consent the update overwrites the package manager's file, and there is no path test
- **Proposed:** Keep the brew upgrade behaviour for Homebrew; use consent only for other managed targets

### X-319. When the app and console are swapped

Chapter: Releases, install and update

- **One text:** 122/4#5: the app and console move before or with the program, and a failure leaves all three as they were
- **The other:** 006/9~A7-5-v4-Commit-protoco#6, #14 and #29: they are staged before the commit and swapped after it, so a swap failure leaves the program new and the app old
- **Proposed:** The later A7 order stands; limit 122 AC-5 to staging failures

### X-320. The installer's handling of the app

Chapter: Releases, install and update

- **One text:** 122/3#4 and 122/3#5: install.sh installs the app after the program, stops on a bad bundle, and removes the old app
- **The other:** 006/9~A7-6-v4-install-sh#2, #4, #7 and A7.5 step 10: install.sh writes to no shared target; the program's commit entry swaps the app and keeps .delphi-app.prev; nothing stops the script after the program is installed
- **Proposed:** A7 replaces 122 section 3 once built; make a bad bundle a refusal before the commit, as delphi update does

### X-321. What self-install may do

Chapter: Releases, install and update

- **One text:** 122/10.1#3: starts no process and never writes over a symbolic link
- **The other:** 006/9~A7-6-v4-install-sh#4 and A7.7: `self-install --commit` runs the protocol with its verification and follow-ups, and --manage-link permits a link's target
- **Proposed:** Say that 122's limits apply to plain `self-install` and give --commit its own rule

### X-322. Who may start an update

Chapter: Releases, install and update

- **One text:** 006/3.7#5: only the operator running the command; no daemon can start it
- **The other:** 006/9~A7-5-v4-Commit-protoco#45 and 006/9~A7-11-v2-Acceptance-cr#29 assume updates started by the daemon for the app
- **Proposed:** Reword INST-28: the daemon may start one on an app consent, but such a run ratifies nothing; align with the app-boundary chapter

### X-323. Path of the new generation directory

Chapter: Releases, install and update

- **One text:** 006/3.1#4: `.delphi/` in every spec means the workspace home
- **The other:** 006/9~A7-8-v4-Workspace-refr#3: `<ws>/.delphi/gen/<id>/`, which would nest a second .delphi inside the workspace home or put one in the project, breaking the clean-repo rule
- **Proposed:** Write `<workspace home>/gen/`, `current` and `aside/`

### X-324. What bare delphi opens

Chapter: First run, setup and capabilities

- **One text:** 059 says bare delphi opens the console throughout (059/2#4, 059/2#8, 059/4.3#3, 059/7#3, 059/11#2)
- **The other:** 154/6#6 says it opens the desktop app when installed, with a display and a terminal, otherwise delphi chat
- **Proposed:** 154 is later and matches start.rs. The chapter states FIRST-3 and says 'the interface' elsewhere. Confirm, and confirm that the installer should still report whether the full-screen console is present (059/3.3#2) while the console is due for removal.

### X-325. Whether an install without gh is verified provenance

Chapter: First run, setup and capabilities

- **One text:** 059/3.2#4 and 059/11#7: if provenance cannot be verified, installation stops; a weaker escape is opt-in, labelled and never selected automatically
- **The other:** 154/2.1#10, 154/2.3#3 and 154/2.3#5: without gh the installer automatically accepts a record whose signature it does not check, and calls it a lookup, not verified provenance
- **Proposed:** Let 154 win and define the requirement as 'a build record was verified or looked up'. State openly that the lookup is an automatic weaker check, labelled in its message.

### X-326. The exact first line of daemon_not_running

Chapter: First run, setup and capabilities

- **One text:** 154/1.1#7 and 154/3.2#2: the sentence with 'for this workspace' and 'Start delphi in a terminal, or keep working in pack mode', kept byte for byte
- **The other:** mcp_daemon.rs not_running_sentence: names the workspace, says 'from the project folder', and adds advice about starting the host session again (a specs/006 erratum)
- **Proposed:** The code's sentence is the current one. The chapter does not quote it. Quote it once, in the chapter that owns the 006 erratum, and point there.

### X-327. The health cache and changed protected files

Chapter: First run, setup and capabilities

- **One text:** 059/8#6: no health cache can suppress a changed protected file or a revoked credential
- **The other:** start.rs health_stamp binds the cached health only to the release and config.toml, and says nothing else is read, so a changed protected file does not make the next start run the doctor
- **Proposed:** Check whether another start path reports pending proposals. If not, add the ratify state to the stamp or narrow the rule.

### X-328. The first-launch project choice

Chapter: First run, setup and capabilities

- **One text:** 059/4.2#2 to 059/4.2#5: an interactive first launch in an unregistered directory offers the default project or registering the directory
- **The other:** The preflight in start.rs that I read (lines 1 to 480) offers no such choice; it uses the default workspace and prints a note
- **Proposed:** Confirm whether it is built elsewhere. If not, mark FIRST-37 and FIRST-38 as approved, not built.

### X-329. Which CLIs the capabilities map covers

Chapter: First run, setup and capabilities

- **One text:** 038/1#2 and 038/3#4 to 038/3#7: claude, agy, gemini and ollama
- **The other:** The header of host_caps.rs lists claude, agy, codex, copilot, gemini and ollama
- **Proposed:** Add the codex and copilot rows, with their commands and files, from the code.

### X-330. The command for withdrawing an endorsement, batch endorsement, and re-signing after rotation

Chapter: Xenia: federation, trust and records

- **One text:** 011/1.4#11, 011/1.4#14, 011/5.2#3, 011/8.1#2: endorse --withdraw, endorse --all-pending, republish --resign.
- **The other:** Code (crates/delphi/src/xenia_cmd.rs usage): retract <id>, republish --old <did>, and no --all-pending in the usage text or in Action::build. join also takes --org and --store.
- **Proposed:** Take the built names into the spec; mark --all-pending not built, or build it.

### X-331. Default review_by of a memory record

Chapter: Xenia: federation, trust and records

- **One text:** 012/5.1#3: default 90 days from updated.
- **The other:** Code (crates/delphi-core/src/xenia_action.rs, Action::build): 180 days from today.
- **Proposed:** Operator picks one; 90 is the approved value.

### X-332. What may be paused when the load is high

Chapter: Xenia: federation, trust and records

- **One text:** 011/13.2#6: pause your own heavy processes, by PID, when the load stays above 20; heavy processes include the gates and long test runs.
- **The other:** skills/cross-session-coordination: never stop a running cargo test, since its timed calls fail; pause only a build or clippy, between steps. The slot rules of the-shared-machine have also replaced the 13 threshold for starts.
- **Proposed:** Drop the numbers and the pause rule here and keep only the pointer to the-shared-machine.

### X-333. report.json is not accounted for in the file manifest

Chapter: Org bundles: format, trust and use

- **One text:** licence_acknowledged is written to .delphi-bundle/report.json (023/2.1#6)
- **The other:** Every file except files.json, sig.json and eval.json must be listed in files.json, and an unlisted file or changed entry fails step 5 (023/3.4#3, 023/10#8)
- **Proposed:** Add report.json to the exclusions, or write the acknowledgement before files.json is built and signed.

### X-334. Oversize vector cache

Chapter: Org bundles: format, trust and use

- **One text:** A cache over the limit is ignored with a note and the install embeds locally (023/8#7)
- **The other:** Step 12 fails when a cache is not under the caps (023/10#16); the acceptance check says 'fail or warn' (023/12#11)
- **Proposed:** Fail for the publisher at package, ignore with a note at add.

### X-335. What package --vectors embeds

Chapter: Making bundles, and outside plugins and skills

- **One text:** knowledge/ and skill references/ (027/5.1#2), and amendment A1 says the build follows that section as written (027/12#7)
- **The other:** knowledge/ only (027/10.2#10, 025/10.3#6)
- **Proposed:** Decide. If knowledge only, keep AUTH-47 as written; if A1 means references too, the publisher side and the adopter's chunk keys both need a change.

### X-336. Whether package ever asks the operator

Chapter: Making bundles, and outside plugins and skills

- **One text:** Local package needs no approval because nothing leaves the machine (027/6#7, 027/10.2#9)
- **The other:** package or publish asks the operator to confirm a public bundle's source-licence warnings (027/2.3a#2). The code also asks or refuses at package for a labelled bundle.
- **Proposed:** Ask once, at publish. Keep package silent except for printed warnings, unless the sensitivity-labels chapter requires more.

### X-337. Approval of the redaction report

Chapter: Making bundles, and outside plugins and skills

- **One text:** The human approves the report before package, and the scan is mandatory before package (027/2.3#5, 027/2.4#2, 027/6#5)
- **The other:** No command enforces the approval; it is a step of the skill (027/10.2#9)
- **Proposed:** Keep it prompt-only and say so; publish has the real gate.

### X-338. Is Delphi an MCP server elsewhere

Chapter: Making bundles, and outside plugins and skills

- **One text:** bundle serve is 'the one exception' to 'Delphi is not an MCP server' (025/4.4#7)
- **The other:** The contents list has a chapter on Delphi's own MCP server and its tools, and that server is live
- **Proposed:** Drop the 'one exception' wording (done). Consider whether bundle serve still earns its place beside search_kb.

### X-339. bundle sources add

Chapter: Making bundles, and outside plugins and skills

- **One text:** Built with specs/055 SK7 (027/2.3a#2)
- **The other:** The bundle command's usage and dispatch in crates/delphi/src/bundle_cmd.rs have no 'sources' subcommand
- **Proposed:** Marked approved, not built. Confirm against the library chapter.

## Low

### X-340. Whether native_sandbox = "never" and "always" do as named on every carrier.

Chapter: Security posture and authority invariants

- **One text:** 'always' and 'never' do as named, and the receipt is 'off' when disabled [137/8#16, 137/4.3#4].
- **The other:** Codex stays read-only whatever the setting [137/6#5].
- **Proposed:** State the Codex exception in the setting's rule, and say what its receipt shows under 'never'.

### X-341. Who enforces that only the sandbox class runs agent-chosen arguments.

Chapter: Security posture and authority invariants

- **One text:** Acceptance criterion: 'sandboxed is the only class that may run model-chosen arguments' [093/4#4].
- **The other:** The rule is documented in the list's header and not enforced by the test; the class is named 'sandbox' [093/9#3].
- **Proposed:** Keep as a documented (review) rule, as POST-89 states, and list it as prompt-only in context/invariant-enforcement.md.

### X-342. Where Red cards can be approved when away.

Chapter: Approval tiers, cards and answers

- **One text:** Any Red card is done in the console when you next attach [014/8.1#6]
- **The other:** Other Red cards can be approved by reply with step-up [014/7.1#2, 014/10#3]
- **Proposed:** Say 'merges, and Red cards without step-up'.

### X-343. The name of a permission mode.

Chapter: Approval tiers, cards and answers

- **One text:** The modes are `default`, `accept-edits` and `mission-auto` [015/7#3]
- **The other:** A session that was in `auto` stays in `auto` [015/10#2]
- **Proposed:** Use the three names; confirm that `auto` meant `mission-auto`.

### X-344. Whether an API endpoint can serve an authorized run

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/6#14: when a harness seat is refused, the other seat or the API serves the span
- **The other:** 092/6#15: no API key reaches the daemon, so only harness logins can serve an authorized run
- **Proposed:** Keep the later text (UNAT-97).

### X-345. The process limit of an authorized command

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/6#13: the user's current process count plus 512
- **The other:** 092/6#14: a named constant, 256 above the count at launch
- **Proposed:** Keep 256 (UNAT-116) after checking the constant in the code.

### X-346. Whether below-threshold text ever reaches the attended turn's tool-holding process

Chapter: Taint, provenance and launching a turn

- **One text:** 062/6.6#5, 058/24.18#13 and 058/24.18#42: never
- **The other:** 020/11#34 and 020/11#35: a child's result does, and later a read_untrusted answer
- **Proposed:** The later text governs; TAINT-57 and its check are written that way. Withdraw the absolute wording.

### X-347. Tier of seeded release files

Chapter: Taint, provenance and launching a turn

- **One text:** 001/5.1#9: the tier recorded in the signed core-manifest.json
- **The other:** Code: provenance.rs origin_default returns L5 for every file in the release zone
- **Proposed:** Say L5 if every manifest entry is L5; otherwise fix the code.

### X-348. Tainted writes to paths whose default is above L0

Chapter: Taint, provenance and launching a turn

- **One text:** 001/6C#2: refused
- **The other:** 145/2.2#5: allowed and marked
- **Proposed:** 145 names this sentence and replaces it. Written as allowed and marked; TAINT-29 keeps the separate bar on context/domains/**.

### X-349. Approval state of 003-A1, 145-A3 and 145-A4

Chapter: Taint, provenance and launching a turn

- **One text:** Headings: approved by the operator, 2026-12-16, with their words
- **The other:** The bodies end `Needs the cross-family red-team read and the operator's approval` (003/6#2, 145/11#2, 145/12#2)
- **Proposed:** Treated as approved on the quoted words. Confirm that the red-team read of PRs 1261 and 1262 happened.

### X-350. Whether spam passes inspection

Chapter: What the orchestrator may read and plan from

- **One text:** An item passes unless it is unclear, looks_hostile or asks for authority, so spam_or_noise passes (058/24.15#87)
- **The other:** The retroactive card excludes spam_or_noise (058/24.15#80)
- **Proposed:** Use one pass test for both, and fail spam_or_noise in it.

### X-351. Whether library claims may enter an acting turn as text

Chapter: What the orchestrator may read and plan from

- **One text:** Retrieval covers library claims, and passages at or above the threshold go in as text (058/24.2#7, 058/24.2#15)
- **The other:** A read-write span gets claim pointers, never claim text, citing spec 055 section 5 (058/24.1#7)
- **Proposed:** Settle against the library chapter. If the claim's recorded tier is L3 or higher, text is consistent with the rest of this chapter.

### X-352. Header comment of crates/delphi-engine/src/talk_only.rs

Chapter: What the orchestrator may read and plan from

- **One text:** The child starts at the plan's start tier, never raised by a yes, and the card follows decide(plan) alone (058/24.20.2#4, 058/24.20.5#4; the code body does this)
- **The other:** The module header still says a child 'starts at the operator's trust on yes' and that any acting child waits for approval; the read_untrusted tool description also says 'an acting role waits for the operator's approval'
- **Proposed:** Correct the comment and the tool description. The description is prompt text the planner reads.

### X-353. What the permission does to the label.

Chapter: Private, internal and confidential

- **One text:** 121/8#6: the operator lowers an output's label by clearing traits or by the permission
- **The other:** 121/5#8: a document that includes private material by permission keeps the private label
- **Proposed:** Say that only the drop answer lowers the label.

### X-354. Status of the private-read mark spec.

Chapter: Private, internal and confidential

- **One text:** 103/0#2: status draft, it governs only as a proposal
- **The other:** 103/7.1#3 to 103/7.1#9 record the operator's decisions and slices as built; the code in crates/delphi-engine/src/private_read.rs implements the mark
- **Proposed:** Treat it as in force and record the approval when this chapter is approved.

### X-355. The canonical role list

Chapter: Roles, manifests and the registry

- **One text:** The manifest schema enumerates nine ids [001/2.1#2], and the librarian spec calls itself the tenth role [013/1#2, 013/8#5]
- **The other:** 067/1#3, 067/1#7 and 067/1#11 add three, and frontmatter.rs ROLES holds thirteen, including validator
- **Proposed:** Use the thirteen in ROLE-26, and call the librarian the next role, not the tenth.

### X-356. A bundle with [extends] today

Chapter: Roles, manifests and the registry

- **One text:** The table is a harmless grouping that loaders ignore [041/5.1#2]
- **The other:** delphi bundle validate fails an unknown top-level table, so an author who follows the spec today gets a refusal
- **Proposed:** Keep the 'not built' mark next to the example until the parser accepts it.

### X-357. Arguments of propose_admin_action

Chapter: Roles, manifests and the registry

- **One text:** The sequence diagram calls it with kind: auth_guide [069/3#3]
- **The other:** The schema has action_type, has no auth_guide value and refuses extra properties [069/5.2#3]
- **Proposed:** The schema and the code stand; drop the diagram's call.

### X-358. The role-guidance cap

Chapter: Roles, manifests and the registry

- **One text:** 4 KiB in total per role across all bundles [041/5.3#2]
- **The other:** One file per role, at most 2 KiB [041/2#5]
- **Proposed:** The 4 KiB value is the later, approved one. State it once, and have the bundles chapter point here.

### X-359. [agents] enabled list

Chapter: Roles, manifests and the registry

- **One text:** Binary enablement is replaced; there is no enabled list [063/1#2, 063/3.1#2]
- **The other:** config.example.toml still ships an active enabled = [...] line, called a legacy fallback
- **Proposed:** Remove the line from the example.

### X-360. The on-demand skill allowlist

Chapter: How the architect, strategist and other roles work

- **One text:** 124/18#6: three allowlisted skills (reading-labels, work-breakdown-structures, critical-path-sequencing)
- **The other:** Code: skills/CATALOG.md lists four in ON_DEMAND_SKILLS, adding load-aware-scheduling; 158/3.2#11 also calls that skill on demand
- **Proposed:** State the allowlist as four in METHOD-6 once checked against crates/delphi/src/lint.rs.

### X-361. The strategist worker's exact tool list

Chapter: How the architect, strategist and other roles work

- **One text:** 124/16.2#2: exactly the three research tools beyond the read tools
- **The other:** Code: agents/strategist/AGENT.md ends every task with record_finding, a write tool from a later spec
- **Proposed:** Reword METHOD-25's check to 'the three research tools and record_finding beyond the read tools', after checking worker_tools.

### X-362. How many canonical roles there are

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** 'The nine roles stay in the orchestrator's dispatch index' [041/4.2#7]; the core-logic list names nine [077/2#2]
- **The other:** The skill description lists thirteen [077/3.4.1#3], and the charter's role table is noted to lack validator and advocate [107/11.10#12]
- **Proposed:** Say 'the canonical roles', as the chapter does, and let the roles chapter own the list. The charter gap needs its own change by the operator.

### X-363. The number of nodes in Level 2

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** 2 to 3 node linear chain [003/2#6]
- **The other:** 'Linear 2-node chain', with three roles listed [077/3.1#7]
- **Proposed:** Keep 2 to 3, as the chapter does.

### X-364. Where the envelope check applies

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** Every envelope is validated against the schema, and check handoff fails one without done_when or stop_when [001/4#2, 082/5#3]
- **The other:** The schema says envelopes built by code do not carry done_when; only an authored envelope is checked for it
- **Proposed:** Say that the check covers authored envelopes, or fill the fields in code.

### X-365. The form of the attribution line

Chapter: The orchestrator: routing, briefing and delegation

- **One text:** `<badge> <display_name> (orchestrator) via delphi` [077/3.1#10, 077/5#9]
- **The other:** The briefing's fixed line in briefing.rs says `badge Name (role, via delphi)`
- **Proposed:** The identity chapter owns the form; the chapter restates neither.

### X-366. The builder's mascot mouth.

Chapter: Names, badges, headers and personas

- **One text:** The mascot follows the badge and the builder keeps `•───•` [087/10#4]
- **The other:** avatar.rs draws `•===•` (blink `>===<`), widening the badge's anvil mouth.
- **Proposed:** Keep the code: it follows the badge. Correct the text.

### X-367. The scout's mascot blink closes all three eyes.

Chapter: Names, badges, headers and personas

- **One text:** The scout closes one eye at a time, never all asleep [087/3.1#16], and mascot faces follow the badge [087/10#4]
- **The other:** The mascot table gives `- - -` [005a/4#5], and avatar.rs still has blink_face `- - -`.
- **Proposed:** Let the mascot follow the badge, or drop the question with the mascots if they go with the frozen console.

### X-368. The scout's alarm badge.

Chapter: Names, badges, headers and personas

- **One text:** `● ! ●` [005a/4#10]
- **The other:** avatar.rs badge_cells has no Alarm case for the scout and shows its idle `•••`, so an alarm looks like rest.
- **Proposed:** Add `●!●` in code, or decide that the scout has no alarm face.

### X-369. The contrast floor for light colours.

Chapter: Names, badges, headers and personas

- **One text:** 4.0:1 on light backgrounds [087/2#8]
- **The other:** Comments in research.rs and avatar.rs say every light text value reaches 4.5:1 by an operator decision of 2026-11-14, and add a separate light fill colour at 3:1.
- **Proposed:** Adopt the stricter values and name the fill colour in the text.

### X-370. The ASCII badge switch is described as provisional.

Chapter: Names, badges, headers and personas

- **One text:** `DELPHI_ASCII_BADGES=1` is proposed and 'the name is not final' [087/6.2#2]
- **The other:** ascii_badge.rs implements that name, and a host-side key `[mcp] badge_ascii` that no source clause mentions.
- **Proposed:** Confirm both names as settled.

### X-371. The roster line may lead a response, but every message opens with exactly one header.

Chapter: Names, badges, headers and personas

- **One text:** The roster line may lead a response [087/5.4#3], and roster lines are 'not affected' [087/14.3#38]
- **The other:** Every message to the operator in scope opens with exactly one agent header [087/14.3#2]
- **Proposed:** Say that the roster line, when used, comes under the header or stands alone.

### X-372. Worked example of a one-off agent's badge.

Chapter: Names, badges, headers and personas

- **One text:** `⟦•_•⟧ Sisyphus (flaky-test-hunter, via delphi)` [087/4.3#5]
- **The other:** The pool gives that name the face `×_×` [087/4.1#39]
- **Proposed:** The chapter uses the pool's face in the example.

### X-373. Does a host write read taint state?

Chapter: Messages between agents and sessions

- **One text:** The server reads the store's last `taint_seq` for `writer.seen_taint_seq` when the call arrives [001/6H.6#8]
- **The other:** `No write reads a taint row` in the same clause, and the test `writes_never_read_taint` [001/6H.6#8, 001/6H.13#21]
- **Proposed:** Keep both by saying where the counter is stored: a store header or counter field, not the last `taint` row. The chapter says only that no write waits, or fails, because of a taint row.

### X-374. What a record carries after a read

Chapter: Messages between agents and sessions

- **One text:** Decision OD-13 says records written afterwards carry `after_messages` [001/6H.12#24]
- **The other:** A record carries `writer`, and the `after messages` line is derived when shown [001/6H.6#8, 001/6H.6#9]
- **Proposed:** The chapter follows 6H.6, the later design. Drop the OD-13 wording.

### X-375. agy's subagent mark is stated two ways

Chapter: Messages between agents and sessions

- **One text:** `conversationId` different from `rootConversationId`, or no `rootConversationId` [001/6H.6#44, 001/6H.13#20]
- **The other:** Only `conversationId != rootConversationId` for the silent hooks [001/6H.13#11]
- **Proposed:** Use the first form everywhere, through one shared function.

### X-376. The set of hook events against code

Chapter: Messages between agents and sessions

- **One text:** `EVENTS` holds six events and grows to nine with `messages`, `stop` and `pre-compact` [001/6H.1#9, 001/6H.8#18]
- **The other:** `crates/delphi-engine/src/host_hooks.rs` `EVENTS` holds seven, `post-tool` included
- **Proposed:** Drop the counts here; let the hooks chapter hold the list. The chapter states no count.

### X-377. The rule line in AGENTS.md

Chapter: Messages between agents and sessions

- **One text:** AGENTS.md carries a fixed sentence about messages from another session [001/6E.6#3] (MSG-28)
- **The other:** The current AGENTS.md does not hold that sentence. It says a relay-led message opens with the messenger's relay line only, and refers to the cross-session skills
- **Proposed:** Require the meaning, not the exact sentence, or restore the sentence.

### X-378. Who is offered repo_*

Chapter: What a role's worker may read and write

- **One text:** Every role on every host that loads Delphi's server gets read-only git [157/4#3]
- **The other:** Offered only to roles whose worker reads the project natively; other callers get not_offered [157/4#36, 157/4#25, 157/4#38]
- **Proposed:** The narrower text is taken here. Drop the 'every role' sentence.

### X-379. What compile does with an unapproved edit to a governed file

Chapter: What a role's worker may read and write

- **One text:** Compile emits the approved bytes [126/17.1#3, 126/17#13]
- **The other:** Compile labels a file with no record, or mismatched bytes, as untrusted [126/15#53]
- **Proposed:** State both cases: with an approved copy, emit it; with none, compile the draft labelled untrusted.

### X-380. Whether the architect has a write path to specs

Chapter: What a role's worker may read and write

- **One text:** A specs/** write grant is future work and no new write path is added [157/3#2, 157/13#3]
- **The other:** propose_spec is approved as a write path for the architect's worker [126/15#6]
- **Proposed:** Not a real conflict if 157 is read as ruling out only a native grant. The chapter reads it that way; confirm.

### X-381. The signature form

Chapter: Where agents run, and the MCP server

- **One text:** (role) via delphi (072/3.1#2, 072/3.1#3)
- **The other:** docs/guides/using-delphi-from-other-tools.md and the served display lines use (role, via delphi)
- **Proposed:** Let Names, badges, headers and personas own the string.

### X-382. What a help answer returns

Chapter: Where agents run, and the MCP server

- **One text:** A handoff id (062/15#4)
- **The other:** A help_id; a handoff envelope per answer is not built (062/6.2#2)
- **Proposed:** Use help_id.

### X-383. Who answered_by names

Chapter: Where agents run, and the MCP server

- **One text:** The last role consulted, else the orchestrator (062/6.2#2)
- **The other:** The author of the answer (062/6.4#5)
- **Proposed:** The later text wins, as the chapter states it.

### X-384. Where an imported agenda goes

Chapter: Where agents run, and the MCP server

- **One text:** Staged in missions/ and presented at the next /retro (072/8.3#4)
- **The other:** The guide says it is saved under missions/agendas/, where the operator reads it; mcp_host.rs says the MCP process writes that file itself
- **Proposed:** State the real path and writer, and check that /retro shows it.

### X-385. How new sources reach the operator

Chapter: Where agents run, and the MCP server

- **One text:** Decision cards, at most 5 a run (098/18#11)
- **The other:** A list and a digest line by default, not cards (098/0#2)
- **Proposed:** The later text wins; keep the card rule only for triage = cards.

### X-386. Is the closing summary required?

Chapter: Where agents run, and the MCP server

- **One text:** Required; the card is not complete without it (098/11#2, 098/14#14)
- **The other:** context/invariant-enforcement.md says it is best effort by design: the daemon reports whether one was recorded and never holds the result back
- **Proposed:** Say expected and reported, not required.

### X-387. Two approved sections still carry a banner saying the amendment that changes them is proposed.

Chapter: The plugin, the launch path and delphi connect

- **One text:** 'Proposed, not approved: amendment 074-A1' [074/10.2#2, 074/12.4#2]
- **The other:** 074-A1 approved by the operator on 2026-12-16 [074/14#2]
- **Proposed:** The rewrite treats 074-A1 as approved. Remove the banners if the old text stays in use.

### X-388. The Copilot release comparison waits for a live proof that the spec does not record, while the code compares and cites that proof.

Chapter: The plugin, the launch path and delphi connect

- **One text:** Copilot stays as it was until the proof is recorded [074/12.1#6, 074/12.6#11]
- **The other:** crates/delphi-engine/src/mcp_check.rs, check_copilot: proven on Copilot CLI 1.0.123 on 2026-12-12, from 0.7.0 to 0.7.1
- **Proposed:** Record the proof and drop the condition from PLUG-46.

### X-389. The older text says ecosystem/agy is not created until a proof, and that ecosystem/ holds JSON and Markdown only; the repository has ecosystem/agy/delphi with an SVG logo.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [071/3#7, 071/3#8, 071/10#12]
- **The other:** ecosystem/README.md, section Antigravity (spec 147)
- **Proposed:** Add the agy directory to the layout table with a pointer to 'What differs by host', and widen the file types to include the logo.

### X-390. The search directories: the text gives one list for every host; the code omits ~/.claude/local for Copilot and Codex.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/3#10]
- **The other:** crates/delphi/src/connect_cmd.rs, Template.dirs
- **Proposed:** Say that ~/.claude/local is for Claude Code only.

### X-391. The Codex install command: the recorded proof used repository@branch, while the later proof and the code's update refusal use --ref.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/10.5#6]: codex plugin marketplace add 'jessevondoom/delphi@main'
- **The other:** [074/12.6#3]: codex plugin marketplace add jessevondoom/delphi --ref v0.7.0
- **Proposed:** Pick one form for all printed text. Both were run; the code prints both in different places.

### X-392. The form of consent.

Chapter: What differs by host

- **One text:** 147/2.7#7: a [Y/n] prompt for the status line, where Enter means yes.
- **The other:** 110/9#5 and 147/2.6#10: a typed yes for other files the operator owns.
- **Proposed:** Use one form for every file the operator owns.

### X-393. What rules/AGENTS.md holds.

Chapter: What differs by host

- **One text:** 147/2.4#7: the brief line, the reflex and REPO_RULES, as output of delphi_md.
- **The other:** Code host_install.rs delphi_md includes the brief line and the reflex but not REPO_RULES.
- **Proposed:** Drop the repository rules from the text: the delphi skill already carries them.

### X-394. Whether a hook resolves mentions in Copilot.

Chapter: What differs by host

- **One text:** 148/3#7 and 148/4#15: a Copilot hooks file ships and prompt-hook output reaches the model.
- **The other:** Code host_install.rs has_prompt_hook is false for copilot, so Copilot's instruction section still says no hook resolves a mention in this host.
- **Proposed:** Reword the sentence for Copilot so that it holds with or without the hook.

### X-395. Pack size figures

Chapter: Role packs, worker files and session hooks

- **One text:** Spec 156 records the orchestrator's pin as 26,769 and tests for it (156/1#5, 156/6#4). Spec 106 §9 records architect 21,402 and orchestrator 27,556 (106/9#27)
- **The other:** The constants in crates/delphi/src/pack_size_tests.rs are orchestrator 27,555 and architect 21,503
- **Proposed:** Take the numbers from the constants when the budget file is made. Keep no measured sizes in the spec.

### X-396. The pre-tool matcher

Chapter: Role packs, worker files and session hooks

- **One text:** The matcher is Bash, so the hook runs for shell commands only (106/15.4#2, 106/15.7#10)
- **The other:** The generated hooks.json has the matcher Bash|WebFetch
- **Proposed:** Record the matcher as Bash|WebFetch and point to the sources chapter for the second part.

### X-397. What a hook writes

Chapter: Role packs, worker files and session hooks

- **One text:** A hook writes only its own marker and counter files (105/1.1#2)
- **The other:** Hooks also write the delivered-advice file (106/15.4#5) and the status-line role record (105/15.1#4), and will write a header-miss counter and a pre-compaction marker (105/15.2#5, 105/15.2#7)
- **Proposed:** Reword to: writes only its own small per-session files and its trigger cache.

### X-398. What the prompt hook opens when there is no @ in the prompt

Chapter: Role packs, worker files and session hooks

- **One text:** No workspace file other than the config and its own counter (105/2#4, 105/12#6)
- **The other:** The next prompt after a compaction must look for the marker (105/15.2#11), and the code opens the packs when a role is named in words or a default duty applies
- **Proposed:** Keep the 150 ms target as the rule and drop the file list, or extend the list.

### X-399. The older worker names

Chapter: Role packs, worker files and session hooks

- **One text:** Accepted for one release (106/13.2#10)
- **The other:** The code still accepts them and names no release for their removal
- **Proposed:** Name the release that removes them, or keep them without a limit.

### X-400. Name of the routing event

Chapter: Choosing a model, and failing over

- **One text:** The choice is recorded in the existing routing event as scaling_rationale (056/3.1#6)
- **The other:** Later text calls the event model.assigned (056/10#6, 056/10.5#8, 056/10.6#17)
- **Proposed:** Use model.assigned in ROUTE-82, once the field name is confirmed in code.

### X-401. Order of preference at a promotion

Chapter: Choosing a model, and failing over

- **One text:** Prefer a model whose reasoning is replayable from the failed one, then another family (002/4.1#25)
- **The other:** The ladder: same model on another endpoint, then closest tier, own lineage first at a tier (035/3#10)
- **Proposed:** The ladder is later and is what the code does. Treat 002/4.1#25 as superseded, as this chapter does.

### X-402. Where a rate-limited call fails over

Chapter: Choosing a model, and failing over

- **One text:** Only to the next endpoint in the ratified [access] order (002/3.1#6)
- **The other:** The router chooses by the ladder and failover order over the whole pool (035/3#4, 035/3#10)
- **Proposed:** Keep only the boundary (within allowed_endpoints), as ROUTE-50 does.

### X-403. Several labels for one-family results

Chapter: Choosing a model, and failing over

- **One text:** homogeneous_retry: true (002/4#12, 056/8#11)
- **The other:** homogeneous or degraded_tier (002/4.1#28); Homogeneous (low diversity) (056/10#3)
- **Proposed:** Choose one field name for a retry and one for a Council, and list both in one table.

### X-404. The shape of incomplete_rows

Chapter: Quota meters and session spend

- **One text:** Unit has one incomplete_rows field per unit (149/10.2#2).
- **The other:** The counts are incomplete_rows.units and incomplete_rows.aic, and they are per group (149/10.2#4, 149/10.9#3, 149/10.9#15).
- **Proposed:** Use one count inside each Unit and one inside each group; drop the dotted names.

### X-405. Whether overage affects routing

Chapter: Quota meters and session spend

- **One text:** extra_usage is shown, never acted on (149/9#3).
- **The other:** Billable overage stops a reached meter from resting the pair (149/5#5, 149/7#11).
- **Proposed:** Say that overage is never bought or switched on, but is read when deciding whether a pair is out.

### X-406. Whether headroom is shown in council_frame with routing off

Chapter: Quota meters and session spend

- **One text:** council_frame and capabilities show headroom beside each seat, with no condition (149/4#12).
- **The other:** advise is what shows headroom in council_frame, delphi quota and the doctor, and with the setting off nothing changes (149/5#3, 149/1#6).
- **Proposed:** Show it always; the setting changes order only.

### X-407. A policy test case that cannot occur

Chapter: Quota meters and session spend

- **One text:** A policy estimate of 89 with rows_reach_limit: true at limit 100 stops and asks (149/10.9#25).
- **The other:** rows_reach_limit is true only when one of the two totals reaches the limit, and the policy estimate is the maximum of those totals, so it would be at least 100 (149/10.5#7, 149/10.5#18).
- **Proposed:** Drop the case.

### X-408. What a Claude host gets

Chapter: Quota meters and session spend

- **One text:** A host with no reader returns freshness: missing and host: unknown (149/10.3#13).
- **The other:** In v1 a Claude host gets unsupported_host with null figures (149/10.3#12, 149/10.10#10), while the shape names claude as a host value (149/10.2#2).
- **Proposed:** Use unsupported_host for every host without a reader, with host set when it is known.

### X-409. The flag that turns the Claude approval bridge on

Chapter: Access, credentials and the tool bridge

- **One text:** 009/7B#5: --permission-prompt-tool stdio; --permission-prompts host alone auto-denies everything
- **The other:** 009/7B#6: with --permission-prompts host every request reaches Delphi
- **Proposed:** Keep 009/7B#5, which was tested. The chapter does.

### X-410. Whether an unratified config edit becomes a proposal the operator is asked about

Chapter: Access, credentials and the tool bridge

- **One text:** 009/5#7, 009/9#5, 010/3#2, 020/3#2: staged as a Red-tier proposal
- **The other:** 009/10#26: no card is raised, and /ratify is the review
- **Proposed:** Say 'waits for /ratify' everywhere and drop 'Red-tier proposal', which suggests a card.

### X-411. Whether Delphi is an MCP server for other tools

Chapter: Access, credentials and the tool bridge

- **One text:** 010/1#5, 010/11#2, 020/1.1#2: not in scope or post-v1
- **The other:** The contents list and config.example.toml [mcp]: `delphi mcp` is a built MCP server for host tools
- **Proposed:** Drop the old non-goal; the chapter does. The host-first-and-mcp chapter owns the subject.

### X-412. How an agy Builder's commands run

Chapter: Access, credentials and the tool bridge

- **One text:** 020/8.7#4: run_command is 'sandboxed, classified, approved'
- **The other:** 009/7#2 and config.example.toml: the OS sandbox is optional and off by default
- **Proposed:** Say 'through Delphi's run_command and its rules', as the chapter does.

### X-413. Copilot options described as always passed

Chapter: The carrier contract and each CLI

- **One text:** --deny-url, --disallow-temp-dir, --secret-env-vars, --session-id, --max-ai-credits and --usage-output-file are S1, some 'always' (051/2.2#11, 051/2.2#16, 051/2.2#18, 051/2.2#19, 051/2.2#20).
- **The other:** The S1 launch as built passes none of them (051/7#3), and copilot.cov lists all but --disallow-temp-dir as planned S2.
- **Proposed:** Follow the manifest, as the chapter does.

### X-414. Codex -C, -o and --no-daemon

Chapter: The carrier contract and each CLI

- **One text:** All S1 (047/2.2#5, 047/2.2#21, 047/5#6).
- **The other:** codex.cov marks --cd and --output-last-message 'na', and notes --no-daemon is not a flag of exec in 0.165.0. It also still marks 'cmd exec' as planned although its flags are used.
- **Proposed:** Follow the manifest and mark exec 'used'.

### X-415. The list of dispositions

Chapter: The carrier contract and each CLI

- **One text:** Five words: used, slice Sn, read-only, refused, n/a (046/1#2).
- **The other:** operator-only is used throughout (046/3.2#4, 046/11#4) and in the manifests.
- **Proposed:** Adopt the six words of the manifests, as CARR-1 does.

### X-416. Whether the workspace bootstrap runs processes to find tools.

Chapter: The turn loop, context and single-turn calls

- **One text:** T4: 'a lookup, no process is run' (045/3#6)
- **The other:** loopctl has no I/O except the directory listing 'and --version probes, which run through ExecEnv' (045/4#2)
- **Proposed:** Keep the lookup. loopctl.rs looks for the file on the path and runs nothing. Drop the probes wording.

### X-417. Limits per endpoint or per credential.

Chapter: The turn loop, context and single-turn calls

- **One text:** The confirmed limits are 'for each endpoint' (143/8#8)
- **The other:** Keyed by credential, not by endpoint (143/2.3#9, 143/2.3#10)
- **Proposed:** Per credential, as in the later design text; the chapter states that.

### X-418. How often a notice may appear.

Chapter: The turn loop, context and single-turn calls

- **One text:** Once for each cause in a day, across all jobs (143/2.7#4, 143/5#19)
- **The other:** One notice for a job and a cause in a day (143/6.1#7)
- **Proposed:** Per cause across jobs, as in the rule and the test.

### X-419. Which slices must merge before repeats can be skipped.

Chapter: The turn loop, context and single-turn calls

- **One text:** The continuity checks and the trust computation (058/25.2#28, first sentence)
- **The other:** Those two and the settings slice (058/25.4#8, and the default sentence in 058/25.2#28)
- **Proposed:** All three; the chapter states that.

### X-420. Build state of the prompt budget and the heard rule.

Chapter: The Council

- **One text:** Nothing is built [131/0#2]
- **The other:** 099/8.1#6 cites prompt_budget::fit in use; prompt_budget.rs, refusal.rs, ipr.rs and council.rs hold the budget, the task head, the matcher and heard. capabilities.rs still says effective context limits are not probed
- **Proposed:** The chapter treats them as current except the ceiling probe (COUN-81). The reading-only offer (COUN-84), the half-budget retry (COUN-88) and the neutral token-ratio check (COUN-46) were not confirmed in code.

### X-421. Whether a decline may affect a decision.

Chapter: The Council

- **One text:** A decline makes a seat not heard, and below two heard the Council escalates [131/3.4#4, 131/3.4#5]
- **The other:** Comments in refusal.rs and council.rs say the decline check is diagnostic only and is never read by a decision, citing spec 078
- **Proposed:** The approved spec 131 governs; correct the comments.

### X-422. Which linter checks the record.

Chapter: The Council

- **One text:** lint_spec.py rejects a record without the Minority Report [003/4.1#7]
- **The other:** The code uses lint_artifact in council.rs, run by delphi lint
- **Proposed:** Name delphi lint in the chapter once confirmed.

### X-423. When a seat moves to another family.

Chapter: The Council

- **One text:** Only to span two families or when require_families asks [131/7#4]
- **The other:** council.rs also has [seats] spread = all, from spec 132, which moves seats apart when three or more families are usable
- **Proposed:** Add the spread setting here, or cross-reference the chapter that holds it.

### X-424. The closed list of Council states.

Chapter: The Council

- **One text:** Five states [062/7.3#3]
- **The other:** The council_status tool description also has convening, and the tail ends on cancelled [123/7#5]
- **Proposed:** Add convening and cancelled to COUN-10.

### X-425. How many standing-consent Copilot launches may be reserved at once

Chapter: Panels and seats from other families

- **One text:** At most 16 under a cap of 16 (104/14#30)
- **The other:** Only one may be unresolved at a time, from its reservation on (104/14#44)
- **Proposed:** The later one-at-a-time rule wins. Drop the sentence about 16.

### X-426. Merging equal dissent items

Chapter: Panels and seats from other families

- **One text:** P0 and P1 items are merged by text with 'raised by' names, and a test proves it (086/4.2#2, 086/7#7, 086/12#4)
- **The other:** Dropped as written: the record is verbatim and is not merged; only the card groups lines by seat (086/8#6)
- **Proposed:** Keep 086/8#6 and drop the merge half of the test in 086/12#4.

### X-427. When a foreign seat's Round 1 abstention shows

Chapter: Panels and seats from other families

- **One text:** Only once the barrier releases; states are running, answered and abstained (089/16#4)
- **The other:** council_panel.rs shows it at once and has a fourth state, waiting_on_barrier, citing spec 123 section 17
- **Proposed:** Follow the code. An abstention carries no stance, so showing it breaks no blindness.

### X-428. What standing consent covers

Chapter: Panels and seats from other families

- **One text:** ask_family and a Panel's foreign_seats (104/5#6)
- **The other:** Also host.review (request_review) (104/14#18)
- **Proposed:** List all three, as PANEL-78 does.

### X-429. Caching of the identity check

Chapter: The spec gate and the current set

- **One text:** The result is cached per git directory and HEAD for the daemon's run (070/10#16).
- **The other:** The build takes the later review's finding: no cached negative match (070/10#25). A key on HEAD also misses new refs, though the check reads every ref (070/10#14).
- **Proposed:** Cache positive matches only. The chapter states it that way.

### X-430. Orphan files

Chapter: The spec gate and the current set

- **One text:** The compile fails when an output file has no source (088/4.3#2).
- **The other:** The compile removes the orphan in the same run and only --check names it (088/2#8, 088/14.2#5, 088/15#3). The code does the latter.
- **Proposed:** Remove the orphan from the compile's refusal list and keep it as a finding of --check.

### X-431. Who may read the compiled tree

Chapter: The spec gate and the current set

- **One text:** No code outside the specs commands and their renderer reads the output tree (088/2#7, 088/8#11).
- **The other:** The MCP tools specs_show and specs_list read data/<stem>.json (088/10.3#2, 088/13.2#3).
- **Proposed:** Reword to: no code outside the specs commands, their MCP counterparts and the renderer.

### X-432. Columns of the index

Chapter: The spec gate and the current set

- **One text:** The index has a tier column (088/5#3).
- **The other:** crates/delphi/src/spec_views.rs prints Spec, Title, Status, Group, Supersedes / superseded by and Summary, with no tier.
- **Proposed:** Follow the code; tier is 0 for every spec until stage 2.

### X-433. Builder and spec files

Chapter: Writing and approving a spec

- **One text:** The builder never edits a spec, with no exception (134/2.1#5, 134/2.2#2, 134/2.4#2); step 7 of spec-driven-build still says never edit the spec yourself
- **The other:** GOVERNANCE.md 1.4 and section 2 and agents/builder/AGENT.md section 2 item 6 now allow a daemon-bound commit of the architect's text
- **Proposed:** Keep never authors, rewords or approves here, with the bound commit in host-worker-reach.

### X-434. When to split a spec

Chapter: Writing and approving a spec

- **One text:** A spec that needs a second amendment is split into a new spec unless it says why (133/2.3#3)
- **The other:** Spec 153 itself carries at least amendments A2, A3 and A4 with no stated reason in these sources (153/13#1, 153/14#1)
- **Proposed:** Drop the second-amendment guidance or replace it with rewriting the chapter in place.

### X-435. Whether an ask_family seat is toolless

Chapter: Red-team reads and cross-family review

- **One text:** The seat is offered no tools, whatever its pack lists; `tools_offered` is empty (153/12.3#3, 153/12.4#7, 153/12.4#17; also 135/20.6#5)
- **The other:** `readonly` is the default for every seat (135/21#8, 135/21#12)
- **Proposed:** The later 135-A8 wins and is what the chapter states. Retire the empty `tools_offered` criterion for reading seats.

### X-436. What a failed probe does

Chapter: Red-team reads and cross-family review

- **One text:** A fail drops the CLI version to bridge-only at once (135/14.7#6)
- **The other:** forge_tools.rs comments and constants: a version that failed once is probed once more after 24 hours and a second fail is final; three undecided probes also end in bridge-only
- **Proposed:** Add the retry rule to the text.

### X-437. The `cwd` field of request_review

Chapter: Red-team reads and cross-family review

- **One text:** Required and absolute (135/6.1#4)
- **The other:** The live MCP schema has no `cwd` argument; its description speaks of 'your working directory'
- **Proposed:** Say that `cwd` belongs to the host RPC and is not an argument of the MCP tool.

### X-438. repair-base asks for a confirmation that the spec does not name

Chapter: Merging to main

- **One text:** 094/11.3#22: repair-base makes a branch and opens a pull request, and never merges it
- **The other:** docs/guides/merging-core-changes.md: it asks first (type `repair`, or an agent passes the operator's words)
- **Proposed:** Drop the confirmation; it only opens a pull request, which agents may do freely (094/3.8#2)

### X-439. How a Cargo.lock conflict is settled

Chapter: Merging to main

- **One text:** 094/3.7#5: regenerate the lockfile, never hand-merge
- **The other:** 094/7#9: take the lockfile from the base and build with --locked
- **Proposed:** Pick one; taking the base's file fails with --locked when the branch adds a dependency

### X-440. Two errors in a row: pause or stop

Chapter: Merging to main

- **One text:** 094/3.5#2 and 094/9#3: pause after 2 consecutive errors
- **The other:** 094/3.5#3 and 094/7#5: the session stops on two errors in a row
- **Proposed:** Say stop; no resume is described

### X-441. A second merge is refused at once, or waits

Chapter: Merging to main

- **One text:** 094/22.4#9: a second slice-quote merge is refused at once by slice.lock
- **The other:** docs/guides/merging-core-changes.md: every merge holds the machine's merge lane, and a second one waits up to 3 minutes by default (spec 135 section 19.3)
- **Proposed:** Let the merge lane replace slice.lock if it covers the same span

### X-442. Which runs count towards 'flaky in two runs'.

Chapter: Tests and CI

- **One text:** 125/10.2#4: on main or on any pull request
- **The other:** 135/15.4#7: the last --runs runs on main or this pull request only
- **Proposed:** Let the owner advice in `ci why` say it covers only main and this pull request, or widen its window; `dev/flaky_record.py` covers all recent ci runs.

### X-443. Whether `ci-gate` has a checkout.

Chapter: Tests and CI

- **One text:** 094/12.2#2: it has no checkout
- **The other:** 094/20.3#4: its judgement moves to .github/scripts/ci_gate.sh; the code does a sparse checkout of .github/scripts
- **Proposed:** The later text wins. The chapter leaves out 'no checkout' and keeps the token and third-party limits.

### X-444. The cache path of a run's JUnit report.

Chapter: Tests and CI

- **One text:** 135/15.4#12: <home>/ci/junit/<run>/
- **The other:** header comment of crates/delphi/src/ci_why.rs: <home>/ci/junit/<run>/<attempt>/
- **Proposed:** Take the code's path: a rerun makes a new attempt with other artifacts.

### X-445. Whether a claim is visible to other machines

Chapter: Claims, preflight, finish and the tracker

- **One text:** A claim is also a ref on origin that other machines see (135/14.11#4)
- **The other:** AGENTS.md: a claim binds only sessions on this machine; 135/4.4#2 says two machines do not see each other's claims
- **Proposed:** Keep 14.11, which is later and built. Correct AGENTS.md.

### X-446. Which run of the finisher renews the claim

Chapter: Claims, preflight, finish and the tracker

- **One text:** F1 renews the claim of the branch it runs on (135/4.2#10)
- **The other:** Only `--body` renews it (135/5.4#3, 135/14.13#5), and the code does the same
- **Proposed:** Keep `--body` only, as CLAIM-18 and CLAIM-73 say.

### X-447. An expired claim of the same holder

Chapter: Claims, preflight, finish and the tracker

- **One text:** An expired claim by anyone is replaced, printing that the old one had expired (135/4.2#7)
- **The other:** slice_claims.rs prints `renewed` when the holder is the same, expired or not
- **Proposed:** Print the expiry in both cases, or fold this into the acquire/renew split that 135/22.14#8 asks for.

### X-448. Preflight's merge-state check

Chapter: Claims, preflight, finish and the tracker

- **One text:** Passes on anything but DIRTY (135/15.2#8)
- **The other:** forge_preflight.rs waits on UNKNOWN and fails a merged or closed pull request with its own `next`
- **Proposed:** Adopt the code's behaviour in the text.

### X-449. Whether a dirty worktree spoils a gate receipt

Chapter: Claims, preflight, finish and the tracker

- **One text:** The stop check asks for a receipt for HEAD whose gates all passed; nothing says the tree must be clean (135/16.4#6, 135/16.5#2)
- **The other:** finisher.rs prints that a receipt from a tree with uncommitted changes does not count for the stop check
- **Proposed:** Adopt the code's behaviour: gates that ran on uncommitted text say nothing about HEAD.

### X-450. The acceptance check for a draft amendment

Chapter: Claims, preflight, finish and the tracker

- **One text:** AC-A7-10 expects `135 A7-K1` to be refused because section 22 is a draft (135/22.12#50)
- **The other:** Section 22 is approved (135/22#2), so the check cannot be run as written against today's text
- **Proposed:** Use a fixture spec with a draft amendment.

### X-451. Pausing one's own heavy work.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/19.4#18: over the pause threshold, stop your own heavy processes by PID with `kill -STOP`.
- **The other:** 135/23.2.2#5: a running `cargo test` is never paused. The status words in crates/delphi/src/forge_status.rs differ from 135/19.5#5 for this reason.
- **Proposed:** Keep the exception as MACH-94 states it. If the verdict words go, consider dropping pausing altogether.

### X-452. What identifies the holder of a heavy entry.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/19.4#2 and 135/19.4#15: `heavy done --by <holder>` removes the holder's entry.
- **The other:** 135/23.2.3#28: `--by` is a label that no decision reads. crates/delphi/src/forge_heavy.rs compares `by` only for an entry with no session root.
- **Proposed:** State that `by` identifies the holder only when the entry has no owner.

### X-453. The --force warning line.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/19.4#9 and 135/23.2.3#16: `started over the load agreement (load 15.2 ≥ 13)`.
- **The other:** crates/delphi/src/forge_slots.rs `admit` prints `recorded over the slot admission with --force (...)`.
- **Proposed:** Adopt the code's line; it also covers a capacity refusal.

### X-454. One printed line or two.

Chapter: Sharing one machine: builds, lanes and worktrees

- **One text:** 135/24.9#5: a remove row has 'exactly the two commands of 24.3 item 4'.
- **The other:** 135/24.3#8 and 135/24.9#9: one line per row, and no branch deletion.
- **Proposed:** One line. The 'two' is left from an earlier revision.

### X-455. Whether setup asks about retractions, archived copies and citation chaining

Chapter: Running a piece of research

- **One text:** 119/14#6: on by default with no question at setup
- **The other:** docs/reference/config.md, `archive_fallback`: setup offers these defaults, one question each
- **Proposed:** Follow 119/14#6 and correct the code or the reference.

### X-456. Following links found on a page

Chapter: Running a piece of research

- **One text:** 028/10.2#4: links to listed hosts are followed to depth 1
- **The other:** docs/reference/config.md, `fetch_per_run`: any link found on a page is never fetched; the depth-1 job was removed with 112/4#2
- **Proposed:** State in the sources chapter that page links are never followed, citation chaining aside.

### X-457. Which addresses the daemon may fetch

Chapter: Running a piece of research

- **One text:** 028/10.2#3, 028/12.1#4: only listed hosts, no open-web result enters
- **The other:** 066/5#2, 112/4#6, 112/6#6: a result of the run's own search may be fetched too
- **Proposed:** Keep the later rule (RES-37).

### X-458. When the validator's background search may use an engine

Chapter: Running a piece of research

- **One text:** 028/12.1#6: only when `providers` is written in config.toml
- **The other:** 119/13.3#4: setup now writes it, so Parallel is used only when background validation is on
- **Proposed:** Keep 119/13.3#4 (RES-19).

### X-459. Logging a recall query

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** The query is logged in the search log with purpose: recall [098/20.10#17, 098/20.10#40]
- **The other:** Recall decisions are logged as counts and provenance only; raw query text is not kept by default [098/20.10#63]
- **Proposed:** Keep the later text (SRC-76) and log purpose: recall without the text

### X-460. What Delphi's fetcher reaches on rung 4 inside

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** Trusted hosts only [098/7.1#7]; reach unlisted hosts not at all [098/7.5#2]
- **The other:** Any URL the search provider returned, approved as 7a [098/7.5#11]
- **Proposed:** The chapter follows 7a

### X-461. Whether spec 126 is built

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** 'Nothing here is built' [126/0#2]
- **The other:** Code read: ecosystem/claude-code/delphi/agents/scout.md and assistant.md carry the denylists, and skills/close-source-search exists with the investigator authorized. The source text names the worker file scout-worker.md [126/2#4]; it is now scout.md
- **Proposed:** Treat the worker files, charters and skill as built, and only the live checks as open

### X-462. Reason words for an empty or skipped rung

Chapter: Reaching sources: connectors, triage and failed fetches

- **One text:** not_connected, not_approved, no_results, refused_by_host [098/7.4#6, 126/5.2#6]
- **The other:** kb_empty, no_search_provider, credential_unresolved, no_results, not_connected, not_approved [098/7.5#6]
- **Proposed:** Use one closed list for both; the coverage report has no word for a host refusal

### X-463. How often a failed check may be retried

Chapter: The validator and the confidence ladder

- **One text:** The validator may retry once (040/7.2#5, 040/9.1#2)
- **The other:** At most 2 retries, citing the same section (040/20.3#2); background candidates at most twice (040/18.3#7)
- **Proposed:** One retry for a submission, two for a background candidate; correct 040/20.3#2.

### X-464. Name of the verdict event, and whether it holds the claim

Chapter: The validator and the confidence ladder

- **One text:** `validator.verdict` with the claim and its details (040/8#3); agents/validator/AGENT.md still says `validator.verdict`
- **The other:** One type, `validator.event`, with a kind; claim text only in the mission record (040/15.3#2)
- **Proposed:** Keep `validator.event` and correct AGENT.md. VALID-201 and VALID-202 state it.

### X-465. The validator's skills

Chapter: The validator and the confidence ladder

- **One text:** fact-validation and primary-source-verification (040/2.1#2)
- **The other:** The shipped manifest has fact-validation and spec-driven-build
- **Proposed:** Follow the shipped manifest once the operator confirms why it changed; correct VALID-9.

### X-466. Where snapshots live

Chapter: The validator and the confidence ladder

- **One text:** `context/facts/.snapshots/` (040/7.3#3)
- **The other:** Under the install home, never in the project git tree (040/15.2#5)
- **Proposed:** Keep the install home; it is later and gives a reason. VALID-82 states it.

### X-467. Which act raises the validator latch

Chapter: The validator and the confidence ladder

- **One text:** An approval-path act, 'not a CLI flag an agent could run' (040/15.2#3)
- **The other:** `delphi validation latch raise --force` at a terminal (040/25#17), which a process with the operator's own reach can run
- **Proposed:** Say plainly, as 100/7.3#7 does, that this is a broker boundary and otherwise a confirmation.

### X-468. Whether attributed records are reachable through kb_search

Chapter: The validator and the confidence ladder

- **One text:** Returned on an explicit `include_attributed` request (040/24#5)
- **The other:** kb_search does not return attributed records (040/25#6)
- **Proposed:** Read 25#6 as the default and add the `include_attributed` exception explicitly.

### X-469. The daemon has no write path to config.toml

Chapter: The validator and the confidence ladder

- **One text:** Given as the reason for both latches (040/15.1#2, 100/7.3#2)
- **The other:** The contents list says the app reads and changes every config.toml key through one writer (app-settings)
- **Proposed:** Keep the latches; restate the reason as 'the daemon never changes a ratified setting by itself'. Check against app-settings.

### X-470. Whether an archive lookup may carry a query string

Chapter: The library: sources, captures and pictures

- **One text:** Allowed when the original public citation had one verbatim (101/5#7)
- **The other:** The endpoint table says 'a public URL, no query string' (101/7#5); a run's lookup never has one (119/18#11)
- **Proposed:** Keep the exception for the operator's own lookup only and correct the table.

### X-471. Which addresses a run may look up in the archive

Chapter: The library: sources, captures and pictures

- **One text:** Only an address this run's search returned; a trusted host alone does not qualify (119/18#10, 119/18#46)
- **The other:** A3 excludes only an address no search returned and that is not on the trusted list, and 119/18#19 says the trusted list may have supplied the address (119/18#39, 119/18#19)
- **Proposed:** The stricter text governs, and the chapter follows it. Correct A3.

### X-472. Chaining never fetches a URL taken from a response

Chapter: The library: sources, captures and pictures

- **One text:** Stated without exception (101/6#7, 101/14#6)
- **The other:** The first https address in the DOI handle record is fetched once (101/6#13)
- **Proposed:** State the one exception wherever the rule appears, as this chapter does.

### X-473. What is stored for an address the daemon may not fetch

Chapter: The library: sources, captures and pictures

- **One text:** Nothing is stored but the pointer (142/2.2#5)
- **The other:** crates/delphi-engine/src/host_capture.rs says nothing is stored, and AC-16 lists only the first four items as stored (142/5#17)
- **Proposed:** Follow the code: store nothing.

### X-474. The folder of a source

Chapter: The library: sources, captures and pictures

- **One text:** knowledge/sources/<id>/ (055/3.2#2)
- **The other:** library/sources/<id>/ (055/2#6, 142/2.1#2, crates/delphi-engine/src/library.rs)
- **Proposed:** library/sources/<id>/, as the chapter says.

### X-475. The spelling of the private-text commands

Chapter: The library: sources, captures and pictures

- **One text:** delphi library private purge and list (119/3#11)
- **The other:** delphi sources private list and purge, now delphi sources cache (142/2.4#6)
- **Proposed:** delphi sources cache. Confirm that --older-than survived.

### X-476. Pictures in a host's research run

Chapter: The library: sources, captures and pictures

- **One text:** The one runner and record_research capture pictures, and a host run on a fixture page keeps one (118/3#2, 118/6#4); the [research] images row of docs/reference/config.md agrees
- **The other:** The [research.limits] pictures_per_run row of docs/reference/config.md says a host's run keeps none
- **Proposed:** Correct the stale config row.

### X-477. Whether a search page needs a marker on every statement

Chapter: Pages: search, summary and topic pages

- **One text:** Every factual statement carries at least one inline marker [097/3#15]
- **The other:** Not every sentence needs a citation; uncited statements pass as unchecked [057/11#3, 057/3.3#3]
- **Proposed:** Treat 097 as writing guidance and 057 as the check, as PAGE-28 does.

### X-478. The banner's wording

Chapter: Pages: search, summary and topic pages

- **One text:** One fixed banner for every page: 'Generated page. Not authoritative. ...' [057/3.1#3]; an exported topic page carries 'generated, not authoritative' [117/5#6]
- **The other:** A topic page's banner is 'Generated, not validated' [144/13#11]
- **Proposed:** Use the newer wording for topic pages, exports included.

### X-479. Who writes the reference list of a search page

Chapter: Pages: search, summary and topic pages

- **One text:** The writer's layout ends with `## References` [097/3#18]
- **The other:** The daemon writes the bibliography table and the writer adds no References section [139/2.3#3; page_run.rs rewrite text says the same for search pages]
- **Proposed:** State that the daemon writes it for every page.

### X-480. The marks a unit can carry

Chapter: Pages: search, summary and topic pages

- **One text:** Four marks [144/13#13, 144/13#14, 144/13#15, 144/13#16]; a repaired unit is `supported` [144/13#18]
- **The other:** The code has two more, `states no fact` (headings) and `supported (repaired)`, and a longer spot-check line
- **Proposed:** Adopt the code's two extra marks; they tell the reader more.

### X-481. Whether an explicit `rerank` argument works in the service

Chapter: Search and retrieval

- **One text:** Reranking is on for an explicit `rerank` argument. [064/3#8]
- **The other:** retrieval.rs sets rerank_weight to 0 on every service search and never loads the reranker.
- **Proposed:** Say that the service never reranks and that only the operator's `kb.search` path does, or build the argument.

### X-482. The `mode` words

Chapter: Search and retrieval

- **One text:** `mode` is `hybrid` or `lexical`. [064/3#7]; `lexical` until the model is ready [064/3#6].
- **The other:** Code also returns `lexical-deadline` and `lexical-warming` (specs/140 section 2.5).
- **Proposed:** Take the four words from spec 140.

### X-483. When a reader reopens

Chapter: Search and retrieval

- **One text:** Only on a schema or model change or an unhealthy connection; a small fixed pool. [064/3#3, 064/3#5]
- **The other:** Code keeps one reader per index and reopens it whenever the generation changes.
- **Proposed:** State the outcome (a committed change is seen by the next search) and leave the mechanism to the code.

### X-484. Whether the read-count event is built

Chapter: Search and retrieval

- **One text:** Nothing is to be built yet; `host_search_kb` appends no event. [080/0#2, 080/1#2]
- **The other:** The daemon already records which entries a host session was shown by `search_kb` (ids only). [109/13.1#3]
- **Proposed:** Check service.rs and mark RETR-103 built or not.

### X-485. Reading another workspace's lessons

Chapter: Agent memory

- **One text:** No daemon ever reads another workspace's local/; equivalence uses rule hashes in $DELPHI_HOME/operator/ [004/5.4#4]
- **The other:** A keep or candidates listing reads other workspaces' local/ratified/ copies [006/7.2#4, 006/7.2#8]
- **Proposed:** Both hold only because the second is a terminal command and not the daemon. State that, and drop the hash mechanism if the direct read replaces it.

### X-486. Every change is ratified at /retro

Chapter: Agent memory

- **One text:** Every change is a proposal ratified at /retro [004/2.1#10, 004/4.2#5]
- **The other:** delphi learn keep, teach, promote and /ratify write directly on the operator's act [108/3#2, 006/7.3#2]
- **Proposed:** Read the first as covering agents' changes only, as the chapter does.

### X-487. The episode file's name

Chapter: Agent memory

- **One text:** missions/<id>/traces/<role>-<task>.md [065/1#5, 065/2#2], and the header comment of crates/delphi-engine/src/trace_miner.rs
- **The other:** missions/<id>/traces/<task>.md [108/5#2]
- **Proposed:** Keep <role>-<task>.md if the writer uses it; check the write call. The chapter names only the folder.

### X-488. The tier shown in the episode example

Chapter: Agent memory

- **One text:** The example frontmatter shows source_type: internal_empirical [065/3.1#2]
- **The other:** An episode is capped at internal_generated [108/11#4]; the code caps at L3
- **Proposed:** Fix the example when the schema docs are next touched. The chapter states the cap.

### X-489. learn keep while the daemon runs

Chapter: Agent memory

- **One text:** delphi learn keep works with the daemon running and accepts inside and host notes [116/3#2]
- **The other:** The command reference and learn_keep.rs: a provisional note works with the daemon up, but a note that is only staged needs the daemon stopped
- **Proposed:** Accept the code's limit in the rule (it matters only with the tier off or an uncovered trigger), or close it.

### X-490. Whether arming is needed to accept in the app

Chapter: Learning and teaching

- **One text:** Arming, the hourly limit and the presence proof are retired (129/0#2, 129/6#9, 129/6#14, 129/9#12, 129/18#12)
- **The other:** The older texts still sit in the source and require them (129/6#11, 129/6#12, 129/18#10)
- **Proposed:** Retired text removed; the operator-app label, digest line and one-click unteach kept

### X-491. How exposure randomization is switched on

Chapter: Learning and teaching

- **One text:** Off by default, on per rule with one flag (031/8#4)
- **The other:** A single [learning] setting, on or off (031/3.6#2); the code has the boolean exposure_randomization
- **Proposed:** State the global setting, or add the per-rule flag; the chapter carries both texts

### X-492. What the dismissal hash covers

Chapter: Learning and teaching

- **One text:** A changed source set offers the claim again (083/5#4)
- **The other:** learn.rs computes source_hash from the trigger, the summary and the tier, not from the set of source events
- **Proposed:** Say that changed words or trust offer the claim again, if the code is what is wanted

### X-493. The jury's machinery

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/6.1#2: judged through the Council machinery
- **The other:** 037/12#24: one red-team call per order, not a Council round
- **Proposed:** Keep the single call; the chapter states that.

### X-494. Validate rejects or flags an unverified pack

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/5.2#2: harvest and validate reject an unverified pack
- **The other:** 037/12#4: validate flags it; run refuses it without --allow-unverified
- **Proposed:** Keep the as-built behaviour.

### X-495. The set of arms

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/2#4, 037/2#5, 037/2#9: nine arms, with solo-gemini-pro and no solo Opus
- **The other:** 037/12#41: ten arms, with solo Opus and Gemini 4 Argon in place of a pro tier
- **Proposed:** Make the definitions file the source and drop the fixed list from the spec text.

### X-496. What the view name 'default' means

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/10#6 and 140/10#7: default is an acting role's default search while the held-text switch is off
- **The other:** kb_eval.rs comment on View::Reading: the switch is on, so every role's default search now matches the reading view
- **Proposed:** Rename the view (for example no-held), or state that the name is historical.

### X-497. The commands' retrieval gate in the finisher: fail or advice

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/2.4#4: forge finish fails without the runs
- **The other:** 140/2.4#6: the finisher's check stays advice for now
- **Proposed:** Read together: the finisher reports a finding and fails, but no merge gate or CI check does (140/3#4). Say 'advisory for the merge'.

### X-498. data: URLs in generated pages.

Chapter: Records of work, artifacts and documents

- **One text:** The linter refuses data: URLs in src [095/7.3#3]
- **The other:** The injected policy allows img-src data: [095/7.3#6]
- **Proposed:** Allow data: images in src and refuse other data: uses, or drop data: from the policy.

### X-499. The gate before the creation tools.

Chapter: Records of work, artifacts and documents

- **One text:** Creation does not start until the report on real documents is accepted [095/10~Decisions-ratified-bef#6]; format claims are not final until then [095/9#11]
- **The other:** crates/delphi-docs/src/lib.rs already has the writers: chart, diagram, htmllint, htmlpage, raster, sheetwriter, zipwriter.
- **Proposed:** Treat the build-order gate as spent. Ask whether the real-document report was accepted; if so, remove the 'not final' note from WORK-153.

### X-500. Which prompts over 400 characters are hashed.

Chapter: Records of work, artifacts and documents

- **One text:** A span over paste_chars is pasted unless the daemon saw it typed [102/3.4#3]
- **The other:** A long typed paragraph may be kept as a hash [102/3.4#6], and the test may show it kept or hashed by the length rule [102/15#5]
- **Proposed:** State one result for a typed paragraph over 400 characters. The exception in the rule implies it is kept, up to 2,000 characters.

### X-501. How a duplicated project id is resolved

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** A copy requires `project relink` or `project clone` (058/3.1#6, 058/5#9)
- **The other:** Relink refuses a copy in every case; only clone resolves it (058/23.2#15, 058/23.3.2#13)
- **Proposed:** The later rule wins. The chapter names clone alone for a live copy (PROJ-90, PROJ-93).

### X-502. Whether registration writes `_index.md`

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** Refresh of the index occurs after registration/init (058/6.2#3)
- **The other:** `project register` authorizes creation of the marker only (058/5#2, 058/5#6)
- **Proposed:** Limit the refresh to `init`; registering should not create `_index.md`.

### X-503. `delphi project list` and availability

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** The command lists registered roots and availability (058/8#5)
- **The other:** The code read prints id, name, root and `private`, with no availability (crates/delphi/src/project.rs, fn list)
- **Proposed:** Add an availability word, together with the deferred missing-project marking (PROJ-85).

### X-504. When `scope_changed` is given

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** Only for a new request that carries an old binding (062/3.3.1#115)
- **The other:** Also for an old resource URI, for `research_feed` on a live job, and for a mismatch between local and daemon admission (062/3.3.1#98, 062/3.3.1#101, 062/3.3.2#4)
- **Proposed:** Define it as: any use, other than reading a result, of a binding that is not the current one.

### X-505. Where the fallback owner is named

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** The owning daemon is named in its presence file (062/3.3.1#73)
- **The other:** Presence files do not name the host socket, so the session record carries `owner_socket` (062/3.3.1#76)
- **Proposed:** The record is the source. The chapter states only the record.

### X-506. Whether the long relink form takes `--workspace`

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** The usage line gives only `[--home <dir>]` (058/23.3.2#2)
- **The other:** The copy criterion tests the long form with and without `--workspace` (058/23.7#20), and the code's usage text shows it (crates/delphi/src/project.rs)
- **Proposed:** Add `[--workspace <name>]` to the long form's usage.

### X-507. The command that shows project names

Chapter: Projects: identity, scaffold, moves and resolution

- **One text:** `delphi projects` (062/3.3.3#40)
- **The other:** `delphi project list` (058/8#5)
- **Proposed:** Use `delphi project list`. The chapter says 'lists the projects' without naming a command there.

### X-508. The narrator's powers

Chapter: The daemon, one per workspace

- **One text:** Read-only, plus pause and inspect from Step 5 (005/2.1#12)
- **The other:** The narrator socket answers only a fixed list of reads and refuses everything else (005/2.1#13)
- **Proposed:** Drop 'pause and inspect'; the narrator window is frozen

### X-509. The number of sockets

Chapter: The daemon, one per workspace

- **One text:** The daemon listens on two sockets (005/2.1#13)
- **The other:** Five sockets exist: console, narrator, relay, host and app (136/2#3, 136/2#13)
- **Proposed:** Five, as DAEM-2 states

### X-510. How long a launcher waits for a daemon

Chapter: The daemon, one per workspace

- **One text:** 5 s, then the daemon's log is shown (005/2.1#6)
- **The other:** spawn.rs START_TIMEOUT is 15 s for the one starter; 5 s remains READY_TIMEOUT
- **Proposed:** State 15 s for the starter in posture-and-invariants and keep 5 s for the direct path. DAEM-7 applies the 5 s to the direct path by inference

### X-511. The refused console's advice

Chapter: The daemon, one per workspace

- **One text:** 'To watch without typing, use the desktop app' (136/3.2#55)
- **The other:** The app sends turns too (136/13.1#7)
- **Proposed:** Change to 'or use the desktop app'

### X-512. Quoting of the selector

Chapter: The daemon, one per workspace

- **One text:** Each value is quoted in single quotes (136/3.3#7)
- **The other:** The fixed messages (136/3.1#6, 136/3.2#55) and presence.rs leave plain names unquoted
- **Proposed:** Say that a value is quoted when it holds a character the shell treats specially or begins with ~ or -

### X-513. The kb.get reads

Chapter: The app's boundary, key and grants

- **One text:** 111/2#3: six reads, /v1/image included
- **The other:** 111/8#6: exactly five, images refused
- **Proposed:** Six is current; the five was the state of an earlier slice.

### X-514. Length of the pairing code

Chapter: The app's boundary, key and grants

- **One text:** 120/13.1#2: 7 characters
- **The other:** Code: CODE_LEN is 6 characters plus a dash, seven as shown
- **Proposed:** Say six characters, shown with a dash.

### X-515. Number of key-store writers to race in tests

Chapter: The app's boundary, key and grants

- **One text:** 120/15#10 lists ten writers
- **The other:** 120/15#96: each of the six writers
- **Proposed:** Test every writer in the list; the chapter says 'each writer'.

### X-516. What a revoke does to a request being started

Chapter: The app's boundary, key and grants

- **One text:** 120/2#9 and 120/7#11: it is cancelled or refused, never left running
- **The other:** docs/guides/desktop-app.md: it finishes starting and its work runs
- **Proposed:** Fix the guide.

### X-517. Which clients may use last_used

Chapter: The app's boundary, key and grants

- **One text:** 120/15#12: the field is informational, so no behaviour depends on it
- **The other:** 120/2#9: a key unused for 180 days is removed, which code reads from last_used
- **Proposed:** Say that no security check depends on its precision; the 180-day expiry does use it.

### X-518. The nonce on an answer is optional in one text and used in another

Chapter: Driving work from the app

- **One text:** 138a/2.2#19: a per-card nonce issued by the bridge is optional hardening, not a criterion
- **The other:** 138a/12.2#7 re-arms the buttons with a new nonce, and app/src-tauri/src/nonce.rs requires one for every bound act
- **Proposed:** State the nonce as built; its rule belongs to app-actions

### X-519. Are the window's permission files gate paths

Chapter: Driving work from the app

- **One text:** 138a/12.8#2: merge-gates.toml lists no path under app/, so such a change merges in chat
- **The other:** 138a/12.9#4 (OD-2 yes) and merge-gates.toml on this branch, which lists app/src-tauri/capabilities/** and tauri.conf.json
- **Proposed:** Later text and code win; DRIVE-103 states them as gate paths

### X-520. Is spawn_sites.toml merged at a terminal

Chapter: Driving work from the app

- **One text:** 138a/3#20: W1 changes spawn_sites.toml and is merged by the operator at a terminal
- **The other:** merge-gates.toml no longer lists it, and its comment says spawn_sites merges on the operator's words in chat
- **Proposed:** Follow merge-gates.toml; DRIVE-103 leaves spawn_sites.toml out

### X-521. Is it shown where a turn went

Chapter: Driving work from the app

- **One text:** 138a/13.3#10 and 138a/14.8#9: no turn shows where it went, whoever sent it
- **The other:** 138a/13.2#10 and 138a/14.8#7: an attached console prints 'app sent a turn to <role>'
- **Proposed:** Read the first as a rule for the app's screens and the second for consoles only, as the chapter does

### X-522. The tripwire that stops spec 138b

Chapter: Driving work from the app

- **One text:** 138a/2.7#5: if the app's share of answers is under 25% after two weeks, 138b is not written as planned
- **The other:** The code already serves many 138b methods (app_keys.rs), so 138b was written and built
- **Proposed:** Ask the operator whether the forecast and tripwire still stand; DRIVE-102 keeps them as a trigger to bring the counts before adding more controls

### X-523. An unchecked workspace in the badge

Chapter: Driving work from the app

- **One text:** 138a/2.4#4: a workspace that did not answer is never counted as 0
- **The other:** 138a/2.4#5: it adds nothing to the number in the badge and the title, which reads as 0 when no other card waits
- **Proposed:** Accept, or let the title show a mark such as (3+) when something was not checked; badge and title are numbers only today

### X-524. What happens to outside links when the rejected-host list cannot be read

Chapter: The app's other actions and hardening

- **One text:** 138b/14.2#6: a failed read marks nothing and is shown in the footer; only a link to a listed host asks
- **The other:** app/src/blocked.ts: when the list could not be read, any link asks before opening
- **Proposed:** State the built behaviour if it is wanted; otherwise open the link and keep the footer notice

### X-525. The trust word in a saved entry

Chapter: The app's other actions and hardening

- **One text:** 138b/18.1#47: trust field external_untrusted
- **The other:** 138b/18.1#47: the label in the same clause reads external_unvalidated, beside inclusion: ratified
- **Proposed:** Confirm that the label's wording is display text only and say so, or align the two words

### X-526. Whether every bound act needs a nonce

Chapter: The app's other actions and hardening

- **One text:** 138b/2.1#9: every bound act needs one, including answers, reviews, rules and settings
- **The other:** 138b/3#24 and 138b/3#25: a nonce only for set, accept and ratify, not for dismiss, reject, discard or the validator's pass
- **Proposed:** Keep the table: reject, discard, dismiss and pass carry no content hash, so they are not bound acts

### X-527. The Settings footer will be false once live keys are editable

Chapter: Settings and ratification in the app

- **One text:** 138b/20.16#14: the footer reads 'other keys are set in config.toml'
- **The other:** 138b/20.5#161: listed live keys are edited from the app
- **Proposed:** Treat the footer as the wording until live-key editing ships, and give the wording that replaces it

### X-528. Labels for roles without a live state.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Where `observe.state` gives no per-role state, the screen says so [151/9.2#10], and an unserved panel is marked not wired [151/9.3#5]
- **The other:** "No seat in this mission" and "not served yet" are removed [138b/19.8#9]
- **Proposed:** Newer text governs for the roster rows; keep one sentence at the foot of the screen that names what is not served.

### X-529. Host Connect actions.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** The column offers Connect, Update and Remove [152/2#7], with Copy CLI Command when `control` is missing [152/2#8]
- **The other:** The code draws only "Dry-run connect…" and "Dry-run update…", and tells the operator which command to run instead of offering a copy button (app/src/screens/Settings.tsx)
- **Proposed:** Add Remove and the copy button, or record the narrower form.

### X-530. The configured tier of a role.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** The configured tier is not served [151/12.3#20], and no config read serves workspace values [151/12.3#12]
- **The other:** The code reads each role's shipped, override and effective tier, plus pace, from `app.settings_get` (app/src/screens/Settings.tsx, app/src/settings.ts)
- **Proposed:** Drop the configured tier from the not-served list and let the role page use the same read.

### X-531. Stop all.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** Stop all keeps its confirmation [151/9.2#19]
- **The other:** "Stop all" is a plain button [138b/19.4#3]
- **Proposed:** Read "plain" as styling only, or drop the confirmation; stopping work is the safe direction. Ask the operator.

### X-532. The Library's name in its breadcrumb.

Chapter: Screens: chat, decisions, councils and work output

- **One text:** The trail starts `Research › …` [151/2.3#4]
- **The other:** "Research" is renamed "Library" [138b/19.3#2]
- **Proposed:** Start the trail with `Library`.

### X-533. Which rows section 17.2 points at for the stale hints.

Chapter: delphi chat and retiring the console

- **One text:** R1 rewrites the /pin, /notes, /follow, /resume-host and /export hints, (rows 31, 37, 38, 44 and 48) (146/17.2#2)
- **The other:** In the checklist those acts are rows 51, 33, 46 and 36 (146/5.1#59, 146/5.1#38, 146/5.1#53, 146/5.1#42)
- **Proposed:** The row numbers in 17.2 are wrong. The chapter names the commands instead.

### X-534. Whether the app can open on Linux.

Chapter: delphi chat and retiring the console

- **One text:** There is no Linux build of the app; on Linux, delphi runs delphi chat (146/1.1#6)
- **The other:** On Linux the app opens when DISPLAY or WAYLAND_DISPLAY is set and no SSH variable is (146/2.3#6); the code does the same
- **Proposed:** Both hold today, because no release puts an app on Linux. State the first as a fact about releases, as the chapter does.

### X-535. Bare delphi inside an agent seat.

Chapter: delphi chat and retiring the console

- **One text:** The conditions for opening the app do not mention an agent seat (146/2.3#3, 146/2.3#4, 146/2.3#5, 146/2.3#6, 146/2.3#7, 146/2.3#8, 146/2.3#9)
- **The other:** start::interface in the code also returns Chat inside an agent seat, because delphi app refuses one
- **Proposed:** Add the condition to CHAT-55: the code is right and the text is silent.

### X-536. /sources in delphi chat.

Chapter: delphi chat and retiring the console

- **One text:** /sources is a console command covered by the app's Activity, so chat should answer 'not in delphi chat' (146/5.1#58, 146/2.2#19)
- **The other:** The code has a chat command /sources [list | notnow <n>] for open source cards, with a different meaning, and still lists /sources among the commands that are not in chat
- **Proposed:** Add /sources to the command table with a pointer to sources-and-triage, and remove the dead hint in the code.

### X-537. Leaving with Ctrl+C

Chapter: Frozen: the console and narrator windows

- **One text:** Always twice within two seconds, whatever is on screen (005e/10.5#2; the code agrees)
- **The other:** Asks once only when there is text, a queue or a running task, else leaves at once (005f/6#3, ui/README.md)
- **Proposed:** Keep the later rule (twice, always) and correct ui/README.md.

### X-538. Commands with no entry in the single command list

Chapter: Frozen: the console and narrator windows

- **One text:** /scale (005/3.1#14); /operator and /decide (005b/2.1#7, 005c/2.1#7)
- **The other:** ui/src/commands.json is the single list (005e/16.1#9) and has none of them
- **Proposed:** Remove /scale, /operator and /decide from the text unless another chapter still needs them. Do not add them to frozen code.

### X-539. Which cards 'approve all Amber' covers

Chapter: Frozen: the console and narrator windows

- **One text:** Every Amber card, each by its own hash (005d/5#2)
- **The other:** ui/src/inbox.ts covers only Amber cards already opened in focus mode
- **Proposed:** State the rule of approvals-and-cards here. The code is the stricter of the two.

### X-540. The order in which dark or light is decided

Chapter: Frozen: the console and narrator windows

- **One text:** OSC 11, then DELPHI_THEME, then COLORFGBG, else dark (005e/7.2#20)
- **The other:** DELPHI_THEME, then OSC 11, then COLORFGBG, then dark (005f/2#7; ui/README.md and theme.ts agree)
- **Proposed:** DELPHI_THEME first: it is an explicit setting. The chapter gives no order.

### X-541. The footer with no model

Chapter: Frozen: the console and narrator windows

- **One text:** 0 tokens, then no model (005e/6.7#4)
- **The other:** The mode always follows the tokens, then no model (005e/10.2#13, 005e/16.1#4)
- **Proposed:** Keep the later rule, as FCON-24 does.

### X-542. How the mode is spelled in the footer

Chapter: Frozen: the console and narrator windows

- **One text:** accept-edits (005b/2.4#4, 005e/7.2#21)
- **The other:** accept edits (005e/10.2#13; the code agrees)
- **Proposed:** Keep 'accept edits' on screen and accept-edits as the id.

### X-543. The wording of the budget stop

Chapter: Frozen: the console and narrator windows

- **One text:** Stopped: this mission's ceiling of $N is reached. (005e/6.6#6)
- **The other:** ui/src/attention.ts prints 'Stopped: this mission's ceiling is reached.' without the amount
- **Proposed:** Accept the shorter text; do not change frozen code for it.

### X-544. Whether reasoning is shown

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** ui-wireframe/1.1#4 and ui-wireframe/2.6#4: the left deck shows unfiltered thinking messages
- **The other:** 096/1#2: reasoning is no longer kept, even in memory, and not drawn
- **Proposed:** 096 wins. The chapter follows it; the wireframe text should go.

### X-545. The dark palette in the spec is not the one in the code

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 073/3#5 to 073/3#13 give hex values for dark terminals
- **The other:** ui/src/theme.ts uses the terminal's own ANSI cyan, green, yellow and red and the dim attribute on dark terminals; only auto uses the listed hex
- **Proposed:** Record the code as it is; it is due for deletion and follows the terminal's theme. Do not repaint it.

### X-546. The contrast test proves less than the text says

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 073/7#3 to 073/7#8: every meaning and every role on five backgrounds, text at least 4.5:1
- **The other:** ui/test/contrast.test.ts checks hard-coded hex values for seven light styles, no dark semantic style, and accepts 4.0:1 for light role colours
- **Proposed:** State what the test covers. Do not extend it for frozen code.

### X-547. The palette misses its own targets

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 073/4#2: role colours used as label text need at least 4.5:1
- **The other:** 073/4~Role-Color-Pairings#6 gives red-team 4.1:1 on dark; 073/3#13 gives retired 4.2:1 on dark. The 4.6:1 given for light Slate-400 looks wrong: that colour on white is near 2.6:1, and the code adjusts it only to 3.0
- **Proposed:** Record as known exceptions.

### X-548. Whether NO_COLOR means no escape sequences at all

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 073/7#10: the test verifies 0 ANSI escape sequences
- **The other:** 053/3#5, 053/3#12 and 053/3#13: the no-colour forms are bold and underline, which are escape sequences; the code drops attributes only for TERM=dumb
- **Proposed:** Read 073 as no colour sequences. State 'none at all' only for TERM=dumb.

### X-549. What may use the alert colour

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 053/4#5: cards are the only things in alert colour on a screen
- **The other:** 053/3#10 and 053/4#4: disproved claims and failed tools also use the alert style
- **Proposed:** Say cards are the only things marked 'needs you'; failures share the colour with a different glyph.

### X-550. Whether an external link asks first

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 029/4#4: an external link asks first
- **The other:** 029/2#9: opens with no further confirmation; 029/4#9 agrees
- **Proposed:** D-7 (029/2#9) wins and the chapter follows it.

### X-551. The column after the kind

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 043/5.1#9: trust (trusted, listed, untrusted)
- **The other:** 053/4#3 wants the knowledge status and age; ui/src/archives.ts prints a status column (noted, validated, contested and so on)
- **Proposed:** Record the status column. It is the later vocabulary and it is what ships.

### X-552. Whether the console may be called ready

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 060/3#9: the real-terminal checklist is completed before the renderer is declared ready for operators
- **The other:** ui/README.md says no real terminal program has been checked
- **Proposed:** The operator should waive the checklist for frozen code, or record it as a tracked limitation.

### X-553. The reader's keys are cited from the wrong section

Chapter: Frozen: links, panes, search pages and rendering

- **One text:** 043/3.4#2: 'Keys as 029 section 7'
- **The other:** 029 section 7 is about a rejected library; the keys are in 029 section 4
- **Proposed:** The chapter uses section 4.

### X-554. Is plain doctor offline

Chapter: Releases, install and update

- **One text:** 006/5#2 and 006/3.5#8: read-only and offline
- **The other:** 006/5#10: check 7 probes each configured endpoint
- **Proposed:** Say that check 7 reads stored probe results and that `--fix` runs the probes

### X-555. Where the previous program is kept

Chapter: Releases, install and update

- **One text:** 006/3.1#3 layout: $DELPHI_HOME/bin/delphi.prev
- **The other:** 006/4#16: delphi.prev beside the installed program
- **Proposed:** Keep 4#16; the chapter drops the layout entry

### X-556. Status of amendment 006-A7

Chapter: Releases, install and update

- **One text:** 006/0#5 and 006/2.2#7 call it proposed
- **The other:** 006/9#1 and 006/9#2 record approval by the operator on 2026-12-16
- **Proposed:** Treat as approved

### X-557. Whether the dev channel is signed

Chapter: Releases, install and update

- **One text:** 036/4#5 and 036/8#2: dev builds are signed with the release key
- **The other:** 036/8#3: the dev channel is unsigned by design until Q2 is settled
- **Proposed:** Keep signed; Q2 was decided

### X-558. The private-repository message

Chapter: Releases, install and update

- **One text:** 076/5#2: `this repository is private; run "gh auth login" ...`
- **The other:** install.sh and selfupdate.rs say `if the repository is private, run `gh auth login` ...`
- **Proposed:** Adopt the code's conditional wording; a 404 does not prove that the repository is private

### X-559. What the doctor names when Copilot is the only subscription tool

Chapter: First run, setup and capabilities

- **One text:** 154/4.3#4: when the Claude case does not hold, line 2 names delphi setup
- **The other:** 154/10#15: the doctor's line names delphi bridge setup copilot when Copilot is the only subscription tool
- **Proposed:** Keep both as exception and default. subscription_only.rs does this: the Copilot cure names delphi bridge setup copilot and also delphi setup.

### X-560. What survives in the keychain on a failure or crash

Chapter: First run, setup and capabilities

- **One text:** 154/15#19, 154/9#35 (second half), 154/15#28 and 154/15#47: the token may overwrite an account already in use, and an error restores the earlier entry
- **The other:** 154/4.2#24, 154/4.2#31 and 154/15#59: the token always goes to a fresh account, the old account is never touched, and undo only deletes the fresh one
- **Proposed:** The fresh-account design is the later answer and is stated. Drop the older wording and the 'restores the earlier entry' half of 154/9#35.

### X-561. Whether an unreadable config file is noted in the map

Chapter: First run, setup and capabilities

- **One text:** 038/5#3: notes holds what could not be read and why
- **The other:** 038/7#7: an unreadable or unparseable config file is skipped silently, for the reason that a missing file is normal
- **Proposed:** Skip only a missing file silently. Note one that exists but cannot be read or parsed, so the person learns why a server is missing.

### X-562. Wording of the Council acceptance check

Chapter: First run, setup and capabilities

- **One text:** 154/9#6: 'its first line contains exactly one JSON object in the whole result'
- **The other:** 154/3.2#10 and 154/1.1#8: the old first line is kept and one JSON line follows; the host never sees two
- **Proposed:** Read it as: the whole result holds exactly one JSON object. The chapter's check says that.

### X-563. The best tier of a teammate's rules over delphi sync

Chapter: Xenia: federation, trust and records

- **One text:** 007/4#4: a teammate's rules are at best L2.
- **The other:** 007/4#6: nothing in Plane 3 verifies a signature, so a plain merge cannot earn L2.
- **Proposed:** Say L1. The result is the same: every change is a proposal.

### X-564. Same rev on re-sync

Chapter: Xenia: federation, trust and records

- **One text:** 011/3.4#7 and 012/10#22: an equal rev with an identical hash is accepted.
- **The other:** 012/10#7: a record whose rev is not greater than the stored one is rejected.
- **Proposed:** Keep the idempotent rule (written).

### X-565. issued_at in the future

Chapter: Xenia: federation, trust and records

- **One text:** 011/4.1#3 and 011/10#16: rejected when more than 5 minutes ahead.
- **The other:** 012/10#16: rejected when in the future.
- **Proposed:** Keep 5 minutes (written).

### X-566. A second tombstone or endorsement file by the same signer for the same target

Chapter: Xenia: federation, trust and records

- **One text:** 012/10#10: the second is rejected unless it is a higher rev of the first.
- **The other:** 011/3.4#7, 012/5.3#10, 011/10#31: the smallest ULID survives, which may be the second file.
- **Proposed:** Keep the smallest-ULID rule.

### X-567. The docs say the envelope's tier field is not built

Chapter: Xenia: federation, trust and records

- **One text:** docs/xenia/README.md: xenia_tier is not built yet.
- **The other:** schemas/messenger-envelope.schema.json requires xenia_tier: local, set by the daemon.
- **Proposed:** Correct the docs page.

### X-568. Total size of vectors/

Chapter: Org bundles: format, trust and use

- **One text:** vectors/ is at most 256 MiB (023/8#7)
- **The other:** The archive reader allows 64 files, 256 MiB each, 1 GiB in all (024/10.4#8), and the code comment reads the cap as per cache
- **Proposed:** Make 256 MiB per cache and 1 GiB for the section the one rule.

### X-569. Archive limits and sources/

Chapter: Org bundles: format, trust and use

- **One text:** The import caps listed are 2,000 files, 1 MiB each and 64 MiB outside vectors/ (024/10.4#8)
- **The other:** sources/ allows 20,000 files and 1 GiB outside those limits (023/2.1#8); crates/delphi-bundle/src/archive.rs has separate sources limits
- **Proposed:** State the sources limits in the archive rule, as the code does.

### X-570. Order of the schema check

Chapter: Org bundles: format, trust and use

- **One text:** Steps run in order and the manifest is step 4 (023/10#2, 023/10#7)
- **The other:** schema = 2 is refused with no other check run (023/12#12); the code checks it before step 1
- **Proposed:** State the unknown schema check as step 0.

### X-571. Who writes the lock

Chapter: Org bundles: format, trust and use

- **One text:** local/bundles.lock is written only by the daemon (024/4.1#3, 024/6#13)
- **The other:** add, list and remove run in the CLI process, which writes the lock under an advisory lock (024/10.1#2, 024/10.1#4)
- **Proposed:** Say 'written only by Delphi's own commands, never by an agent'. The chapter leaves the writer out of BUND-115.

### X-572. When the red-team role gets the slice

Chapter: Org bundles: format, trust and use

- **One text:** Red-team gets it when it reviews a spec (026/3.1#2)
- **The other:** Red-team lists org-context in its manifest and gets it on any tool-using span that is not a Council seat (026/11.1#3)
- **Proposed:** Keep the built rule, as BUND-155 states.

### X-573. Rejected key names in the lock and manifest

Chapter: Org bundles: format, trust and use

- **One text:** MCP connector mapping is listed as an /org action (026/7.1#2)
- **The other:** map_connector is refused by name (026/11.2#3)
- **Proposed:** Mapping stays a shell command (see Making bundles, and outside plugins and skills); drop it from /org since the console is frozen.

### X-574. Whether package --vectors is still to be built

Chapter: Making bundles, and outside plugins and skills

- **One text:** A1 takes it out of the deferred list as if unbuilt (027/12#6, 027/12#7)
- **The other:** Slice B10 records it as built (027/10.2#10), and crates/delphi/src/bundle_cmd.rs has the flag
- **Proposed:** Treat as built; what A1 adds is the real-model round-trip test AC-A1-1.

### X-575. Caps on a fetched tree

Chapter: Making bundles, and outside plugins and skills

- **One text:** More than 5,000 files or 1 GiB refused (025/10.1#9)
- **The other:** 2,064 files and 1 GiB + 64 MiB (025/10.1#11); crates/delphi/src/bundle_fetch.rs has these values
- **Proposed:** Use the second; AUTH-92 does.

### X-576. Bundle hash in plugin.json

Chapter: Making bundles, and outside plugins and skills

- **One text:** metadata.delphi.bundle_hash is generated (025/2.2#10)
- **The other:** It is absent, because it would be circular (025/10.1#7). That clause speaks of the export; the generated file in general is not stated.
- **Proposed:** State that plugin.json never carries the hash and correct the table row in AUTH-140.

### X-577. An endorsed Xenia record or team rule as a distill input

Chapter: Making bundles, and outside plugins and skills

- **One text:** Ratified team rules are an allowed input (027/2.3#3)
- **The other:** The built ALLOW list names only context, specs, decisions and council verdicts (027/10.2#4), and the not-done list does not mention team rules (027/10.2#6)
- **Proposed:** Confirm whether team rules sit under team/context. If so, delete the separate entry.
