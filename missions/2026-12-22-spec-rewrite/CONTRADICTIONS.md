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

181 in all: 31 high, 81 medium, 69 low.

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

### X-9. Whether a private item may be in a document the operator has permitted. The ask lets the operator include or paraphrase private material and keeps the document labelled private; the sink table refuses every document or deck written out that carries `personal`, with no override.

Chapter: Private, internal and confidential

- **One text:** 121/5#6, 121/5#8: on the operator's answer the document includes the passage and is labelled private
- **The other:** 141/2.4#7, 141/8#7: a document or deck written out with `personal` is R, refuse outright; yet 141/2.6#7 says documents, decks and exports stay under 121 section 5
- **Proposed:** Let a recorded permission turn R into L for the listed items in that output. Otherwise the ask can never produce a file.

### X-10. Whether a web query from a task holding the private-read mark needs the operator.

Chapter: Private, internal and confidential

- **One text:** 103/7.1#5, 103/7.1#9: each query by a marked task asks the operator, and an inherited mark asks too
- **The other:** 141/1#4 and 141/2.5#2: web searches are safe, never refused, no card per query; 119/15#3, 119/15#5: research under the mark uses the web like any other run and is only logged. 141/1.1#3 nevertheless keeps the mark unchanged.
- **Proposed:** Later rulings and their reasons fit the notice. Replace the marked-query card with `planned_under_mark` and `planned_with`, and keep the mark for connector writes, relay and mail. The operator decides.

### X-11. The confidential reader grant and the refused document kinds are current text in the older spec and withdrawn by decision in the newer one, which says the withdrawal is made by an amendment it does not make.

Chapter: Private, internal and confidential

- **One text:** 121/6#2, 121/6#4, 121/6#5, 121/6#6, 121/6#8, 121/4#5, 121/11#8
- **The other:** 141/8#9 (withdraw S3), 141/1.1#5, 141/2.6#6 (nothing is left out for a mark)
- **Proposed:** Treat it as withdrawn, as LABEL-39 does, and have the operator confirm it when approving this chapter, because the amendment itself is not in the sources.

### X-12. Two different fixed texts for the same skew notice in the session brief.

Chapter: The plugin, the launch path and delphi connect

