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

541 in all.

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

## What the orchestrator may read and plan from

- **Q-41.** Which tier does a file or source trust card offer, who picks it, and what is internal_empirical's reading rule? The text refers to a previous draft that is not in the sources. (058/24.15#67, 058/24.15#72, 058/24.15#75)
- **Q-42.** What is the full layout of the trust cards? The source says 'as the earlier draft'. (058/24.15#156)
- **Q-43.** What does the deterministic routing table contain: which kind, reason and suggested_role lead to which operation? (058/24.15#30, 058/24.19.2#15)
- **Q-44.** Which cost cap, rolling window and tripwire bind findings-driven dispatches? The source points to section 24.10 item 6, which is about explaining a carrier's limit. (058/24.15#31)
- **Q-45.** What happens when the tripwire of 1 in 5 launch cards is crossed: who is told, and what changes? (058/24.8#24, 058/24.20.2#14)
- **Q-46.** Are the amendments this depends on approved: 145-A4 for source trust, the protected policy path of spec 126 rule 8, and the span lock of spec 020? (058/24.15#38, 058/24.15#70, 058/24.15#133, 058/24.15#142)
- **Q-47.** Now that every-turn retrieval is specified, does the pasted project layer stay for read-only spans or give way to pointers? (058/24.12#11)
- **Q-48.** Once a read_untrusted answer reaches the planner, does the reader keep its own right to ask for dispatches, or does only the planner dispatch? Both routes would then act on one read. (058/24.8#15, 058/24.19.2#18, 058/24.20.6#5)
- **Q-49.** What is a 'mission class', and which code assigns it? (058/24.15#44)
- **Q-50.** Which record and which channels authenticate a sender well enough to be a principal, for each channel Delphi has today? (058/24.15#69)

## Private, internal and confidential

- **Q-51.** Which marks do `deny` and `allow` exclude from a prompt? The text names library-private entries, but the masking rule speaks of any mark those values exclude. Do they reach `personal`, `internal` and `confidential`? (141/10#8, 141/5#19, 141/2.4#16)
- **Q-52.** Does an unattributed paraphrase of private material need the ask? Open for the operator. (121/16#4, 121/5#11)
- **Q-53.** Where does the operator approve a marked card, clear a mark or give the private permission once the console is deleted: in the app, in delphi chat, at a terminal, or in a host turn? (103/4.2#7, 103/4.3#3, 103/7.1#11, 121/5#10)
- **Q-54.** What form does the authorization take that lets an agent carry the operator's permission to clear a mark? (103/7.1#8)
- **Q-55.** With the confidential reader grant withdrawn, is a separate refusal of PRD documents and decks still wanted, given the operator's original words that confidential data should not be available for them? The sink table refuses all documents written out, but not their drafting. (121/6#8, 141/8#9, 141/2.4#7)
- **Q-56.** Should a handoff carry the private-read mark of the session that wrote it? Today the reader skips it, and the page and excerpt readers are not marked. (103/7.1#9)
- **Q-57.** Where do `library_private` and `text_held` stand in the visible headline? The sources order only confidential, private and internal; the code in label.rs puts library-private after private and text-held last. (121/8#5, 141/2.2#6)
- **Q-58.** What is the aggregate cap in the `Q` column? The value is set in the held-text rule of another chapter. (141/2.4#2, 141/5#21)

## Roles, manifests and the registry

- **Q-59.** Must the daemon check that the free-text command of propose_admin_action matches its action_type, and that the blast_radius is true? The sources validate paths and taint only, and a mismatched command could reach a Tier 3 action or a target forbidden by ROLE-57. (069/5.2#3, 069/2#7, 069/4.2#6)
- **Q-60.** Has a librarian build trigger already been met (about 150 Markdown files in context/, memory/ and skills/), and who measures it? (013/6#2, 013/6#3)
- **Q-61.** How does the librarian fix frontmatter in files outside its proposed write scope, which covers only index files and its own memory? (013/2#5, 013/2#9)
- **Q-62.** The librarian's display name was decided by the operator on 2026-10-24 (a collective name, 013/8#3). This chapter leaves the name out because of the role-id rule. Where is it recorded until themes/greek carries it? (013/8#3, 013/8#5)
- **Q-63.** How does the orchestrator detect that a topic has drifted: a rule in code or a model's judgement, and at what token cost per turn? Which surface shows the floor once the console is gone? (063/3.3#3)
- **Q-64.** Are the collaboration measures and the single push-back built, and where are the measures shown? (063/4.1#3, 063/4.1#7, 063/6#7)
- **Q-65.** May the operator merge two bundles' domains now (delphi bundle domains)? The default is decided as not merged, but the command's behaviour is not specified. (041/3.2#2, 041/12#6)
- **Q-66.** What happens when several bundles together exceed 24 skills for one role: is the add refused, as for guidance? (041/5.2#2, 041/6#10)
- **Q-67.** The shipped manifests also carry dispatch_when, persona_core and default_tier, which the manifest contract in these sources does not define. persona_core probably belongs to identity-and-display; which chapter holds the other two? (001/2.1#2)
- **Q-68.** Are the ids of the validator and of the execute names part of the manifest contract? execute is described as gates that delphi-core enforces, but docs/reference/execute-names.md says that most names are labels only. (001/2.1#2, 001/2.2#2)

## How the architect, strategist and other roles work

- **Q-69.** The administrator's parliamentarian duty was left open (drop it, or give it a Council seat), with a recommendation to drop it. The charter in the code has dropped it. Did the operator decide? (124/12#4, 124/4#6)
- **Q-70.** The messenger question (shrink to drafting now, or wait for outbound tools) was left open with a recommendation to shrink. The charter in the code has shrunk. Did the operator decide? (124/12#5, 124/4#4)
- **Q-71.** The text that must be word for word in the architect's charter names specs/124 §21, and the larger-rethink record writes '§20 also'. What should they say once the old specs are replaced? The bullet has a byte budget. (124/20.7#5, 124/21.2#11)
- **Q-72.** Where are the read list and the finding ledger stored, and in what format? The orchestrator keeps them, but no path is given. (124/21.1#13)
- **Q-73.** What blocks a custom role from taking a retired ID: only doctor's report, or also the registry when it loads the role? (158/3.3#2)
- **Q-74.** Can earlier 'recurring pattern:' findings be found reliably by design area with the project's search tools? METHOD-58 depends on it. (124/21.9#3)
- **Q-75.** The rule that an unconventional option without a test is flagged names a checklist. Is that the skill's text only, or a check in code? (124/7#6)
- **Q-76.** How should the investigator's fast-triage profile be reconciled with its workhorse tier? The manifest comment says the profile sets only the thinking budget. Is that the answer? (124/4#13, 158/2#4)
- **Q-77.** Three empty words are defined here. The other 18, and the rest of the research result, are not in this chapter's sources. Should METHOD-75 to METHOD-77 move to 'Running a piece of research'? (124/19#2)

## The orchestrator: routing, briefing and delegation

- **Q-78.** For a split inquiry, what are the level, next and answering, and does definition_of_done hold both the five inquiry items and the gate items? (107/11.2#13, 107/11.2#33, 107/11.2#43)
- **Q-79.** The fixed constraint line, the task description and the skill's schema quote section numbers of the old specs (specs/040 §7.2 and §19.2, §11.3). What should those strings say once the rewritten specs replace them? (107/11.2#39, 107/11.2#41, 107/11.2#58, 107/11.4#3)
- **Q-80.** Do the recommendations in 107-A3's decision table stand as decided? The approval of 107-A2 says its table takes the recommendations; the approval of 107-A3 does not. Most are repeated in the body, but the place for working reports is not. (107/11.8#8, 107/11#2)
- **Q-81.** A change request with no build verb, path or inquiry signal ('rename the scheduler', 'remove the legacy fallback') is inferred as analysis and gets no gate line. Should the build verb list grow? (107/11.10#11, 107/7#5)
- **Q-82.** What precision bar does the operator set for adopt_threshold, and on which labelled tasks? 'what pricing strategy should we use for the team plan' ranks the red-team first and does not surface the strategist. (098/8#5, 041/13#5)
- **Q-83.** Which labelled route set must the inquiry rule be re-run on? The text says it was not identified. (107/11.6#49, 107/11.10#4)
- **Q-84.** What must an entry in missions/<active-id>/sessions.jsonl contain for an external consultation, and who writes it when no mission is active or no daemon runs? (077/1#9)
- **Q-85.** What value does tau have, and what recall bar set it? (041/4.2#4)
- **Q-86.** In the daemon's task graph, what happens to gate 3 for a task that is not software, such as a document? (003/3#6, 003/3.1#5)

## Names, badges, headers and personas

- **Q-87.** What name does a one-off agent get when the active theme has no pool? Only `greek` is said to carry one. The code allows a pack without a pool and then gives no name. (087/4#2, 087/6.1#6, 150/2#5)
- **Q-88.** Which form of the line do `delphi chat` and the app show? 'Inside the console' has no `via delphi`, but the shared renderer they must use is Identity::header_block, whose signature always includes it. (087/5.3#3, 087/14.3#9, 087/14.3#12, 087/12.5#2)
- **Q-89.** Where does the operator ratify a theme once the console and its `/theme review` are deleted? (001/6.5#5)
- **Q-90.** Are `ponies` and `adventure` pre-ratified at release? Only the default pack is said to be. (001/6.4#2, 150/2#3)
- **Q-91.** What is the face of an escalated agent? The state is named as static but has no row; the code draws `x_x`. (005a/7#6, 005a/4#10)
- **Q-92.** How long do Surprise and Alarm last, and are they static? (005a/4#9, 005a/4#10, 005a/7#6)
- **Q-93.** What are the crowns of the seven roles added later? The code has them; no text does. (005a/3.2#2, 087/8#7)
- **Q-94.** Do the mascots outlive the frozen console? Their approval-card and agents-table uses are console screens. (005a/5.2#2, 005a/5.3#2)
- **Q-95.** The fixed guidance strings cite `specs/087` and `specs/001`. What should they cite once the rewritten specs replace those files? (087/14.7#2, 087/14.7#3, 087/14.7#4, 087/14.7#6, 087/14.5#12)
- **Q-96.** Which host rules bind a theme pack that Delphi loads but whose assembled persona fails a check? The code leaves the slot empty and says so; no clause states this. (001/6G.1#7, 001/6.4#3)

## Messages between agents and sessions

- **Q-97.** What does `inbox`'s `since` argument take (a `seq`, a time or an envelope id), and can it return messages already read? (001/6H.3#16, 001/6H.3#17)
- **Q-98.** What happens to a `project` send that would pass a cap part-way: is it refused whole, or sent to some receivers? What does it answer when no other session is live? (001/6H.3#13, 001/6H.6#33, 001/6H.6#36)
- **Q-99.** Does the expiry pass ever drop `announced`, `subagent` and `tombstone` rows? Only `sent`, `read` and `expired` are named as dropped, and only `mismatch` and `taint` as kept. (001/6H.4#25)
- **Q-100.** If the daemon never runs, `last_logged_seq` never advances and the expiry pass may drop nothing. Should the store have a size or age limit for that case? (001/6H.4#24, 001/6H.4#25, 001/6H.4#21)
- **Q-101.** `delphi messages` shows refused messages. Which are these: tampered ones only, or also sends refused by a limit or cap? No row kind records a refused send. (001/6H.6#37, 001/6H.13#15, 001/6H.4#3)
- **Q-102.** After a `mismatch` row is written, is the message offered again (and another row written) at the next `inbox`, or never? What does its tombstone change? (001/6H.3#18, 001/6H.4#25)
- **Q-103.** What does `from.role` hold in the envelope when the sender has adopted no role? The field needs a role ID, and display says `role unknown`. (001/6E.2#13, 001/6H.6#31)
- **Q-104.** `delphi messages tombstone --taint <session>` covers one (`host`, `session`), but the argument names only a session. How is the host given when one id exists under two hosts? (001/6H.6#37)
- **Q-105.** Does `to: session:<id>` accept the short id that the brief, the pointer and the relay line show, or only the full id? (001/6H.3#4, 001/6E.4#3, 001/6H.2#33)
- **Q-106.** Which form of record id does `delphi messages --provenance <record>` accept, and do all daemon write handlers store an added `writer` field as it is? (001/6H.6#14, 001/6H.15#41)
- **Q-107.** How is a quote passed to `delphi merge --operator-said` checked against the operator's recorded prompts? A whole-prompt hash cannot check part of a prompt. (001/6H.12#33, 001/6H.9#21)
- **Q-108.** Which variables count as agent-seat variables for the tombstone command? The text points to the probe report and lists none. (001/6H.6#38)
- **Q-109.** Typed messages use `reply_to_seq`, while free-text messages use `in_reply_to` with an envelope id. Should there be one way to thread? (001/6H.17#12, 001/6H.3#30)

## What a role's worker may read and write

- **Q-110.** Where are the base worker policies (126 section 3) for the scout and assistant, and the current tool lists of the administrator, messenger, builder, investigator and writer? The contents list puts worker tool policy in this chapter, but those clauses are not in its sources. (126/14#15)
- **Q-111.** Which hosts, if any, send an authenticated subagent-start event with a per-invocation id on a connection of its own? If none do, propose_spec works only in Delphi-run spans. (126/15#12, 126/15#15, 126/15#107)
- **Q-112.** What is 'the approve step that takes the same words'? No command is named. (126/15#35, 126/17#7)
- **Q-113.** Can the bound commit carry a whole new spec, or only an amendment? The binding names an amendment number, a base blob and an append point. (107/12.2#18, 107/12.2#50)
- **Q-114.** How do request_spec_text and propose_spec relate? Both carry the architect's text into specs, with separate records and rules. (107/12.2#17, 126/15#6)
- **Q-115.** How does a staged amendment become part of its spec: who applies it, with which command, and what clears the untrusted record? (126/15#24, 126/15#53)
- **Q-116.** The commit_spec app action is not approved or built. Does the bound commit wait for it, or start with the terminal act alone? (107/12.2#8, 107/12.2#22)
- **Q-117.** What is the full inventory of direct and derived consumers, and of protected paths? 6a cannot be checked without the second. (126/17#16, 126/19#8, 126/17.2#13)
- **Q-118.** Can the ledger carry a project id and rule type, and can delphi specs compile attach a trust tier? (126/17.2#14, 126/15#107)
- **Q-119.** Does every sandbox backend report its glob-deny support truthfully, and how is that checked? (126/17.2#15)
- **Q-120.** Which git release first honours GIT_NO_LAZY_FETCH, and does --no-replace-objects also disable info/grafts? (157/4#8, 157/14#4, 157/14#6)
- **Q-121.** What must bubblewrap or another Linux backend do to qualify for 6a? No design is given. (126/19.4#2, 126/21.2#10)

## Where agents run, and the MCP server

- **Q-122.** Where do /resume-host, /mcp on and off, the progress tail and the operator's cancel live once the console is deleted? (062/8.3#4, 062/3.4#2, 098/19#8, 098/19#10)
- **Q-123.** Which operator setting includes the operator profile in a host's pack? No key is named. (062/4.2#7, 062/12#10)
- **Q-124.** What do propose_note and handoff_put do with private material, and how does the daemon recognise it when they carry no private field? (098/12#13, 098/12#15)
- **Q-125.** What is the exact concurrence marker accepted for an empty minority report? (072/10#6, 072/8.2#10)
- **Q-126.** Is the list of inside skills final? It was left for the architect and red-team to confirm. (098/3.2#4, 098/14#18, 098/17#4)
- **Q-127.** Is the merge boundary check, with its require_spec_link flag and spec-review lint, still wanted as written now that reviewed_by and lint-checked review evidence exist? (098/10#8, 098/10#11, 098/13.2#3, 098/18#9)
- **Q-128.** Is a reading budget of 60,000 tokens enough for a typical review, and does the 80 percent warning land before the cap? The numbers were to be revisited after a live run. (062/6.5#34, 062/6.5#37)
- **Q-129.** Which hosts tolerate long tool calls or show progress? This was unverified for Copilot CLI, Codex and agy. (062/12#17)
- **Q-130.** Four open questions on the project pointer's session probe: may ping and session_held be one call; does the .open check hold when <home>/run is unreadable to a sandboxed seat; is the 5 s reconnect thread allowed in the carrier sandbox; can a replaced socket reach the wrong process? (062/12#19, 062/12#20, 062/12#21, 062/12#22)
- **Q-131.** What does a single-family Panel mean by foreign, and are the corroboration values calibrated? They were first proposals, not measured. (098/17#11, 098/17#12)
- **Q-132.** Has a downgrade drill or the live trial been run? (098/13.2#9, 098/13.2#13)
- **Q-133.** Council seats, foreign seats and app chat have write behaviour that was never verified in code. Who checks it? (098/23.1#3, 098/23.1#4, 098/23.1#7)

## The plugin, the launch path and delphi connect

- **Q-134.** Which hosts does the file-removal procedure apply to: the marketplace hosts, whose files the host's own uninstall deletes, or only the file hosts? (074/14#44, 074/14#36, 074/3#14)
- **Q-135.** How do delivery-manifest.json and operator/<host>-installed.json relate? Both list Delphi's files and hashes for a host. Is one to replace the other? (074/14#18, 074/12.3#7)
- **Q-136.** Which hosts have a file-preserving disable, and a status check that can show a disabled registration? The decision table depends on it, and the sources leave it to the build. (074/14#3)
- **Q-137.** What are the file-count and size limits of the snapshot? (074/14#35)
- **Q-138.** Does a host skip a plugin directory that has no manifest? The text first says that a host which does not returns the choice to the operator, and then says that the condition is closed. (074/14#3)
- **Q-139.** What is the confirmation phrase of --remove? The text says only 'the same consent rules'. The code uses REMOVE <host> <plan-hash>. (074/3#14)
- **Q-140.** Which exit codes does connect return for a refusal, a failure and a partial result? Only exit 1 for an unsafe path is stated; the code uses 2 for a refusal and 1 for a failure or partial result. (074/13.1#3)
- **Q-141.** How long may connect wait for the connections lock? The sources say only that the timeout is unchanged. The code waits 10 seconds and then refuses. (074/14#7)
- **Q-142.** Do the requirements for an installer that edits host files (JSONC-preserving edits, backup, running-process check, Windows paths) bind connect for Codex, Gemini CLI and Antigravity, which does edit host files? (071/6#2)
- **Q-143.** Has a release workflow run moved `stable` yet, and does Codex expand ${HOME} in a plugin's command? Neither proof is recorded. (074/10.5#6, 074/10.5#11, 074/12.6#10)
- **Q-144.** Which files does the refresh of a Codex install made by connect touch, if its AGENTS.md block is report-only and `codex mcp add` is never run? The server entry sits in an operator's config.toml, yet is listed among the files that may be rewritten. (074/12.3#8, 074/12.3#11)

## What differs by host

- **Q-145.** When must the live checks be run again: at each Delphi release, at each host release, or only on a complaint? Nothing says when a recorded result goes stale. (110/5#2, 110/1#8)
- **Q-146.** Why does @delphi not route in Copilot, and which fix is chosen: a code fix or a clause in the instruction text? (148/4#18, 148/4#22, 148/5#5)
- **Q-147.** Copilot has delphi:<role> from the plugin and delphi-<role>-worker from the export. Is one of them to be retired, and should the repository's worker-name rule gain a Copilot clause? (148/3#7, 148/5#4, 148/5#6)
- **Q-148.** What happens in Copilot when both the plugin and the exported files are installed: two hooks, two briefs, two workers per role? (148/3#6, 148/3#7)
- **Q-149.** The Claude Code plugin's hooks run with --host claude-code, also when Copilot loads them. Which host does Delphi then record and answer for? (148/4.0#2)
- **Q-150.** Does the real session brief, not a canary, reach the model in Copilot through the hook in a folder that has a workspace? The hook printed 928 bytes, but no result says the model used them. (148/4#16, 148/4.0#2, 148/5#3)
- **Q-151.** Does Copilot offer MCP roots or substitute ${PWD}? The live probe is pending. (148/3#2, 148/4.0#5)
- **Q-152.** Does a Codex role file run, and does Codex read $CODEX_HOME/agents/? The check stopped on a usage limit and the rules forbid writing to the operator's Codex home. Who may lift that for one probe? (110/8.3#7, 110/8.3#8)
- **Q-153.** What evidence, and whose sign-in, would let Gemini CLI move from unverified to supported? (110/8.1#37, 110/8.2#37)
- **Q-154.** Do session_id and conversation_id fill in for the Antigravity status line once a turn starts? Without them the role cannot be attributed. (147/7#6)
- **Q-155.** What does the operator see when the repository copy of the Antigravity plugin exits 127, or when Delphi is not at ~/.local/bin/delphi? (147/2.4#5, 147/9#12)
- **Q-156.** Is the stored prompt hash meant to resist guessing? Its salt is the session id, which is also in the file's name, so a short prompt could be guessed. (147/2.5#19, 147/3#10)
- **Q-157.** Without the operating system's sandbox, may an unattended Antigravity seat run at all, or is the remaining hook gap accepted? (147/2.2#16, 147/7#3)

## Role packs, worker files and session hooks

- **Q-158.** Does the reminder line at the 8th prompt name record_finding? 105-A10 adds the call but gives no new fixed string. (105/14#2, 105/5#5)
- **Q-159.** Which hosts and versions have an authoritative mapping for a turn's origin? Until that is probed, every host is unknown. (157/2#7, 157/2#10)
- **Q-160.** Does the operator want the Antigravity gap reminder, and with what gap? (105/15.2#14, 105/15.10#3)
- **Q-161.** When the lines that other chapters add push the brief over 1,500 characters, which parts are dropped first? The code skips plain lines that do not fit, may drop the pointer, and cuts project lines; no source says so. (105/3#2)
- **Q-162.** What bounds replace the three that are held (two skills and the merge, CI and pull request task)? The operator was left to decide. (106/9#25, 106/9#26)
- **Q-163.** Should the two approved AGENTS.md lines still be added? One is on reading one section of a skill at a time, the other on the command-advice hook. Neither is in AGENTS.md now. (106/14.7#4, 106/14.13#6, 106/15.9#6)
- **Q-164.** May the pack builder be fed from an in-memory file set? --against needs that, and it was not checked. (156/10#2, 156/10#4)
- **Q-165.** How does forge preflight treat a pull request that cites no spec and touches only pack inputs? The pack table must not depend on it. (156/10#5)
- **Q-166.** Does the team card in the full pack have a budget? The three limits are checked on the compact pack only. (106/16.1#11, 106/16.1#13)

## Choosing a model, and failing over

- **Q-167.** What wall-clock limit bounds the retries of a 429 or 529 before failover? The source says 'a configured limit' and gives neither key nor default. (002/3.1#6)
- **Q-168.** How much context may a single-family Council vary by temperature, and who sets it? (056/3.4#2)
- **Q-169.** What are the ratified effort ceilings per task kind, and in which file do they live? (056/3.2#2, 056/7#4)
- **Q-170.** How often does the timer refresh the candidate inventory? (056/2.1#3)
- **Q-171.** What counts as nearly exhausted? No threshold is given for a near-cap seat. (056/3.3#3, 056/10#3)
- **Q-172.** Should the lineage of each model be shipped for subscriptions that serve several makers, or must the operator write every lineage key? (035/3#11)
- **Q-173.** What marks a dispatch as carrying a plan and a deterministic gate, beyond a build worktree? The trial of unclassified models relies on it for roles that do not build. (056/2.2#3, 056/7#3, 056/10#6)
- **Q-174.** Are the OpenAI Responses and Local/DeepSeek passes still unbuilt? The source calls them later work, and other chapters cover OpenAI-style APIs as seats. (002/2.1#2)
- **Q-175.** May a Council seat be a reduced model? (035/7#3)
- **Q-176.** Under finish, should a task with a pending write stop at the next approval card? (035/7#4)
- **Q-177.** Is a numeric capability score wanted, to judge 'weaker' between cloud models of the same tier? (035/7#2)
- **Q-178.** Has the operator settled OD-A1 to OD-A3, or do the recommendations stand by default? (056/10.11#9, 056/10.11#10, 056/10.11#11, 056/10.11#12)

## Quota meters and session spend

- **Q-179.** Is a limit for one session, or for a period or the whole workspace? The spend figure covers one host session, but the limit persists in [spend] for later sessions, so each new session starts again at zero against the same limit. (149/10.1#2, 149/10.5#2, 149/10.5#22)
- **Q-180.** What code holds the workspace's spend state and the dispatch slots, and how does a host-run orchestrator reach it, when session_spend is read-only and takes no argument? (149/10.5#19, 149/10.5#15, 149/10.9#11)
- **Q-181.** How is a worker's declared cost expressed in units or AI credits, when worker budgets are set in tokens or not at all? (149/10.5#18)
- **Q-182.** What is the authorised config path for [spend]: is the table ratified, and may the orchestrator write it directly at the operator's words? (149/10.5#15, 149/10.5#22)
- **Q-183.** What did the live Copilot probe find (ancestor, lock behaviour on resume and exit, shared locks)? The choice between lock only and hook fallback rests on it. (149/10.4.1#6, 149/10.8#5, 149/10.11#12, 149/10.11#17, 149/10.11#21)
- **Q-184.** Does a reached meter rest the pair under advise as well as avoid, and does a stale reached reading still count until its resets_at? (149/5#2, 149/5#5, 149/4#10)
- **Q-185.** A Claude meter taken from the last run is stale after 10 minutes, so routing would rarely use it. Is that intended, or should its age limit differ? (149/4#8, 149/4#10)
- **Q-186.** by_worker and by_model entries have no initiator field, yet agent, sub-agent and compaction rows are to be shown under their initiator. Which field carries it, and what do their units show? (149/10.2#2, 149/10.2#4, 149/10.9#2)
- **Q-187.** Where does unavailable_for_host appear in a limit's fields? It is not in the list of breached_unknown_reason values. (149/10.5#6, 149/10.5#10)
- **Q-188.** The agents pane that shows live tokens, the cap meter, and the quiet and loop signals is in the frozen console. Which of these must the app show before ui/ is deleted? (033/3#2, 033/3#3, 033/3#5)

## Access, credentials and the tool bridge

- **Q-189.** Which connectors are built and in use? The sources plan Google first, then Slack and Zoom, but do not say what shipped or whether any probe passed. (010/9#2, 010/10#3)
- **Q-190.** What follows `!` in the app and in `delphi chat`, now that the console that sends shell.run is frozen and due for deletion? (061/6#2, 061/6#5)
- **Q-191.** What class is Zoom's 'create a meeting (Amber)'? A draft must stay private and unsent, and a meeting is a live object at the provider. (010/7.5#3, 010/6#4, 010/6#6)
- **Q-192.** Is the strict profile still wanted? Its key is read and ignored, and the contents list suggests that later text covers the carrier's own sandbox. (009/7#4, 020/3#10)
- **Q-193.** Does the idle kill stay at 5 minutes? config.example.toml has a configurable idle_secs with 900 for agy, which this chapter's sources do not give. The carriers or turns chapter should own the figure. (009/7B#15)
- **Q-194.** What should a Builder do on agy when the project has its own .agents directory? The run is refused, and no way forward is given. (020/8.7#5)
- **Q-195.** How is a query's cost checked for BigQuery: a dry-run size check, or a card that shows the SQL? And does the 3,000-row cap need paging? (010/11.1.2#4, 010/11.1.2#7)
- **Q-196.** For Atlassian: Cloud only or also Server and Data Center, is ?tools=all stable, can the account pin use the profile endpoint, and what does a call cost in Rovo credits? (010/11.1.1#6)
- **Q-197.** What are the default calls per minute, results per call and per-call result size for a connector? They are said to be in the catalog, but the catalog example has no such keys. (010/6#9, 010/8#2, 010/3#3)
- **Q-198.** Can the session-start hook read local/ratified.lock and the ratified copy on every install, and does any pinned key besides [update] require_signed take effect from the live file? (009/10#38)

## The carrier contract and each CLI

- **Q-199.** Did the live re-probe show that the deny rules close the unasked temporary-directory read, or does the fallback (seat outside the temporary directory) apply? (132/17.2#3, 132/17.3#3)
- **Q-200.** Does Copilot's ACP session/new alone cost a premium request? (132/5.2#3, 132/13#5)
- **Q-201.** How long is a conformance record valid? The text says only 'a time limit like the agy gate record'. (132/4.1#6)
- **Q-202.** CLIs ship weekly and an unprobed version drops to L0 and the default budget until the operator runs the probe. Is there a grace period or an automatic re-probe, as the config reference describes for forge review tools? (132/4#12, 046/1#6)
- **Q-203.** Is a premium-request fraction stored as thousandths (premium_milli) or as a float? (132/6.4#2)
- **Q-204.** Who deletes a task's .copilot-home, which holds prompts and tool output, and when? (051/7#10)
- **Q-205.** What happens when a Codex or ACP approval request is never answered? (047/5.1#8)
- **Q-206.** What is the real out-of-quota output of Copilot? (051/6.2#5, 051/6.3#4)
- **Q-207.** Which reason stands behind refusing --ide, --desktop, --dynamic-retrieval and --extension-sdk-path? The sources give none. (046/3.1#21, 051/2.2#27, 051/6.3#2)
- **Q-208.** Do the prompt-echo and token-count problems of Gemini through Copilot make Delphi's own input count zero and trip the truncation check? (132/3#12, 132/13#9)

## The turn loop, context and single-turn calls

- **Q-209.** What happens to a handle when the payload store reaches its existing limits before the mission ends? TURN-80 promises both the life of the mission and those limits. (049/2#3, 049/8#2)
- **Q-210.** Which app grants may call session.new and session.context, now that the app replaces the console? The sources give console scope only. (030/3#3, 030/6#4)
- **Q-211.** What are the config keys for argument trimming and for the turns kept intact? The code has [loop] trim_arguments_kb and keep_recent_turns; no source clause names them. Cache accounting, context composition and result handles have no named switch either. (049/2#6, 049/3#3, 049/6#7, 049/8#3)
- **Q-212.** Which files make up the sign-in home's manifest, and was that second rung built? The code read uses the token. (143/2.2#12, 143/7#5)
- **Q-213.** What are the closed names of instruction files and CLI project directories? The sources leave them to the spike; harness_single.rs holds a list of twelve. (143/7#4)
- **Q-214.** What is copilot's exact launch recipe, token variable and setup command? The sources spell out claude only; the config reference has [bridge.copilot] credential and probed, and delphi bridge setup copilot. (143/2.2#3, 143/10#13)
- **Q-215.** Do delphi sessions summarize and the app buttons exist? The sources left some commands to be confirmed at build time, and this was not checked. (143/7#16, 143/2.8#8, 143/2.8#10)
- **Q-216.** Are progressive tools, family overlays, trace review, context composition and result handles built? The sources give approval but no build state, and this was not checked. (045/3#10, 045/3#12, 045/3#13, 049/3#8, 049/3#9)
- **Q-217.** What is the second limit past which old turns become a count, and what are the N recent results that clearing keeps? (030/4.2#4, 045/3#7)
- **Q-218.** Can a provider refuse a Council seat while a bridged call runs on the same account? Unknown; if so, stopping the bridged call is the first thing to add. (143/7#10, 143/9.2#3)

## The Council

- **Q-219.** Should the synthesis seat run without tools, since it reads every seat's Round 2 words? Left as an open decision with a recommendation not to change it. (128/8#3, 128/2~S1-A-seat-that-reads-p#4)
- **Q-220.** Does a seat heard only in Round 1 count toward families and require_families? The text says heard in Round 1 AND Round 2, then adds a round 1 only label; the acceptance check says an unreadable Round 2 does not count. (131/3.4#6, 131/9#10)
- **Q-221.** Should a wider pointer window (up to 1,000 lines, off by default, only when the prompt fits the budget) be offered? Recommended, not decided. (099/8.3.1#3, 099/8.5#10, 099/8.10#3)
- **Q-222.** Should unknown pointer keys ever be refused? Recommended: not now, at most an opt-in strict mode later. (099/8.10#4)
- **Q-223.** What makes an option the one the Council favours, so that followed can be told from escalated_choice? The verdict event has no recommended flag. (078/1#5)
- **Q-224.** Is a daemon event wanted for an operator who declines every option? (078/1#6)
- **Q-225.** How long is a ceiling-probe record trusted? The source says only a time limit like the gate record. (131/8#3)
- **Q-226.** Who answers an operator card raised inside a host's Council that runs headless? The reading-only offer removes the known case (request_research) but the question was left unchecked. (131/8#7)
- **Q-227.** What happens when every tool call of an agy seat is denied because the gate could not be reached? Only a count is recorded; no recovery is defined. (131/8#5, 131/1.1#14)
- **Q-228.** When a console Council asks for more than three seats, which roles may sit beside the default three, and who chooses? (003/4#3)

## Panels and seats from other families

- **Q-229.** What happens to an abandoned Panel? The sources give no lifetime. The code drops it after six hours and allows 32 across all sessions. (086/9#6, 086/15.1#8)
- **Q-230.** A Panel with two Copilot foreign seats on standing consent, run in parallel, would lose the second as `premium launch unresolved`. Should it wait for the first, or should council_frame avoid proposing two? (104/14#44, 104/14#35)
- **Q-231.** An unresolved entry settled before its charge_by leaves the 24-hour count before its pause ends. Must the ledger keep it for the pause after it stops counting? (104/14#46, 104/14#55)
- **Q-232.** The host probe is said to write its report to docs/reference/ with each release. Which hosts have passed, and where does the server read that so that the card can stop saying 'not yet verified on this host'? (086/9#4, 086/15.2#2)
- **Q-233.** In a Codex project the operator trusts, or from ~/.codex/agents/, are the agent files loaded? (086/3#17)
- **Q-234.** Does every Copilot CLI version and billing plan emit a final premiumRequests reading, and is one tool-less prompt charged exactly its multiplier? If not, the cap pauses after each launch. (104/14#92, 104/14#93, 104/14#94, 104/14#97)
- **Q-235.** Does [bridge.limits] overlap the premium cap? It was not checked. (104/14#95)
- **Q-236.** Is 900 s enough for an agy read of 60 to 112 KB, and do diff batches run in parallel? If they do, the early stop has no effect. (089/19#38, 089/19#40)
- **Q-237.** How does a host with the Panel path pass require_families: a council_open argument, the [seats] key, or both, and which one wins? (091/3#6, 086/6.4#5)

## The spec gate and the current set

- **Q-238.** What was the verdict of the two-week measurement that decides stage 2? No source records one, and the default when ambiguous is to stop. (088/0#2, 088/11.2~Decisions-for-the-oper#6)
- **Q-239.** How do the compile, the nine groups, the three-digit numbers and the Implements-Spec trailer apply to the rewritten chapters, which are organised by book and chapter and have rule ids such as GATE-1? These rule ids also overlap with the unapproved requirement-id design. (088/2#11, 088/6.1#4, 088/10.4#2, 090/1.1#7)
- **Q-240.** What is the full list of governed paths? The sources name five folders and "the other governed paths". (070/2.1#2)
- **Q-241.** What makes software "non-trivial", so that a builder knows when the gate applies? (070/7a#2, 070/10#35)
- **Q-242.** Is the class check wired into every daemon write? The sources require a write-path classifier, while context/invariant-enforcement.md says the classifier and log are built and the wiring is pending. (070/4#5)
- **Q-243.** Does the [access] parser accept the new key spec_gated_projects, or refuse unknown keys? Can the registry record carry repo_root_commit, and at what cost on a long history? (070/10#61, 070/10#62)
- **Q-244.** Where does the pack loader keep a workspace's ratified GOVERNANCE.md, which the activation check must read? (070/10#59)
- **Q-245.** Can request_help seat the builder role from a host session, and does any host surface other than the brief and specs_status state the rule without its scope? (070/10#60, 070/10#63)
- **Q-246.** How is a requirement id scoped now that every spec number is unique: by stem or by number? It must be settled before stage 2. (088/6#2, 088/11.2#9)

## Writing and approving a spec

- **Q-247.** The rule and verifier judge specs by number (above 153). How are the rewritten, unnumbered chapters and later edits to them judged? (153/1#5, 153/3.6#2, 153/1.2#6)
- **Q-248.** Until the verifier and review tool exist, what exact hand evidence approves a spec above 153? The hand rule is in 153-A2 (section 12.2 item 6), which is not in this chapter's sources. (153/14#24, 153/14#26, 153/13.2#36)
- **Q-249.** Under the approved text, does a waiver without covers_to still hold after the spec is edited? (153/3.4#2, 153/3.4#3, 153/1#5)
- **Q-250.** Does a delta read need its own answered strategist scope seat, or only the red-team seat? (153/3.1#7, 153/3.2#3, 153/7#5)
- **Q-251.** Review ids are the daemon's t_NNNN. If they restart per session as Council ids do, how is red-team:<id> resolved to one record? (153/3.2#2, 133/7#4)
- **Q-252.** The trigger for the deferred structure check was at the latest 2026-12-18. Was the tally written, and who does it now? (133/2.4#2)
- **Q-253.** Which events of a Copilot, agy or Claude stream carry a model id? (153/14#23, 153/14#51)
- **Q-254.** When the only unavailable part is the asker's identity, and the operator has a foreign family configured, is a waiver really the only path until rulings are approved? (153/14#26, 153/13.7#2)

## Red-team reads and cross-family review

- **Q-255.** Which disposition does a finding carry when the host policy is unknown? Every finding must end with one of three dispositions, yet this case is called an open question, which is none of them. (124/22.1#2, 124/22.1#6, 124/22.3#7)
- **Q-256.** Do the secret list, redactor, rubric copies, pinned IDs, `required_eligible` and `rubric_snapshot` apply to request_review as well? The text gives them to ask_family, yet the bundle review they serve may come from either tool. (135/21#20, 135/21#68, 135/21#69, 135/6.2#5)
- **Q-257.** How does a host mark an ask without `diff` as a required review? No field is named, and the live schema has none. (135/21#120)
- **Q-258.** What is `cross_family` when the served model cannot be mapped or is not reported? Only an unknown host family is given `null`. (153/12.2#7, 135/21#27)
- **Q-259.** Where do ratified rubric copies of a project other than the home project live, and how does the operator make them? Until this is defined, no read in another project can count as a required review. (135/21#118, 135/21#108)
- **Q-260.** Does each carrier take an output ceiling at launch, and does any make provider calls with no tool call between them? A per-call reservation cannot see those. (135/21#60)
- **Q-261.** Does agy report the model it served? If not, no agy read can earn cross-family credit. (135/21#58, 135/21#27)
- **Q-262.** Is reading a pull request by number still wanted, given its extra process site and network read? The open question OQ-A6-3 is cited but its answer is not in the sources, and the live tool has no `pr` field. (135/20.6#6)
- **Q-263.** How does an agent state the author's family of a spec when checking that `family_served` differs from it? (153/12.2#21)
- **Q-264.** Does AR-001 still hold if the app's `review` credential becomes reachable by something other than a process running as the operator? The entry assumes not; its revisit event covers only the key leaving the file. (124/22.9#5, 124/22.8#10)

## Merging to main

- **Q-265.** With strict mode off, what stops a hand-made rollup whose history contains a newer base tip but whose tree is the older manifest base plus the constituents? The rebuild compares only trees, and an ancestor manifest base is now accepted, so such a rollup could silently undo what landed in between. The earlier rule (manifest base must be the tip) named this danger. (094/13.14#2, 094/20.2#5, 094/13.3#7)
- **Q-266.** What happens to a conflicting pull request under --by-slice: is it refused, or refreshed and waited for, and does the slice attestation carry over the refresh? (094/22.3#8, 094/22.4#8, 094/20.2#4)
- **Q-267.** What exactly does the ordinary quote check (quote_ok) accept and refuse for one pull request number? The sources only name the function and give the rule for batches. (094/3.2#6, 094/22.2#3, 094/13.2#4)
- **Q-268.** Does cleanup retarget an open pull request that is based on the merged branch, or does it only skip the branch? (094/3.3#6)
- **Q-269.** Is 'dry-run first' in cleanup --merged enforced by the command, or advice? (094/3.3#6, 094/9#4)
- **Q-270.** Who removes the needs-human-review label, and when? (094/3.4#4, 094/3.8#2)
- **Q-271.** Is the size bound of a slice-quote merge exactly 1,200 lines, or approximate, and how are hand-written lines counted? (094/22.12#9, 094/22.12#3)
- **Q-272.** Which merge.method values are allowed, given that rollups and the cleanup proof need merge commits? (094/3.2#7, 094/3.3#4, 094/13.6#3)
- **Q-273.** Was the probe of merge=union ever run? No .gitattributes file exists in the worktree root. (094/21.8#5, 094/21.6#5)

## Tests and CI

- **Q-274.** Which class does `delphi ci why` give a run that holds both a flaky pass and a real failure of another test, and a run that is green apart from a flaky pass? The table order puts `flake` before `failure` and `green`, but its evidence speaks of 'the failing test'. (135/15.4#7, 135/15.4#8, 135/15.4#9, 135/15.4#10)
- **Q-275.** Who watches for tests that are flaky twice, and when? The record is run by hand and files nothing, so rule CI-38 has no trigger. (125/10.2#4, 125/10.8#5)
- **Q-276.** What do `lint`, `deny`, `ui` and `linux-sandbox` each have to run? The sources name the jobs and say when they are skipped, but do not give their contents beyond Clippy and the repository lint. (094/20.3#3, 094/20.3#9)
- **Q-277.** What counts as an outage or a failure when GitHub's own artifact or cache service breaks a step while the status page is green? The code has a case for it (`SERVICE_ERRORS` in ci_why.rs); the text has none. (135/15.4#6, 135/15.4#8)

## Claims, preflight, finish and the tracker

- **Q-278.** What exit code does `forge finish --gates` give when a gate fails? The exit table names only drift, tracker findings, usage and generator failures. The code returns 1. (135/5.2#2, 135/14.4#2)
- **Q-279.** `forge finish --body` can reacquire a slice claim that has already expired, and the rollback after a remote refusal can release a claim it did not make. Both need slice claims to have the acquire/renew split and a generation, as keys do. Which amendment does this? (135/22.14#6, 135/22.14#7, 135/22.14#8)
- **Q-280.** The questions on keys (the guard, a shorter life for `fix` and `review`, how the legacy check is run, how a new kind is added) carry recommendations, but the approval does not say they were adopted. The chapter states only what the body of the amendment states. Are the recommendations adopted? (135/22.13#2, 135/22.13#3, 135/22.13#4, 135/22.13#5, 135/22#2)
- **Q-281.** Which chapter owns the guard on where a slice may be claimed (clean checkout, not the default branch, one spec per worktree)? Its clauses are not in these sources; CLAIM-12 states it from the key rules and points to the orchestrator chapter. (135/22.4#12)
- **Q-282.** Is the decided AGENTS.md line on preflight still wanted? It was decided on 2026-12-03 and is not in the present AGENTS.md. (135/15.6#18, 135/15.12#8)
- **Q-283.** Has the live command-choice eval been run? Its README says the live path has not been run. (135/15.6#17, 135/15.7#10)
- **Q-284.** Is the proposed protected approval ledger (spec 126 amendment A2) approved elsewhere? If so, CLAIM-130 and CLAIM-133 need a pointer to it. (135/20.3#8)
- **Q-285.** The documentation fast path decides which gates run, but its list of paths is in spec 094. The chapter Merging to main must carry it. (135/16.4#6, 135/16.5#2)
- **Q-286.** Rules CLAIM-53a to CLAIM-53k carry letters because they follow the key rules. Should the final numbering be made plain? (135/22.4#1)

## Sharing one machine: builds, lanes and worktrees

- **Q-287.** When should an agent use `heavy start` rather than `slot take`? Since every cargo build uses a slot, the sources do not say what heavy work is left for `heavy start`, or what recipe to teach for it now that start-then-register is forbidden for cargo. (135/19.4#2, 135/23.2.1#14, 135/23.2.7#22)
- **Q-288.** May the operator override the band or the cap from chat, and with what command should the agent then act? (135/23.2.7#23, 135/20.2#12)
- **Q-289.** Which release removes `heavy_start_load`, `heavy_pause_load` and the verdict words? 'One release' has no named end. (135/23.2.1#17, 135/23.2.2#11)
- **Q-290.** Where does Delphi look for the legacy BUILD-SLOTS.md, and what exactly is a build line? The sources give no path. The code reads an absolute path from `[forge] legacy_slots_file`, which no clause names, and reads nothing when it is unset. (135/25.2#4, 135/25.2#5, 135/23.6#16)
- **Q-291.** What is the band when the load cannot be read? The code treats it as `api`; no clause says. (135/23.2.2#2)
- **Q-292.** What do `take` and the other register commands do when the process table cannot be read at all? The code changes nothing and exits 4; the sources cover only a single unreadable process. (135/23.2.3#38, 135/23.2.3#68)
- **Q-293.** What does the finisher do when it cannot record a child in `seen` after spawning it? The code fails that gate and starts no later one; no clause says. (135/23.2.5#7)
- **Q-294.** What reason text does a cache show when it was modified too recently, or when a live slot names it? (135/24.10#10)
- **Q-295.** Should the finisher cap test threads (`RUST_TEST_THREADS`, `NEXTEST_TEST_THREADS`) as well as build jobs? The build tracker records it as an open candidate. (135/23.2.5#11)
- **Q-296.** When is `$DELPHI_HOME/merge/slice.lock` dropped, now that the lane exists? (135/19.3#11, 135/19.9#3)

## Running a piece of research

- **Q-297.** Is one claim from a primary source enough to cover a sub-question, or are two claims from two origins always needed? (114/11#2, 114/4#4)
- **Q-298.** Should a strongly overlapping topic be continued by default, or should the run always ask? (114/11#3, 114/3#4)
- **Q-299.** What retrieval score is the bar for strong overlap? The text says only `a set bar`. (114/3#4)
- **Q-300.** Should old pages under local/knowledge/web/ be converted to library sources? (112/10#2)
- **Q-301.** Is refresh_days 90 for all, or set per trusted-list entry? What bounds does config clamp it to? (112/10#3, 112/5#3)
- **Q-302.** Should `delphi research ingest --all --apply` be run once over the existing projects? (113/9#2)
- **Q-303.** When and how may an inside agent search private_text sources? The operator said to revisit it. (119/14#4)
- **Q-304.** Is a session under the private-read mark allowed to receive the plan's queries to run with the host's own tools, and does the reply say so? The text for this is outside these sources. (119/16#3)
- **Q-305.** What does a run do when the validator's check budget runs out with claims unchecked: is it `partial` or `done`? (112/4#5, 066/4#6)
- **Q-306.** Which models the scout can be routed to refuse an 8,000-token output cap was not checked. What should the run do on that refusal? (114/13#5)
- **Q-307.** What does the export default for research mean now that kept text lives in the library and not in knowledge/web/? (028/10.5#5, 028/11.3#5)

## Reaching sources: connectors, triage and failed fetches

- **Q-308.** sources.claims needs an open source card, but the default list mode raises none. How does the operator read a pending host's claims before deciding? (098/20.11#8, 098/22.2#4, 098/20.3#9)
- **Q-309.** The stop rule counts answered cards. How is it applied in list mode, where there are none? (098/20.7#4, 098/22.2#4)
- **Q-310.** What is the closed list of source kinds that trust requires? The sources only point to it (028 section 10.3). (098/20.3#14, 098/20.10#29)
- **Q-311.** What are the values of young_domain_days and burst_hours? The sources only point to 098 section 18. (098/7.6#7)
- **Q-312.** Does [research] recall_max (default 3) still apply now that recall queries are card items in a combined list of 10? And does a recall query cost a search step? (098/20.10#17, 098/20.10#6, 098/20.10#12)
- **Q-313.** Where may a fetch_request card be answered without the app? delphi sources has no command for it, and delphi chat's behaviour is given only for source cards. (098/20.10#21, 098/20.10#24, 098/20.3#27)
- **Q-314.** Can an already-kept page of an observed-only host ever be rechecked on the network, given that a stored citation is not an observation? The 30-day recheck that should catch a trusted host going bad depends on it. (098/20.9#31, 098/20.9#32, 098/20.4#10)
- **Q-315.** Which fetch word stands for a bot challenge? The run-local host stop names one, and the word list has 'cloaked' but no challenge word. (098/20.3#3, 006/8.2#2)
- **Q-316.** Does a plugin worker in Claude Code inherit account connectors, and does ToolSearch work there for deferred connector tools? (126/2#6, 126/11#2, 126/11#3)
- **Q-317.** How does Copilot CLI's tools: array treat a server-wide entry or a denylist? (126/3.5#3, 126/11#5)
- **Q-318.** Can a session-level PreToolUse hook hold connector write tools for one worker? Left to a live check. (126/12#4, 126/13#7)
- **Q-319.** Do items with the 'personal' trait follow private_to_models? The same rule is applied until the operator answers. (098/7.2#2)
- **Q-320.** Source health is approved, but research_health.rs does not exist and research_note.rs still names hosts that produced none. When is it built? The 2,000-record and 64 MiB bounds are guesses to be measured. (006/8.5#2, 006/8.8#6)

## The validator and the confidence ladder

- **Q-321.** How does the operator accept a claim that passed the fact check (`would_ratify`) but has fewer than 5 origins or fewer than 2 trusted sources? One primary source satisfies the fact check but can never make a claim vetted, so in advisory mode it has no stated route to 'accept'. (040/7.2#4, 100/3.2#5, 100/4#3, 100/1#9)
- **Q-322.** What is written, and where, when the operator accepts a vetted claim in advisory mode, given that advisory writes nothing to context/facts? (100/4#5, 100/4#6, 040/15.1#5)
- **Q-323.** Is the error-rate threshold of any use for vetted and batch, when a single false audit already trips the tier at once? What does latching `batch` mean, given that only substantiated and vetted have a described fallback? (100/7.2#3, 100/7.2#4, 100/7.1#3, 100/7.3#3)
- **Q-324.** Are the validator's source list (`[validator.sources]`, `delphi validation sources add`) and the operator's trusted-source list used for `trusted_sources` one list or two? (040/6.1#7, 040/19.3#6, 100/3.1#3)
- **Q-325.** What are the values of the per-mission card cap, the daily background fetch cap, the per-domain rate limit, the capture cap per mission, the claim length cap and the snapshot size cap? (040/7.2#4, 040/18.3#7, 040/20.2#2, 040/20.3#2, 052/3.2#7)
- **Q-326.** Which app or `delphi chat` surface replaces the console's `/validate`, `validation.latch` card and `learn` items once the console is deleted? Both method sets are console scope only. (058/14#3, 040/25#17, 040/25#18, 052/3.3#2)
- **Q-327.** Has Delphi's own Council repeated the stand-in review, and are its four conditions met, so that an automatic path may write validated? (040/24#2, 040/23.8#8)
- **Q-328.** How is a single fact retracted? Only `retract --all` is specified, while the ladder says `retract` works on a batch-accepted fact and that the operator may retract the batch. (040/15.2#4, 100/6#6, 100/7.3#5, 040/7.4#3)
- **Q-329.** What exactly is on the skill's closed list of definitional statements? (040/14#4)
- **Q-330.** What starts the 'validation is the task' exemption, and what stops an orchestrator from declaring it too freely? (040/20.1#4, 040/24#4)
- **Q-331.** Is the default roll-back behaviour before the operator has set a threshold that only hard failures and the operator's word can trip a tier? (100/7.2#3, 100/14#12)
- **Q-332.** Is the Xenia kind for a shared fact `memory` or a new `fact` kind? (040/17.3#4, 040/22#17)

## The library: sources, captures and pictures

- **Q-333.** What are the daily cap on rechecks and the per-host delay, and what are their config keys? (055/3.5#6)
- **Q-334.** What are the default valid_until lengths by kind of source? (055/4.1#2, 055/13#8)
- **Q-335.** What is the closed list of not_kept reasons in the flow summary? (101/3#5)
- **Q-336.** What are the exit criteria that turn the research switches on? They are named and never defined. (101/8#3, 101/8#4, 101/8#5, 101/8#6)
- **Q-337.** May the retraction import read from a URL, and which one? The text allows a pinned download URL but names none, while a test forbids any network connection in that slice. (101/4#4, 101/7#4, 101/12#4)
- **Q-338.** What happens to a daemon capture when the cache is full and everything left in it is exempt (pinned or added by hand)? (142/2.4#4, 142/2.4#5)
- **Q-339.** Should research capture pictures by default? The rule says yes for trusted hosts, while the spec still lists it as an open question for the operator. (118/3#2, 118/10#2)
- **Q-340.** Is 1,600 pixels the right ceiling for the app? Listed as open. (118/4#4, 118/10#3)
- **Q-341.** What is the size cap for a picture, and what are the three licence checks that licence_evidence names? (118/2#2, 118/3#2)
- **Q-342.** The word 'private' covers the operator's private flag, licence-held private_text, library_private and the handling trait personal. Which single field does each outbound check read? (055/3.3#8, 119/3#2, 119/3#5, 142/2.2#14, 142/2.6#8)
- **Q-343.** Does pinning the source keep its raw file as well as its text? (142/2.4#4, 142/2.4#5)

## Pages: search, summary and topic pages

- **Q-344.** Does a construct the parser cannot read (raw HTML, a descriptive image text) fail a topic page, or is it marked or removed? The hard lines do not list it, and the older text rejects it. (144/2.2#10, 144/5#51, 144/13#7)
- **Q-345.** How does the operator ratify a page so that it becomes 'reviewed', and what happens to that state when the page is rebuilt? (144/13#23)
- **Q-346.** How many repeats of a mark class make a staged note? The earlier figure was 3 of the last 10 builds under one writer pack; the trimmed text gives none. (139/11#8, 139/2.7#5, 139/8#10)
- **Q-347.** Is the per-pack outcome history (`local/pages/history.jsonl`, pass rate by pack, the `writer-quality.md` view) dropped by the trimmed version? This chapter reads it as replaced, which also leaves unclear what the app's quality panel shows. (139/11#3, 139/11#9, 139/2.7#2, 139/2.7#4)
- **Q-348.** What mark does a heading that states no fact carry? (144/2.2#11, 144/13#12)
- **Q-349.** What is the per-mission cap on refreshes of summaries, and the byte, line and entry limits on agent proposals? (068/7#5, 068/5#4)
- **Q-350.** Where does the operator answer an attestation card, given that the console card is not built and the console is frozen? (068/6.6#2, 068/9#9)
- **Q-351.** What is the aggregate cap and the content threshold of `citable_text`? The chapter relies on both without a number. (139/2.2#6, 144/2.1#2)
- **Q-352.** When a cited source changes, is the whole topic page due for rebuild, or are only the affected units rechecked, or both? (117/2#4, 139/11#7)

## Search and retrieval

- **Q-353.** What did the hybrid measurement at depths 50 and 200 show? The rule for hybrid search depends on it, and the code uses 200 for every search. (004/7.7#19, 004/7.7#20)
- **Q-354.** Do the 0.1 (sentence) and 0.15 (any-word) factors multiply when both apply, or does one replace the other? (004/3.5#7, 004/3.7#6)
- **Q-355.** What is the index's file size cap? The sources say only 'the index's present size cap' (code: 512 KiB). The split of very long sections (code: 3,500 characters) is also unstated. (109/11#3, 004/3.2#2)
- **Q-356.** What are the config key and value of the own-project boost? (115/3#4)
- **Q-357.** What are the size of the reader pool and the concurrency limit, and what does a caller see when it is reached? (064/3#3, 064/3#9)
- **Q-358.** Which `summary_target` do the host tools use: summary prose in the `third_party` group, or bibliography files? (075/3.4#2, 109/12.1#3)
- **Q-359.** Is `context/facts` still hidden from `search_kb` after labels replaced exclusion? The decision's list of what stays hidden does not name it, though validated facts are what `verify` should find, and the read-count event carries fact ids. (064/5#4, 109/12#4, 080/1#2)
- **Q-360.** How is a session's memory role decided for `search_memory`, and does it read the role's own private memory or only promoted summaries and the project layer? (064/5#7, 109/2#6, 109/5#2)
- **Q-361.** Does a `confidential` claim cross projects at all? (115/2#2)
- **Q-362.** Is the amendment to the project roots mechanics (062-A4) in effect, and does it change the symlinked-folder case? (064/5#5, 064/9#6)
- **Q-363.** What is the fixed list of executable extensions and refused file names for `scratch/`? (064/6#3)

## Agent memory

- **Q-364.** Do candidates, the second-project offer and learn promote honour [workspace] isolated = true? The rule says nothing is ever promoted out, but the later contract does not mention it, and showing an isolated workspace's lesson inside another project would disclose it. (004/5.4#6, 006/7.2#4, 006/7.2#8, 006/7.2#12)
- **Q-365.** How does the operator learn that a rule they just kept is trimmed? A file may hold 6 KB, but the operator scope loads 3 KB and the workspace scope 2 KB. The sources only say every trim is logged. (004/2.2#5, 004/5.2#11, 004/5.2#12, 004/5.2#14)
- **Q-366.** Is the start budget six passages and 4,000 characters, or more? The operator has not decided. (116/13#4)
- **Q-367.** How does the operator undo a mark-wrong, or keep a note again within the 180 days? (116/3#4)
- **Q-368.** Which exact zones are searched at a start? The source says those of today, plus research and provisional notes. (116/4#4)
- **Q-369.** What are the per-task and per-mission caps on captured notes? The source keeps those of today; an observation mentions thirty a mission. (116/2#3, 116/1#3)
- **Q-370.** Can a note in provisional/expired/ or a retired finding be found on purpose, and by whom? (116/2#7, 116/5#5)
- **Q-371.** Does the role librarian, which exists in the bundle crate but not in ROLES, need a lessons file? It is treated as not required. (006/7.8#4)
- **Q-372.** How is the review of a disputed item closed, and does one dispute from each of three agents of the same role count as three? (116/7#3)
- **Q-373.** Is exact-text matching enough to find repeated lessons across projects? A fuzzier match would need its own test against false merges; the candidates list is the place to measure it. (006/7.8#2)

## Learning and teaching

- **Q-374.** Which parts of spec 129 are built now? The source says nothing is, but the code has the G: grammar, cards in `learn list`, and lesson teach and unteach methods. The chapter marks as unbuilt only what the source lists as not built and the code I read did not contradict. (129/0#2, 129/11#2, 129/11#3, 129/11#4, 129/11#5, 129/11#6)
- **Q-375.** Which training slices after the first two (probe runs, grader calibration, `train propose`, the CI check, delivery in `delphi update`) exist? The as-built record stops before them. (031/7#12, 031/7#13, 031/7#14, 031/7.1#18)
- **Q-376.** What are the numeric limits on unproven connections per peer and for the whole socket? (129/10#2)
- **Q-377.** Can a page rebuild be cancelled when its key is revoked, or does it run to its end? (129/10#3, 129/13#7)
- **Q-378.** How does the drafter mark a goal as a guess, given that the grammar has only `G: <goal>` and `none given`? (129/4#8, 129/4#14)
- **Q-379.** What agreement floor must a model-graded rubric reach, and where is it registered? (031/4.5#3)
- **Q-380.** How is a rule marked `always`, or tagged `security`, so that it is never withheld? The proposal checks look for the word `security`, while exposure speaks of a tag. (031/3.4#4, 031/7.1#45)
- **Q-381.** What does `delphi learn drop` do to a note while the daemon runs, beyond refusing? No daemon method for dropping a staged note is given. (031/7.1#26)

## Experiments, benchmarks and the golden set

- **Q-382.** Which record holds the operator's choice of the warm-up? The spike measured 94.5% of warm searches inside 800 ms, just under the 95% line, where the text sends the choice to the operator. The warm-up is in the code. (140/2.5#7, 140/7#7, 140/8#6)
- **Q-383.** Is a history series per view as well as per path and set version? If so, does the scheduled run score both views, and which view do the health line and the noticeable-change note use? (140/2.6#15, 140/2.6#22, 140/2.6#25, 140/10#9)
- **Q-384.** What are the exact ledger triggers? The text lists manual, scheduled, before and after, but does not say what sets before and after. (140/2.6#5)
- **Q-385.** What happens to handoff and tool-count results: who turns a technique off when it no longer clears the bar, the operator or the code? (048/5#5, 048/10#3, 081/1#2)
- **Q-386.** Are the behaviour suites, the tool-count benchmark and the phase-effort arm built? dev/train/README.md describes harness arms, efficiency columns, handoff fidelity and scripted context retention only. (048/3#6, 048/3#8, 048/3#10)
- **Q-387.** What is the agreement floor below which judged scores are labelled advisory? (037/7#6)
- **Q-388.** Should truth packs R1 to R6 count as verified? The text says the operator had not checked them. (037/12#5, 037/12#7, 037/12#53)
- **Q-389.** Which paths of the repository set does the baseline test cover? The text says recall@10 or nDCG@10 on the set; the committed file holds keyword numbers only, so a fall in vector ranking would pass unseen. (140/2.4#5)
- **Q-390.** The seeded-defect review cases, the routing gate benchmark and pacing by quota window are in dev/train/README.md but in none of this chapter's sources. Which chapter owns them? (048/3#6)
- **Q-391.** Does promoting a statement in the knowledge base already emit an event? (081/4#3)

## Records of work, artifacts and documents

- **Q-392.** What does the 90-day history budget do at 90 days? The text says only that the daemon stops adding at the budget; the configuration reference says the age budget deletes nothing and is only counted. (102/7#11, 102/16#9)
- **Q-393.** What is the retention rule for the artifact prompt log? One is required but the policy is deferred. (070/3#7, 102/3.5#2, 102/3.5#5)
- **Q-394.** Which outcome word does artifact.captured carry for a skipped file (excluded name, placeholder, link)? Every skip is to be logged, but the listed outcomes have no word for it, and logging every excluded file could flood the log. (070/9.5#4, 070/9.2#8, 070/9.2#9)
- **Q-395.** Does evicting a copy under store_max_mib write an audit line? artifact.removed is defined beside the count limits, before the size rules; eviction only marks the record. (070/9.3#11, 070/9.3#14)
- **Q-396.** What is the final name of the after-write hook beside the existing post-tool hook on Claude Code's PostToolUse, and how do the two share the event? The current command reference lists post-tool and no after-write. (070/9.13#2)
- **Q-397.** Has the share of tasks that call record_change been measured, and is the fallback needed? (032/7#3, 032/7#5)
- **Q-398.** Has the share of real dissents that yield a usable flip question been measured, so that the field may ship? (084/0#2, 084/7#3, 084/10#5)
- **Q-399.** How is an image file offered to a model that can see images? The text leaves it to a follow-up spec. (095/4#18, 095/11#2)
- **Q-400.** How does a project whose history.off marker is set turn it on again? The text defines the off command and the marker but no on command. (102/7#7, 102/7#8)

## Projects: identity, scaffold, moves and resolution

- **Q-401.** The consent action that gives `pin` rests on spec 120's amendment (PR #1270), which these sources call 'proposed'. Is it approved, and is 'item 3b' of it what enrolls the credential? (062/3.3.1#158, 062/3.3.1#164, 062/3.3.1#192)
- **Q-402.** What can the operator do when the old root exists but is unreadable? The short relink form refuses it, and the long form's list of recoverable cases does not include it. (058/23.2#17, 058/23.3.2#21, 058/23.7#21)
- **Q-403.** What id does a `held:` stamp carry when the folder is held by a malformed marker, which has no id? (058/23.2#25, 058/23.3.1#4)
- **Q-404.** What does `fallback_since` do? The record lists it, but no rule reads or writes it. (062/3.3.1#38)
- **Q-405.** How does a fallback open satisfy Commit's checks (lock held, `.hold` equals the pair) when the process can take no lock? The sources say only that the daemon does everything on its behalf. (062/3.3.1#54, 062/3.3.1#55, 062/3.3.1#75)
- **Q-406.** `delphi workspace set` acts on 'the workspace the entry point is attached to'. How is a terminal attached, and what if `<dir>` belongs to a project of another workspace? (062/3.3.1#138, 062/3.3.1#143)
- **Q-407.** The doctor line points to '§17', a section of an old spec. What should the string point to in the rewritten set? (062/3.3.1#171)
- **Q-408.** When may roots switch from project A to project B? The limit lifts when 'S13a part 5' lands, but nothing in these sources defines part 5 beyond the binding and result rules. (062/3.3.2#13, 062/3.3.2#16)
- **Q-409.** What exactly counts as 'the first time' for the `project init` confirmation, and does a later run that finds new missing paths ask again? (058/5#6)
- **Q-410.** When is `last-seen time` updated, and what reads it? (058/3.1#3)

## The daemon, one per workspace

- **Q-411.** What happens to a claim that carries both take and a generation this daemon knows, while another console holds the seat? No table row fits; seat.rs answers driver_seat_lost. (136/3.2#27, 136/3.2#30)
- **Q-412.** When, and by what switch, does driver_seat_required start being enforced, and how does the daemon know that every open console has the seat release? (136/12.2#3)
- **Q-413.** Which methods exactly are seat-only and which are fenced? The sources list kinds; seat.rs has SEAT_ONLY and FENCED. It leaves task.submit off the seat-only list because delphi run sends it, though 136/12.2#3 names sending a turn as seat-only. (136/12.2#3, 136/8#6)
- **Q-414.** May a client replace an idle daemon of another release by itself? The code does; the sources only say to refuse on a different protocol major and tell the operator to restart. (005/2.1#20)
- **Q-415.** Does the narrator's hello now carry the instance id, so that readers can drop the weaker pid match? (130/2#6)
- **Q-416.** Does a LaunchAgent that runs a one-shot start work at a real login, does bootout behave as assumed on a job that already ran, and does a real Linux user unit start the daemon? The probe comes before the build. (155/11#2, 155/11#3, 155/11#4, 155/11#5)
- **Q-417.** Does the brief's check fit the 400 ms budget on every machine? It was not measured. (155/11#7)
- **Q-418.** Do delphi daemon start and the presence file's update fields (update_available, restart_pending) belong in this chapter's field table? The code writes them; no source clause here names them. (130/2#3)

## The app's boundary, key and grants

- **Q-419.** Does a retry that the operator confirms bypass the waits of APPB-81 (10 minutes after a failure, one an hour), and where is it confirmed? (120/14#48, 120/13.2#8)
- **Q-420.** When does the caller want the status exit, and so set DELPHI_STATUS_EXIT=1? (120/14#7)
- **Q-421.** What does enrollment in the app do on a home with no second factor set up? (120/15#4, 120/15#71)
- **Q-422.** Under which list or grant does app.pin_remove sit? (120/15#10, 120/15#84)
- **Q-423.** How many unproven connections may one peer, and the whole app socket, hold? (120/3#5)
- **Q-424.** Is the app now covered by the workspace's dependency policy and CI, given that a release carries it? The source says 'until a later spec brings it into a release'. (111/3.1#2)
- **Q-425.** May the merge drop an ambiguous key automatically, or should the cutover pause for the operator? Should a key paired in the gap become a pending pairing request? (120/11#15, 120/15#176, 120/15#180)
- **Q-426.** Are `read` and `request` the right grants at terminal pairing, and is 180 days the right expiry? (120/11#2, 120/11#3)
- **Q-427.** Can a legacy daemon that starts while the old path is absent write something other than a plain file there? (120/11#5)
- **Q-428.** Can keys-restore tell an agent seat from a terminal as reliably as the other app commands? (120/11#6)
- **Q-429.** How do the cutover and the order of rmdir behave on Linux? (120/11#7)
- **Q-430.** Does any reader list local/missions/<id>/ and trip on an event-ids file? (120/11#8)
- **Q-431.** Can a mission be deleted while its audit entry is pending? (120/11#9)
- **Q-432.** Are the NNNNNN.jsonl segment numbers claimed with create_new, and so safe against two appenders? (120/11#10)
- **Q-433.** Is `.save(` the only spelling that the source scan must catch? (120/11#11)
- **Q-434.** Can the log of a mission whose daemon is not running be read for the duplicate check without its lock? (120/11#13)
- **Q-435.** Can a legacy revoke in the gap between the retirement and the mkdir ever succeed? (120/11#14)
- **Q-436.** Is a daemon's transact called often enough to publish deferred audit promptly? (120/11#17)
- **Q-437.** Do paired_at and last_used survive the merge unchanged? (120/11#18)
- **Q-438.** Must the .retired* files be kept past done for forensics? (120/11#19)
- **Q-439.** Can an updater print its `verified:` lines without breaking the older parse of the Installed line? (120/14#3)

## Driving work from the app

- **Q-440.** What happens to open cards when the daemon shuts down: are they denied, and what does the operator see? The sources say only that they end as the shutdown ends them today. (138a/2.3#3, 138a/8#5)
- **Q-441.** What replaces the three dots when a task fails, is cancelled, is blocked or ends with no answer? (138a/13.4#4, 138a/13.4#5)
- **Q-442.** May the operator send a second turn into a mission while the first is still running, and what history does the second task then get? The sequence rule orders the sends but does not say. (138a/13.2#5, 138a/13.2#8)
- **Q-443.** Which control in the app cancels one mission's tasks? The method takes a mission, but only Stop, Stop all and Stop workspace are described. (138a/13.2#11, 138a/2.3#4)
- **Q-444.** MISSION_BUSY has three meanings: the lock timed out, tasks are running, or a task did not end. Which field tells the app which one to show? (138a/15.3#20)
- **Q-445.** If cancel_running cancels some tasks and one does not end within 30 seconds, the close is refused. What is the operator told about the tasks already cancelled? (138a/15.3#20)
- **Q-446.** Where does the daemon choose its default mission, and what does its choice do today when several exist? The builder is told to find out. (138a/15.3#36)
- **Q-447.** What does mission_hash cover, so that a builder knows when a drawn mission counts as changed? (138a/15.2#5)
- **Q-448.** Is the split between 'no daemon' and 'connecting' (DRIVE-94, slice K3) built, and does the test of private text in unflagged reads (F5) exist? A comment in app/src-tauri/src/bridge.rs still speaks of a first draw that waits on 'Looking for the daemon'; the rest was not checked. (138a/14.9#5, 138a/14.9#12)
- **Q-449.** How does a hidden window stay current on Linux, where App Nap does not exist and nothing was measured? (138a/6#24, 138a/8#2)
- **Q-450.** Who reads the forecast due on 2027-01-15, and where is the result written? (138a/2.7#5)

## The app's other actions and hardening

- **Q-451.** Are Build and Quarantine still to be built in the app? Neither method is in the gate file, and these sources record no decision to keep them at a terminal. (138b/2.2#50, 138b/3#10, 138b/5#11)
- **Q-452.** Claim reviews also offer check and confirm, and staged notes check and promote. Which method or surface answers those from the app? (138b/15.1#5, 138b/15.1#6)
- **Q-453.** What deadline does a nonce have when its item has none? The code uses one hour; the text gives no value. (138b/2.5#8)
- **Q-454.** What form will allow a pin of a passage, an Encyclopedia page or typed text, and what is each bound to? (138b/16.1#12)
- **Q-455.** What should a timer set from the app do when the seat changes hands or the app reconnects? Timers stay out of the app until this is decided. (138b/17.2#5)
- **Q-456.** Does frame-ancestors take effect in the injected policy on macOS and Linux? (138b/2.5#3, 138b/8#5)
- **Q-457.** May the budget display in Settings show dollars? The existing display was left as it is until a decision in spec 151. (138b/18.2#13)

## Settings and ratification in the app

- **Q-458.** How does a key with `ratify` but not `private` name a target such as connectors.<name>.x, when the read gives only an ordinal and the preview takes a dotted key? (138b/20.2#30, 138b/20.2#35, 138b/20.16#9)
- **Q-459.** Which live keys does the later erratum (E3) name? Its text is not in the sources, and the rest of the live keys stay `shown` until it exists. (138b/20.5#206, 138b/20.15#11)
- **Q-460.** Which are the 'named Red keys' of [research]? The table points at a row of an earlier table that is not in the sources. (138b/20.5#200)
- **Q-461.** Which keys are on the `personal` list? The text extends a list it calls '§20.2's list', and that list is not given. (138b/20.2#32)
- **Q-462.** Who pushes the ratify/<preview_id> branch and opens the draft pull request? The decision (OD-A8-1) is referred to but not in the sources. (138b/19.9#10, 138b/20.7#9)
- **Q-463.** Which commits are unbound? Every apply from the app has a request, and no source names a caller that commits without one. (138b/20.17.4#3, 138b/20.17.3#10)
- **Q-464.** What does a bound apply reply when its forward cleanup keeps failing, and after how many tries? ratify_indeterminate is implied but not stated. (138b/20.17.4#7, 138b/20.17.6#25)
- **Q-465.** Should the remedy's deferral to a running daemon now be removed? It was to be kept only until the one-writer slice merged, then removed with a test. The code for that slice is present. (138b/20.17.7#2, 138b/20.17.7#3, 138b/20.17.7#4, 138b/20.17.8#8)
- **Q-466.** Which pruning policy does the operator choose for receipts? The code uses the working answer. (138b/20.17.8#4, 138b/20.17.8#11)
- **Q-467.** Which live keys take effect at once and which only at the next start? The inventory's takes_effect is left to what the code does. (138b/20.13#2)
- **Q-468.** Do older readers of ratified.lock ignore the validator_migration entry? (138b/20.13#8)
- **Q-469.** What is the size limit past which the ledger's window counts become `unavailable`? (138b/20.13#5)

## Screens: chat, decisions, councils and work output

- **Q-470.** How is a real system notification raised for Red items: a new dependency, or the system API from a bundled app? The operator has not decided. (138b/19.17#17, 138b/19.17#30)
- **Q-471.** Which spec builds the "verdict followed" read that the Decisions row for `Choose & Follow` needs? (151/10.4#2, 151/10.6#3)
- **Q-472.** Does the app offer the typed answer in the operator's own words (READ AS and Confirm), or does that exist only in the console that will be deleted? (044/6.3#2, 138b/19.5#2)
- **Q-473.** Does the app offer ticks and batch acceptance, beyond "Keep all" on grouped notes? If not, the tick rule loses its only user when the console goes. (044/5.4#2, 138b/19.5#6)
- **Q-474.** Which read serves the bytes for image, PDF, deck and HTML previews in Work Output, under which grant? `app.outputs_list` is described as a list only. (138b/19.8#3, 138b/19.8#4, 151/11.5#14, 151/11.5#23)
- **Q-475.** What are the number ranges and title words that map a spec to an area? The map is only said to be listed in a pull request, and a renumbered or rewritten spec set would break it. (138b/19.8#6)
- **Q-476.** What does the Mission Notebook look like now that missions are chapters of History: a separate view, or the expanded chapter? (138b/19.7#5, 151/2.3#7)
- **Q-477.** What does "Later today" mean late in the evening? It is fixed at 4 hours, which can fall on the next day. (138b/19.17#6)

## delphi chat and retiring the console

- **Q-478.** The ledger lint reads each row's allowed statuses from the text of specs/146 (section 5.1 and 12.2). What does it read once this chapter replaces that spec, and in what table form? (146/12.8#28, 146/12.8#45)
- **Q-479.** What do --plain, --inline and --no-mouse do before R1? The text covers only the release after R1. The code still opens the inline console for --inline. (146/2.2#20, 146/11#5)
- **Q-480.** Is a chat prompt containing @<kb pointer> resolved by the daemon as the console's cite is? (146/12.5#43, 146/12.4#16)
- **Q-481.** How does chat read the current mission budget for the pipe comparison: session.snapshot or settings.get? Only the refusal when it cannot read it is decided. (146/12.5#44)
- **Q-482.** Which ledger rows are closed today, and are G3 and G4 built? The sources do not say. G1 and G2 are in the generated command reference; the ledger was not opened for this chapter. (146/17.3#5, 146/17.3#6, 146/17.3#7, 146/12.3#15)

## Frozen: the console and narrator windows

- **Q-483.** After ui/ is deleted, does anything still read thread names? If the app does not, are name_thread, its reminder slice and its metrics kept or removed? (005g/4#2, 005g/4#6, 005g/0#1)
- **Q-484.** The inline console's design was never recorded as approved in its own right, though approved texts keep it as the fallback. Does it stay after ui/ is deleted, or does the new delphi chat replace it? (005c/0#2, 005d/0#2)
- **Q-485.** observe.state was described as part of a 12-method read-only allowlist, and observe.diff was removed later. Where is the current allowlist stated? (005d/8#3, 005g/6#2)
- **Q-486.** The left deck changed from activity to knowledge, but no source here gives the title-row name of the new pane. The code uses 'knowledge'. (005g/6#2, 005e/10.2#2)
- **Q-487.** The full-screen console was never checked by a person on Terminal.app, iTerm2, Ghostty, tmux or ssh. Is that check still wanted for code due for deletion? (005d/9#2, 005f/11#2)

## Frozen: links, panes, search pages and rendering

- **Q-488.** Which chapter owns the parts that outlive ui/: the knowledge API, kinds and trust words, the index of PDF and media files, the browser handoff, the picture decoders, 'delphi tools' and monitor.alert? Recommended: retrieval for the first three, screens for the handoff and pictures, quota-and-spend or work-records for the last two. Until they move, deleting this chapter with ui/ would delete live rules. (028/6a#3, 043/4.1#2, 043/6.1#2, 043/6.3#2, 029/10.1#3, 034/5#11)
- **Q-489.** Are Summarize for me, more like this, 'o' and 'c' cancelled, or do they move to the app? ui/src/archives.ts has none of them, and the freeze forbids new keys in the console. (043/11#6, 028/4#5, 043/3.5#2)
- **Q-490.** Is the index of PDF, DOCX, EPUB and media files built? The sources give no state for it, and the code read did not settle it. (043/11#4, 043/6.1#2)
- **Q-491.** Does 'delphi kb search --online' still have a purpose now that the web is reached only through expand mode? The clause that names it says online mode was not built. (028/6#3, 028/0#3, 043/1.1#3)
- **Q-492.** Should 'memory' be a chip by default? A yes was recommended and never settled; the code shows it. (043/12#2)

## Releases, install and update

- **Q-493.** Is 006-A7 built anywhere? install.sh, the header of self_install.rs and the start of selfupdate.rs do not carry it; the workspace refresh, exit handling and lock code were not read. The state note in section 9 needs a check. (006/9#2, 006/9~A7-6-v4-install-sh#4)
- **Q-494.** How do generations (`gen/<id>`, `current`) relate to `base/`, `core/` and `local/ratified/`? Does a generation replace `base/`, and which of them is the pack? (006/9~A7-8-v4-Workspace-refr#3, 006/3.1#5)
- **Q-495.** Which files are projections, at which fixed paths, and which hosts read them? (006/9~A7-8-v4-Workspace-refr#9)
- **Q-496.** With --no-restart, do daemons stay stopped after the pre-flight drain, or keep running the old program? (006/3.6#4, 006/4#3, 006/4#24)
- **Q-497.** Does `self-install --commit`, called by install.sh, drain daemons and refresh workspaces, or only replace files? If it refreshes, does it ratify, given that the operator typed the installer and not `delphi update`? (006/9~A7-6-v4-install-sh#4, 006/9~A7-5-v4-Commit-protoco#45)
- **Q-498.** After an install from a fork with DELPHI_REPO, which repository does `delphi update` read? The project's repository is a constant in selfupdate.rs, so a plain update would move the install to the project's releases. (006/2.2#7, 076/3.2#5)
- **Q-499.** Where are the Delphi config directory (managed-targets.json) and the Delphi data directory? The layout names neither. (006/9~A7-7-v4-Symlink-and-ma#7, 006/9~A7-7-v4-Symlink-and-ma#14)
- **Q-500.** What does the accept/keep/merge choice do with no terminal, or when the follow-up is resumed? (006/4#9)
- **Q-501.** Have there been three consecutive signed releases since the key was added on 2026-12-12 (release-keys.json)? If so, the refuse-unsigned-tagged-release default is due. (036/8#3)
- **Q-502.** Have #1267 and #1268 merged? If so, the interim behaviour in INST-61e should go. (006/9~A7-10-Spec-074-s-amend#5, 006/9~A7-10-Spec-074-s-amend#6, 006/9~A7-10-Spec-074-s-amend#7)
- **Q-503.** Does any spec define the `--only-newer` flag? The sources use it but never introduce it. (006/9~A7-3-v4-Exit-matrix-th#4)
- **Q-504.** Rule ids need one renumbering pass: some carry letter suffixes, INST-55 (core-file merge) sits after INST-58c, INST-60 (program backup) after INST-62c, and INST-104 has no neighbours. ()

## First run, setup and capabilities

- **Q-505.** If the process dies between the keychain store (step 6) and the config write (step 7), the fresh account holds a token that no reference names. Who finds it, tells the operator and deletes it? (154/4.2#24, 154/15#19)
- **Q-506.** Guided setup is offered 'once'. Is that once per launch or once ever? start.rs offers it on every interactive start while no endpoint exists. (059/4.3#3, 059/5#6)
- **Q-507.** What exactly is the 'directory identity/session state' that a declined project choice is remembered against, and where is it stored? (059/4.2#5)
- **Q-508.** The first-question suggestion was designed for the console, which is frozen. Which surface gets it (the app, delphi chat or both), what is the question, and who does the timing it waits for? (054/2#3, 054/5#3)
- **Q-509.** Does delphi update do its own download check with a release-signature tier? If so it should follow FIRST-30. (154/13#9)
- **Q-510.** Does Homebrew verify a build record, or only the formula's checksum? 059 says both paths verify under the release trust policy. (059/3.1#2)
- **Q-511.** Does delphi status show a running ask? The no-answer text sends the operator there to look for one. (154/13#17, 154/5.2#5)
- **Q-512.** Does Claude Code need a restart or a /plugin reload after a plugin update? The help text was left unchanged because this was not verified. (154/6#7, 154/13#19)
- **Q-513.** Is GitHub's record store writable only by callers with attestation write access, and is a signature checked on storage? The value of the anonymous lookup rests on it. (154/2.3#4, 154/13#5)
- **Q-514.** Which changes count as a 'relevant change' that invalidates cached health? (059/5#4)

## Xenia: federation, trust and records

- **Q-515.** Where does a quarantine read of an L1 or L0 record happen now that the console is due for removal: the app, delphi chat or a CLI command? What enforces the taint when the reader is a host session? (011/5.2#2, 011/5.3#4, 011/5.3#5)
- **Q-516.** Which surface shows a steward what they attest and takes the approval: a terminal card, the app or both? The sources say the console. (011/7.3#4, 011/7.1#5)
- **Q-517.** How is a sensitive withdraw by a steward who has since left in good standing reversed? Only that steward may reverse it, a restore from a non-active DID has no effect, and voids_tombstones is set for cause. May admins set the flag later on a retired or removed entry? (011/3.4#5, 011/7.4#2, 011/8.3#2, 012/5.3#6, 012/5.3#9)
- **Q-518.** Are the two-week use trial and its thresholds still a condition for the rest of Phase 2? The bundle kind, a Phase 2 item, is already built, and the sources record no trial. (011/1.4#16, 011/12#9, 012/11#3, 022/6#18)
- **Q-519.** What does a wide endorsement of a bundle record change besides its displayed provenance level, given that only memory records are lifted and a bundle is at L2 from the add? (007/3#10, 011/5.1#8, 012/11#3, 022/3#17)
- **Q-520.** Is delphi sync still wanted? No such command is in the generated command reference, and records and bundles now cover most of what it was for. (007/0#3, 007/0#4, 007/4#2)
- **Q-521.** How does the first route to L2 (teammate DID, git commit and CI attestation) work? No format or verifier is defined, and 011/5.1#8 says there is no attestation format. (007/3#7, 007/3#10, 011/5.1#8)
- **Q-522.** Peer budgets for live delegation are in dollars a day. Should they be token limits if this is ever built? (007/2.1#5)
- **Q-523.** How does a person change the freshness validity cap: which file and key? (011/4.1#3, 011/4.3#5)

## Org bundles: format, trust and use

- **Q-524.** How does a bundle act when agents run in a host session (the normal case under the host-first rule)? The sources describe the daemon's prompt, dispatch and policy paths only: do guidance, rules, skills, bundle agents and the org-context slice reach a host role pack, and do deny_commands, red_paths, connector_denied and require_card apply at all there? (024/10.2#3, 024/10.3#5, 024/10.5#3, 026/11.1#3)
- **Q-525.** What replaces /org when the frozen console is deleted? Raising a tier, trusting a source and the bundle view have a shell form, but no app surface is named. (026/7.1#2, 026/11.2#6, 024/10.7#9)
- **Q-526.** How does a role read a bundle skill that did not fit the inline limit, or a skill's references/ and templates/? They are listed by name, but skills/ is never readable as files. (024/10.2#8, 024/4.1#2)
- **Q-527.** What happens when goals alone exceed 1.5 KiB per bundle or 4 KiB in all? Goals are never trimmed, yet eight goals of up to 600 characters can exceed both limits. (026/3.2#9, 026/11.1#5, 023/6.1#2)
- **Q-528.** By what path does an agent read an imported source.md by range? The bundle path guard opens knowledge/ only, and sources go to the library. (023/2.1#8, 024/4.1#2, 024/4.1a#3)
- **Q-529.** Is the ranking penalty for an unmatched bundle built? It was deferred to the org-context slice, whose record does not mention it. The chapter states it as not built. (024/10.1#6, 023/3.3#2, 026/11.1#7)
- **Q-530.** May a team's own files collide with a bundle's ids? The rule refuses it but no check exists, and shadowing a bundle skill by a team skill of the same name is expected behavior. (024/7.1#2, 024/10.1#8, 024/5.2#4)
- **Q-531.** Which file staleness counts in ranking: only the bundle's review_by, or a file's own too? The rule names both, the built factor only the bundle's. (024/4.6#2, 024/10.1#6)
- **Q-532.** Is `delphi xenia sync --auto-update-bundles` a flag or a stored per-store setting, and is it built? The text calls it both; it was waiting on the store slice. (024/4.3#2, 024/10.5#5)

## Making bundles, and outside plugins and skills

- **Q-533.** What is the closed vocabulary for a pointer source's access value? The amendment refers to spec 025's vocabulary, but no source lists connector names; mapped connectors are named <bundle>-<server> and touches.connectors uses free names such as slack. (027/12#21, 027/12.1#4, 025/6#7)
- **Q-534.** How does doctor match a declared name such as slack to an installed connector whose key is <bundle>-<server> or an operator's own name, and how does it inspect a host's connectors? (027/12#23, 027/12#24)
- **Q-535.** How does a bundle with a large vector cache travel by marketplace or store, when the scratch repository is capped at 64 MiB and a cache may be 256 MiB? (025/10.1#11, 027/10.2#10)
- **Q-536.** How is a bundle from a marketplace updated, since update refuses that source? (025/10.1#9)
- **Q-537.** What replaces the console-only parts (/distill, /org and its actions) once the console is removed: does the app offer them? (027/10.2#4, 027/10.4#9, 027/10.4#12)
- **Q-538.** The spot-check floor of 0.98 is proposed and has not been calibrated against a real model. Who sets the final value, and on what evidence? (027/5.3#3, 027/10.1#12)
- **Q-539.** The Xenia roster is now built. Should the scan's handle class move from [privacy] handles to the roster, and should disputes and endorsement figures now appear in bundle report? (027/10.2#8, 027/10.3#7)
- **Q-540.** The pre-registration pin is to be recorded as a dated line in the old spec. Where does it go in the rewritten specs? (027/7.2#4, 027/10.3#8)
- **Q-541.** The retrieval thresholds are defined for the shipped models, but the example bundle has been measured only by words. Do the frozen thresholds hold with the models? (027/10.3#10)
