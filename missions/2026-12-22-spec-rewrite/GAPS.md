---
id: rewrite-gaps
title: "Questions the specs leave open"
author: orchestrator
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Open questions

What a builder would have to ask, because the old specs do not say.

188 in all.

## Security posture and authority invariants

- **Q-1.** What are the defined answers for a launchd-started daemon with a project in a protected folder, keychain prompts after an update, and a start over SSH or with no GUI session? (137/4.2#14, 137/6#7)
- **Q-2.** What environment do systemd-run --user and setsid each pass? This was never probed. (137/6#6)
- **Q-3.** How long is the start timeout within which the attempt secret is accepted and readiness is awaited? (137/4.2#9, 137/4.2#10)
- **Q-4.** A credential passed at ratification is held only in memory. After a daemon restart by a starter that lacks the variable, is the operator warned that an endpoint that worked is now unusable, beyond the status line? (137/4.1#4, 137/4.1#7)
- **Q-5.** Which display variables does the app need in the daemon's environment? The base list does not name them. (137/4.1#2)
- **Q-6.** What is the size cap on a hook's output, and in what order do several deny hooks run when more than one matches? (018/5#2, 018/4#4)
- **Q-7.** How does a reviewer see the effective policy of Copilot CLI, agy and Codex for a session? If that evidence is rarely available, most parity findings will be open questions. (001/6I#27)
- **Q-8.** What do real CLIs print when they fail and exit 0? The in-band error list is a guess. (093/9#10)
- **Q-9.** Two concurrent harness seats interleave their words in one live string in the console. The console is frozen, so does the app show live text for each span separately? (093/9#7)
- **Q-10.** Has the seven-advisory IMAP TLS exception, with a review date of 2026-11-21, been resolved or renewed? (093/9#8)
- **Q-11.** What does the carrier's network policy have to be for an unattended seat? Delphi leaves Claude Code's default in place and none is stated for agy. (137/4.3#3, 137/6#5)
- **Q-12.** Which spec now carries the rule that operator-driven knowledge reads never count as use? It was waiting for an amendment to spec 080. (093/7#2, 093/9#12)

## Approval tiers, cards and answers

- **Q-13.** Which gates are terminal-only, and how is each one answered? (058/27.3#8, 058/27.2#3)
- **Q-14.** May a relay approve an Amber card that raises trust or creates or matches a standing-policy entry? The excluded classes are given for `tty_confirm` and `run_policy` only. (058/27.3#8, 058/28.2#7, 014/3#3)
- **Q-15.** What is a card's normal timeout, and where is it set? (014/6#3)
- **Q-16.** What exactly do 'similar' and 'this session' cover, and when does each end? The sources say only that their meaning is unchanged. (146/19.1#15)
- **Q-17.** After a wrong authenticator code spends the card code, can the operator still deny by reply, or get a new code? (014/7.1#6)
- **Q-18.** What does the operator see when the relay's limits hold a card back? The sources say it is not sent and times out, not whether anyone is told. (014/4#7)
- **Q-19.** Can provisional decisions be reviewed in the app, or only at the console and shell? (015/4#8, 015/6#4)
- **Q-20.** How are `/ratify`, `/decisions` and `/merge` reached once the frozen console is deleted? (014/8#5, 015/6#2)
- **Q-21.** How much of the live-launch check, which replaced the sticky mark built in #1365, is built? The sources approve it but do not say. (058/28.1#2, 058/28.2#2)

## Headless runs, timers and pre-authorized tests

- **Q-22.** Is rewind built? No source says, and the engine's list of modules shows none named for it (`checkpoint.rs` is the save-point note for a model that ran out). If it is not built, UNAT-48 to 53 need a mark. (008/3#2)
- **Q-23.** Where will `/rewind`, watch warnings and queued watch proposals appear once the console is deleted: the app, `delphi chat`, or both? (008/3#3, 008/2.1#4, 008/2.1#5)
- **Q-24.** Can the app set, list and cancel timers, and can it approve a merge card that a headless run left? The sources name only the console. (017/5#3, 016/3#12)
- **Q-25.** Where do watches live: `.delphi/watches.yaml` in a project, or the workspace home? Who may edit the file? It names a script the daemon runs, so whether it is ratified configuration and whether the script is sandboxed must be settled before the watch is built. (008/2#2, 008/2#3)
- **Q-26.** What happens to events queued beyond `max_wakes_per_day`: do they wake a role the next day, in one batch, or only show to the operator? (008/2.1#6)
- **Q-27.** The checkpoint event names the worktree `ho_0042` while the ref uses `<task-id>`. Which id does a rewind use, and what does `/rewind <seq>` do when several tasks have worktrees? (008/3#2, 008/3#3)
- **Q-28.** Are the per-run and per-mission request limits separate windows, or are all of them counted over the whole workspace, as the amendment literally says? (092/3#3)
- **Q-29.** For a request at `internal_empirical` taint or higher with no symbolic token, what does the operator type, if anything, besides the code? And which entry rule applies when the operator creates a record without a request? (092/3#4)
- **Q-30.** What still writes to the dry ledger and logs `authorization.would_use` now that matching commands really run? If nothing does, remove both. (092/6#14, 092/6#15, 092/10#3)
- **Q-31.** Has the acceptance run of the real binary from an operator's own terminal happened? The sources say it was still to be done. (092/6#7, 092/6#16, 092/10#3)
- **Q-32.** `--budget` takes dollars. Should a mission ceiling for a run on a subscription be a token count or a share of quota? (016/5#2)

## Taint, provenance and launching a turn

- **Q-33.** Which parts of the proven-hook design (record, epoch, one effective gate, shipped setting) are built? The sources only plan them, and this chapter's code reading did not settle it. (058/24.18#6, 058/24.18#7, 058/24.14#330)
- **Q-34.** Are the prerequisites of the architect's cardless spec path (spec 126 A2-S1 to A2-S4) built, so that TAINT-70 is on? (058/24.14#45)
- **Q-35.** Has the slice that lets a read_untrusted answer reach the attended turn (E6-S2) merged? (020/11#35, 020/11#53)
- **Q-36.** The frontmatter author list lacks administrator, assistant, advocate, validator and librarian. May those roles write these files, and under which author value? (001/5#3)
- **Q-37.** How does a Claude release get added to the exact-name table: who checks the evidence, and what does the operator see when a new release is not listed? (058/24.17#4, 058/24.17#7)
- **Q-38.** What does an operator see when a child is refused at launch for starting at L1 or lower? The sources say pointers and a quiet line for reads, but give no text for the refused launch. (058/24.18#12, 009/7C#13)
- **Q-39.** Does a mission's missions/**/findings/** default to L0? The code has it in the same list as research, reports and artifacts; these sources do not name it. (001/6C#2)
- **Q-40.** The publication routes for a spec approval (058/24.16#24 to #36) were dropped here as belonging to approving-a-spec. Check that the chapter carrying spec 126 §15 rule 8 states all three routes, the read-back and the contested entry. (058/24.16#24, 058/24.16#26, 058/24.16#32)

## Private, internal and confidential

- **Q-41.** Which marks do `deny` and `allow` exclude from a prompt? The text names library-private entries, but the masking rule speaks of any mark those values exclude. Do they reach `personal`, `internal` and `confidential`? (141/10#8, 141/5#19, 141/2.4#16)
- **Q-42.** Does an unattributed paraphrase of private material need the ask? Open for the operator. (121/16#4, 121/5#11)
- **Q-43.** Where does the operator approve a marked card, clear a mark or give the private permission once the console is deleted: in the app, in delphi chat, at a terminal, or in a host turn? (103/4.2#7, 103/4.3#3, 103/7.1#11, 121/5#10)
- **Q-44.** What form does the authorization take that lets an agent carry the operator's permission to clear a mark? (103/7.1#8)
- **Q-45.** With the confidential reader grant withdrawn, is a separate refusal of PRD documents and decks still wanted, given the operator's original words that confidential data should not be available for them? The sink table refuses all documents written out, but not their drafting. (121/6#8, 141/8#9, 141/2.4#7)
- **Q-46.** Should a handoff carry the private-read mark of the session that wrote it? Today the reader skips it, and the page and excerpt readers are not marked. (103/7.1#9)
- **Q-47.** Where do `library_private` and `text_held` stand in the visible headline? The sources order only confidential, private and internal; the code in label.rs puts library-private after private and text-held last. (121/8#5, 141/2.2#6)
- **Q-48.** What is the aggregate cap in the `Q` column? The value is set in the held-text rule of another chapter. (141/2.4#2, 141/5#21)

## How the architect, strategist and other roles work

- **Q-49.** The administrator's parliamentarian duty was left open (drop it, or give it a Council seat), with a recommendation to drop it. The charter in the code has dropped it. Did the operator decide? (124/12#4, 124/4#6)
- **Q-50.** The messenger question (shrink to drafting now, or wait for outbound tools) was left open with a recommendation to shrink. The charter in the code has shrunk. Did the operator decide? (124/12#5, 124/4#4)
- **Q-51.** The text that must be word for word in the architect's charter names specs/124 §21, and the larger-rethink record writes '§20 also'. What should they say once the old specs are replaced? The bullet has a byte budget. (124/20.7#5, 124/21.2#11)
- **Q-52.** Where are the read list and the finding ledger stored, and in what format? The orchestrator keeps them, but no path is given. (124/21.1#13)
- **Q-53.** What blocks a custom role from taking a retired ID: only doctor's report, or also the registry when it loads the role? (158/3.3#2)
- **Q-54.** Can earlier 'recurring pattern:' findings be found reliably by design area with the project's search tools? METHOD-58 depends on it. (124/21.9#3)
- **Q-55.** The rule that an unconventional option without a test is flagged names a checklist. Is that the skill's text only, or a check in code? (124/7#6)
- **Q-56.** How should the investigator's fast-triage profile be reconciled with its workhorse tier? The manifest comment says the profile sets only the thinking budget. Is that the answer? (124/4#13, 158/2#4)
- **Q-57.** Three empty words are defined here. The other 18, and the rest of the research result, are not in this chapter's sources. Should METHOD-75 to METHOD-77 move to 'Running a piece of research'? (124/19#2)

## The plugin, the launch path and delphi connect

- **Q-58.** Which hosts does the file-removal procedure apply to: the marketplace hosts, whose files the host's own uninstall deletes, or only the file hosts? (074/14#44, 074/14#36, 074/3#14)
- **Q-59.** How do delivery-manifest.json and operator/<host>-installed.json relate? Both list Delphi's files and hashes for a host. Is one to replace the other? (074/14#18, 074/12.3#7)
- **Q-60.** Which hosts have a file-preserving disable, and a status check that can show a disabled registration? The decision table depends on it, and the sources leave it to the build. (074/14#3)
- **Q-61.** What are the file-count and size limits of the snapshot? (074/14#35)
- **Q-62.** Does a host skip a plugin directory that has no manifest? The text first says that a host which does not returns the choice to the operator, and then says that the condition is closed. (074/14#3)
- **Q-63.** What is the confirmation phrase of --remove? The text says only 'the same consent rules'. The code uses REMOVE <host> <plan-hash>. (074/3#14)
- **Q-64.** Which exit codes does connect return for a refusal, a failure and a partial result? Only exit 1 for an unsafe path is stated; the code uses 2 for a refusal and 1 for a failure or partial result. (074/13.1#3)
- **Q-65.** How long may connect wait for the connections lock? The sources say only that the timeout is unchanged. The code waits 10 seconds and then refuses. (074/14#7)
- **Q-66.** Do the requirements for an installer that edits host files (JSONC-preserving edits, backup, running-process check, Windows paths) bind connect for Codex, Gemini CLI and Antigravity, which does edit host files? (071/6#2)
- **Q-67.** Has a release workflow run moved `stable` yet, and does Codex expand ${HOME} in a plugin's command? Neither proof is recorded. (074/10.5#6, 074/10.5#11, 074/12.6#10)
- **Q-68.** Which files does the refresh of a Codex install made by connect touch, if its AGENTS.md block is report-only and `codex mcp add` is never run? The server entry sits in an operator's config.toml, yet is listed among the files that may be rewritten. (074/12.3#8, 074/12.3#11)

## What differs by host

- **Q-69.** When must the live checks be run again: at each Delphi release, at each host release, or only on a complaint? Nothing says when a recorded result goes stale. (110/5#2, 110/1#8)
- **Q-70.** Why does @delphi not route in Copilot, and which fix is chosen: a code fix or a clause in the instruction text? (148/4#18, 148/4#22, 148/5#5)
- **Q-71.** Copilot has delphi:<role> from the plugin and delphi-<role>-worker from the export. Is one of them to be retired, and should the repository's worker-name rule gain a Copilot clause? (148/3#7, 148/5#4, 148/5#6)
- **Q-72.** What happens in Copilot when both the plugin and the exported files are installed: two hooks, two briefs, two workers per role? (148/3#6, 148/3#7)
- **Q-73.** The Claude Code plugin's hooks run with --host claude-code, also when Copilot loads them. Which host does Delphi then record and answer for? (148/4.0#2)
- **Q-74.** Does the real session brief, not a canary, reach the model in Copilot through the hook in a folder that has a workspace? The hook printed 928 bytes, but no result says the model used them. (148/4#16, 148/4.0#2, 148/5#3)
- **Q-75.** Does Copilot offer MCP roots or substitute ${PWD}? The live probe is pending. (148/3#2, 148/4.0#5)
- **Q-76.** Does a Codex role file run, and does Codex read $CODEX_HOME/agents/? The check stopped on a usage limit and the rules forbid writing to the operator's Codex home. Who may lift that for one probe? (110/8.3#7, 110/8.3#8)
- **Q-77.** What evidence, and whose sign-in, would let Gemini CLI move from unverified to supported? (110/8.1#37, 110/8.2#37)
- **Q-78.** Do session_id and conversation_id fill in for the Antigravity status line once a turn starts? Without them the role cannot be attributed. (147/7#6)
- **Q-79.** What does the operator see when the repository copy of the Antigravity plugin exits 127, or when Delphi is not at ~/.local/bin/delphi? (147/2.4#5, 147/9#12)
- **Q-80.** Is the stored prompt hash meant to resist guessing? Its salt is the session id, which is also in the file's name, so a short prompt could be guessed. (147/2.5#19, 147/3#10)
- **Q-81.** Without the operating system's sandbox, may an unattended Antigravity seat run at all, or is the remaining hook gap accepted? (147/2.2#16, 147/7#3)

## Quota meters and session spend

- **Q-82.** Is a limit for one session, or for a period or the whole workspace? The spend figure covers one host session, but the limit persists in [spend] for later sessions, so each new session starts again at zero against the same limit. (149/10.1#2, 149/10.5#2, 149/10.5#22)
- **Q-83.** What code holds the workspace's spend state and the dispatch slots, and how does a host-run orchestrator reach it, when session_spend is read-only and takes no argument? (149/10.5#19, 149/10.5#15, 149/10.9#11)
- **Q-84.** How is a worker's declared cost expressed in units or AI credits, when worker budgets are set in tokens or not at all? (149/10.5#18)
- **Q-85.** What is the authorised config path for [spend]: is the table ratified, and may the orchestrator write it directly at the operator's words? (149/10.5#15, 149/10.5#22)
- **Q-86.** What did the live Copilot probe find (ancestor, lock behaviour on resume and exit, shared locks)? The choice between lock only and hook fallback rests on it. (149/10.4.1#6, 149/10.8#5, 149/10.11#12, 149/10.11#17, 149/10.11#21)
- **Q-87.** Does a reached meter rest the pair under advise as well as avoid, and does a stale reached reading still count until its resets_at? (149/5#2, 149/5#5, 149/4#10)
- **Q-88.** A Claude meter taken from the last run is stale after 10 minutes, so routing would rarely use it. Is that intended, or should its age limit differ? (149/4#8, 149/4#10)
- **Q-89.** by_worker and by_model entries have no initiator field, yet agent, sub-agent and compaction rows are to be shown under their initiator. Which field carries it, and what do their units show? (149/10.2#2, 149/10.2#4, 149/10.9#2)
- **Q-90.** Where does unavailable_for_host appear in a limit's fields? It is not in the list of breached_unknown_reason values. (149/10.5#6, 149/10.5#10)
- **Q-91.** The agents pane that shows live tokens, the cap meter, and the quiet and loop signals is in the frozen console. Which of these must the app show before ui/ is deleted? (033/3#2, 033/3#3, 033/3#5)

## The turn loop, context and single-turn calls

- **Q-92.** What happens to a handle when the payload store reaches its existing limits before the mission ends? TURN-80 promises both the life of the mission and those limits. (049/2#3, 049/8#2)
- **Q-93.** Which app grants may call session.new and session.context, now that the app replaces the console? The sources give console scope only. (030/3#3, 030/6#4)
- **Q-94.** What are the config keys for argument trimming and for the turns kept intact? The code has [loop] trim_arguments_kb and keep_recent_turns; no source clause names them. Cache accounting, context composition and result handles have no named switch either. (049/2#6, 049/3#3, 049/6#7, 049/8#3)
- **Q-95.** Which files make up the sign-in home's manifest, and was that second rung built? The code read uses the token. (143/2.2#12, 143/7#5)
- **Q-96.** What are the closed names of instruction files and CLI project directories? The sources leave them to the spike; harness_single.rs holds a list of twelve. (143/7#4)
- **Q-97.** What is copilot's exact launch recipe, token variable and setup command? The sources spell out claude only; the config reference has [bridge.copilot] credential and probed, and delphi bridge setup copilot. (143/2.2#3, 143/10#13)
- **Q-98.** Do delphi sessions summarize and the app buttons exist? The sources left some commands to be confirmed at build time, and this was not checked. (143/7#16, 143/2.8#8, 143/2.8#10)
- **Q-99.** Are progressive tools, family overlays, trace review, context composition and result handles built? The sources give approval but no build state, and this was not checked. (045/3#10, 045/3#12, 045/3#13, 049/3#8, 049/3#9)
- **Q-100.** What is the second limit past which old turns become a count, and what are the N recent results that clearing keeps? (030/4.2#4, 045/3#7)
- **Q-101.** Can a provider refuse a Council seat while a bridged call runs on the same account? Unknown; if so, stopping the bridged call is the first thing to add. (143/7#10, 143/9.2#3)

## The Council

- **Q-102.** Should the synthesis seat run without tools, since it reads every seat's Round 2 words? Left as an open decision with a recommendation not to change it. (128/8#3, 128/2~S1-A-seat-that-reads-p#4)
- **Q-103.** Does a seat heard only in Round 1 count toward families and require_families? The text says heard in Round 1 AND Round 2, then adds a round 1 only label; the acceptance check says an unreadable Round 2 does not count. (131/3.4#6, 131/9#10)
- **Q-104.** Should a wider pointer window (up to 1,000 lines, off by default, only when the prompt fits the budget) be offered? Recommended, not decided. (099/8.3.1#3, 099/8.5#10, 099/8.10#3)
- **Q-105.** Should unknown pointer keys ever be refused? Recommended: not now, at most an opt-in strict mode later. (099/8.10#4)
- **Q-106.** What makes an option the one the Council favours, so that followed can be told from escalated_choice? The verdict event has no recommended flag. (078/1#5)
- **Q-107.** Is a daemon event wanted for an operator who declines every option? (078/1#6)
- **Q-108.** How long is a ceiling-probe record trusted? The source says only a time limit like the gate record. (131/8#3)
- **Q-109.** Who answers an operator card raised inside a host's Council that runs headless? The reading-only offer removes the known case (request_research) but the question was left unchecked. (131/8#7)
- **Q-110.** What happens when every tool call of an agy seat is denied because the gate could not be reached? Only a count is recorded; no recovery is defined. (131/8#5, 131/1.1#14)
- **Q-111.** When a console Council asks for more than three seats, which roles may sit beside the default three, and who chooses? (003/4#3)

## The spec gate and the current set

- **Q-112.** What was the verdict of the two-week measurement that decides stage 2? No source records one, and the default when ambiguous is to stop. (088/0#2, 088/11.2~Decisions-for-the-oper#6)
- **Q-113.** How do the compile, the nine groups, the three-digit numbers and the Implements-Spec trailer apply to the rewritten chapters, which are organised by book and chapter and have rule ids such as GATE-1? These rule ids also overlap with the unapproved requirement-id design. (088/2#11, 088/6.1#4, 088/10.4#2, 090/1.1#7)
- **Q-114.** What is the full list of governed paths? The sources name five folders and "the other governed paths". (070/2.1#2)
- **Q-115.** What makes software "non-trivial", so that a builder knows when the gate applies? (070/7a#2, 070/10#35)
- **Q-116.** Is the class check wired into every daemon write? The sources require a write-path classifier, while context/invariant-enforcement.md says the classifier and log are built and the wiring is pending. (070/4#5)
- **Q-117.** Does the [access] parser accept the new key spec_gated_projects, or refuse unknown keys? Can the registry record carry repo_root_commit, and at what cost on a long history? (070/10#61, 070/10#62)
- **Q-118.** Where does the pack loader keep a workspace's ratified GOVERNANCE.md, which the activation check must read? (070/10#59)
- **Q-119.** Can request_help seat the builder role from a host session, and does any host surface other than the brief and specs_status state the rule without its scope? (070/10#60, 070/10#63)
- **Q-120.** How is a requirement id scoped now that every spec number is unique: by stem or by number? It must be settled before stage 2. (088/6#2, 088/11.2#9)

## Writing and approving a spec

- **Q-121.** The rule and verifier judge specs by number (above 153). How are the rewritten, unnumbered chapters and later edits to them judged? (153/1#5, 153/3.6#2, 153/1.2#6)
- **Q-122.** Until the verifier and review tool exist, what exact hand evidence approves a spec above 153? The hand rule is in 153-A2 (section 12.2 item 6), which is not in this chapter's sources. (153/14#24, 153/14#26, 153/13.2#36)
- **Q-123.** Under the approved text, does a waiver without covers_to still hold after the spec is edited? (153/3.4#2, 153/3.4#3, 153/1#5)
- **Q-124.** Does a delta read need its own answered strategist scope seat, or only the red-team seat? (153/3.1#7, 153/3.2#3, 153/7#5)
- **Q-125.** Review ids are the daemon's t_NNNN. If they restart per session as Council ids do, how is red-team:<id> resolved to one record? (153/3.2#2, 133/7#4)
- **Q-126.** The trigger for the deferred structure check was at the latest 2026-12-18. Was the tally written, and who does it now? (133/2.4#2)
- **Q-127.** Which events of a Copilot, agy or Claude stream carry a model id? (153/14#23, 153/14#51)
- **Q-128.** When the only unavailable part is the asker's identity, and the operator has a foreign family configured, is a waiver really the only path until rulings are approved? (153/14#26, 153/13.7#2)

## Red-team reads and cross-family review

- **Q-129.** Which disposition does a finding carry when the host policy is unknown? Every finding must end with one of three dispositions, yet this case is called an open question, which is none of them. (124/22.1#2, 124/22.1#6, 124/22.3#7)
- **Q-130.** Do the secret list, redactor, rubric copies, pinned IDs, `required_eligible` and `rubric_snapshot` apply to request_review as well? The text gives them to ask_family, yet the bundle review they serve may come from either tool. (135/21#20, 135/21#68, 135/21#69, 135/6.2#5)
- **Q-131.** How does a host mark an ask without `diff` as a required review? No field is named, and the live schema has none. (135/21#120)
- **Q-132.** What is `cross_family` when the served model cannot be mapped or is not reported? Only an unknown host family is given `null`. (153/12.2#7, 135/21#27)
- **Q-133.** Where do ratified rubric copies of a project other than the home project live, and how does the operator make them? Until this is defined, no read in another project can count as a required review. (135/21#118, 135/21#108)
- **Q-134.** Does each carrier take an output ceiling at launch, and does any make provider calls with no tool call between them? A per-call reservation cannot see those. (135/21#60)
- **Q-135.** Does agy report the model it served? If not, no agy read can earn cross-family credit. (135/21#58, 135/21#27)
- **Q-136.** Is reading a pull request by number still wanted, given its extra process site and network read? The open question OQ-A6-3 is cited but its answer is not in the sources, and the live tool has no `pr` field. (135/20.6#6)
- **Q-137.** How does an agent state the author's family of a spec when checking that `family_served` differs from it? (153/12.2#21)
- **Q-138.** Does AR-001 still hold if the app's `review` credential becomes reachable by something other than a process running as the operator? The entry assumes not; its revisit event covers only the key leaving the file. (124/22.9#5, 124/22.8#10)

## Merging to main

- **Q-139.** With strict mode off, what stops a hand-made rollup whose history contains a newer base tip but whose tree is the older manifest base plus the constituents? The rebuild compares only trees, and an ancestor manifest base is now accepted, so such a rollup could silently undo what landed in between. The earlier rule (manifest base must be the tip) named this danger. (094/13.14#2, 094/20.2#5, 094/13.3#7)
- **Q-140.** What happens to a conflicting pull request under --by-slice: is it refused, or refreshed and waited for, and does the slice attestation carry over the refresh? (094/22.3#8, 094/22.4#8, 094/20.2#4)
- **Q-141.** What exactly does the ordinary quote check (quote_ok) accept and refuse for one pull request number? The sources only name the function and give the rule for batches. (094/3.2#6, 094/22.2#3, 094/13.2#4)
- **Q-142.** Does cleanup retarget an open pull request that is based on the merged branch, or does it only skip the branch? (094/3.3#6)
- **Q-143.** Is 'dry-run first' in cleanup --merged enforced by the command, or advice? (094/3.3#6, 094/9#4)
- **Q-144.** Who removes the needs-human-review label, and when? (094/3.4#4, 094/3.8#2)
- **Q-145.** Is the size bound of a slice-quote merge exactly 1,200 lines, or approximate, and how are hand-written lines counted? (094/22.12#9, 094/22.12#3)
- **Q-146.** Which merge.method values are allowed, given that rollups and the cleanup proof need merge commits? (094/3.2#7, 094/3.3#4, 094/13.6#3)
- **Q-147.** Was the probe of merge=union ever run? No .gitattributes file exists in the worktree root. (094/21.8#5, 094/21.6#5)

## Tests and CI

- **Q-148.** Which class does `delphi ci why` give a run that holds both a flaky pass and a real failure of another test, and a run that is green apart from a flaky pass? The table order puts `flake` before `failure` and `green`, but its evidence speaks of 'the failing test'. (135/15.4#7, 135/15.4#8, 135/15.4#9, 135/15.4#10)
- **Q-149.** Who watches for tests that are flaky twice, and when? The record is run by hand and files nothing, so rule CI-38 has no trigger. (125/10.2#4, 125/10.8#5)
- **Q-150.** What do `lint`, `deny`, `ui` and `linux-sandbox` each have to run? The sources name the jobs and say when they are skipped, but do not give their contents beyond Clippy and the repository lint. (094/20.3#3, 094/20.3#9)
- **Q-151.** What counts as an outage or a failure when GitHub's own artifact or cache service breaks a step while the status page is green? The code has a case for it (`SERVICE_ERRORS` in ci_why.rs); the text has none. (135/15.4#6, 135/15.4#8)

## Search and retrieval

- **Q-152.** What did the hybrid measurement at depths 50 and 200 show? The rule for hybrid search depends on it, and the code uses 200 for every search. (004/7.7#19, 004/7.7#20)
- **Q-153.** Do the 0.1 (sentence) and 0.15 (any-word) factors multiply when both apply, or does one replace the other? (004/3.5#7, 004/3.7#6)
- **Q-154.** What is the index's file size cap? The sources say only 'the index's present size cap' (code: 512 KiB). The split of very long sections (code: 3,500 characters) is also unstated. (109/11#3, 004/3.2#2)
- **Q-155.** What are the config key and value of the own-project boost? (115/3#4)
- **Q-156.** What are the size of the reader pool and the concurrency limit, and what does a caller see when it is reached? (064/3#3, 064/3#9)
- **Q-157.** Which `summary_target` do the host tools use: summary prose in the `third_party` group, or bibliography files? (075/3.4#2, 109/12.1#3)
- **Q-158.** Is `context/facts` still hidden from `search_kb` after labels replaced exclusion? The decision's list of what stays hidden does not name it, though validated facts are what `verify` should find, and the read-count event carries fact ids. (064/5#4, 109/12#4, 080/1#2)
- **Q-159.** How is a session's memory role decided for `search_memory`, and does it read the role's own private memory or only promoted summaries and the project layer? (064/5#7, 109/2#6, 109/5#2)
- **Q-160.** Does a `confidential` claim cross projects at all? (115/2#2)
- **Q-161.** Is the amendment to the project roots mechanics (062-A4) in effect, and does it change the symlinked-folder case? (064/5#5, 064/9#6)
- **Q-162.** What is the fixed list of executable extensions and refused file names for `scratch/`? (064/6#3)

## Learning and teaching

- **Q-163.** Which parts of spec 129 are built now? The source says nothing is, but the code has the G: grammar, cards in `learn list`, and lesson teach and unteach methods. The chapter marks as unbuilt only what the source lists as not built and the code I read did not contradict. (129/0#2, 129/11#2, 129/11#3, 129/11#4, 129/11#5, 129/11#6)
- **Q-164.** Which training slices after the first two (probe runs, grader calibration, `train propose`, the CI check, delivery in `delphi update`) exist? The as-built record stops before them. (031/7#12, 031/7#13, 031/7#14, 031/7.1#18)
- **Q-165.** What are the numeric limits on unproven connections per peer and for the whole socket? (129/10#2)
- **Q-166.** Can a page rebuild be cancelled when its key is revoked, or does it run to its end? (129/10#3, 129/13#7)
- **Q-167.** How does the drafter mark a goal as a guess, given that the grammar has only `G: <goal>` and `none given`? (129/4#8, 129/4#14)
- **Q-168.** What agreement floor must a model-graded rubric reach, and where is it registered? (031/4.5#3)
- **Q-169.** How is a rule marked `always`, or tagged `security`, so that it is never withheld? The proposal checks look for the word `security`, while exposure speaks of a tag. (031/3.4#4, 031/7.1#45)
- **Q-170.** What does `delphi learn drop` do to a note while the daemon runs, beyond refusing? No daemon method for dropping a staged note is given. (031/7.1#26)

## Experiments, benchmarks and the golden set

- **Q-171.** Which record holds the operator's choice of the warm-up? The spike measured 94.5% of warm searches inside 800 ms, just under the 95% line, where the text sends the choice to the operator. The warm-up is in the code. (140/2.5#7, 140/7#7, 140/8#6)
- **Q-172.** Is a history series per view as well as per path and set version? If so, does the scheduled run score both views, and which view do the health line and the noticeable-change note use? (140/2.6#15, 140/2.6#22, 140/2.6#25, 140/10#9)
- **Q-173.** What are the exact ledger triggers? The text lists manual, scheduled, before and after, but does not say what sets before and after. (140/2.6#5)
- **Q-174.** What happens to handoff and tool-count results: who turns a technique off when it no longer clears the bar, the operator or the code? (048/5#5, 048/10#3, 081/1#2)
- **Q-175.** Are the behaviour suites, the tool-count benchmark and the phase-effort arm built? dev/train/README.md describes harness arms, efficiency columns, handoff fidelity and scripted context retention only. (048/3#6, 048/3#8, 048/3#10)
- **Q-176.** What is the agreement floor below which judged scores are labelled advisory? (037/7#6)
- **Q-177.** Should truth packs R1 to R6 count as verified? The text says the operator had not checked them. (037/12#5, 037/12#7, 037/12#53)
- **Q-178.** Which paths of the repository set does the baseline test cover? The text says recall@10 or nDCG@10 on the set; the committed file holds keyword numbers only, so a fall in vector ranking would pass unseen. (140/2.4#5)
- **Q-179.** The seeded-defect review cases, the routing gate benchmark and pacing by quota window are in dev/train/README.md but in none of this chapter's sources. Which chapter owns them? (048/3#6)
- **Q-180.** Does promoting a statement in the knowledge base already emit an event? (081/4#3)

## The daemon, one per workspace

- **Q-181.** What happens to a claim that carries both take and a generation this daemon knows, while another console holds the seat? No table row fits; seat.rs answers driver_seat_lost. (136/3.2#27, 136/3.2#30)
- **Q-182.** When, and by what switch, does driver_seat_required start being enforced, and how does the daemon know that every open console has the seat release? (136/12.2#3)
- **Q-183.** Which methods exactly are seat-only and which are fenced? The sources list kinds; seat.rs has SEAT_ONLY and FENCED. It leaves task.submit off the seat-only list because delphi run sends it, though 136/12.2#3 names sending a turn as seat-only. (136/12.2#3, 136/8#6)
- **Q-184.** May a client replace an idle daemon of another release by itself? The code does; the sources only say to refuse on a different protocol major and tell the operator to restart. (005/2.1#20)
- **Q-185.** Does the narrator's hello now carry the instance id, so that readers can drop the weaker pid match? (130/2#6)
- **Q-186.** Does a LaunchAgent that runs a one-shot start work at a real login, does bootout behave as assumed on a job that already ran, and does a real Linux user unit start the daemon? The probe comes before the build. (155/11#2, 155/11#3, 155/11#4, 155/11#5)
- **Q-187.** Does the brief's check fit the 400 ms budget on every machine? It was not measured. (155/11#7)
- **Q-188.** Do delphi daemon start and the presence file's update fields (update_available, restart_pending) belong in this chapter's field table? The code writes them; no source clause here names them. (130/2#3)