- **One text:** One line that names versions and hosts and gives an update command: `Delphi versions differ: program <v>, <host> plugin <v>... Run delphi connect <host> --update.` [157/5#3]
- **The other:** The startup stderr and session_brief notice use fixed text with no version, path or host name, and must not name an update command [074/14#102, 074/14#103, 074/14#104, 074/14#107, 074/14#111]
- **Proposed:** Keep the later 157 line for the brief, with versions shown only after the strict parse of 074/14#105, and keep the fixed text for startup stderr only. The operator should confirm; amend AC-13 to match.

### X-13. What happens when the host has only a destructive deregister, or when files were kept.

Chapter: The plugin, the launch path and delphi connect

- **One text:** If the recheck passes, run the host's deregister; the host's commands also run when recorded as file-preserving [074/14#72, 074/3#14]
- **The other:** If the recheck fails, or the host has only a destructive deregister, run the disable instead; a kept file fails the recheck even for a file-preserving deregister [074/14#71, 074/14#73]
- **Proposed:** State it as a table: nothing kept means deregister, whichever kind; something kept and a file-preserving deregister means deregister; something kept and a destructive one means disable, else leave it with the command.

### X-14. The removal procedure describes Delphi unlinking files itself, but in the code `connect --remove` for Claude Code and Copilot CLI only runs the host's uninstall and marketplace-remove commands and then prints 'Nothing is rolled back.' on failure.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/14#50, 074/14#56, 074/14#61, 074/14#16]
- **The other:** crates/delphi/src/connect_run.rs, fn remove
- **Proposed:** Say which hosts the file procedure governs (probably the file hosts only) and mark it as not in effect for the marketplace hosts.

### X-15. Whether the writer has a worker file on Antigravity (and on Copilot).

Chapter: What differs by host

- **One text:** 147/2.4#10, 147/2.4#18, 147/5#8: 12 workers, the writer inheriting the session's tools.
- **The other:** Code mcp_hosts.rs WRITER_WORKER_HOSTS is empty and RETIRED_WORKER_ROLES holds the writer, citing specs/107 section 12.3: no host gets a writer worker file. The code comment gives the reason: no host's file can be held to propose_kb_page without propose_kb_entry. ecosystem/README.md still says twelve workers.
- **Proposed:** Take the later rule: 11 workers, no writer file on any host, stated once in packs-and-hooks. Then correct HOST-77 and HOST-89 and the generated README text.

### X-16. Whether the Claude-format plugin works on Copilot.

Chapter: What differs by host

- **One text:** 110/1.2#2: rejected for all hosts, because Copilot and Codex get tool names they do not have.
- **The other:** 148/3#6, 148/4.0#2: Copilot loads it and it is the plugin for Copilot.
- **Proposed:** 148 wins for loading. The tool-name problem is still real: a code comment in mcp_hosts.rs records that Copilot ignores the plugin's disallowedTools line, so a worker meant to be read-only holds the shell and edit tools. Decide whether that is accepted.

### X-17. Whether a stale source gives null figures or usable ones

Chapter: Quota meters and session spend

- **One text:** A stale source's numbers are null, never a figure (149/10.2#3, 149/10.9#5).
- **The other:** A stale checkpoint still gives host_total, lower_bound and breached: true (149/10.5#4, 149/10.9#23), and the policy estimate uses rows and checkpoint 'whether or not the checkpoint is live' (149/10.5#18, 149/10.9#25). An idle session with no call for 15 minutes would also lose all its figures although nothing changed.
- **Proposed:** Say that stale figures are shown with their age and marked stale; only missing and unreadable sources give null. Keep 'false needs a live checkpoint'.

### X-18. What one row with a bad created_at does

Chapter: Quota meters and session spend

- **One text:** A value that does not parse, or lies in the future, makes the whole answer invalid_time with null figures (149/10.2#3, 149/10.9#13).
- **The other:** A row that does not parse is counted in invalid_time_rows, the other figures stay, and breached is null with reason invalid_time_rows (149/10.2#4, 149/10.5#6, 149/10.9#23).
- **Proposed:** Keep the per-row count for bad rows. Use the invalid_time error only when no valid row time remains.

### X-19. The default of [bridge.jobs] pages.

Chapter: The turn loop, context and single-turn calls

- **One text:** 'auto' for every job (143/2.8#13, 143/2.8#14)
- **The other:** docs/reference/config.md gives 'manual' for pages, citing spec 144 §2.7 item 5
- **Proposed:** Use manual for pages and correct TURN-140; the pages chapter should own the reason.

### X-20. Round 1 is blind to earlier Council verdicts, but a Round 1 seat may search for them.

Chapter: The Council

- **One text:** Round 1 seats do not get prior verdicts unless the operator attaches them; earlier rulings are never shown in Round 1 [003/4.1#3, 123/9#4]
- **The other:** Round 1 seats keep kb_search [131/3.5#2], and kb_search returns Council records on purpose [123/15#9]
- **Proposed:** Leave Council records out of kb_search results for a Round 1 seat, or accept the hole and say so.

### X-21. Scope of No Spec, No Build for outside projects

Chapter: The spec gate and the current set

- **One text:** The class table makes a spec mandatory for guiding any coding project outside Delphi (070/2#3, 070/7a#2), and that is the text in force.
- **The other:** The approved amendment makes it opt-in for outside projects in a host session (070/10#13 to 070/10#41), but it takes effect only after the charter sentence is ratified. In the worktree the brief's RULE_LINE (crates/delphi-engine/src/host_hooks.rs) and the specs_status rule (crates/delphi-engine/src/mcp_project.rs) are still unconditional.
- **Proposed:** Ratify the sentence in GATE-32 and build the slice, or decide against it. Then delete whichever half no longer holds.

### X-22. What evidence approves a spec above 153

Chapter: Writing and approving a spec

- **One text:** GOVERNANCE.md 1.3, the skeleton and skills/spec-authoring step 7 still accept any cited Council or witnessed Panel, or a waiver quoted in the status line (134/2.1#3, 133/2.3#7, 133/2.2#3)
- **The other:** Spec 153, approved, requires a cross-family red-team read or a full Council, a Panel only with the operator's words, and says a prose waiver no longer counts (153/1#5, 153/3.4#3). crates/delphi-engine/src/spec_review.rs does not exist and host_guidance.rs (lines 1-130 read) has no SPEC_REVIEW_RULE
- **Proposed:** State spec 153's rule as the operator's rule applied by hand now, and change the charter, skeleton and skill text together instead of waiting for the last slice.

### X-23. What the host gets when another family than the one asked for served the seat

Chapter: Red-team reads and cross-family review

- **One text:** The answer is returned with `family_substituted: true` and a first sentence naming the family (153/12.2#15, 153/12.6#4)
- **The other:** The answer is not returned as a cross-family answer: receipt outcome `model_mismatch`, seat `unanswered` (135/21#27, later). The live ask_family tool description states both.
- **Proposed:** Keep `model_mismatch` and `unanswered` as the one outcome. Say whether the text is still shown, labelled, and drop `family_substituted` or define it as a field of that outcome.

### X-24. The gate list differs between the specs and the committed file

Chapter: Merging to main

- **One text:** 094/20.4#3 lists the five plus deny.toml and the ratchet tests; the short notes 094/0#14 and 094/3.4#3 list only five
- **The other:** merge-gates.toml in the worktree also holds app/src-tauri/capabilities/** and app/src-tauri/tauri.conf.json, credited there to spec 138a OD-2 (operator, 2026-12-11)
- **Proposed:** Add the two app paths to MERGE-43 if the operator confirms the 138a decision; the file is the live list

### X-25. Whether a search may refresh the index before answering

Chapter: Search and retrieval

- **One text:** No reader refreshes; a search never starts a sync; the daemon is the only writer. [064/2#4, 064/3#4]
- **The other:** Every search first brings the index up to date, including the CLI's `kb search` [004/3.7#3]; `host.search_kb` refreshes first, bounded at 2 s [109/3#2].
- **Proposed:** Settle one rule: the daemon may refresh before an operator or host search, agents never trigger one. Say explicitly whether `delphi kb search` writes the index itself when no daemon runs, since it is then a second writer. The chapter splits the rule by caller (RETR-26 to RETR-28).

### X-26. How much a span starts with, and which spans

Chapter: Search and retrieval

- **One text:** At most 3 passages, one per document, 1,500 characters; root spans only; off for child spans. [064/4#3, 064/9#10]
- **The other:** Code (retrieval.rs START_PASSAGES=6, START_CHARS=4000, START_PER_DOC=2, configurable by `[retrieval] start_passages` and `start_chars`; child spans always ask), citing specs/116 section 4, which is not in this chapter's sources.
- **Proposed:** Take the numbers and the child-span rule from spec 116 and correct RETR-91 and RETR-92, or point to the chapter that carries 116 section 4.

### X-27. Whether the app may take a lesson typed from nothing

Chapter: Learning and teaching

- **One text:** LEARN-52: app.lesson_teach is not in the first cut and waits for its own red-team pass (129/5.1#4, 129/10#4, 129/18#11)
- **The other:** crates/delphi/tests/app_grants.toml lists app.lesson_teach under `review`, citing spec 138b section 2.3 C2: it stores what the operator typed, accepted at once in workspace scope
- **Proposed:** If 138b C2 is approved and later, replace LEARN-52 with its rule and point to the app-actions chapter

### X-28. Whether rules can be accepted in the app

Chapter: Learning and teaching

- **One text:** LEARN-62: rules and skills are not accepted in the app in v1; they stay at a terminal (129/6#8)
- **The other:** app_grants.toml lists app.retro_accept and app.retro_reject under `review`, bound by the daemon's hash (138b C2)
- **Proposed:** Keep the terminal-only text for skills at most; let the app-actions chapter state how rules are accepted

### X-29. The names and scope of the `review` grant's methods

Chapter: Learning and teaching

- **One text:** app.cards_list, app.card_show, app.card_keep, app.card_wrong, app.lesson_unteach (129/10#4)
- **The other:** app_grants.toml `review` holds app.digest_review, app.retro_accept, app.retro_reject, app.lesson_unteach, app.lesson_teach and the pending and decision methods; none of the four card methods is there. Its lists sit under `private` (app.rules_list), not `read` as 129/10#4 and 129/7#3 say
- **Proposed:** Decide whether the lesson-card inbox is still to be built or was replaced by 138b C2, then keep one method list in one chapter

### X-30. Whether private passages are part of a golden-set run

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/2.1#12 and 140/3#5: private and internal passages are in the set, and the eval reads the operator's view, private passages included
- **The other:** 140/10#8 (later amendment): private material is withheld in both views; kb_eval.rs says the same
- **Proposed:** The chapter follows the later amendment. Decide what happens to a case whose only passages are private: it can only miss, which lowers every score for a reason that is not ranking. Leave such cases out and count them, or add an operator view that admits private text.

### X-31. What the app may start and do

Chapter: The daemon, one per workspace

- **One text:** The app starts only `delphi daemon where` and `open`/`xdg-open`, the gate lists exactly four sites, and answering and typing stay at a terminal (136/3.8#2, 136/6#26, 130/1.1#2, 136/3.7#2, 136/1#9)
- **The other:** 136/13.1#7 has the app send turns; spawn_sites.toml lists a Start site (app/src-tauri/src/start.rs) and three in lib.rs, five in all, citing spec 138a
- **Proposed:** Let driving-from-the-app own Start, answers and turns. Restate DAEM-83, DAEM-67 and the gate check so that they match the merged code

## Medium

### X-32. The Codex receipt value and sandbox mode.

Chapter: Security posture and authority invariants

- **One text:** Codex uses '--sandbox workspace-write' [137/4.3#3], and a carrier whose sandbox cannot reach the worktree, scratch and bridge is 'none' [137/4.3#5]; seats read and write their worktree inside the sandbox [137/8#17].
- **The other:** Every Codex seat is '--sandbox read-only' with its shell off, recorded as 'requested' and never widened [137/6#5].
- **Proposed:** Keep read-only as current fact (used in POST-61). Say that the worktree-write condition applies only to seats that are given write tools, or record Codex as its own case.

### X-33. What happens when a carrier's sandbox cannot start.

Chapter: Security posture and authority invariants

- **One text:** When the sandbox is not on, an unattended seat of that carrier still runs and the receipt says so [137/4.3#5].
- **The other:** Claude Code with failIfUnavailable refuses to start rather than run unsandboxed [137/6#5].
- **Proposed:** Say that 'still runs' covers a carrier with no sandbox or an unproven one, and that a Claude Code seat whose sandbox cannot start is a failed launch that names the cause and the 'never' setting.

### X-34. The red-team's list of kept boundaries is wider than the charter clause it cites.

Chapter: Security posture and authority invariants

- **One text:** The manifest attributes to section 5.13 'Delphi's other-family tokens and seats, and records later trusted or reloaded', and merges and spec status [001/6I#9].
- **The other:** The text of section 5.13 does not name those items [137/3#5].
- **Proposed:** Either add them to section 5.13 (operator ratifies) or word the manifest as 'section 5.13 and this list'.

### X-35. Unknown prices counted as zero.

Chapter: Security posture and authority invariants

- **One text:** Calls with an unknown price are excluded from totals and never counted as zero [093/5#3].
- **The other:** Ledger::totals, usage.get and the observer add them as 0 [093/9#11].
- **Proposed:** Fix the totals with a field for excluded calls. Until then keep the known-defect note in POST-103.

### X-36. Scope of deny hooks on harness seats.

Chapter: Security posture and authority invariants

- **One text:** Deny hooks run on 'every card the engine raises (including Red cards such as the merge)' [018/4#5].
- **The other:** They do not cover 'the CLI-harness paths that are already gated by the harness's own bridge' [018/4#6, 018/5#5].
- **Proposed:** Say plainly whether a card raised for a harness seat's native tool call meets the hooks. An operator who writes a freeze hook will expect it to.

### X-37. Whether charter edits and ratification are cards.

Chapter: Approval tiers, cards and answers

- **One text:** Edits to GOVERNANCE.md, REVIEW.md and heuristics.md, including ratifying staged proposals, are Red with a Red modal; a relay may deny such a card [008/4#6, 014/3#4]
- **The other:** Constitution and ratification changes are not approval cards today; they go through `/ratify` [014/10#3]
- **Proposed:** State that they are Red and answered by `/ratify`, and drop them from the relay table.

### X-38. Whether the app's composer words can allow a card.

Chapter: Approval tiers, cards and answers

- **One text:** Allowing is accepted with `app_button` or `tty_confirm` evidence [058/27.3#7]
- **The other:** The app composer's words form is unchanged, and `app_composer` stays an origin [058/27.3#3, 058/27.3#11]
- **Proposed:** Settle it in 'Driving work from the app' and correct the origin table to match.

### X-39. The merge boundary is called the console only, while later text gives the app's button full approval.

Chapter: Approval tiers, cards and answers

- **One text:** The console is the only complete boundary; a merge card is answered only at the console [014/10#3, 014/3#6]
- **The other:** The app's button approves where the terminal does not [058/27.3#27, 146/19.1#13]
- **Proposed:** Say 'the app or a terminal on this machine', in the relay's own messages too.

### X-40. Whether the symbolic-path wording is approved

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/3#4, 092/3#5, 092/3#6, 092/3#7 and 092/6#16 mark the S2d2a text `not ratified`
- **The other:** 092/6#7 and 092/10#3 record S2d2b as ratified on 2026-11-09, and its acceptance depends on the symbolic text and the snapshot pins
- **Proposed:** Ask the operator to confirm that the ratification covered the S2d2a wording, then remove the marks on UNAT-73, 74 and 82 to 86.

### X-41. What a fresh home holds and who makes it

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/2#5, 092/3#6 and 092/5#16: the daemon makes the home. GOVERNANCE §5.12 calls it an empty home the daemon creates, holding no operator configuration
- **The other:** 092/6#15: the launcher makes it and copies in the release and team layers and a rewritten configuration
- **Proposed:** State the built behaviour and correct the wording of GOVERNANCE §5.12 through its own ratification.

### X-42. The denial text in an authorized run is no longer true

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/10#3 admits that `authorized approval is not enabled in this build` misdescribes a daemon that does approve; run.rs `decide()` uses the same words
- **The other:** 092/10#3 and authorization_use.rs: a matching command is approved
- **Proposed:** Reword it to something like `this run's authorization does not cover this action`, still telling the model nothing about the manifest.

### X-43. What a span at the lowest trust may write

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 008/2.1#5: an L0 span has no worktree writes, by the table in specs/001 §5.2
- **The other:** GOVERNANCE §4.3: at `federated_peer` or lower a span keeps local writes, each marked with its taint
- **Proposed:** Keep the read-only rule as the watch's own rule, because the wake is unattended, and stop deriving it from the general table.

### X-44. The form of the script path in an authorized command

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/3#3 and 092/3#5: `/bin/bash <absolute script>`, with pinned files allowed in the protected store or a daemon-installed read-only location
- **The other:** 092/3#5 (S2d2a): a pinned file is `@snapshot/<rel>` and a resolved absolute path matches nothing. GOVERNANCE §5.12: the script lives in the read-only snapshot
- **Proposed:** Say that the script is always `@snapshot/<rel>`, and drop the other two locations until something uses them.

### X-45. single_call_harness = auto read as on for the talk-only turn

Chapter: Taint, provenance and launching a turn

- **One text:** 143/11#5: `auto` is not read as `on`
- **The other:** Code: Engine::talk_only_route in talk_only.rs replaces Auto with On; its comment says this is the operator's own turn, so a harness competes as any endpoint does
- **Proposed:** 143/11#32 lets the reason in the code show the amendment wrong. Ask the operator to choose: keep the code's reading and change TAINT-81, or fix the code.

### X-46. How a tainted child's result may enter a trusted turn

Chapter: Taint, provenance and launching a turn

- **One text:** 145/11#2: only as an operator-displayed item
- **The other:** 020/11#34 (approved 2026-12-20): it reaches the attended chat turn as labelled data, after the turn's ceiling is lowered
- **Proposed:** Keep the later rule for the attended chat turn and limit the 145-A3 sentence to the trusted planner. Reconcile with the planning chapter.

### X-47. State of the companion texts of 058/24.16

Chapter: Taint, provenance and launching a turn

- **One text:** 058/24.16#2 and 143/11#33: in force
- **The other:** 058/24.16#11 and 058/24.16#24: `it is not in force`
- **Proposed:** Treat them as in force: the approval line covers them by name. Check the approving-a-spec chapter does the same for 126 §15 rule 8.

### X-48. When an ordinary terminal yes is accepted

Chapter: Taint, provenance and launching a turn

- **One text:** 058/24.14#294 and 058/24.16#13: one key or a typed yes from a TTY with evidence approves
- **The other:** Code: delphi-engine/src/taint.rs (058 §28) refuses the terminal yes while an unsandboxed launch of this home is alive or in flight
- **Proposed:** 058 §28 is not in these sources. The approvals-and-cards chapter should state it, and TAINT-107 should then point to it.

### X-49. What a replaced origin item does to an old copy or title.

Chapter: Private, internal and confidential

- **One text:** 141/10.1#7: copies made before an origin item is replaced are every mark, and after a relabel the old title still stays at every mark until a rebuild
- **The other:** 141/11#8, 141/11#18, 141/11#26: no fingerprint or version is compared, and the operator can lower a topic by name; 141/11.1#1 and 141/11.3#2 still require all the older checks to pass
- **Proposed:** Drop the replacement parts of the older check. This chapter keeps only the parts that still hold.

### X-50. Whether agents may search `private_text`.

Chapter: Private, internal and confidential

- **One text:** 121/11#11: an inside agent does not search sources kept as `private_text`, unchanged unless the operator answers otherwise
- **The other:** 141/1#7: models should have access to all of the knowledge base when operating as delphi agents
- **Proposed:** Ask the operator to confirm that the later words settle it, and lift the limit.

### X-51. The architect's charter points at a larger rethink that is not in the skill yet

Chapter: How the architect, strategist and other roles work

- **One text:** 124/20.7#5, 124/20.7#8: the AGENT.md line names spec-authoring's larger rethink, and the skill holds its text
- **The other:** Code: agents/architect/AGENT.md carries the line, but skills/spec-authoring/SKILL.md has no larger-rethink section, and agents/orchestrator/AGENT.md has no read list or finding ledger
- **Proposed:** Build A2-S1, or say in the charter line that the rethink is not available yet. METHOD-42 to METHOD-58 and METHOD-62 are marked approved, not built.

### X-52. Whether load-aware-scheduling will be granted to three roles

Chapter: How the architect, strategist and other roles work

- **One text:** 158/3.2#11, 158/5#7: remove the catalog's claim; no skill grant is intended; the skill stays on demand
- **The other:** Code: skills/CATALOG.md now says the skill's frontmatter authorizes orchestrator, builder and investigator and that 'their manifests list it with A9-L3', a planned grant from another spec
- **Proposed:** The claim 158 removes has already been reworded. Ask whether the A9-L3 grant still stands; if not, delete that clause.

### X-53. The 'Options considered' lint should be an error by now

Chapter: How the architect, strategist and other roles work

- **One text:** 124/7#4: a warning for one release, then an error
- **The other:** Code: spec-authoring says a missing section 'gets a warning now and will fail later'; 158/8#2 shows a repository test already fails main on any such finding, so in practice it blocks
- **Proposed:** Decide one state. Keeping it a warning would match the premise-check rule, which never becomes an error (124/20.2#2).

### X-54. Whether a staged note can reach a prompt before ratification

Chapter: How the architect, strategist and other roles work

- **One text:** 124/2#6 and 124/13#4: a note never loads into a prompt until the operator ratifies it
- **The other:** 124/18#4: an untainted staged note can be retrieved by a later span of the same role for about 30 days, labelled unreviewed
- **Proposed:** The later text wins and METHOD-13 and METHOD-14 say so. The source records that the operator was not asked about it: confirm this is acceptable.

### X-55. Whether the red-team runs code

Chapter: How the architect, strategist and other roles work

- **One text:** 124/4#10, 124/11#3: the red-team has no shell and asks the builder to run the code
- **The other:** toc.md: the red-team chapter covers review of a pull request with read tools and tests
- **Proposed:** Check METHOD-9 and METHOD-10 against the red-team chapter. If a cross-family review seat may run tests, say that the limit is on the role inside Delphi and in host workers.

### X-56. The delivery-manifest mechanism is approved, but every marketplace host's row in the code has delivery_input None, so no update publishes such a manifest for them.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/14#36, 074/14#28: a rerun publishes a new verified manifest and restores full removal]
- **The other:** crates/delphi/src/connect_cmd.rs, TEMPLATES and CODEX_UPDATE_TEMPLATE
- **Proposed:** Mark PLUG-107 to PLUG-109 as built but switched off, or decide to specify the first host. PLUG-91 and PLUG-106 promise more than happens today.

### X-57. Whether delphi connect may proceed when the host program sits under a folder writable by the macOS admin group.

Chapter: What differs by host

- **One text:** 074/9#7: the safe-path rule refuses /usr/local/bin/copilot because Caskroom is group-writable, and was not loosened.
- **The other:** Code connect_files.rs print_cautions cites 074 section 13.2: a folder that passes only because the admin group may write it now passes with a printed caution.
- **Proposed:** The later rule wins; state it in plugins-and-connect only. HOST-41 already points there.

### X-58. The marketplace source delphi connect copilot adds.

Chapter: What differs by host

- **One text:** 074/9#4: copilot plugin marketplace add jessevondoom/delphi.
- **The other:** Code mcp_hosts.rs prints jessevondoom/delphi#stable, citing 074 section 10.4 (the release channel).
- **Proposed:** Use the #stable form in HOST-36 once plugins-and-connect confirms it.

### X-59. How Codex is connected.

Chapter: What differs by host

- **One text:** 074/9#2, 074/9#5, 074/9#6: a plugin install, with the cached release bound and zero or many releases refused.
- **The other:** 110/3#2, 110/3#3 and code host_install.rs: codex mcp add with an absolute path, plus Delphi's own files.
- **Proposed:** State 110 as the one path and delete HOST-61, unless a plugin path for Codex is still wanted.

### X-60. Whether Delphi's own Antigravity files are written without a question.

Chapter: What differs by host

- **One text:** 147/2.6#1, 147/2.6#7 and 147/1#9 call it consented installation.
- **The other:** 110/9#5 allows writes under Delphi's own directory without a terminal, and code connect_files.rs writes agy's plugin files at once, asking only about the duplicate global server.
- **Proposed:** Say plainly that running the command is the consent for Delphi's own folder and that a yes is needed only for files the operator owns.

### X-61. What dev/hosts/agy.sh does.

Chapter: What differs by host

- **One text:** 147/2.6#12: it validates and also documents or runs the live check in a scratch project.
- **The other:** The script only runs the strict validation; a comment mentions an optional live check but there is none.
- **Proposed:** Add the live check to the script, or say the script only validates.

### X-62. Whether an incomplete row sum has a value

Chapter: Quota meters and session spend

- **One text:** rows_total is null if a needed value is NULL, and a NULL makes the unit null (149/10.2#2, 149/10.2#4).
- **The other:** The policy estimate must include 'an incomplete row sum of 70' (149/10.9#25).
- **Proposed:** Add a separate field for the sum of the non-NULL rows, used only by the policy estimate and rows_reach_limit.

### X-63. The doctor line against the one-session rule

Chapter: Quota meters and session spend

- **One text:** delphi doctor shows the newest event age for each host (149/10.7#4). Doctor has no bound session.
- **The other:** Only rows of the one bound session are selected, in the WHERE (149/10.6#5, 149/10.2#11).
- **Proposed:** Allow doctor the store file's modification time, or drop the newest-event age from the line.

### X-64. A meter is never a gate, but can take a pair out

Chapter: Quota meters and session spend

- **One text:** A meter can only lower a seat's preference; it is never a gate (149/5#6), and avoid still proposes a spent seat when no other is left (149/5#4).
- **The other:** A meter that says reached rests the pair until resets_at, like an exhaustion report (149/5#5, 149/7#11).
- **Proposed:** State that a fresh reached reading is a fact about availability, and say which rule wins when it is the only seat.

### X-65. Which causes a daemon notice can carry.

Chapter: The turn loop, context and single-turn calls

- **One text:** Six causes: no_route, budget, quota, timeout, check_failed, harness_tool (143/2.7#2)
- **The other:** CallError maps one to one onto the notice causes and also has Launch, Empty and Provider (143/2.2#16); AC-24 wants a matching cause for each (143/5#25)
- **Proposed:** Add launch, empty and provider to the list; summary.rs already maps them.

### X-66. Whether codex can become eligible for the bridge.

Chapter: The turn loop, context and single-turn calls

- **One text:** Eligible once probed (143/2.1#7, 143/5#11)
- **The other:** docs/reference/config.md and harness_single.rs: codex cannot be run with its tools off by construction, so it never serves a single call
- **Proposed:** State codex as not eligible, with that reason, until its CLI gains the missing flags.

### X-67. Whether the bridge has a file sandbox.

Chapter: The turn loop, context and single-turn calls

- **One text:** A file profile wherever the CLI signs in under it (143/2.2#13); 'under a file sandbox where one fits' (143/3#3)
- **The other:** harness_single.rs says there is no OS sandbox behind the bridge: the crate has no profile that leaves the network open, and the CLI opens a per-user directory outside its home
- **Proposed:** State the outcome: the bridge has no OS sandbox, as a stated limit.

### X-68. What the count of passages that did not fit counts.

Chapter: The turn loop, context and single-turn calls

- **One text:** The number of other ranked eligible hits left unrepresented (058/25.5#4 part d)
- **The other:** The number of documents with an eligible hit left unrepresented, 'defined once' (058/25.5#5). The approval note says the first slice must fix this before it builds (058/25#2).
- **Proposed:** Use documents in both and fix the fixture of part (d).

### X-69. Whether a session summary writes agent.usage.

Chapter: The turn loop, context and single-turn calls

- **One text:** No agent.usage, not charged to the mission (030/4.3#8, 049/3#7)
- **The other:** Every bridged call records agent.usage with cost_model = subscription (143/2.3#2, 143/5#6), and session summaries are a bridged job
- **Proposed:** Record usage in the bridge ledger and keep it out of the mission budget and the agent views; say so in one rule.

### X-70. What a new session is told about the one before.

Chapter: The turn loop, context and single-turn calls

- **One text:** What is cleared on screen is exactly what the model forgets (030/1#3); a task after /new has none of the earlier exchange (030/9#3)
- **The other:** Up to three earlier digests go first in the preamble (030/4.2#2, 030/2#6)
- **Proposed:** Say that /new drops the turns and keeps one line per earlier session, and tell the operator so at /new.

### X-71. Whether the latest exchange can break the token cap.

Chapter: The turn loop, context and single-turn calls

- **One text:** The preamble never exceeds conversation_tokens (030/9#9)
- **The other:** The most recent exchange is never dropped (030/4.2#4)
- **Proposed:** Decide how a latest exchange larger than the budget is cut, for example its head and tail with a count.

### X-72. Whether a change to the checkout still discards every seat's answer.

Chapter: The Council

- **One text:** A difference that is not in the ledger discards the run [128/3#5, 128/5#9, 128/5#10]
- **The other:** Spec 089 sections 18 and 20 (not in this chapter's sources; read in the repo) keep the answer of a toolless or read-only seat with an advisory, and of a seat whose gate allowed only commands, flagged
- **Proposed:** The later 089 text governs. Put the whole guard in panels-and-foreign-seats and keep only the ledger here, or move the ledger there too.

### X-73. What a host sees when too few seats answer.

Chapter: The Council

- **One text:** State not_decided means too few seats answered [062/7.3#3]
- **The other:** Fewer than two seats heard means the Council escalates [131/3.4#5], and escalated is needs_operator [062/7.3#3]
- **Proposed:** Choose one. not_decided fits, because there are no options to choose between.

### X-74. Does a lone unresolved P1 go to the operator?

Chapter: The Council

- **One text:** The diagram presents a verdict only when there is no unresolved red-team P0/P1 and the recommendations agree [003/4#3]
- **The other:** Escalation needs an unresolved P0 or conflicting recommendations [003/4.1#11]. The code (council.rs, decide) follows this
- **Proposed:** State that a P1 is reported in the Minority Report and does not escalate by itself.

### X-75. Which unreadable Round 2 escalates.

Chapter: The Council

- **One text:** A Council escalates when a seat's Round 2 cannot be read [099/1#2]
- **The other:** In council.rs, decide escalates only for red-team's unreadable Round 2; another seat's becomes a P1 line in the Minority Report. It also escalates when red-team does not concur and lists no P0/P1, which no clause here states
- **Proposed:** Adopt the code's rule in COUN-31 once the operator agrees.

### X-76. A money ceiling is still enforced although the operator's standing rule is tokens or counts, never dollars.

Chapter: The Council

- **One text:** The standing rule is that limits are token shares or counts, never dollars [123/1#7]
- **The other:** council_budget_usd (default 20.0) is kept and still checked [123/4#3, 123/16#6]; the draft scorecard also reports cost_usd [078/1#3]
- **Proposed:** Apply the money key only when a workspace sets it, with no default. Report tokens in the scorecard.

### X-77. How the ratified charter text is recognised

Chapter: The spec gate and the current set

- **One text:** By its phrase "an outside project that is spec-gated (specs/070 §10)" (070/10#40).
- **The other:** By the exact ratified §1.3 rule rather than a phrase match (070/10#25).
- **Proposed:** Use the exact rule. If the rewrite retires the number 070, the quoted sentence (070/10#35) and the ungated string (070/10#26) need a new pointer before they are ratified.

### X-78. How an agent reads the compiled file

Chapter: The spec gate and the current set

- **One text:** Read compiled/specs/data/<stem>.json first (088/10.2#3).
- **The other:** AGENTS.md and skills/spec-driven-build/SKILL.md say to read through delphi specs show or specs_show, not by opening files, so that the read is counted and a stale file is refused.
- **Proposed:** Adopt the skill's wording in GATE-72.

### X-79. A Council as the way out when the asking family is unknown

Chapter: Writing and approving a spec

- **One text:** asking-family-unknown suggests a council or panel (153/4#4)
- **The other:** A Council counts only when its red-team seat differs from asking_family (153/3.3#2); only an unknown author_family is excused
- **Proposed:** Say whether an unknown asking_family also does not stop a Council, or drop council from that suggestion.

### X-80. Whether a foreign red-team record with a host-declared asker counts

Chapter: Writing and approving a spec

- **One text:** A record foreign to both families, with both seats answered and accept, counts (153/9#3); host-declared is merely recorded as such (153/6#6)
- **The other:** No host-declared record counts, so approvals above 153 rest on a waiver (153/14#24, 153/14#26)
- **Proposed:** The later amendment wins: add the provenance condition to the counting list and to AC-2.

### X-81. Whether a waiver must bind a text hash

Chapter: Writing and approving a spec

- **One text:** A waiver needs only said and on; covers_to only for a delta (153/3.4#2, 153/3.4#3, 153/9#6)
- **The other:** Draft 153-A3 always requires covers_to and a clause with a hash (153/13.2#13, 153/13.4#21), against the operator's words that they can waive all of it by saying so (153/1#3)
- **Proposed:** Let the writing session fill covers_to from the committed text and keep the operator's words free.

### X-82. Whether a changed CLI version keeps its read tools until re-probed

Chapter: Red-team reads and cross-family review

- **One text:** 5 days of grace with read tools (135/14.7#6, 135/14.7#11)
- **The other:** Reads turn off when the CLI version changes, until the probe passes (135/21#17, 135/21#47)
- **Proposed:** The chapter keeps grace for forge reviewers and the stricter rule for ask_family seats. The operator should choose one rule for all; the stricter one fits 'the watchdog cannot take back data already sent'.

### X-83. Whether a request_review seat has tools

Chapter: Red-team reads and cross-family review

- **One text:** Rounds run with tools_none, and the note says the reviewer had no tools (135/6.2#5, 135/6.2#7, 135/6.3#4). The live tool description says 'a seat with NO tools'.
- **The other:** Forge reviewers may now use their carrier's read tools on the review copy (135/14.7#3). forge_tools.rs implements this for F2 reviewers.
- **Proposed:** Make the note and the tool description report `tools` as run, as ask_family does.

### X-84. Where an approved native shell call of a forge seat runs

Chapter: Red-team reads and cross-family review

- **One text:** It runs in the sandbox (135/14.7#5, first sentences)
- **The other:** It does not; the carrier runs it on the operator's machine (135/14.7#5, corrected by specs/137). In forge_tools.rs a forge reader has no edit or shell at all: such a call is refused.
- **Proposed:** State plainly that a reviewer seat's edits and shell calls are refused, and keep the bridge rule for future writer seats only.

### X-85. Which rubric a review loads

Chapter: Red-team reads and cross-family review

- **One text:** The operator's ratified copies plus the base's copies, never the branch's (135/21#67, 135/21#68)
- **The other:** skills/review-md-audit/SKILL.md step 1 loads only the base branch's copy, and nothing in it names the ratified one
- **Proposed:** Amend the skill to name the ratified copy first and the base copy second.

### X-86. Two scales for the same red-team role

Chapter: Red-team reads and cross-family review

- **One text:** ask_family: P0/P1/P2 and accept | changes | reject (153/12.2#3)
- **The other:** request_review: high/medium/low and accept | changes | unsure (135/6.3#3)
- **Proposed:** Use one scale. The dispositions depend on P0, which request_review cannot express.

### X-87. Whether refresh settles conflicts in the append-only tracker

Chapter: Merging to main

- **One text:** 094/11.3#9 and 094/13.11#4: spec-tracker.md is on the closed list and is settled as a union (MERGE-59)
- **The other:** docs/guides/merging-core-changes.md: the tracker is not on the list since spec 135 E3, because every slice is its own file; a conflict there goes to merge fix (the code itself was not read)
- **Proposed:** Drop the tracker row from MERGE-59, the tracker sentence in MERGE-61 and the tracker mentions in MERGE-137 and the refresh check, after confirming in refresh.rs

### X-88. The queue is advice, yet the queue label is required, and gate-changing pull requests can never have it

Chapter: Merging to main

- **One text:** 094/3.1#2: the queue is advice and nothing the label implies is trusted; 094/3.4#4: a gate-changing pull request is never queueable but is merged by delphi merge <PR>
- **The other:** 094/3.2#3 and 094/20.2#3: a pull request merges only when it is queued
- **Proposed:** Say that a pull request the operator names at a terminal needs no label, or at least exempt gate-changing ones in words

### X-89. Who can start --auto with a quote

Chapter: Merging to main

- **One text:** 094/3.8#2: agents never run delphi merge --auto
- **The other:** 094/3.5#2 and 094/13.14#15: the session's approval may be a quote asking for automatic merging, a form that exists for agents
- **Proposed:** Make --auto terminal-only, or say who the quote form is for

### X-90. The ruleset call still turns the strict up-to-date policy on, while the later decision is strict off.

Chapter: Tests and CI

- **One text:** 094/12.2#4 and 094/12.2#5: `strict_required_status_checks_policy: true`; a pull request behind main cannot merge
- **The other:** 094/20.3#15: 'Strict off, Linux-only pull request CI ...' adopted by the operator 2026-12-03 (AGENTS.md also says behind is fine)
- **Proposed:** Strict off is current, and CI-11 says so. Print the full call once, in the merging chapter, with strict false: anyone who runs the old text turns strict back on.

### X-91. ci.yml has a job `app` (window and Tauri bridge) that no clause in this chapter's sources lists; it is required by `ci-gate` and never skipped (on the fast path its steps are skipped and it succeeds).

Chapter: Tests and CI

- **One text:** 094/20.3#4 to 094/20.3#9: the closed job table has no `app`
- **The other:** .github/workflows/ci.yml, job `app`, and the `needs` list of `ci-gate`
- **Proposed:** Add `app` to the CI-6 table as never skipped, and to CI-18 as shortened to nothing on the fast path. Also add it to the job list in ci_gate.sh's self-test.

### X-92. There is no second retry, but `delphi ci why` advises rerunning a test that already failed both tries.

Chapter: Tests and CI

- **One text:** 125/10.2#2: a second failure fails the run; there is no second retry
- **The other:** 135/15.4#7: a test that failed both tries here but is flaky elsewhere: `gh run rerun <run> --failed`, once
- **Proposed:** Keep both if meant: the first is automatic, the second is a person's choice. Say so in one sentence, and have the advice show the assertion first, so that a race made worse by the diff is read and not rerun.

### X-93. Whether `about` is returned to a host by default

Chapter: Search and retrieval

- **One text:** `search_kb` never returns `about/` unless `about: true`; AC-3 says never. [064/5#4, 064/7#3, 064/9#4]
- **The other:** `host.search_kb` and `kb_retrieve` return the `about` zone, in its own group. [109/12#6, 109/12#8]
- **Proposed:** The later operator decision (109/12) wins and the chapter states it. Confirm that agents' and the operator's own search still leave `about` out.

### X-94. Why an agent gets bibliography files instead of summaries

Chapter: Search and retrieval

- **One text:** Reading a summary drops the span to L0 and strips its outbound and mutating tools. [075/2.1#2, 075/4.1#3]
- **The other:** Code comment in retrieval.rs (held_by_default): since specs/145 (GOVERNANCE 4.3, 'Taint gates what leaves') reading untrusted text marks what a span writes and leaves its tools in place; held text is now given to every role by default.
- **Proposed:** Restate the reason under the current taint table, or decide whether the substitution is still needed. RETR-97 leaves out the tool-loss reason.

### X-95. Tier of project files in the index

Chapter: Search and retrieval

- **One text:** `external_untrusted` unless their frontmatter names a tier the daemon wrote. [109/11#6]
- **The other:** Code (kb.rs project_sources and upsert_with): always `external_untrusted`, whatever a file says.
- **Proposed:** Adopt the code's rule: it is simpler, and frontmatter cannot prove that the daemon wrote it.

### X-96. What a project's layer holds

Chapter: Search and retrieval

- **One text:** The project files, and the layer's context and knowledge. [109/11#3]
- **The other:** Code also indexes the layer's `memory/agents`, citing specs/058 section 24.12.
- **Proposed:** Add it from 058, with the own-role-only rule.

### X-97. What a default agent search leaves out

Chapter: Search and retrieval

- **One text:** `external_untrusted` and `federated_peer` are filtered out unless asked for. [004/3.4#2]
- **The other:** Code admits held library text, evidence packs and research material to every role by default (specs/142, 144, 145).
- **Proposed:** State the exceptions from 142, 144 and 145 in RETR-61, or point to the chapter that holds them.

### X-98. Only Markdown is indexed

Chapter: Search and retrieval

- **One text:** [004/3.1#6]
- **The other:** Code also indexes topic pages (`research/pages/<slug>.json`) and other document files in `context` (kb_docs). RETR-11 also says generated pages are never indexed into the ranking corpus [064/8#3], while the topic pages of spec 144 are searchable.
- **Proposed:** Widen the list from the owning specs, and say which generated pages are searchable.

### X-99. Status of spec 031

Chapter: Learning and teaching

- **One text:** The status line in the text says draft (031/0#2)
- **The other:** The file's frontmatter says approved by the operator on 2026-10-26, with OD-1 to OD-6 following the recommendations
- **Proposed:** The chapter treats it as approved; the operator should confirm

### X-100. What happens when a new lesson duplicates an existing one

Chapter: Learning and teaching

- **One text:** Near-duplicate detection is one of the accept checks, and a lesson that duplicates another is refused (129/6#4, 129/16#7)
- **The other:** On overlap the operator may merge or confirm that both stay (129/6#6)
- **Proposed:** Say that overlap stops the accept until the operator merges or confirms both, or give two thresholds

### X-101. The name of the proposal tool and where proposals are stored

Chapter: Learning and teaching

- **One text:** suggest_rule, stored as events in the mission log (031/7.1#36, 031/7.1#39, 031/7.1#54)
- **The other:** GOVERNANCE.md section 7 says proposals go through the daemon's `propose` tool into local/proposals/<mission-id>/
- **Proposed:** Amend the charter text to name suggest_rule and the log

### X-102. Real and synthetic cases reported apart

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/6.1#3 names 'real and synthetic reported apart' as the response to synthetic questions flattering keyword search
- **The other:** kb_eval.rs `score` and `summary` compute and print one set of metrics over all cases of a path and view
- **Proposed:** Report the two kinds apart, as the rule says.

### X-103. Is a dollar budget required before a training run?

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/8#2 and 037/8#5: a budget in dollars is required; the runner never spends before the operator sets a cap
- **The other:** 037/12#37: --no-session-cap drops the session total on purpose, at the operator's choice
- **Proposed:** Keep the later text: the operator gives a budget or says --no-session-cap.

### X-104. Dollars or tokens

Chapter: Experiments, benchmarks and the golden set

- **One text:** 048/2#5: tokens and counts, not money (operator rule)
- **The other:** 037/8#2, 037/12#22, 037/12#31: budgets, call caps and one of the two frontiers are in dollars, though subscription seats report none
- **Proposed:** Move training caps to tokens; show dollars only where a carrier reports them.

### X-105. No gate on a number, but a test fails on a number

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/1.1#4: nothing is blocked for being lower
- **The other:** 140/2.4#5 and 140/5#11: a cargo test, so CI, fails when the repository set falls by more than 0.02 without the baseline file changing
- **Proposed:** Say that the no-gate rule covers the operator's golden set, and that the repository baseline must be changed on purpose, which is always possible.

### X-106. Reports hidden from seats, against retrieval quality shown to agents

Chapter: Experiments, benchmarks and the golden set

- **One text:** 081/1#6: no seat sees any report and none enters a prompt; 081/0#2: no persisted view (draft)
- **The other:** 140/2.6#23 (approved): a persisted view of retrieval quality that an agent's search finds; 140/2.3#3: an agent may run and compare evals
- **Proposed:** Limit the draft conventions to figures about seats, overrides and rules. The approved golden-set text wins where they meet.

### X-107. Status of the training-experiments text

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/0#2: draft; nothing below has run
- **The other:** 037/12#49, 037/12#61, 037/12#62: built, and run live on research and code cases
- **Proposed:** The operator approves it as built, or says what must change.

### X-108. What a solo arm is

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/2#4: one builder (code) or strategist (research) pinned to a model
- **The other:** 037/12#43: one model on every role and tier of the full team
- **Proposed:** Keep as built, and note that a solo arm then does not remove the team, so question 2 (team or model class) needs a true single-seat arm.

### X-109. Which judgement view reaches a judge

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/12#47: an insight reaches a judge only once the operator has written operator_view
- **The other:** dev/train/README.md: each pack ships baseline views in truth/views.toml that reach a judge, labelled as a default the operator has not set, and an operator views file overrides both
- **Proposed:** The operator chooses. If the baseline stays, write it into the rule, and note that views.toml sits outside the verification fingerprint.

### X-110. How the console token reaches a launcher

Chapter: The daemon, one per workspace

- **One text:** Tokens go over the spawn pipe or a TTY challenge, never through the environment or a file (005/2.1#10)
- **The other:** 136/3.1#2 replaces the spawn pipe; spawn.rs puts a one-use attempt secret in a 0600 handoff file, and the hello that presents it gets the console token
- **Proposed:** State the attempt-secret exception in DAEM-20 and cite posture-and-invariants

### X-111. The narrator's method list

Chapter: The daemon, one per workspace

- **One text:** 005/2.1#13 lists observe.diff and not kb.get
- **The other:** NARRATOR_METHODS in server.rs lists kb.get and not observe.diff
- **Proposed:** Take the code's list; the test already pins it

### X-112. Remembering the last workspace

Chapter: The daemon, one per workspace

- **One text:** By default the app does not remember it (130/9#3), and it shows the start screen with several daemons (130/3.2#3)
- **The other:** 136 OD-5 recommends reattaching to the last one (136/9#8); no operator answer is recorded
- **Proposed:** The operator decides; DAEM-65 states the default of spec 130

## Low

### X-113. Whether native_sandbox = "never" and "always" do as named on every carrier.

Chapter: Security posture and authority invariants

- **One text:** 'always' and 'never' do as named, and the receipt is 'off' when disabled [137/8#16, 137/4.3#4].
- **The other:** Codex stays read-only whatever the setting [137/6#5].
- **Proposed:** State the Codex exception in the setting's rule, and say what its receipt shows under 'never'.

### X-114. Who enforces that only the sandbox class runs agent-chosen arguments.

Chapter: Security posture and authority invariants

- **One text:** Acceptance criterion: 'sandboxed is the only class that may run model-chosen arguments' [093/4#4].
- **The other:** The rule is documented in the list's header and not enforced by the test; the class is named 'sandbox' [093/9#3].
- **Proposed:** Keep as a documented (review) rule, as POST-89 states, and list it as prompt-only in context/invariant-enforcement.md.

### X-115. Where Red cards can be approved when away.

Chapter: Approval tiers, cards and answers

- **One text:** Any Red card is done in the console when you next attach [014/8.1#6]
- **The other:** Other Red cards can be approved by reply with step-up [014/7.1#2, 014/10#3]
- **Proposed:** Say 'merges, and Red cards without step-up'.

### X-116. The name of a permission mode.

Chapter: Approval tiers, cards and answers

- **One text:** The modes are `default`, `accept-edits` and `mission-auto` [015/7#3]
- **The other:** A session that was in `auto` stays in `auto` [015/10#2]
- **Proposed:** Use the three names; confirm that `auto` meant `mission-auto`.

### X-117. Whether an API endpoint can serve an authorized run

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/6#14: when a harness seat is refused, the other seat or the API serves the span
- **The other:** 092/6#15: no API key reaches the daemon, so only harness logins can serve an authorized run
- **Proposed:** Keep the later text (UNAT-97).

### X-118. The process limit of an authorized command

Chapter: Headless runs, timers and pre-authorized tests

- **One text:** 092/6#13: the user's current process count plus 512
- **The other:** 092/6#14: a named constant, 256 above the count at launch
- **Proposed:** Keep 256 (UNAT-116) after checking the constant in the code.

### X-119. Whether below-threshold text ever reaches the attended turn's tool-holding process

Chapter: Taint, provenance and launching a turn

- **One text:** 062/6.6#5, 058/24.18#13 and 058/24.18#42: never
- **The other:** 020/11#34 and 020/11#35: a child's result does, and later a read_untrusted answer
- **Proposed:** The later text governs; TAINT-57 and its check are written that way. Withdraw the absolute wording.

### X-120. Tier of seeded release files

Chapter: Taint, provenance and launching a turn

- **One text:** 001/5.1#9: the tier recorded in the signed core-manifest.json
- **The other:** Code: provenance.rs origin_default returns L5 for every file in the release zone
- **Proposed:** Say L5 if every manifest entry is L5; otherwise fix the code.

### X-121. Tainted writes to paths whose default is above L0

Chapter: Taint, provenance and launching a turn

- **One text:** 001/6C#2: refused
- **The other:** 145/2.2#5: allowed and marked
- **Proposed:** 145 names this sentence and replaces it. Written as allowed and marked; TAINT-29 keeps the separate bar on context/domains/**.

### X-122. Approval state of 003-A1, 145-A3 and 145-A4

Chapter: Taint, provenance and launching a turn

- **One text:** Headings: approved by the operator, 2026-12-16, with their words
- **The other:** The bodies end `Needs the cross-family red-team read and the operator's approval` (003/6#2, 145/11#2, 145/12#2)
- **Proposed:** Treated as approved on the quoted words. Confirm that the red-team read of PRs 1261 and 1262 happened.

### X-123. What the permission does to the label.

Chapter: Private, internal and confidential

- **One text:** 121/8#6: the operator lowers an output's label by clearing traits or by the permission
- **The other:** 121/5#8: a document that includes private material by permission keeps the private label
- **Proposed:** Say that only the drop answer lowers the label.

### X-124. Status of the private-read mark spec.

Chapter: Private, internal and confidential

- **One text:** 103/0#2: status draft, it governs only as a proposal
- **The other:** 103/7.1#3 to 103/7.1#9 record the operator's decisions and slices as built; the code in crates/delphi-engine/src/private_read.rs implements the mark
- **Proposed:** Treat it as in force and record the approval when this chapter is approved.

### X-125. The on-demand skill allowlist

Chapter: How the architect, strategist and other roles work

- **One text:** 124/18#6: three allowlisted skills (reading-labels, work-breakdown-structures, critical-path-sequencing)
- **The other:** Code: skills/CATALOG.md lists four in ON_DEMAND_SKILLS, adding load-aware-scheduling; 158/3.2#11 also calls that skill on demand
- **Proposed:** State the allowlist as four in METHOD-6 once checked against crates/delphi/src/lint.rs.

### X-126. The strategist worker's exact tool list

Chapter: How the architect, strategist and other roles work

- **One text:** 124/16.2#2: exactly the three research tools beyond the read tools
- **The other:** Code: agents/strategist/AGENT.md ends every task with record_finding, a write tool from a later spec
- **Proposed:** Reword METHOD-25's check to 'the three research tools and record_finding beyond the read tools', after checking worker_tools.

### X-127. Two approved sections still carry a banner saying the amendment that changes them is proposed.

Chapter: The plugin, the launch path and delphi connect

- **One text:** 'Proposed, not approved: amendment 074-A1' [074/10.2#2, 074/12.4#2]
- **The other:** 074-A1 approved by the operator on 2026-12-16 [074/14#2]
- **Proposed:** The rewrite treats 074-A1 as approved. Remove the banners if the old text stays in use.

### X-128. The Copilot release comparison waits for a live proof that the spec does not record, while the code compares and cites that proof.

Chapter: The plugin, the launch path and delphi connect

- **One text:** Copilot stays as it was until the proof is recorded [074/12.1#6, 074/12.6#11]
- **The other:** crates/delphi-engine/src/mcp_check.rs, check_copilot: proven on Copilot CLI 1.0.123 on 2026-12-12, from 0.7.0 to 0.7.1
- **Proposed:** Record the proof and drop the condition from PLUG-46.

### X-129. The older text says ecosystem/agy is not created until a proof, and that ecosystem/ holds JSON and Markdown only; the repository has ecosystem/agy/delphi with an SVG logo.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [071/3#7, 071/3#8, 071/10#12]
- **The other:** ecosystem/README.md, section Antigravity (spec 147)
- **Proposed:** Add the agy directory to the layout table with a pointer to 'What differs by host', and widen the file types to include the logo.

### X-130. The search directories: the text gives one list for every host; the code omits ~/.claude/local for Copilot and Codex.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/3#10]
- **The other:** crates/delphi/src/connect_cmd.rs, Template.dirs
- **Proposed:** Say that ~/.claude/local is for Claude Code only.

### X-131. The Codex install command: the recorded proof used repository@branch, while the later proof and the code's update refusal use --ref.

Chapter: The plugin, the launch path and delphi connect

- **One text:** [074/10.5#6]: codex plugin marketplace add 'jessevondoom/delphi@main'
- **The other:** [074/12.6#3]: codex plugin marketplace add jessevondoom/delphi --ref v0.7.0
- **Proposed:** Pick one form for all printed text. Both were run; the code prints both in different places.

### X-132. The form of consent.

Chapter: What differs by host

- **One text:** 147/2.7#7: a [Y/n] prompt for the status line, where Enter means yes.
- **The other:** 110/9#5 and 147/2.6#10: a typed yes for other files the operator owns.
- **Proposed:** Use one form for every file the operator owns.

### X-133. What rules/AGENTS.md holds.

Chapter: What differs by host

- **One text:** 147/2.4#7: the brief line, the reflex and REPO_RULES, as output of delphi_md.
- **The other:** Code host_install.rs delphi_md includes the brief line and the reflex but not REPO_RULES.
- **Proposed:** Drop the repository rules from the text: the delphi skill already carries them.

### X-134. Whether a hook resolves mentions in Copilot.

Chapter: What differs by host

- **One text:** 148/3#7 and 148/4#15: a Copilot hooks file ships and prompt-hook output reaches the model.
- **The other:** Code host_install.rs has_prompt_hook is false for copilot, so Copilot's instruction section still says no hook resolves a mention in this host.
- **Proposed:** Reword the sentence for Copilot so that it holds with or without the hook.

### X-135. The shape of incomplete_rows

Chapter: Quota meters and session spend

- **One text:** Unit has one incomplete_rows field per unit (149/10.2#2).
- **The other:** The counts are incomplete_rows.units and incomplete_rows.aic, and they are per group (149/10.2#4, 149/10.9#3, 149/10.9#15).
- **Proposed:** Use one count inside each Unit and one inside each group; drop the dotted names.

### X-136. Whether overage affects routing

Chapter: Quota meters and session spend

- **One text:** extra_usage is shown, never acted on (149/9#3).
- **The other:** Billable overage stops a reached meter from resting the pair (149/5#5, 149/7#11).
- **Proposed:** Say that overage is never bought or switched on, but is read when deciding whether a pair is out.

### X-137. Whether headroom is shown in council_frame with routing off

Chapter: Quota meters and session spend

- **One text:** council_frame and capabilities show headroom beside each seat, with no condition (149/4#12).
- **The other:** advise is what shows headroom in council_frame, delphi quota and the doctor, and with the setting off nothing changes (149/5#3, 149/1#6).
- **Proposed:** Show it always; the setting changes order only.

### X-138. A policy test case that cannot occur

Chapter: Quota meters and session spend

- **One text:** A policy estimate of 89 with rows_reach_limit: true at limit 100 stops and asks (149/10.9#25).
- **The other:** rows_reach_limit is true only when one of the two totals reaches the limit, and the policy estimate is the maximum of those totals, so it would be at least 100 (149/10.5#7, 149/10.5#18).
- **Proposed:** Drop the case.

### X-139. What a Claude host gets

Chapter: Quota meters and session spend

- **One text:** A host with no reader returns freshness: missing and host: unknown (149/10.3#13).
- **The other:** In v1 a Claude host gets unsupported_host with null figures (149/10.3#12, 149/10.10#10), while the shape names claude as a host value (149/10.2#2).
- **Proposed:** Use unsupported_host for every host without a reader, with host set when it is known.

### X-140. Whether the workspace bootstrap runs processes to find tools.

Chapter: The turn loop, context and single-turn calls

- **One text:** T4: 'a lookup, no process is run' (045/3#6)
- **The other:** loopctl has no I/O except the directory listing 'and --version probes, which run through ExecEnv' (045/4#2)
- **Proposed:** Keep the lookup. loopctl.rs looks for the file on the path and runs nothing. Drop the probes wording.

### X-141. Limits per endpoint or per credential.

Chapter: The turn loop, context and single-turn calls

- **One text:** The confirmed limits are 'for each endpoint' (143/8#8)
- **The other:** Keyed by credential, not by endpoint (143/2.3#9, 143/2.3#10)
- **Proposed:** Per credential, as in the later design text; the chapter states that.

### X-142. How often a notice may appear.

Chapter: The turn loop, context and single-turn calls

- **One text:** Once for each cause in a day, across all jobs (143/2.7#4, 143/5#19)
- **The other:** One notice for a job and a cause in a day (143/6.1#7)
- **Proposed:** Per cause across jobs, as in the rule and the test.

### X-143. Which slices must merge before repeats can be skipped.

Chapter: The turn loop, context and single-turn calls

- **One text:** The continuity checks and the trust computation (058/25.2#28, first sentence)
- **The other:** Those two and the settings slice (058/25.4#8, and the default sentence in 058/25.2#28)
- **Proposed:** All three; the chapter states that.

### X-144. Build state of the prompt budget and the heard rule.

Chapter: The Council

- **One text:** Nothing is built [131/0#2]
- **The other:** 099/8.1#6 cites prompt_budget::fit in use; prompt_budget.rs, refusal.rs, ipr.rs and council.rs hold the budget, the task head, the matcher and heard. capabilities.rs still says effective context limits are not probed
- **Proposed:** The chapter treats them as current except the ceiling probe (COUN-81). The reading-only offer (COUN-84), the half-budget retry (COUN-88) and the neutral token-ratio check (COUN-46) were not confirmed in code.

### X-145. Whether a decline may affect a decision.

Chapter: The Council

- **One text:** A decline makes a seat not heard, and below two heard the Council escalates [131/3.4#4, 131/3.4#5]
- **The other:** Comments in refusal.rs and council.rs say the decline check is diagnostic only and is never read by a decision, citing spec 078
- **Proposed:** The approved spec 131 governs; correct the comments.

### X-146. Which linter checks the record.

Chapter: The Council

- **One text:** lint_spec.py rejects a record without the Minority Report [003/4.1#7]
- **The other:** The code uses lint_artifact in council.rs, run by delphi lint
- **Proposed:** Name delphi lint in the chapter once confirmed.

### X-147. When a seat moves to another family.

Chapter: The Council

- **One text:** Only to span two families or when require_families asks [131/7#4]
- **The other:** council.rs also has [seats] spread = all, from spec 132, which moves seats apart when three or more families are usable
- **Proposed:** Add the spread setting here, or cross-reference the chapter that holds it.

### X-148. The closed list of Council states.

Chapter: The Council

- **One text:** Five states [062/7.3#3]
- **The other:** The council_status tool description also has convening, and the tail ends on cancelled [123/7#5]
- **Proposed:** Add convening and cancelled to COUN-10.

### X-149. Caching of the identity check

Chapter: The spec gate and the current set

- **One text:** The result is cached per git directory and HEAD for the daemon's run (070/10#16).
- **The other:** The build takes the later review's finding: no cached negative match (070/10#25). A key on HEAD also misses new refs, though the check reads every ref (070/10#14).
- **Proposed:** Cache positive matches only. The chapter states it that way.

### X-150. Orphan files

Chapter: The spec gate and the current set

- **One text:** The compile fails when an output file has no source (088/4.3#2).
- **The other:** The compile removes the orphan in the same run and only --check names it (088/2#8, 088/14.2#5, 088/15#3). The code does the latter.
- **Proposed:** Remove the orphan from the compile's refusal list and keep it as a finding of --check.

### X-151. Who may read the compiled tree

Chapter: The spec gate and the current set

- **One text:** No code outside the specs commands and their renderer reads the output tree (088/2#7, 088/8#11).
- **The other:** The MCP tools specs_show and specs_list read data/<stem>.json (088/10.3#2, 088/13.2#3).
- **Proposed:** Reword to: no code outside the specs commands, their MCP counterparts and the renderer.

### X-152. Columns of the index

Chapter: The spec gate and the current set

- **One text:** The index has a tier column (088/5#3).
- **The other:** crates/delphi/src/spec_views.rs prints Spec, Title, Status, Group, Supersedes / superseded by and Summary, with no tier.
- **Proposed:** Follow the code; tier is 0 for every spec until stage 2.

### X-153. Builder and spec files

Chapter: Writing and approving a spec

- **One text:** The builder never edits a spec, with no exception (134/2.1#5, 134/2.2#2, 134/2.4#2); step 7 of spec-driven-build still says never edit the spec yourself
- **The other:** GOVERNANCE.md 1.4 and section 2 and agents/builder/AGENT.md section 2 item 6 now allow a daemon-bound commit of the architect's text
- **Proposed:** Keep never authors, rewords or approves here, with the bound commit in host-worker-reach.

### X-154. When to split a spec

Chapter: Writing and approving a spec

- **One text:** A spec that needs a second amendment is split into a new spec unless it says why (133/2.3#3)
- **The other:** Spec 153 itself carries at least amendments A2, A3 and A4 with no stated reason in these sources (153/13#1, 153/14#1)
- **Proposed:** Drop the second-amendment guidance or replace it with rewriting the chapter in place.

### X-155. Whether an ask_family seat is toolless

Chapter: Red-team reads and cross-family review

- **One text:** The seat is offered no tools, whatever its pack lists; `tools_offered` is empty (153/12.3#3, 153/12.4#7, 153/12.4#17; also 135/20.6#5)
- **The other:** `readonly` is the default for every seat (135/21#8, 135/21#12)
- **Proposed:** The later 135-A8 wins and is what the chapter states. Retire the empty `tools_offered` criterion for reading seats.

### X-156. What a failed probe does

Chapter: Red-team reads and cross-family review

- **One text:** A fail drops the CLI version to bridge-only at once (135/14.7#6)
- **The other:** forge_tools.rs comments and constants: a version that failed once is probed once more after 24 hours and a second fail is final; three undecided probes also end in bridge-only
- **Proposed:** Add the retry rule to the text.

### X-157. The `cwd` field of request_review

Chapter: Red-team reads and cross-family review

- **One text:** Required and absolute (135/6.1#4)
- **The other:** The live MCP schema has no `cwd` argument; its description speaks of 'your working directory'
- **Proposed:** Say that `cwd` belongs to the host RPC and is not an argument of the MCP tool.

### X-158. repair-base asks for a confirmation that the spec does not name

Chapter: Merging to main

- **One text:** 094/11.3#22: repair-base makes a branch and opens a pull request, and never merges it
- **The other:** docs/guides/merging-core-changes.md: it asks first (type `repair`, or an agent passes the operator's words)
- **Proposed:** Drop the confirmation; it only opens a pull request, which agents may do freely (094/3.8#2)

### X-159. How a Cargo.lock conflict is settled

Chapter: Merging to main

- **One text:** 094/3.7#5: regenerate the lockfile, never hand-merge
- **The other:** 094/7#9: take the lockfile from the base and build with --locked
- **Proposed:** Pick one; taking the base's file fails with --locked when the branch adds a dependency

### X-160. Two errors in a row: pause or stop

Chapter: Merging to main

- **One text:** 094/3.5#2 and 094/9#3: pause after 2 consecutive errors
- **The other:** 094/3.5#3 and 094/7#5: the session stops on two errors in a row
- **Proposed:** Say stop; no resume is described

### X-161. A second merge is refused at once, or waits

Chapter: Merging to main

- **One text:** 094/22.4#9: a second slice-quote merge is refused at once by slice.lock
- **The other:** docs/guides/merging-core-changes.md: every merge holds the machine's merge lane, and a second one waits up to 3 minutes by default (spec 135 section 19.3)
- **Proposed:** Let the merge lane replace slice.lock if it covers the same span

### X-162. Which runs count towards 'flaky in two runs'.

Chapter: Tests and CI

- **One text:** 125/10.2#4: on main or on any pull request
- **The other:** 135/15.4#7: the last --runs runs on main or this pull request only
- **Proposed:** Let the owner advice in `ci why` say it covers only main and this pull request, or widen its window; `dev/flaky_record.py` covers all recent ci runs.

### X-163. Whether `ci-gate` has a checkout.

Chapter: Tests and CI

- **One text:** 094/12.2#2: it has no checkout
- **The other:** 094/20.3#4: its judgement moves to .github/scripts/ci_gate.sh; the code does a sparse checkout of .github/scripts
- **Proposed:** The later text wins. The chapter leaves out 'no checkout' and keeps the token and third-party limits.

### X-164. The cache path of a run's JUnit report.

Chapter: Tests and CI

- **One text:** 135/15.4#12: <home>/ci/junit/<run>/
- **The other:** header comment of crates/delphi/src/ci_why.rs: <home>/ci/junit/<run>/<attempt>/
- **Proposed:** Take the code's path: a rerun makes a new attempt with other artifacts.

### X-165. Whether an explicit `rerank` argument works in the service

Chapter: Search and retrieval

- **One text:** Reranking is on for an explicit `rerank` argument. [064/3#8]
- **The other:** retrieval.rs sets rerank_weight to 0 on every service search and never loads the reranker.
- **Proposed:** Say that the service never reranks and that only the operator's `kb.search` path does, or build the argument.

### X-166. The `mode` words

Chapter: Search and retrieval

- **One text:** `mode` is `hybrid` or `lexical`. [064/3#7]; `lexical` until the model is ready [064/3#6].
- **The other:** Code also returns `lexical-deadline` and `lexical-warming` (specs/140 section 2.5).
- **Proposed:** Take the four words from spec 140.

### X-167. When a reader reopens

Chapter: Search and retrieval

- **One text:** Only on a schema or model change or an unhealthy connection; a small fixed pool. [064/3#3, 064/3#5]
- **The other:** Code keeps one reader per index and reopens it whenever the generation changes.
- **Proposed:** State the outcome (a committed change is seen by the next search) and leave the mechanism to the code.

### X-168. Whether the read-count event is built

Chapter: Search and retrieval

- **One text:** Nothing is to be built yet; `host_search_kb` appends no event. [080/0#2, 080/1#2]
- **The other:** The daemon already records which entries a host session was shown by `search_kb` (ids only). [109/13.1#3]
- **Proposed:** Check service.rs and mark RETR-103 built or not.

### X-169. Whether arming is needed to accept in the app

Chapter: Learning and teaching

- **One text:** Arming, the hourly limit and the presence proof are retired (129/0#2, 129/6#9, 129/6#14, 129/9#12, 129/18#12)
- **The other:** The older texts still sit in the source and require them (129/6#11, 129/6#12, 129/18#10)
- **Proposed:** Retired text removed; the operator-app label, digest line and one-click unteach kept

### X-170. How exposure randomization is switched on

Chapter: Learning and teaching

- **One text:** Off by default, on per rule with one flag (031/8#4)
- **The other:** A single [learning] setting, on or off (031/3.6#2); the code has the boolean exposure_randomization
- **Proposed:** State the global setting, or add the per-rule flag; the chapter carries both texts

### X-171. What the dismissal hash covers

Chapter: Learning and teaching

- **One text:** A changed source set offers the claim again (083/5#4)
- **The other:** learn.rs computes source_hash from the trigger, the summary and the tier, not from the set of source events
- **Proposed:** Say that changed words or trust offer the claim again, if the code is what is wanted

### X-172. The jury's machinery

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/6.1#2: judged through the Council machinery
- **The other:** 037/12#24: one red-team call per order, not a Council round
- **Proposed:** Keep the single call; the chapter states that.

### X-173. Validate rejects or flags an unverified pack

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/5.2#2: harvest and validate reject an unverified pack
- **The other:** 037/12#4: validate flags it; run refuses it without --allow-unverified
- **Proposed:** Keep the as-built behaviour.

### X-174. The set of arms

Chapter: Experiments, benchmarks and the golden set

- **One text:** 037/2#4, 037/2#5, 037/2#9: nine arms, with solo-gemini-pro and no solo Opus
- **The other:** 037/12#41: ten arms, with solo Opus and Gemini 4 Argon in place of a pro tier
- **Proposed:** Make the definitions file the source and drop the fixed list from the spec text.

### X-175. What the view name 'default' means

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/10#6 and 140/10#7: default is an acting role's default search while the held-text switch is off
- **The other:** kb_eval.rs comment on View::Reading: the switch is on, so every role's default search now matches the reading view
- **Proposed:** Rename the view (for example no-held), or state that the name is historical.

### X-176. The commands' retrieval gate in the finisher: fail or advice

Chapter: Experiments, benchmarks and the golden set

- **One text:** 140/2.4#4: forge finish fails without the runs
- **The other:** 140/2.4#6: the finisher's check stays advice for now
- **Proposed:** Read together: the finisher reports a finding and fails, but no merge gate or CI check does (140/3#4). Say 'advisory for the merge'.

### X-177. The narrator's powers

Chapter: The daemon, one per workspace

- **One text:** Read-only, plus pause and inspect from Step 5 (005/2.1#12)
- **The other:** The narrator socket answers only a fixed list of reads and refuses everything else (005/2.1#13)
- **Proposed:** Drop 'pause and inspect'; the narrator window is frozen

### X-178. The number of sockets

Chapter: The daemon, one per workspace

- **One text:** The daemon listens on two sockets (005/2.1#13)
- **The other:** Five sockets exist: console, narrator, relay, host and app (136/2#3, 136/2#13)
- **Proposed:** Five, as DAEM-2 states

### X-179. How long a launcher waits for a daemon

Chapter: The daemon, one per workspace

- **One text:** 5 s, then the daemon's log is shown (005/2.1#6)
- **The other:** spawn.rs START_TIMEOUT is 15 s for the one starter; 5 s remains READY_TIMEOUT
- **Proposed:** State 15 s for the starter in posture-and-invariants and keep 5 s for the direct path. DAEM-7 applies the 5 s to the direct path by inference

### X-180. The refused console's advice

Chapter: The daemon, one per workspace

- **One text:** 'To watch without typing, use the desktop app' (136/3.2#55)
- **The other:** The app sends turns too (136/13.1#7)
- **Proposed:** Change to 'or use the desktop app'

### X-181. Quoting of the selector

Chapter: The daemon, one per workspace

- **One text:** Each value is quoted in single quotes (136/3.3#7)
- **The other:** The fixed messages (136/3.1#6, 136/3.2#55) and presence.rs leave plain names unquoted
- **Proposed:** Say that a value is quoted when it holds a character the shell treats specially or begins with ~ or -
