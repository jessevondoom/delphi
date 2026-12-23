---
id: rewrite-review-list
title: "Review list for the operator"
author: orchestrator
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Review list

Everything the rewrite logged for the operator, merged and checked. `items` are the ids in `CONTRADICTIONS.md`, `THEATER.md` and `GAPS.md`; each of the 1,381 appears once. Recommendations are the architect's, by the operator's test: more capable, less friction, easy to use, project goals still met. They approve nothing. Answers are given on a private review page and recorded here afterwards.

## Decisions (232)

### g1-d01. Terminal "yes" while a Delphi-started program is running

Possible theater, high importance, Authority and approvals

Should typing "yes" at the terminal still be refused while any program Delphi started outside the sandbox is running?

The terminal "yes" is off while any such program is alive, including Claude Code or agy seats and your own `!` commands. The sandbox is off by default, and a seat that asks for permission is itself still running, so its card can only be allowed in the app. You approved this version on 2026-12-20 as a softer replacement for a stricter one.

- A: Remove this refusal; keep the check that the answer comes from your own chat session and not from a program Delphi started (the terminal works again)
- B: Keep it, but do not count your own `!` commands or the seat that raised the card (fewer refusals, more code)
- C: Keep it as it is (allow such cards in the app)

**Recommended: A.** Remove the refusal. Typing yes in your own chat works while seats and your own commands run. Keep the checks that the answer comes from your chat session and not from a program Delphi started. Capability: up. Friction: down. Your approvals stay yours through the session and ancestry checks. What is given up is an extra layer against a program that slipped out of tracking, which Delphi does not claim to stop.

Checked: 058/28.1#2-4, 058/28.2#2-6, 058/27.2#3; crates/delphi-engine/src/taint.rs, harness.rs:1862-1876, exec.rs:852. By reading only, not run.

Items: T-4

### g1-d02. Answering cards inside tmux, screen or ssh

Possible theater, high importance, Authority and approvals

Should typing "yes" allow an ordinary card when you work inside tmux, screen or ssh?

It allows nothing there; you must use the app. Older text still tells you to attach with tmux and answer cards in the terminal. You chose the app-only answer for tmux on 2026-12-16 to stop another program from driving the terminal.

- A: Accept "yes" in tmux and screen; ssh stays app, or a relay reply with a code (keeps the charter's rule for answers from off the machine)
- B: Accept it in ssh too (also needs a charter clarification that ssh counts as being at the machine)
- C: Keep the app-only rule and correct the remote-work guide

**Recommended: A.** Accept yes in tmux and screen on this machine. When Delphi can see that you came in over ssh, treat it as an answer from off the machine: use the app, or a relay reply with a code. Fix the remote-work guide to say this. Capability: up. Friction: down. The rule for answers from off the machine stays. What is given up: a tmux session opened locally and later attached over ssh may look local, so say so.

Checked: 058/27.3#4, 058/27.3#36, 058/24.14#335, 058/24.16#13-14, 146/19.1#13, 014/8.1#6; GOVERNANCE.md 5.4, 5.10, 5.13; approval_input.rs:284

Items: X-2, T-5, T-15

### g1-d03. Web searches after a task reads something private

Conflict, high importance, Trust, taint and privacy

Should each web search by a task that has read a private entry still wait for your approval?

Such a task, and any task it starts, shows a Red card for every web search or fetch. You chose "ask" on 2026-11-12, then said on 2026-11-25 that web searches are safe and should stay unblocked. The later text never removed the card, and the code still raises it.

- A: Replace the card with a logged notice; keep asking for connector writes, relay and mail (research runs without stopping)
- B: Keep the card for every such search (slower research; you see each query)

**Recommended: A.** Web searches and fetches run without a card after a private read, and the run record shows each query. Connector writes, relay and mail still ask. A task that has also read untrusted text still gets that separate card, so say in the text that some cards will remain. Capability: up. Friction: down. What leaves the machine is a kept boundary. A query could carry private words, and you would see it only afterwards. You already ruled that searches should stay unblocked.

Checked: 103/7.1#5, 103/7.1#9, 141/1#4-5, 141/1.1#3, 141/2.5#2-3, 119/15#3-5; crates/delphi-engine/src/harness_run.rs:588-613

Items: X-12, T-22

### g1-d04. Saving, printing or copying a private page locally

Possible theater, high importance, Trust, taint and privacy

When you ask to save, print or copy a page marked private or confidential on your own machine, should Delphi do it?

Delphi refuses with no override if anything behind the page is private, confidential or library-private, and asks first for internal pages. You accepted "refuse outright in the first cut" on 2026-11-25. Another rule lets you permit private material in a document, but the document still cannot be written out.

- A: Do it for local files, prints and copies, with the label on the output and no question; keep refusing bundles, sharing and publishing
- B: Keep the refusal, but let a permission you recorded for the listed items lift it
- C: Keep the refusal with no override

**Recommended: A.** Save, print or copy the page on your machine when you ask, with its label on the output and no question. Keep refusing bundles, publishing, public repositories and clients on other machines. Keep the separate limit on long quotes from stored sources. Capability: up. Friction: down. The guard stays where material really leaves. What is given up: a file saved to a synced folder, or with its label removed, can be shared later without Delphi noticing.

Checked: 141/2.4#4, #7, #8, #17, #18, 141/8#7-8, 141/2.6#7, 141/6.1#4, 121/5#6, 121/5#8; crates/delphi-engine/src/egress.rs:178-190

Items: T-23, T-24, X-11

### g1-d08. Building after the chat has read web text

Possible theater, high importance, Trust, taint and privacy

After a chat turn has read untrusted text, may you approve starting a worker that can edit or run things?

Delphi refuses to start such a worker before showing any card, so you cannot say yes. Read-only workers still start. Another rule says no chat turn ends in a refusal, and no message for this one is specified.

- A: Show a Red card and, on yes, start the worker at the lowered trust level, once the safety check it needs is built; until then show a clear message with the next step
- B: Keep the refusal, with a clear message

**Recommended: A.** Show one Red card and, on yes, start the worker at the lowered trust level once the safety check is built. Until then, replace the refusal with a clear message and the next step, such as starting the build from a fresh message. Capability: up. Friction: down. Trust limits hold, because your yes starts the worker and does not raise its trust. The worker will still meet limits on running commands, and the card should say which.

Checked: 058/24.20.2#24, 058/24.20.4#6, 058/24.20.8#4, 058/24.10#11, 058/24.19.3#21-22, 058/24.18#12; tracker 058/A12-S5.md (not built)

Items: T-18, X-112, Q-38

### g1-d10. Isolating the no-tools reader of untrusted text

Conflict, high importance, Trust, taint and privacy

May Claude, run with all tools off, read untrusted text for the chat without extra operating-system isolation?

You agreed on 2026-12-16 to withhold such text from Claude until it is isolated. The code still sends it, to a Claude process with no tools and no isolation. The planned isolation is large, Linux-only work, mostly against other programs running as you.

- A: Accept the no-tools reader and drop the planned defence against programs running as you (changes your earlier answer; matches the code)
- B: Withhold the text now; use a keyed API, or show it to you instead (a subscription-only setup loses the reader)
- C: Leave the code as it is until the isolation is built

**Recommended: A.** Let Claude read untrusted text with all tools, connectors and hooks off, and drop the planned isolation. Subscription-only users keep the reader. Record that this replaces your earlier answer. Capability: up. Friction: down. Hostile text cannot act, and the turn's trust still drops. What is given up is a defence against other programs running as you, which the charter already excludes.

Checked: 058/24.16#5, 143/11#34, 058/24.16#10, 058/24.14#91-148; crates/delphi-engine/src/talk_only.rs:1-24, 262-285; harness_single.rs:21; GOVERNANCE.md 5.13

Items: X-8, T-14

### g1-d11. Web access for unattended seats

Gap, high importance, Authority and approvals

What network access should an unattended Claude Code or agy seat's own shell have?

Delphi turns on the tool's own sandbox for unattended seats but leaves the network rule at the tool's default. For agy, the behaviour is not documented. Nothing says what is intended.

- A: Block the shell's network by default, with a ratified list of allowed sites; web research keeps its own tools
- B: Leave the tool's default and show it in the run record and in `delphi doctor`

**Recommended: A.** Block the shell's network in unattended seats, except for a list of sites you ratify. Offer a ready list of common package registries at setup so builds do not fail. Web research keeps its own tools, and agy is recorded as not controlled until tested. Capability: same. Friction: up. Unattended work and what leaves the machine are both kept boundaries. The cost is that some builds need a site added first, and the failure must name the site and the setting.

Checked: 137/4.3#3, 137/6#5; crates/delphi-engine/src/native_sandbox.rs (only passes through the operator's own network setting)

Items: Q-11

### g2-d01. Talking to a specialist directly from the first message

Possible theater, high importance, The agents

May you address any role you have not forbidden from the start of a session, without the orchestrator introducing it first?

The shipped config lets you address only the orchestrator at first. Naming another role in Delphi is refused until the orchestrator has brought it in. In a host tool you can call any role's worker at once.

- A: Any role that is not forbidden answers from the first message; the interactive list is removed (forbidden stays as your own block)
- B: Keep the list, but ship it with every role in it (you could still narrow it)
- C: Keep today's rule (a specialist answers only after the orchestrator introduces it)

**Recommended: A.** Remove the interactive list. You name any role and it answers from the first message, unless you have put it on your forbidden list. Capability: up. Friction: down. No goal is weakened: each role keeps its own limits, and your forbidden list still blocks what you do not want.

Checked: 063/3.1#2, 063/3.2#2, 063/3.2#4; crates/delphi-engine/src/service.rs task_submit_by (refuses a role that is not interactive); engine.rs is_interactive; crates/delphi/config.example.toml [agents]

Items: T-27

### g2-d02. What the administrator's action card checks and covers

Gap, high importance, The agents

Should Delphi build the command on the administrator's card itself, and stop asking for harmless actions you requested?

The administrator writes the command as free text; code checks that it starts with 'delphi', holds no forbidden words, and that the paths it lists are safe, but not that the command matches the action or those paths. A folder outside known projects cannot be listed, yet setting up a new project or adding a bundle usually needs one. I also found no code that runs the command after you approve.

- A: Delphi builds the command from the chosen action and checked fields; the card shows outside folders instead of refusing them; an index refresh or scaffold you asked for needs no card; adding a bundle or pinning a connector still does
- B: The same checks, but every action keeps its card
- C: Drop the card; the administrator only prints the command for you to run

**Recommended: A.** Delphi builds the exact command from the chosen action and checked fields, shows any outside folder on the card, and runs it once you approve. A refresh or scaffold you asked for just happens; adding a bundle or pinning a connector still asks. The missing step that runs the approved command must be part of this work. Capability: up. Friction: down. Records and code that are trusted later: bundles and connectors keep their card, and the card now shows what will really run.

Checked: 069/2#4, 069/2#7, 069/4.2#3, 069/4.2#6, 069/5.2#3; crates/delphi-engine/src/tools.rs classify_propose_admin_action and propose_admin_action; pathguard.rs canonical (refuses absolute paths); no consumer of admin.action_proposed found in crates, app or ui

Items: X-15, T-28, Q-59

### g2-d18. Who commits a spec the architect wrote

Possible theater, high importance, The agents

Should we drop the planned special commit path for spec text and say that the session you are in commits it?

The plan lets the builder commit the architect's text only after you enter a second-factor code or sign an app card for each text. It is switched off, was estimated at about 44 hours, conflicts with the rule on who may write specs, and leaves new specs unclear. Meanwhile your session commits, while the orchestrator's instructions send the job to a builder that must refuse it.

- A: Drop the special path and its charter exception; the session you are in commits, names the author, and checks that the change equals the author's text
- B: Drop it, but let the builder commit on your words, with the same check
- C: Keep and build the path as designed, and settle its open conflicts

**Recommended: A.** Drop the special path. The session you are in commits the architect's text, names the author, and checks that the change equals that text; you approve once, at the merge. Capability: up. Friction: down. Spec status and merges stay yours, because the commit is only a proposal. What is given up is stronger proof of who wrote the text; it needs a charter edit and a fix to the orchestrator's instructions.

Checked: 107/12.1#4, 107/12.2#5, 107/12.2#8, 107/12.2#15, 107/12.2#18 to 107/12.2#23, 107/12.2#31, 107/12.2#50, 126/16#8, 126/16#10, 157/3#3, 157/3#4; GOVERNANCE.md 'The bound commit'; route_any.rs SPEC_COMMIT_ENABLED = false; agents/orchestrator/AGENT.md line 75

Items: X-18, X-20, T-51, Q-113, Q-114, Q-116

### g2-d19. Letting the architect's worker save its own drafts

Possible theater, high importance, The agents

Once Delphi obeys only approved text, may the architect's worker save spec drafts with the host's normal tools?

The plan gives the worker a special save tool that works only when the host proves exactly which worker is calling. No text names a host that does, so it may work only inside Delphi's own runs. It also refuses lines that look like an approval, and nothing says who applies a saved amendment to its spec.

- A: Build the check that only approved text is obeyed, then use normal host writes and drop the special tool; amendments become ordinary edits in a pull request; keep the approval-line check as a plain warning
- B: Finish the special tool, and add the missing step that applies an amendment

**Recommended: A.** First build the check that Delphi obeys only approved text. Then the architect's worker saves drafts with the host's normal tools, amendments are ordinary pull request edits, and an approval-like line gives a warning. Capability: up. Friction: down. Spec approval stays yours only if that check comes first. Until it works, keep today's limits, because approval is still read from the file itself.

Checked: 126/15#5, 126/15#6, 126/15#10, 126/15#12, 126/15#18, 126/15#24, 126/15#29, 126/15#53, 126/15#107, 126/17#13; crates/delphi-engine/src/spec_write/mod.rs (no tool yet, read side not built)

Items: T-52, T-53, Q-111, Q-115

### g2-d20. Merging on GitHub instead of through Delphi

Conflict, high importance, The agents

If you merge a spec change yourself on GitHub, does that count as your approval?

The charter says a merge you make directly is always valid. The newer approval design says such a merge writes no record, so Delphi would keep using the older approved text. You could merge a spec and see Delphi ignore it.

- A: It counts, once the next Delphi merge command shows it to you and you confirm; then it is recorded
- B: The merge is valid, but never recorded; the charter says so and you re-approve through Delphi
- C: Record it automatically whenever the merge was made by your account

**Recommended: A.** Your merge on GitHub counts. The next Delphi merge command lists all such spec changes, you confirm them together once, and they are recorded; until then Delphi says clearly that it is still using the older text. Capability: up. Friction: down. Spec approval stays yours: another process using your GitHub login cannot approve a spec silently. The price is one extra confirmation.

Checked: 126/18#5, 126/17#13, 003/3.1#6; GOVERNANCE.md 1.1 ('A native merge by the operator is always valid')

Items: X-142

### g2-d24. Agent notes used before you have reviewed them

Conflict, high importance, The agents

May a role see its own unreviewed notes when it searches its memory?

One text says a note never reaches a prompt until you approve it. A later one says an agent's note, if free of outside text, can be shown to the same role for about 30 days, labelled 'unreviewed'. The later text records that you were not asked about this.

- A: Accept it, as labelled search results only; always-loaded instructions still need your approval
- B: Nothing unreviewed reaches a prompt; notes wait for your review

**Recommended: A.** A role may find its own recent notes when it searches, labelled 'unreviewed', for about 30 days. Notes touched by outside text stay out, and always-loaded instructions still need your approval. Capability: up. Friction: down. Trusted records: the charter bars unapproved learning from always-loaded prompts, and this keeps that rule. A wrong note may mislead one role for a while, which the label and the expiry limit.

Checked: 124/2#6, 124/13#4, 124/18#4; GOVERNANCE.md section 7 ('Nothing an agent learns enters an always-loaded prompt without ratification')

Items: X-127

### g3-d01. Label unproven notes and handoffs as private?

Conflict, high importance, Working from a host

When your host leaves a note or a handoff in Delphi, should Delphi mark it private unless it can prove the text is public?

Knowledge entries already work this way: a claim Delphi cannot check on the web is stored as private, and nothing is blocked. Notes and handoffs are stored as untrusted, but no rule says when they are private, and no test covers it. An older rule says private material must be refused without your say, which contradicts what was built.

- A: Store them, marked private by default (nothing is refused; the text is kept off outbound paths)
- B: Store them without a privacy mark (simplest; private text in a note could later leave the machine unnoticed)
- C: Refuse private material until you approve each item (most friction; the older rule)

**Recommended: A.** Store every note and handoff at once and mark it private unless the text is shown to be public. You see no question, and you can clear the mark in one step. Capability: same. Friction: down. What leaves the machine: the mark keeps private text off outbound paths, and dropping the old refusal costs no protection.

Checked: 098/12#13, 098/12#15, 098/12#17, 098/16#11, 098/7.2#5 to #8; context/invariant-enforcement.md lines 119 and 123; service.rs host_handoff_put (sets private only from the project). The full host_stage path for notes was not read.

Items: X-22, Q-124

### g3-d02. Read-only Delphi workers can edit files in Copilot

Conflict, high importance, Working from a host

How should Delphi's workers be delivered to Copilot, given that its read-only workers there still hold the shell and edit tools?

Copilot loads the plugin made for Claude Code but ignores the line that takes tools away. A live check on 2026-12-17 showed the scout's worker with shell, edit and knowledge-writing tools. Delphi can also export separate Copilot files, whose tool limits do work for read-only workers, but no rule says what happens when both are installed.

- A: Make the exported Copilot files the source of workers there, and define one worker per role and one set of hooks (limits hold; needs build work)
- B: Keep the plugin as it is and say plainly that the limits do not hold in Copilot (no work; Copilot's own approvals are the only guard)

**Recommended: A.** Give Copilot its own worker files, with one worker per role and one set of hooks. If both the plugin and the files are present, the files win. Until that is built, say plainly in the connect output and the guide that the limits do not hold there. Capability: up. Friction: same. Taint and trust: a reader of outside text should not hold the shell or write to the knowledge base. Copilot's own approvals still apply, so this is not urgent.

Checked: crates/delphi-engine/src/mcp_hosts.rs lines 388-395; 110/1.2#2, 148/3#6, 148/3#7, 148/4.0#2, 148/5#4, 148/5#6. The effect of installing both was not tested.

Items: X-27, Q-147, Q-148, Q-149

### g3-d26. Unattended Antigravity work without a proven sandbox

Gap, high importance, Working from a host

May Antigravity do unattended work although Delphi cannot prove its sandbox is holding?

Delphi asks Antigravity to use its own sandbox for unattended work, but that covers only the terminal and Delphi can only record that it was requested. Delphi's own check runs as a hook, and Antigravity carries on if that hook fails to start or is killed.

- A: Allow it only for read-only work; anything that can write or run commands needs you present or another carrier
- B: Allow all of it and accept the gap, stated plainly
- C: Refuse all unattended Antigravity work

**Recommended: A.** Unattended, Antigravity does only reading and review; work that writes or runs commands goes to another carrier or waits for you, and Delphi says which. Say plainly that its read-only limit rests on the same hook, so end the run if the hook does not report in, and flag any file change. Capability: down. Friction: up. Unattended work: the hook can fail open and the sandbox is unproven. This gives up some unattended Antigravity work, and it lowers the risk without closing the gap. Work with you present is unchanged.

Checked: 147/2.2#16, 147/7#3; native_sandbox.rs lines 5-6, 161, 210, 226; bridge.rs line 24; tracker/137/S3.md

Items: Q-157

### g4-d01. Subscription CLIs in projects that contain untrusted files

Conflict, high importance, Models, carriers and tools

When a project contains third-party files such as a vendor folder, should a subscription CLI be allowed to work in it as a trusted builder?

One text refuses to start the CLI, another starts it but marks everything it produces as untrusted. The code does neither: it checks only the files named in the task. A Claude builder can then read a vendor file inside the project without its trust being lowered.

- A: Start it, and lower its trust when it reads an untrusted file (Delphi can do this where it sees each read; reads made through the CLI's own shell stay invisible)
- B: Start it, but treat the whole run as untrusted whenever such files are present (safest, but many projects would get extra approval cards or be refused edits)
- C: Keep what the code does and write it down as a known limit (no friction, but the trust label can be wrong)

**Recommended: A.** Start the CLI as a trusted builder. Lower its trust only when it opens or searches a file marked untrusted, and say which file caused it. Write down that reads made through the CLI's own shell are not seen. Capability: same. Friction: up. Trust labels on saved work stay honest. The price is some friction: after such a read, commands outside the sandbox are refused and web requests ask, so ordinary project files must never trigger it.

Checked: 009/7#16, 009/7B#10, 020/5#4, 009/9#14; crates/delphi-engine/src/harness_run.rs (launch check lines 822-832, in-worktree reads allowed without a trust change lines 478-499, test at 2467); no minimum-tier scan found in harness_run.rs or worktree.rs

Items: X-36

### g4-d02. May GitHub Copilot build, or only read?

Conflict, high importance, Models, carriers and tools

May a Copilot seat edit files as a builder, and must it pass a live test first?

The model guide, the setup text and one spec say Copilot only reads. The code already lets a Copilot seat take building work whenever its approval link is on, which other text supports. Unlike Gemini's CLI, it needs no recorded test pass for the installed version.

- A: Allow it, but only after a recorded test pass on the installed version, as for Gemini's CLI (one probe per version)
- B: Allow it as the code does now and correct the guide (no extra step, less proof)
- C: Readers only, and close the path in the code (Copilot loses building)

**Recommended: A.** Let Copilot build once a test has passed on the installed version. Delphi runs that small test itself before the first build on a new version, so you do not have to remember it. Correct the guide, which says Copilot only reads. Capability: same. Friction: same. Delphi's approval link must work before a builder relies on it. An update can break it without anyone noticing.

Checked: 132/1.1#3, 051/7#4, 132/17.1#3, 132/17.2#2; crates/delphi-engine/src/engine.rs mutating_harnesses; crates/delphi/src/setup.rs:423; docs/guides/model-access.md:67; tracker 051/S2 and 132/C10

Items: X-39

### g4-d03. Destructive shell commands inside a task's own work folder

Possible theater, high importance, Models, carriers and tools

May you allow destructive commands for a whole session when they touch only the task's own work folder?

Commands such as 'git reset --hard', 'git clean' and 'rm -rf' always raise the strictest card, and no setting lifts it. The charter requires an approval for irreversible actions and ties each answer to one exact action. The card does guard unattended work and data loss.

- A: Keep asking every time (no charter change)
- B: Let an operator who is present grant them for the session, only inside the task's folder; still ask every time for pushes, admin rights, killing processes, writes elsewhere and downloads run as scripts (needs a small charter change)

**Recommended: B.** Add 'allow for this session' to the card for destructive commands that clearly stay inside the task's own folder. Keep asking every time for unattended runs, for work that has read untrusted text, for commands Delphi cannot fully read, and for anything outside the folder. You must approve the small charter change yourself. Capability: up. Friction: down. The strict card still guards unattended work and everything outside the folder. Given up: a session grant can lose uncommitted work in that one task.

Checked: 061/4#3, 061/5#2, 061/5#4; crates/delphi-engine/src/shellsafe.rs; GOVERNANCE.md §5 items 4 and 13

Items: T-90

### g5-d01. What replaces numbered specs once chapters take over

Gap, high importance, Specs, approval and review

When a rewritten chapter is adopted or later edited, how is it approved, cited in commits, and compiled?

Approval checks, the commit trailer, the compile and the build claims all look for a numbered spec file. The rewritten chapters have no number, so the review rule would not apply to them and nothing could be claimed or built against them. There is also old advice to split a spec that needs a second amendment, which conflicts with editing a chapter in place.

- A: Treat each chapter as the unit: a chapter id in the trailer, claims and compile, and every edit reviewed as a change to that chapter in place (tools must change before the numbered specs retire; the splitting advice goes)
- B: Give each chapter a new number and keep every tool as it is (quick, but brings back numbers and piled-up amendments)
- C: Keep the numbered specs as the authority and use the chapters only as a reading aid (no tool work, but two texts to keep in step)

**Recommended: A.** Make the chapter the thing you approve, cite, claim and build against, using a short readable chapter id. Change the tools first; until they accept chapters, the numbered specs stay in force. Then retire the numbers in one step. Capability: up. Friction: down. Spec approval stays yours, because every chapter edit still goes through the review rule. The price is tool work before the switch.

Checked: 088/2#11, 088/6.1#4, 088/10.4#2, 090/1.1#7, 153/1#5, 153/3.6#2, 153/1.2#6, 133/2.3#3; crates/delphi/src/slice_claims.rs target(); crates/delphi/src/merge/slices.rs resolve_spec_path()

Items: Q-239, Q-247, X-434

### g5-d02. What evidence approves a new spec today

Conflict, high importance, Specs, approval and review

Is your approval, naming the exact revision, enough when Delphi has shown you a review by another model family?

The approved rule wants a review from another family, but no such review counts by itself, because Delphi cannot prove which family asked for it. By hand, your words must state that the review counts and name both its id and the revision; otherwise only a Council, a Panel or your waiver works. The later text calls a waiver the only route, and recent specs were approved in several different forms.

- A: Yes. Delphi shows the review, its result and 'asking family not verified'; your approval naming the revision accepts it (simplest; you make the judgement)
- B: Your words must also name the review's id (a clearer record, more to say)
- C: Such a review never counts until Delphi can verify the asker; use a waiver, or a Panel you approve (strictest; most approvals become waivers)

**Recommended: A.** Delphi shows you the review, its result, the exact revision and the line 'asking family not verified'. Your approval naming that revision accepts it, and Delphi writes the review id into the record so you never have to say it. Capability: up. Friction: down. Approval stays yours and the record stays honest, because it keeps the 'not verified' note. What is given up is proof that the reviewer was independent of the asker.

Checked: 153/9#3, 153/6#6, 153/12.2#24, 153/12.2#26, 153/14#24, 153/14#26, 153/13.7#2; front matter of specs/153 to specs/158; spec_review.rs is absent from crates/delphi-engine/src

Items: X-197, T-123, Q-248, Q-254

### g5-d03. How exact your words must be to waive review

Possible theater, high importance, Specs, approval and review

Can you waive a review in your own words, with Delphi recording which text the waiver covers?

You said you can waive all of it by saying so. A draft would require a fixed phrase with a 16-character code and no word such as 'not' in the sentence. The approved text needs only your words, and does not clearly say whether a waiver survives a later edit.

- A: Your own words are enough; the session records the exact text version, and a later edit needs a new waiver or review
- B: You must say the fixed phrase with the code (an exact match, but you recite a machine string)
- C: Your own words are enough, and the waiver also covers later edits (least effort, but unseen text is approved)

**Recommended: A.** Say in your own words that you waive the review. The session records your words and the exact text version they cover, and a later edit needs a new waiver or a review. Capability: same. Friction: down. Approval stays yours, and text you have not seen is never covered. The code would not stop an agent that invents your words, so nothing real is lost.

Checked: 153/1#3, 153/1#5, 153/3.4#2, 153/3.4#3, 153/9#6, 153/13.2#13, 153/13.2#14, 153/13.2#18, 153/13.2#19, 153/13.6#5

Items: X-198, T-116, Q-249

### g5-d12. Automatic merging started by an agent

Conflict, high importance, Building Delphi

Should automatic merging be something only you can start, at a terminal?

The rules say agents never start automatic merging. The command itself accepts a quote of your words containing 'auto' or 'automatically', a form that only an agent would use. One session can merge up to 10 pull requests in 4 hours.

- A: Terminal only; the command refuses a quote (matches the rule agents already have)
- B: Allow an agent to start it when you ask in chat (convenient, but one quoted sentence opens many merges)

**Recommended: A.** Only you can start automatic merging, at a terminal, and the command refuses a quote. In chat you can still approve named pull requests, the whole current queue or named slices. Capability: down. Friction: up. Merges stay yours, and this mode merges pull requests that do not exist yet while nobody may be watching. You give up starting an overnight merge run from chat.

Checked: 094/3.8#2, 094/3.5#2, 094/13.14#15; AGENTS.md; crates/delphi/src/merge/approve.rs lines 80 to 113

Items: X-206

### g5-d14. How agents run the final checks

Conflict, high importance, Building Delphi

May an agent use Delphi's finish command to run the tests and lint, when your tool allows that command?

AGENTS.md points agents to the finish command with its checks option. The shared-machine rules tell them to run each cargo command by hand, because your tool would otherwise not see the cargo commands inside. Only the finish command writes the record that the builder's stop check asks for.

- A: Yes, if your tool allows it, but never to get past a prompt or refusal (one command, reserves the machine by itself, leaves the record)
- B: No, by hand only; remove the hint from AGENTS.md and stop asking for the record (your tool judges every cargo command)

**Recommended: A.** An agent may run the finish command with its checks option when your tool allows it. It never uses it to get past a prompt or a refusal. AGENTS.md, the skill and the stop check all say the same thing. Capability: up. Friction: down. Security stays at parity, because your tool still judges the command. Your tool sees one command and not each cargo run, and that detail is given up.

Checked: 135/23.2.7#15, 135/23.7#32, 135/23.7#33, 135/16.4#6, 135/16.5#2; AGENTS.md; skills/load-aware-scheduling/SKILL.md; tracker/135/A9-L2.md

Items: X-50

### g5-d16. Builds from tools Delphi cannot count

Possible theater, high importance, Building Delphi

May an agent build from a tool whose cargo use Delphi cannot reliably count?

Only Claude Code has passed the counting test. Under the current instructions, Copilot, agy and Codex sessions must not build, even when a build place is free and the tool allows it. The count only shares processor time and protects nothing else.

- A: Yes, when the machine's load allows it; the agent says the build may be uncounted
- B: No, not until that tool passes the counting test (an accurate count, but those tools cannot build)

**Recommended: A.** Copilot, agy and Codex sessions may build when the machine's load allows it and their own tool permits it. The agent says the build may not be counted. Capability: up. Friction: down. The count only shares processor time and guards nothing you chose to keep. The machine may be busier than the count shows.

Checked: 135/23.2.4#14, 135/23.2.4#15, 135/23.2.7#16, 135/23.5#26, 135/23.7#23, 135/23#80; tracker/135/A9-L1.md (only the Claude Code row passes)

Items: T-132, T-133

### g5-d17. Your word against the machine's load limit

Possible theater, high importance, Building Delphi

When you tell an agent to run a build now, may it go ahead although the machine is busy?

Agents are told never to override the load limit or build without a reserved place. The rule has no exception for your direct instruction, so an agent would wait. The limit is a courtesy between sessions, not a safety rule.

- A: Yes; the agent uses the existing override, tells you the load, and it is recorded
- B: No; the agent waits, and you run the build yourself

**Recommended: A.** When you say 'build it now', the agent tells you the load in one line, uses the existing override and starts. The override is recorded, and an agent never uses it on its own idea. The skill's 'never override' line changes to match. Capability: up. Friction: down. It is your machine, and the limit is a courtesy between sessions. Other sessions' builds and timed tests may slow down or fail.

Checked: 135/23.2.7#18, 135/23.2.7#23, 135/23.2.3#16, 135/20.2#12; skills/load-aware-scheduling/SKILL.md step 5

Items: T-134, Q-288

### g6-d01. Publishing a page that contradicts a validated fact

Conflict, high importance, Knowledge and research

May a topic page be published when one of its statements contradicts something already validated?

One rule says such a page fails and is never shown. The newer rule, where statements carry marks, does not list this case. The code publishes the page and marks that statement 'failed verification'.

- A: Publish, but remove the statement, or show it under 'Contested' beside the validated fact (the reader sees both sides)
- B: Fail the whole page and keep the earlier version (strictest; one bad sentence blocks the page)
- C: Keep today's behaviour (published, with a mark on the statement)

**Recommended: A.** Publish the page and show the statement under 'Contested' beside the validated fact, with the fact named first. Never drop the statement silently, because the model that spotted the conflict can be wrong. Capability: up. Friction: down. Records that are later trusted: the validated fact keeps its standing and the reader sees the conflict.

Checked: 057/3.3#4, 144/2.3#18, 144/13#7, 144/13#17, 139/11#2; crates/delphi-engine/src/library_page_validate.rs lines 779-880 (classify_units), hard_lines

Items: X-62

### g7-d01. The app's Connect button cannot finish

Possible theater, high importance, The desktop app

How should the app confirm connecting, updating or removing a host such as Claude Code?

Settings shows the exact plan, then asks you to type a phrase and press Confirm & Run. From the code, the run then fails: the command it starts asks for a second phrase at a terminal, and the background daemon has none. The specified Remove and Copy Command buttons are missing too.

- A: One click on Confirm & Run, tied to the plan shown and the app key's control permission; the daemon passes that consent on; add Remove and Copy Command. (it works, with no typed phrase)
- B: As A, but keep the typed phrase in the app. (it works, with extra typing)
- C: Make the app show and copy the command only. (you connect hosts at a terminal)

**Recommended: A.** The app shows the exact plan, and one click on Confirm & Run connects, updates or removes the host with no typed phrase. The daemon passes on consent tied to that one plan and it works once. Add Remove and Copy Command. Do not add a public command-line option that skips the question. Capability: up. Friction: down. A change outside the workspace still needs your act: the click is tied to the plan shown and to a key with the control permission.

Checked: 152/2#5, 152/2#7, 152/2#8, 152/3#3; crates/delphi-engine/src/app_connect.rs:89-112; service.rs:6722-6744; crates/delphi/src/connect_cmd.rs:779; connect_run.rs:26-42 (opens /dev/tty); crates/delphi-core/src/starter.rs; app/src/screens/Settings.tsx:154-175. Read, not run.

Items: T-229, T-230, X-529

### g8-d01. Does clearing the prompt history clear every copy?

Conflict, high importance, Memory, learning and records

When you purge the prompt history, should the copies of your prompts in other Delphi logs go too, or stay and be named?

One rule promises no prompt text is left anywhere under the Delphi home. In fact the mission logs and the artifact prompt log keep it; the install question says so for the mission logs, but the purge command names neither. The artifact prompt log also has no rule for how long it is kept.

- A: Keep the other logs, correct the promise, and have purge name each place that still holds prompts, with path and size (honest and cheap; text remains)
- B: Make purge erase prompts from those logs too, and set a keeping time for the artifact prompt log (real erasure; larger build that must keep the logs verifiable)

**Recommended: A.** Correct the promise. Purge clears the prompt history, then lists every other log that still holds your prompts, with its path and size. Give the artifact prompt log a stated keeping time as well. Capability: up. Friction: same. Records that are later trusted stay intact. What is given up is one-step erasure of every copy; the text is on your own machine and is now named.

Checked: 102/11#8, 102/7#8, 102/14#7, 102/3.5#5, 070/3#7; docs/reference/config.md:235; crates/delphi-engine/src/history_consent.rs:31; history_residue_tests.rs header; crates/delphi/src/history_cmd.rs purge branch

Items: X-71, Q-393

### g8-d02. May an unattended run accept new release files?

Conflict, high importance, Installing and updating

May a `delphi run` started by a script or timer accept the built-in files of a newly installed signed release?

One rule says no `delphi run` can trigger this; a later one says the first `delphi chat` or `delphi run` after an upgrade does it. The code does it for every `delphi run`, with no check for a person or terminal. The charter names only the operator running `delphi update` as the exception.

- A: Only an interactive start accepts them; an unattended run leaves them pending and says so (matches the charter)
- B: Any `delphi run` of a signed build accepts them (no stale files; the charter must be amended)

**Recommended: A.** A run with nobody at a terminal goes ahead on the files you already approved and prints one line saying new release files wait for `delphi update`. An interactive start may accept them. The charter names only `delphi update` today, so add one line to it for interactive starts. Capability: same. Friction: same. Unattended work must not approve the files that instruct agents. The cost is that a timer job uses the older files until you next update or start Delphi yourself.

Checked: 006/3.7#5, 006 A7.5#45, 036/2#4, 036/2#8; crates/delphi/src/main.rs:1698-1710; crates/delphi/src/update.rs:245-262; GOVERNANCE.md section 5.7

Items: X-316

### g8-d03. Refuse unsigned tagged releases by default now?

Gap, high importance, Installing and updating

Should Delphi now refuse a tagged release that is not signed, unless you pass a flag?

You decided to turn this on after three consecutive signed releases, with the doctor showing a signed release on your installs. The signing job, which also verifies, passed for 0.7.3, 0.7.4 and 0.7.5, all made after the release key. I did not check the doctor on your installs.

- A: Turn it on for tagged releases, with `--allow-unsigned` for people who build from source (meets your own condition)
- B: Keep it opt-in for now (no change)

**Recommended: A.** Look at the doctor on your installs first, because that half of your condition is unchecked. Then refuse unsigned tagged releases by default, with `--allow-unsigned` as the way past. Development and source builds are not affected. Capability: same. Friction: same. What an install may bring onto your machine is input that is not yours. Signed releases install as before, so you should notice nothing.

Checked: 036/8#3; release-keys.json; .github/workflows/release.yml sign job; GitHub runs 49057862279, 49357566074, 50699112318 (sign: success)

Items: Q-501

### g8-d04. What checks a download made by delphi update?

Gap, high importance, Installing and updating

Should `delphi update` also check who built the download, as the installer now does?

The installer checks GitHub's build record before it runs anything. The updater checks only the checksum published beside the file, and its own comments point to a separate manual check. An unsigned release from the project repository is accepted unless you ask for signed ones.

- A: Give the updater the same build-record check as the installer (same protection; a little work)
- B: Keep the checksum and rely on the release signature default (simpler; weaker until that default is on)

**Recommended: A.** `delphi update` runs the installer's build-record check by itself and asks nothing. If that check cannot run on a machine, a valid release signature is enough, so nobody needs an extra tool to update. Capability: up. Friction: same. A download is input that is not yours, and updates are the most used way in.

Checked: 154/13#9, 036/7#2; crates/delphi/src/selfupdate.rs:1-20, 490-493; install.sh:118-255

Items: Q-509

### g8-d05. Who vouches for text published to a shared store?

Conflict, high importance, Sharing between people and installs

When you publish a file to a shared Xenia store, should Delphi look up its trust and approval itself instead of taking the command's word?

The rules say the trust level comes from Delphi's records and that only approved content can be published. The publish command always stamps 'agent-made', whatever the file's history, and 'approved' is just the `--promoted` switch. The scope check, the secret scan and your approval of the exact bytes are the real guards.

- A: Read the trust level from the file's own record, never raise it, and drop `--promoted` (web-derived text cannot be shown as cleaner than it is)
- B: Look up both the trust level and a promotion record (strictest; needs a record that may not exist)
- C: Keep today's behaviour and say both are the publisher's statement (no work; the label can be wrong)

**Recommended: A.** Publish reads the trust level from the file's own record and never raises it. A file with no record is still publishable, at agent-made at most, and the preview says its history is unknown. Remove `--promoted`. Capability: up. Friction: down. Trust is computed, never declared, and other people rely on this label. You lose only a switch that proved nothing.

Checked: 011/5.1#7, 011/7.1#3, 011/7.1#7; crates/delphi-core/src/xenia_action.rs:90-120; crates/delphi-core/src/xenia_publish.rs:16,159,246

Items: X-91, T-249

### g8-d06. Must trust approvals be typed at a terminal?

Possible theater, high importance, Sharing between people and installs

For raising a bundle's trust, connecting its outside service, or signing it, may your click in the app or your own words in a host session replace typing a name at a terminal?

All three need a terminal and a typed name. A connection is confirmed when mapped and again when its tools are pinned and ratified; publishing asks again after signing. These acts do guard kept boundaries: trust, what leaves the machine, and records others rely on.

- A: One approval for each act, covering the exact bytes, answerable at a terminal or in the paired app; mapping and pinning become one, and publish can sign in the same step
- B: As A, and also accept your own words in a host session, recorded verbatim
- C: Keep terminal-only (no change)

**Recommended: A.** One approval for each act, at a terminal or in the paired app, covering the exact bytes. For a service, it covers the address and the exact tool list, and Delphi asks again only if they change. Publish signs in the same step. Typing a token or key stays at the terminal. Capability: up. Friction: down. Trust, what leaves the machine and signed records still need your own act. Words in a host session are left out because an agent there could report them for you.

Checked: 024/3.7#5, 025/4.1#3, 025/10.3#5, 027/2.5#2, 027/8#4, 027/10.4#7; crates/delphi/src/bundle_pack.rs:26-80; bundle_connect.rs:133,278,306; GOVERNANCE.md 5.7, 5.13

Items: T-255, T-257, T-262

### g1-d05. Unattended commands outside the sandbox

Possible theater, medium importance, Authority and approvals

Should the "mission-auto" permission mode also run ordinary commands without asking while you are present?

With the sandbox off, one text says every command shows a card, and another says one approval per task. In the code, `shell-auto` and `mission-auto` skip the card only for shell lines Delphi judges safe. The charter says code runs without approval only inside a sandbox.

- A: While you are attending, `mission-auto` also covers ordinary commands; destructive ones still ask (needs a charter change)
- B: Ask once per task, then run ordinary commands (needs a charter change)
- C: Keep today's code and correct the text

**Recommended: A.** While you are present and have chosen mission-auto, ordinary commands run without a card. Destructive commands still ask, and tasks that read untrusted text still may not run them. Unattended runs keep the card. You must approve the charter change first. Capability: up. Friction: down. Unattended work and trust limits stay guarded. What is given up is the charter rule that code runs without approval only in a sandbox, and only for a mode you turn on yourself, as host tools offer.

Checked: 008/4#5, 008/4#21, 061/4#2-3; GOVERNANCE.md 5.5; crates/delphi-engine/src/approval.rs:50-83, 329-336

Items: X-5, T-6

### g1-d06. Always-allow rules for python, node, bash and similar

Possible theater, medium importance, Authority and approvals

Should an always-allow rule you ratified work when it names an interpreter or wrapper, such as `python3 -m pytest`?

A rule naming any of 22 programs, including python, node, bash, env and sudo, never matches. The card always appears, although you wrote and ratified the rule.

- A: Honour it when it is an exact command with no wildcard, and warn when you ratify it
- B: Honour any such rule, with a warning (a broad rule would allow almost anything)
- C: Keep ignoring them, and say so when the rule is ratified

**Recommended: A.** Honour a ratified rule that names an exact command, such as python3 -m pytest, and show one warning when you ratify it. A rule with a wildcard after an interpreter is refused at that moment with the reason, not silently ignored later. Capability: up. Friction: down. Ratifying is your approval, so the goal holds. The files the command runs can still change after you ratify, and the warning should say that.

Checked: 008/4#17; crates/delphi-engine/src/exec.rs:365-367

Items: T-8

### g1-d07. Your deny hooks on Claude Code seats

Conflict, medium importance, Authority and approvals

Should your deny hooks also check actions of a Claude Code or agy seat that a permission mode allows without a card?

A deny hook is your own script that can refuse an action. The code runs it on every card, including cards from such seats, but not on their actions that a mode lets through. Delphi also drops native Claude hooks that could approve an action, so for those actions you have no guard.

- A: Run deny hooks on these actions too, and keep dropping native hooks that can approve
- B: Leave the gap and state it plainly
- C: Also accept native Claude hooks that only deny (Delphi cannot prove in advance that a hook only denies)

**Recommended: A.** Run your deny hooks on every action Delphi sees from these seats, including those a mode lets through. Keep dropping native hooks that could approve. If a seat's action does not reach Delphi, say so in the run record. Capability: up. Friction: same. A hook may only tighten, and Delphi's approvals stay yours. Slow hooks will add a little time to each action.

Checked: 018/4#5-6, 018/5#5, 018/6#2; crates/delphi-engine/src/engine.rs:3516, 4139; harness_run.rs:535-536, 572-573; harness_opts.rs:120

Items: X-99, T-1

### g1-d09. What the chat may see of untrusted text

Possible theater, medium importance, Trust, taint and privacy

May the orchestrator in your chat read untrusted passages, and its own earlier replies about them, as labelled text?

It gets a worker's report on untrusted text as labelled text, and the turn's trust drops. For Delphi's own read tools, search results and its own earlier reply, it gets only a pointer. So "do what you just suggested" can fail, although another rule says it works.

- A: Give it all of these as labelled text and lower the turn's trust, once the needed mid-turn check is built
- B: Do this only for its own earlier replies
- C: Keep pointers

**Recommended: A.** Give the orchestrator the passages, search results and its own earlier replies as labelled text, and lower the turn's trust. Turn this on only when the mid-turn trust check is built. Then "do what you just suggested" works. Capability: up. Friction: down. Trust is still computed by Delphi and drops with what is read. The cost is that such turns will ask more often before a risky action.

Checked: 058/24.10#10, 058/24.19.2#5, 058/24.19.2#28, 058/24.8#18, 058/24.19.7#5, 058/24.13#9, 058/24.19.9#3; planner_inputs.rs header

Items: X-9, T-17, T-19

### g1-d12. Changing privacy labels on your words

Possible theater, medium importance, Trust, taint and privacy

May a host agent change a privacy label or clear a private mark when you tell it to in chat?

Setting or clearing a label is refused without a terminal, even on your direct instruction. For the private mark, you said an agent with your explicit permission may clear it, but no form for that permission exists. With the console going away, no replacement place is named.

- A: An agent may add private or confidential on your words; clearing, or marking internal, also works with your quoted words recorded; the app and a terminal always work
- B: As A for adding, but clearing stays at a terminal or in the app
- C: Keep everything at a terminal, and add the app

**Recommended: other.** An agent may add private or confidential on your words. When you ask it to clear a label or mark something internal, it prepares the change and you confirm once in the app or with a yes in Delphi's own chat. You never need to type the terminal command, though it still works. Capability: up. Friction: down. Clearing a label opens what may leave the machine, so it stays your own act. An agent's quote of your words is not proof enough, because text it read could have prompted it. The checker preferred B: The checker's pick makes you go and do the clearing yourself; this lets the agent prepare it, which honours your words about an agent with permission.

Checked: 121/17#6, 121/3#15, 121/5#10, 103/7.1#8, 103/7.1#11, 103/4.2#7, 103/4.3#3; crates/delphi/src/handling_cmd.rs:55,361,433; private_read.rs header

Items: T-25, Q-53, Q-54

### g1-d13. Asking before private material goes in a document

Gap, medium importance, Trust, taint and privacy

When should Delphi ask before using private material in a document or deck?

The rule, not built yet, leaves a placeholder and asks you once per document, even if you named the material in your request. Whether an unattributed paraphrase needs the question is still open.

- A: Skip the question when your request already names the item; otherwise ask, paraphrases included
- B: Ask only before quoting or naming someone; a paraphrase goes in with the private label
- C: Always ask

**Recommended: A.** If your request names the item, use it without asking. Otherwise write the draft with placeholders and ask once for the whole document, paraphrases included. The document keeps its private label. Capability: up. Friction: down. You still decide what private material goes into work output. Asking once per document keeps the cost low.

Checked: 121/5#5-11, 121/16#4, 103/7.1#3, 141/1.1#5 (not built)

Items: T-26, Q-52

### g1-d16. Checking connector identity at each Claude launch

Possible theater, medium importance, Trust, taint and privacy

Should Delphi keep refusing to use your connectors with a new Claude version until that version is added to its list?

Where Claude does not say which account a connector call uses, Delphi matches connectors by name, only for listed Claude versions, and checks an id at launch. A mismatch stops the launch. The text admits this proves neither the account nor the route, and no one is named to add new versions.

- A: Keep matching by tool name and asking per call; drop the version list and the id check
- B: Keep both, name who adds a version, and show a clear message when yours is not listed
- C: Keep the id check, but warn instead of refusing

**Recommended: A.** Match connectors by tool name and keep the card for each call that writes or sends. Drop the version list and the id check, so a Claude update no longer takes your connectors away. Capability: up. Friction: down. The per-call card still guards what leaves the machine. What is given up is catching a connector swapped at launch, a check that never proved the account anyway.

Checked: 058/24.17#4-7; crates/delphi-engine/src/harness.rs:126, 358-362, 2851

Items: T-16, Q-37

### g1-d17. Finishing the "trust this sender" design

Gap, medium importance, Trust, taint and privacy

Should Delphi keep the plan to let you trust a sender, or give standing permission for a type of task?

The design is approved but the trust cards are not built, and some of it was replaced by later changes. Key parts are missing: which trust level a card offers, its layout, how a sender is proven on each channel, what counts as a type of task, the routing table and the cost limit.

- A: Keep it as a plan marked not built, list the missing parts, and finish the design before any build
- B: Withdraw it and keep only one-item approvals
- C: Finish the design now

**Recommended: A.** Keep it as a plan marked not built, with the missing parts listed. One-item approvals work until then. Finish the design before anyone builds it. Capability: same. Friction: same. Who is trusted is your decision and must not be filled in by a builder's guess. The feature would later reduce cards, so it is worth keeping.

Checked: 058/24.15#30-31, #44, #67-75, #156, 145/12#2, 058/24.19.2#14-15; reader_findings.rs header; tracker 058/E4-S2.md (superseded)

Items: Q-41, Q-42, Q-43, Q-44, Q-49, Q-50

### g1-d21. Run limits in dollars

Gap, medium importance, Authority and approvals

Should the limit on a `delphi run` be counted in tokens or share of your plan instead of dollars?

`--budget` accepts only a dollar amount. On a subscription a dollar figure does not measure what you use up.

- A: Accept a token count or a share of your plan; keep dollars only for paid API access
- B: Keep dollars only

**Recommended: A.** Let the run limit take a token count or a share of your plan. Keep dollars only for paid API access. If the plan share cannot be read, say so and use tokens. Capability: up. Friction: down. It follows your wish for limits in tokens or plan share, and it makes the limit on unattended runs real.

Checked: 016/5#2; crates/delphi/src/run.rs:152-154

Items: Q-32

### g1-d28. When macOS blocks a background start

Gap, medium importance, Authority and approvals

What should Delphi do when macOS blocks its background service from a project folder, or asks for the keychain again after an update?

Starting over ssh already falls back to a simpler method and says so. For projects in Documents, Desktop or Downloads, and for keychain prompts after an update, no behaviour is defined or tested.

- A: Stop with a message that names the cause and the fix
- B: Fall back to starting from the terminal, and say so

**Recommended: B.** Start from the terminal instead, and say what macOS blocked and how to fix it for good. For a repeated keychain question after an update, show a message that names the cause, because a fallback does not help there. Test both on a real Mac first. Capability: up. Friction: down. Work continues and nothing fails silently. The fallback may stop when you log out, so unattended work must be told that.

Checked: 137/4.2#14, 137/6#7; tracker 137/S2b.md lines 12 and 22

Items: Q-1

### g2-d03. Administrative cards that expire after five minutes

Possible theater, medium importance, The agents

Should an administrative card keep its own five-minute limit?

The text says an unanswered administrative card is denied after 5 minutes. The shipped setting for all cards is 10 minutes, and I found no separate 5-minute limit in the code. The charter says an unanswered card is always denied, never approved.

- A: Use the one common card limit for these cards too (no special case; no charter change)
- B: Let attended cards wait until you answer (you lose nothing by stepping away; the charter's timeout wording and the other card rules may need to change)
- C: Build the separate 5-minute limit

**Recommended: A.** Use the one common card limit and drop the five-minute rule. When a card expires, let you raise it again in one step, as a new card with a new identity. Capability: same. Friction: down. An unanswered card is still denied, never approved, so unattended work stays safe.

Checked: 069/4.2#10, 069/9#3; GOVERNANCE.md 5.4; CARD-6 in authority/02-approvals-and-cards.md; config.example.toml approval_timeout_sec = 600; boot.rs

Items: T-29

### g2-d04. Administrative proposals after reading outside text

Possible theater, medium importance, The agents

After reading a web page or other outside text, may the administrator still show you a card proposing a change?

Delphi refuses the proposal outright once the administrator's run holds outside text. So after reading a provider's help page it cannot propose the fix you asked for. You would have seen the exact command and decided yourself.

- A: Keep the refusal; the administrator tells you the command and you run it
- B: Show the card, marked as influenced by outside text, but only with a command Delphi builds itself

**Recommended: B.** Once Delphi builds the command itself, show the card with a clear 'influenced by outside text' mark, and point out any value that came from that text. Until that is built, keep the refusal and have the administrator give you the command to run. Capability: up. Friction: down. Taint and trust: the mark stays, outside text can never approve anything, and you decide on the exact command. What is given up is a hard stop, so a careless yes becomes possible. The checker preferred A: The checker says B becomes reasonable once Delphi builds the command, and I recommend that build in the item on the administrator's card, so choose B now and order the work.

Checked: 069/2#5, 069/4.2#6; tools.rs propose_admin_action (untrusted_context_mutation_denied); GOVERNANCE.md 4.3 and 5.13

Items: T-30

### g2-d05. Defining your own roles

Conflict, medium importance, The agents

Can you define a new role of your own, beyond the thirteen Delphi ships?

One text tells you to define your own role when no shipped role fits. The role format allows only a fixed list of names and a theme must name exactly the shipped roles, so there is no written way to do it. Another text assumes custom roles exist and bars them from reusing a retired role name.

- A: Yes, through your approval of the role file; describe how, and only warn when it reuses a retired name
- B: Yes, but refuse a retired name when the role loads
- C: Not now; remove the promise and say that a bundle specialist under a shipped role is the way to add a craft

**Recommended: C.** Remove the promise, and say plainly that you add a craft as a bundle specialist under a shipped role. Have the orchestrator offer to draft that specialist when no role fits. Capability: same. Friction: down. No security goal is at stake. What is given up for now is a fully separate role with its own name and limits; if you want that later, use A and only warn on a retired name.

Checked: 041/1.1#2, 001/2.1#2, 001/2.3#4, 013/8#5, 158/3.3#2; specs/107 section 12.10 (assumes ratified local roles are listed); no retired-role list found in code

Items: X-123, T-37, Q-73

### g2-d06. Widening a shipped role's permissions yourself

Possible theater, medium importance, The agents

May you, through your own approval, give a shipped role more than it ships with, such as one more folder to write?

An override may only narrow a role. The check refuses any widening, so even your approval cannot allow it. You ratified this as absolute earlier, to prevent approving a widening by accident.

- A: Keep the ban for everyone
- B: Keep it for team and bundle overrides, but allow your own override to widen, shown in full and labelled as a widening when you approve it

**Recommended: B.** Your own override may give a role more, such as one more folder. The approval shows the full change, labelled as a widening. Team and bundle overrides may still only narrow. Capability: up. Friction: down. Ratification stays yours, and imported files still cannot widen a role. This reverses your earlier absolute ban, and an override still cannot lift a charter rule.

Checked: 001/2.3#4, 001/6A#2 (D-21, ratified); GOVERNANCE.md 5.7 and 5.13

Items: T-32

### g2-d07. Who answers when you name a role in an inquiry

Conflict, medium importance, The agents

If you name a role while asking an open research question, should that role lead the answer?

Normally a role you name answers and comes first. For an open inquiry, the scout, red-team and validator take the first places. At most two other named roles follow, and any more are dropped with a note.

- A: The role you name leads; the three inquiry seats still do their phases
- B: Keep the inquiry order as an exception (your named role follows)

**Recommended: A.** The role you name leads and gives the answer. The scout, red-team and validator still do their inquiry steps behind it. Capability: up. Friction: down. Trusted records: the objection and source checks still happen, so the quality of the finding does not drop.

Checked: 107/8.2#12, 107/8.3#4, 107/11.2#29, 107/11.2#30

Items: X-130

### g2-d08. Small changes without a spec: one approval or two

Possible theater, medium importance, The agents

For a small change that needs no spec, is your approval at the merge enough?

A change of at most 2 files and 100 lines may skip the spec. The text asks you to approve it twice: when the work folder is made, and again at the merge.

- A: Approve once, at the merge, when you are present; keep both for unattended work
- B: Keep both approvals

**Recommended: A.** When you are present, Delphi makes the isolated copy at once and asks you only at the merge. Unattended work keeps both approvals. Capability: same. Friction: down. Merges stay yours: you approve the real result, and the size limit and governed paths still apply.

Checked: 003/3.1#7 to 003/3.1#11; crates/delphi/src/merge/check.rs (the exemption at merge)

Items: T-38

### g2-d09. The default five-dollar limit on a mission

Possible theater, medium importance, The agents

Should a mission you are directing stop at a default limit of 5 dollars?

The shipped config stops a mission at 5 dollars and asks you. The limit is reserved before each call, so it can refuse the next one. Subscription seats use a separate token budget instead.

- A: While you are present, only warn; keep the hard stop for unattended runs, expressed in tokens or a share of your limit
- B: Keep the hard stop everywhere, but express it in tokens
- C: Keep today's 5-dollar stop

**Recommended: A.** While you are present, show a warning in tokens or plan share and keep working. Unattended runs keep a hard stop in the same units, and other model families' seats keep their own caps. Capability: up. Friction: down. Unattended work and other families' tokens stay limited. What is given up is an automatic stop on an attended mission that uses a paid API key, so the warning must be easy to see.

Checked: 003/3.2#6, 003/3.2#8; crates/delphi/config.example.toml [budget] mission_budget_usd = 5.0, on_budget_exhausted = escalate

Items: T-39

### g2-d10. Using personal details in an inquiry on your word

Possible theater, medium importance, The agents

May you tell the orchestrator to include a personal detail in a brief that stays with your own host's model?

For open inquiries, personal details are stripped from every brief, record, web query and scratch file. Your consent never changes that. It is written advice that code cannot enforce.

- A: Your explicit word covers a brief to a worker of the same model family; records, web queries and other families stay absolute
- B: Keep it absolute everywhere

**Recommended: A.** When you say so, the orchestrator may put the detail you named in a brief to a worker of the same model family and provider. Records, web queries, scratch files and other families never get it. Capability: up. Friction: down. What leaves the machine: that provider already has the detail from your session, so nothing new leaves. The worker must be told not to write it down, and that part is advice, not code.

Checked: 107/11.3#9, 107/11.3#12, 107/11.3#19

Items: T-40

### g2-d11. Asking the orchestrator to make an edit itself

Possible theater, medium importance, The agents

If you tell the orchestrator to make a small edit itself, may it?

Its instructions say it never edits code, specs, skills or docs, and must hand the work to another role. No exception covers your direct instruction. The charter also says it may not write production code.

- A: Keep the default, but your direct instruction allows code and docs edits; specs keep their own rules (needs a small charter change)
- B: Keep the rule without exception

**Recommended: A.** The orchestrator still hands work on by default, but makes a small code or docs edit itself when you tell it to. Specs and other governed files keep their own rules. Capability: up. Friction: down. Your merge and spec approvals still apply to the result. It needs a small charter change, and gives up some separation between directing and building for that one edit.

Checked: 107/10.2#3, 107/10.2#4; agents/orchestrator/AGENT.md section 2 item 11; GOVERNANCE.md section 2 table

Items: T-42

### g2-d14. New homes for controls that live in the old console

Gap, medium importance, The agents

Where should console-only controls live once the old terminal console is deleted?

Texts still place the administrative card, solo mode, blocking a role, addressing roles, theme review and the 'who has the floor' notice in the console that will be removed. The line-based chat already takes the solo and block commands. I found no code for the floor notice.

- A: The app gets theme review, the administrative card and these switches; chat keeps what it has; drop the automatic floor notice
- B: The same, but also build the floor notice as a fixed rule in code, not a model call each turn
- C: Leave the homes open and settle them when the console is removed

**Recommended: A.** The app gets theme review, the administrative card and the switches for solo mode, blocking and addressing roles. Chat keeps its commands and can also answer the administrative card; drop the floor notice, and do not delete the old console until these work. Capability: same. Friction: down. Approvals stay yours and always have a working place to be answered. Only an unbuilt notice is given up.

Checked: 063/3.3#3, 063/6#4, 069/4.2#7, 001/6.5#5; AGENTS.md (ui/ is frozen); crates/delphi/src/chat.rs input parsing; no match for the floor text in crates or ui/src

Items: X-121, Q-89, Q-63

### g2-d23. A spec without an 'Options considered' section

Possible theater, medium importance, The agents

Should a missing 'Options considered' section stay a warning for good?

The rule says it becomes an error after one release; the code still gives a warning. But a repository test already fails on any such spec, so it blocks in practice. One approved spec broke the main branch this way, and fixing it needed another approval.

- A: A warning for good; the test no longer fails on it
- B: Make it an error, caught before a spec can merge
- C: Leave the mix as it is

**Recommended: A.** Keep a missing 'Options considered' section as a warning for good, shown when you approve the spec. Change the repository test so that it no longer fails on it. Capability: same. Friction: down. Spec approval stays yours, and it is the real check. A heading never proved that options were weighed.

Checked: 124/7#4, 158/8#2, 124/20.2#2; crates/delphi/src/lint.rs OPTIONS_CONSIDERED_LEVEL and the_options_rule_starts_as_a_warning_and_the_repo_has_no_finding

Items: X-126, T-35

### g2-d25. File paths in messages between your own projects

Possible theater, medium importance, The agents

Should a message between two of your projects on this machine be refused because it names a file path or the other project?

Such a message is refused when it crosses to another workspace or project. The same check was dropped between sessions of one project, because both run as you and can read the same files. A private project's name is also refused.

- A: Allow paths and ordinary project names while the message stays on this machine; still refuse private project names
- B: Keep refusing all three

**Recommended: A.** Messages between your projects on this machine may name file paths and ordinary projects. A private project's name is still refused, and the refusal says which word to change. Capability: up. Friction: down. What leaves the machine: nothing does here. If such a message is later exported or sent off the machine, the full check must run then.

Checked: 001/6E.5#4, 001/6H.3#32, 001/6E.8#9

Items: T-48

### g2-d26. Messaging when one app holds two conversations

Possible theater, medium importance, The agents

When one host app runs two conversations at once, should they still be able to send messages?

Neither can send or read session messages, because Delphi cannot tell which one is calling. An app with several tabs may hit this often. Reading under the wrong name would file one conversation's messages under the other.

- A: Allow sending, shown as 'one of N sessions in this app'; keep reading refused
- B: Refuse both until the host gives a reliable signal

**Recommended: A.** Allow sending, shown as 'one of N sessions in this app', and tell the sender that replies cannot be read there yet. Reading stays refused until the host can tell the conversations apart; if any of the N has read outside messages, the message carries that label. Capability: up. Friction: down. Trusted records stay honest, because the sender is shown as uncertain and the stricter label is used. The exact sender is given up. The checker preferred B: Only reading can file messages under the wrong conversation; an honestly labelled send does not, so refusing it blocks useful work for little gain.

Checked: 001/6H.2#26, 001/6H.6#27, 001/6H.16#40

Items: T-49

### g3-d03. Protect plugin files you edited when removing Delphi

Conflict, medium importance, Working from a host

When you remove or update Delphi's plugin in Claude Code or Copilot, should Delphi first check for and keep files you changed?

An approved design makes Delphi compare every plugin file and keep the ones you edited. For Claude Code and Copilot that is switched off: remove runs the host's own uninstall commands, so your edits get no protection from Delphi. The text reads as if the protection were on.

- A: Leave removal to the host and say so, with a warning in the plan that edits are lost (no build work)
- B: Switch the protection on, one host at a time (keeps edits; needs checks of how each host disables a plugin)

**Recommended: A.** Let the host's own uninstall do the work. Have the removal plan say in one line that edits inside the plugin folder are lost, and point to your own skills and settings as the place for changes that last. Capability: same. Friction: down. Parity with the host: its uninstall does the same thing. Given up: Delphi will not save edits you made inside the plugin.

Checked: connect_run.rs remove and remove_plan; connect_cmd.rs (delivery_input None for claude-code, copilot, codex); 074/14#3, 074/14#28, 074/14#36, 074/14#44 to #75. What each host's uninstall does to edited files was not run.

Items: X-25, X-153, Q-134, Q-136

### g3-d04. How you confirm a connect or update

Possible theater, medium importance, Working from a host

What should you have to type after running a command that connects, updates or restyles a host?

For Claude Code and Copilot you must enter an exact phrase with a code taken from the plan. Other hosts want a typed yes, and the status line takes [Y/n]. Saying yes to updating a plugin after a Delphi update leads to a second confirmation for the same act.

- A: One form everywhere: show the plan, then one [Y/n] (keep the exact phrase only for a plugin source other than the default)
- B: One typed yes everywhere, asked once
- C: Keep the three forms

**Recommended: A.** Show the plan, then ask one [Y/n], the same for every host. A yes to updating the plugin after a Delphi update covers the whole act. Keep the typed phrase only for a plugin source other than the default. Capability: same. Friction: down. Taint and trust: a different source loads other people's instructions, so the stronger check stays there and only there.

Checked: 074/3#7, 074/3#21, 074/10.2#4, 074/12.4#3, 147/2.6#10, 147/2.7#7; connect_files.rs line 33, connect_theme.rs line 361; GOVERNANCE.md section 5 item 13

Items: T-65, T-66, T-74, X-392

### g3-d05. Let a session you are driving run connect

Possible theater, medium importance, Working from a host

When you ask your host session to connect or update Delphi, or to turn its session hooks back on, may it do so there?

These commands refuse inside an agent session, or need a yes typed at a terminal. The same session could run the host's own plugin command or edit the same files under its normal permissions. One case differs: Delphi's block in your instruction file is loaded into every later session.

- A: Allow all of them on your word in an attended session, showing the change first; keep the refusal for the daemon, Delphi's tools and unattended runs
- B: Allow all except writing the instruction-file block, which keeps its terminal yes
- C: Keep every refusal

**Recommended: A.** When you ask in a session you are driving, it shows the change and makes it, and the host's own permission prompt applies. The daemon, Delphi's own tools and unattended runs are still refused. A plugin source other than the default still needs your typed phrase. Capability: up. Friction: down. Unattended work and input that is not yours stay guarded. Given up: a misled session could write the instruction block that later sessions load, but it can already edit that file under the host's permissions.

Checked: 074/3#6, 074/14#108, 110/3#4, 110/9#5, 147/2.6#10, 105/2#3, 105/8#3; connect_files.rs line 29; GOVERNANCE.md section 5 item 13

Items: T-67, T-72, T-73, T-77

### g3-d06. Refusing when Copilot's plugin looks different

Possible theater, medium importance, Working from a host

When Copilot's plugin has changed since Delphi installed it, or an old copy is left behind, should Delphi refuse or show it and continue?

Remove refuses on any difference, and an ordinary plugin update made outside Delphi counts as one. Connect refuses if it finds a leftover folder, a disabled entry or an existing Delphi plugin source. In each case you get commands to run by hand.

- A: Show what is different and go on when you confirm (record what was found)
- B: Keep refusing and print the manual commands

**Recommended: A.** Show what is different or left over, ask one [Y/n], then finish the job and record what was found. You never have to copy commands out of a refusal. Capability: up. Friction: down. Parity with the host: Copilot's own command would do it. The shown difference covers the risk of removing an install that is not Delphi's.

Checked: 074/9#4, 074/9#6; connect_run.rs removable, addable, leftover and its Copilot removal test

Items: T-70, T-71

### g3-d07. Which copy of a host program Delphi will run

Possible theater, medium importance, Working from a host

Should Delphi run a host program that sits outside its five known folders, or in a folder that others in your group can write to?

Delphi ignores your PATH, so installs through nvm, mise or a custom folder are refused. It also refuses a program under a group-writable folder, except the Homebrew case on a Mac, which passes with a caution. The refusal then prints commands that run that same program.

- A: Fall back to PATH, show the resolved path, and print a caution for group-writable folders; still refuse world-writable or foreign-owned ones
- B: Fall back to PATH, but keep the group-writable refusal
- C: Keep both refusals

**Recommended: A.** Find the program on your PATH when it is not in a known folder, show the resolved path in the plan, and only caution about group-writable folders. Installs through nvm, mise or a custom folder then just work. Still refuse folders anyone can write to and programs owned by another user. Capability: up. Friction: down. Parity with the host: you already run this program daily. Given up: a small guard against another member of your group on a shared machine.

Checked: 074/3#10, 074/13.2#7, 074/13.2#9; connect_cmd.rs lines 231-270 and 322-402

Items: T-68, T-69

### g3-d08. Limits that stop a host's own work

Possible theater, medium importance, Working from a host

Should Delphi stop refusing work because it passes a fixed size or count?

Delphi refuses more than 5 generated role prompts per task or 20 per session, a fifth open Panel (a Council run by your host's own agents), a question over 2,000 characters, and a reading budget outside 10,000 to 200,000 tokens. You decided earlier that local use of Delphi has no quota. The reading budget is the one limit here that bounds tokens Delphi spends.

- A: Remove the prompt caps, set the Panel cap high, accept long questions, and adjust an out-of-range reading budget with a note (reads still stop at the budget)
- B: Remove only the prompt caps
- C: Keep all four

**Recommended: A.** Remove the prompt caps, accept long questions, set the open-Panel cap high enough that only a runaway loop meets it, and adjust an odd reading budget with a note. Reading still stops at its token budget. Capability: up. Friction: down. Limits belong in tokens, and the one token limit here stays. Seats from other families keep their own token ceiling.

Checked: 098/9#5, 098/14#21, 062/9#2, 062/6.5#6, 062/6.5#19, 089/5#5, 086/9#6; mcp_host.rs lines 2173-2178, service.rs lines 2110-2117, host_rpc.rs line 781

Items: T-58, T-64, T-111, T-112

### g3-d09. Messaging, GitHub and tool-setup instructions for hosts

Possible theater, medium importance, Working from a host

May your host use Delphi's instructions for sending messages, syncing GitHub and connecting tool servers?

Those three skills are marked as not for hosts, and the messenger role is refused to them. These are only instructions: the host can already send, use GitHub or change its setup under its own approvals. Two further names on the list cover running a Council, and one of those has no skill file today.

- A: Serve the three skills and the messenger role, with a line saying Delphi's approval cards do not apply there; keep Council moderation inside Delphi
- B: Serve the three skills but keep the messenger role back
- C: Keep all of them inside Delphi

**Recommended: A.** Serve the three skills and the messenger role to your host, each opening with a line that Delphi's approval cards do not apply there and the host's approvals do. Keep Council moderation inside Delphi, and drop the listed name that has no skill file. Capability: up. Friction: down. What leaves the machine: the host's approvals guard its sends, and Delphi's cards still guard Delphi's own. Council records stay trustworthy.

Checked: 098/3.2#4, 098/3.2#5, 098/14#18, 062/4.3#2; skills with locus inside (four files; no council-parliamentarian folder); agents/messenger/AGENT.md line 19; mcp_packs.rs line 589

Items: T-59, T-60, Q-126

### g3-d12. Unbuilt extra checks at merge time

Possible theater, medium importance, Working from a host

Do you still want the remaining merge checks that were planned but never built?

The planned slice is not built. Its plan adds a switch for requiring a spec link, a check that a newly approved spec cites its review, and a comparison of local git hooks with a saved copy. Today's merge code already asks for an approved spec, and a separate lint checks any review a spec cites without requiring one.

- A: Keep only the review check for newly approved specs; drop the switch and the hook comparison
- B: Build all of it as planned
- C: Drop all of it

**Recommended: A.** Check that a newly approved spec cites its review or your written waiver, and accept any review the current rules accept. Report a missing citation in the ordinary pre-commit check, so it never surprises you at merge. Drop the switch and the hook comparison. Capability: same. Friction: same. Spec status is yours and approval records are trusted later. The two dropped parts guard nothing that the merge check on pushed code misses.

Checked: 098/10#8 to #13, 098/13.2#3, 098/18#9; tracker/098/S8.md (not-built); crates/delphi/src/merge/check.rs lines 80-142; crates/delphi/src/lint.rs lines 914-957

Items: T-63, Q-127

### g3-d13. When to repeat live checks of each host

Gap, medium importance, Working from a host

When should Delphi's live checks against Claude Code, Copilot, Codex, Gemini and Antigravity be run again?

No rule says when a recorded result goes stale, and each check spends your tokens. Several facts are still unproven: Codex workers, Antigravity in a full session, Gemini at all, the @delphi mention in Copilot, and opening newer data with an older release. A script may make at most six model calls.

- A: Before each release, for hosts whose version changed, plus a one-time pass on the open list; six calls is a default you can raise
- B: Only when something looks broken
- C: Every host at every release (most tokens)

**Recommended: A.** Before a release, run the checks only for hosts whose version changed, and do the open list once. Let the health report show the last version checked. A check that cannot run is listed as unproven and does not hold the release. Capability: up. Friction: same. Records later trusted: claims about a host should match its current version. The cost is some of your tokens, tied to real change.

Checked: 110/5#2, 110/5#3, 110/1#8, 110/8.1#37, 110/8.3#7, 110/8.3#8, 148/4#16, 148/4#18, 148/4.0#5, 147/7#6, 086/3#17, 098/13.2#9, 098/13.2#13, 074/12.6#10; dev/hosts/lib.sh line 20; tracker/098/S12.md (not-built)

Items: Q-145, T-76, Q-129, Q-143, Q-146, Q-150, Q-151, Q-152, Q-153, Q-154, Q-233, Q-132

### g3-d14. Size ceilings on role instructions

Conflict, medium importance, Working from a host

Which limits on the size of a role's instructions should stay?

Each role has a measured size plus 10 percent. A second, tighter ceiling from the last trimming leaves the builder and writer no room at all, so the 10 percent never applies. An approved but unbuilt change would also let size numbers merge only at a terminal.

- A: Keep size plus 10 percent and the orchestrator's hard cap; retire the tighter ceiling; let a raise merge on your words in chat, shown in the report
- B: The same, but keep the terminal-only merge for raises
- C: Keep every ceiling

**Recommended: A.** Keep size plus 10 percent and the orchestrator's hard cap, and retire the tighter ceiling. A raise goes in the same pull request as the text, shows its token cost in the report, and merges on your words in chat. Capability: up. Friction: down. Merges stay yours. Size grants no authority, so a terminal-only merge guards nothing, and you already said to raise a limit before risking worse results.

Checked: 106/10#6, 106/11#12, 106/18.10#8, #13, #18, 156/1#5, 156/1#10, 156/3#4, 156/3#6; pack_size_tests.rs lines 14-92; no tracker folder for the size-file spec

Items: X-30, T-78, T-79

### g3-d18. Earlier rulings during a Council's blind first round

Conflict, medium importance, Councils and Panels

Should a Council seat be able to find earlier rulings while it forms its first, independent opinion?

The first round is meant to be blind, so earlier rulings are not shown to seats then. The seats can still search the knowledge base, and that search returns past Council records because you wanted agents to find them.

- A: Leave Council records out of search results for a first-round seat only (agents find them everywhere else)
- B: Accept it, and say the first round is blind only to what Delphi hands over

**Recommended: A.** Leave past Council records out of everything a first-round seat can search, including file search and remembered notes, not only the knowledge base. Agents find them everywhere else, and later rounds still see matching rulings. If you name a ruling in the question, the seats may read it. Capability: same. Friction: same. Records later trusted: a ruling is worth more when the first opinions are independent. Given up: a first-round seat may repeat ground already covered.

Checked: 003/4.1#3, 123/9#4, 123/15#3, 123/15#9, 131/3.5#2; tools.rs line 575 (seat reading tools include kb_search), tools.rs lines 937 and 2964

Items: X-43

### g3-d20. Confirming your choice again after a one-family Panel

Possible theater, medium importance, Councils and Panels

After a Panel whose seats were all one model family, should the choice you give your host settle the decision?

If another model family sat, or Delphi ran the Council, the choice your host reports settles it. If every seat was the host's own family, it is shown as a recommendation and you must confirm it in Delphi. You chose this split on 2026-11-17.

- A: Settle it in both cases, recorded as reported by the host and labelled one-family
- B: Keep the second confirmation

**Recommended: A.** The choice you give your host settles the decision in both cases. The record says the host reported it and that the Panel was one family, and you can reopen it. Capability: same. Friction: down. Your approvals stay yours: this records a choice and starts nothing, and it never approves a spec, a merge or a card. Given up: a second look at one-family results, which the label replaces.

Checked: 123/15#3, 123/15#5 to #7; service.rs host_council_choose

Items: T-106

### g3-d21. Token ceiling that ends a Council you started

Possible theater, medium importance, Councils and Panels

When a Council you started reaches its token ceiling, should it stop with nothing decided or let you continue?

The default ceiling is 400,000 tokens. Reaching it ends the Council with no ruling, after the tokens are spent. Setting it to 0 turns it off.

- A: Keep the stop for unattended Councils; when you are present, report the ceiling and let you continue
- B: Keep the stop for all
- C: Turn the ceiling off by default

**Recommended: A.** When you are present, pause at the ceiling, show the tokens used, and let you continue in one step. Without you, stop as today but keep the seats' answers in the record, so you can finish it later without paying twice. Capability: up. Friction: down. Unattended work and other families' tokens stay limited, in tokens. Only a Council with you present can go past the ceiling.

Checked: 123/4#2, 123/15#11; config.example.toml line 143; council.rs test at line 3600

Items: T-107

### g3-d22. Default budget for seats from other model families

Conflict, medium importance, Councils and Panels

How many seats from other model families may one call use by default?

You approved three seats and 200,000 input tokens per task, and 20 seats per mission. The program ships with one seat and 400,000 tokens per call, and I found no per-mission limit in its settings.

- A: Three seats and 400,000 tokens per call, no mission limit (allows a full three-family Panel)
- B: Keep what ships: one seat and 400,000 tokens
- C: Build what you approved, mission limit included

**Recommended: other.** Allow three seats and 400,000 tokens per call by default, so a three-family Panel works without setup. Set no mission limit while you are present, but keep the 20 seats per mission you approved for unattended runs. Capability: up. Friction: down. Other families' tokens and unattended work: your consent still covers each use. Given up: the lower 200,000-token figure you first approved. The checker preferred A: The checker drops the mission limit everywhere; I keep it for unattended runs, where nobody is there to notice the spend. It needs a small build.

Checked: 091/9#4, 104/5#4, 104/12#7; config.example.toml lines 155-158; boot.rs lines 84-89

Items: X-44

### g4-d04. Usage limits on jobs you start yourself

Possible theater, medium importance, Models, carriers and tools

Should Delphi's own daily limits stop background-style jobs that you start by hand?

Jobs such as page rebuilds run through your subscription with a five-hour limit and a daily limit. To pass either you must type a random word at a terminal, or confirm in the app, and nothing passes three times the daily limit. You approved these limits, and the text says they are guesses.

- A: Limits bind only jobs that start by themselves; jobs you start show the expected use and go ahead (no blocks on your own work)
- B: Limits stay, but a plain yes or a flag passes them; the ceiling stays
- C: Keep the typed word and the ceiling

**Recommended: A.** Jobs you start show the expected tokens and share of plan, then run. No typed word and no built-in ceiling. Jobs that start by themselves, or that Delphi's own agents start, keep the limits, and any limit you set yourself still holds. Capability: up. Friction: down. Unattended use stays limited. Given up: a very large job you start can use up your plan's window, and only the provider will stop it.

Checked: 143/2.8#11, 143/2.3#10, 143/2.3#13, 143/5#20, 143/8#8, 143/8#10; docs/reference/config.md:52; tracker 143/F (built, and the daemon accepts 'confirmed' from any console client)

Items: T-101, T-102

### g4-d05. What happens when only a weaker model is left

Possible theater, medium importance, Models, carriers and tools

When you are present and a task can continue only on a weaker model, should it stop and ask?

By default the task saves its work and shows a card. After you accept, Delphi also turns off the automatic edit approvals you chose, so every edit asks again. It is also open whether a task waiting to write should stop at its next approval.

- A: Keep the card as the default, but keep your approval mode once you accept; a pending write simply follows that mode
- B: Continue with a notice when a task is already under way, and keep your approval mode; ask only for new or unattended tasks
- C: Keep today's behaviour (a card, then a card for each edit)

**Recommended: B.** When you are present and a task is under way, continue on the weaker model with a clear notice, and keep the approval mode you chose. Mark the result with the model that made it. New and unattended tasks still wait and ask. Capability: up. Friction: down. Unattended work still waits, and a switch uses only accounts you allowed, within the caps on other companies' models. Given up: some work may be of lower quality before you notice.

Checked: 035/3#6, 035/3#14, 035/5#9, 035/7#4, 002/4.1#34; crates/delphi-adapter/src/config.rs OnWeaker; crates/delphi-engine/src/engine.rs:2617

Items: T-83, T-84, Q-176

### g4-d06. Default block on expensive models

Possible theater, medium importance, Models, carriers and tools

If you never set a cost limit, should Delphi refuse models that cost more than the standard rate?

Today such a model is refused until you raise the limit for that role and ratify it. This applies only where the provider labels costs, which today is Copilot. The rule came from a plan you approved in full, with this alternative noted.

- A: No limit unless you set one; the health check warns about expensive models (your model choice works at once)
- B: Keep the block by default (protects against surprise use, but a task can wait)

**Recommended: A.** Set no cost limit by default. A model you chose works at once, and the health check names the expensive ones. When Delphi picks the model itself, it prefers standard-rate models and says so if it goes higher. Capability: up. Friction: down. Your account and model choice are already ratified, so the block guards only cost. A limit you set still holds, including for unattended work.

Checked: 056/10.5#4, 056/10.5#7, 056/10.11#10; crates/delphi-engine/src/route.rs:248-298; docs/reference/config.md:55

Items: T-81

### g4-d07. Extra confirmations on commands you type yourself

Possible theater, medium importance, Models, carriers and tools

Should a command you typed run without a second yes when only cost, quality or a few new files are at stake?

Four commands refuse or ask again: a Council on cheaper models, model calibration with more than two calls at once, the live test of an account, and creating project folders. The project one asks whenever something is missing, not just the first time. None of these checks guards trust, data or approvals when you typed the command.

- A: Print what will happen and run it; keep the refusal or question when an agent starts it (less friction)
- B: Keep the checks as they are

**Recommended: A.** The four commands print what they will use or create, then run. When one of Delphi's agents starts them, they still refuse or ask. Capability: same. Friction: down. Spending started by an agent stays under your control. Nothing about trust or approvals is given up when you typed the command.

Checked: 035/3#22, 056/10.9#6, 056/10.10#14, 132/4.1#4, 058/5#6; crates/delphi-engine/src/council.rs:258; crates/delphi/src/models_calibrate.rs:148; crates/delphi/src/project.rs:246-270

Items: T-82, T-86, T-98, T-192, Q-409

### g4-d10. Commands your host agent may not run for you

Possible theater, medium importance, Workspaces, projects and daemons

May your coding agent run connector sign-in, project relink and the start-at-login switch when you ask it to?

All three demand that you type at a terminal, so 'do this for me' fails. The texts themselves say a terminal is not proof that it was you. Sign-in touches credentials, relink touches trusted project memory, and start-at-login makes the daemon start with nobody present.

- A: Allow them from a host session on your words, and keep refusing them to Delphi's own agents (the browser sign-in, the account check and the copied-project check still protect you)
- B: Allow relink and start-at-login only; keep the terminal for sign-in
- C: Keep the terminal for all three

**Recommended: A.** Let your coding tool run all three when you ask, and keep refusing them to Delphi's own agents. Sign-in works only for a connector you already ratified, and you finish it in your browser. The health check shows when start-at-login is on and how to turn it off. Capability: up. Friction: down. Credentials stay guarded by the ratified connector, the browser step and the account check. Delphi cannot prove the words were yours, but the terminal never proved that either.

Checked: 010/4#11, 010/4#12, 058/23.2#11, 058/23.2#75, 058/23.4#7, 155/3.1#7, 155/4#2; crates/delphi/src/relink.rs:490; GOVERNANCE.md §5 item 13. The login switch is not built

Items: T-95, T-193, T-201

### g4-d11. Two-worker cap when spending is unknown

Possible theater, medium importance, Models, carriers and tools

While your exact spending cannot be confirmed, should only two new workers be allowed to start between confirmed readings?

You chose to continue below 90% of a limit. The text adds a cap of two new workers, which is not your wording. It is not built, and nothing says where the count is kept or how a worker's token budget is turned into AI credits.

- A: Drop the cap when you are present; keep the 90% line, and estimate running work from this session's average
- B: Keep the cap for unattended runs only, and define where it is counted
- C: Keep the cap everywhere

**Recommended: A.** Do not build the two-worker cap. Keep your 90% line, estimate running work from the session's average, and label the figure as an estimate. Unattended runs are held by their own token limits instead. Capability: up. Friction: down. Unattended work stays limited, by a limit Delphi can enforce. Given up: with an estimate, use can pass 90% before the next confirmed reading.

Checked: 149/10.5#15, 149/10.5#18, 149/10.5#19, 149/10.10#21, 149/10.9#11; crates/delphi-engine/src/spend.rs; no dispatch cap or on_unknown key in crates/

Items: T-87, Q-180, Q-181

### g4-d12. What a spending limit covers

Gap, medium importance, Models, carriers and tools

Does a spending limit you set apply to each session, or to all sessions together?

The limit is saved and used by later sessions. The spending figure covers only the current session, so each new session starts again at zero. Several sessions could together pass the limit unnoticed.

- A: Per session, and say so whenever the limit is shown (works with the figures available)
- B: Across all sessions over a period, such as a month (closer to a real budget, but needs reading more sessions)

**Recommended: A.** The limit applies to each session, and every place that shows it says 'this session only'. Show it in tokens or share of plan where those figures exist. Capability: same. Friction: same. A limit must not promise more than it checks. Given up: several sessions together can pass the figure, so this is not a monthly budget.

Checked: 149/10.1#2, 149/10.5#2, 149/10.5#22, 149/10.4#7, 149/10.6#5

Items: Q-179

### g4-d14. Token and dollar stops on work you are watching

Possible theater, medium importance, Models, carriers and tools

Should Delphi kill a subscription CLI run at 500,000 tokens, or a paid-key run at $2, when you are present?

Both stops apply by default to every run, and a kill loses work in progress. The same CLI started by you has no such stop. For unattended work the stops do guard against runaway use.

- A: Warn and continue when you are present; keep the stops for unattended runs
- B: Keep the stops but raise the defaults
- C: Keep them as they are

**Recommended: A.** When you are present, warn at the limit and keep going, with a stop button in reach. Unattended runs still stop there. State the built-in limits in tokens, not dollars, and always obey a limit you set yourself. Capability: up. Friction: down. Unattended work keeps a hard stop. Given up: on a paid key, a run you do not stop can cost more than $2.

Checked: 009/7#20, 009/7#21, 009/7B#15, 021/4#6; crates/delphi-engine/src/engine.rs:257; crates/delphi-engine/src/harness_run.rs:28, 933, 1332

Items: T-92, T-93

### g4-d15. Card on first use of a connected service

Possible theater, medium importance, Models, carriers and tools

Should each task ask before its first read from a service, such as Drive, that you already connected and approved?

The default asks once per task and per service. The card tells you that the model's provider will see what is read, so it does guard something. Reads through your CLI's own connected accounts can go ahead without this card.

- A: Do not ask for read-only tools you ratified; say who sees the data when you ratify; still ask when an untrusted task sends a search
- B: Keep asking once per task

**Recommended: A.** Reads you ratified run without a card. The ratify screen names the model providers that will see the data. Delphi asks again if a different provider would see it, or if an untrusted task wants to send a search. Capability: same. Friction: down. What leaves the machine is still your decision, made once with the provider named. Given up: the reminder at the start of each task.

Checked: 010/6#3, 010/8#5, 020/5#2; docs/reference/config.md:104; crates/delphi/config.example.toml:726

Items: T-94

### g4-d17. Stopping an agent that repeats itself

Possible theater, medium importance, Models, carriers and tools

When you are present, should Delphi stop an agent that keeps repeating a tool after one warning?

After one warning, six more calls of the same tool, or repeated writes to one file, end the run and hand it to you. That can also stop honest work, such as many reads in a row. The warning can be switched off in settings.

- A: Warn the agent and alert you, but let it continue; keep the stop for unattended runs
- B: Keep the stop everywhere

**Recommended: A.** When you are present, warn the agent, alert you, and let it continue. With nobody watching, stop it as now. Reading many different files should not count as repeating. Capability: up. Friction: down. Unattended runs still end when stuck. Given up: a stuck run you ignore keeps using tokens.

Checked: 045/3#3, 045/8#3; docs/reference/config.md:236; tracker 045/H1 (built)

Items: T-103

### g4-d24. Memory in folders that are not projects

Conflict, medium importance, Workspaces, projects and daemons

When a coding tool runs in a folder that is not a registered project, should it use the shared default project's memory?

You decided earlier that such folders use your personal memory plus a shared default project. The newer rules and the code give coding tools your personal memory only. Terminal and coding tool sessions therefore behave differently.

- A: Personal memory only for coding tools, stated as an exception (unrelated folders do not mix)
- B: Use the default project everywhere, as you first decided (consistent, but lessons from unrelated folders meet)

**Recommended: A.** Coding tools in an unregistered folder use your personal memory only. Say so once, and offer to register the folder in one step. Capability: same. Friction: same. Lessons from unrelated folders do not mix, so saved memory stays reliable. Given up: your earlier choice of one behaviour everywhere.

Checked: 058/3.2#5, 058/3.3#3, 058/12#4, 062/3.3.1#11, 062/3.3.1#23; crates/delphi-engine/src/mcp_project.rs:349

Items: X-280

### g4-d25. What '/new' forgets

Conflict, medium importance, Models, carriers and tools

After '/new', should agents still see a short summary of your earlier sessions?

One text says a new session starts with nothing from before. Another, which the code follows, adds short digests of up to three earlier sessions in the same mission. You are not told this at '/new'.

- A: Keep the short digests and say so at '/new' (continuity)
- B: Forget everything at '/new' (a truly clean start)
- C: Keep them, and add a way to start fully clean

**Recommended: C.** '/new' keeps the short digests and says how many earlier sessions it carries over. One extra word, such as '/new clean', starts with nothing from before. Capability: up. Friction: same. You know what the agents have been told. No other goal is at stake. The checker preferred A: Saying what is carried over does not help someone who wants a clean start. Leaving the digests out is a small addition.

Checked: 030/1#3, 030/9#3, 030/4.2#2; crates/delphi-engine/src/session.rs preamble and past_sessions

Items: X-183

### g4-d26. When a CLI updates itself overnight

Gap, medium importance, Models, carriers and tools

After a subscription CLI updates, should Delphi keep trusting its last test for a while?

These CLIs update about weekly. A new version is treated as untested: it loses its Delphi tools and larger input size until you run a test that uses tokens. That does guard the approval link, which an update can break.

- A: Drop to the limited level at once, but offer or run the small test automatically and tell you the cost (short gap, some tokens)
- B: Keep the old trust for a few days after an update (no gap, but a broken approval link could go unnoticed)
- C: Keep today's manual test

**Recommended: A.** After an update, run the small test automatically at the next use or when idle, and tell you the tokens it used. Until it passes, the CLI works at the limited level. If it fails, say what to do. Capability: up. Friction: down. An untested approval link is never trusted. Given up: a few of your tokens, without a question, about once a week for each CLI.

Checked: 132/4#12, 046/1#6; crates/delphi-engine/src/conformance.rs; crates/delphi-engine/src/capabilities.rs:84

Items: Q-202

### g4-d27. Deleting Copilot's leftover task files

Gap, medium importance, Models, carriers and tools

When should Delphi delete the private Copilot folder it makes for each task?

The folder holds prompts and tool output. Retries of the same task share it. The text says it is not deleted and names nobody to do it.

- A: Delete it when the task ends, after keeping what the log needs
- B: Keep it for a set time, such as 7 days, for debugging
- C: Leave it

**Recommended: A.** Delete the folder once the task and all its retries have ended, after the log has what it needs. If Delphi crashed, remove leftovers at the next start. Capability: same. Friction: same. Private prompts and tool output do not pile up in a second place. Given up: raw files for debugging an old task.

Checked: 051/7#10; crates/delphi-engine/src/harness_run.rs:958-961 (a per-task folder); no specific cleanup found in that file, general scratch cleanup not checked

Items: Q-204

### g4-d29. Live signals the app needs before the console goes

Gap, medium importance, Models, carriers and tools

Which live signs of a working agent must the app show before the old console is deleted?

The old console shows live token use, share of the cap, 'quiet for 3 minutes' and 'repeating itself'. The text ties these to that console. Nothing says which the app must have.

- A: Quiet and repeating warnings plus live tokens; drop the cap meter
- B: All of them
- C: None; accept the loss

**Recommended: A.** Before the old console is deleted, the app must show live tokens, 'quiet for 3 minutes' and 'repeating itself', with a stop button beside them. Drop the cap meter. Capability: same. Friction: same. You can only take over from the automatic stops if you can see trouble. These signals must be ready before those stops become warnings.

Checked: 033/3#2, 033/3#3, 033/3#5; AGENTS.md (ui/ is deleted once the parity checklist closes)

Items: Q-188

### g5-d04. Choosing a Panel when another family is available

Possible theater, medium importance, Specs, approval and review

May you accept a Panel, the smaller review run in your own session, even when another model family could have done the review?

The rule accepts a Panel only when no other family or Council was available, even if you approve it. You can already waive review completely with no reason. Your original words offered a Panel for when nothing else is available, with your approval.

- A: Yes, your words are enough; the reason is recorded when there is one (your choice always stands)
- B: No, a Panel counts only when the alternatives were unavailable (keeps pressure towards an independent review)

**Recommended: A.** Accept a Panel whenever you say so. Delphi still suggests another family first, and the record says it was a Panel and not an independent review. Capability: up. Friction: down. Records that are later trusted stay accurate, because a Panel is never shown as an independent review. Some pressure towards independent review is given up.

Checked: 153/1#3, 153/1#8, 153/1#9, 153/3.4#3, 153/4#2 to 153/4#9

Items: T-117

### g5-d08. Whether to block Delphi's own builds without a spec

Possible theater, medium importance, Specs, approval and review

Should Delphi's background service refuse to start a build of its own when no approved spec is named?

The charter requires an approved spec for any build Delphi dispatches or runs on its own seats. Only the instructions given to the builder say so; no code checks it. The code that sorts files into software and documents is used for the prompt log, not to stop builds.

- A: Build the check for builds Delphi runs itself, and never for work you do in your own tool (the rule becomes real where nobody may be watching)
- B: Keep it as an instruction and always describe it that way (no work, no protection)
- C: Require it only for Delphi's own repository and unattended builds (needs a charter change)

**Recommended: A.** Delphi refuses to start a software build on its own seats when no approved spec is named, and the refusal offers to draft one. Documents, notes and anything you do in your own tool are never stopped. Capability: same. Friction: up. It guards unattended work and spec approval, and the charter already requires it. It adds one step to Delphi's own builds, and that is the price.

Checked: 070/6#8, 070/10#10, 070/10#41, 070/10#54; GOVERNANCE.md section 1.3; context/invariant-enforcement.md lines 35 and 36; crates/delphi-engine/src/engine.rs lines 3617 to 3627

Items: T-114, Q-242

### g5-d09. How much machinery decides the 'needs a spec' message

Possible theater, medium importance, Specs, approval and review

Should Delphi use a simple test to decide whether to show the 'you need a spec' advice?

The approved design, not built yet, walks through nested repositories, reads locked settings and handles many failure cases. The result only changes one sentence of advice. Delphi's own repository is protected separately by CI and the merge steps.

- A: Simple test: show the rule in Delphi's repository and in projects you opted in; elsewhere say specs are optional
- B: Build the approved design (covers more unusual clones, costs more code and tests)

**Recommended: A.** Show the rule in Delphi's own repository and in projects you opted in. Everywhere else Delphi says a spec is optional. Capability: same. Friction: down. The message is only advice, and CI and the merge steps still protect Delphi's repository. An unusual clone may see the wrong sentence.

Checked: 070/10#13, 070/10#14, 070/10#19, 070/10#24, 070/10#25

Items: T-115

### g5-d10. What counts as software too small for a spec

Gap, medium importance, Specs, approval and review

In Delphi's own repository, which code changes are small enough to need no spec?

The charter requires a spec for 'non-trivial' software and does not say what is trivial. A builder has to guess, so two agents can treat the same change differently.

- A: Exempt only changes with no effect on behaviour, such as comments, typos and formatting (clear and narrow)
- B: Also exempt small bug fixes that restore what a spec already says (less friction, more judgement)
- C: Leave the word undefined (flexible, still a guess)

**Recommended: B.** Changes with no effect on behaviour need no spec. A bug fix that restores what an approved spec already says needs no new spec or amendment; its pull request names that spec. A fix that names no spec stays inside the limit the merge command already applies: at most 2 files and 100 lines, and no protected files. Capability: up. Friction: down. Spec approval stays yours, because new behaviour still needs a spec. An agent must judge what counts as restoring, and you can check that when you approve the merge. The charter wording needs your ratification.

Checked: 070/7a#2, 070/10#35; GOVERNANCE.md section 1.3

Items: Q-241

### g5-d15. The check that stops an unfinished builder once

Possible theater, medium importance, Building Delphi

Should Delphi keep refusing a builder's first attempt to stop when its tracker, commit line or test record is missing?

It refuses once, then always lets the builder stop, and nothing later relies on it. This machine's log has 98 stops from 11 to 22 December that were let through still unfinished, and all 98 lacked the test record. The log does not show how often a refusal did help.

- A: Turn it into a reminder that does not refuse (no wasted turn; less pressure to finish)
- B: Keep it for now, and judge again after the rule on running checks is settled (the record may then appear)
- C: Remove it (least code; CI still finds most gaps)

**Recommended: other.** Keep one refusal, but only for a missing tracker or commit line, and only on the branch the builder worked on. Stop asking for the test record until the rule on running checks is settled, then add it back and count how often it helps. Capability: same. Friction: down. No kept boundary depends on it, since CI and your merge approval still apply. For a time, a builder may stop without a test record and not be reminded. The checker preferred B: All 98 logged stops lacked the test record, and some entries say the check looked at the wrong branch, so waiting unchanged keeps wasting turns.

Checked: 135/16.4#4 to 135/16.4#12, 135/16.5#2; ~/.delphi/forge/stops.jsonl (98 rows); crates/delphi/src/stop_check.rs

Items: T-129

### g5-d18. The unbuilt session notes and start summary

Gap, medium importance, Building Delphi

Do you still want forge notes between sessions and a summary of current builds when a session starts?

Both were approved on 2026-12-05, after you asked for them, and neither is built. The status command always shows an empty notes list. Messages between sessions were approved later and cover much of what the notes were for.

- A: Build the start summary only, and drop the notes (shows current builds without a second message system)
- B: Build both as approved
- C: Drop both (sessions use messages and the status command)

**Recommended: A.** Build a short summary at session start showing who is building what and which claims are live. Drop the separate notes and remove the empty notes list from the status command. Capability: up. Friction: down. It helps stop two sessions doing the same work. The summary is information only and approves nothing.

Checked: crates/delphi/src/forge_status.rs line 159; no forge_brief.rs or forge_notes.rs on origin/main; tracker/135/B0.md; specs/001 section 6H (approved 2026-12-18)

Items: X-215

### g6-d02. Approval card when a Delphi agent asks for research

Possible theater, medium importance, Knowledge and research

May one of Delphi's own agents start research without a card when it is answering your request and has read nothing untrusted?

Every such request raises a card, and no permission mode can approve it. The same request from a host tool such as Claude Code raises no card. The card does guard something: the topic goes to a search engine, and an agent misled by outside text could ask on its own.

- A: No card when the agent is answering your turn and has read nothing untrusted; keep the card otherwise
- B: Keep the card for every request

**Recommended: A.** When you ask an agent something and it has read nothing untrusted, it starts the research at once and tells you the topic. The card stays when it has read outside text or acts on its own. Delphi's own record decides which case applies, never the agent's word. Capability: up. Friction: down. What leaves the machine: the topic still passes the privacy check, and an agent misled by outside text still has to ask.

Checked: 058/20#3, 066/6#7, 112/1.1#4; crates/delphi-engine/src/tools.rs request_research definition

Items: T-136

### g6-d03. Token limits on work you start yourself

Possible theater, medium importance, Knowledge and research

Should Delphi's token and page limits stop work you asked for, or only show you the spend?

The daily page limit (20) also stops pages you request. Weekly page tokens, job limits and the validator's 15% share of a task's tokens can also stop your work or need a typed confirmation, and a higher ceiling cannot be passed at all. The rules promise an exemption when checking facts is the task itself, but I found none in the validator code.

- A: Show the spend and carry on for work you ask for; keep the limits for background work and for work agents start
- B: Keep the limits, but let one flag pass any of them
- C: Keep everything as it is

**Recommended: A.** Work you ask for shows its spend in tokens and plan share and carries on. Limits still stop background work, automatic pages and work an agent starts. Using another model family's tokens keeps its own rule. Capability: up. Friction: down. Unattended work stays limited. What is given up is an automatic stop on a large job you started, so the spend must show while it runs and stopping must be easy.

Checked: 057/6#2, 139/2.3#9, 144/2.7#15, 142/2.7#3, 040/20.1#2, 040/20.1#4, 040/20.1#5, 040/20.3#2, 040/25#12, 040/25#14, 064/8#2; library_page_search.rs line 562, library_topics.rs line 1591, page_run.rs page_admission, crates/delphi/src/bridge_cmd.rs preflight, fact_audit.rs

Items: T-147, T-155, T-159, T-160, T-163, Q-330

### g6-d04. Volume limits on research handed to Delphi

Possible theater, medium importance, Knowledge and research

Should Delphi refuse research from your host tool, or pages you import, once a volume limit is passed?

A host session is refused after 10 research hand-overs an hour, 12 search queries in a run, or 120 sources and 16 MiB an hour. All sessions together stop at 300 sources and 64 MiB an hour, and a workspace stops at 2,000 imported summary pages. The limits do slow a misled session that floods the library, but everything stored is already marked untrusted.

- A: Keep the size limits per call; turn the hourly, per-run and workspace limits into notices
- B: Keep all limits, but raise them
- C: Keep everything as it is

**Recommended: A.** Keep the size limit on each call. Past an hourly, per-run or workspace figure, save the research anyway and show one notice naming the session and the amount. Capability: up. Friction: down. Taint still holds, because everything stored stays marked untrusted. What is given up is the brake on a misled session: openly licensed text is never cleared out automatically, so the notice must be easy to see and one session's additions easy to remove.

Checked: 113/2#8, 119/2.1#6, 142/2.2#16, 142/8#13, 068/9#9, 068/2#8; docs/reference/config.md lines 192-193; host_capture.rs; library_private.rs eviction_plan; kb_import.rs line 363

Items: T-137, T-138, T-156, T-162

### g6-d05. Copying and printing text kept for reading only

Possible theater, medium importance, Knowledge and research

Should Delphi stop you from copying, printing or saving long passages of a page whose licence is unknown?

Delphi keeps the full text of such pages on your machine. The app refuses to copy or print more than a short part, and a document or deck quoting too much is refused when it is written. You can still open the same page in a browser, and sending, bundling and publishing have their own checks.

- A: Show a notice when copying, printing or writing a local file; refuse only when something is sent, bundled or published
- B: Allow copy and print with a notice, but still refuse documents and decks, because they are usually made to be shared
- C: Keep all the refusals

**Recommended: A.** Copying, printing and writing a local document or deck work, with a short notice that the licence is unknown. The file keeps its mark, so Delphi still refuses to send, bundle or publish long passages from it. Capability: up. Friction: down. What leaves the machine is still checked wherever Delphi does the sending. What is given up is any check on a file you share by hand.

Checked: 142/2.5#7, 142/5#10, 141/2.4#4, 141/2.4#7, 141/2.4#8; app/src/screens/Encyclopedia.tsx lines 646-647 and 743; egress.rs view_decision; held_text.rs senders list

Items: T-151, T-152

### g6-d08. Older research pages still waiting for review

Possible theater, medium importance, Knowledge and research

What should happen to research pages saved by the old research job, including those held for your review?

New research no longer creates these page files; it goes to the library, searchable and marked not validated. Older weak pages and project pages stay out of search until you accept them one by one. Accepting a page changes only whether it can be found, not how far it is trusted.

- A: Convert the old pages to library sources marked not validated, then retire the review step (keep a way to discard)
- B: Make the held pages searchable where they are, marked not validated
- C: Leave them and keep the one-by-one review

**Recommended: A.** Show a dry-run list, then convert the old pages to library sources marked not validated and retire the one-by-one review. Pages you already rejected stay out, the original files are kept, and you can discard any converted page. Capability: up. Friction: down. Taint and trust: conversion makes a page findable and raises no trust.

Checked: 058/13#3, 058/13#4, 058/14#2, 058/14#4, 058/14#7, 112/4#2, 112/4#3, 112/10#2, 100/1.1#5, 040/27#12, 028/10.5#5; research_pending.rs; service.rs test lines 14396 and 14615

Items: X-51, X-57, T-146, Q-300, Q-307

### g6-d09. Agents searching text you chose to keep private

Conflict, medium importance, Knowledge and research

Should Delphi's own agents be able to search pages kept under the 'private text' setting?

This optional setting keeps the full text of pages with an unknown licence as private sources. An early rule says agents can search it; a later one says no for now, to be revisited. Today it is not indexed.

- A: Index it for your own agents; the checks on what leaves still apply
- B: Keep it out of agents' search

**Recommended: A.** Index the private text so your own agents can find it, labelled private. Follow your existing setting on whether private text may reach models, and keep it out of web queries, bundles and exports. Capability: up. Friction: down. What leaves the machine: exits stay checked, and reading the text marks the agent's work as private. Passages will reach the models you configured, which you already allow by default.

Checked: 119/3#6, 119/14#4, 142/1#17, 142/1#7, 121/16#3; docs/reference/config.md lines 189 and 195

Items: X-239, Q-303

### g6-d10. Trusting or rejecting a website from the app

Possible theater, medium importance, Knowledge and research

Should you be able to trust or reject a website in the app and in chat, not only at a terminal?

By default, new websites wait in a list and only a terminal command can trust or reject them. The app can do it only when a setting turns on cards, and chat prints a command to type. In list mode there are no cards, so the view of a website's claims is unavailable.

- A: Build the waiting list in the app, with claims and trust/reject; leave chat printing the command
- B: Build it in both the app and chat
- C: Keep it terminal only

**Recommended: A.** Give the app a list of waiting websites, each with its claims and the choices trust, reject and not now. Chat shows the waiting count and the exact command to type. Capability: up. Friction: down. Records that are later trusted: only you answer, in the paired app or at a terminal, and no agent can answer for you.

Checked: 098/22.2#5, 098/22.2#8, 098/20.3#24 to #29, 098/20.11#8; docs/reference/config.md line 150; service.rs sources_claims and its tests near 17622-17658

Items: T-144, T-145, Q-308

### g6-d11. Second approval after an approved search

Conflict, medium importance, Knowledge and research

After you approve a search, may Delphi read the pages it returns without asking again?

When the scout remembers a page, it can ask you to approve a search for it. One rule says the results may then be read; another puts them on a second card unless the website is trusted. The code uses the second card.

- A: Let Delphi read the results within the usual page limits
- B: Keep the second card

**Recommended: A.** Approving the search also approves reading its results, within the usual page limits, and the card says so. Websites you rejected stay refused, and links found on the pages are not followed. Capability: up. Friction: down. What leaves the machine: you saw the exact query, and the addresses come from the search engine, not from a model. The pages read stay untrusted.

Checked: 098/20.10#9, 098/20.10#10, 098/20.10#40, 098/7.5#11; research_run.rs granted_query_round, line 1337

Items: X-235

### g6-d16. Review before facts are validated automatically

Gap, medium importance, Knowledge and research

Must Delphi's own Council repeat the safety review before facts can be marked validated without you?

A substitute reviewer asked for changes, and the rule says Delphi's own Council should repeat the review first. I found no record in the rules that it did. The feature is off by default.

- A: Require the Council review before the first use
- B: Accept the substitute review, once its four changes are shown to be built

**Recommended: A.** Run one Council review before the first use, and have it check that the four requested changes are built. Schedule it when you want the feature, so it does not become an open-ended block. Capability: same. Friction: same. Records that are later trusted, and unattended work: this is the one path where trust rises without you. What is given up is having the feature sooner.

Checked: 040/24#2, 040/23.8#8, 040/15.1#5; docs/reference/config.md line 182; tracker not searched for a later Council record

Items: Q-327

### g6-d17. Facts whose expiry date has passed

Conflict, medium importance, Knowledge and research

When a claim passes its expiry date, should it disappear from normal results or stay visible as 'review due'?

One rule retires it or marks it contested; another keeps it visible as 'review due'. The code retires an expired library claim, and it can no longer be confirmed. A date is set only when someone gives one; unconfirmed claims come up for review after 90 days.

- A: Keep it visible as 'review due', not counted as validated, and let you confirm it again
- B: Retire it, as the code does now

**Recommended: A.** An expired fact or library claim stays in results marked 'review due', does not count as validated, and can be confirmed again in one step. Retire it only when it is shown to be wrong or replaced. Capability: up. Friction: down. Records that are later trusted: an out-of-date claim loses its validated standing without being hidden.

Checked: 040/23.3#2, 040/23.1#8, 052/3.1#9, 052/3.4#3, 055/4.1#2; library_claims.rs line 304; library_review.rs lines 5-16 and 187-189

Items: X-55, Q-334

### g6-d19. Turning automatic page building back on

Conflict, medium importance, Knowledge and research

What result should turn automatic rebuilding of topic pages back on?

It is off until a trial passes. The first trial's targets judged whole pages, which is no longer how pages are checked. The shorter test is: you read 15 pages, at most 2 have a serious error in the opening, and each costs under 40,000 tokens. On 2026-11-29 you said 'these pages are good'.

- A: Use the shorter test only
- B: Turn it on now, based on your reading so far, within the weekly token limit
- C: Keep the first trial's targets

**Recommended: A.** Use the shorter test and finish only its open parts: serious errors in the openings, and tokens per page. You already judged the pages good. You can switch automatic rebuilding on for your own install at any time. Capability: up. Friction: same. Unattended work: the last recorded run averaged about 77,000 tokens a page against a target of 40,000. Cost cuts followed, but their result is not recorded, so the default should wait for it.

Checked: 144/2.7#15, 144/13#40; docs/reference/config.md line 216; tracker/144/E.md lines 75-200

Items: X-250

### g6-d23. Shared research that names something private

Possible theater, medium importance, Knowledge and research

Should research from your other projects be hidden from your session because it contains a name on your private list?

Such results are left out and only counted. The result would go to your host tool's model provider, so the rule does guard what leaves the machine. But you have allowed private research to go to the models you configured.

- A: Show it with a private label and mark the session, so later outgoing actions are checked
- B: Keep hiding it

**Recommended: A.** Show the result with a private label and mark the session, so later outgoing actions are checked. Keep hiding it when you have set private text to stay away from models or marked the project private. Capability: up. Friction: down. What leaves the machine: names on your list will reach the host tool's model provider, and that protection is given up. They still never go into a web query.

Checked: 115/3#7, 115/2#8, 142/1#7, 141/2.4#16; docs/reference/config.md lines 195 and 261

Items: T-166

### g6-d24. Confidential claims across projects

Gap, medium importance, Knowledge and research

May a claim marked confidential be seen from another of your projects?

The rules leave this open. The planned permission check for reading confidential items is not built, and I found no confidential check in the code that shares research between projects.

- A: No, it stays in its own project
- B: Yes, if you grant it for that task
- C: Yes, with a label only

**Recommended: A.** A confidential claim appears only in its own project. Other projects see a count of what was held back, so you know to open that project. The check must be built, since none was found. Capability: down. Friction: same. Spread of confidential material: one simple promise that code can keep. What is given up is reuse across projects.

Checked: 115/2#2, 121/16#7, 141/2.6#6; searched shared_research.rs

Items: Q-361

### g7-d02. Deleting the old console with open checklist rows

Possible theater, medium importance, The terminal, and the frozen console

May you accept an open checklist row in your own words, so that the old console can be deleted?

The automated checks will fail the deletion while any row of the parity checklist is open, or until a one-day trial is recorded as passed. 21 rows are open now, many waiting only for a live check. Skipping even an unimportant row needs an approved spec change first.

- A: Add a 'waived' status that carries your words; the deletion still merges only by you at a terminal. (you can go ahead without a spec change)
- B: Keep it as it is. (every row and the trial must be done, or the spec changed)

**Recommended: A.** You can waive any open checklist row, or the one-day trial, by saying so. Your words, the date and the row are recorded, and the old console can then be deleted. You still merge the deletion yourself at a terminal. Capability: up. Friction: down. The merge stays yours. The waiver is a record, not proof of who wrote it, so only the session that holds your words may write it.

Checked: 146/12.3#10, 146/12.3#21-26, 146/12.4#5, 146/12.8#41, 146/12.8#63; missions/2026-12-03-app-control-plane-138a/146-parity-ledger.md (21 open rows, 'day-trial: open'); tracker 146/G3 and G4 are built

Items: T-233, T-234, Q-482

### g7-d03. In-app consent for host project pinning

Possible theater, medium importance, The desktop app

How much should be built so the app can give itself the permission to set a host session's project?

You decided the app can give this permission without a terminal. The approved design adds a second signing key, second-factor enrolment and a new key store with a migration; none of it is built. The second key sits beside the first with the same file access, and the text calls it a confirmation, not a defence.

- A: Build it as approved. (stops a caller that has only the first key; large build with many edge cases)
- B: Ask for one plain confirmation in the app with the existing key. (no terminal step; a caller holding the key could give itself this one permission)
- C: Give it only with a terminal command. (smallest build, but reverses your no-terminal choice)

**Recommended: B.** The app asks once, in plain words, and then gives itself only the permission to set a host session's project. It uses the key it already has and logs the change. Approving a spec commit from the app relied on the same unbuilt second key, so that act stays at the terminal until it gets its own design. The charter keeps permissions at a terminal, so it needs one narrow exception. Capability: up. Friction: down. Given up: a stolen app key could give itself this one permission. The second key has the same file access, so it adds little defence against that.

Checked: 120/15#2-9, 120/15#38, 120/15#63, 120/15#71, 120/15#74, 120/15#84, 120/15#85, 120/11#15, 062/3.3.1#192; no consent method in crates/ or app/

Items: T-207, X-290, X-291, Q-421, Q-422, Q-425

### g7-d04. What a paired app key may do

Possible theater, medium importance, The desktop app

When you approve an app's pairing code at a terminal, should that step offer the same permissions as pairing from the terminal?

Pairing from a terminal gives read, request, answer, control and review where unattended agents are sandboxed away from the key. It also offers private, with yes as the default. Approving by code gives read, plus request if you add a flag, so everything else takes more commands; without private, six workflows stop and settings hide your own connector names.

- A: Offer the same set, private included, in the code approval, only where the sandbox is on. (one step instead of several)
- B: Keep read only for codes. (more commands; a mistakenly approved code gives less)

**Recommended: A.** Approving a pairing code at the terminal offers the same permissions as pairing from the terminal, including the private question with yes as the default. The terminal lists what the key will get before you accept. Where the sandbox is off, the code gives read and request, as terminal pairing does. Capability: up. Friction: down. Spread of credentials: you still approve the exact code at a terminal, and the wide set is offered only where unattended agents cannot reach the key. Given up: approving a wrong code by mistake gives away more.

Checked: 138a/2.1#7, 138b/3#4, 138b/3#7, 138b/9#6, 138b/20.2#30, 120/11#2-3; crates/delphi-core/src/app_keys.rs:22-42,187-193; crates/delphi/src/app_cmd.rs:108-112

Items: T-208, T-215, T-227, Q-426

### g7-d05. Typing a code for each app-started update

Possible theater, medium importance, The desktop app

Should giving an app key the update permission be enough for it to install updates?

The permission is given at a terminal and is off by default. Even so, each update started in the app waits for you to type a code at a terminal, unless you also gave the key the --auto option. The daemon alone picks the version, and only a newer stable release is allowed.

- A: The permission is enough; the typed code becomes optional. (one click updates Delphi)
- B: Keep the code by default, with --auto to skip it. (a terminal step each time)

**Recommended: A.** Once you give an app key the update permission, one click installs the newest stable release. The typed code becomes an option for people who want it. The terminal says this when you give the permission. Keys that already hold it keep the code until you agree once, so no old key gains power silently. Capability: up. Friction: down. You approve at a terminal when you give the permission. The daemon picks the version, and changed agents and skills still wait for your review.

Checked: 120/13.2#3, 120/13.2#6, 120/13.2#8, 120/13.2#12, 120/8#8; crates/delphi-engine/src/app_update.rs

Items: T-203

### g7-d07. Settings the app refuses to change

Possible theater, medium importance, The desktop app

Should the app let you change every setting that you could change in the file?

The approved design keeps some settings at a terminal, including history on, session hooks, workspace name and search engine, mostly without a reason. A setting nobody has listed is shown but cannot be edited. Pace and solo mode cannot be changed in the app at all; an older text allowed only the more cautious direction.

- A: Allow all of them as a Red change, with the full diff shown; allow pace and solo in both directions; keep secrets, remote access, untrusted folders and the dollar budget out. (few trips to a terminal)
- B: Keep the lists. (each exception needs a spec change)

**Recommended: A.** The app can change every setting except a short list: secrets, remote access and its second factor, untrusted folders and the dollar budget. Changes that widen what Delphi may do show the full diff and take one confirm. Pace and solo mode work in both directions. Block by kind of setting, so a new setting that touches one of those kinds is blocked from the start. Capability: up. Friction: down. Credentials and off-machine access stay guarded. Changing the search engine changes who sees your queries and session hooks run commands, so the diff must say so plainly.

Checked: 138b/20.5#18, 138b/20.5#160, 138b/20.5#182-206, 138b/20.3#11, 138b/2.3#3-4, 138b/18.2#12, 138b/20.8#5, 138b/20#2; app_grants.toml has no settings grant

Items: T-224, T-225, T-218, X-78, Q-459

### g7-d08. Saving a reply that quotes you

Possible theater, medium importance, The desktop app

Should the app save a reply that quotes your own words, instead of refusing it?

The app refuses to save a reply that shares 40 characters with anything you typed in the mission, or that is private. It tells you to save it at a terminal. The reason is real: a saved entry can be read by any app key with plain read permission.

- A: Save it labelled private, and make the app's knowledge search skip private entries unless the key may see them. (the save works, privacy holds)
- B: Keep refusing. (you save it at a terminal)

**Recommended: A.** The save works, and the entry is labelled private when it quotes you or carries private text. Build the read side first: every knowledge search and read, including those for host tools, bundles and exports, must skip private entries unless the reader may see them. Until that works, keep the refusal. Capability: up. Friction: down. What leaves the machine: today a plain read key can open any saved entry, so saving before the read side is fixed would expose your words.

Checked: 138b/2.2#46, 138b/18.1#31, 138b/18.1#33, 138b/18.1#41; crates/delphi-engine/src/app_save.rs:10-36,65

Items: T-217

### g7-d17. Answers given through screen sharing

Conflict, medium importance, The desktop app

Should an answer given through screen sharing count as an answer at this machine?

The charter says an answer from off the machine is a remote answer, which may not approve a Red action without an authenticator code. The app accepts it as local, because Delphi cannot see that a screen is shared.

- A: Reword the charter: input on this machine's own screen or keyboard is local, whoever moves it. (the rule matches what happens)
- B: Keep the charter and state the gap as a known limit, as today. (the rule stays stricter than the code)

**Recommended: A.** Reword the charter so that your own answer on this machine's screen counts as local, even when you reach the screen through screen sharing. Say plainly that Delphi cannot see who moves the mouse. Do not write 'whoever moves it': an agent that controls the screen must still never answer for you. You approve the new wording yourself. Capability: up. Friction: down. Given up: a promise the code never kept. Email and chat relays keep their stricter rule for input that may not be yours. The checker preferred A: Same option, but the checker's words 'whoever moves it' would also accept an agent or a stranger as you.

Checked: 138a/3#17, 138a/2.2#5; GOVERNANCE.md section 5 items 4 and 10

Items: X-295

### g7-d18. Dependency checks for the app

Gap, medium importance, The desktop app

Should the app's own Rust dependencies get the same licence and security-advisory check as the rest?

The app now ships in releases, and its tests run on pull requests. The dependency check covers only the main workspace, not the app's native part. The old text left it out only until the app joined a release.

- A: Add it to the daily and pull-request checks. (advisories in the shipped app are noticed; some may need waivers)
- B: Leave it out and say so. (no new failing check, but a blind spot)

**Recommended: A.** The app's native part gets the same daily and pull-request check for licences and security advisories. Existing findings are fixed, or waived with an end date, in the same change, so other work is not blocked. Capability: same. Friction: same. Spread of credentials: the app holds your key and shows untrusted text, so a known flaw in it should be noticed. Contributors may see an extra failing check now and then.

Checked: 111/3.1#2; .github/workflows/ci.yml:468-524,604-737; advisories.yml:57; release.yml:172-178; tracker 138a/K2

Items: Q-424

### g7-d19. System notifications for Red items

Gap, medium importance, The desktop app

How should the app tell you about a Red item when its window is hidden?

The design promises a system notification. None is built: the Dock icon bounces and the badge shows a count. The way to raise it was left to you.

- A: Call the system's notification service directly from the app. (no new package; may be limited without Apple signing)
- B: Add the standard notification package. (less code to write, one more dependency)
- C: Keep the Dock bounce and badge only. (nothing to build)

**Recommended: A.** You get a system notice when a Red item arrives and the window is hidden, and clicking it opens the item. Test this first in the unsigned release build. If macOS refuses it, keep the Dock bounce and badge and say so. The notice uses fixed words only, because it can show on a locked screen. Capability: up. Friction: down. An unseen Red item is denied when it times out, so a notice prevents lost work. It approves nothing.

Checked: 138b/19.5#9, 138b/19.17#17, 138b/19.17#30, 138b/10#4

Items: Q-470

### g8-d07. Does the second part of artifact capture need its review?

Conflict, medium importance, Memory, learning and records

Did your approval of capturing files made by host sessions waive the outside review that its second part must pass before building?

You approved both parts on 2026-12-14 while the review could not run. The same text says the second part may start only after that review finds no serious problem. I found no code or build tracker for either part.

- A: Keep the condition and run the review before the second part starts (one review)
- B: Your approval waived it; the second part may start

**Recommended: A.** Start the first part now. Run the one outside review while it is being built, so the second part does not wait. You are not asked about its tokens. Capability: same. Friction: same. The approved text keeps this condition, and reading it as waived would stretch your approval past its words.

Checked: 070/9#2, 070/9#3, 070/9.12#7; tracker/070 (PL1-PL3, S0 only); no `artifact.captured` in crates/ or schemas/

Items: X-277

### g8-d08. Exporting files made in a host session

Possible theater, medium importance, Memory, learning and records

May you export a host-made file from the app when its only problem is that Delphi does not know what went into it?

Every host-made file would start as private, and export is refused until you clear each mark with a command. The same file sits in your project folder, where you can already copy or send it. Not built yet.

- A: Let your own export go ahead with the label shown when 'inputs unknown' is the only reason; still refuse when a known private or held source is involved
- B: Keep the refusal until each mark is cleared (blocks almost every export)

**Recommended: A.** When 'inputs unknown' is the only reason, your export goes ahead and shows the label. It still stops when a known private or held source went into the file. Capability: up. Friction: down. What leaves the machine stays guarded where Delphi knows a reason. Given up: a private source Delphi never saw gets a label, not a stop.

Checked: 070/9.4#5, 070/9.4#11, 070/9.8#10; no `label_reason` or `inputs_unknown` in crates/

Items: T-187

### g8-d09. Keep copies of files with active content?

Possible theater, medium importance, Memory, learning and records

Should Delphi keep its local copy of a file that has active content, and block only the preview?

A PDF with an open action, or with a common compressed layout, would be recorded without a copy. The store runs nothing and puts nothing in a prompt. The rules admit that many ordinary generated PDFs would be refused.

- A: Keep the copy, mark it as active content, and refuse only the preview (no lost work)
- B: Refuse the copy and keep only a record (an old version may be lost)

**Recommended: A.** Keep the copy, mark it as having active content, and refuse only the preview inside Delphi. You can still open the file yourself in your own viewer. Capability: up. Friction: down. Untrusted content must not run inside Delphi, and stored bytes do not run.

Checked: 070/9.2#17, 070/9.2#18, 070/9.15#2, 070/9.8#4, 070/9.10#10; not built (no matching code)

Items: T-188

### g8-d10. Web links in pages Delphi makes

Possible theater, medium importance, Memory, learning and records

May a report, deck or page that Delphi makes contain ordinary clickable web links?

Every web address in a link is refused; only links inside the page work. So a report cannot link to its sources. A link sends nothing until someone clicks it, but an agent that read hostile text could hide data in the address.

- A: Allow plain links with the full address visible, unless the task has read untrusted text; still refuse anything that loads by itself
- B: Allow them always, with the address visible
- C: Keep refusing

**Recommended: other.** Allow ordinary links with the full address visible. When the task has read untrusted text, allow links only to addresses it really fetched and recorded as sources; any other address appears as plain text. Still refuse anything that loads by itself. Capability: up. Friction: down. What leaves the machine: hostile text could hide data in a new address, but an address already fetched reveals nothing more. The checker preferred A: Option A blocks links after untrusted reading, and a report with web sources has nearly always done that, so it would block the very reports it is meant to help.

Checked: 095/7.3#3; crates/delphi-docs/src/htmllint.rs (only `href="#anchor"` allowed); htmlpage.rs

Items: T-189

### g8-d11. Bundle rules that block commands and reads

Possible theater, medium importance, Sharing between people and installs

What should an added bundle's 'refuse this command' and 'ask before this read' rules do while you are present?

They are text patterns set by the bundle's publisher. A differently written command, a script or a search gets past them, and there is no override except removing the bundle. They run only inside Delphi's own agents: a host session gets the bundle's guidance but not these rules.

- A: In attended work, show a warning you can override; refuse or ask only in unattended runs; say host sessions are not covered
- B: Keep refusing and asking everywhere Delphi's own agents run
- C: Drop both rule kinds

**Recommended: A.** While you are present, show the bundle's warning and carry on if you say so. In unattended runs, keep refusing, and treat 'ask' as a refusal. State plainly that host sessions get the guidance but not these rules. Capability: up. Friction: down. Unattended work keeps the stricter setting. Given up: a careless command in attended work is warned about, not stopped.

Checked: 024/10.3#5, 024/10.5#3, 023/6.5#2; crates/delphi-engine/src/bundle_load.rs:317-356; engine.rs:3486; mcp_packs.rs:643,677 (pack uses the same snapshot)

Items: T-252, T-253, Q-524

### g8-d12. The word filter for 'weakens the rules' text

Possible theater, medium importance, Sharing between people and installs

Should the word filter that looks for text weakening Delphi's rules refuse, or only warn?

It matches words, one line at a time. A reworded line passes, and an honest rule that mentions approvals can be refused, including one you typed yourself. The real limits are in code.

- A: Warn on text you wrote; keep refusing in agents' proposals and outside bundles, except a warning for bundle perspectives; describe it as a check for mistakes, never as protection
- B: Warn everywhere
- C: Refuse everywhere, as now

**Recommended: A.** Text you wrote gets a warning that shows the matched words, and it is saved. Agents' proposals and outside bundles are still refused, with the line named. Call it a check for mistakes, never protection. Capability: up. Friction: down. Input that is not yours keeps its check. The real limits are in code, so nothing is lost for your own rules.

Checked: 004/5.2#15, 004/6#10, 004/6#16, 023/14.1#4, 023/6.2#2, 023/5B#6, 025/10.1#7, 025/10.1#12; crates/delphi-bundle/src/relax.rs; crates/delphi/src/customize_cmd.rs:6,126

Items: T-168, T-254, T-263

### g8-d13. Confirming your own lesson commands

Possible theater, medium importance, Memory, learning and records

Which commands that manage your own lessons should still ask you to type 'yes'?

`delphi teach`, adding a note, promoting a lesson and rejecting a proposal are all specified with a typed yes. `delphi learn teach` already stores a lesson with no yes. Promoting is approved but not built.

- A: Ask only when the text will apply to every workspace; no yes for a workspace lesson, a note or a rejection; merge the two teach commands
- B: No typed yes for any of them
- C: Keep all of them

**Recommended: other.** No typed yes for text you typed yourself, at any scope: Delphi saves it, prints the rule and where it applies, and gives the undo command. Ask once only when an agent or Delphi worded the text and it will apply to every workspace. Merge the two teach commands. Capability: up. Friction: down. Nothing enters always-loaded memory without your act, and typing the rule with its scope is that act. A wrong scope is undone with one command. The checker preferred A: Option A still asks again about words you just typed for every workspace; a yes is only useful when the words are not yours.

Checked: 006/7.2#10-15, 031/7.1#43, 031/7.1#59, 129/5.1#3, 129/5.1#5; crates/delphi/src/learn_teach.rs:5-22,103; `learn promote` absent from learn_cmd.rs verbs

Items: T-169, T-176, T-177, T-179

### g8-d14. Commands that ask again for what you typed

Possible theater, medium importance, Installing and updating

Should repair, downgrade and token commands stop asking a second time for something you already named?

`delphi doctor --fix` asks before every fix; the approved repairs for missing or retired lesson files would need a typed yes per file. Naming an older version replaces the program without a flag, but refreshing the workspace files then refuses unless you also pass `--allow-downgrade`. A command you name as the source of a token is shown and asked about again.

- A: One listed question for a batch of safe fixes; a named version counts as consent; run the named token command. Still ask for ratification, sign-in, stored credentials and spending
- B: Keep every question

**Recommended: A.** The doctor lists the safe fixes and asks once for all of them. Naming a version is consent for the program and the workspace files together. A token command you type is run; one that came from a file or a bundle is still shown first. Capability: up. Friction: down. Credentials, ratification and spending keep their question. A repeated question protects nothing.

Checked: 006/7.2#19, 006/7.2#20, 006/7.2#28, 059/5#4, 006/4#2, 154/4.2#25, 154/15#57; crates/delphi/src/main.rs:716-722; update.rs:65-71; selfupdate.rs:1312; bridge_cmd.rs:343

Items: T-171, T-172, T-246, T-240, T-247

### g8-d16. Outside review before a rule applies everywhere

Conflict, medium importance, Memory, learning and records

Must the red-team role review every rule before it can apply to all your workspaces?

One rule says yes, for personal rules, team rules and changed role instructions. The commands you use to keep, teach or promote a lesson do only automatic checks. Nothing enforces the review there.

- A: Require it only when an agent proposes a change to team files or to a role's instructions; never for text you wrote or kept
- B: Drop it completely
- C: Require it for every such rule (adds a model call to each)

**Recommended: A.** Run the review only when an agent proposes a change to team files or to a role's instructions, and show the result beside the proposal. Rules you write, keep or promote apply without it. Capability: up. Friction: down. Text from an agent that will instruct other agents gets a second look. Your own act is already the approval.

Checked: 004/5.2#15, 108/3#2, 006/7.2#12; crates/delphi/src/learn_keep.rs header

Items: X-260, T-167

### g8-d17. What a lesson for all projects may mention

Conflict, medium importance, Memory, learning and records

When you keep a lesson for all projects, may it name a path, a project or another private term?

One rule refuses project names, hosts, paths and private terms. A later one refuses only home paths and project folders, and never a bare folder name. These files stay on your machine.

- A: Warn you and let you go on; keep refusing in agents' proposals
- B: Refuse paths and listed private terms for everyone
- C: Refuse everything on the longer list

**Recommended: A.** Show the path, project name or private term that was found and save the lesson anyway. Agents' proposals are still refused. Sharing or publishing the text later still runs its own scan. Capability: up. Friction: down. What leaves the machine is checked when it leaves. Given up: a client's name you ignored may show up in your own work elsewhere on this machine.

Checked: 004/5.4#5, 004/6#15, 006/7.2#12, 006/7.4#10; crates/delphi-engine/src/customize.rs:383-408 (privacy rules for operator scope)

Items: X-259, T-170

### g8-d18. When a role's lessons file is full

Possible theater, medium importance, Memory, learning and records

If you keep a 26th lesson, or one too long to be loaded, should Delphi refuse or warn?

The 26th lesson is refused. A file may hold 6 KB, but only 3 KB of your personal rules and 2 KB of workspace rules are loaded. The oldest are trimmed first, and only a log says so.

- A: Keep the limit for proposals; for your own keep, warn and name what will not be loaded
- B: Keep the refusal, but also warn when a kept rule will be trimmed
- C: Keep both as now

**Recommended: B.** Keep the limit of 25, but let you merge or replace a rule in the same step. Name every rule that will not be loaded, both when you keep one and in the doctor. Capability: up. Friction: same. The charter sets the limit of 25 so prompts stay short. A rule that silently does not load is worse than a refusal.

Checked: 004/2.2#4, 004/2.2#5, 004/5.2#11, 004/5.2#12, 004/5.2#14, 108/3#5; crates/delphi-engine/src/workspace.rs:180; teach/retro caps

Items: T-173, Q-365

### g8-d19. May you widen what a role can do?

Possible theater, medium importance, Memory, learning and records

May you give a role more permissions than its built-in ones, in one workspace?

Your changes to a role may only narrow its permissions. You ratified this on 2026-10-23, because a wider role could change code outside the isolated build and the merge checks. You can still attach approved skills that fit the role's limits.

- A: Keep it as it is
- B: Allow a grant for one workspace, ratified by you, and never used in unattended runs

**Recommended: A.** Keep it. When a role lacks a permission, the message names the role that has it and offers to hand the work over, so you are not stuck. Capability: same. Friction: same. It keeps code changes in the isolated build and behind the merge checks, also in unattended work. Given up: a custom role with wider powers, which nobody has reported needing.

Checked: 004/5.3#4, 004/5.3#5

Items: T-174

### g8-d22. The experiment that hides a new rule

Gap, medium importance, Memory, learning and records

Should Delphi finish the test that withholds a new rule from half of its first tasks, or drop it?

The setting exists and is off. The function that would withhold a rule is called only by its own tests, so turning the setting on changes only the report. No text says how a rule is marked as never withheld.

- A: Drop the setting until you want the measurement (removes a switch that does nothing)
- B: Finish it, with one global switch and a clear 'never withhold' mark

**Recommended: A.** Remove the setting and its line in the report. Bring it back only as a finished feature when you want the measurement. Capability: same. Friction: down. Records must be true, and a switch that says 'on' and does nothing is not. Given up for now: proof that a rule helps.

Checked: 031/8#4, 031/3.6#2, 031/3.4#4, 031/7.1#45; crates/delphi-engine/src/learn_stats.rs:49-60,224,317 (all callers of `withhold` in tests); retro_cmd.rs:94

Items: X-491, Q-380

### g8-d23. Search-test questions with only private answers

Conflict, medium importance, Memory, learning and records

What should the search-quality test do with a question whose only right passages are private?

The first text put private passages in the test. A later one withholds them from every search it runs. Such a question can then only fail, which lowers the score for a reason that is not ranking.

- A: Leave those questions out and show how many (comparable scores)
- B: Add a view, for you only, that can read private passages (measures everything; more to guard)

**Recommended: A.** Leave those questions out of the score and print how many were left out. Capability: same. Friction: same. The score stays trustworthy and private text stays out of a tool agents may run. Given up: a measure of search over private passages.

Checked: 140/2.1#12, 140/3#5, 140/10#8; crates/delphi-engine/src/kb_eval.rs:855-900

Items: X-70

### g8-d25. Spending limits for training runs

Conflict, medium importance, Memory, learning and records

Should limits on training runs be in tokens, with no required total for a session?

A run needs a dollar budget or an explicit 'no session cap' flag. Your rule elsewhere is tokens and counts, not money, and subscription models report no dollars. Each case also has its own cap and a timeout.

- A: Token cap and timeout for each case, optional session total, dollars shown only where reported
- B: Token caps, with a session total required
- C: Keep dollars

**Recommended: A.** Each case has a token cap and a timeout. Before it starts, the run prints the largest total those caps allow. A session total is optional, and dollars appear only where a provider reports them. Capability: up. Friction: down. Unattended work stays bounded, because the case caps add up to a known maximum. This follows your rule of tokens, not money.

Checked: 037/8#2, 037/8#5, 037/12#22, 037/12#31, 037/12#37, 048/2#5; crates/delphi/src/train.rs:445-452,613

Items: X-269, X-270, T-183

### g8-d29. Updating a Homebrew or linked install

Conflict, medium importance, Installing and updating

What should `delphi update` do when another tool, such as Homebrew, owns the installed program?

The first rule says never replace a Homebrew program and point to `brew upgrade`. A later one says ask once, then replace it. The code does neither: it follows the link and replaces the file.

- A: Homebrew: never replace, point to `brew upgrade`. Other links: print one line naming the real file, then replace it
- B: Homebrew as in A; other links need a one-time consent command
- C: One-time consent for all, then replace

**Recommended: A.** If Homebrew owns the program, print the exact `brew upgrade` command and change nothing. For any other link, print one line with the real file and replace it. Capability: up. Friction: down. Homebrew's own records stay true. No approval is needed for a link you made yourself.

Checked: 006/2.2#6, 006 A7.7#2, #7, #15; crates/delphi/src/main.rs:695 (canonicalized path); no Homebrew test for the program in selfupdate.rs; Formula/delphi.rb

Items: X-318, T-241

### g8-d30. Updating while work is running

Possible theater, medium importance, Installing and updating

If a task is running when you update, should Delphi wait, ask, or go ahead?

The rule says pause and ask. The update command shows no such question: it replaces the program and then restarts the running daemons. I did not test what happens to a task in progress.

- A: Wait for running tasks with a progress line, and add a flag to go ahead at once
- B: Ask, as the rule says (a scripted update would hang)
- C: Go ahead, as the update command does now

**Recommended: A.** Wait with a progress line, but not forever: after a set time, or if a task is waiting for your answer, finish everything else, leave the busy workspace as it is, and print the command that completes it. A flag goes ahead at once. Capability: up. Friction: down. Unattended work in progress is not lost. Without a time limit, waiting would hang a script just as a question does.

Checked: 006/4#3, 006/3.6#4; crates/delphi/src/main.rs:726-732, 878-896

Items: T-243

### g8-d33. Where console-only actions go next

Gap, medium importance, Sharing between people and installs

When the full-screen console is deleted, where should the actions specified only for it live?

Several approved actions name only the console: reading untrusted shared records, showing a steward what they attest, managing and distilling bundles, the change log, the 'since you left' recap and history notices. The app shows bundles read-only. Some already have a command.

- A: The app shows them, a terminal command does each one, and `delphi chat` gets only what is needed to answer a card
- B: Terminal commands only until the app adds each one
- C: Rebuild them in both the app and `delphi chat`

**Recommended: A.** The app shows each of these, and a terminal command does each one. `delphi chat` gets only what is needed to answer a card. Make this list part of the check before the console is deleted. Capability: up. Friction: down. Reading untrusted records and attesting to them keep their guards wherever they move. Nothing is lost on deletion day.

Checked: 011/5.2#2, 011/7.3#4, 011/7.1#5, 026/7.1#2, 026/11.2#6, 024/10.7#9, 027/10.2#4, 032/4#2, 084/5#6, 102/5#5; AGENTS.md (`ui/` is frozen); app_grants.toml `org.view`

Items: Q-515, Q-516, Q-525, Q-537, X-278

### g8-d35. The two-week trial of shared memory

Gap, medium importance, Sharing between people and installs

Is the two-week real-use trial still required before more team-sharing features are built?

The rules set a trial with targets: endorsements within 3 working days, and 70 percent of records read as endorsed. I found no record in the sources of it running. Shared bundles, a second-phase feature, were built after you approved that phase's review.

- A: Keep the trial as a condition for anything further; accept bundles as already approved
- B: Drop the trial
- C: Keep it as useful information, not a condition

**Recommended: A.** Keep the trial as the condition for new features that share between people. It does not hold back fixes, bundles, or sharing between your own agents on one machine. Capability: same. Friction: same. Records other people trust need proof from real people. Given up: faster growth of team features nobody has used yet. Going ahead without it stays your call.

Checked: 011/1.4#16, 011/12#9, 012/11#3, 022/6#18

Items: Q-518

### g8-d37. When to confirm source-licence warnings

Possible theater, medium importance, Sharing between people and installs

When should you confirm licence warnings for a public bundle: when you package it, or only when you publish it?

One rule says packaging needs no approval, because nothing leaves the machine. Another, and the code, stop at packaging and need a typed answer at a terminal. The same text calls licences information, not a gate.

- A: Print the warnings at packaging; ask once at publish, upload or mirror
- B: Ask at both

**Recommended: A.** Packaging prints the licence warnings and finishes. Publish, upload or mirror shows them in its one approval, not as a separate question. Capability: up. Friction: down. What leaves the machine is the boundary, and packaging does not cross it.

Checked: 023/2.1#4, 023/2.1#6, 027/6#7, 027/10.2#9, 027/2.3a#2; crates/delphi/src/bundle_licence.rs:6,54-58; bundle_pack.rs:191-194

Items: T-251, X-336

### g8-d39. Importing a single skill

Possible theater, medium importance, Sharing between people and installs

When you import a skill by command and name its roles, should that count as your approval?

An imported skill waits until you ratify it as well. The same skill inside a bundle loads as soon as you add the bundle.

- A: Your own import, with the full text shown first, is the approval; an agent's import still waits
- B: Keep the second step

**Recommended: A.** When you import a skill yourself, Delphi shows the full text and the roles and asks once; that is the approval and the skill loads. An import by an agent still waits for you. Capability: up. Friction: down. Outside text that instructs agents still needs your act, once instead of twice.

Checked: 019/3#12, 019/0#2, 025/3#5; crates/delphi/src/skills_cmd.rs:11,375

Items: T-259

### g8-d40. Bundle skills too long to load

Gap, medium importance, Sharing between people and installs

How should a role read a bundle skill that is too long to be loaded in full?

Only skills up to 3 KB each, and 6 KB in all, are loaded. Longer ones are listed by name. The skill's own file cannot be opened, though its reference notes can be found by search.

- A: Let the role open the text of a listed skill by name (never its scripts)
- B: Refuse a skill over 3 KB when the bundle is checked

**Recommended: A.** A role can open a listed skill by name and read its full text, at the bundle's own trust level. Its scripts stay closed. Capability: up. Friction: down. The text keeps its trust label, so reading more of it raises nothing.

Checked: 024/10.2#8, 024/4.1#2, 025/10.3#6; crates/delphi-engine/src/bundle_load.rs:18-21,84-112; crates/delphi-core/src/pathguard.rs:55

Items: Q-526

### g8-d45. May the host start Delphi's daemon for you?

Possible theater, medium importance, Installing and updating

When Delphi's background process is stopped, may the message let your host agent start it if you ask?

Every message must tell you to do it yourself. The host's shell could run the command anyway. The reason given is that the process would then take on that shell's environment, credentials included.

- A: Allow 'run this if the operator asks', once the start command is shown to clean its environment
- B: Keep telling only you

**Recommended: A.** First make the start command drop everything from the environment that Delphi does not need, and test it. Then the message may let your host agent start Delphi when you ask. Until that test passes, the present message stays. Capability: up. Friction: down. Spread of credentials is the real concern, and the cleaned start fixes it for every caller.

Checked: 154/3.3#2, 154/9#4, 154/10#10; no environment cleaning found for the start path by search (not proved absent)

Items: T-248

### g1-d14. Confidential material in PRDs and decks

Gap, low importance, Trust, taint and privacy

Should PRDs (product requirement documents) and decks still refuse confidential material as a separate rule?

You withdrew the wider confidential-access design on 2026-11-25. This refusal was written beside it, and it is unclear whether it went too. Today every document carrying confidential material is refused when written out, but not while being drafted.

- A: Keep the refusal for PRDs and decks, when they are written out
- B: Drop it, and use whatever rule applies to other local documents

**Recommended: A.** Keep the refusal for product requirement documents and decks when they are written out, and keep drafting free. The message names the confidential items and offers two ways on: drop them, or clear their label yourself. Capability: same. Friction: same. These documents are made to be shared, and you asked for this rule. The cost is one stop that other local documents would not have.

Checked: 121/6#2, 121/6#8, 141/8#9, 141/2.4#7

Items: Q-55

### g1-d15. Private mark on handoff notes

Gap, low importance, Trust, taint and privacy

When a session that read something private leaves a handoff note, should the next session inherit the private mark?

It does not. The next session can read the note, and its connector writes and mail are not held for approval because of it.

- A: Yes, carry the mark with the note
- B: No; show a line saying the earlier session had read private material

**Recommended: A.** Carry the private mark with the handoff note into the next session that reads it, and show one line saying why. Connector writes and mail then ask. Searches do not, if you accept the change to searches. Capability: same. Friction: up. The note can repeat private content, so the guard on what leaves should follow it. The cost is a few extra cards on connector writes and mail.

Checked: 103/7.1#9; crates/delphi-engine/src/private_read.rs:110-113

Items: Q-56

### g1-d18. Limits on your own trust decisions

Possible theater, low importance, Trust, taint and privacy

Should Delphi limit how many trust decisions you make per hour, and make you wait 10 minutes after trusting a source?

The approved, unbuilt design refuses more than 5 trust cards or 25 raised items an hour, even though you decide each one. It also makes a new source wait 10 minutes before older items can be raised, with no reason given.

- A: Replace both hourly limits with a notice and drop the wait; keep the hourly limit on items arriving by themselves
- B: Keep the limits; drop only the wait
- C: Keep all three

**Recommended: A.** Replace both hourly limits on your own decisions with a notice, and drop the 10-minute wait. Keep the limit on items that arrive by themselves. Capability: up. Friction: down. You still decide each item, so trust stays yours. What is given up is a brake on clicking yes out of habit.

Checked: 058/24.15#84, 058/24.15#108, 058/24.15#72; no code found

Items: T-20, T-21

### g1-d19. Event watches and task rewind are only plans

Gap, low importance, Authority and approvals

Should Delphi keep its unbuilt plans for watches (waking an agent on an event) and `/rewind` (taking a task back to an earlier point)?

Neither feature is built. Open points include who may edit the watch file, whether its script is sandboxed, what happens to events over the daily limit, which task a rewind means, and where both appear without the console.

- A: Keep both as plans marked not built, with these as questions to answer before any build
- B: Withdraw both until someone asks for them
- C: Settle the design now

**Recommended: A.** Keep both as plans marked not built, with the open questions written beside them. Nothing changes for you today. Capability: same. Friction: same. A watch would run a script while you are away, so who may edit it must be settled first. Both would make Delphi more capable, so do not withdraw them.

Checked: 008/2.1#5, 008/3#6; code search: no watches file or daily wake limit in crates; `mission.rewind` appears only in method lists, and app_ratify.rs:274 says rewind is not served

Items: Q-23, Q-25, Q-26, Q-27

### g1-d20. Rewinding a task after something already left

Possible theater, low importance, Authority and approvals

When you rewind a task past an action that cannot be undone, should Delphi block it or just warn you?

The plan blocks the rewind and needs a Red approval to continue. The feature is not built.

- A: Do the rewind and list what stays in place, such as an open pull request
- B: Block it until you approve

**Recommended: A.** Do the rewind and list what stays in place, such as a sent message or an open pull request. If the rewind itself would delete unsaved work, that part still asks. Capability: up. Friction: down. The approval would prevent nothing, because the action already happened. The gate on destroying untracked work still holds.

Checked: 008/3#6, 008/5#4

Items: T-10

### g1-d22. "Auto" harness setting and your chat's reader

Conflict, low importance, Trust, taint and privacy

When single-call use of your subscription is set to "auto", may your own chat turn use the subscription to read untrusted text?

"Auto" saves the subscription when another model access can serve. The approved text says this applies here too. The code treats "auto" as "on" for this call because it is your own turn, and the text allows the code to prove it wrong.

- A: Keep the code; change the text
- B: Change the code so "auto" saves the subscription here too

**Recommended: A.** Keep the code and correct the text. On auto, your own chat turn may use the subscription to read. Off is still obeyed. Capability: same. Friction: same. You are present and waiting, so this is not hidden use of a seat. It does use some plan share that the old text meant to save.

Checked: 143/11#5, 143/11#32; crates/delphi-engine/src/talk_only.rs:262-273

Items: X-108

### g1-d23. Who may start workers after a reading step

Gap, low importance, Trust, taint and privacy

Once the reader's answer reaches the orchestrator, should the reader still be able to ask for workers itself?

Today the no-tools reader's answer goes only to you, and the reader may ask Delphi to start workers. The approved next step gives the answer to the orchestrator as well. Then both could start work from one reading.

- A: Only the orchestrator starts workers after that change
- B: Both may, with duplicates removed

**Recommended: A.** Once the reader's answer reaches the orchestrator, only the orchestrator starts workers. The reader may suggest one in its answer. Until that change, the reader keeps its present way of asking. Capability: same. Friction: same. One decision-maker avoids double cost, and workers still start at the lowered trust level.

Checked: 058/24.8#15, 058/24.19.2#18, 058/24.20.6#5; talk_only.rs:16-24, 530-545

Items: Q-48

### g1-d24. Second authenticator code for authorized test runs

Possible theater, low importance, Authority and approvals

Should starting a pre-authorized test run still need a fresh authenticator code and the checks on who started it?

You enter a code when you authorize the test and another when you start it. Delphi also checks for a terminal, a parent process and environment signs. A program running as you could pass all of these, and the text says so.

- A: Keep them, always with the limit stated; add no more such checks; later hold the secret behind a presence check such as Touch ID
- B: Ask for the code only when authorizing

**Recommended: other.** Keep the code at the start and the present checks, and add no more. Also let you authorize and start a run in one go with a single code. State the limit plainly, and later hold the secret behind Touch ID. Capability: same. Friction: down. Only you may start a Red action that runs unattended, and the code stops a detached agent launch that passes the other checks. One code still covers both acts when they happen together. The checker preferred A: Asking twice within a minute proves nothing new, so the common case should need one code.

Checked: 092/3#6, 092/10#2, 092/6#14-15; GOVERNANCE.md 5.12

Items: T-12, T-13

### g1-d25. Scripted run while Delphi is already running

Possible theater, low importance, Authority and approvals

Should a script with no terminal be able to run a task in a workspace whose Delphi service is already running?

`delphi run` stops and tells you to stop the service or use another workspace. The rule keeps a script from taking over your session and answering its cards. A limited pass for scripts is mentioned but not planned.

- A: Keep the refusal; build the limited pass when you need it
- B: Build the limited pass now, so scripts can share the running service

**Recommended: B.** Build the limited pass. You create it once, and a script can then start a task in the running workspace and read that task's result. It can never answer a card, change trust or see other sessions. Until it exists, keep the refusal and its message. Capability: up. Friction: down. Who may answer cards stays guarded, because the pass has no power to answer. The cost is new code and one more pass to protect, so it must be listed and easy to revoke. The checker preferred A: With the app keeping Delphi running, the refusal would hit almost every script in your main workspace, so it is not a rare inconvenience.

Checked: 016/2#2, 016/2#4, 016/2#6

Items: T-11

### g1-d26. Running the email relay as a service

Possible theater, low importance, Authority and approvals

Should the relay (which sends cards to you by email) be allowed to start without a terminal?

Delphi gives the relay its pass only if it was started from a terminal. This stops you running it as a background service. A script running as you could create a fake terminal.

- A: Drop the terminal requirement; keep the relay's narrow powers, card codes and authenticator codes
- B: Keep it

**Recommended: A.** Let the relay start without a terminal, so you can run it as a background service. Keep its narrow powers, the card codes, the authenticator codes and the ratified sender list. Show in the app and in delphi doctor that a relay is running. Capability: up. Friction: down. The codes and sender list guard answers from off the machine. What is given up is a check that stopped only careless scripts.

Checked: 014/2#3; crates/delphi-core/src/server.rs:388, 912-918

Items: T-9

### g1-d27. Loader variables for the Delphi service

Possible theater, low importance, Authority and approvals

Should you be able to pass library-loading variables (`DYLD_*`, `LD_*`) to one tool when you ratify it?

Listing one is a configuration error, and no reason is written down. These variables can load other code into the service that holds your credentials.

- A: Keep refusing them for the service, and write down the reason
- B: Allow them for one named tool, never for the service itself

**Recommended: A.** Keep refusing these variables for the service, write down the reason, and make the error message say it. Add a per-tool exception only when someone needs one. Capability: same. Friction: same. It protects the process that holds credentials and runs unattended work. No known use is lost.

Checked: 137/4.1#5; crates/delphi-core/src/daemon_env.rs:26-33

Items: T-3

### g1-d29. Charter list of what the red team protects

Conflict, low importance, Authority and approvals

Should the charter itself name all the boundaries the red team uses when it judges whether a gate is needed?

The red team's instructions credit the charter with a list that includes other model families' tokens and seats, and records that are trusted later. The charter clause does not name those two. You approved the red team's instructions.

- A: Add the missing items to the charter (you ratify it)
- B: Change the instructions to say "the charter clause and this list"

**Recommended: A.** Add the two missing items to the charter: other model families' tokens and seats, and records that are later trusted. You ratify the change, and the red team's instructions then point to that one list. Capability: same. Friction: same. All kept boundaries are in one place that only you can change. A clear list also makes it easier to refuse gates that guard none of them.

Checked: 001/6I#9, 137/3#5; GOVERNANCE.md 5.13 (line 110)

Items: X-97

### g2-d12. Claiming work after you have already started

Possible theater, low importance, The agents

When a session claims a piece of work but already has uncommitted changes, should Delphi refuse or warn?

A claim is a notice that tells other sessions who is building what. It is refused when the folder has uncommitted changes, and no option overrides that.

- A: Warn and record the claim when the session is in its own separate work folder and branch; still refuse elsewhere
- B: Keep the refusal

**Recommended: A.** In its own work folder and branch, a session with uncommitted changes gets a warning and its claim is recorded. In a shared folder the claim is still refused. Capability: up. Friction: down. No kept boundary is involved: a claim is only a notice, and a late one still prevents double work.

Checked: 107/10.3#3, 107/10.3#7; crates/delphi/src/slice_claims.rs guard

Items: T-43

### g2-d13. How sure Delphi must be before suggesting a role

Gap, low importance, The agents

How often must Delphi's automatic choice of role be right before a host adopts it?

The current cut-off, 0.55, is marked provisional and was set on a small sample. The rules ask for a precision target from you and at least 30 example tasks with the right role marked. One known miss: a pricing-strategy question ranks the red-team first and does not surface the strategist.

- A: Require 9 in 10 correct, measured on 30 or more real tasks you have labelled
- B: Require 8 in 10 (more suggestions, more wrong ones)
- C: Leave the provisional cut-off for now

**Recommended: A.** Aim for 9 in 10 on at least 30 real tasks. Delphi drafts the labels from past sessions and you only correct them in one pass; until then show the role as a suggestion, and fix the pricing-strategy miss. Capability: up. Friction: same. No security goal is at stake. The cost is a short labelling pass from you and fewer automatic suggestions; 9 in 10 is a judgement, not a measured figure.

Checked: 098/8#5, 041/13#5; crates/delphi/config.example.toml adopt_threshold

Items: Q-82

### g2-d15. How strictly a new theme is checked

Possible theater, low importance, The agents

Should theme wording checks and the red-team read be warnings and options, since you approve every theme yourself?

A theme's short voice phrase is refused if it holds any of 20 ordinary words such as 'design' or 'keep', the word 'you', a sentence break or more than 10 words. A red-team review of each new theme draft is also required. By default the voice reaches no prompt.

- A: Show wording problems as warnings when you approve, and make the red-team read optional; still refuse hidden characters, over-long text and phrases aimed at rules or tools
- B: Keep both as they are

**Recommended: A.** Show wording problems as warnings beside the theme when you approve it, and offer the red-team read as an option. Still refuse hidden characters, over-long text and phrases aimed at rules or tools. Capability: up. Friction: down. Themes still cannot change behaviour, and your approval stays the control. For a theme from someone else, Delphi should suggest the red-team read.

Checked: 001/6G.1#8 to 001/6G.1#11, 001/6G.9#6, 001/6.5#4; crates/delphi-engine/src/persona.rs VOICE_WORDS, voice_errors

Items: T-44, T-46

### g2-d16. Small commands an agent may not run for you

Possible theater, low importance, The agents

May a session run two small commands when you ask: setting Claude Code's colours, and clearing a 'read outside messages' label?

Both need a real terminal; the colour command also refuses inside an agent seat, and the label command is specified to do the same. The label command's own text calls this a speed bump, because any process running as you can change the file. The label blocks nothing, but it informs you when you later decide what to trust.

- A: Allow the colour command with a yes flag when you asked; keep the label command at a terminal
- B: Allow both on your word; the label's removal stays in the record
- C: Keep both at a terminal, and list the exact markers of an agent seat in the text

**Recommended: A.** When you ask, the session sets Claude Code's colours itself with a yes flag. Clearing the 'read outside messages' label stays a command you run at a terminal. Capability: up. Friction: down. Taint and trust: an agent should not clear the label on its own history. The terminal step is a speed bump, not a real defence, but it is rarely needed.

Checked: 106/12#15, 106/12#20; crates/delphi/src/connect_theme.rs; 001/6H.6#37 to 001/6H.6#39, 001/6H.13#15; xenia_terminal.rs seat_env (names the markers); no messages command found yet

Items: T-45, T-47, Q-108

### g2-d17. Keep the drawn characters after the console goes

Gap, low importance, The agents

Should the three-line drawn characters go away with the old console, leaving only the small face badges?

The drawn characters appear on console screens that will be deleted. Their text and code disagree on details, such as the scout closing all three eyes, and later roles' head shapes are written nowhere. The scout's small badge also shows no alarm face, and no text says how long surprise and alarm faces last.

- A: Drop the drawn characters; keep the badges, give the scout an alarm badge, and show surprise and alarm as still faces until the state changes
- B: Keep the drawn characters for the app or chat, and write down the missing shapes and timings

**Recommended: A.** Drop the drawn characters with the old console and keep the small badges. Give the scout an alarm badge, and show surprise and alarm as still faces until the state changes. Capability: same. Friction: same. No kept boundary is involved, and still faces respect reduced motion. Some charm is given up for less upkeep.

Checked: 005a/4#5, 005a/4#9, 005a/4#10, 005a/5.2#2, 005a/7#6, 087/3.1#16, 087/10#4; crates/delphi/src/avatar.rs badge_cells and mascot cells

Items: X-367, X-368, Q-92, Q-93, Q-94

### g2-d21. Read tools on a host Delphi does not know

Possible theater, low importance, The agents

On a host whose read limits Delphi cannot determine, should Delphi's local read tools still work?

The rule refuses Delphi's git and section-reading tools there, although the session can read the same files itself. The text calls this a declared exception to matching the host. The same rule also covers tools that send files to another model family, where it guards a real boundary.

- A: Allow local reads inside the current project; keep the refusal for anything sent to another family
- B: Keep the refusal for both

**Recommended: A.** Delphi's git and section-reading tools work inside the current project on any host. Anything sent to another model family is still refused when the host's read limits are unknown. Capability: up. Friction: down. What leaves the machine stays guarded. What is given up: if an unknown host hides a project file, Delphi's tool could still show it, so the tool should say that the limits are unknown.

Checked: 157/1.2#3, 157/4#34, 157/4#37, 157/14#5; no grant_unknown in crates yet

Items: T-55

### g2-d22. A writer worker on hosts with coarse tool control

Possible theater, low importance, The agents

Should the writer run as a separate worker on hosts that cannot limit a worker's tools?

On those hosts no writer worker is made, so the writer works only in the main thread. The aim is to keep it away from the tool that proposes facts to the knowledge base. In the main thread it can reach that tool anyway.

- A: Make the writer worker everywhere and tell it to use the page tool only
- B: Keep it off those hosts

**Recommended: A.** Make the writer worker on every host and tell it to use only the page tool. You can then hand writing to a worker anywhere. Capability: up. Friction: down. Trusted records: proposed facts still wait for review. On these hosts the limit is an instruction, not code, just as it is in the main thread today.

Checked: 107/12.3#11, 107/12.3#15; REACH-36

Items: T-56

### g2-d27. Hourly limits on messages between sessions

Possible theater, low importance, The agents

Should a message to a whole project count once against the sender's hourly limit?

A session may send 20 messages an hour and a project 60. A message to a whole project counts once for each receiver, so with six receivers the fourth broadcast in an hour is refused. The limits stop agents from talking to each other in an endless loop.

- A: Count a project message once for the sender, keep the project limit per receiver, and make both limits settings
- B: Keep the fixed limits as they are

**Recommended: A.** A message to a whole project counts once for the sender. The project limit still counts each receiver, and you can change both limits in settings. Capability: up. Friction: down. Unattended work: the limits still stop endless agent loops, provided only you can change them.

Checked: 001/6H.6#33, 001/6H.6#34, 001/6H.12#14; crates/delphi-engine/src/session_messages/store.rs check_caps (fixed constants)

Items: T-50

### g2-d28. Logging outside consultations in the mission

Gap, low importance, The agents

Should Delphi still log each consultation from a host tool in the active mission's folder?

A rule promises such a log, but says nothing about its contents, or what happens with no active mission. The code I found writes only one central log of ended sessions, not a mission file.

- A: Drop the promise; findings and session summaries already record the work
- B: Define the log's fields and build it

**Recommended: A.** Drop the promise of a log in the mission folder. Findings and session summaries remain the record of outside consultations. Capability: same. Friction: same. Trusted records: nothing that exists today is removed, only a promise that was never built.

Checked: 077/1#9; crates/delphi-engine/src/session.rs (central sessions.jsonl)

Items: Q-84

### g3-d10. Cancel a job started by another session

Possible theater, low importance, Working from a host

If you ask one session to stop a Delphi job that another session started, should it be able to?

A session can cancel only its own jobs. You can stop running work yourself from the app or from Delphi's chat, but the rule names only the old console, which is being retired. Cancelling can only reduce what runs.

- A: Keep own-session as the default, allow any job when you ask for it, and name the app as the other route
- B: Keep the refusal and only correct the text to name the app and chat

**Recommended: A.** A session stops its own jobs by default. When you ask it to stop another session's job, it names the job and its owner, then stops it. The app and Delphi's chat are the other routes. Capability: up. Friction: down. Input that is not yours: a misled session could stop work, but stopping adds no authority. Recording who asked makes it visible.

Checked: 098/19#8; mcp_host.rs cancel_job; app_keys.rs CONTROL_METHODS (app.task_cancel); chat.rs line 2284

Items: T-62

### g3-d11. Learning from a session log you point at

Possible theater, low importance, Working from a host

When you type the command to learn from a session log, should it run without a separate one-time switch-on?

The command refuses until you have run it once with an enable option in that project. Its results are only staged for your review. The same switch also covers learning that runs by itself when a session ends.

- A: Let the typed command run; keep the switch for automatic learning
- B: Keep the switch for both

**Recommended: A.** Run the command when you type it, with no switch first. Keep the switch for learning that runs by itself when a session ends. Capability: same. Friction: down. Unattended work keeps its switch, and results are still only staged for your review.

Checked: 062/8.3#3, 062/12#14; transcript.rs line 153; docs/guides/using-delphi-from-other-tools.md line 177

Items: T-61

### g3-d15. Which commands may trigger a skill

Possible theater, low importance, Working from a host

May your own skills be triggered by any command, such as terraform or docker?

A skill can add its advice when a matching command is about to run, but only for nine programs, among them git, cargo and npm. You chose that list on 2026-12-05 so that skills would not fire on cd or echo. Any other program is refused.

- A: Allow any program in your own skills, with a warning for shell words like cd; keep the list for shipped skills
- B: Keep the nine and add names when asked

**Recommended: A.** Let your own skills name any program, such as terraform or docker, and warn on shell words like cd or echo. Keep the short list for skills Delphi ships. Capability: up. Friction: down. Taint and trust hold because only skills you approved are delivered. The warning keeps your reason for the list.

Checked: 106/15.3#5, 106/15.10#4, 106/15.10#11

Items: T-80

### g3-d16. Summary reminder when Delphi cannot tell who typed

Conflict, low importance, Working from a host

Should messages whose sender is uncertain count toward the reminder to leave a session summary?

The reminder appears once, at the eighth message. A newer approved rule, not yet built, counts only messages known to be yours. Until each host version is checked, every message counts as uncertain, so the reminder would never appear.

- A: Count uncertain messages for this reminder only
- B: Let the reminder disappear on unchecked hosts, and say so

**Recommended: A.** Count uncertain messages for this one reminder, so it still appears once, at the eighth message, on every host. They count as yours for nothing else. Capability: same. Friction: same. Input that is not yours still grants nothing; this is only advice. Without it, more sessions would leave no summary.

Checked: 105/5#5, 105/12#6, 157/2#7, 157/2#9, 157/2#10, 157/2#22, 157/2#23; host_hooks.rs line 894; no tracker folder for the newer spec

Items: X-29, Q-159

### g3-d17. Reminder after a long pause in Antigravity

Gap, low importance, Working from a host

In Antigravity, should Delphi repeat its short reminder after a 30-minute pause?

Other hosts signal when they shorten a long conversation, and Delphi can then remind the session of its role. Antigravity is reported to give no such signal. The proposal is to guess from a gap between messages, at most once a gap.

- A: Yes, after 30 minutes, once a check confirms there is no signal (it will sometimes remind for nothing)
- B: No reminder there

**Recommended: A.** First check that Antigravity gives no signal. Then repeat the one-line reminder on your next message after a 30-minute gap, once per gap. If a signal turns up, use that instead of the guess. Capability: up. Friction: same. No protected goal is at stake. The cost is one line of text that will sometimes be needless, and its benefit is not measured.

Checked: 105/15.2#14, 105/15.10#3

Items: Q-160

### g3-d19. A cheaper, quicker Council on request

Possible theater, low importance, Councils and Panels

May you ask for a Council that uses smaller models than the seats normally use?

A Council can be raised to stronger models but never lowered; a request below a seat's normal level is refused. The reason given is ruling quality and not saving cost.

- A: Allow it when you ask, and label the ruling as run on smaller models
- B: Keep the refusal

**Recommended: A.** Let you ask for a quick Council on smaller models and label the ruling that way in its record. It never becomes the default and Delphi never lowers a Council by itself. It does not count as the required review of a spec unless you say so. Capability: up. Friction: down. Records later trusted: the label keeps a light ruling from passing as a full one.

Checked: 003/4.2#4, 123/6#4; council.rs lines 216-226 and 1872-1884

Items: T-105

### g3-d23. Two Copilot seats in one Panel

Gap, low importance, Councils and Panels

When a Panel uses two Copilot seats under your standing permission, should the second wait for the first?

An approved rule, with no sign in the code that it is built, allows only one unsettled Copilot launch at a time, so charges cannot pile up. A second seat launched in parallel would be refused, and the Panel would lose it.

- A: The second seat waits its turn (slower, no seat lost)
- B: Never propose two Copilot seats under standing permission
- C: Keep the refusal

**Recommended: A.** Start the second Copilot seat when the first one's charge is settled, and show it as waiting. You get both answers, only later. If the first charge never settles, report the second seat as not run and do not wait forever. Capability: up. Friction: down. Other families' tokens: the limit of one unsettled launch at a time still holds.

Checked: 104/14#2, 104/14#35, 104/14#44; a search of crates/ for the refusal text and charge_by found nothing

Items: Q-230

### g3-d24. Asking before a Panel on the host's own tokens

Possible theater, low importance, Councils and Panels

Must your host ask you before it runs a Panel that uses only its own model?

A yes is needed when the host proposes the Panel, when stakes are marked high, or when another model family takes part. Only the last case spends anything beyond the host's own tokens. Delphi cannot see whether you really said yes.

- A: Ask only when another family takes part; otherwise say the plan in one line
- B: Keep asking in all three cases

**Recommended: A.** The host says the plan in one line and starts when only its own model takes part. It asks you once when another family joins. Capability: same. Friction: down. Other families' tokens and seats keep their question. Given up: a pause before a Panel uses more of your host plan; you can still stop it.

Checked: 089/4#5, 089/15#4; host_rpc.rs lines 992 and 2219

Items: T-109

### g3-d25. Throwing away an answer after a stray write

Possible theater, low importance, Councils and Panels

If a reviewing seat wrote outside its own folder, or the record of what it did is incomplete, should its answer be thrown away?

When your files also changed during the run, such an answer is discarded although it was paid for. The write has already happened, so discarding undoes nothing. You already chose to keep and flag answers from seats that only ran commands.

- A: Keep the answer with a loud warning that names the changed files
- B: Keep discarding in these cases

**Recommended: A.** Keep the answer and open it with a warning that names the changed files. Do not count it as an independent review or toward a Council's result until you accept it. Capability: up. Friction: down. Records later trusted: you get what you paid for, but a doubtful review cannot quietly support an approval.

Checked: 089/18#6, 089/20#4 to #7, 089/20#15; harness_run.rs lines 2116-2124

Items: T-110

### g3-d27. Tools for the seat that writes the ruling

Gap, low importance, Councils and Panels

Should the seat that writes a Council's ruling work without tools?

It reads every other seat's words, marked as data, and keeps eight read and search tools. The seats of the second round run without tools. The open recommendation was to leave this seat alone, because nothing had failed there.

- A: Leave it as it is
- B: Take its tools away, like the second round

**Recommended: A.** Leave its reading tools in place, so it can check a fact before it writes the ruling. Nothing changes for you. Capability: same. Friction: same. Taint and trust: its tools only read, and Delphi's code, not this seat, works out whether to escalate and writes the dissent section.

Checked: 128/8#3, 128/2~S1-A-seat-that-reads-p#4; council.rs lines 2066-2076; engine.rs lines 3326 and 3451

Items: Q-219

### g4-d08. Raising or lowering a role's model rank

Possible theater, low importance, Models, carriers and tools

Should the command that moves a role up or down in model rank take effect after one yes at the terminal?

The command edits your settings file, then you must approve the same change again with the ratify step. The ratify step protects the file from silent edits by an agent. The command already refuses to run inside an agent's seat.

- A: The command shows the change and one yes at a terminal both applies and ratifies it; other edits to the file still wait
- B: Keep the separate ratify step

**Recommended: A.** Show the exact change and take one yes at a terminal. That yes ratifies only this one setting. Any other waiting edit in the file stays waiting and is listed. Capability: same. Friction: down. Ratification stays yours, because you see the exact change and approve it once. An agent's silent edit still has no effect.

Checked: 056/4#3, 056/4#4, 056/10#4; crates/delphi-core/src/lock.rs ACCESS_KEYS (grades is pinned)

Items: T-85

### g4-d09. The '!' shell shortcut after the old console goes

Gap, low importance, Models, carriers and tools

Should you still be able to run your own shell command with '!' in the app or chat, and should your deny list apply to it?

The shortcut belongs to the old console, which is due for deletion, and no replacement is named. It refuses commands that match the deny rules written for agents. An organization's deny policy also applies.

- A: Drop the shortcut with the old console; use a normal terminal
- B: Keep it in chat only, warn on your own deny rules, and still obey the organization's policy
- C: Keep it in chat with all deny rules enforced

**Recommended: A.** Drop the shortcut with the old console and say so in the release notes. Use a normal terminal for your own commands. Capability: same. Friction: same. No goal is at stake. Your terminal already does this, and rules written for agents should not refuse your own commands. Given up: the convenience of one window.

Checked: 061/6#2, 061/6#3, 061/6#5; crates/delphi-engine/src/service.rs shell_run; no caller found in crates/delphi/src or app/

Items: T-91, Q-190

### g4-d13. Reading the spending of your own sessions

Possible theater, low importance, Models, carriers and tools

How strict should Delphi be when it reads the spending of one of your own sessions?

A command you type is refused if that session is marked private, although it prints only counts and model names. For agents, Delphi must match the session through process checks, and it gives no figure when it is unsure. That matching picks the right session and also keeps an agent from choosing another one.

- A: Let your own typed command work on private sessions; keep the refusal and the matching for agents
- B: As A, and let your coding tool name its session when matching fails, with the figure labelled 'declared'
- C: Keep both checks as they are

**Recommended: B.** Your typed command works on every session, private ones too. When Delphi cannot match your coding tool's session, the tool may name it and gets the figure marked 'declared'. Private sessions stay refused to agents, and a declared figure never counts as a confirmed reading. Capability: up. Friction: down. Private sessions stay out of what a model is told, and the label keeps the record honest. Given up: an agent could name the wrong session, but it would see only counts. The checker preferred A: A coding tool with a shell can already run your typed command, so giving it no figure adds friction without protecting anything.

Checked: 149/10.4#2, 149/10.4#3, 149/10.4#5, 149/10.4#6, 149/10.4.1#10, 149/10.6#6; tracker 149/S1 (the command and tool are not built)

Items: T-88, T-89

### g4-d16. A 20% ceiling on Copilot use

Possible theater, low importance, Models, carriers and tools

Should Delphi refuse Copilot work that would use more than 20% of the current allowance?

The rule is approved but not built. It would block work you asked for on your own subscription. Seats on other companies' models already have their own caps.

- A: Drop it for work you start; show the share instead, and refuse only unattended runs
- B: Build it as written
- C: Drop it completely

**Recommended: A.** Do not block Copilot work you start. Show the share of the allowance it is expected to use. Unattended runs stop at 20% unless you set another share. Capability: up. Friction: down. Unattended use stays limited, and the caps on seats from other companies' models are unchanged. Nothing else is given up.

Checked: 051/2.4#4, 051/4#4, 051/8#5

Items: T-97

### g4-d18. Only one console at a time

Possible theater, low importance, Workspaces, projects and daemons

When the old full-screen console is deleted, should the one-console-at-a-time rule go too?

A second console is refused unless it takes over. You asked for that in November, and later removed the same rule from the app as friction. Part of the rule, which would refuse some commands from other connections, exists in code but is never switched on.

- A: Remove the rule with the old console, give none to chat, and never switch on the unused part
- B: Keep it for chat as well

**Recommended: A.** Remove the rule with the old console. The app and chat can be open together, and the first answer to a card counts. Remove the unused part from the code too. Capability: up. Friction: down. An approval is still answered only once, by a separate check. The rule prevented confusion, not misuse.

Checked: 136/1.2#3, 136/3.2#27, 136/3.2#72, 136/12.2#3, 136/13.1#8, 136/13#2; crates/delphi-core/src/seat.rs; crates/delphi-core/src/server.rs:380, 402, 1647

Items: T-199, Q-412

### g4-d19. Blocking new windows while an unsandboxed command runs

Possible theater, low importance, Workspaces, projects and daemons

Should opening a new console need confirmation while a command runs outside the sandbox?

The rule is written and the code has the check, but nothing ever turns it on, so it does nothing today. The command it guards against already runs with your own access. If switched on, it could block your own new window.

- A: Remove the rule and the unused check (no change in what happens today)
- B: Switch it on for consoles that can act, but not for read-only views

**Recommended: A.** Remove the rule and the unused check. You can always open a new window, as today. Capability: same. Friction: same. No goal is lost. The command it would guard against already has your own access, and the check has never been on.

Checked: 005/2.1#17, 005/2.1#18; crates/delphi-core/src/server.rs:415, 502, 926, 1397 (amber_active is only initialised to false and read; no code in crates/*/src sets it)

Items: T-200

### g4-d20. Reopening your last workspace in the app

Conflict, low importance, Workspaces, projects and daemons

Should the app reopen the workspace you used last?

With several workspaces running, the app shows a start screen each time. A later text recommends returning to the last one, but no answer from you is recorded.

- A: Reopen the last one if it is running, otherwise show the list
- B: Always show the list when several are running

**Recommended: A.** Open the last workspace if it is running, and show its name clearly with the list one click away. Otherwise show the list. Capability: same. Friction: down. No trust goal is at stake. The clear name keeps you from working in the wrong workspace.

Checked: 130/9#3, 130/3.2#3, 136/9#8; no such preference found in app/src or app/src-tauri/src

Items: X-284

### g4-d21. How much works in a moved, unlinked project folder

Possible theater, low importance, Workspaces, projects and daemons

In a project folder that was moved and is not yet relinked, should you be able to pick another project, or ask for a review?

Delphi holds such a folder read-only so that notes do not land in the wrong project. It also refuses your choice of another healthy project, and refuses reviews and Councils. The read-only hold does protect saved records.

- A: Let your explicit choice of another project lift the hold, and allow reviews and Councils without project memory; keep refusing notes, findings and research
- B: Allow only the explicit project choice
- C: Keep all refusals

**Recommended: A.** Let your explicit choice of another project lift the hold. Allow reviews and Councils from the moved folder, marked as run without project memory. Keep refusing notes, findings and research there, and show the one command that relinks it. Capability: up. Friction: down. Nothing is saved into the wrong project's memory, so later records can still be trusted.

Checked: 062/3.3.1#22, 062/3.3.1#194, 058/23.2#32, 058/23.2#34; crates/delphi-engine/src/mcp_host.rs HELD_ALLOWED

Items: T-195, T-196

### g4-d22. A separate permission for choosing the active project

Possible theater, low importance, Workspaces, projects and daemons

Should the app need its own permission to switch the active project, or should its existing 'request' permission cover it?

You approved a separate permission that can be given inside the app. It is not built. It stops an app paired by code, which can only read, from changing where work goes, though such a change can only pick a project you registered.

- A: Keep the separate permission as you approved it
- B: Put it under the existing 'request' permission (one permission fewer; read-only apps still cannot switch)

**Recommended: B.** Put project switching under the existing 'request' permission. An app that can only read still cannot switch. This replaces something you approved, so record it as your new decision. Capability: same. Friction: down. A read-only app still cannot change where work goes. Given up: you cannot allow requests while forbidding project switches.

Checked: 062/3.3.1#158, 062/3.3.1#161, 062/3.3.1#162, 062/3.3.1#182, 062/3.3.1#192; crates/delphi/tests/app_grants.toml; no app.pin_set in crates/

Items: T-197

### g4-d23. Size limit on shared memory

Possible theater, low importance, Workspaces, projects and daemons

Should Delphi refuse to add an entry you accepted once shared memory reaches 200 entries or 256 KB?

The limit is built and refuses your acceptance until you retire something. No reason for the numbers is recorded. The limit affects quality and size, not trust.

- A: Warn, suggest entries to retire, and still save
- B: Keep the refusal and record a reason for the numbers

**Recommended: A.** Save the entry you accepted. Past 200 entries or 256 KB, warn and suggest which entries to retire. Capability: up. Friction: down. Your acceptance still decides what becomes shared memory. The limit guards tidiness, not trust, and the separate cap on always-loaded rules stays.

Checked: 058/7.4#4; crates/delphi-engine/src/promote.rs:45-46

Items: T-198

### g4-d28. Small local models in a Council

Gap, low importance, Models, carriers and tools

May a small local model take a seat in a Council?

This was left open. Seats can already step down when their model is unavailable. A weak voice could count the same as a strong one.

- A: Only as a last resort, clearly labelled, and not counted towards having enough voices
- B: Never; the seat stays empty
- C: Yes, like any other model

**Recommended: A.** Use a small local model only when nothing else can fill the seat. Label its answer, and do not count it towards having enough voices. Capability: up. Friction: same. A Council record must not look better supported than it was. The label and the count keep it honest.

Checked: 035/7#3, 035/3#22, 002/4.1#28; crates/delphi-adapter/src/config.rs is_reduced

Items: Q-175

### g4-d30. Database queries that cost money

Gap, low importance, Models, carriers and tools

Before a BigQuery search runs, should Delphi show you the query or check its size first?

This connector is only planned. Even a read-only query is billed to your project. The text says to decide this before the connector is approved.

- A: Check the size first and ask only above a limit you set; show the query if no size check exists
- B: Always show the query and ask
- C: Never ask

**Recommended: A.** Check the size first and run small queries at once. Ask above a limit stated in data scanned, with a starting value you can change. If the size cannot be checked, show the query and ask; an unattended run refuses it. Capability: up. Friction: same. Unattended work cannot cause a large bill. Nothing is lost now, because this connector is not built.

Checked: 010/11.1.2#4, 010/11.1.2#7; no BigQuery connector found in the connector code or example settings

Items: Q-195

### g4-d31. Trying out models nobody has rated

Gap, low importance, Models, carriers and tools

May a model that has no rating be tried on research tasks, where no automatic test checks the result?

The rule allows trials only on tasks with a plan and an automatic check. The code allows them for any role that follows plans, including the two research roles, which have no such check. This applies only if you switch on automatic model selection, which is off by default.

- A: Allow trials only for building tasks, whose results are tested
- B: Also allow them for research, with a label on the result

**Recommended: A.** Try unrated models automatically only on building tasks whose results are tested. You can still choose any model for research yourself. Capability: down. Friction: same. Research records that people later trust should not come from an unproven model by accident. Given up: automatic ratings for research models, which need a checked test first.

Checked: 056/2.2#3, 056/7#3, 056/10#3, 056/10#6; crates/delphi-engine/src/assign.rs:149, 229-230; crates/delphi-engine/src/model_classes.toml

Items: Q-173

### g5-d05. Who may add a new model family mapping

Possible theater, low importance, Specs, approval and review

May a new model be added to the family table on your word in chat, instead of at your terminal?

The table says which family each model belongs to, so a wrong entry could make a same-family review look independent. The approved plan puts the whole table behind your terminal, though this is not built. Reviews by a new, unmapped model earn no credit until it is added.

- A: Additions merge on your word in chat; changes and removals of existing entries need the terminal
- B: Every change needs the terminal (strongest guard, a delay for each new model)

**Recommended: A.** A new model is added on your word in chat, and Delphi shows you the model and the family it will be given. Changing or removing an existing entry needs your terminal. Capability: up. Friction: down. The table decides which reviews count as independent, so existing entries stay protected. A wrong new entry is still possible, but you see it before it merges.

Checked: 153/3.6#6, 153/2#3, 153/14#12; merge-gates.toml (model_families.toml is not listed)

Items: T-118

### g5-d06. Whether a small re-review needs the strategist too

Gap, low importance, Specs, approval and review

When a reviewed spec is edited, does the short re-review need both the red-team and the strategist, or only the red-team?

A full review has two reviewers: a red-team from another family, and a strategist who checks scope. The counting rule seems to ask for both in every review. The cost estimate counts a strategist only for the full review.

- A: Only the red-team, unless the edit changes scope (fewer tokens)
- B: Both, every time (the full check, about twice the seats for each re-review)

**Recommended: A.** A re-review runs only the red-team. The strategist joins when the edit adds or removes a feature, a boundary or a slice, or when you ask. Capability: same. Friction: down. It saves other families' tokens and seats, while the independent check stays on every edit. A scope change that nobody notices could miss the strategist.

Checked: 153/3.1#7, 153/3.2#3, 153/7#5, 153/3.5#2

Items: Q-250

### g5-d07. The overdue check of the new spec template

Gap, low importance, Specs, approval and review

Should the planned check of how well the new spec template works be done now, or dropped?

The check was due on 2026-12-18 at the latest: look at three specs written from the template and decide which rules to enforce in code. Its tracker file still says it is due, and no result is recorded. The rewrite is about to change the form of specs.

- A: Drop it, and set a new check once chapters are in use (no work on a form that is going away)
- B: Do it now on the specs already written (some work, and lessons for the chapter form)

**Recommended: A.** Close the old check as dropped, with the reason. Set one new check after the first three chapters have been built against. Capability: same. Friction: down. No kept boundary depends on this check. Some lessons about the old template are given up.

Checked: 133/2.4#2; missions/2026-10-23-foundational-design/tracker/133/R4.md

Items: Q-252

### g5-d11. Reading a pull request by its number

Gap, low importance, Specs, approval and review

Do you still want Delphi's reviewers to accept a pull request number, or is a branch name enough?

A review can already read a branch. Reading by number is specified but not offered by the live tool. It would add a call to GitHub each time.

- A: Drop it; the agent fetches the branch and names it (nothing to build)
- B: Build it (a little more convenient, one more network call)

**Recommended: A.** Drop the number option in the review tool. You can still say 'review pull request 123'; the agent fetches the branch and names it. Capability: same. Friction: same. No kept boundary is affected, and nothing you can do today is lost.

Checked: 135/20.6#6; crates/delphi-engine/src/mcp_host.rs lines 960 to 965 (branch, base, paths and seats only)

Items: Q-262

### g5-d13. Repeating the same words to approve slice merges

Possible theater, low importance, Building Delphi

If you say the same sentence again after an earlier approval ran out, should it count as a new approval?

You can approve merging several named pieces of a spec in one sentence. When that approval expires or reaches its limit, the same words are refused for ever; you must change a word or use a terminal. This stops an agent reusing an old approval by accident, but not one that alters the words.

- A: Yes, when the agent records it as a new message from you with its date (natural for you, slightly weaker against reuse)
- B: No, keep asking for different words (a small annoyance, a clear guard against reuse)

**Recommended: B.** Keep refusing the exact same sentence, but make the refusal helpful: it says the old approval ran out and shows a short line you can send, such as the same words with today's date. The new words must come from you. Capability: same. Friction: same. Merges stay yours, and an old approval cannot be reused by accident after a long session. It does not stop an agent that changes the words, and Delphi should not claim that it does.

Checked: 094/22.5#7, 094/22.8#7; crates/delphi/src/merge/mod.rs lines 295 to 321

Items: T-125

### g5-d19. Stopping after more than ten code conflicts

Possible theater, low importance, Building Delphi

Should an agent stop and hand the work to you when a branch has more than 10 code conflicts?

Today it must abort the update and report to you, whatever the conflicts are. It works on its own branch and nothing is pushed at that point. Conflicts in files that control merging also stop it, and that part would stay.

- A: Make the number a warning; the agent may carry on and says how many there were
- B: Keep the hard stop at 10 (you see large conflicts early, but more work comes to you)

**Recommended: A.** More than 10 conflicts becomes a warning. The agent carries on and reports how many there were and which files. It still stops for files that control merging, or when it cannot tell which side is right. Capability: up. Friction: down. The merge stays yours and the tests still run. You see a large conflict in the report and not before the work starts.

Checked: 135/15.3#14

Items: T-130

### g5-d20. Spending tokens to test Delphi's command hints

Gap, low importance, Building Delphi

Do you want to spend tokens on a live test of whether agents choose the right Delphi command?

The test exists, but its README says it has never been run on a real model. The example run has a limit of 80,000 tokens, and the pass mark needs one run on each of two model families.

- A: Wait until the rewritten instructions are in place, then run it once
- B: Run it now on two families (up to about 160,000 tokens)
- C: Drop the test and its pass mark

**Recommended: A.** Wait until the rewritten instructions are in place, then run the test once on two families, inside its token limit. Delphi asks before it spends the tokens. Capability: up. Friction: same. Other families' tokens stay your decision. Until the run, Delphi must say that the hints have not been tested on a real model.

Checked: 135/15.6#17, 135/15.7#10; dev/skill-evals/command_choice/README.md lines 32 to 51

Items: Q-283

### g5-d21. Who looks for tests that keep failing at random

Gap, low importance, Building Delphi

When should someone check for tests that failed at random in two or more runs?

The rule says such a test gets an owner. The list is made by a script that is run by hand, and nobody is told when to run it. So nothing starts the rule.

- A: Before each release, as a line in the release steps (cheap and regular)
- B: Automatically each week, opening issues (no memory needed, but a new permission to write issues)
- C: Only when a build fails and someone asks why (no work; slow problems go unnoticed)

**Recommended: A.** Add one line to the release steps: run the script, and give each test that failed at random in two or more runs an owner. The agent preparing the release does it, not you. Capability: up. Friction: down. No unattended job gets new rights. A flaky test may wait until the next release to be noticed.

Checked: 125/10.2#4, 125/10.8#5

Items: Q-275

### g6-d06. Old size limits on saved quotations

Conflict, low importance, Knowledge and research

Should we drop the older limits on how much of a source may be saved as quotations?

A saved quotation may be at most 4 KiB, and quotations from one restricted source at most 10% of it or 16 KiB. By default the full text of the same source is already kept on this machine. Newer limits apply wherever text leaves the machine.

- A: Drop the older limits and rely on the ones where text leaves
- B: Keep both sets

**Recommended: other.** Drop both older limits wherever the full text is already kept. Keep only the total share limit for pages that Delphi deliberately keeps as excerpts, such as those with a rights notice or a summary-only entry. Capability: up. Friction: down. What leaves the machine is still limited at every exit, and the excerpts-only choice keeps its meaning. The checker preferred A: The checker's reason is that the full text is already kept, but that is not true for pages with a rights notice or a summary-only entry.

Checked: 055/3.1#7, 055/12#4, 055/13#3, 142/2.5#3, 142/2.5#7; library_excerpts.rs lines 16-17 and 123

Items: X-61, T-153

### g6-d07. Confirmation when packaging a bundle

Possible theater, low importance, Knowledge and research

Should packaging a knowledge bundle on your own disk ask for a typed confirmation?

When there are licence warnings, packaging, publishing, uploading and mirroring each ask, with no flag to skip it. Packaging only writes a local file.

- A: Print the warnings when packaging; ask only when publishing, uploading or mirroring
- B: Ask at every step, as now

**Recommended: A.** Packaging prints the licence warnings and finishes. Publishing, uploading and mirroring still ask, and show the same warnings again. Capability: same. Friction: down. What leaves the machine: every step that sends something keeps its confirmation.

Checked: 055/11.1#4; crates/delphi/src/bundle_pack.rs line 191, bundle_xenia.rs line 552, bundle_licence.rs

Items: T-154

### g6-d12. Logging the text of approved searches

Conflict, low importance, Knowledge and research

Should the research log keep the words of a search you approved on a card?

One rule logs the query. A later one says to log only counts and where the query came from. The code logs the text.

- A: Keep the text in the local research log, as for every other search
- B: Log counts only

**Recommended: A.** Keep the words of an approved search in the local log, as for every other search. A search withheld by the privacy check still leaves no text. Capability: same. Friction: same. What leaves the machine: you can see afterwards exactly what was sent.

Checked: 098/20.10#17, 098/20.10#40, 098/20.10#63; research_run.rs lines 1337-1370

Items: X-459

### g6-d13. Agents running read-only reports

Possible theater, low importance, Knowledge and research

May agents run Delphi's validation reports and the check that re-tests failed page drafts?

All validation commands are refused inside an agent run, even ones that only print a report. Re-testing failed drafts is refused too: its latest rule says it calls no model, but the code still calls the validator and spends tokens.

- A: Allow the read-only reports; make the re-test free of model calls and allow it too; keep refusing anything that changes trust, limits or private test data
- B: Keep refusing them all

**Recommended: A.** Agents can run reports that only print. Allow the re-test of failed drafts once it really calls no model. Anything that changes trust, limits, modes or private test data stays refused. Capability: up. Friction: down. Ratification stays yours: a report raises no trust. Until the re-test is fixed it spends tokens, so it stays refused.

Checked: 100/7.1#3, 100/10#8, 100/7.3#7, 040/23.7#4, 040/25#5, 040/25#14, 144/11#8, 144/11#10, 144/11#11, 144/13#31; crates/delphi/src/main.rs cmd_validation line 1774; pages_cmd.rs line 725; library_page_validate.rs replay_topic_draft

Items: T-150, T-158, X-244

### g6-d14. Who may answer a disputed page statement

Conflict, low importance, Knowledge and research

May an agent resolve a disputed statement on a page, or only you?

The rule allows you or an agent. The code allows only you; agents can read the list. An answer can keep or drop the statement, and the validator then checks it again.

- A: Only you answer; agents may read the list and suggest an answer
- B: Agents may also answer, with the answer recorded as theirs

**Recommended: A.** Agents can read the disputed list and attach a suggested answer with a reason. You accept or change it in one step. Capability: up. Friction: down. Records that are later trusted: an answer reads as your judgement, so only you give it.

Checked: 139/11#6; crates/delphi/src/pages_cmd.rs lines 427-450; tracker/139/H.md

Items: X-245

### g6-d15. Raising the validator to write facts itself

Possible theater, low importance, Knowledge and research

Should there be one simple way to let the validator record validated facts by itself?

The terminal command takes a reason and has no typed word. A second route for the old console wants an exact word typed as well, but its card was never built and the console is being removed.

- A: Keep only the terminal command with a reason; remove the old console route and its typed word
- B: Build the same action in the app, with one confirmation
- C: Keep both routes

**Recommended: A.** Keep the one terminal command with a reason, and remove the old console route and its typed word. The app can show the current mode and the command to copy. Capability: same. Friction: down. Ratification stays yours: this hands the validator a lasting power, so one deliberate act is right. The terminal records intent and is not a defence.

Checked: 040/25#16, 040/25#17, 040/25#18, 058/14#3, 052/3.3#2; crates/delphi/src/main.rs validation command help; app/src/decisions.ts inbox kinds

Items: T-148, Q-326

### g6-d18. How many validator verdicts you audit

Conflict, low importance, Knowledge and research

Should you audit by volume, or by how risky each claim is?

Built: you see every positive verdict until 50 in a week, then at least a fifth from each group of sources. An older plan, to apply unless you objected, was every claim resting on several secondary sources and one in five resting on a primary source.

- A: Keep the built method
- B: Switch to auditing by risk

**Recommended: A.** Keep the built method, but show the verdicts as one list you can work through together, not one card each. Look at risk-based auditing again once there are real numbers. Capability: same. Friction: same. Records that are later trusted: your audit is what shows whether the validator can be relied on.

Checked: 040/15.3#4, 040/15.4#9, 040/25#4, 040/22#15, 040/23.5#2; fact_audit.rs lines 24-34

Items: X-237

### g6-d20. Marking a page as reviewed by you

Gap, low importance, Knowledge and research

Do you want a way to mark a generated page as 'reviewed'?

The rule says a page becomes 'reviewed' only when you ratify it. No command is described, I found none in the page code, and nothing says what happens after a rebuild.

- A: Add a 'mark as reviewed' action in the app that applies to that version only
- B: Drop the 'reviewed' state and rely on the marks and the spot-check line

**Recommended: B.** Drop the 'reviewed' state. Readers rely on the mark on each statement and the spot-check line. Capability: same. Friction: down. Records that are later trusted: a 'reviewed' label could outlive the version you read. What is given up is a way to record that you read a page.

Checked: 144/13#23; searched library_topics.rs, library_page*.rs, page_run.rs, pages_cmd.rs, app/src/ency.ts

Items: Q-345

### g6-d21. Agents reading imported summary pages

Conflict, low importance, Knowledge and research

Should Delphi's agents find imported summaries themselves, or only the list of sources behind them?

Agents get only the source list, because reading a summary once took away their tools. That is no longer so: reading untrusted text now marks what they write, and sending things out asks you. Agents already receive other untrusted library text by default.

- A: Let agents find the summaries, labelled as untrusted
- B: Keep the source list only, and give a new reason: it leads agents to the originals

**Recommended: A.** Agents can find and read imported summaries, labelled untrusted, with links to the sources behind them. The instructions tell them to cite the originals, not the summary. Capability: up. Friction: down. Taint and trust: reading a summary still marks what the agent writes, and sending anything out still asks you.

Checked: 075/2.1#2, 075/4.1#3, 075/3.4#2, 144/2.6#2; tools.rs line 872; retrieval.rs held_by_default

Items: X-252

### g6-d22. Scripts in the scratch folder

Possible theater, low importance, Knowledge and research

May a Delphi agent write a throwaway script in the scratch folder when you ask for one?

The scratch folder accepts data files only. Scripts, programs and names such as Makefile or package.json are refused. A host tool would write one under its normal permissions. The rule does stop an agent leaving a file that something runs later.

- A: Allow it with the ordinary approval when it answers your request; keep refusing links and paths that lead outside the folder
- B: Keep refusing scripts

**Recommended: other.** Allow an ordinary script such as .sh or .py with the usual approval when you asked for it. Keep refusing built programs, links, paths outside the folder, and names that tools load by themselves, such as .envrc, Makefile and package.json. Capability: up. Friction: down. Unattended work: nothing left in the folder may start without its own check. The charter counts executable files as software, so the rule must name throwaway scripts as an exception, and you must approve it. The checker preferred A: The checker's option would also let in files that tools load by themselves, which skips the separate check on running.

Checked: 064/6#3; crates/delphi-core/src/pathguard.rs lines 165-190; tools.rs line 1583

Items: T-164

### g6-d25. Bringing existing research files into the library

Gap, low importance, Knowledge and research

Should we run the one-time import of your existing project research files?

The command exists and does a dry run unless told to apply. It records each file as a private source and leaves the file where it is. The rules never settled whether to run it.

- A: Do the dry run, show you the list, then apply if you agree
- B: Leave the old files as they are

**Recommended: A.** Do the dry run, show you the list, and add the files you agree to as private sources. The originals stay where they are. Capability: up. Friction: down. Taint and trust: imported files stay private and gain no trust from being imported.

Checked: 113/9#2; research_ingest.rs header; tracker/113/H3.md

Items: Q-302

### g6-d26. Live checks of connected accounts

Gap, low importance, Knowledge and research

When will you run the live checks that research workers can use your connected accounts?

The worker files are built, but nobody has checked that they reach your connected mail, chat and documents. Two more things are unknown: how Copilot handles the same settings, and whether a hook can block a worker from writing through a connector. These need your real accounts.

- A: Do the Claude Code check soon, and leave Copilot and the write-blocking check for later
- B: Do all three together
- C: Leave them all, and state that they are unproven

**Recommended: other.** In one Claude Code sitting, check that workers can read your connected accounts and that a write through a connector is blocked. Use a harmless draft to yourself for the write test. Leave Copilot for later and mark it unproven. Capability: up. Friction: same. What leaves the machine: a worker that can read your mail should not be offered as read-only until the write block is seen to work. The checker preferred A: The write check guards what leaves the machine and needs the same accounts and host, so it should not wait with Copilot.

Checked: 126/2#6, 126/11#2, 126/11#3, 126/3.5#3, 126/11#5, 126/12#4, 126/13#7; tracker/126/S4.md (state: not-built, operator-run)

Items: Q-316, Q-317, Q-318

### g6-d27. Tracking which websites keep failing

Gap, low importance, Knowledge and research

Should we still build the feature that tracks which websites often fail during research?

It is approved but not built: its planned file does not exist. Its limits of 2,000 records and 64 MiB are guesses. The weekly digest already counts failed fetches.

- A: Keep it approved but unscheduled, and mark it 'not built'
- B: Build it soon
- C: Withdraw it

**Recommended: C.** Withdraw the feature and keep the failed-fetch count in the weekly digest. If the digest shows a real problem, write a small new rule from those numbers. Capability: same. Friction: same. No listed goal is at stake. What is given up is an approved design whose limits were guesses. The checker preferred A: An approved rule that nobody plans to build invites an agent to build it and makes the rules harder to read.

Checked: 006/8.5#2, 006/8.8#6; file list of crates/delphi-engine/src; research_digest_triage.rs line 76

Items: Q-320

### g6-d28. How a validated fact is shared between installs

Gap, low importance, Knowledge and research

When a validated fact is shared with another Delphi install, should it be its own type of record?

The rules leave it open: reuse the existing 'memory' record or add a 'fact' record. The code has no 'fact' type, and sharing facts is not built.

- A: Decide when sharing facts is built, and say so
- B: Reuse the 'memory' record
- C: Add a 'fact' record

**Recommended: A.** State that sharing facts is not built and that the record type will be chosen when it is. Capability: same. Friction: same. Records that are later trusted: a shared format is hard to change, so choose it with a real use in hand.

Checked: 040/17.3#4, 040/22#17, 040/23.5#2; crates/delphi-xenia/src/layout.rs line 10

Items: Q-332

### g7-d06. Hourly limits on things you click

Possible theater, low importance, The desktop app

Which hourly limits on the app should stay?

An app key may ask for 30 things an hour, four at once. It may update once an hour, with a 10-minute wait after a failure, though another rule offers you a retry straight after one. All apps together may ask to pair six times an hour, so any local program could use that up.

- A: Keep 30 an hour and four at once; drop the update waits and the hourly pairing limit; keep 'one update at a time', 'newer only' and three pending pairings. (you can retry at once)
- B: Drop them all. (only the daemon's budgets limit spending)
- C: Keep them all. (a retry you confirm still waits)

**Recommended: A.** Keep 30 requests an hour and four at once. Drop the update waits and the hourly pairing limit, so you can retry at once. Keep one update at a time, newer releases only, and three open pairings. When a limit stops you, the app says which one and when it clears. Capability: up. Friction: down. The 30-an-hour limit still holds down token spending by a stolen key. The other limits mostly make you wait.

Checked: 120/4.2#11, 120/8#6, 120/13.1#5, 120/13.2#8, 120/14#48, 120/3#5; app_requests.rs:52; app_update.rs:36-45; crates/delphi-core/src/server.rs:67-69

Items: T-204, T-205, T-206, Q-419

### g7-d09. Copying from History

Possible theater, low importance, The desktop app

Should History offer copy, export, pin or save?

History shows your own past prompts and summaries but offers none of these. The text gives no reason.

- A: Add copy; let pin and save keep the record's private label; leave history out of bulk exports. (you can reuse your records)
- B: Add nothing. (you select text by hand)

**Recommended: A.** Add copy, pin and save to History. Pinned and saved items keep the private label, and bulk exports leave history out. Turn on save only after private entries are skipped by readers without the permission. Capability: up. Friction: down. They are your records on your machine. The label still guards later sharing.

Checked: 138b/2.2#27, 138b/5#7; no copy control in app/src/screens/History.tsx

Items: T-216

### g7-d10. Closing a mission

Possible theater, low importance, The desktop app

Should the planned rules for closing a mission be loosened before it is built?

Closing is approved but not built. As written, no agent may close a mission even when you tell it to, the daemon's current default mission cannot be closed, and closing idle missions always asks at a terminal. Closing deletes nothing and can be undone.

- A: A host session may close on your explicit words; closing the default picks the next one; the idle sweep prints its list and closes, with a preview option. (reopening and unasked closing stay with you)
- B: Build it as approved. (you type each close yourself)

**Recommended: A.** You can tell a host session to close a mission and it does. Closing the default mission moves you to the next one. The idle sweep closes and prints what it closed, with a preview option. An agent may not close a mission without your words, and reopening stays yours. Capability: up. Friction: down. Unattended work is still guarded, because only your words close a mission. Closing deletes nothing and can be undone.

Checked: 138a/15.2#2, 138a/15.2#7, 138a/15.4#3, 138a/15.5#2, 138a/15.9#5-7; no close command in crates/delphi/src/main.rs or missions.rs

Items: T-210, T-211, T-212

### g7-d11. Resuming only some tasks after a restart

Possible theater, low importance, The desktop app

After a restart, may you pick which tasks to resume?

The app resumes every task shown or none, and offers no resume above 64 tasks. No reason is given for refusing a choice.

- A: Allow any subset of the tasks shown. (you can leave out a bad one)
- B: Keep all or none. (you resume, then stop what you did not want)

**Recommended: A.** After a restart you tick the tasks to resume, with all of them ticked at first. The rest stay paused. Above 64 tasks, show them in pages instead of offering no resume. Capability: up. Friction: down. Unattended work: resuming fewer tasks is the safer choice, and the check still ties your answer to the list you saw.

Checked: 138b/17.1#8, 138b/17.1#17; crates/delphi-engine/src/app_restart.rs:22,73

Items: T-220

### g7-d12. Confirming a stop

Possible theater, low importance, The desktop app

Should stopping work ever ask for confirmation?

Stop on one task and Stop on the attached workspace act at once. 'Stop all' asks once, and so does stopping another workspace with running tasks. You chose this in early December; a later text calls Stop all a plain button.

- A: Never ask; say afterwards what was stopped. (faster; a misclick stops all work)
- B: Keep the two confirmations. (one extra click)

**Recommended: B.** Stopping one task or the workspace you are in stays instant. Stop all, and stopping another workspace with running tasks, ask once and say how many tasks will stop. Capability: same. Friction: same. This guards lost work, not trust. It costs one click on a rare act, and it is your own recent choice.

Checked: 138a/2.3#4, 138a/9#9, 138b/2.5#14, 138b/9#7, 138b/19.4#3, 151/9.2#19; app/src/screens/Work.tsx:174-196

Items: T-209, T-221, X-531

### g7-d13. Asking before opening a rejected site

Possible theater, low importance, The desktop app

Should the app ask before opening a link to a site you rejected as a source?

The app marks such links and asks once before opening them. When it cannot read the list of rejected sites, it asks about every outside link, though the text says it should only show a notice.

- A: Keep the mark, drop the question. (links open at once in your browser)
- B: Ask only for listed sites; if the list is unreadable, show the notice. (matches the text)
- C: Keep today's behaviour. (every link asks when the list is unreadable)

**Recommended: A.** Links to rejected sites open at once and keep the visible mark. When the list cannot be read, show one notice and do not ask about every link. Capability: same. Friction: down. Rejecting a source controls what Delphi reads, not what you visit. Given up: one pause before a planted link, which could carry data in its address. The mark still warns you.

Checked: 138b/14.2#6, 138b/14.3#3; app/src-tauri/src/open_gate.rs:24-95; app/src/blocked.ts

Items: T-222, X-524

### g7-d14. The half-second guard on routine clicks

Possible theater, low importance, The desktop app

Should the half-second guard apply to routine acts as well as approvals?

A button works only half a second after it is drawn, with a one-time code behind it. This covers approvals, and also new session, export, resume, pin, save and planned changes to ordinary settings. The text says it does not prove a person clicked.

- A: Keep it only for cards, decisions, rules and ratified changes. (simpler routine buttons)
- B: Keep it everywhere. (one uniform rule, already built for the routine acts)

**Recommended: B.** Keep the half-second guard on every button. Show the button as not ready during that time, so an early click is not lost without a sign. Describe it only as protection against misclicks. Capability: same. Friction: same. It stops a click from landing on the wrong item when the screen moves. Removing it from routine buttons is work for a gain you would rarely notice.

Checked: 138b/2.1#9, 138b/2.5#9, 138b/3#38, 138b/16.1#5-10, 138b/17.1#10, 138b/18.1#46, 138b/19.9#6; app/src-tauri/src/nonce.rs

Items: T-214, T-226

### g7-d15. The 20,000-character prompt limit

Possible theater, low importance, The desktop app

Should the limit on a typed prompt be raised?

The app and the daemon refuse a prompt over 20,000 characters, about 5,000 tokens. No reason is given.

- A: Raise it to what the chosen model can take, and offer to attach longer text as a file. (long briefs work)
- B: Keep it. (you split or attach long text yourself)

**Recommended: A.** You can paste a prompt as long as the chosen model can take, and the app shows its size in tokens. If it is too long, the app offers to attach it as a file and keeps your text. The daemon must use the same limit as the app. Capability: up. Friction: down. No goal is at stake. It is your own text, and token budgets still limit spending.

Checked: 138a/2.5#8, 138a/13.2#8; crates/delphi-engine/src/service.rs:4036,4911; app/src/work.ts:140

Items: T-213

### g7-d16. Piping commands into terminal chat

Possible theater, low importance, The terminal, and the frozen console

May a script change pace, solo mode or the budget through delphi chat?

When input is not a real terminal, chat refuses to raise the budget, turn solo mode off, speed up the pace or attest a claim. The text says this is not a boundary, because a script can open a fake terminal or use other commands.

- A: Allow pace, solo, settings and budget from a script; keep attesting, approvals and ratification at a terminal. (your scripts work)
- B: Keep one rule for all of them. (simple, but blocks your scripts)

**Recommended: A.** Your scripts may change pace, solo mode, settings and budget through delphi chat. Attesting, approvals and ratification stay at a terminal. Keep the check that refuses these changes from inside an agent's seat, and extend it to budget and solo mode, which it does not cover today. Capability: up. Friction: down. Solo off and a higher budget can spend other model families' tokens, so an agent should not make those changes for you. The seat check is hardening, not a wall.

Checked: 146/12.5#21, 146/12.5#27-37, 146/12.8#61; crates/delphi/src/chat.rs:871-954

Items: T-231

### g7-d20. Naming work threads after the console goes

Gap, low importance, The terminal, and the frozen console

Keep the tool that lets the orchestrator name groups of tasks?

The old console showed those names. The naming tool, its reminder in the orchestrator's prompt and its records are still live, though their design is marked as history. The app's code does not read the names.

- A: Remove them together with the console. (fewer prompt tokens)
- B: Keep them and show the names in the app. (small build; grouped work is easier to read)

**Recommended: A.** Remove the naming tool, its reminder and its records together with the old console. If the app later groups work, use the first task's title, which costs no tokens. Capability: same. Friction: same. No goal is at stake. With no reader, the names only use prompt tokens.

Checked: 005g/0#1, 005g/4#2, 005g/4#6; crates/delphi-engine/src/thread_nudge.rs, tools.rs; no thread name in app/src

Items: X-83, Q-483

### g7-d21. Unbuilt search helpers

Gap, low importance, The terminal, and the frozen console

Should 'Summarize for me' and 'more like this' move to the app or be cancelled?

Both were designed for the old console and never built there; it is frozen. The texts also disagree on whether a summary may include untrusted passages by default.

- A: Cancel both. (nothing to build)
- B: Plan them for the app, with untrusted passages left out unless you opt in for that summary. (new work, uses tokens)

**Recommended: A.** Cancel both. You ask for a summary or for similar sources in Chat. If you later miss 'more like this', plan it for the app as its own small item. Capability: same. Friction: same. Taint and trust: cancelling also ends the question of untrusted passages in summaries. Given up: a shortcut that was never built.

Checked: 043/7.2#3, 043/11.1#9, 043/3.6#2, 043/11#6, 028/4#5, 043/3.5#2; ui/src/archives.ts

Items: X-312, Q-489

### g7-d22. The app adoption forecast

Gap, low importance, The desktop app

Do you still want the January check on how many cards are answered in the app?

A forecast says the app should answer at least half of all cards by 15 January 2027. A tripwire says more app controls should not be built if the share is under a quarter. Those controls are already built, and nobody is named to read the numbers.

- A: Drop the tripwire; have the orchestrator report the numbers once on that date. (one line to you)
- B: Drop both. (nothing to track)
- C: Keep both. (new app controls wait on the numbers)

**Recommended: A.** Drop the rule that would hold back app controls. On 15 January the orchestrator gives you one line with the share of cards answered in the app. Capability: same. Friction: down. No goal is at stake. The number helps you choose when to delete the old console, and it blocks nothing.

Checked: 138a/2.7#5; DRIVE-102; app_keys.rs lists the later methods; tracker 138a/C1

Items: X-522, Q-450

### g8-d15. Six small refusals that guard little

Possible theater, low importance, Installing and updating

Should these six small refusals become defaults or warnings that your direction overrides?

Delphi refuses a chart type it judges wrong, more than 10 quotation checks in a task, installing itself from an agent's shell, 'what tools exist' questions from any role but the orchestrator, importing a plugin that has a `bin/` folder, and starting a bundle inside a project folder. The first two protect quality or volume. A host agent can do most of the others itself.

- A: Make them defaults: allow a noted chart override, make 10 a setting, allow attended self-install, answer any role, skip `bin/` with a note, warn about the project folder
- B: Keep all six

**Recommended: A.** Turn all six into defaults or warnings that your direction overrides. A chart override is noted beside the chart, and a skipped `bin/` folder is named in the import result. Capability: up. Friction: down. Imported bundles still bring no programs, and unattended agents still cannot install Delphi.

Checked: 095/8.2#2, 095/8.2#6, 116/8.2#3, 122/10.1#3, 038/11#4, 025/2.3#10, 027/2.1#2; verify_source.rs:37; self_install.rs:59; tools.rs:1150; delphi-bundle/src/import.rs:6,264; bundle_init.rs:85

Items: T-175, T-191, T-242, T-245, T-260, T-261

### g8-d20. Getting back a note marked wrong or expired

Gap, low importance, Memory, learning and records

Should there be a way to undo 'mark wrong' and to find an expired note?

A note you mark wrong is moved aside and blocked for 180 days, even from your own keep command. Expired notes are moved aside and not searched. Nothing is deleted, but no command brings either back.

- A: Add one command that lists moved-aside notes and restores one
- B: Leave it; you can teach the lesson again in your own words

**Recommended: other.** Your own keep command always works, even on a note marked wrong; the 180-day block applies to agents only. Let the existing notes list show moved-aside notes with a flag, so you can find one and keep it. Capability: up. Friction: down. The block exists to stop agents bringing a wrong note back. It has no reason to overrule you. The checker preferred B: Retyping a lesson is work Delphi creates, and today it refuses your own decision; this needs a flag, not a new command.

Checked: 116/2#7, 116/3#4, 116/5#5; crates/delphi-engine/src/provisional_notes.rs:41-57,420; crates/delphi/src/learn_keep.rs header; learn_cmd.rs:348 (verb list)

Items: Q-367, Q-370

### g8-d21. Is a separate lesson inbox still wanted?

Conflict, low importance, Memory, learning and records

Should the app still get its own inbox of lesson cards, or do its present review screens replace it?

The older design has an inbox with its own card actions, and it is not built. The app has since gained review of proposed rules, typed lessons, unteach and digest items, under different names.

- A: Drop the separate inbox and keep one list of review actions (less to build)
- B: Build it as well

**Recommended: A.** Drop the separate inbox. The app's present review screens hold every lesson action in one place; add to them if one is missing. Capability: same. Friction: down. Your approval of lessons is unchanged, and there is one place to give it.

Checked: 129/10#4, 129/7#3; tracker/129 S4 and S5 (not-built); crates/delphi/tests/app_grants.toml `review`, `private`; 138b section 2.3 C2

Items: X-69

### g8-d24. Building the search-test questions

Possible theater, low importance, Memory, learning and records

May an agent in your session build the draft set of search-test questions, and must the build ask before using a model?

Building is refused in any agent session, even when it uses no model. When it does use one, it prints the model and the token estimate, then asks. A draft counts for nothing until you accept it.

- A: Allow the no-model build in a session; keep accepting for you; add `--yes` to the model question
- B: As A, but drop the model question completely
- C: Keep both

**Recommended: A.** An agent may build the draft in your session when no model is used. Accepting it stays yours. The model question keeps its token estimate and takes `--yes` when you run it. Capability: up. Friction: down. Your acceptance protects the record, and the question still covers tokens and private text sent to a model.

Checked: 140/2.3#3, 140/5#4, 140/3#2; crates/delphi/src/main.rs:1967-1974; crates/delphi-engine/src/kb_eval.rs:638-690

Items: T-181, T-182

### g8-d26. Default opinions shown to the judge model

Conflict, low importance, Memory, learning and records

May a judge model see the starter opinions shipped with a test case when you have not written your own?

The rule says a judge sees an opinion only after you wrote it. The code also passes shipped starter opinions, labelled as a default you did not set. Changing one does not mark the case as changed since you verified it.

- A: Allow them, keep the label, and count them in the 'changed since verified' check
- B: Show only opinions you wrote

**Recommended: A.** Show starter opinions to the judge with their label. Changing one marks the case as changed since you verified it. Capability: same. Friction: down. Scores that are later trusted must show when their basis changed.

Checked: 037/12#47; dev/train/README.md:283-298; crates/delphi/src/train_truth.rs:33-44,149,894

Items: X-275

### g8-d27. How much must a judge agree with people?

Gap, low importance, Memory, learning and records

How often must a judge model agree with human scores before its verdict counts?

Two rules need a minimum agreement figure, and neither gives one. Human calibration of model scoring is not built. So no such verdict should decide anything yet.

- A: Set no number now; label every model-judged score advisory until you have scored a sample and then pick one
- B: Set 80 percent now as a starting value

**Recommended: A.** Set no number. Every model-judged score is labelled advisory until you have scored a sample and picked a figure. Capability: same. Friction: same. No model's verdict decides anything on a guessed threshold.

Checked: 031/4.5#3, 037/7#6; tracker/031/L8 (deferred); no agreement floor found in crates/delphi/src/train*.rs

Items: Q-379, Q-387

### g8-d28. Outcome label on a whole session

Conflict, low importance, Memory, learning and records

Should a finished host session carry its own label of done, partly or stopped, or only each prompt?

The session label was held for your answer, because the experiment behind it showed no effect. Per-prompt labels were approved later and are built. A later rule still speaks of the session label as if it existed.

- A: Drop the session label and keep the per-prompt one
- B: Build it for display only (about 7 hours by the tracker)

**Recommended: A.** Drop the session label and correct the later rule that mentions it. Each prompt keeps its own label. Capability: same. Friction: same. No kept goal is at stake; the experiment showed no effect.

Checked: 084/0#2, 084/1.2#2, 084/10#3, 102/0#2, 102/3.1#7, 102/10#3; tracker/084/S1; crates/delphi-engine/src/history_record.rs:254,315

Items: X-72

### g8-d31. Updates after installing from a fork

Gap, low importance, Installing and updating

After you install Delphi from a fork, where should `delphi update` get new versions?

The installer can install from a fork, with a warning. The updater has the project's own repository built in. So the next plain update would move the install back to the project's releases, without saying so.

- A: Remember the fork and refuse to switch unless you name the repository
- B: Always use the project, but say so before switching

**Recommended: B.** Record where the install came from. When the next update would move you from the fork to the project, say so in one line first, and name the command that brings the old version back. Capability: up. Friction: same. Delphi does not start trusting a fork for every later update. Given up: a fork user must name the fork each time.

Checked: 006/2.2#7, 076/3.2#5; install.sh:16,31; crates/delphi/src/selfupdate.rs:24,36,777; main.rs DELPHI_RELEASES_URL

Items: Q-498

### g8-d32. How long a shared record stays fresh

Conflict, low importance, Sharing between people and installs

After how many days should a shared memory record be shown as due for review?

The approved text says 90 days. The publish command sets 180. A record past the date ranks lower but is not removed.

- A: 90 days (as approved; more reviews)
- B: 180 days (as built; fewer reviews)

**Recommended: B.** Make 180 days the default, as built, and let the publisher set a shorter date for facts that change quickly. Capability: same. Friction: down. Shared records should not look fresh when stale; that still holds, but the warning comes later by default. It needs you to change the value you approved. The checker preferred A: The date only lowers ranking, so 90 days doubles the review work and hides good records sooner for little protection.

Checked: 012/5.1#3; crates/delphi-core/src/xenia_action.rs:111

Items: X-331

### g8-d34. Undoing a former member's 'sensitive' withdrawal

Gap, low importance, Sharing between people and installs

When someone hid a shared record as sensitive and then left, may the admins bring it back?

Only the person who hid it can undo it, and a former member's undo has no effect. Admins can cancel a member's withdrawals only while removing them; once the entry is marked removed, a second removal is refused. So the record can stay hidden for good.

- A: Let the usual number of admins cancel one named withdrawal
- B: Keep it hidden; republish the content as a new record if it is still wanted

**Recommended: B.** Keep the record hidden, and have the message say how to republish the content as a new record. Capability: same. Friction: same. What leaves the machine: something marked sensitive should stay hidden by default. Given up: the old record's endorsements do not carry over.

Checked: 011/3.4#5, 011/7.4#2, 011/8.3#2, 012/5.3#6, 012/5.3#9; crates/delphi-xenia/src/admin.rs:212-223

Items: Q-517

### g8-d36. Is `delphi sync` still wanted?

Gap, low importance, Sharing between people and installs

Should the planned `delphi sync` command for a shared team folder be dropped?

It is described but not built, though Delphi's needs report still mentions it. Shared records and bundles now carry most of what it was for. A team can also use plain git on the folder.

- A: Drop it; keep plain git, with changes to protected files waiting for your approval
- B: Keep it as a later feature

**Recommended: A.** Drop the command and remove it from the needs report. A team folder uses plain git, and changes to protected files wait for your approval. Capability: same. Friction: down. A teammate's change is input that is not yours, and it still waits for you.

Checked: 007/0#3, 007/0#4, 007/4#2, 007/4#4; docs/reference/cli.md (absent); crates/delphi/src/needs.rs:36,119

Items: Q-520

### g8-d38. Bundles that bring a local tool server

Possible theater, low importance, Sharing between people and installs

May you connect a tool server that a bundle wants to run as a program on your machine?

Delphi lists such servers but always refuses to connect them. You can add the same server to your host tool with one command. Delphi never starts one by itself.

- A: Keep refusing; use your host tool for these
- B: Allow it in attended use, showing the exact command, for your approval once

**Recommended: A.** Keep refusing, and print the ready-to-paste command that adds the server to your host tool, together with the program it would run. Capability: same. Friction: down. An imported bundle is input that is not yours, and its program could reach unattended work. Given up: Delphi's own agents cannot use that server.

Checked: 025/4.1#4, 025/10.3#4; crates/delphi/src/bundle_connect.rs:62,224

Items: T-258

### g8-d41. What shipped search data covers

Conflict, low importance, Sharing between people and installs

Should the ready-made search data in a bundle cover only its knowledge files, or its skills' reference notes too?

The later text says to build both. The code covers knowledge files only. Reference notes then have to be processed on each machine.

- A: Knowledge files only (as built)
- B: Both (the packaging and the receiving side must change together)

**Recommended: A.** Ship search data for knowledge files only, and say that reference notes are processed on each machine. Capability: same. Friction: same. No kept goal is at stake; the only cost is a little local processing after adding a bundle.

Checked: 027/5.1#2, 027/12#7, 027/10.2#10, 025/10.3#6; crates/delphi-engine/src/bundle_vectors.rs:52-55,339

Items: X-335

### g8-d42. Bundles from a marketplace

Gap, low importance, Sharing between people and installs

Should marketplace bundles support updates and large search data now?

By the rules, a bundle added from a marketplace cannot be updated by the update command. A download over 64 MB is refused, while one search-data file may be 256 MB.

- A: State both limits; you add the new version again, and large search data is rebuilt locally
- B: Build marketplace updates and raise the download limit

**Recommended: A.** State both limits. When you try to update a marketplace bundle, print the exact command that adds the new version. Capability: same. Friction: down. New outside content still comes in only by your act. Given up for now: one-command marketplace updates.

Checked: 025/10.1#9, 025/10.1#11, 027/10.2#10; crates/delphi/src/bundle_fetch.rs:33-38; delphi-bundle/src/source_check.rs:7

Items: Q-535, Q-536

### g8-d43. Naming the services a bundle needs

Gap, low importance, Sharing between people and installs

How should Delphi match a service a bundle needs, such as Slack, to one you have installed?

The rules refer to a fixed list of service names that no text defines. Installed services can have any name, or one made from the bundle's name. The 'you are missing Slack' report could then be wrong.

- A: Free names; match by exact name, and otherwise say 'unknown', never 'missing'
- B: Keep a fixed list of names and let you link each to an installed service

**Recommended: A.** Match by exact name. Otherwise say 'unknown' and show the names of the services you do have, so you can judge. Capability: up. Friction: down. No kept goal is at stake. The report stays honest at the cost of more 'unknown' answers.

Checked: 027/12#21, 027/12#23, 027/12#24, 027/12.1#4, 025/6#7; no comparison found in crates/delphi/src/doctor.rs

Items: Q-533, Q-534

### g8-d44. First start in an unknown folder

Conflict, low importance, Installing and updating

When you first start Delphi in a folder it does not know, should it offer to register that folder?

The rule says ask once, and offer the default project or this folder. The code uses the default workspace and prints a note. How a 'no' would be remembered is not defined.

- A: Keep the note, name the register command in it, and drop the question
- B: Build the question and remember the answer for that folder

**Recommended: A.** Start in the default workspace and print one line with the exact command that registers this folder. Ask nothing. Capability: same. Friction: down. No kept goal is at stake. Given up: a new user must run one command to give the folder its own project.

Checked: 059/4.2#2, 059/4.2#5; crates/delphi/src/start.rs:28,543-561; main.rs:1028

Items: X-328, Q-507

### g8-d46. Suggesting a first question to new users

Gap, low importance, Installing and updating

Should Delphi still suggest a first question about the user's own project after setup?

This was planned for the console, which is being removed. It waits for someone to time the first minute and choose the question. Neither is recorded as done.

- A: Drop it for now
- B: Move it to the app, with you choosing the question

**Recommended: B.** Show one or two suggested first questions in the app's first screen, as plain text you can edit or ignore. You choose the wording. Drop the timing condition and treat it as low priority. Capability: up. Friction: down. No kept goal is at stake as long as nothing is sent until the user presses send. It costs a small piece of app work. The checker preferred A: An empty first screen is where new users stop, and ease of use is your stated aim; the timing condition is what kept this from happening.

Checked: 054/2#3, 054/5#3; AGENTS.md (`ui/` is frozen)

Items: Q-508

## Confirm as a batch (319)

- **g2-c28.** If main gained an unrecorded edit to a spec before your merge, the merge goes through, records no approval for that file and tells you. The later approved text describes exactly this case; the stricter refusal comes from an earlier draft of the design. *The architect would differ: Do not only report the missing approval: show the unrecorded edit in the merge step and let one confirmation from you record it, the same way as a merge made on GitHub.* Evidence: 126/15#47, 126/15#50, 126/18#5, 126/18.1#6. Items: X-19.
- **g1-c06.** Cards that raise trust or create a standing permission would be answered in the app only, and terminal-only steps would be typed commands, never cards sent to the app. No production code marks a card as terminal-only today, so the two texts conflict only on paper. *The architect would differ: This is a choice: app-only leaves someone without the app unable to raise trust, so ask whether a yes in Delphi's own chat on this machine should also work, since the charter treats both only as proof of intent.* Evidence: 058/27.3#8, 058/27.2#3; approval_gate.rs:375-381; the terminal_only marker is set only in tests. Items: X-3, Q-13.
- **g1-c09.** Words typed in the app's chat box would count as your instructions, never as an answer to a card; the card's button answers it. The latest approved text accepts only the app button or a terminal yes for allowing a card. *The architect would differ: Keep the rule that typed words do not answer a card, but when someone types yes in the app with a card waiting, bring that card's button forward and say so, instead of leaving them stuck.* Evidence: 058/27.3#7, 058/27.3#5; approval_input.rs:413-414 would still admit typed words, but only tests call it that way. Items: X-101.
- **g1-c14.** An agent woken by an event would be read-only because nobody is watching, as that feature's own rule. The general table it was taken from now lets untrusted tasks write marked local files. *The architect would differ: This is a choice that limits a feature not yet built: list it with the open questions on watches, and consider letting a woken agent also write marked local notes, because read-only may leave it unable to save what it found.* Evidence: 008/2.1#5; GOVERNANCE.md 4.3; 145/2.2#5. Items: X-106.
- **g1-c18.** One decision step would decide when starting a worker needs a card, and a standing permission or trusted sender would never remove that card. The later text makes this step the only rule, and the older "always carded" wording contradicts it. *The architect would differ: Keep one decision step for when a card is needed, but move the sentence that a standing permission never removes the card to the unfinished trusted-sender design, because it decides whether that feature would save you any work.* Evidence: 058/24.20.2#2, 058/24.20.5#3, 058/24.15#40, #43, #98; crates/delphi-engine/src/plan.rs:2372. Items: X-10.
- **g2-c02.** The messenger only drafts, and the assistant only reads and drafts from what it is given or what the host's connectors return; neither sends, posts or changes a calendar. The charter and the current role files already say so, and the open question recommended it. *The architect would differ: Keep that these two roles never send, but say that when you ask for a send or a calendar change, the session you are in may do it with the host's own tools and the host's own prompt.* Evidence: 124/12#5; GOVERNANCE.md section 2 (messenger: 'never sends'); writer's reading of agents/assistant/AGENT.md. Items: X-118, Q-70.
- **g2-c18.** Requests that begin with words such as rename, remove or delete count as software work and get the spec and gate lines. A real change request should not be treated as analysis; the text already lists these words for mixed requests. *The architect would differ: Add the spec line only when the request is about software in a project that requires specs; 'remove this paragraph' or work in your other projects should not get it.* Evidence: 107/7#5, 107/11.10#11; specs/107 line 335; crates/delphi-engine/src/briefing.rs BUILD_VERBS. The current narrow list was deliberate, so test for false matches. Items: Q-81.
- **g3-c39.** A change in your files during a Council would no longer discard answers from seats that could not have made it; the whole rule would live in the Panels chapter. You approved this on 2026-12-18. *The architect would differ: Write this together with g3-d25: if you choose to keep and flag answers there, this text must not still say that the remaining cases are discarded.* Evidence: 089/18#4, 089/20#2, 089/20#7, 089/20#9; harness_run.rs line 2116; older text 128/3#5. Items: X-185.
- **g4-c13.** An unratified settings edit has no effect and raises no card; it waits for you to ratify it. The later rule says so plainly, and the ratified values stay in force meanwhile. *The architect would differ: Keep the rule, but do not leave the edit silent: the next command, the app and the health check should say 'this change is waiting for you to ratify it' and show how.* Evidence: 009/10#26, 009/5#7, 009/9#5, 010/3#2, 020/3#2. Items: X-410.
- **g4-c15.** The 500,000-token figure applies to one CLI run, and a Council follows only its own 400,000-token ceiling. That is what the code and settings do; no 2,000,000 Council figure is in the settings. *The architect would differ: This is partly a choice. A Council you asked for now stops at 400,000 tokens and decides nothing, so treat both figures like the stops on watched work: warn and finish when you are present, and stop only unattended runs or at a limit you set yourself.* Evidence: 009/7#20, 009/7B#15; crates/delphi-engine/src/engine.rs:257, 1467; docs/reference/config.md:63. Items: X-171.
- **g5-c22.** Agents may run the test commands exactly as written in AGENTS.md, including the two settings in front of cargo; nothing else may be put in front. The approved decision already makes this exception, but the skill's 'never' list and its 'done when' line leave it out. *The architect would differ: Keep the two settings allowed, but also allow a job or thread limit that you or your tool set, because 'nothing else in front' blocks a harmless way to lighten the load and your tool still judges the command.* Evidence: 135/23.7#32, 135/23.2.7#19, 135/23.2.7#33; skills/load-aware-scheduling/SKILL.md. Items: X-216.
- **g6-c14.** The rule would say there are two source lists: one says which websites Delphi may read and trust, the other how strong a website is as evidence. Both exist and do different jobs; the described command to add to the second does not exist, so it is edited in the settings file. *The architect would differ: Keep the two lists, but do not leave the second to hand editing: when you trust a website in the app or at a terminal, let the same step optionally set how strong it is as evidence.* Evidence: 040/6.1#7, 040/19.3#6, 100/3.1#3; docs/reference/config.md lines 174 and 183; main.rs validation usage. Items: Q-324.
- **g6-c17.** The rule would say that an unknown licence alone gives a warning, but long passages of text kept for reading only are refused wherever they would leave the machine. The later rule limits text at every exit, and 'never refused for licence' predates it. *The architect would differ: This depends on your answer about copying and printing: define 'leave the machine' as sent, bundled or published, so that local copying, printing and writing a file give only a notice.* Evidence: 055/3.3#7, 055/7#6, 055/11.1#3, 142/2.5#7, 142/5#10; docs/reference/config.md line 189. Items: X-58.
- **g8-c34.** The rule would say that the app may start an update with your consent and the installer may finish one, but only an update you type yourself approves files; the limits on plain self-install do not cover its commit mode. The approved amendment says ratification runs only in an update you type. *The architect would differ: An update started in the app would leave files waiting in another place; when the app has your permission to ratify, show that approval as one action right after the update.* Evidence: 006/3.7#5, 006 A7.5#45, A7.6#4, A7.11#29, 122/10.1#3; app_grants.toml `update`. Items: X-321, X-322, Q-497.
- **g8-c50.** Adding a second bundle with the same skill or agent name would fail unless it declares that it replaces the first; order applies only then. For skills, your team's file wins and the overlap is printed. The code refuses such bundles, team skills already win, and clashes with other team files are not checked. *The architect would differ: You cannot fix a name clash between two publishers' bundles yourself; let you choose at add time which one wins, and record the choice.* Evidence: 024/7.1#2, 024/5.2#4, 024/5.2#6, 024/8#6, 024/10.1#8; crates/delphi/src/bundle_add.rs:348-355; bundle_load.rs:84-112. Items: X-93, Q-530.
- **g1-c30.** After a wrong authenticator code, that emailed card could no longer be answered by reply; you would answer it in the app or at the terminal, or it times out as denied, and the reply would say so. One guess per card is the approved rule, and the code already works this way. *The architect would differ: One mistyped code away from your desk can turn into a timed-out denial, so consider sending the card once more with a new identity after a wrong code, with total wrong guesses still limited.* Evidence: 014/7.1#6; crates/delphi/src/relay/mod.rs:673-687. Items: Q-17.
- **g2-c05.** Only the orchestrator starts other roles, and solo mode means no dispatches and no requests for help while it is on; the librarian's helpers are decided when that role is built. It keeps both rules without assuming that specialists can start each other. *The architect would differ: Say that this limits agents, not you: a role you name yourself still starts, also while solo mode is on.* Evidence: 041/6#4, 063/3.3#4, 013/2#9. Items: X-122.
- **g2-c09.** Adding a bundle that would take one role past 24 skills is refused, naming the bundle and the count. The same text already refuses an add that passes the guidance limit, and says conflicts are refused at add. *The architect would differ: This is a choice: rather than refuse the whole bundle, add it with a warning, leave the skills past 24 off the role's standing list, and let the role find them by search.* Evidence: 041/5.2#2, 041/5.3#2, 041/6#10. Items: Q-66.
- **g2-c41.** The inbox returns only unread messages, and its undefined 'since' option is dropped; you read old messages with the messages command. No text says what 'since' takes, and the built store has no such option. *The architect would differ: Dropping 'since' is fine, but let a session read its own already-read messages again while they are kept, because a compacted session may have lost them.* Evidence: 001/6H.3#16, 001/6H.3#17, 001/6H.6#37; store.rs inbox. Items: Q-97.
- **g3-c11.** The outcome of an agenda you ran yourself would be described as a file under missions/agendas/ that you open, not something shown at the next review. The code writes it there and says nothing lists it for review. *The architect would differ: Having to know a folder and open a file is harder to use: keep the file, but also show finished agendas as one line in the app or the session brief.* Evidence: mcp_host.rs lines 2354-2370 and test at 4338; 072/8.3#4. Items: X-384.
- **g3-c14.** The console-only controls would be given their current homes: the app for resuming a handoff and cancelling, a command for turning host access on or off, and `delphi council watch` for following progress. All three exist; one gap stays to be written down: a handoff without its host envelope can be resumed only in the old console. *The architect would differ: Do not only write the gap down: let the app resume a handoff that has no host envelope before the old console is deleted, or you lose that ability.* Evidence: app_keys.rs line 207; app/src/screens/Handoff.tsx; app/src/sessions.ts line 99; main.rs lines 196 and 1273. Items: Q-122.
- **g3-c21.** No host would have a worker file for the writer role, so there would be 11 workers and not 12; the writer works in the main session. A later approved rule requires this where a host cannot limit the writer's tools, and the code does it; the published README still says twelve. *The architect would differ: Record this as today's state and not a lasting rule: once Copilot has its own worker files (g3-d02), recheck whether Claude Code can have a writer worker again.* Evidence: 107/12.3#8 to #12; mcp_hosts.rs lines 397-406 and 840; ecosystem/README.md line 29. Items: X-26, X-162.
- **g3-c33.** A seat would count toward the number of model families only if it was heard in both rounds; a first-round-only seat is listed but not counted. The acceptance check says so; the Panel code looks only at round one and needs checking against it. *The architect would differ: This is a real choice: a seat heard only in the first round still gave an independent opinion, and the second round is skipped when the token ceiling is reached, so I would count its family and label it "round 1 only".* Evidence: 131/3.4#6, 131/9#10; council.rs panel_diversity; host_rpc.rs lines 1211-1233. Items: Q-220.
- **g4-c16.** Creating a meeting with no invitees counts as a draft and asks once each time; adding invitees makes it a full outside action with the strictest card. Calendar holds are already treated this way. *The architect would differ: This is a choice. A meeting with no invitees reaches nobody else, so let you allow such drafts for the session instead of asking each time, and keep the strictest card once invitees are added.* Evidence: 010/7.5#3, 010/6#4, 010/6#5, 010/6#6. Items: Q-191.
- **g5-c19.** Only you remove the 'needs human review' label; otherwise it stays until the pull request closes. Agents may not remove such labels, and no text says who does. *The architect would differ: This is a choice: let an agent also remove the label when you say so in chat and name the pull request, so you need not open GitHub; it never does so on its own, and protected files still need your terminal.* Evidence: 094/3.4#4, 094/3.8#2; crates/delphi/src/merge/check.rs:11. Items: Q-270.
- **g5-c24.** The finish command would follow what was built: an interrupted run frees its place at the next read, it waits for a quieter machine only up to its set limit, the cargo that launched it is not counted, and a check fails if its process cannot be recorded. The coordinating session settled these four points on 2026-12-19 and noted that you may override them. *The architect would differ: Accept the first three points, but do not fail a check because its process could not be recorded: let the check finish, report its true result and warn that the build was not counted, since the count is only advisory.* Evidence: missions/2026-10-23-foundational-design/tracker/135/A9-L2.md ('Needs an erratum'); 135/23.2.5#14, 135/23.2.5#7, 135/23.7#35, 135/23.2.3#51. Items: X-218, X-219, X-220, Q-293.
- **g5-c29.** One form of slice id is valid everywhere: letters, digits, dots and hyphens, up to 32 characters. Today some ids can be claimed but not tracked, and others tracked but not claimed. *The architect would differ: Use the one form for new ids, but keep accepting existing ids that contain an underscore or a section sign, which the claim code allows today, so that no current work becomes impossible to claim or finish.* Evidence: 135/4.1#4, 135/14.10#4; crates/delphi/src/slice_claims.rs:180-181. Items: X-213.
- **g6-c24.** The rule would say that a page containing something the parser cannot read, such as raw HTML, fails. The code treats it as a hard failure, since no mark can be attached to it. *The architect would differ: This is a choice, because one unreadable block costs a whole page: remove the block, say on the page that it was removed, and publish the rest; fail only if the opening or most of the page is lost.* Evidence: 144/2.2#10, 144/5#51, 144/13#7; library_page_validate.rs hard_lines. Items: Q-344.
- **g6-c26.** The rule would say that a research sub-question counts as answered only when two independent sources support it, even if one is a primary source. The code does this, and it fits the stricter rule for a single primary source. *The architect would differ: This is a choice, because it is stricter than the rule for validating a fact: let one primary source answer a sub-question when it is a fixed document or an official record, and ask for two sources otherwise.* Evidence: 114/11#2, 114/4#4, 040/24#6; research_method.rs lines 372-380. Items: Q-297.
- **g7-c07.** Starting an optimistic build and putting a role in or out of quarantine stay at a terminal and leave the app's plan. A later approved text took quarantine out of the app, both checklist rows are closed at a terminal, and neither method is built; this also settles why only lifting it was refused. *The architect would differ: This is really a choice, because it makes the app less capable just as it becomes the main interface: let the app put a role in quarantine and lift it, with the review permission and one confirm, and keep only starting an optimistic build at a terminal.* Evidence: 151/11.3#2, 146/13.1#3, ledger rows 7 and 11; against 138b/2.2#50. Items: T-219, Q-451.
- **g8-c11.** The rule would keep the typed yes for accepting an agent's proposal, described as a limit on agents that have only Delphi's tools and a confirmation for everyone else. The charter forbids calling it a defence against a process with your own reach. *The architect would differ: Keep one confirmation, but let it be a click in the app or a yes at the terminal, to match the rule that the app may accept proposals; a typed yes should not be the only form.* Evidence: 031/7.1#43, 031/7.1#61; GOVERNANCE.md 5.13. Items: T-178.
- **g8-c19.** The before-and-after search check would be described as advice: the finisher reports it and prints no body without it, a session may waive it with a reason, and no merge is blocked. You decided on 2026-11-25 that it is advisory. *The architect would differ: You decided this check is advisory, so holding back the pull request text without it is still a gate; print the text anyway, with a line saying 'search check not run'.* Evidence: 140/2.4#4, 140/2.4#6, 140/3#4, 140/6.1#5; crates/delphi/src/finisher.rs:230-252. Items: T-186, X-497.
- **g8-c24.** The 'wait for the real-documents report' condition on creating documents would be removed, and the reading claims would stay marked as not yet measured on real documents. Session memory records that you waived it on 2026-10-25 and the writers are built; I found no waiver in the repository, so please confirm it. *The architect would differ: This is a choice, because no waiver is recorded in the repository; ask the operator to say whether the condition is waived, and record their words.* Evidence: 095/10~Decisions-ratified-bef#6, 095/9#11; memory file project-docs-and-dataviz-014.md:15; crates/delphi-docs/src. Items: X-499.
- **g8-c52.** Connecting a bundle's outside service would be removed from the console screen's list of actions and stay a command. The build refuses that action there, and the console is frozen. *The architect would differ: Removing it from the old console is fine, but 'stay a command' conflicts with letting you approve a connection in the app; say command or paired app, following the decision on trust approvals (g8-d06).* Evidence: 026/7.1#2, 026/11.2#3; AGENTS.md. Items: X-573.
- **g1-c10.** Before an authorized run's temporary home is removed, its log of each use (both command forms and the purpose) would be copied to a lasting log in your home. The charter requires the run's output and log to be kept, but the log is thrown away today. Evidence: GOVERNANCE.md 5.12; 092/2#6, 092/6#15; crates/delphi/src/run_granted.rs:15. Items: X-7.
- **g2-c29.** Approval records are written by the Delphi merge command and, for the files a release ships, by the update or installer you run; the undefined 'approve step' is removed. The latest approved text names only these writers, and no command for an 'approve step' is defined. Evidence: 126/18#5, 126/18#6, 126/15#35, 126/17#7. Items: X-141, Q-112.
- **g2-c30.** If writing an approval record is interrupted, the next run finishes it without asking again when the landed change matches what you approved; it asks for a new approval only when it does not match. The later text finishes a verified record, and the earlier one covers changes that cannot be proved; the two fit together. Evidence: 126/15#49, 126/18#5. Items: X-143.
- **g3-c01.** The rule would say that private entries may enter the prompts of every configured model family by default, with a setting to deny it. You decided this on 2026-11-25 ("set to all by default with a deny option"), after the older text that kept them from other families. Evidence: 141/2.4#16, 141/8#3; config.rs line 1568; older text 098/14#27, 098/7.2#8. Items: X-152.
- **g5-c01.** A spec is optional for work in outside projects during a session in your own tool, unless you opted that project in; the exact charter sentence decides, and the brief and status messages must be changed to match. The new charter sentence is already on main, but the two messages still state the old rule without exception. Evidence: GOVERNANCE.md 1.3 (commit ffb1cff80); 070/10#25, 070/10#35, 070/10#40; crates/delphi-engine/src/host_hooks.rs:43 and :448; mcp_project.rs:414. Not checked: that this workspace's ratified copy equals the file on main. Items: X-45, X-194, T-113.
- **g5-c04.** The charter, the spec template and the spec-writing skill would state the current review rule for new specs: a review by another model family or a full Council, a Panel or waiver only by your words. You approved this rule on 2026-12-11, but these three texts still describe the older one; the charter part needs your ratification. Evidence: 153/1#3, 153/1#5, 153/3.4#3, 134/2.1#3, 133/2.3#7; GOVERNANCE.md 1.3; skills/spec-authoring/SKILL.md:55. Items: X-46.
- **g5-c09.** The branch review tool applies the same secret-file list and secret redaction as the question tool, and gives the reviewer the same ratified rules, before anything is sent to another model family. The question tool filters its diffs, while the branch review tool passes its diff and file copy on with no such filter in the code I read. Evidence: 135/21#20, 135/21#68; crates/delphi-engine/src/service.rs:2569-2570 (filtered) against :2676-2693 (raw diff and copy); no use of the secret list or redactor in review_job.rs. Not checked: any redaction later, at launch. This, the Q-265 gap and the X-45 lag are also stored as one unvalidated Delphi finding, missions/host-06660b3d56d2465f/findings/ in the Delphi workspace. Items: Q-256.
- **g5-c18.** A combined pull request is refused if its branch contains newer commits from main than the starting point it declares. The code compares only the final files, so such a branch, if made by hand, could silently undo work merged in between. Evidence: 094/13.14#2, 094/20.2#5, 094/13.3#7; crates/delphi/src/merge/rollup_pr.rs recognise(), lines 105-160 (found by reading, not reproduced). Items: Q-265.
- **g6-c09.** The rule would say that one primary source is enough only for a fixed document or version, or an official record; anything that can change needs two independent sources or your approval. The review that added this limit was marked blocking, and the code enforces it. Evidence: 040/6.1#3, 040/7.2#4, 040/24#6; fact_check.rs lines 11, 455-467 and 589-606. Items: X-56.
- **g6-c19.** The rule would allow private research on a topic page, with the page marked private and stopped at every exit. You allowed this on 2026-11-25, the last part of the label work is built, and pages are now built that way. Evidence: 139/1.1#2, 141/2.6#4, 141/2.6#6, 141/2.6#7, 144/13#10, 144/13#36; library_topics.rs line 70; library_page_check.rs lines 560-592; tracker/141/F.md exists. Items: X-63.
- **g6-c20.** The rule would say that private, internal and personal items may go to every model you have configured, other companies' models included, unless you change the setting. You chose 'all' as the default on every install, and it covers labelled items. Evidence: 142/1#7, 141/2.4#16, 121/16#5, 055/10.1#3, 098/7.2#2; docs/reference/config.md line 195. Items: X-59, Q-319.
- **g7-c01.** An app key holding the ratify permission may change settings and governed files; merging, releasing, specs, pairing, permissions and gate-path merges stay out. The charter and the built permission already say so, and you approved it on 2026-12-13. Evidence: GOVERNANCE.md 5.7; app_grants.toml `ratify`; 138b/19.9#3-7; against 120/5#10. Items: X-74.
- **g8-c05.** The rule would say that lessons from an isolated workspace are never listed, offered or promoted anywhere else. The isolation rule already says nothing is promoted out; the later commands only forgot to repeat it, and no matching code was found. Evidence: 004/5.4#6, 004/6#15, 006/7.2#4, 006/7.2#8; a search for `isolated` in crates/ shows no workspace setting. Items: Q-364.
- **g8-c39.** The rule would say that once a key is declared stolen, nothing it signed counts, including its disputes and withdrawn endorsements. That is the stated intent, and the code already does it. Evidence: 011/8.2#2, 011/10#19, 011/3.4#5; crates/delphi-xenia/src/tier.rs:14-16,343. Items: X-89.
- **g1-c01.** The fixed reminder would say that a tool's own sandbox covers its shell only, and that its file tools stay under Delphi's approval cards. The reminder must be true for every seat, and the sandboxes of Claude Code and agy cover only the shell. Evidence: 137/6#5, 085/3.2#4, 085/3.3#5; crates/delphi-adapter/src/ipr.rs:18. Items: X-1.
- **g1-c03.** A Claude Code seat whose sandbox cannot start would be a failed launch that names the cause and the setting that turns the sandbox off; "still runs" would cover only tools with no sandbox or an unproven one. Claude Code is started with the option that refuses to run unsandboxed. Evidence: 137/4.3#5, 137/6#5. Items: X-96.
- **g1-c04.** Usage totals would leave out calls with an unknown price and show how many were left out; until that is built, the chapter keeps the known-defect note. The rule already says unknown is never zero, but the totals still add zero and have no field for it. Evidence: 093/5#3, 093/9#11; crates/delphi-core/src/ledger.rs:98-107. Items: X-98.
- **g1-c05.** The list of ways to answer a card would include the relay, which can never allow a card that raises trust, creates or uses a standing permission, or belongs to a terminal-only step. The charter allows relay answers, and the code already applies these exclusions. Evidence: GOVERNANCE.md 5.10; 014/3#3-5, 058/27.3#3, 058/27.3#8; crates/delphi-engine/src/service.rs:6250-6258; approval_gate.rs:378-381. Items: X-4, Q-14.
- **g1-c07.** Changes to the charter and review rules would be Red and answered by ratifying them, at the terminal or in the app with the ratify permission, and would be removed from the relay table. They are not approval cards today, and the charter now describes both ways to ratify. Evidence: GOVERNANCE.md 5.7; 014/10#3, 008/4#6, 014/3#4. Items: X-100.
- **g1-c08.** Rules and relay messages would say that a merge card is answered in the app or at a terminal on this machine, and that other Red cards can also be approved by reply with an authenticator code. Later text and the charter accept the app, and replies with a code were approved. Evidence: GOVERNANCE.md 5.4, 5.10; 058/27.3#27, 014/7.1#2, 014/10#3, 014/8.1#6; service.rs:6217-6222 still says "only at the console". Items: X-102, X-342.
- **g1-c11.** The "not ratified" notes on the wording for symbolic file paths in authorized commands would be removed. You ratified the step that depends on this wording on 2026-11-09, and the code uses it. Evidence: 092/6#7, 092/10#3, 092/3#4-7, 092/6#16. Items: X-103.
- **g1-c12.** The charter would say that the launcher makes the fresh home for an authorized run and copies in the release files and a reduced configuration without credentials; you would ratify this wording separately. The charter says the daemon makes an empty home with no configuration, which is not what was built and approved. Evidence: GOVERNANCE.md 5.12; 092/6#15; crates/delphi/src/run_granted.rs:117-124. Items: X-104.
- **g1-c15.** A worker's result that rests on untrusted text would enter your chat turn as labelled text after the turn's trust is lowered; other trusted planning steps would still never receive it. The later approved text says so, and the code does it. Evidence: 020/11#34-35, 058/24.19.9#3, 145/11#2, 058/24.18#13; planner_inputs.rs header; tracker 058/E6-S1.md. Items: X-109, X-346.
- **g1-c19.** A trusted sender would be suspended only when an item looks hostile or asks for authority; an unclear item would just stay at its lower trust level. The suspension is described as a sign of compromise, and an unclear message is not one. Evidence: 058/24.15#72, #87, #88 (not built). Items: X-113.
- **g1-c24.** The design that hid confidential material from agents until you granted access would be withdrawn. You decided this on 2026-11-25, but the amendment that carries it out was never written. Evidence: 141/8#9, 141/1.1#5, 141/2.6#6, 121/6#2-8. Items: X-13.
- **g1-c26.** Delphi's own agents could search all text kept in the library, including sources kept under the older private-text setting; the text still could not leave the machine beyond short quotes. You later said models should have access to the whole knowledge base, and the newer local-text setting already works this way. Evidence: 141/1#7, 142/2.5#4, 121/11#11, 119/3. Items: X-115.
- **g1-c28.** The rules for the private-read mark would be recorded as in force, not as a draft, when you approve this chapter. They record your decisions and are built, but the document was never marked approved. Evidence: 103/0#2, 103/7.1#3-9; crates/delphi-engine/src/private_read.rs. Items: X-354.
- **g1-c31.** When the relay holds cards back because of its limits, it would send you one notice that cards are waiting. Today it only writes a log line, so a card can time out as denied without you knowing. Evidence: 014/4#7; crates/delphi/src/relay/mod.rs:303-310. Items: Q-18.
- **g2-c01.** The administrator looks after the workspace only: it does not sequence work, break down tasks, vote in a Council or break ties. The open question recommended dropping the duty, and the later role file already has. Evidence: 124/12#4; agents/administrator/AGENT.md section 2 item 4 and authorized_skills. Your own answer to the question was not found in the sources. Items: X-14, Q-69.
- **g2-c03.** Shipped reference files carry the ordinary 'made inside Delphi' trust label; the special 'curated' labels are dropped. The charter fixes six trust labels, the code accepts only those, and all seven reference files already use the ordinary one. Evidence: 063/1#6, 067/4#2; crates/delphi-engine/src/frontmatter.rs SOURCE_TYPES; context/reference/**; GOVERNANCE.md 4.3. Items: X-116.
- **g2-c06.** There are thirteen canonical roles, listed in one place; the charter's role table gains the missing ones in a separate change you make. The code holds thirteen, while older texts and the charter's table still list nine agent roles. Evidence: 067/1#3, 067/1#7, 067/1#11, 107/11.10#12; lint.rs asserts 13 role files; GOVERNANCE.md section 2 table lacks validator, advocate, administrator and assistant. Items: X-355, X-362.
- **g2-c07.** The check that keeps sovereign commands out of an agent seat is described as a boundary for seats that have only Delphi's tools, and otherwise as a confirmation that catches mistakes; the word 'strictly' goes. The source itself and the charter's host-parity rule already say this. Evidence: 069/2#3, 069/4.3#4; GOVERNANCE.md 5.13. Items: T-31.
- **g2-c10.** When you run delphi update, an unchanged built-in theme is updated with it; only a theme you customised waits for your approval. The charter now says that running the update is your approval of the files it ships. Evidence: 001/6.4#2, 001/6G.1#13; GOVERNANCE.md 5.7. Items: X-17.
- **g2-c11.** When an inquiry also asks for a change, it stays an inquiry at the middle level with the inquiry roles, and it also carries the spec rule, the gate lines and both sets of done items for the change. The later rule says a given inquiry never drops a gate; the 'no spec needed' text was written for a pure inquiry. Evidence: 107/11.2#13, 107/11.2#33, 107/11.2#38, 107/11.2#43. The answer about which role leads depends on the decision about named roles. Items: X-129, Q-78.
- **g2-c12.** An inquiry's result needs an objection and a checked source only when it is marked complete. The text wants an unfinished run to say so, but the format would reject that honest answer. Evidence: 107/11.6#62, 107/11.6#60, 107/11.4#3 (schema minimums). Items: X-131.
- **g2-c14.** The 'No Spec, No Build' line in a briefing also mentions the exemption for small bounded changes. The merge command still applies that exemption, so the line should not say otherwise. Evidence: 003/3.1#7, 003/3.1#8, 107/2#8; crates/delphi/src/merge/check.rs lines 79 and 120; GOVERNANCE.md 1.3 ('non-trivial'). Items: X-133.
- **g2-c15.** A handoff uses the current field names, and work that fails on one model family never moves automatically to another family through it. The live format says so, and the older example contradicts it. Evidence: 001/4#3; schemas/handoff-envelope.schema.json model_family, avoid_families. Items: X-134.
- **g2-c19.** Fixed strings that cite old spec sections cite the new rule ids instead, changed in the same release that replaces the old specs. Otherwise role files and tool answers would point at files that no longer exist. Evidence: 124/20.7#5, 107/11.2#39, 087/14.7#2; agents/architect/AGENT.md line 48. Watch the size limit of role files. Items: Q-79, Q-71, Q-95.
- **g2-c31.** When a spec has an unapproved edit, compiling uses its last approved text; with no approved text, it compiles the draft and labels it untrusted. Each text covers one of the two cases. Evidence: 126/17.1#3, 126/17#13, 126/15#53. Items: X-379.
- **g2-c36.** The strategist's limit to three mission folders binds seats Delphi runs; in a host session you attend, the host's own permissions decide. The charter keeps limits on Delphi's own tools and does not add stricter ones to the host. Evidence: 124/16.2#3, 124/16#4; GOVERNANCE.md 5.13; agents/strategist/AGENT.md write scope. The strategist's host worker still has no edit tool. Items: T-36.
- **g2-c43.** A message whose text was altered is never delivered; it is recorded once, the refusal line shows at each inbox check until the message expires, and clearing it stops the line. The first parts are what the code does; the last gives the clear command an effect. Evidence: 001/6H.3#18, 001/6H.4#25; store.rs inbox. The code does not yet stop the line after clearing. Items: Q-102.
- **g2-c48.** In Delphi's own task flow, the approved-spec check does not apply to documents and other non-software work. An approved spec already says such work needs no spec, only a prompt-log entry. Evidence: 003/3#6; specs/070 section 2, table and item 3. Items: Q-86.
- **g3-c02.** The merge check would be described as accepting a pull request that only adds a spec with its own approval, and an edit to roles or skills that names an approved spec. You decided this on 2026-11-10, and one leftover test sentence still says the opposite. Evidence: 098/10#9, 098/10#10, 098/12#18, 098/14#11 against 098/16#12; merge/check.rs lines 102-142. Items: X-144.
- **g3-c03.** The rule would say that a host never merges on its own, but may run Delphi's merge command for a named pull request when your own message says so. The repository's current agent rules, which came later, already allow exactly this. Evidence: AGENTS.md, section on agents never merging on their own; 098/10#5. Items: X-146.
- **g3-c04.** A spec may be drafted anywhere, and what is required is a red-team read by another model family before approval. That is the current rule in AGENTS.md; the older text requires drafting and review inside Delphi, although Panels run in the host. Evidence: AGENTS.md, required reviews; 098/3.1#4, 098/3.1#8, 098/10#4. Items: X-145.
- **g3-c05.** The rule would say hooks never block, with two named exceptions: a page on a site you rejected, and a builder that stops with its work unfinished; the site block holds even with hooks switched off. Both exceptions are in the code by design, and the site block was approved on 2026-12-06. Evidence: 105/1.1#3, 105/2#3; 098/20.11#17 to #20; hook_cmd.rs lines 35-39. Items: X-28, X-159.
- **g3-c06.** Delphi's MCP server would be described as opening no network and writing only a short list of its own files: the adopted-role marker, imported agendas, session messages and a spec read counter. The code names these writes, while the rule still says it writes nothing. Evidence: mcp_host.rs header; mcp_project.rs lines 6 and 429; 062/2#3, 062/14#2, 098/12#10. Items: X-148.
- **g3-c07.** The host connection would be allowed exactly the registered list of host methods, checked by a test, and not five named ones. Later approved features need more, and the code holds a fixed list of 35. Evidence: crates/delphi-core/src/server.rs line 50; 062/3.2#4. Items: X-149.
- **g3-c08.** Delphi's own research may fetch trusted sites and also any address its search returned in the same run, but not links found inside pages. You decided this on 2026-11-10 ("7a yes, 7b off"). Evidence: 098/14#24, 098/12#19 against 098/12#11. Items: X-150.
- **g3-c17.** Removal would be written as a table: nothing kept, unregister; something kept and a safe unregister, unregister; something kept and a destructive one, disable or leave it and print the command. Your approved text already says a destructive command never runs while files are kept. Evidence: 074/14#3 (V7), 074/3#14, 074/14#71 to #73. Items: X-24.
- **g3-c20.** Leaving web search off the Antigravity assistant would be described as lowering the risk of private text leaving, not preventing it. The same agent can reach every other tool server you have connected. Evidence: 147/2.4#15, 147/2.4#17, 147/3#8. Items: T-75.
- **g3-c30.** A serious but non-blocking finding (P1) would be shown in the dissent section and would not by itself send the Council's decision to you. The detailed rule and the code agree; only an old diagram differs. Evidence: 003/4.1#11, 003/4#3; council.rs lines 874-915. Items: X-187.
- **g3-c31.** An unreadable second-round answer would escalate only when it is the red team's, and a red team that disagrees without listing a serious finding would also escalate. This is what the code does; another seat's unreadable answer goes to the dissent section instead. Evidence: council.rs lines 874-915 and tests at 2456-2461; 099/1#2. The dissent line for other seats is the writer's reading. Items: X-188.
- **g3-c32.** The dollar ceiling on a Council would apply only when you set one, with no default. Your standing rule is limits in tokens or counts, never dollars, and the token ceiling already covers it. Evidence: 123/1#7, 123/4#3, 123/16#6; config.example.toml line 144; boot.rs lines 65 and 996. Items: X-189, T-108.
- **g3-c37.** The time during which a Copilot launch can still be charged would come from that seat's own time limit, not a fixed 600 seconds. A seat may now run longer than 600 seconds, and a fixed number could let a live charge drop out of the count. Evidence: 104/14#2, 104/14#56, 104/14#57, 089/19#15, 089/19#16; the cap was not found in the code. Items: X-190.
- **g3-c43.** An agent would trace what Council seats, other-family seats and app chat can write, before the chapter states it as fact. Council seats are now held to eight reading tools in code, but I did not trace native tools in other families' seats or app chat. Evidence: 098/23.1#3, #4, #7; engine.rs lines 3326 and 3451; tools.rs line 575. Items: Q-133.
- **g4-c01.** A subscription CLI has Delphi's tools when its tool link is on, and it may write only with an approval link or a gate proven for the installed version. The code and the later tool-link rules replaced the older 'text only, Claude only' wording; the Copilot case is decided separately. Evidence: 002/4.1#16, 002/4.1#26, 002/5#5, 020/8.7#4; crates/delphi-engine/src/engine.rs mutating_harnesses; route.rs:336. Items: X-31, X-32.
- **g4-c02.** When a model runs out, the replacement follows the later ladder (same model elsewhere, then the closest capable model, own maker first), across the allowed accounts; a call in progress never changes maker, but a new assignment may. The later decision and the router code both do this, and the older order was never compatible with it. Evidence: 035/3#4, 035/3#10, 002/3.1#6, 002/4.1#25, 009/5#4, 009/5#5; crates/delphi-engine/src/route.rs:463-487. Items: X-37, X-401, X-402.
- **g4-c03.** A Council seat may be given only Delphi's eight reading tools, and never tools that write or start work. The later approved rule and the code offer exactly this reading set, so 'no tools at all' is out of date. Evidence: 131/3.5#2, 009/7#14, 020/6#3, 020/8.4#3; crates/delphi-engine/src/tools.rs:575; council.rs:2797. Items: X-35.
- **g4-c04.** Old spending figures are shown with their age and marked stale, one bad or empty row never blanks the other figures, and the sum of the readable rows is a separate labelled figure. The limit rules need these figures, and hiding them would contradict those rules. Evidence: 149/10.2#3, 149/10.2#4, 149/10.5#4, 149/10.5#6, 149/10.5#18, 149/10.9#5, 149/10.9#13, 149/10.9#23, 149/10.9#25. Items: X-33, X-34, X-166.
- **g4-c05.** A fresh 'limit reached' reading rests that account until it resets only when the setting is 'avoid'; a stale reading is ignored; allowed paid overage prevents the rest, but Delphi never buys or switches it on; a seat with no alternative is still offered with a note. The settings reference states this behaviour and reconciles the conflicting texts. Evidence: 149/5#4, 149/5#5, 149/5#6, 149/7#11, 149/9#3, 149/4#10; docs/reference/config.md:126; crates/delphi-engine/src/quota.rs exhaustion and fresh; carrier_plan.rs:174-199. Items: X-168, X-405, Q-184.
- **g4-c09.** Your spending limits are ordinary live settings: you, or the orchestrator quoting your words, may write them without a ratify step. The approved text already says this, limits only inform, and the spending table is not in the ratified list. Evidence: 149/10.5#22, 149/10.5#15; crates/delphi-core/src/lock.rs:44. Items: Q-182.
- **g4-c12.** A Claude builder keeps its own shell, answered through Delphi's approvals, and Delphi's own shell tool is offered to a Gemini-CLI builder instead. A later correction in the same text says so, and the code judges Claude's shell requests. Evidence: 061/7#2, 020/2#9; crates/delphi-engine/src/harness_run.rs harness_decide, 'Bash' arm. Items: X-173.
- **g4-c17.** Kimi and Microsoft's MAI models count as model families of their own. The shipped family table does this and records your aim of 2026-11-20. Evidence: 132/5.1#2, 132/14#6; crates/delphi-engine/src/model_families.toml:78-82; model_capabilities.toml:19; setup.rs:411. Items: X-40.
- **g4-c21.** For Copilot, the temporary-folder switch is not counted as protection, and the read watchdog is described as detection after the fact; the deny rules do the blocking. The switch failed in a live test, the deny rules passed one, and the watchdog sees a read only once it happened. Evidence: 132/17.1#6, 132/17.2#3, 132/17.2#5; tracker 132/C10 (live re-probe 2026-11-21). Items: T-99, T-100.
- **g4-c24.** Page building through your subscription runs only when you start it, by default; the other background jobs stay automatic. A later spec and the settings reference already say this. Evidence: 143/2.8#13, 143/2.8#14; docs/reference/config.md:100. Items: X-42.
- **g4-c25.** For single background questions, Codex is never used, and Copilot is used only after its own test, with the token and setup command given in the settings reference. Codex cannot switch off all its tools or sign in by token alone, and the code refuses it by design. Evidence: 143/2.1#7, 143/5#11, 143/2.2#3, 143/10#13; crates/delphi-engine/src/harness_single.rs:684-685, 1423-1437; docs/reference/config.md:48-49. Items: X-179, Q-214.
- **g4-c26.** Single background questions run with tools off and an empty home, but without an operating-system sandbox, and this is stated as a limit. The spec allowed this outcome, and the code records that no fitting sandbox exists. Evidence: 143/2.2#13, 143/3#3; crates/delphi-engine/src/harness_single.rs:21, 806. Items: X-180.
- **g4-c31.** The app may start a workspace, stop work, answer cards and send messages, each under its own permission. Later approved and built work gave the app these powers, so 'the app only reads' is out of date. Evidence: 136/3.7#2, 136/3.8#2, 130/1.1#2, 136/13.1#7; spawn_sites.toml (five app start points); app_grants.toml; tracker 138a/A1, C1, D3, D4, W1. Items: X-73.
- **g4-c33.** A program that starts the daemon gets its access token by presenting a one-use secret from a private file; the token itself is never in a file. The later, built design replaced the older direct pipe. Evidence: 005/2.1#10, 136/3.1#2; crates/delphi-core/src/spawn.rs:4-7, 282-303; server.rs:763-770. Items: X-282.
- **g4-c35.** After an update, a client may replace an older daemon by itself only when no task runs and no card waits. The code does this safely, and it saves you a manual restart. Evidence: 005/2.1#20; crates/delphi-core/src/spawn.rs attach_or_spawn. Items: Q-414.
- **g4-c45.** The open choices on model testing are settled as recommended: test results may guide model choice within the stated one-step limit; only the default cost block is asked about separately. You approved that plan 'with all recommendations' on 2026-11-20. Evidence: 056/10.11#9, 056/10.11#11, 056/10.11#12; specs/056 line 171. Items: Q-178.
- **g5-c06.** If a cited review id matches more than one committed record, the citation is refused until it names one record. Ids can restart in each session, and the existing rule for Council ids already says to stop when an id is ambiguous. Evidence: 153/3.2#2, 133/7#4, 133/2.3#7. Items: Q-251.
- **g5-c07.** The review skill loads your ratified copy of the review rules first, then the base branch's copy, and never the pull request's own. The charter already requires both, but the skill names only the base branch's copy. Evidence: GOVERNANCE.md line 99; 135/21#67, 135/21#68; skills/review-md-audit/SKILL.md step 1. Items: X-202.
- **g5-c08.** Both review tools use one severity scale, P0, P1 and P2, with P0 the most serious. The rules for handling findings depend on P0, which one of the two tools cannot express today. Evidence: 153/12.2#3, 135/6.3#3, 124/22.1#6. Items: X-203.
- **g5-c10.** A required review that has no branch to compare is asked for with an explicit 'required review' field, so that the review rules are sent with it. Without such a field the rules are never sent, and the answer can never count as a required review. Evidence: 135/21#120; crates/delphi-engine/src/mcp_host.rs (no such field); service.rs:2386 (rubric not sent without a diff). Items: Q-257.
- **g5-c11.** When you accept a risk, it is always recorded, even when the list is over its size limit; Delphi only warns about the size. Today your decision would be left out and the same finding would return at every review. Evidence: 124/22.2#12, 124/22.6#5 (the lint already warns and never fails). Items: T-122.
- **g5-c14.** The accepted risk about the key for teaching lessons is reopened if anything other than a program running as you can reach the app's review credential. The acceptance rests on that assumption, but its list of reopening events leaves this one out. Evidence: 124/22.8#10, 124/22.9#5. Items: Q-264.
- **g5-c21.** The skill for working beside other sessions points to the build-slot steps and no longer teaches starting cargo first and registering it afterwards. The approved rules forbid the old way, and the same roles hold another skill that contradicts it. Evidence: 135/23.2.7#22, 135/23.2.7#41; skills/cross-session-coordination/SKILL.md step 3; crates/delphi/src/merge/lane.rs. Items: X-49.
- **g5-c28.** The finish command treats a slice marked only 'approved' as unfinished, as the stop check does. An approved slice has not been built, and the two checks are meant to apply the same rule. Evidence: 135/14.10#7, 135/16.4#3, 135/16.4#4; crates/delphi/src/stop_check.rs:89. Items: X-210.
- **g5-c31.** New slices of an amendment must carry the amendment's prefix, and a claim is refused while that amendment is a draft. Without the prefix, a draft amendment's work passes on the parent spec's approval; the check itself is not in the claim code yet. Evidence: 135/22.8#2, 135/22.8#14; crates/delphi/src/slice_claims.rs target(), lines 179-203. Items: T-131.
- **g5-c32.** Finishing work may renew only a claim that is still alive, and undoing a failed claim may release only the claim that attempt made; one small amendment would do both. The approved text already names both faults and says they need their own amendment. Evidence: 135/22.14#6, 135/22.14#7, 135/22.14#8; crates/delphi/src/slice_claims.rs:262-284. Items: Q-279.
- **g6-c01.** The rule would say that research started from the console or by one of Delphi's agents waits in line like a host's request, and is refused only for a real reason such as a missing project folder. The settings guide already promises that everyone waits in order, but the code still refuses a second console or agent run. Evidence: 066/2#6, 066/6#3, 112/4#7, 058/20#4; docs/reference/config.md line 164; service.rs lines 7014 and 7062. Items: X-223.
- **g6-c02.** The rule would say that what a connected account returned may be recorded in Delphi as private through any local recording tool, and may never go into a web query, an address, a research topic or anything sent out. Recording is local, and the scout's instructions already tell it to do this; one later sentence still names a single older tool. Evidence: 098/7.2#5, 098/7.2#6, 098/7.3#6, 126/4#5, 126/5.4#2; agents/scout/AGENT.md lines 38-39 and 56. Items: X-53, X-54.
- **g6-c04.** The rule would say that when your website list cannot be read, counting sources uses the last good copy, while Delphi's own page requests are still refused. The code does this so that a typo does not lower the standing of every claim. Evidence: 098/22.1#16, 098/22.2#17; operator_sources.rs lines 272-322. Items: X-231.
- **g6-c05.** The rule would say plainly that a terminal command (trusting a website, raising the validator's mode) records your intent and does not protect against another program running as you. The charter now says so, and no rule should claim to detect faked typing. Evidence: GOVERNANCE.md section 5 item 13; 098/20.9#42, 098/20.9#48, 098/22.2#5, 040/15.2#3, 040/25#17, 100/7.3#7. Items: X-234, X-467.
- **g6-c10.** The rule would label a statement that a known source merely made as 'not validated'. This is the later and safer rule, and it matches leaving such statements out of factual search. Evidence: 040/19.3#4, 040/19.3#5, 040/27#6, 040/24#5. Items: X-236.
- **g6-c12.** The rule would add a way to withdraw one fact, or one batch, instead of only all of them. Other rules already assume it, but the only command withdraws every validated fact. Evidence: 040/15.2#4, 100/6#6, 100/7.3#5, 040/7.4#3; crates/delphi/src/main.rs lines 1818-1821. Items: Q-328.
- **g6-c23.** The rule would say that reading a summary page marks what the agent writes and makes outgoing actions ask you, but no longer removes its tools. The later charter change replaced the older rule. Evidence: 068/6.3#5, 068/10#3, 144/2.6#2; tracker/144/B.md line 79; retrieval.rs held_by_default. Items: X-247.
- **g6-c25.** The rule would let a host tool's search return validated facts from the facts folder, with their label. You decided host search should show everything visible with labels, but the code still leaves these facts out, even when the host asks only for verified material. Evidence: 064/5#4, 109/12#4, 109/12#6, 080/1#2; kb.rs line 1439; host_labels.rs search; service.rs line 3455. Items: Q-359.
- **g6-c30.** The rule would say that a research run asks the web archive only about an address its own search returned; being on your trusted list is not enough. The stricter rule is stated twice and tested, since a trusted website's address can still be written by a model. Evidence: 119/18#10, 119/18#46, 119/18#19, 119/18#39; research_run.rs test an_address_no_search_returned_one_with_a_query_or_a_user_and_a_redirect_are_never_looked_up. Items: X-471.
- **g7-c02.** The app may change and ratify settings; the terminal checklist rows only record that a terminal way exists too. The later approved text and the code replace 'Settings shows and never changes', so the stale sentence and subtitle on the Settings screen are corrected as well. Evidence: 138b/19#3, 138b/19#8; app/src/screens/Settings.tsx (page subtitle and line 201); against 151/11.3#3, 146/12.2#58. Items: X-81, X-304.
- **g7-c03.** Settings shows the app key's real permissions instead of always saying 'read-only'. The fixed text is wrong for a paired key and misleads you about what the window can do. Evidence: 151/12.8#23, 151/9.2#22; app/src/screens/Settings.tsx:207. Items: X-305.
- **g7-c04.** No app method needs the driver seat, the lock that lets one console drive a workspace. The later approved text and the code both say the app never drives. Evidence: 138b/19#8; crates/delphi-core/src/seat.rs; app_grants.toml; against 138b/2.1#5. Items: X-77.
- **g7-c05.** Decisions may be answered only by a console, a relay, or an app key with the answer permission; agents, briefs and timers never can. The app has answered decisions since that text was approved. Evidence: app_grants.toml `answer`; 138b/19.5#6; against 044/6.1#2. Items: X-79.
- **g7-c16.** The interim answers for interrupted settings changes stand: refuse to start on an unresolved change, accept one lost notice in a rare crash, keep the newest 1,000 receipts or 30 days, and remove the temporary 'leave it to the daemon' step. You approved that text whole on 2026-12-18 and the code uses these answers; the step's own condition for removal has been met. Evidence: 138b/20.17#2, 138b/20.17.8#3-14, 138b/20.17.7#2-4; ratify_commit.rs:128-132,2074; start.rs:232; tracker 138b/A9-W0. Items: X-299, Q-465, Q-466.
- **g7-c17.** A console note about 'auto' mode says it runs file edits, safe shell commands and lockfile installs without asking, not 'Amber actions'. The code allows only those three kinds; the note promises more than the rule. The console allows bug fixes. Evidence: crates/delphi-engine/src/approval.rs:331-336; ui/src/mode.ts:10,21; 005/3.1#11. Items: X-82.
- **g7-c20.** Live daemon rules move out of the old-console chapters before those are deleted: search service, document kinds, file index, browser handoff, image reading, tool report, alerts and task times. The code is still used after the console goes, so deleting the chapters would lose its rules. Evidence: 043/4.1#2, 043/6.1#2, 043/6.3#2, 029/10.1#3, 034/5#11; toolreport.rs, observe.rs, kb_docs.rs. Items: X-310, X-314, Q-488.
- **g7-c21.** The parity check's rows and allowed statuses are kept in a file that the check can still read until the old console is deleted. The check reads the old spec's text, so replacing that spec would break the build. Evidence: crates/delphi/src/lint.rs:121-122,182,235-278; 146/12.8#28, 146/12.8#45. Items: Q-478.
- **g8-c01.** The rule would say that proposed notes and session summaries from a host are marked untrusted and, while the short-term tier is on, are also kept as short-term notes that only an explicit search finds. The later rule names them as sources of the tier, and the code stamps them untrusted and keeps them. Evidence: 116/2#3, 108/12#2, 116/2#5; crates/delphi-engine/src/provisional_notes.rs:425-475. Items: X-66.
- **g8-c02.** The rule would say that only always-loaded memory needs your approval to retire; short-term notes, task episodes and findings may leave the index by rule, and nothing is deleted. The later approved rules retire them this way and keep every file. Evidence: 050/2#2, 116/2#7, 116/6#6, 116/5#5. Items: X-257.
- **g8-c08.** The rule would say that the app may accept or reject proposed rules and store a lesson you type, under its review permission; skills stay at a terminal. A later approved spec allows this and the permission table already lists it. Evidence: 138b section 2.3 C2 (status approved); crates/delphi/tests/app_grants.toml `review`; 129/5.1#4, 129/6#8. Items: X-67, X-68, T-180.
- **g8-c10.** The charter would name the real tool, `suggest_rule`, and say that proposals are kept as events in the mission log. The tool and folder it names were replaced; this is a charter edit, so it needs your ratification. Evidence: GOVERNANCE.md:123; 031/7.1#36, 031/7.1#39, 031/7.1#54. Items: X-267.
- **g8-c13.** The search-quality report would show real and model-written questions separately. The rule promises it to stop flattering scores, and the score is computed over all cases together. Evidence: 140/6.1#3; crates/delphi-engine/src/kb_eval.rs:801. Items: X-268.
- **g8-c17.** A human-check stamp with no fingerprint would no longer count, and the name in it would be described as a statement, not proof. Without a fingerprint nobody can tell whether the pack changed; all five committed packs already carry one. Evidence: 037/12#46; crates/delphi/src/train_truth.rs:71-81,631; dev/train/suites/research/cases/*/truth/meta.toml. Items: T-184.
- **g8-c29.** The installer rule would follow the code: a verified build record, or else a lookup that is openly called weaker, or else stop unless you skip the check; it never runs the download to ask who made it. The later approved spec chose this, and a hostile program could simply print a good answer; the lookup's reliance on GitHub's own access control stays stated as unverified. Evidence: 076/3.3#4, 076/8#4, 059/3.2#4, 059/11#7, 154/2.1#10, 154/2.3#3-5, 154/13#5; install.sh:118-255; commit 7fcec0b4d. Items: X-85, T-239, X-325, Q-513.
- **g8-c30.** The old rule that refuses every unsigned build, with its separate signature file and flag, would be retired in favour of your later decision on signing. You decided on 2026-10-26 that signing governs what an install approves, not whether it may be installed. Evidence: 006/2.2#5, 006/4#2, 006/3.4#4, 036/7#2, 036/8#3. Items: X-86.
- **g8-c31.** The rule would say that running `delphi update` approves the release's charter unless you ask to review; the older stop to show the difference is retired. The charter itself now states this exception. Evidence: 006/3#4, 006/6#5, 006/3.7#3; GOVERNANCE.md 5.7. Items: X-87.
- **g8-c33.** The program would be replaced first and the app and console after it, with each failed part reported and resumable; a bad app bundle stops the update before anything changes. The later approved installer amendment sets this order; it applies once it is built. Evidence: 006 A7.5#6, #14, #29; A7.6#2, #4, #7; 122/4#5, 122/3#4, 122/3#5. Items: X-319, X-320.
- **g8-c37.** Before the installer amendment is built, its design would state how pack versions relate to today's folders, which files hosts read directly, where its two folders are, what no-restart leaves running, and that an unanswered merge question keeps your copy. These gaps need a design answer, not yours; keeping your copy loses nothing. Evidence: 006 A7.8#3, A7.8#9, A7.7#7, A7.7#14, 006/3.1#5, 006/3.6#4, 006/4#3, 006/4#9, 006/4#24. Items: Q-494, Q-495, Q-496, Q-499, Q-500.
- **g8-c38.** Joining a store would work when the admin was active at the pinned point and the chain continues validly, with a warning if that admin has since been removed. The main rule and a second test agree; the older test would refuse a join after any change to the member list. Evidence: 011/3.3#4, 011/10#32, 011/10#6. Items: X-88.
- **g8-c40.** The rule would say that shared records must be signed, while a bundle is trusted because you added it, and its signature is optional. You decided that unsigned bundles feed the knowledge base with their origin shown. Evidence: 022/3#15, 022/4.1#5, 022/7#4, 007/3#10, 011/13.4#4, 011/13.5#5. Items: X-90.
- **g8-c41.** The sharing chapter would drop its own load numbers and point to the shared-machine rules, which never pause a running test. The later skill says paused tests fail, and two sets of numbers would drift. Evidence: 011/13.2#6; skills/cross-session-coordination/SKILL.md:39-50. Items: X-332.
- **g8-c46.** The rule would remove 'signed teammate, commit and build proof' as a working route to a higher trust level and mark it as reserved. No format or check exists for it, so nothing can use it. Evidence: 007/3#7, 007/3#10, 011/5.1#8. Items: Q-521.
- **g8-c49.** The trust ceiling for bundles from a folder or archive would apply only to knowledge at its default level, so your add and your raise keep their effect. Read literally, the ceiling would cancel two acts the same spec gives you. Evidence: 024/3.4#2, 024/3.5#2, 024/3.7#3. Items: X-92.
- **g8-c60.** The health cache would be described as covering only the program version and the settings file; changed protected files are counted each time an interface connects, and a revoked credential is found by the doctor or the next call. The code works this way; the older promise was wider than the cache. Evidence: 059/8#6, 059/5#4; crates/delphi/src/start.rs:128-137; crates/delphi-engine/src/service.rs:7886 (`pending_proposals`); chat.rs:2261. Items: X-327, Q-514.
- **g8-c61.** The doctor would report a stored token that no setting refers to, left by a crash during setup, and offer to delete it. Today no text says who finds it; it is unused, but it is still a credential. Evidence: 154/4.2#24, 154/15#19. Items: Q-505.
- **g1-c02.** Codex would be written as its own case: always read-only with its shell off, whatever the sandbox setting, and recorded as "requested"; the need for a writable work folder would apply only to seats given write tools. That is what the code does and what the later probe recorded. Evidence: 137/6#5, 137/4.3#3-5; crates/delphi-engine/src/harness.rs:1450-1454; native_sandbox.rs:87. Items: X-95, X-340.
- **g1-c13.** The refusal message in an authorized run would say that the run's authorization does not cover this action. It still says authorized approval is not enabled in this build, which is no longer true. Evidence: 092/10#3; crates/delphi/src/run.rs:258; crates/delphi-engine/src/authorization_grant.rs:42. Items: X-105.
- **g1-c16.** Files shipped in a Delphi release would have the highest trust level, with no mention of a per-file level in a signed list. The code gives every release file that level, and I found no code that reads a per-file level. Evidence: 001/5.1#9; crates/delphi-core/src/provenance.rs:151. Items: X-347.
- **g1-c17.** The three December amendments on typed data and trusted senders would count as approved, and their leftover "needs approval" lines would go. Their headings and the main section quote your approval of 2026-12-16; the red-team read is recorded, though without Delphi's own receipt. Evidence: specs/145:240,244; specs/003:192; specs/058:1377. Items: X-349.
- **g1-c20.** Spam would fail the inspection for trusted senders everywhere, without suspending the sender. One of the two texts already excludes spam, and nothing is lost by leaving it at low trust. Evidence: 058/24.15#80, #87 (not built). Items: X-350.
- **g1-c21.** Claims from the library would follow the same rule as other passages: text when their recorded trust is high enough, otherwise a pointer. The general rule covers claims, and the retrieval code provides for claims given as text. Evidence: 058/24.2#7, 058/24.2#15, 058/24.1#7; crates/delphi-engine/src/turn_retrieval.rs:128-135. Items: X-351.
- **g1-c22.** If more than 1 in 5 worker starts after reading untrusted text show a card, Delphi would report it to you and change nothing by itself. The number is a forecast to check the design against, not a limit. Evidence: 058/24.8#24, 058/24.20.2#14. Items: Q-45.
- **g1-c23.** All current roles, including administrator, assistant, advocate, validator and librarian, would be valid authors in knowledge and memory files. The charter allows any official role as author; the list is older than these roles. Evidence: 001/5#3; GOVERNANCE.md 4; crates/delphi-engine/src/host_install.rs:56 lists four of the five. Items: Q-36.
- **g1-c25.** Copied titles would keep the label they had when copied, a topic's label could be lowered only by you by name, and the older checks on replaced source items would go. The latest approved text replaces those checks with this simpler rule. Evidence: 141/11#8, #18, #26, 141/10.1#7, 141/11.1#1, 141/11.3#2. Items: X-114.
- **g1-c27.** A document that uses private material with your permission would keep its private label; only dropping the material or clearing the item's label removes it. The more specific rule says so, and the other sentence is a loose summary. Evidence: 121/5#8, 121/8#6. Items: X-353.
- **g1-c29.** The postponed design for typing a short code to allow a card would be withdrawn, with one sentence saying why. You paused it as possible theater, a plain yes replaced it, and its own text says it adds friction without protection. Evidence: 058/27.1#2, 058/27.1#6, 058/27.3#29, 146/19. Items: T-7.
- **g2-c04.** The unbuilt tool with which a role inside Delphi asks the orchestrator for help gets a new name; request_help stays the name of the host tool. The host tool already exists under that name, and two meanings would confuse agents. Evidence: 041/5.6#3; the MCP server's request_help. Items: X-120.
- **g2-c08.** Two bundles' groups of the same name stay separate, and the command to merge them is marked as not specified and not built. You accepted 'not merged' as the default, and I found no such command. Evidence: 041/3.2#2, 041/12#6; no match for 'bundle domains' in crates/delphi/src. Items: Q-65.
- **g2-c13.** Automatic routing by action phrase switches off when the request holds any markup, quotation marks or a negative word. The code comment says it was narrowed on purpose in review, and a miss only falls back to normal routing. Evidence: 107/12.5#20, 107/12.5#22, 107/12.5#26; crates/delphi-engine/src/route_any.rs has_markup, has_negation, NEGATIONS. Items: X-132.
- **g2-c16.** The check for 'done when' and 'stop when' applies to handoffs a person or agent writes, not to those that code builds. The format already says that code-built handoffs do not carry those fields. Evidence: 001/4#2, 082/5#3; writer's reading of schemas/handoff-envelope.schema.json. Items: X-364.
- **g2-c17.** An inquiry starts with at most three sub-questions by default, and more are allowed when you say so; the format no longer refuses a fourth. The approved decision allows more on your word. Evidence: 107/11.8#12, 107/11.4#3. Items: T-41.
- **g2-c20.** The recommendations in the open-inquiry decision table stand as decided, including that working reports live in the session's scratch space. You approved the exact version that contained the table. Evidence: 107/11#2, 107/11.8#8. Items: Q-80.
- **g2-c21.** On light backgrounds, a role's text colour must reach a contrast of 4.5 to 1, and a separate brighter colour is used for fills. You decided this on 2026-11-14, and the code tests for it. Evidence: 087/2#8; crates/delphi/src/avatar.rs lines 919 to 931; crates/delphi-core/src/research.rs line 223. Items: X-369.
- **g2-c22.** A roster line stands alone or comes under the message's header; it never replaces the header. The later rule allows exactly one header at the start of each message. Evidence: 087/5.4#3, 087/14.3#2, 087/14.3#38. Items: X-371.
- **g2-c23.** When a theme has no pool of extra names, a one-off agent gets no personal name and is shown by its role. The code already gives no name in that case. Evidence: 087/4#2; crates/delphi-engine/src/mcp_host.rs line 2197; agent_pool.rs line 51. Items: Q-87.
- **g2-c24.** Chat and the app show the full header line, including 'via delphi', drawn by the one shared function. The later rule makes that function the only one, and it always includes those words. Evidence: 087/5.3#3, 087/14.3#9, 087/14.3#12; crates/delphi-core/src/research.rs header_block. Items: Q-88.
- **g2-c25.** All three built-in themes count as approved at release, not only the default one. The other two ship as built-in and are already marked as approved by the operator. Evidence: 001/6.4#2, 150/2#3; crates/delphi/src/home.rs line 636; seed.rs builtin_themes. Items: Q-90.
- **g2-c26.** If a theme loads but one role's voice text fails its check, that role runs without the voice text and the error is logged. The code already does this, and the voice affects only style. Evidence: 001/6G.1#7; crates/delphi-engine/src/mcp_packs.rs lines 402 to 405. Items: Q-96.
- **g2-c27.** The one pool face whose eyes look closed gets a new open-eyed face, and the check refuses such faces from then on. The rule says no pool face may blink to itself, but one does and the check was never built. Evidence: 087/3.2#4, 087/6.1#4, 087/4.1#11; themes/greek/theme.md pool-08; crates/delphi-engine/src/agent_pool.rs validate. Items: X-135.
- **g2-c32.** Delphi's read-only git tools are offered to roles whose worker reads the project directly, not to every role by definition. The later wording is narrower, and today every offered role meets it, so nothing is lost. Evidence: 157/4#3, 157/4#36, 157/4#25. Items: X-378.
- **g2-c33.** The skill for sharing build capacity stays available on demand, and no role gets it permanently. The later approved spec rejected granting it to three roles. Evidence: 158/3.2#11, 158/5#7; specs/135 A9-L3 (the older plan); skills/CATALOG.md line 188. Items: X-125.
- **g2-c34.** The red-team role has no shell and asks the builder to run code; in a required cross-family review, Delphi's own code runs the tests, not the reviewing model. The two texts describe different actors and do not conflict once that is said. Evidence: 124/4#10, 124/11#3; agents/red-team/AGENT.md section 2 item 3; READ-70 in specs-and-review/03-red-team-reads.md. Items: X-128.
- **g2-c35.** The architect pauses revising a design area until it has tested its basic assumption, unless you tell it to go on. It is written guidance, not a gate, and your direct word should lift it. Evidence: 124/20.1#11, 124/21.4#2. Items: T-33.
- **g2-c37.** The orchestrator keeps the list of review reads and open findings for a spec in its mission notes, as one Markdown table per spec. It already keeps those lists, and mission notes are the one place it may write. Evidence: 124/21.1#13, 107/12.4#3. No path is given in the sources; this one is proposed. Items: Q-72.
- **g2-c38.** After a session's context is compacted, the 'unread messages' notice is shown again even if it was shown before. The compaction may have removed the first notice, and another rule already requires the repeat. Evidence: 001/6H.8#15, 001/6H.5#6, 001/6H.13#11. Items: X-138.
- **g2-c39.** Messages are wrapped by Delphi's own code, meaning the daemon or the MCP server, and never by the sending model. Session messages must work with no daemon running, and the protection is that no model writes the wrapper. Evidence: 001/6E.2#2, 001/6F.1#4, 001/6H.4#21; session_messages/store.rs send. Items: X-139.
- **g2-c40.** The repository's agent instructions must carry the meaning of the relay rule, not one exact sentence. The current file already states the rule in other words. Evidence: 001/6E.6#3; AGENTS.md 'Speak under your role's header'. Items: X-377.
- **g2-c42.** A message to a whole project that would pass a limit is refused as a whole, and one with no other live session is refused with a clear reason. The code already checks the limits before writing anything and refuses an empty list of receivers. Evidence: 001/6H.3#13, 001/6H.6#36; store.rs send, check_caps. Items: Q-98.
- **g2-c44.** Clearing a session's 'read outside messages' label requires the host name whenever the same session id exists on two hosts. Sending to an ambiguous session is already refused, and the label belongs to one host and session. Evidence: 001/6H.6#37, 001/6H.3#4. Items: Q-104.
- **g2-c45.** A message may be addressed with the short session id that Delphi displays, as long as it matches exactly one session; otherwise it is refused as ambiguous. The short id is the only one people and agents see. Evidence: 001/6H.3#4, 001/6E.4#3. The sources do not say which form is accepted. Items: Q-105.
- **g2-c46.** Notices and other helper rows are cleaned up after 30 days, except the latest notice and any row that cancels a label still kept; without a daemon, the store warns at a size limit and deletes nothing unlogged. The code now never drops these rows, and dropping a cancelling row would bring its label back. Evidence: 001/6H.4#24, 001/6H.4#25; store.rs expiry pass (drops only sent, read and expired rows at or below the logged position). Items: Q-99, Q-100.
- **g2-c47.** In the messages view, 'refused' means altered messages; a send refused by a limit is reported to the sender and not stored. The store has no row for a refused send, and the refused text never became a message. Evidence: 001/6H.6#37, 001/6H.13#15; store.rs check_caps ('Nothing is written when one refuses'). Items: Q-101.
- **g3-c09.** A second Council at the same time would no longer be described as refused. You removed all limits on how often a host may call Delphi. Evidence: 062/9#2, 062/9#5 against 062/15#5. Items: X-151.
- **g3-c10.** The rule would say that no setting limits how often a host may call Delphi, instead of saying the on/off switch is the only setting. Other settings now exist for badges, hooks and messages. Evidence: 062/9#2, 062/12#6, 062/15#7; McpConfig in delphi-adapter/src/config.rs line 1507. Items: X-147.
- **g3-c12.** New sources would reach you as a list and one digest line, with cards only if you turn that setting on. You approved this on 2026-12-18. Evidence: 098/0#2 against 098/18#11; config.example.toml lines 425-429. Items: X-385.
- **g3-c13.** A closing summary after a Panel or red-team review would be expected and its absence reported, but the result would not be held back. The writer cites the enforcement table as calling this best effort by design; I did not find that line myself. Evidence: 098/11#2, 098/14#14; context/invariant-enforcement.md as quoted in the item. Items: X-386.
- **g3-c15.** The dissent section of an imported agenda would need to be non-empty, with "Unanimous" as the suggested wording and no exact marker. That is what the code checks, and the import is never treated as a Council record. Evidence: mcp_host.rs lines 2300-2305; 072/10#6, 072/8.2#10. Items: Q-125.
- **g3-c16.** The session brief would name the differing versions and the update command; the version-free text would stay only for the start-up message. The spec approved on 2026-12-20 is later than the text it conflicts with. Evidence: 157/5#3; 074/14#102 to #111. Items: X-23.
- **g3-c18.** Connecting Codex would mean Delphi's own files plus Codex's own command to add the server; the plugin route would be only a manual option that Delphi can update. The code and the guide both do this, and the plugin-install slice is marked superseded. Evidence: connect_cmd.rs lines 258-262; docs/guides/using-delphi-from-other-tools.md lines 52-67; tracker/074/C3b.md. Items: X-156.
- **g3-c19.** Running the connect command would count as consent for Delphi's own folder, and a yes would be needed only for files you own. The approved rule and the code already work this way. Evidence: 110/9#5; connect_files.rs lines 5 and 160-193; 147/2.6#7. Items: X-157.
- **g3-c22.** Copilot's instruction text would tell the session to watch for role names itself, without claiming that no hook does it. Delphi now ships a Copilot hook whose output was shown to reach the model. Evidence: host_install.rs lines 51-67; 148/3#7, 148/4#15; tracker/148/S3.md. Items: X-394.
- **g3-c23.** The rule against taking a role from delivered text would not stop the orchestrator from giving your own work to a fitting role. The rule is about role names found in tool results and relayed messages, not about delegating your request. Evidence: 157/2#26, 106/4#4. Items: X-160.
- **g3-c24.** The prompt hook would be held to its 150 ms target, and the list of files it may open would be dropped. Later approved features need it to read more, and speed is what the list protected. Evidence: 105/2#4, 105/15.2#11. Items: X-398.
- **g3-c25.** The older worker names would be accepted without an end date. The one-release limit was never applied, and keeping them costs nothing. Evidence: 106/13.2#10; host_hooks.rs lines 681-687. Items: X-399.
- **g3-c26.** The three size limits that were missed would be replaced by the ceilings now held in the tests. On 2026-12-05 you said to raise the limit rather than risk worse outcomes. Evidence: 106/9#25, 106/9#26. Items: Q-162.
- **g3-c27.** The two agreed lines about reading one skill section at a time and about command advice would be added to AGENTS.md. The first was approved and the second was proposed with an approved change, and neither is in the file. Evidence: 106/14.7#4, 106/14.13#6, 106/15.9#6; no match in AGENTS.md. Items: Q-163.
- **g3-c28.** The eighth-message reminder would keep its present text and would not mention recording a finding. Only two roles can record findings, and the change that added that call gave no new reminder text. Evidence: 105/14#2; host_hooks.rs line 894. Items: Q-158.
- **g3-c29.** A Council in which too few seats answered would be reported as not decided, not as needing you to choose. There are no options to choose between, and the code already reports it this way. Evidence: host_rpc.rs lines 1128-1136; 062/7.3#3, 131/3.4#5. Items: X-186.
- **g3-c34.** A wider file excerpt of up to 1,000 lines would be offered as a setting that is off by default. The change you approved recommends it, and it is easy to undo. Evidence: 099/8#2, 099/8.3.1#3, 099/8.10#3. Items: Q-221.
- **g3-c35.** Unknown fields in a file pointer would be named in a warning and not refused. The change you approved recommends this for now. Evidence: 099/8#2, 099/8.10#4. Items: Q-222.
- **g3-c36.** Whoever starts a Council in Delphi could name three to five different available roles, but not the orchestrator. The code already works this way; the text never said who chooses. Evidence: council.rs lines 1862-1872; chat.rs line 212. Items: Q-228.
- **g3-c38.** A Copilot launch whose charge is still unknown would stay on record until its pause ends, even after it stops counting toward the total. The approved text keeps the unknown state as its own record so that the pause survives. Evidence: 104/14#46, 104/14#55, 104/14#88. Items: Q-231.
- **g3-c40.** A Panel brief would contain the question and excerpts of the files named; seats fetch their role instructions and memory themselves. That is what the code sends, and the seat files are given the tools to do it. Evidence: council_panel.rs lines 291-330; service.rs lines 2943-2973; 086/4.1#5. Items: X-192.
- **g3-c41.** A Delphi-run seat that gives no first-round answer would be shown as abstained at once. It reveals no opinion, and the code already does this. Evidence: council_panel.rs lines 392-406 and 975-984; mcp_host.rs line 825; 089/16#4. Items: X-427.
- **g3-c42.** A host could require a number of model families when opening a Panel, and that would win over the setting; without it the setting applies. The code already works this way. Evidence: service.rs lines 2063-2070; 091/3#5. Items: Q-237.
- **g3-c44.** The old checklist for an installer that edits host files would apply to new work only where the later Codex, Gemini and Antigravity rules do not already cover it. It was a list for a future spec, and those approved specs now set the rules. Evidence: 071/6#2; 110/9#5; 147/2.6#7. Items: Q-142.
- **g4-c06.** A Claude usage reading taken from the last run also stops guiding model choice after 10 minutes. One age limit for every reading is simple, and you can opt in to a direct reading. Evidence: 149/4#8, 149/4#10; crates/delphi-engine/src/quota.rs MAX_AGE_SECS. Items: Q-185.
- **g4-c07.** The health check shows only whether the spending store can be read and when its file last changed, not the newest event of any session. The health check belongs to no session, and the rule allows reading only one bound session. Evidence: 149/10.7#4, 149/10.6#5, 149/10.2#11. Items: X-167.
- **g4-c08.** Every coding tool without a spending reader gets the answer 'unsupported', with its name when known. It is clearer than 'missing', which means that a supported store was not found. Evidence: 149/10.3#12, 149/10.3#13, 149/10.10#10. Items: X-408.
- **g4-c10.** 'Not available on this tool' is added to the listed reasons for an unknown limit. The text uses this answer but leaves it out of the list. Evidence: 149/10.5#6, 149/10.5#10. Items: Q-187.
- **g4-c11.** In a CLI's settings block an unknown key is an error, while a known key with a bad value is skipped with a notice. The code does both, and each rule covers a different mistake. Evidence: 020/3#11, 021/1#3; crates/delphi-adapter/src/config.rs HarnessProfile (deny_unknown_fields); harness_opts.rs. Items: X-170.
- **g4-c14.** The unused 'strict' CLI profile is dropped in favour of the CLI's own sandbox setting. The key is read and ignored, and the CLI's own sandbox is already built for unattended work. Evidence: 009/7#4, 020/3#10; crates/delphi-adapter/src/config.rs (profile, native_sandbox); tracker 137/S3. Items: Q-192.
- **g4-c18.** Between two accounts for the same model family, Delphi takes the one whose input limit fits, then the higher tested limit, then the order in your settings. The settings order already lets you express a favourite, so a fixed favourite is not needed. Evidence: 132/5.4#5, 132/14#10, 132/11#9. Items: X-174.
- **g4-c19.** The two tool levels of a CLI seat are renamed so that they no longer share names with the trust levels. One name with two meanings in a safety rule invites mistakes; stored records may keep the old code until changed. Evidence: 047/0#3, 132/4#9, 132/6.2#3, 132/6.2#4; crates/delphi-engine/src/harness_run.rs:692-698. Items: X-177.
- **g4-c20.** Before any Codex builder exists, a new test fixes the approval setting to use and what happens on an unanswered request; until then an unanswered card means no. Two tests disagree, Codex cannot build today, and the charter already treats silence as a refusal. Evidence: 047/5.1#5, 047/5.1#8, 051/6.5#7; harness_run.rs:833-839; GOVERNANCE.md §5 item 4. Items: X-176, Q-205.
- **g4-c22.** The check for 'inside an agent's seat' stays as protection against accidents, and the text never calls it proof that you are the one typing. The texts admit a command can avoid it, and it costs you nothing. Evidence: 143/2.9#2, 143/7#6, 058/23.2#76; crates/delphi/src/bridge_cmd.rs:580; GOVERNANCE.md §5 item 13. Items: T-104, T-194.
- **g4-c23.** The message that the daemon is down tells the agent 'Do not start it unless the operator asks'. Starting it is an ordinary command you may ask for, and an agent still would not do it unasked. Evidence: 155/3.2#4. Items: T-202.
- **g4-c27.** The 'more results' count counts documents, not passages. One text defines it once as documents, and the approval note asks for this to be fixed before building. Evidence: 058/25.5#4, 058/25.5#5, 058/25#2; no skip_repeats key in crates/. Items: X-181.
- **g4-c28.** A session summary's token use is recorded in the subscription ledger and not charged to the mission or shown as an agent. This keeps the use visible without breaking the older promise about mission budgets. Evidence: 030/4.3#8, 049/3#7, 143/2.3#2, 143/5#6; crates/delphi-engine/src/summary.rs writes no agent.usage. Items: X-182.
- **g4-c29.** The latest exchange is always kept, but it is cut to the space left when it is too long, with a small minimum. The code already does this, and it reconciles 'never drop it' with the size limit. Evidence: 030/9#9, 030/4.2#4; crates/delphi-engine/src/session.rs preamble (clip_bytes, minimum 200 bytes). Items: X-184.
- **g4-c30.** Text trimmed from a prompt can be recovered until the mission ends or the store's own limit is reached, and a lost piece says so. The decision already accepts the store's limits; only the user-facing consequence is missing. Evidence: 049/2#3, 049/8#2. Items: Q-209.
- **g4-c32.** The read-only watcher can only read; it cannot pause anything. The code allows a fixed list of reads and refuses everything else. Evidence: 005/2.1#12, 005/2.1#13; crates/delphi-core/src/server.rs:42, 1694. Items: X-508.
- **g4-c34.** In printed commands, a workspace name is quoted only when it contains characters the shell treats specially. The fixed messages already print plain names without quotes. Evidence: 136/3.3#7, 136/3.1#6, 136/3.2#55; crates/delphi-core/src/seat.rs:332. Items: X-512.
- **g4-c36.** Registering a project fails with a clear message if its small identity file cannot be written. The code and the newer text agree; the older 'may keep it centrally' was never built. Evidence: 058/3.1#5, 058/23.1#8; crates/delphi/src/home.rs:307. Items: X-281.
- **g4-c37.** A copied project is fixed only by 'clone', and if the old folder exists but cannot be read, relink refuses until you make it readable. The later rule refuses copies in every case, and an unreadable folder might be a live original. Evidence: 058/3.1#6, 058/5#9, 058/23.2#15, 058/23.3.2#13, 058/23.2#17, 058/23.7#21. Items: X-501, Q-402.
- **g4-c38.** Registering a project creates only its identity file; the index file comes with 'init'. The registering rule explicitly allows only the identity file. Evidence: 058/5#2, 058/5#6, 058/6.2#3; crates/delphi/src/project.rs scaffold_plan. Items: X-502.
- **g4-c39.** The project list will also say whether each folder can be found; this is marked as not built. The text promises it, and the command prints only id, name, folder and the private mark. Evidence: 058/8#5; crates/delphi/src/project.rs:314-336. Items: X-503.
- **g4-c40.** 'The project changed' is returned for any use of an outdated project link, except reading a finished result. Three later rules already use it more widely than the short definition. Evidence: 062/3.3.1#115, 062/3.3.1#98, 062/3.3.1#101, 062/3.3.2#4. Items: X-504.
- **g4-c41.** The command that sets the active project finds its workspace like other commands and refuses a folder from a different workspace, naming that workspace. It avoids silently switching the wrong workspace; the current text does not cover the case. Evidence: 062/3.3.1#138, 062/3.3.1#143 (not built). Items: Q-406.
- **g4-c42.** When a sandboxed session cannot take the lock file, the daemon applies the fallback ownership rule in place of the lock check. Other lines already say the lock check applies only where the lock can be opened. Evidence: 062/3.3.1#54, 062/3.3.1#55, 062/3.3.1#56, 062/3.3.1#58, 062/3.3.1#75. Items: Q-405.
- **g4-c43.** Two stored times with no reader, 'fallback since' and a project's 'last seen', are dropped. No rule uses them, and neither name is in the code. Evidence: 062/3.3.1#38, 058/3.1#3; no fallback_since or project last_seen in crates/*/src. Items: Q-404, Q-410.
- **g4-c44.** Delphi ships the maker of each known model, and your own setting overrides it. Without this, a Claude model served through Gemini's subscription counts as Gemini when you forget the key; the shipped family table already knows the names. Evidence: 035/3#11; crates/delphi-adapter/src/config.rs:2628; crates/delphi-engine/src/model_families.toml. Items: Q-172.
- **g4-c46.** A Council on one model differs by role and prompt only; the mention of varying 'temperature' (randomness) is removed. No setting or Council code for it was found, and no limit was ever given. Evidence: 056/3.4#2; no 'temperature' in crates/delphi-engine/src/council.rs. Items: Q-168.
- **g4-c47.** The list of available models is worked out afresh when a model is chosen, so no refresh timer is needed. The code already does this. Evidence: 056/2.1#3; crates/delphi-engine/src/engine.rs:3080; crates/delphi-engine/src/models.rs:179. Items: Q-170.
- **g5-c02.** When Delphi checks whether a folder is its own repository, only a 'yes' is remembered; a 'no' is checked again. The later review finding, accepted when you approved this change, says no negative answer may be cached. Evidence: 070/10#16, 070/10#25. Items: X-429.
- **g5-c03.** Stage 2 of the spec compile (ids for each requirement, and how those ids are scoped) stays stopped until you make a new decision. No result of the two-week measurement is recorded, and the approved rule says an unclear result means stop. Evidence: 088/11.2~Decisions-for-the-oper#6, 088/6#2, 088/11.2#9; tracker/088/S4.md (not-built). Items: Q-238, Q-246.
- **g5-c05.** When Delphi cannot tell which family is asking for a review, it suggests a Panel only; when only the author's family is unknown, it may also suggest a Council. A Council counts only if its red-team differs from the asking family, so with an unknown asker it could not count. Evidence: 153/3.3#2, 153/4#4. Items: X-196.
- **g5-c12.** A finding that depends on an unknown rule of your own tool is marked 'fix' until that rule is known. Every finding must end with one of three outcomes, and an unknown rule may never be used to accept a risk. Evidence: 124/22.1#2, 124/22.1#6, 124/22.3#7. Items: Q-255.
- **g5-c13.** To tell whether a reviewer's family differs from the author's, the agent reads the author's family from the spec's own header; if it is missing, the review is not shown as independent. That header field already exists for this purpose, and an unknown author already means the review cannot count. Evidence: 153/2#3, 153/12.2#21. Items: Q-263.
- **g5-c15.** The command that repairs stale generated files on main asks for no confirmation. It only opens a pull request, which agents may do freely, and you still approve the merge. Evidence: 094/11.3#22, 094/3.8#2; crates/delphi/src/merge/approve.rs:52-54 and base_tests.rs:82-88 (it is refused without a quote or terminal today). Items: X-438.
- **g5-c16.** For a conflict in Cargo.lock, take the base branch's file, let cargo add what the branch needs, then build with the lock enforced; never edit it by hand. One text says regenerate and the other says take the base's file; the base's file alone fails when the branch adds a dependency. Evidence: 094/3.7#5, 094/7#9 (the combined order is my reasoning and was not run). Items: X-439.
- **g5-c17.** A second merge on the same machine waits up to 3 minutes for its turn, and the older separate lock for slice merges is removed. The machine-wide merge turn already covers the same span, and the approved plan says to drop the older lock. Evidence: 135/19.3#11, 135/19.9#3, 094/22.4#9; crates/delphi/src/merge/lane.rs; merge/mod.rs merge_one_by_slice (takes both). Items: X-441, Q-296.
- **g5-c20.** The idea of a git setting that joins both sides of the spec group list automatically is dropped. It depended on a trial that has no recorded result, and Delphi's own refresh command already joins that file. Evidence: 094/21.8#5, 094/21.6#5; no .gitattributes; tracker/094/S37.md; crates/delphi/src/merge/refresh.rs rule_for. Items: Q-273.
- **g5-c23.** The next release removes the words 'room', 'wait' and 'pause', their two load settings and the advice to pause your own work; the load band alone says what may start. They were kept for one release, which has passed, and 'room' can appear while a build place is refused. Evidence: 135/19.5#5, 135/23.2.2#7, 135/23.2.2#11, 135/23.2.1#17; tag v0.7.5 contains forge_slots.rs; crates/delphi/src/forge_status.rs:26-41. Items: X-217, Q-289, X-451.
- **g5-c25.** The administrator and the orchestrator may load the skill that explains how to clean up finished worktrees. The approved text says any role can load it, but the skill lists only the builder. Evidence: 135/24.5#2; skills/worktree-isolation/SKILL.md authorized_agents. Items: X-222.
- **g5-c26.** Agents use build slots for cargo, and the general heavy-work register only for other heavy jobs such as training runs or large installs. Every cargo build already needs a slot, and the texts do not say what the older register is still for. Evidence: 135/19.4#2, 135/23.2.1#14, 135/23.2.7#22 (the examples are mine). Items: Q-287.
- **g5-c27.** The finish command sets no limit on test threads; it passes on any limit the caller has set. That is what it does now, and nobody has decided on a limit. Evidence: 135/23.2.5#11; tracker/135/A9-L2.md, 'Thread cap'. Items: Q-295.
- **g5-c30.** When your own expired claim is claimed again, Delphi says that it had expired instead of 'renewed'. The text promises this for any expired claim, and the gap matters because someone else could have held it meanwhile. Evidence: 135/4.2#7; crates/delphi/src/slice_claims.rs:271-284. Items: X-447.
- **g5-c33.** The recommended answers on claims for other work are adopted: no clean-folder check, 8 hours for every kind, a manual check of older versions, and an amendment for any new kind. You approved the amendment, and its main text is already written that way. Evidence: 135/22#2, 135/22.13#2 to 135/22.13#5, 135/22.4#12. Items: Q-280.
- **g5-c34.** AGENTS.md tells agents to run the preflight command before asking you for a merge, and to follow its next step. You agreed to this wording on 2026-12-03, but it was never added. Evidence: 135/15.12#8, 135/15.6#18; AGENTS.md. Items: Q-282.
- **g6-c03.** The rule would say that an address turned away before any request is recorded as 'refused' with its reason, and 'fetch failed' means a request really went out. Two rules give the honest meaning, and only one older record format mixes them. Evidence: 098/20.3#4, 098/20.7#6, 006/8.2#9, 006/8.3#12. Items: X-230.
- **g6-c06.** The rule would say that the 30-day check on whether website review is worth continuing also counts your answers given at a terminal. The default list mode has no cards, and the code counts only card answers and 'not now', so it would misread your activity. Evidence: 098/20.7#4, 098/22.2#4; research_digest_triage.rs lines 24-127 and 208. Items: Q-309.
- **g6-c07.** The rule would say that opening a saved source may re-check its stored address after 30 days without a new search. The code does this, and without it Delphi could not notice that a saved page changed or disappeared. Evidence: 098/20.9#31, 098/20.9#32, 098/20.4#10; library_recheck.rs lines 60-104; sources_cmd.rs line 324. Items: Q-314.
- **g6-c08.** The rule would use one fixed list of reasons why a place gave no results, including 'refused by the host tool'. Two overlapping lists exist, and the coverage report cannot name a host refusal. Evidence: 098/7.4#6, 098/7.5#6, 126/5.2#6. Items: X-462.
- **g6-c11.** The rule would allow one retry for a submitted claim and at most two attempts for a background check. Two of the three rules agree on one retry, and the background limit of two is built. Evidence: 040/7.2#5, 040/9.1#2, 040/18.3#7, 040/20.3#2; fact_background.rs line 23. Items: X-463.
- **g6-c13.** The rule would say that until you set an error limit, only a clear failure or your own word rolls back a trust tier, and that batch acceptance is switched off by rolling back the 'vetted' tier rather than having a switch of its own. There is deliberately no default limit, and the commands work this way. Evidence: 100/7.2#3, 100/7.2#4, 100/7.3#3, 100/14#12; main.rs validation help (tier rollback|restore takes substantiated or vetted). Items: Q-323, Q-331.
- **g6-c15.** The rule would state the validator limits that are built (300 characters a claim, 5 pages a claim, 20 claims a call, 100,000 background tokens a day), and mark limits without a value as not set. The other limits are named without numbers, and I found no constants for them in the fact-checking files. Evidence: 040/7.2#4, 040/18.3#7, 040/20.2#2, 040/20.3#2, 052/3.2#7; fact_check.rs lines 26-27, fact_intake.rs line 22; docs/reference/config.md line 182. Items: Q-325.
- **g6-c16.** The rule would keep agents' file tools away from the facts folder, but say the list of who read a fact covers only reads made through Delphi. A host tool can read the files directly, so the list cannot be complete. Evidence: 040/15.2#8, 109/13.1#4, 040/23.4#2. Items: T-149.
- **g6-c18.** The rule would let a draft page on this machine show longer passages of text kept for reading only, and check them only when the page leaves. You ruled this for finished local pages in November, but drafts are still cut short. Evidence: 139/2.2#6, 144/13#10; library_page_validate.rs hard_lines comment; topic_seed.rs lines 1019-1031. Items: X-246.
- **g6-c21.** The rule would close two open questions: research keeps openly licensed pictures by default, and the app shows them at up to 1,600 pixels. The rules already specify both, and the settings guide shows pictures on by default. Evidence: 118/3#2, 118/10#2, 118/4#4, 118/10#3; docs/reference/config.md line 158. Items: Q-339, Q-340.
- **g6-c22.** The rule would name two actions for old summaries: 'renew' is automatic, uses no model, and works at most four minutes at a time; 'rewrite' uses a writer and happens only on request. You set the four-minute limit in place of a count per task, and the rules mix the two actions. Evidence: 068/7#5, 068/7#6, 068/7#7, 068/12#3, 068/5#4; kb.rs lines 3412-3431; main.rs kb refresh synopsis. Items: X-248, Q-349.
- **g6-c27.** The rule would say that a question closely matching an earlier topic continues that topic by default, says so, and can be told to start fresh. This is built and described in the research tool. Evidence: 114/11#3, 114/3#4; mcp_host.rs request_research schema ('new'); docs/reference/config.md line 169. Items: Q-298.
- **g6-c28.** The rule would say that the scout asks for no more output than the chosen model allows. The scout asks for 8,000 tokens, and a model with a lower limit may refuse the whole call. Evidence: 114/13#5; research_host.rs line 28; docs/reference/config.md line 35 (per-model max_output_tokens). Items: Q-306.
- **g6-c29.** The rule would say that your searches and a host's searches update the index first, agents' searches never do, and the terminal search command updates it itself. This describes what is built; the 'only one writer' sentence is untrue for the terminal command. Evidence: 064/2#4, 064/3#4, 004/3.7#3, 109/3#2; service.rs line 3449; kb.rs line 3692. Items: X-64.
- **g7-c06.** A code-bound one-time token is needed for acts tied to shown content (answers, rule acceptance, ratification), not for reject, discard, dismiss or the validator's pass. The detailed table is more specific than the general sentence. Evidence: 138b/3#24, 138b/3#25 against 138b/2.1#9. Items: X-526.
- **g7-c08.** Asking the validator to check a claim, or promoting a staged note, is offered in the app under the review permission. That permission already covers the other answers that change validation or memory; today these choices have no app method. Evidence: 138b/15.1#5-7; app_grants.toml `review`; crates/delphi-engine/src/digest.rs:178-216. Items: Q-452.
- **g7-c09.** An answered item stays marked until you move on, then leaves the inbox and is found in History. The newer text says it leaves, and the app already opens the next item. Evidence: 138b/19.5#2, 138b/19.5#10, 151/9.2#16; app/src/screens/Decisions.tsx:161-188. Items: X-302.
- **g7-c10.** Defer on a decision is a snooze shared by all sessions; on a card or a Red item it only moves the row down your list, and the expiry never changes. This is what is built, and Red items can never be snoozed. Evidence: 138b/19.5#7, 151/9.2#14; app/src/screens/Decisions.tsx:213-217; Decision.tsx. Items: X-303.
- **g7-c11.** Work Output previews pictures and PDFs through a daemon read limited to files on the Work Output list. The newer text asks for previews and today no read serves them; the limit stops it from opening other files. Evidence: 138b/19.8#3, 138b/19.8#4, 151/11.5#14; no outputs_list in crates/. Items: X-306, Q-474.
- **g7-c12.** Specs in Work Output are grouped by their subject folder, not by number ranges. The rewrite replaces the numbers, and the grouping is not built yet. Evidence: 138b/19.8#6; missions/2026-12-22-spec-rewrite/CONTENTS.md. Items: Q-475.
- **g7-c13.** When a task fails, is cancelled, is blocked or ends with no answer, one built-in line saying so replaces the three dots. The text covers only the answer; the Work view already uses these words. Evidence: 138a/13.4#4-5; app/src/work.ts:10,82. Items: Q-441.
- **g7-c14.** The 'no private text on disk' check covers rows that were private when written. You accepted the remaining risk in a later approved text, and the check was never reworded. Evidence: 138a/14.4#2, 138a/14.9#11. Items: X-294.
- **g7-c15.** After an update, 'restart needed' is true exactly when the installed program differs from the running one, once that part is built. The later approved text defines this one rule. Evidence: 120/14#45 against 120/13.2#13. Items: X-289.
- **g7-c18.** The separate document viewer window is dropped. The app reads documents, and neither old design is built or scheduled. Evidence: 005c/2.2#7, 005e/1#4, 005d/11#2; no view command in crates/delphi/src. Items: X-311, T-237.
- **g7-c19.** The by-hand check of the old console on real terminal programs is waived and noted as never done. The console is frozen and due for deletion. Evidence: 060/3#9, 005d/9#2, 005f/11#2; ui/README.md:32; AGENTS.md (ui/ is frozen). Items: X-552, Q-487.
- **g8-c03.** The rule would say that daily tidying merges exact and near-exact duplicate notes directly, and that only the model's suggestions wait for you. The built behaviour and the config reference say this, and the merged originals are kept. Evidence: 116/6#3, 116/6#5, 116/9#9; docs/reference/config.md:266. Items: X-263.
- **g8-c04.** The rule would say that no daemon reads another workspace's memory, but your own terminal command may read its ratified lessons, and the older hash list is dropped. The later rule replaces the hash list with a direct, checked read. Evidence: 004/5.4#4, 006/7.2#4, 006/7.2#8. Items: X-485.
- **g8-c06.** The rule 'every change is a proposal accepted at the review' would cover agents' changes only; your own keep, teach, promote and ratify commands write directly. Later approved rules give you those commands. Evidence: 004/2.1#10, 004/4.2#5, 108/3#2, 006/7.3#2. Items: X-486.
- **g8-c07.** The rule would set the start budget at six passages and 4,000 characters, as defaults you can change. That is what is built, and no measurement supports a larger number yet. Evidence: 116/13#4; crates/delphi-engine/src/retrieval.rs:321-322,346. Items: Q-366.
- **g8-c09.** The rule would say that a new lesson overlapping an old one stops until you merge them or confirm both stay; an agent's overlapping proposal is refused and names the old rule. The teach command already asks this, and the proposal check already refuses. Evidence: 129/6#4, 129/6#6, 129/16#7, 031/7.1#45; crates/delphi/src/learn_teach.rs:65-78. Items: X-266.
- **g8-c12.** The rule would say that when an agent guesses why you want a lesson, the goal line itself starts with '(guess)' until you confirm or retype it. The rules require the mark but the format has no place for it; plain words need no format change. Evidence: 129/4#8, 129/4#14. Items: Q-378.
- **g8-c14.** The rule 'a lower number never blocks' would cover your private question set only; for the repository's set, a fall over 0.02 must be accepted by changing the baseline file in the same commit. Both approved texts then hold, and updating the file is always possible. Evidence: 140/1.1#4, 140/2.4#5, 140/5#11; dev/kb-eval-baseline.json. Items: X-271.
- **g8-c15.** The rule that no agent sees a report would cover figures about models, overrides and rules only; agents may still see search-quality results. The search-quality text is approved, and the conflicting text is an unapproved draft. Evidence: 081/0#2, 081/1#6, 140/2.6#23, 140/2.3#3. Items: X-272.
- **g8-c16.** The rule would say that a 'solo' test uses one model for the whole team, and that a true single-agent test is needed before comparing a team with one agent. That is what was built and run, and it cannot answer the team question. Evidence: 037/2#4, 037/12#43. Items: X-274.
- **g8-c18.** When a judge does not declare its model, its verdicts would be marked 'not checked for self-judging' in the report. The self-judging rule silently passes in exactly that case. Evidence: 037/12#23; crates/delphi/src/train_judge.rs:315-324. Items: T-185.
- **g8-c20.** The rule would say that Delphi reports when a technique no longer earns its place, and you turn it off. Nothing in the texts gives code this power, and other rules keep such figures advisory. Evidence: 048/5#5, 048/10#3, 081/1#2. Items: Q-385.
- **g8-c21.** The rule would say that the committed search baseline covers keyword search only, so a fall in meaning-based ranking is caught by your own question set, not by the automatic test. The committed file holds keyword numbers only. Evidence: 140/2.4#5; dev/kb-eval-baseline.json. Items: Q-389.
- **g8-c22.** The record would say that loading the search model early was accepted at 94.5 percent, although the target was 95. You decided to choose on the numbers; it is built, and every miss was the cold start that it removes. Evidence: 140/2.5#7, 140/7#7, 140/8#6; tracker/140/E.md. Items: Q-382.
- **g8-c23.** The rule would say that the artifact prompt log keeps your words exactly, except for secrets masked before writing, and the open question about masking is closed. The log is built that way and later rules say so. Evidence: 070/3#2, 070/3#7, 102/3.5#4, 070/9.16#5 (cites artifact.rs:171). Items: X-276.
- **g8-c25.** The rule would say that a long paragraph Delphi saw you type is kept as text, up to 2,000 characters; text it did not see typed is kept only as a hash. The main rule and the config reference both make that exception. Evidence: 102/3.4#3, 102/3.4#6, 102/15#5, 102/16#9; docs/reference/config.md:235. Items: X-500.
- **g8-c26.** The capture log would give one count of excluded files per session, one line for each refused or missing file, and one line when an old copy is evicted. A line for every excluded file would flood the log, and a removed copy should leave a trace; none of this is built. Evidence: 070/9.5#4, 070/9.2#8, 070/9.2#9, 070/9.3#11, 070/9.3#14. Items: Q-394, Q-395.
- **g8-c27.** The rule would keep `after-write` as a separate hook name, limited to the file-writing tools, beside the existing hook for finished subagents. The text already gives the name and the tools, and the existing hook does another job. Evidence: 070/9.13#2; crates/delphi/src/hook_cmd.rs:32-33,99. Items: Q-396.
- **g8-c28.** The fallback change note and the Council's 'what would change this' question would stay unbuilt until their already written measurements are done. Both texts set the measurement as the condition, and I found no result for either. Evidence: 032/7#3, 032/7#5, 084/7#3, 084/10#5; tracker/084/S2 (approved, not built). Items: Q-397, Q-398.
- **g8-c32.** The review rubric would be approved by an update only while your copy equals the release's, and an update would never rewrite your team's copy. This makes the three texts agree and protects your edits. Evidence: 006/3#5, 006/3.7#3, 006/3.7#4, 036/3#2, 036/7#6. Items: X-317.
- **g8-c35.** The rule would say that development builds are signed with the same release key until someone outside installs releases. You decided this, and the development workflow has a signing job. Evidence: 036/8#2, 036/8#3, 036/4#5; .github/workflows/dev.yml:77-104. Items: X-557.
- **g8-c36.** The file listing owners of trusted files would be described as a marker; the list of merge paths that need you at a terminal is the actual control. With one maintainer it cannot bind, as its own text says. Evidence: 036/5#2; AGENTS.md (merge-gates.toml rule). Items: T-244.
- **g8-c42.** A teammate's rules arriving through plain git would be labelled one trust level lower, and would still wait for your approval. Nothing checks a signature on that path; the result for you is the same. Evidence: 007/4#4, 007/4#6. Items: X-563.
- **g8-c43.** Three small sync rules would follow the main trust text: an identical copy is accepted again, a clock may be 5 minutes ahead, and of two duplicate files the one with the smaller id survives. The main text and its tests agree on each, and only single test lines differ. Evidence: 011/3.4#7, 012/10#22, 012/10#7; 011/4.1#3, 011/10#16, 012/10#16; 011/10#31, 012/5.3#10, 012/10#10; crates/delphi-xenia/src/tier.rs header item 3. Items: X-564, X-565, X-566.
- **g8-c44.** The claim that agents cannot read the local copy of a shared store would be limited to agents that have only Delphi's tools; the copy stays outside the workspace. The rule text already says this, but one test and one threat row still promise more. Evidence: 011/3.3#6, 011/10#25, 011/9#20, 012/7#5. Items: T-250.
- **g8-c45.** The rule would say that endorsing a bundle changes only the origin label you see, not its trust level. Every text puts an added bundle at the same level either way. Evidence: 027/4.3#4, 022/3#17, 007/3#10, 012/11#3. Items: Q-519.
- **g8-c47.** If live delegation between installs is ever built, its daily limit would be in tokens. Your rule is tokens, not money. Evidence: 007/2.1#5, 048/2#5. Items: Q-522.
- **g8-c48.** The rule would say that a store's freshness statement is accepted for at most 14 days, and that this cannot be changed yet. The texts call it configurable, but it is a constant with no documented setting. Evidence: 011/4.1#3, 011/4.3#5; crates/delphi-xenia/src/freshness.rs:35; not in docs/reference/config.md. Items: Q-523.
- **g8-c51.** Search data over the size limit would fail when a bundle is packaged, and would be ignored with a note when one is added. The publisher can fix it, and the person adding it can rebuild the data locally. Evidence: 023/8#7, 023/10#16, 023/12#11. Items: X-334.
- **g8-c53.** The rule would say that an organisation's goals are never cut, so the block may exceed its size limit, and that the bundle check warns the author when they are too long. The code already keeps goals and goes over the limit; the warning tells the person who can fix it. Evidence: 026/3.2#9, 026/11.1#5, 023/6.1#2; crates/delphi-engine/src/org_context.rs:86-95,166-190. Items: Q-527.
- **g8-c54.** Approving the redaction report would be described as a step the authoring skill asks for; the enforced approval is the one at publish. No command enforces the first, and publishing is where content leaves. Evidence: 027/2.3#5, 027/2.4#2, 027/6#5, 027/10.2#9. Items: X-337.
- **g8-c55.** The rule would say that Delphi does not put the missing-services report into agent results, without promising that no agent can ever see it. An agent with a shell can run the same commands. Evidence: 027/12#23, 027/12#27; GOVERNANCE.md 5.13. Items: T-256.
- **g8-c56.** The 0.98 match check for shipped search data and the example bundle's thresholds would stay as provisional values until one run with the real model is recorded. Neither has been measured with the real model; a failed match check only causes a local rebuild. Evidence: 027/5.3#3, 027/10.1#12, 027/10.3#10. Items: Q-538, Q-541.
- **g8-c57.** The privacy scan would take member names from the store's member list as well as from your settings, and disputes and endorsement counts would be added to the bundle report later. The text says this moves once the member list exists, and it now does; keeping both sources covers people outside the list. Evidence: 027/10.2#8, 027/10.3#7; crates/delphi/src/bundle_cmd.rs:55-98; crates/delphi-xenia. Items: Q-539.
- **g8-c58.** The dated line that fixes a study's plan in advance would go in that study's own mission folder, not in a spec. The plan file already lives there, and the rewritten rules should hold no dated records. Evidence: 027/7.2#4, 027/10.3#8. Items: Q-540.
- **g8-c59.** Plain `delphi` would open the desktop app when it is installed and there is a display and a terminal, and otherwise `delphi chat`; the installer would report whether the app is present, not the console. The later approved spec says so, and the console is being removed. Evidence: 154/6#6, 059/2#4, 059/2#8, 059/4.3#3, 059/7#3, 059/11#2, 059/3.3#2; AGENTS.md. Items: X-324.
- **g8-c62.** Guided setup would be offered once per launch while no model is set up, not once ever. That matches the later text and the code. Evidence: 059/4.3#3, 059/5#6; crates/delphi/src/start.rs:53,75,90. Items: Q-506.
- **g8-c63.** The list of your tools would skip a missing settings file silently, but note one that exists and cannot be read. Otherwise you cannot tell why a server is missing. Evidence: 038/5#3, 038/7#7; crates/delphi/src/host_caps.rs:214-224,310,708. Items: X-561.
- **g8-c64.** After a Claude Code plugin update, the help would advise restarting the session, and would not claim that a reload is enough. Whether a reload is enough was never checked; a restart is the cautious advice, and the server note already gives it. Evidence: 154/6#7, 154/13#19; crates/delphi/src/connect_cmd.rs:479. Items: Q-512.

## Cleanup (393)

- **g1-f01.** Say that "only the sandbox class may run commands chosen by an agent" is a documented review rule that no test enforces, and use the class name `sandbox`. Evidence: 093/9#3, 093/4#4. Items: X-341.
- **g1-f02.** Limit "Red is always denied" to the deny and policy settings; with the relay setting a Red card that is not a merge is left for the operator. Evidence: 016/3#12; crates/delphi/src/run.rs:247-253. Items: X-6.
- **g1-f03.** Say that the script in an authorized command is always `@snapshot/<path>`, and drop the other two locations. Evidence: 092/3#5; GOVERNANCE.md 5.12. Items: X-107.
- **g1-f04.** Say that only subscription logins can serve an authorized run, because no API key reaches it. Evidence: 092/6#15. Items: X-344.
- **g1-f05.** State the process limit of an authorized command as the current count plus 128; both 512 and 256 are out of date. Evidence: crates/delphi-sandbox/src/authorized.rs:38-45 (PROC_HEADROOM = 128). Items: X-345.
- **g1-f06.** List four permission modes, `default`, `accept-edits`, `shell-auto` and `mission-auto`, and drop the sentence about `auto`, which is no longer a mode. Evidence: crates/delphi-engine/src/approval.rs:50-83; service.rs:8374. Items: X-343.
- **g1-f07.** Remove the two "not in force" remarks on the companion texts; they were approved by name on 2026-12-16. Evidence: 058/24.16#2, 143/11#33, 126/15#41. Items: X-110.
- **g1-f08.** Point the rule on terminal answers to the approvals chapter, which states the current refusal while an unsandboxed program is running. Evidence: 058/28#2, 058/28.2#2; authority/02-approvals-and-cards.md CARD-35. Items: X-111.
- **g1-f09.** Drop "refused" for writes by an untrusted task to normally trusted paths; they are allowed and marked, as the later text says it replaces. Evidence: 145/2.2#5, 001/6C#2. Items: X-348.
- **g1-f10.** Correct the header comment and the `read_untrusted` tool description in the code, which still describe the old approval and trust on yes. Evidence: crates/delphi-engine/src/talk_only.rs:19-22, 444; 058/24.20.2#2. Items: X-352.
- **g1-f11.** Say that real Linux starts, and the environment each method passes, are untested; the tests use stand-in programs. Evidence: 137/6#6; tracker 137/S2b.md lines 17 and 21. Items: Q-2.
- **g1-f12.** State the service start timeout as 15 seconds. Evidence: crates/delphi-core/src/spawn.rs:31. Items: Q-3.
- **g1-f13.** Name the display variables passed to the service: `DISPLAY`, `WAYLAND_DISPLAY` and `XAUTHORITY`. Evidence: crates/delphi-core/src/daemon_env.rs, BASE. Items: Q-5.
- **g1-f14.** State that 4,096 bytes of a hook's output are kept, and that deny hooks run in configuration order until the first one objects. Evidence: crates/delphi-engine/src/hooks.rs:25, 161; hooks_run.rs:14-28. Items: Q-6.
- **g1-f15.** Keep the list of error texts from tools that fail but report success marked as a guess until real output is captured. Evidence: 093/9#10. Items: Q-8.
- **g1-f16.** State that the mail-library security exceptions were extended by the operator to 2027-05-22; the upgrade is still pending. Evidence: deny.toml:28-36; Cargo.lock imap 3.0.0-alpha.15. Items: Q-10.
- **g1-f17.** Keep the rule that the operator's own reading never counts as use in this chapter, marked approved and not built; I found no other spec that carries it. Evidence: 093/7#2, 093/9#12; authority/01-posture-and-invariants.md POST-104. Items: Q-12.
- **g1-f18.** State a card's normal timeout as 600 seconds, set by `approval_timeout_sec`. Evidence: crates/delphi/config.example.toml:214. Items: Q-15.
- **g1-f19.** Define "similar" as the same tool and pattern in the same task and work folder, and "this session" as the same tool and pattern until the Delphi service stops or the grant is revoked. Evidence: crates/delphi-engine/src/approval.rs:12-19, 157, 340-345, 497-507. Items: Q-16.
- **g1-f20.** Mark the live-program check for terminal answers as built. Evidence: crates/delphi-engine/src/taint.rs; exec.rs:852; harness.rs:1873. Items: Q-21.
- **g1-f21.** Mark the rewind rules as not built. Evidence: only method names exist (crates/delphi-core/src/seat.rs, proto.rs); app_ratify.rs:274. Items: Q-22.
- **g1-f22.** State that authorization-request limits are separate: 3 waiting per run, 5 per mission, one new request per 5 minutes per run, plus workspace-wide limits. Evidence: crates/delphi-engine/src/authorization.rs:31-33, 498-560. Items: Q-28.
- **g1-f23.** State that a command with symbolic paths is always retyped, and that a request at the `internal_empirical` trust level or higher without them needs only the code; the same holds for a record made without a request. Evidence: crates/delphi/src/test_cmd.rs:386-393. Items: Q-29.
- **g1-f24.** Say that matching commands no longer write the trial log or its `would_use` event; other Red cards are only logged as not matching, so the unused parts can be removed. Evidence: crates/delphi-engine/src/engine.rs:4089-4094, 4147-4149. Items: Q-30.
- **g1-f25.** Record that I found no evidence of the acceptance run from the operator's own terminal, so it stays an open check. Evidence: 092/6#7, 092/10#3; tracker 092/S2.md. Items: Q-31.
- **g1-f26.** Mark three things as not complete: the proven-hook check, the architect's card-free spec route, and the reader's answer reaching the chat turn. Evidence: tracker 058/A12-S5.md (not-built); no tracker files for 126 A2-S2, A2-S4 or 058 E6-S2; talk_only.rs:16-24. Items: Q-33, Q-34, Q-35.
- **g1-f27.** Add the findings folders to the list of places that default to the lowest trust level. Evidence: crates/delphi-core/src/provenance.rs:146. Items: Q-39.
- **g1-f28.** State that the amendments on trusted senders, protected spec writes and the span lock are all approved; approval does not mean built. Evidence: specs/145:244; specs/126:253; specs/020:181. Items: Q-46.
- **g1-f29.** State that the `deny` and `allow` settings hold back library-private entries only, not the personal, internal or confidential marks. Evidence: crates/delphi-adapter/src/config.rs:1628-1639; crates/delphi-engine/src/egress.rs:215-228. Items: Q-51.
- **g1-f30.** State the order of the visible label: confidential, private, library-private, internal, text-held. Evidence: crates/delphi-engine/src/label.rs:86-94. Items: Q-57.
- **g1-f31.** State the total limit on quoted text from one held source: 1,200 characters or a tenth of the source, whichever is less, with at most 300 in one run. Evidence: crates/delphi-engine/src/held_text.rs:32-36, 112-115. Items: Q-58.
- **g2-f01.** Remove the banner that calls the 'who writes what' amendment proposed; it was approved on 2026-12-16. Evidence: specs/107 line 20 against lines 760 to 762 (PR #1266). Items: X-16.
- **g2-f02.** Take skill names out of the roles chapter and point to the generated skills catalog. Evidence: 063/4.1#8, 063/4.8#3, 067/5#8; skills/CATALOG.md lines 124 and 177 (SWOT and persona-simulation were replaced). Items: X-117.
- **g2-f03.** Say that bundle groups, registry entries and search are built, and that role extensions are not. Evidence: 041/0#2; crates/delphi-engine/src/agent_registry.rs; config.example.toml lines 88 to 91; no 'extends' in crates/delphi-bundle/src/manifest.rs. Items: X-119.
- **g2-f04.** Mark the role-extension example 'not built' and say that bundle validation refuses the table today. Evidence: 041/5.1#2; crates/delphi-bundle/src/manifest.rs. Items: X-356.
- **g2-f05.** Remove the auth_guide call from the diagram; the tool takes action_type with five fixed values. Evidence: 069/3#3, 069/5.2#3; tools.rs classify_propose_admin_action. Items: X-357.
- **g2-f06.** State the role-guidance limit once as 4 KiB per role across all bundles, marked not built; the code still uses 2 KiB. Evidence: 041/2#5 (describes the older state), 041/5.3#2; crates/delphi-engine/src/bundle_load.rs line 479 (2048 byte cap). Items: X-358.
- **g2-f07.** Delete the old enabled = [...] line from the example config; it has no effect beside the interactive list. Evidence: 063/1#2; config.example.toml lines 61 and 62; boot.rs lines 360 to 372 and 1286. Items: X-359.
- **g2-f08.** State the measured role colours: validator green #22c55e and messenger lime #84cc16. Evidence: 087/3.3#3 (leaves exact values to the contrast test); avatar.rs, as read by the writer. Items: X-136.
- **g2-f09.** Correct the builder's mascot mouth to the anvil shape that the code draws. Evidence: 087/10#4; crates/delphi/src/avatar.rs lines 94 and 96. Items: X-366.
- **g2-f10.** Name both ASCII badge switches as final: DELPHI_ASCII_BADGES=1 and [mcp] badge_ascii. Evidence: 087/6.2#2; crates/delphi-core/src/ascii_badge.rs; docs/reference/config.md. Items: X-370.
- **g2-f11.** Use the pool's own face in the one-off agent example. Evidence: 087/4.3#5, 087/4.1#39. Items: X-372.
- **g2-f12.** Say that a Level 2 chain has 2 to 3 steps. Evidence: 003/2#6; 077/3.1#7 lists three roles. Items: X-363.
- **g2-f13.** Remove the orchestrator chapter's own form of the identity line and point to the identity chapter: badge, name, then role and 'via delphi' in parentheses. Evidence: 087/5.3#3, 077/3.1#10. Items: X-365.
- **g2-f14.** Record the librarian's chosen display name in the Greek theme's notes until the role is built, since the chapters may not use theme names. Evidence: 013/8#3, 013/8#5. Items: Q-62.
- **g2-f15.** Mark the collaboration measures and the single push-back as built in code; no display for the measures was found. Evidence: crates/delphi-engine/src/collaboration.rs; engine.rs lines 4453 to 4467. Items: Q-64.
- **g2-f16.** Add dispatch_when, persona_core and default_tier to the role-file contract, with persona_core described in the identity chapter. Evidence: agents/administrator/AGENT.md frontmatter; crates/delphi/src/lint.rs line 1440; 001/6G.1#11. Items: Q-67.
- **g2-f17.** Add the validator to the listed role ids, and say that most execute names are labels only, as the generated reference does. Evidence: 001/2.1#2, 001/2.2#2; mcp_packs.rs ExecuteName ('offered by role id, not by this name'); docs/reference/execute-names.md. Items: Q-68.
- **g2-f18.** State the 'no specialist found' cut-off as 0.25: the highest value at which word matching alone still met the recall bars. Evidence: 041/4.2#4, 041/12#4 (bars 0.90 and 0.95); crates/delphi-engine/src/agent_registry.rs lines 24 to 26. Items: Q-85.
- **g2-f19.** Give the escalated agent's face as x_x, a still face. Evidence: 005a/7#6; crates/delphi/src/avatar.rs lines 46 and 341. Items: Q-91.
- **g2-f20.** Say that a sender with no adopted role is stored as 'host' and shown as 'role unknown'. Evidence: crates/delphi-core/src/messenger.rs HOST_ROLE; session_messages/store.rs line 663; provenance.rs lines 77 to 82. Items: Q-103.
- **g2-f21.** Add the base tool lists of all workers to the worker-reach chapter, taken from the current worker lists in code. Evidence: 126 section 3; crates/delphi-engine/src/mcp_hosts.rs worker_tools (line 628). Items: Q-110.
- **g2-f22.** Mark the architect's larger rethink 'approved, not built' until its text is added to the spec-authoring skill. Evidence: 124/20.7#5, 124/20.7#8; agents/architect/AGENT.md line 48; no such text in skills/. Items: X-124.
- **g2-f23.** List four on-demand skills, adding load-aware-scheduling. Evidence: crates/delphi/src/lint.rs line 824 ON_DEMAND_SKILLS. Items: X-360.
- **g2-f24.** Say that the strategist's worker holds the three research tools and record_finding beyond the read tools. Evidence: 124/16.2#2; crates/delphi-engine/src/mcp_hosts.rs lines 638 to 641 (every role gains record_finding). Items: X-361.
- **g2-f25.** Say that the 'untested abstraction' guard is a checklist in the skill's text, not a check in code. Evidence: 124/7#6; skills/divergent-options/SKILL.md lines 53 to 56. Items: Q-75.
- **g2-f26.** Say that the investigator's fast-triage profile sets only its thinking budget, and that its tier and turn limit are set separately. Evidence: agents/investigator/AGENT.md lines 7 and 8; 158/2#4 covers the separate mismatch in the model class file. Items: Q-76.
- **g2-f27.** Move the three rules on empty research results to the research chapter, beside the other 18 words. Evidence: 124/19#2. Items: Q-77.
- **g2-f28.** Say that the project-folder amendment the message tools waited for is approved (2026-12-21) and its slice is recorded as built. Evidence: 001/6H.10#6, 001/6H.18#2; specs/062 section 3.3.3; missions/2026-10-23-foundational-design/tracker/062/S14.md. Items: X-140.
- **g2-f29.** Say that the outside-message counter is read from the store, and that no write waits for it or fails because of it. Evidence: 001/6H.6#8; crates/delphi-engine/src/session_messages/store.rs lines 396 and 487. Items: X-373.
- **g2-f30.** Drop the old wording that records carry 'after messages'; they carry the writer, and that line is worked out when shown. Evidence: 001/6H.12#24, 001/6H.6#8, 001/6H.6#9. Items: X-374.
- **g2-f31.** Use one test for an agy subagent everywhere: a conversation id that differs from the root id, or no root id. Evidence: 001/6H.6#44 (verified on the agy CLI), 001/6H.13#11. Items: X-375.
- **g2-f32.** Remove the count of hook events here and point to the hooks chapter; the code has seven today. Evidence: crates/delphi-engine/src/host_hooks.rs line 28. Items: X-376.
- **g3-f01.** Mark the project-pointer change as approved on 2026-12-16, with its first part built and the pointer part not recorded as built. Evidence: specs/062 section 3.3.1 as quoted in the item; 062/11#17, 062/11#18; 148/3#2; tracker/062/S13a.md (built); no S13b file. Items: X-21.
- **g3-f02.** Let the identity chapter own the signature text, which is now `(role, via delphi)`. Evidence: docs/guides/using-delphi-from-other-tools.md as quoted; the line served by get_agent; 072/3.1#3. Items: X-381.
- **g3-f03.** Say that a help request returns a help_id, not a handoff id. Evidence: 062/6.2#2 (amended) against 062/15#4. Items: X-382.
- **g3-f04.** Say that answered_by names the author of the answer; the roles consulted are listed separately. Evidence: 062/6.4#5, the later amendment, against 062/6.2#2. Items: X-383.
- **g3-f05.** Remove the two banners that still call the 2026-12-16 connect amendment proposed. Evidence: 074/14#2 against 074/10.2#2, 074/12.4#2. Items: X-387.
- **g3-f06.** Record that the Copilot release comparison was proven on Copilot CLI 1.0.123, and drop the waiting condition. Evidence: mcp_check.rs line 418; 074/12.1#6, 074/12.6#11. Items: X-388.
- **g3-f07.** Add the Antigravity plugin folder and its SVG logo to the layout table. Evidence: ecosystem/agy/delphi; ecosystem/README.md line 29; 071/3#7, 071/3#8. Items: X-389.
- **g3-f08.** Say that ~/.claude/local is searched for Claude Code only. Evidence: connect_cmd.rs lines 231, 247, 270. Items: X-390.
- **g3-f09.** Use one form for the Codex plugin source in all printed text; both were run, and `--ref` is the later one. Evidence: 074/10.5#6, 074/12.6#3; connect_cmd.rs line 289; mcp_hosts.rs line 189. Items: X-391.
- **g3-f10.** Drop the old Copilot finding: a folder writable only by the Mac admin group now passes with a printed caution. Evidence: connect_cmd.rs lines 308-356; 074/13.2#7; tracker/074/U3e.md (built); older text 074/9#7. Items: X-154.
- **g3-f11.** Use `jessevondoom/delphi#stable` as the Copilot plugin source. Evidence: mcp_hosts.rs line 187; connect_run.rs test at line 1057; docs guide line 48; older text 074/9#4. Items: X-155.
- **g3-f12.** Say that dev/hosts/agy.sh only validates the plugin; it has no live check. Evidence: dev/hosts/agy.sh, read in full. Items: X-158.
- **g3-f13.** Drop the repository rules from the list of what Antigravity's rules file holds. Evidence: host_install.rs delphi_md, read in full; 147/2.4#7. Items: X-393.
- **g3-f14.** Say that AGENTS.md merges on the operator's words in chat, not only at a terminal. Evidence: merge-gates.toml (header and list); 094/20.4#3. Items: X-161.
- **g3-f15.** Take the size figures from the test constants (orchestrator 27,555, architect 21,503) and keep none in the text. Evidence: pack_size_tests.rs lines 14-40. Items: X-395.
- **g3-f16.** Record that the pre-tool hook matches Bash and WebFetch. Evidence: ecosystem/claude-code/delphi/hooks/hooks.json line 19; 098/20.11#18. Items: X-396.
- **g3-f17.** Say that a hook writes only its own small per-session files and its trigger cache. Evidence: 105/1.1#2; 106/15.4#5, 105/15.1#4, 105/15.2#5, 105/15.2#7. Items: X-397.
- **g3-f18.** Remove "nothing is built" from the prompt-budget and heard-seat rules; all six slices are recorded as built, the ceiling probe included. Evidence: tracker/131/S1.md to S6.md; council.rs lines 931-977; conformance.rs lines 87-156. Items: X-420.
- **g3-f19.** Correct the code comments that say a decline is never read by a decision: it makes a seat not heard, which can end a Council. Evidence: refusal.rs lines 1-6 and council.rs line 1069 against council.rs lines 931-977; 131/3.4#4. Items: X-421.
- **g3-f20.** Name lint_artifact in place of the missing lint_spec.py script. Evidence: council.rs line 1211; no lint_spec.py in the repository; 003/4.1#7. Items: X-422.
- **g3-f21.** Add that with three or more usable model families, seats are spread across them unless the operator chose two. Evidence: council.rs lines 156-178 and 1915; lock.rs line 55. Items: X-423.
- **g3-f22.** Add convening and cancelled to the list of Council states. Evidence: host_rpc.rs lines 1123-1146; service.rs line 2030. Items: X-424.
- **g3-f23.** State the late-reading exception once: a late final reading may clear an unknown charge and may only raise the amount. Evidence: 104/14#46, 104/14#52, 104/14#88; the chapter's PANEL-89 already says so. Items: X-191.
- **g3-f24.** Say that ask_family takes a strategist or red-team seat, and that a Claude CLI seat which passed its probe may read files on its first attempt. Evidence: mcp_host.rs ask_family schema, lines 948-975; config.example.toml line 173. Items: X-193.
- **g3-f25.** Drop the sentence about 16 Copilot launches at once; only one may be unsettled at a time. Evidence: 104/14#44 (later revision) against 104/14#30. Items: X-425.
- **g3-f26.** Drop the test that merges equal dissent items; the record stays word for word and only the card groups them. Evidence: 086/8#6 against 086/4.2#2, 086/12#4. Items: X-426.
- **g3-f27.** List request_review with ask_family and Panel seats under standing permission. Evidence: 104/14#18 against 104/5#6. Items: X-428.
- **g3-f28.** Say that the operator profile is left out of host packs and that no setting to include it exists yet. Evidence: mcp_packs.rs line 546 (kept for a later opt-in); 062/4.2#7, 062/12#10. Items: Q-123.
- **g3-f29.** Say that operator/<host>-installed.json is the record for hosts whose files Delphi writes, and delivery-manifest.json is for plugin hosts, where it is still switched off. Evidence: host_install.rs refresh_owned; delivery_manifest.rs; connect_cmd.rs delivery_input rows; 074/12.3#7, 074/14#18. Items: Q-135.
- **g3-f30.** State the snapshot limits: 4,096 entries and 64 MiB. Evidence: host_payload.rs line 77. Items: Q-137.
- **g3-f31.** Remove the open condition about a plugin folder with no manifest; a later decision in the same text closes it. Evidence: 074/14#3, items D5 and V4. Items: Q-138.
- **g3-f32.** State the current removal phrase, REMOVE <host> <plan-hash>, unless the consent decision replaces it. Evidence: connect_run.rs line 943. Items: Q-139.
- **g3-f33.** State the exit codes: 2 for a refusal, 1 for a failure or partial result. Evidence: connect_cmd.rs lines 615-815; the item's reading of the final branch at line 815. Items: Q-140.
- **g3-f34.** State that connect waits 10 seconds for its lock and then refuses. Evidence: connect_run.rs line 423. Items: Q-141.
- **g3-f35.** Say that a Codex refresh rewrites only files in Delphi's own install record; the server entry in config.toml is reported, not rewritten. Evidence: host_install.rs refresh_owned (line 1679) and lines 1839-1843; 074/12.3#8, 074/12.3#11. Items: Q-144.
- **g3-f36.** State what gives way when the brief is too long: whole lines that do not fit are skipped, the pointer stays if it fits, and project lines are cut and then dropped. Evidence: host_hooks.rs lines 476-480 (assemble). Items: Q-161.
- **g3-f37.** State how long a ceiling-probe record is trusted by pointing to the gate record's constant. Evidence: conformance.rs line 20 (TTL_SECS = GATE_TTL_SECS) and test at line 553. Items: Q-225.
- **g3-f38.** State that an abandoned Panel is dropped after six hours and that 32 may be open on one machine. Evidence: council_panel.rs lines 16 and 38; service.rs lines 2109-2113. Items: Q-229.
- **g3-f39.** Point to docs/reference/host-subagents.md for host results: Claude Code, Copilot and Codex show partly verified results from 2026-11-07. The fixed "not yet verified" sentence does not read that file. Evidence: docs/reference/host-subagents.md (first three hosts read); mcp_hosts.rs line 284. Items: Q-232.
- **g3-f40.** State that preflight fails a pull request with no spec named, unless it is only Markdown or a small exempt change. Evidence: forge_preflight.rs lines 286-291; merge/check.rs line 120. Items: Q-165.
- **g4-f01.** Say that the persona slot is empty by default and is filled as the 'persona' setting says, up to 400 characters. Evidence: 002/2#3; docs/reference/config.md:20; crates/delphi-engine/src/persona.rs:27. Items: X-163.
- **g4-f02.** Say that live usage meters exist and can order seats when the quota setting allows it, and that automatic assignment treats a seat as nearly spent when you marked it so or it was recently throttled. Evidence: 056/10#3; docs/reference/config.md:126; crates/delphi-engine/src/assign.rs:174-175, 199. Items: X-164, Q-171.
- **g4-f03.** Say that the shipped role table sets the preferred class: quick for investigator and scout, steady for roles not listed. Evidence: 056/3.2#3; crates/delphi-engine/src/model_classes.toml:50-94. Items: X-165.
- **g4-f04.** Name the routing event model.assigned, with fields class, floor and evidence; drop scaling_rationale. Evidence: 056/3.1#6; crates/delphi-engine/src/engine.rs:2687. Items: X-400.
- **g4-f05.** Use homogeneous_retry for a build retry and 'Homogeneous (low diversity)' for a Council. Evidence: 002/4#12, 002/4.1#28, 056/10#3; crates/delphi-engine/src/build.rs:197; council.rs:1040, 1143. Items: X-403.
- **g4-f06.** State the retry limit for a busy provider: 60 seconds in total, then failover. Evidence: 002/3.1#6; crates/delphi-adapter/src/http.rs:205. Items: Q-167.
- **g4-f07.** Mark the ratified effort ceiling per kind of task as not built; no such setting was found. Evidence: 056/3.2#2, 056/7#4; no effort ceiling key found in crates/*/src or model_classes.toml. Items: Q-169.
- **g4-f08.** Say that the OpenAI Responses format is still not built and is deferred; OpenAI-style services use the compatible chat format. Evidence: 002/2.1#2; tracker 046/S6 deferred; no Responses code in crates/*/src. Items: Q-174.
- **g4-f09.** Use one incomplete-row count in each unit and separate unit and credit counts in each group, and list callers in the group's 'initiators' field. Evidence: 149/10.2#2, 149/10.2#4; crates/delphi-engine/src/spend.rs:140, 173-191. Items: X-404, Q-186.
- **g4-f10.** Say that remaining quota is always shown beside each seat, and that the setting changes only the order. Evidence: 149/4#12, 149/5#3; docs/reference/config.md:126; crates/delphi-engine/src/carrier_plan.rs:221. Items: X-406.
- **g4-f11.** Remove the test case with an estimate of 89 and the row limit reached at 100; it cannot happen. Evidence: 149/10.9#25, 149/10.5#7, 149/10.5#18. Items: X-407.
- **g4-f12.** State that the live Copilot session check has not been run and only the first part of the spending reader is built. Evidence: 149/10.8#5, 149/10.11#12; tracker 149/S1. Items: Q-183.
- **g4-f13.** Describe connectors as shipped: login and identity names, three tool classes (read, draft, write), 30 calls a minute and 20,000 characters a result by default. Evidence: 010/3#3, 010/3#4, 010/6#4; crates/delphi-adapter/src/config.rs:141-200; config.example.toml:705-726. Items: X-38, X-172, Q-197.
- **g4-f14.** Remove the sentence that says moving from a CLI to an API account within one run is not built. Evidence: 009/7B#12, 009/7B#15; crates/delphi-engine/src/engine.rs:2124, 2135. Items: X-169.
- **g4-f15.** Say that '--permission-prompt-tool stdio' turns on Claude's approval link. Evidence: 009/7B#5, 009/7B#6, 002/5#5. Items: X-409.
- **g4-f16.** Remove the old statement that Delphi will not act as a tool server for other tools; it does. Evidence: 010/1#5, 010/11#2, 020/1.1#2; crates/delphi-engine/src/mcp_host.rs. Items: X-411.
- **g4-f17.** For a Gemini-CLI builder, say that commands go through Delphi's command tool and rules, and that file edits follow your approval mode, so 'accept-edits' raises no card. Evidence: 020/8.7#4, 009/7#2; crates/delphi-engine/src/harness_run.rs harness_decide 'Write' arm (broker.need, WorktreeEdit); approval.rs:333. Items: X-412, T-96.
- **g4-f18.** State that connector support is built but has never been run against the real services, and that Google, Slack and Zoom are unproven. Evidence: 010/9#2, 010/10#3; README.md:282. Items: Q-189.
- **g4-f19.** State the idle stop as 300 seconds by default and 900 for the Gemini CLI, adjustable from 60 to 1,800. Evidence: 009/7B#15; crates/delphi-engine/src/engine.rs:258; harness_opts.rs:17-27; config.example.toml:697. Items: Q-193.
- **g4-f20.** Say that a project with its own .agents folder cannot be built with the Gemini CLI and that the task must use another account. Evidence: 020/8.7#5; crates/delphi-engine/src/harness_run.rs:876-877. Items: Q-194.
- **g4-f21.** Mark the JSON-in-text fallback and the full account test as built. Evidence: 132/0#2, 046/0#4; tracker 132/C5, 132/C6 (PR 852). Items: X-41.
- **g4-f22.** Take the state of each CLI option from the committed coverage lists, including the labels used, planned and operator-only, and correct the stale Codex and Copilot rows. Evidence: 046/1#2, 046/3.1#6, 046/3.1#7, 046/3.1#22, 051/2.2#11, 047/2.2#5; crates/delphi-engine/coverage/*.cov. Items: X-175, X-413, X-414, X-415.
- **g4-f23.** Record that the live re-test of 2026-11-21 passed: Copilot's deny rules stop reads in the temporary folder, so the fallback was not needed. Evidence: 132/17.2#3, 132/17.3#3; tracker 132/C10. Items: Q-199.
- **g4-f24.** State that a CLI test result is valid for 14 days and only for the tested version. Evidence: 132/4.1#6; crates/delphi-engine/src/capabilities.rs:84; conformance.rs:20. Items: Q-201.
- **g4-f25.** State that Copilot request fractions are kept as whole thousandths. Evidence: 132/6.4#2; crates/delphi-engine/src/harness_run.rs:67-69. Items: Q-203.
- **g4-f26.** Add the recorded reasons for the refused options: they reach outside the run, load other code, or change your own settings. Evidence: 046/3.1#21, 051/2.2#27; coverage/claude.cov:38; coverage/copilot.cov:53. Items: Q-207.
- **g4-f27.** Add launch, empty and provider to the listed causes of a daemon notice. Evidence: 143/2.7#2, 143/2.2#16; crates/delphi-engine/src/summary.rs:215-236. Items: X-178.
- **g4-f28.** Remove the wording about version checks at start; tools are only looked up, not run. Evidence: 045/3#6, 045/4#2; the writer read loopctl.rs. Items: X-416.
- **g4-f29.** Say that background limits are per login, not per endpoint, and that a notice appears once per cause a day across all jobs. Evidence: 143/2.3#9, 143/2.3#10, 143/8#8, 143/2.7#4, 143/5#19, 143/6.1#7; docs/reference/config.md:52. Items: X-417, X-418.
- **g4-f30.** Say that all three safeguard parts must be merged before repeats can be skipped. Evidence: 058/25.2#28, 058/25.4#8. Items: X-419.
- **g4-f31.** State that in the app starting a new session needs the 'control' permission and viewing its context needs 'private'. Evidence: 030/3#3, 030/6#4; crates/delphi/tests/app_grants.toml:129-174. Items: Q-210.
- **g4-f32.** Name the trimming settings, state that the last 6 turns are kept, and describe the fall from whole turns to one line to a count using the code's budget split. Evidence: 049/8#3, 030/4.2#4, 045/3#7; crates/delphi-engine/src/loopctl.rs:37-51; ctxhist.rs:26; session.rs preamble. Items: Q-211, Q-217.
- **g4-f33.** Mark the separate sign-in folder as not built, since the token method works, and point to the code's list of instruction file names. Evidence: 143/2.2#12, 143/7#4, 143/7#5; no bridge-login in harness_single.rs or crates/delphi/src; tracker 143/E. Items: Q-212, Q-213.
- **g4-f34.** Update build state: app job buttons are built; 'sessions summarize' is not; progressive tools, family notes, trace review, context breakdown and result handles are deferred. Evidence: tracker 143/F, 143/F3, 045/H5, 045/H7, 045/H8, 049/CX3, 049/CX4. Items: Q-215, Q-216.
- **g4-f35.** Use the code's list of read methods for the watcher: it has kb.get and not observe.diff. Evidence: 005/2.1#13; crates/delphi-core/src/server.rs:42. Items: X-283.
- **g4-f36.** State five daemon sockets, 15 seconds for the normal start and 5 seconds for the direct path. Evidence: 005/2.1#6, 005/2.1#13, 136/2#3; crates/delphi-core/src/spawn.rs:26, 31. Items: X-509, X-510.
- **g4-f37.** Change the refused console's advice to 'or use the desktop app', since the app can also send messages. Evidence: 136/3.2#55, 136/13.1#7; crates/delphi-core/src/seat.rs:231. Items: X-511.
- **g4-f38.** Take the console rules from the code: a takeover that carries an old session number is refused as 'seat lost', and the two method lists are fixed there. Evidence: 136/3.2#27, 136/3.2#30, 136/12.2#3; crates/delphi-core/src/seat.rs:18-37, 163-185. Items: Q-411, Q-413.
- **g4-f39.** State that the watcher's greeting still has no daemon id, so the process number is matched, and add the update and restart fields to the presence table. Evidence: 130/2#3, 130/2#6; crates/delphi-core/src/server.rs:765, 795; app/src-tauri/src/locate.rs hello_matches; presence.rs:31-35. Items: Q-415, Q-418.
- **g4-f40.** Name the session record as the source of the fallback owner, add --workspace to the long relink usage, use 'delphi project list', and point the health line to its new chapter instead of '§17'. Evidence: 062/3.3.1#73, 062/3.3.1#76, 058/23.3.2#2, 058/23.7#20, 062/3.3.3#40, 058/8#5, 062/3.3.1#171. Items: X-505, X-506, X-507, Q-407.
- **g4-f41.** Say that the in-app consent amendment is approved (2026-12-16) and includes enrolling the consent credential. Evidence: specs/120 line 385 ('approve specs … 120-A2 (#1270), …'); 062/3.3.1#192. Items: Q-401.
- **g4-f42.** State that a folder held because of a broken identity file is stamped 'held:' with an empty id. Evidence: 058/23.2#25, 058/23.3.1#4; crates/delphi-engine/src/scope.rs:713. Items: Q-403.
- **g4-f43.** Define 'part 5' as the work that ties each call to its project, protects old results and adds the per-method table; switching projects through the host's folders waits for it. Evidence: 062/3.3.2#13, 062/3.3.2#16; tracker 062/S13a.md:23. Items: Q-408.
- **g5-f01.** Tell agents to read specs with the show command or its tool, not by opening the compiled file, so the read is counted and stale files are refused. Evidence: 088/10.2#3; AGENTS.md, Entry points. Items: X-195.
- **g5-f02.** Say that the compile removes output files with no source, and only the check mode reports them as errors. Evidence: 088/2#8, 088/14.2#5, 088/15#3 against 088/4.3#2. Items: X-430.
- **g5-f03.** Say that only the specs commands, their tool versions and the page renderer read the compiled files. Evidence: 088/2#7, 088/8#11, 088/10.3#2, 088/13.2#3. Items: X-431.
- **g5-f04.** Remove the tier column from the description of the index. Evidence: 088/5#3; crates/delphi/src/spec_views.rs:80. Items: X-432.
- **g5-f05.** List the governed paths as the code has them: specs, memory, agents, skills, themes, context/heuristics, and the files GOVERNANCE, SPEC, REVIEW, AGENTS, CLAUDE, GEMINI, HEURISTICS and .github/copilot-instructions. Evidence: crates/delphi-core/src/artifact.rs:26-27. Items: Q-240.
- **g5-f06.** Say that the builder never writes, rewords or approves a spec, but may ask the daemon to commit the architect's exact text. Evidence: GOVERNANCE.md 1.4; agents/builder/AGENT.md section 2 item 6; 134/2.1#5. Items: X-433.
- **g5-f07.** Say that when another family than the one asked answered, the seat counts as unanswered and its text is withheld; the substitution flag is only a detail of that result. Correct the tool description to match. Evidence: 135/21#27; crates/delphi-engine/src/service.rs:2357-2358 and 16217-16235. Items: X-47.
- **g5-f08.** Say that ask-family seats lose read tools when the tool's version changes, while branch reviewers keep them for 5 days. The operator chose this split on 2026-12-19. Evidence: tracker/135/A8-S1b.md decision 1; crates/delphi-engine/src/forge_tools.rs:667-671. Items: X-199.
- **g5-f09.** Correct the branch review tool's description: the reviewer may have read tools, and the answer already says which ones ran. Evidence: crates/delphi-engine/src/mcp_host.rs:977 against service.rs:2747-2761; 135/14.7#3. Items: X-200.
- **g5-f10.** Say that a reviewer's edits and shell calls are always refused; the approval route applies only to future writer seats. Evidence: 135/14.7#5; tracker/135/A8-S1b.md (AC-A8-6); the item's reading of forge_tools.rs. Items: X-201.
- **g5-f11.** Say that read tools are the default for ask-family seats and drop the older 'no tools offered' test for seats that read. Evidence: 135/21#8, 135/21#12 (operator, 2026-12-18) against 153/12.3#3. Items: X-435.
- **g5-f12.** Add that a tool version that fails its test is tried once more after 24 hours, and that three undecided tests also end read access. Evidence: crates/delphi-engine/src/forge_tools.rs:28-31. Items: X-436.
- **g5-f13.** Say that the working directory is sent by Delphi's connection and is not an argument of the review tool. Evidence: 135/6.1#4; crates/delphi-engine/src/mcp_host.rs:977. Items: X-437.
- **g5-f14.** Say that a reviewer whose model is not reported or not in the family table earns no credit as another family. This covers agy too, if it reports none. Evidence: 135/21#27; crates/delphi-engine/src/ask_seat.rs:432-433; service.rs:16206-16212. Items: Q-258, Q-261.
- **g5-f15.** Add the two app permission files to the list of paths that need your terminal; the committed list already has them, on your decision of 2026-12-11. Evidence: merge-gates.toml. Items: X-48.
- **g5-f16.** Remove the slice tracker from the list of conflicts that the refresh command settles by itself. Evidence: crates/delphi/src/merge/refresh.rs:10-11 and 454-456. Items: X-204.
- **g5-f17.** Say that a normal pull request needs the queue label, and one that changes merge controls never has it and is merged by you directly. Evidence: crates/delphi/src/merge/check.rs:152-153; merge/wait.rs:72-77. Items: X-205.
- **g5-f18.** Say that automatic merging stops after two errors in a row; nothing resumes it. Evidence: 094/3.5#3, 094/7#5; crates/delphi/src/merge/auto_tests.rs:144-152. Items: X-440.
- **g5-f19.** Say that a conflicting pull request in a slice merge is refused, not refreshed; after someone refreshes it, all checks run again. Evidence: crates/delphi/src/merge/mod.rs:265-353 (no refresh step in this path). Items: Q-266.
- **g5-f20.** State the quote check: not empty, at most 2,000 characters, no control characters, and the pull request number present as its own number. Evidence: crates/delphi/src/merge/approve.rs:61-78. Items: Q-267.
- **g5-f21.** Say that cleanup keeps and reports a branch that another open pull request uses as its base; it does not redirect that pull request. Evidence: crates/delphi/src/merge/cleanup.rs:13-14. Items: Q-268.
- **g5-f22.** Say that cleaning up all merged branches only prints its plan until --yes is added. Evidence: crates/delphi/src/merge/cleanup.rs:326 and 344. Items: Q-269.
- **g5-f23.** State the size limit of a slice merge as exactly 1,200 changed lines, not counting compiled files, the reference docs, tracker files, snapshots and lock files. Evidence: crates/delphi/src/merge/slices.rs:21, 346-358 and 514-517. Items: Q-271.
- **g5-f24.** Say that Delphi always makes a merge commit, and remove the setting that claims to change this; I found no such key in the config files searched. Evidence: crates/delphi/src/merge/forge.rs:134-135; 094/13.6#3; docs/reference/config.md and config.example.toml searched. Items: Q-272.
- **g5-f25.** Remove the claim that a build slot records its target folder. A cache is kept if the slot's text mentions it, if a process uses it, or if it changed in the last 24 hours. Evidence: crates/delphi/src/forge_clean.rs:834-849; 135/19.4#3, 135/23.2.3#5. Items: X-221.
- **g5-f26.** Say that the holder name decides ownership only for an entry with no recorded session; otherwise it is just a label. Evidence: crates/delphi/src/forge_heavy.rs:441 and 456. Items: X-452.
- **g5-f27.** Use the code's warning line for a forced start, 'recorded over the slot admission with --force'. Evidence: crates/delphi/src/forge_heavy_tests.rs:95. Items: X-453.
- **g5-f28.** Say that each removable worktree gets one printed line and that no branch is deleted. Evidence: 135/24.3#8, 135/24.9#9; crates/delphi/src/forge_clean.rs check_line. Items: X-454.
- **g5-f29.** Name the setting that gives the place of the old hand-kept slots file, [forge] legacy_slots_file; when it is not set, nothing is read. Evidence: crates/delphi/src/forge_slots.rs:73-75 and 143-144. Items: Q-290.
- **g5-f30.** Say that when the load cannot be read, no new cargo run may start. Evidence: crates/delphi/src/forge_slots.rs:198-204. Items: Q-291.
- **g5-f31.** Say that when the process list cannot be read at all, the slot commands change nothing and exit with code 4. I relied on the writer's reading for the exit code. Evidence: item Q-292; 135/23.2.3#68. Items: Q-292.
- **g5-f32.** Give the exact reasons shown for a kept cache: 'modified N min ago' and 'live slot'. Evidence: crates/delphi/src/forge_clean.rs:835 and 847. Items: Q-294.
- **g5-f33.** Print the GitHub ruleset command with the strict setting off. The live setting is off, and the old text would turn it back on. Evidence: 094/20.3#15; live ruleset 25768711 read on 2026-12-22. Items: X-207.
- **g5-f34.** Add the app job to the CI table as always required, with its steps skipped on the fast path, and add it to the gate script's self-test. Evidence: .github/workflows/ci.yml:608-657 and 945; .github/scripts/ci_gate.sh self_test. Items: X-208.
- **g5-f35.** Say that CI retries a failed test once by itself, and that rerunning the whole job after that is a person's choice, made after reading the failure. Evidence: 125/10.2#2, 135/15.4#7. Items: X-209.
- **g5-f36.** Say that the 'why did CI fail' command counts random failures only on main and this pull request, while the separate script covers all recent runs. Evidence: 135/15.4#7, 125/10.2#4, 125/10.8#5. Items: X-442.
- **g5-f37.** Remove the statement that the final CI job checks out no code; it checks out only its scripts folder. Evidence: .github/workflows/ci.yml:951; 094/20.3#4. Items: X-443.
- **g5-f38.** Give the test report cache path with the attempt number, ci/junit/<run>/<attempt>/. Evidence: crates/delphi/src/ci_why.rs, header comment. Items: X-444.
- **g5-f39.** Say that a real failure decides the result even when another test passed on its retry, and that a run whose only oddity is such a retry is green. Evidence: crates/delphi/src/ci_why.rs:271, 408-414 and 431-433. Items: Q-274.
- **g5-f40.** List what each CI job runs, taken from the workflow file (for example, lint runs Clippy, the repository lint and four data or script checks). Evidence: .github/workflows/ci.yml:413-850. Items: Q-276.
- **g5-f41.** Add that a failure in GitHub's own artifact or cache service is recognised from three known error texts, even when the status page is green. Evidence: crates/delphi/src/ci_why.rs:28 and 461-464. Items: Q-277.
- **g5-f42.** Add the three optional search-test keys (eval_before, eval_after, eval_waived) to the list of tracker file fields. Evidence: crates/delphi/src/finisher.rs:230-252. Items: X-211.
- **g5-f43.** Say that a pull request that is only behind main may merge on its own green CI; only a conflict needs an update. Evidence: 094/20.2#3, 094/20.2#4; AGENTS.md. Items: X-212.
- **g5-f44.** Correct the messages section: a claim has no session handle, and the holder is a label that is never shown in the brief. Evidence: 135/22.9#8, 135/22.9#9; specs/001 lines 711 and 845. Items: X-214.
- **g5-f45.** Correct AGENTS.md: a claim is also stored on the shared Git remote, so other machines see it. Evidence: 135/14.11#4; crates/delphi/src/claim_refs.rs exists; AGENTS.md 'Claim, then finish'. Items: X-445.
- **g5-f46.** Say that the finish command renews a claim only when it is run with its body option. Evidence: 135/5.4#3, 135/14.13#5. Items: X-446.
- **g5-f47.** Say that preflight waits while GitHub is still working out the merge state, and gives its own next step for a merged or closed pull request. Evidence: crates/delphi/src/forge_preflight.rs:366-376. Items: X-448.
- **g5-f48.** Say that a test record made with uncommitted changes does not count for the stop check. Evidence: crates/delphi/src/finisher.rs:491; 135/16.5#2 (tree_clean). Items: X-449.
- **g5-f49.** Test the draft-amendment refusal with a sample spec, because the amendment named in the test is now approved. Evidence: 135/22#2, 135/22.12#50. Items: X-450.
- **g5-f50.** Say that the finish command exits with code 1 when a check fails. Evidence: crates/delphi/src/finisher.rs:443. Items: Q-278.
- **g5-f51.** Name the orchestrator chapter as the owner of the rules on where a slice may be claimed, and point to it from claims. Evidence: crates/delphi/src/slice_claims.rs:264-270 (spec 107 section 10.3); 135/22.4#12. Items: Q-281.
- **g5-f52.** Point to the approved rule on protected approval records instead of calling it a proposal; it was approved on 2026-12-16. Evidence: specs/126, section 15 status (PR #1273); 135/20.3#8. Items: Q-284.
- **g5-f53.** Put the fast path's list of file paths in the merging chapter and point to it from finishing. Evidence: 094/14.2#8 to 094/14.2#14, 094/20.3#3. Items: Q-285.
- **g5-f54.** Renumber the lettered claim rules (53a to 53k) with plain numbers before adoption. Evidence: item Q-286. Items: Q-286.
- **g6-f01.** State that a session under the private-read mark researches the web like any other, may receive the planned queries, and the reply says 'planned_under_mark'. Evidence: 119/15#3, 119/15#5, 119/16#3; service.rs lines 1460 and 10797. Items: X-52, Q-304.
- **g6-f02.** State the default research depth as 'survey' for every caller. Evidence: 119/6#4; mcp_host.rs line 857; docs/reference/config.md line 166. Items: X-224.
- **g6-f03.** Remove 'want' and 'context_pointers' from the research request; neither is in the tool. Evidence: 119/6#3; mcp_host.rs lines 2628-2642 (test). Items: X-225.
- **g6-f04.** State that a command-line model with its tools off may serve the scout's single calls when no other endpoint can, and correct the tool description that says it cannot. Evidence: docs/reference/config.md line 46; mcp_host.rs line 858; 119/17#3, 119/17#8. Items: X-226.
- **g6-f05.** State the default for text of unknown licence as 'local_text', in the library chapter only. Evidence: docs/reference/config.md line 189; 142/2.5#3. Items: X-227.
- **g6-f06.** State the signature form as 'Name (role, via delphi)'. Evidence: docs/reference/config.md line 247. Items: X-228.
- **g6-f07.** Point picture formats and storage to the library chapter: WebP is accepted, SVG is off by default, and new pictures stay with their library source. Evidence: docs/reference/config.md lines 158-159; 118/3#2. Items: X-229.
- **g6-f08.** State that retraction checks, archived copies and citation chaining are on by default with no setup question, drop the undefined exit criteria and the search_log key, and correct the settings guide sentence about setup questions. Evidence: 119/14#6, 101/8#3 to #6; crates/delphi/src/research_setup_cmd.rs lines 20-21 and 185; docs/reference/config.md lines 143, 146, 157 and 160. Items: X-455, X-60, Q-336.
- **g6-f09.** State that links found on a page are never followed, citation chaining aside. Evidence: docs/reference/config.md line 156; research_observed.rs header (7b is off and not built). Items: X-456.
- **g6-f10.** State that Delphi may also read addresses its own search returned, not only listed websites. Evidence: 112/4#6, 112/6#6, 098/7.5#11; docs/reference/config.md line 156. Items: X-457.
- **g6-f11.** State that the validator uses the keyless Parallel engine only when background validation is on. Evidence: 119/13.3#4, 119/15#8. Items: X-458.
- **g6-f12.** State the overlap bar: half of the question's words and a search score of 0.003, both settings. Evidence: docs/reference/config.md line 169. Items: Q-299.
- **g6-f13.** State the refresh period: 90 days by default, set per topic, held between 7 and 730 days. Evidence: docs/reference/config.md line 168; 112/5#3. Items: Q-301.
- **g6-f14.** State that a run whose checking budget runs out ends as 'partial'. Evidence: research_run.rs line 2315 and test near line 4033. Items: Q-305.
- **g6-f15.** State that only Delphi's own searches count as seen addresses, that these are kept for the same host session as 'search:earlier', and that one-time grants are never restored. Evidence: 098/7.5#11, 098/20.9#30, 098/20.10#61; docs/reference/config.md line 156; research_observed.rs lines 51-84 and 285. Items: X-232, X-233.
- **g6-f16.** State that Delphi's fetcher reaches trusted websites and any address its own search returned. Evidence: 098/7.5#11; research_observed.rs header. Items: X-460.
- **g6-f17.** State that the connected-account workers and skill are built, that only the live checks are open, and that the worker file is scout.md. Evidence: tracker/126 (S4 not run); agents/scout/AGENT.md line 60; ecosystem/claude-code/delphi/agents/scout.md as cited by the writer. Items: X-461.
- **g6-f18.** List the six website kinds: standards, government, journal, encyclopedia, documentation, news. Evidence: crates/delphi-core/src/source_hosts.rs line 7. Items: Q-310.
- **g6-f19.** State the values: a domain is young for 180 days (does not act yet, as nothing supplies an age), and first sightings within 24 hours count once. Evidence: docs/reference/config.md lines 139-140. Items: Q-311.
- **g6-f20.** State that at most 3 remembered-page searches are proposed (a setting, 0 to 10) inside the card's 10 items, and each one sent costs a step. Evidence: docs/reference/config.md line 154; research_run.rs granted_query_round; 098/20.10#6. Items: Q-312.
- **g6-f21.** State that pages to fetch are approved only in the app; elsewhere the card can only be declined. Evidence: fetch_request.rs lines 226-227 (DECLINE_ONLY). Items: Q-313.
- **g6-f22.** State that no failure word names a bot challenge: the run stops at once on 'http_429' or 'cloaked', and after a second 401, 403, redirect or network failure. Evidence: research_run.rs lines 1179-1213; research_empty.rs fetch_word. Items: Q-315.
- **g6-f23.** State that only the validator may use the fact-validation skill, and that its skills are fact-validation and spec-driven-build. Evidence: skills/fact-validation/SKILL.md; agents/validator/AGENT.md front matter; 040/19.4#3. Items: X-238, X-465.
- **g6-f24.** State both record types: 'validator.verdict' carries each outcome with its claim, and 'validator.event' carries audits, checks and fact reads; the validator's instructions are right as they are. Evidence: fact_ratify.rs lines 14 and 88; fact_serve.rs line 14; fact_audit.rs lines 52-54 and 202. Items: X-464.
- **g6-f25.** State that saved page copies used as evidence live under the install home, in validation/snapshots. Evidence: fact_fetch.rs lines 480-488; 040/15.2#5. Items: X-466.
- **g6-f26.** State that statements merely attributed to a source are left out of search unless the internal 'include_attributed' option is set. Evidence: 040/24#5, 040/25#6; kb.rs lines 1413-1414. Items: X-468.
- **g6-f27.** Give the reason for the two safety latches as 'the daemon never changes a ratified setting by itself', since the app can now write settings. Evidence: 040/15.1#2, 100/7.3#2; app_ratify.rs line 543. Items: X-469.
- **g6-f28.** State that you accept one claim with 'delphi claims validate' and all vetted claims with 'delphi validation accept-all', and that acceptance is recorded on the library claim, not in the facts folder. Evidence: crates/delphi/src/main.rs lines 184-185; accept_all.rs line 170; 100/1#9, 100/4#6. Items: Q-321, Q-322.
- **g6-f29.** Replace 'closed list of definitional statements' with the skill's actual rule: a definitional, arithmetic or purely logical claim is trivial. Evidence: skills/fact-validation/SKILL.md step 2; 040/14#4. Items: Q-329.
- **g6-f30.** Treat the source text cache as built, pin and re-extract commands included. Evidence: library_capture.rs, held_text.rs, host_capture.rs, library_private.rs; sources_cmd.rs lines 21 and 30-31. Items: X-240.
- **g6-f31.** State that a research run may look up archived copies and records them in its own status, while the manual command stays separate. Evidence: 119/18#8, 119/18#30; docs/reference/config.md lines 143-144. Items: X-241.
- **g6-f32.** State that a retraction or an expression of concern stops a paper counting, while a correction is only a label. Evidence: docs/reference/config.md line 160. Items: X-242.
- **g6-f33.** Drop 'only the console' and point to the approvals chapter for where cards are answered. Evidence: 055/10.1#4; app/src/decisions.ts. Items: X-243.
- **g6-f34.** Correct the archive table: a run never sends an address with a query string; your own lookup sends the address exactly as the source had it. Evidence: 101/5#7, 101/7#5, 119/18#11; library_archive.rs lines 122 and 521. Items: X-470.
- **g6-f35.** State the one exception wherever the rule appears: the first https address in a DOI's own record is read once. Evidence: 101/6#7, 101/6#13, 101/14#6. Items: X-472.
- **g6-f36.** State that nothing is stored for an address Delphi may not read when no text is handed over. Evidence: host_capture.rs lines 7-8 and 566-574; 142/5#17. Items: X-473.
- **g6-f37.** State the source folder as library/sources/<id>/. Evidence: 055/2#6, 142/2.1#2. Items: X-474.
- **g6-f38.** State the commands as 'delphi sources cache list|purge|pin|unpin', with '--older-than' kept and the older 'private' spelling still accepted. Evidence: sources_cmd.rs lines 30-33. Items: X-475.
- **g6-f39.** Correct the settings guide row that says a host's run keeps no pictures. Evidence: docs/reference/config.md line 167 against line 158; service.rs line 1603. Items: X-476.
- **g6-f40.** State the re-check limits: 20 a day, fixed in code; no per-website delay is needed because one opening makes one request. Evidence: library_recheck.rs lines 11-13. Items: Q-333.
- **g6-f41.** List the eight reasons a result was not kept: page_cap, budget, refused, fetch_failed, capture_failed, lead_not_stored, not_followed, lead. Evidence: search_log.rs line 33. Items: Q-335.
- **g6-f42.** State that retraction data is imported from a file only; an address is refused. Evidence: crates/delphi/src/research_cmd.rs lines 26-28, 433 and 628. Items: Q-337.
- **g6-f43.** State that when nothing else can go, a new capture gives up its own text, and that pinning protects both the text and the raw file. Evidence: library_private.rs lines 438-445 and 481-487. Items: Q-338, Q-343.
- **g6-f44.** State the 8 MiB size limit for a picture, and list the licence checks by the fixed words the code records ('commons' and 'figure_link' were found; take the rest from the code). Evidence: 028/11.2#2; research_host.rs line 1815; library_tests.rs line 50; docs/reference/config.md line 158. Items: Q-341.
- **g6-f45.** Add one table naming the separate marks (private, internal, personal, confidential, held text) and point every outgoing check to the shared label function. Evidence: 141/2.4#4 to #8, 119/3#2, 142/2.6#8; egress.rs check_label, check_output and view_decision. Items: Q-342.
- **g6-f46.** Drop the sentence holding back rebuilds after a writer change; that work is built. Evidence: 139/4#14, 139/8#11; tracker/139/G.md and H.md (state: built). Items: X-249.
- **g6-f47.** Treat 'a citation on every statement' as writing guidance; an uncited statement passes as 'unchecked' on a search page. Evidence: 057/11#3, 057/3.3#3, 097/3#15. Items: X-477.
- **g6-f48.** Use the banner 'Generated, not validated' for topic pages, exports included. Evidence: 144/13#11, 117/5#6, 057/3.1#3. Items: X-478.
- **g6-f49.** State that Delphi writes the reference list for every page and the writer adds none. Evidence: 139/2.3#3, 097/3#18; library_page_validate.rs bibliography_table. Items: X-479.
- **g6-f50.** Add the two marks the code has: 'states no fact' for headings and 'supported (repaired)'. Evidence: library_page_validate.rs lines 126 and 143-145. Items: X-480, Q-348.
- **g6-f51.** State the threshold for a note to the writer: the same kind of mark on 3 pages among the last 10 builds, with the share test the code applies. Evidence: library_page_learn.rs lines 36-40. Items: Q-346.
- **g6-f52.** State that the per-writer history file and quality document were replaced by each page's own history and one health line, and that the app panel shows those counts. Evidence: tracker/139/H.md; 139/11#3, 139/11#9. Items: Q-347.
- **g6-f53.** State that you answer attestations with 'delphi kb attest' at a terminal. Evidence: crates/delphi/src/main.rs line 191 (kb synopsis); 068/6.6#2. Items: Q-350.
- **g6-f54.** State the numbers: at least 35% of the text must be real content, and shared text is at most 1,200 characters or a tenth of the source. Evidence: citable_text.rs line 11; held_text.rs lines 32-36. Items: Q-351.
- **g6-f55.** State that both happen when a source changes: the affected statements are re-checked, and the page becomes due for a rebuild. Evidence: 139/11#7, 117/2#4; library_topics.rs module comment ('Due'). Items: Q-352.
- **g6-f56.** State that an agent starts with at most 6 passages, 2 from one document and 4,000 characters in all, and point to the memory rule for child tasks. Evidence: docs/reference/config.md line 256; retrieval.rs lines 321-324. Items: X-65.
- **g6-f57.** State that a host's search returns Delphi's own documentation in a separate group, while agents' and your own search leave it out unless asked. Evidence: 109/12#6, 109/12#8; host_labels.rs search; kb.rs about filter. Items: X-251.
- **g6-f58.** State that project files are always indexed as untrusted, whatever they say about themselves. Evidence: kb.rs lines 504-514. Items: X-253.
- **g6-f59.** Add each role's own project memory to the list of what a project's index holds. Evidence: kb.rs lines 516-521. Items: X-254.
- **g6-f60.** Name what an agent's search does include by default: held library text, evidence packs and research material, all labelled untrusted. Evidence: tracker/144/B.md line 79; tracker/144/A4-S5.md; retrieval.rs held_by_default. Items: X-255.
- **g6-f61.** Widen the list of indexed material to include published topic pages; search pages stay out. Evidence: tracker/144/A4-S5.md; 064/8#3. Items: X-256.
- **g6-f62.** State that the search service never re-ranks with the second model. Evidence: retrieval.rs lines 3, 199 and 247. Items: X-481.
- **g6-f63.** List four search modes: hybrid, lexical, lexical-deadline, lexical-warming. Evidence: retrieval.rs lines 39-40 and 91. Items: X-482.
- **g6-f64.** State only the result: a saved change is seen by the next search. Evidence: retrieval.rs lines 132-133 and test at line 762. Items: X-483.
- **g6-f65.** Mark the count of host reads as built; it stores fact ids and a hit count, not the query. Evidence: service.rs lines 3598-3602. Items: X-484.
- **g6-f66.** Record the measurement: recall was 0.70 at both depths, so 200 is kept for every search. Evidence: tracker/004/A5-S1.md. Items: Q-353.
- **g6-f67.** State the two weights (0.1 for a sentence, 0.15 for any-word matching) and take from the code whether they multiply; I did not settle that part. Evidence: kb.rs lines 60-62; 004/3.5#7, 004/3.7#6. Items: Q-354.
- **g6-f68.** State the index's file size limit as 512 KiB, and take the long-section split (3,500 characters, from the writer's reading) from the code. Evidence: kb.rs line 35. Items: Q-355.
- **g6-f69.** State the setting '[projects] own_project_boost', 0.001 by default and at most 0.1. Evidence: docs/reference/config.md line 261; crates/delphi-adapter/src/config.rs lines 1235-1246. Items: Q-356.
- **g6-f70.** Replace the reader pool wording: there is one reader per index, and a search that waits past 800 ms gets the keyword answer. Evidence: retrieval.rs lines 20, 187-213 and 226-247. Items: Q-357.
- **g6-f71.** State that a host's search returns kept summary pages as text, in a labelled group, not as source lists. Evidence: kb_import.rs line 271; host_labels.rs author tests ('kept'). Items: Q-358.
- **g6-f72.** State that a host names the role it acts as; the search then reads that role's own memory and the shared summaries, never another role's. Evidence: mcp_host.rs lines 364-366; mcp_project.rs lines 591-613 and 1331-1338. Items: Q-360.
- **g6-f73.** State that the project-roots amendment is in effect, and check the symlinked-folder wording against its tests. Evidence: mcp_host.rs lines 1041 and 1102-1104; mcp_host_roots_tests.rs. Items: Q-362.
- **g6-f74.** Point to the fixed list in the code: 44 file extensions and 31 file names. Evidence: crates/delphi-core/src/pathguard.rs lines 165-172. Items: Q-363.
- **g7-f01.** Say 'the release's checksum file, read and recorded by the daemon', and do not call it signature-verified. Evidence: 120/13.2#3-5; crates/delphi/src/selfupdate.rs:17 (attestation is published, not checked). Items: X-75, X-76.
- **g7-f02.** Say that no request method answers a card; the answer permission does, through app.approval_resolve. Evidence: app_grants.toml `answer`; 120/7#9. Items: X-285.
- **g7-f03.** Say that the app starts a daemon when you click Start. Evidence: app/src-tauri/src/start.rs; crates/delphi/tests/spawn_sites.toml; 111/3.2#6. Items: X-286.
- **g7-f04.** State the terminal pairing list once: read, request, answer, control and review (private offered) where the carrier sandbox is on, else read and request; correct the 'not yet' comment in app_grants.toml. Evidence: crates/delphi-core/src/app_keys.rs:22-42,187-193. Items: X-287, X-292.
- **g7-f05.** Say that the app writes only under <home>/app/ (key, marks, exports, and consent if built) plus its cache in the app data folder. Evidence: docs/guides/desktop-app.md:101; tracker 138a/K2; 111/2#5. Items: X-288.
- **g7-f06.** Six knowledge reads, images included. Evidence: 111/2#3; docs/guides/desktop-app.md:99. Items: X-513.
- **g7-f07.** The pairing code is six characters, shown with a dash. Evidence: crates/delphi-core/src/app_keys.rs:47,751. Items: X-514.
- **g7-f08.** Say 'each writer in the list' instead of 'each of the six writers'. Evidence: 120/15#10, 120/15#96. Items: X-515.
- **g7-f09.** Fix the guide: a revoke cancels the key's running requests; only work past its last check, or an update being applied, runs on. Evidence: 120/2#9, 120/7#11; app_requests.rs:23; app_update.rs:1517-1518; docs/guides/desktop-app.md:148. Items: X-516.
- **g7-f10.** Say that only the 180-day expiry uses the last-used time. Evidence: crates/delphi-core/src/app_keys.rs:422; 120/15#12. Items: X-517.
- **g7-f11.** State the built limits on unproven connections: 8 for the socket, 3 for one peer, and 16 waiting out a refusal. Evidence: crates/delphi-core/src/server.rs:71-77. Items: Q-423.
- **g7-f12.** Correct the comment in app_grants.toml: a pin takes a finished reply or a whole document; the daemon refuses passages and typed text. Evidence: crates/delphi-engine/src/service.rs:19711 (test); 138b/16.1#12. Items: X-296.
- **g7-f13.** Say that external_untrusted is the stored trust value and external_unvalidated is only label wording. Evidence: 138b/18.1#47; crates/delphi-engine/src/kb_import.rs:293. Items: X-525.
- **g7-f14.** Name the one-hour lifetime as the default when an item has no deadline. Evidence: app/src-tauri/src/nonce.rs:26,271. Items: Q-453.
- **g7-f15.** Say that Settings shows tokens and never dollars. Evidence: app/src/team.ts:99 (cost and budget are not read). Items: Q-457.
- **g7-f16.** The title bar shows a dot and one short word; permissions are in the popover. Evidence: 138b/19.3#3; app/src/components/Conn.tsx:1-27; the visual check asks only that the words are shown. Items: X-300.
- **g7-f17.** Three sidebar groups: NOW, KNOWLEDGE, ARCHIVE & TEAM. Evidence: app/src/components/Chrome.tsx:18-45; app/dev/visual-check.mjs:204,216. Items: X-301.
- **g7-f18.** Role rows show Working now or Available; drop 'no seat' and 'not served yet'. Evidence: 138b/19.8#9 replaces 151/9.2#10. Items: X-528.
- **g7-f19.** Remove the configured tier from the not-served list; app.settings_get serves it. Evidence: app_grants.toml (app.settings_get); app/src/screens/Settings.tsx. Items: X-530.
- **g7-f20.** Start the breadcrumb with Library, not Research. Evidence: 138b/19.3#2; app/src/components/Chrome.tsx. Items: X-532.
- **g7-f21.** The council list now serves where a verdict was chosen; stop calling that read missing. Evidence: app_grants.toml (app.councils_list); app/src/councils.ts:16-27. Items: Q-471.
- **g7-f22.** Record typed answers in your own words and bulk ticks as dropped. Evidence: 146/12.2#17; parity ledger rows 66 and 69. Items: Q-472, Q-473.
- **g7-f23.** The mission notebook is a Missions view opened from a chapter of History. Evidence: app/src/components/Chrome.tsx HISTORY_AREA; 138b/19.7#5. Items: Q-476.
- **g7-f24.** At a terminal, y allows; use the later prompt words; the four-character code is deferred. Evidence: 146/19#2, 146/19.1#4; crates/delphi/src/chat.rs:482-484. Items: X-80.
- **g7-f25.** Keep checklist number 66 for the decisions pane and give the workspace row the next free number. Evidence: 146/12.2#17, 146/5.1#75; parity ledger row 66. Items: X-307.
- **g7-f26.** Name the commands in place of the wrong row numbers, and fix chat's stale hints for pin, notes, follow, resume-host and export, which the app now has. Evidence: 146/17.2#2; crates/delphi/src/chat.rs:293-313; app_grants.toml. Items: X-533.
- **g7-f27.** Say that no release ships a Linux app; the code would open one if present. Evidence: 146/1.1#6; crates/delphi/src/start.rs:477-488. Items: X-534.
- **g7-f28.** Add that delphi opens chat, never the app, inside an agent seat. Evidence: crates/delphi/src/start.rs:476-488. Items: X-535.
- **g7-f29.** List chat's own /sources command and remove the dead 'not in chat' hint. Evidence: crates/delphi/src/chat.rs:55,147,288,297. Items: X-536.
- **g7-f30.** Say that until the console is deleted its flags work as today, and that the inline console goes with it. Evidence: crates/delphi/src/main.rs:1138-1145; tracker 146/R1; 146/2.2#20. Items: Q-479, Q-484.
- **g7-f31.** Old console: Ctrl+T opens tool output and Ctrl+O opens links; Ctrl+C leaves on the second press (fix ui/README.md). Evidence: ui/src/app.tsx:616,748; ui/README.md:22; 005e/10.5#2. Items: X-308, X-537.
- **g7-f32.** Four approval modes: default, accept-edits, shell-auto, mission-auto; the screen shows 'accept edits'. Evidence: crates/delphi-engine/src/approval.rs:48-80; ui/src/mode.ts:6; 005e/10.2#13. Items: X-309, X-542.
- **g7-f33.** Remove /scale, /operator and /decide from the old console's text. Evidence: 005e/16.1#9 names ui/src/commands.json as the single list; none of the three is in it. Items: X-538.
- **g7-f34.** Old console details follow the later text or the code: bulk approve covers only opened cards; DELPHI_THEME comes first; mode before 'no model'; the shorter budget stop line. Evidence: 005f/2#7, 005e/10.2#13, 005e/16.1#4; ui/README.md:23; the ui/ files the items cite (not all re-read). Items: X-539, X-540, X-541, X-543.
- **g7-f35.** The old console's left pane is the knowledge window; no agent reasoning is kept or shown. Evidence: ui/README.md:21; 096/1#2. Items: X-313, X-544, Q-486.
- **g7-f36.** Untrusted documents are never offered over the HTTP service; a person at the window sees them labelled. Evidence: 029/3#6 and the 028 note the item cites (that clause was not in the units files). Items: X-315.
- **g7-f37.** Old console colours: describe the code and its test as they are, list the known low-contrast exceptions, and read NO_COLOR as 'no colour codes'. Evidence: 073/3#5-13, 073/4#2, 073/7#3-10, 053/3#5-13; the ui/ files the items cite (not re-read). Items: X-545, X-546, X-547, X-548.
- **g7-f38.** Only cards say 'needs you'; failures share the colour with a different sign. Evidence: 053/3#10, 053/4#4-5. Items: X-549.
- **g7-f39.** The result list shows a status column, and memory is a default filter chip. Evidence: 043/5.1#9, 053/4#3; ui/src/archives.ts:479. Items: X-551, Q-492.
- **g7-f40.** Cite section 4, not 7, for the reader's keys. Evidence: 043/3.4#2; 029/4#4. Items: X-553.
- **g7-f41.** The index of PDF, DOCX, EPUB and media names is built. Evidence: crates/delphi-engine/src/kb_docs.rs:18,115,155. Items: Q-490.
- **g7-f42.** Remove 'delphi kb search --online'; it does not exist and the web is reached by asking for research. Evidence: no --online in crates/ or docs/; 043/1.1#3. Items: Q-491.
- **g7-f43.** Keep the fuller short-reply rule: five words or fewer, or an opening reply word. Evidence: 138a/13.3#5; crates/delphi-engine/src/route_infer.rs. Items: X-293.
- **g7-f44.** State the one-time token on app answers as built, not optional. Evidence: app/src-tauri/src/nonce.rs; 138a/12.2#7. Items: X-518.
- **g7-f45.** The app's capability files and tauri.conf.json are gate paths; spawn_sites.toml is not. Evidence: merge-gates.toml. Items: X-519, X-520.
- **g7-f46.** The app does not show where a turn went; an attached console prints one line. Evidence: 138a/13.3#10, 138a/14.8#7-9. Items: X-521.
- **g7-f47.** A stop does not deny open cards: they expire at the next start and the action is asked again. Evidence: tracker 138a/C1; 138a/8#5. Items: Q-440.
- **g7-f48.** Mark the 'no daemon' against 'connecting' split as not built. Evidence: app/src-tauri/src/lib.rs:408 still waits on LOOKING; 138a/14.9#12; the F5 test was not searched for. Items: Q-448.
- **g7-f49.** Name all three single ratified keys: seats.spread, routing.max_cost_class and forge.ask_family_tools. Evidence: crates/delphi-core/src/lock.rs:55. Items: X-297.
- **g7-f50.** Drop 'other keys are set in config.toml' from the Settings footer when editing of ordinary settings ships. Evidence: 138b/20.16#14, 138b/20.5#161. Items: X-527.
- **g7-f51.** You accepted that the app shows a copyable command that pushes a governed-file change and opens its pull request. Evidence: 138b/19.15#2 (option b), 138b/19#2. Items: Q-462.
- **g8-f01.** Name the allowed `kind` values for each store: practice, pitfall, fact or preference for short-term notes; finding for findings; fact, episode or procedure for older entries. Evidence: 050/3#3, 116/2#2, 116/5#3. Items: X-258.
- **g8-f02.** Correct the diagram: a task that has read nothing external does not receive an untrusted episode. Evidence: 065/2#2, 065/7#2; crates/delphi-engine/src/tools.rs recall_memory taint gate (about line 1060). Items: X-261.
- **g8-f03.** Correct the `delphi mcp` help: the investigator's worker inherits the session's tools too, and on Claude Code five other workers inherit all but a named list. Evidence: 116/8.5#2; ecosystem/claude-code/delphi/agents/investigator.md (no tools line); docs/reference/cli.md:259; chapter rule REACH-23. Items: X-262.
- **g8-f04.** Mark `learn candidates`, `learn promote` and the doctor's lesson-file repairs as approved, not built. Evidence: 006/7.2#8, 006/7.2#9; crates/delphi/src/learn_cmd.rs:348 (verb list); no lessons repair or archive found in doctor.rs or start.rs. Items: X-264.
- **g8-f05.** Use `missions/<id>/traces/<role>-<task>.md` for the episode file. Evidence: crates/delphi-engine/src/trace_miner.rs:4,212,470-500; 065/1#5; 108/5#2 is wrong. Items: X-487.
- **g8-f06.** Change the episode example's trust level to `internal_generated`, the highest an episode can have. Evidence: 065/3.1#2, 108/11#4. Items: X-488.
- **g8-f07.** Say that `learn keep` works while the daemon runs for a short-term note, and needs it stopped for a note that is only staged. Evidence: crates/delphi/src/learn_keep.rs header; 116/3#2. Items: X-489.
- **g8-f08.** List the zones searched at a start: core, context, specs, knowledge, library, bundles, research and short-term notes. Evidence: crates/delphi-engine/src/retrieval.rs:344; 116/4#4. Items: Q-368.
- **g8-f09.** State the note limits: three agent notes a task and 30 captured items a mission. Evidence: crates/delphi-engine/src/learn.rs:265,283; 116/2#3, 116/1#3. Items: Q-369.
- **g8-f10.** State that disputes count once per role and mission, host disputes are shown but not counted, and you clear them. Evidence: crates/delphi-engine/src/use_signals.rs:8-11,33,59-61; 116/7#3. Items: Q-372.
- **g8-f11.** Leave out the retired arming, hourly limit and presence-proof text; keep the app label, the digest line and one-click unteach. Evidence: 129/6#9, 129/6#11, 129/6#12, 129/6#14, 129/9#12, 129/18#10, 129/18#12. Items: X-490.
- **g8-f12.** Show the learning and training-experiment texts as approved on 2026-10-26, and drop the lines that say draft or that nothing has run. Evidence: frontmatter of specs/031-*.md and specs/037-*.md; 031/0#2, 037/0#2, 037/12#49, 037/12#61, 037/12#62. Items: X-265, X-273.
- **g8-f13.** Say that a dismissed claim is offered again when its words, its trust level or, for a host note, its evidence change. Evidence: crates/delphi-engine/src/learn.rs:403-425,947-949; 083/5#4. Items: X-492.
- **g8-f14.** Update the built list: the goal line, teach, lessons and unteach are built; the card inbox, the skill lines and the served-lesson count are not. Evidence: crates/delphi/src/learn_teach.rs; learn_cmd.rs; tracker/129 S4-S7 (not-built); 129/11#4, 129/11#5. Items: Q-374.
- **g8-f15.** State that the runner, reports and judge exist, and that seed suites, probe runs, grader calibration, `train propose`, its CI check and delivery in updates are deferred. Evidence: tracker/031 L6 (built), L7-L10 (deferred); tracker/037. Items: Q-375.
- **g8-f16.** State the connection limits: 3 unproven for one program, 8 for the socket, and 16 waiting after a refusal. Evidence: crates/delphi-core/src/server.rs:71-79; 129/10#2. Items: Q-376.
- **g8-f17.** State that revoking a key cancels a page rebuild at its next check; past the last check it runs to its end and says so. Evidence: crates/delphi-engine/src/app_requests.rs:22-26; 129/10#3, 129/13#7. Items: Q-377.
- **g8-f18.** State that `learn drop` works only while the daemon is stopped, and that a short-term note is marked wrong instead. Evidence: crates/delphi/src/learn_cmd.rs:5,279-286,337-341; 031/7.1#26. Items: Q-381.
- **g8-f19.** Say that judging uses one red-team call for each order, not a Council round. Evidence: 037/12#24, 037/6.1#2. Items: X-493.
- **g8-f20.** Say that `train validate` flags an unverified pack, and `train run` refuses it unless you allow it. Evidence: 037/12#4, 037/5.2#2. Items: X-494.
- **g8-f21.** Point to `arms-defs.toml` for the list of test setups, and drop the fixed list. Evidence: 037/12#41, 037/2#4, 037/2#5, 037/2#9. Items: X-495.
- **g8-f22.** Say that the view named `default` means 'without held text' and that the name is historical. Evidence: crates/delphi-engine/src/kb_eval.rs:857-866; 140/10#6, 140/10#7. Items: X-496.
- **g8-f23.** State that a history series is one set version, one path and one view. Evidence: crates/delphi-engine/src/kb_eval.rs:1299-1303; 140/10#9, 140/2.6#15. Items: Q-383.
- **g8-f24.** State that `before` and `after` come from the run's `--label`. Evidence: crates/delphi/src/finisher.rs:244 (`kb eval run --label before`); 140/2.6#5. Items: Q-384.
- **g8-f25.** Mark the behaviour suites, the tool-count test and the effort-by-phase test as approved, not built. Evidence: tracker/048 BM4, BM5, BM7 (approved); BM1-BM3 (built). Items: Q-386.
- **g8-f26.** Say that all five committed research packs carry a verification stamp and a fingerprint; drop the text calling them unchecked. Evidence: dev/train/suites/research/cases/*/truth/meta.toml; 037/12#7, 037/12#53. Items: Q-388.
- **g8-f27.** Point the evals chapter to the routing chapter for the seeded-defect cases, and assign the other two benchmarks an owner there. Evidence: missions/2026-12-22-spec-rewrite/models/01-routing.md:488,570; dev/train/README.md. Items: Q-390.
- **g8-f28.** State that promoting a statement writes a claim, and that neither the handler nor the function called writes a log event of its own. Evidence: crates/delphi-engine/src/service.rs:5725-5728; library_page_validate.rs:1491-1497; 081/4#3. Items: Q-391.
- **g8-f29.** Say that only a page with a free-form script always asks you; other files in the mission folder are written without a card and show their size and hash in the result. Evidence: crates/delphi-engine/src/artifacts.rs:145-157; crates/delphi-docs/src/htmllint.rs:1-20; 095/7.3#5, 095/7.1#3, 095/7.2#9. Items: X-279.
- **g8-f30.** Say that image tags and `data:` addresses are refused in pages; the browser policy's allowance for `data:` images is unused. Evidence: crates/delphi-docs/src/htmllint.rs forbidden tags and line 197; htmlpage.rs:17; 095/7.3#3, 095/7.3#6. Items: X-498.
- **g8-f31.** Correct the claim: the browser policy does not stop script-driven navigation, so the checker refuses it, forms are blocked, and you review every page with a script. Evidence: crates/delphi-docs/src/htmllint.rs:1-20,39,53; htmlpage.rs:17 (`form-action 'none'`); 095/7.3#6. Items: T-190.
- **g8-f32.** Say that the 90-day age budget deletes nothing and is only counted; at 50 MB Delphi stops adding and says so. Evidence: docs/reference/config.md:235; 102/7#11, 102/16#9. Items: Q-392.
- **g8-f33.** State how to turn a project's history on again: remove the marker file that `history off` prints. Evidence: crates/delphi/src/history_cmd.rs, `off` branch; 102/7#7. Items: Q-400.
- **g8-f34.** Write the new pack folders as `<workspace home>/gen/`, `current` and `aside/`. Evidence: 006/3.1#4, 006 A7.8#3. Items: X-323.
- **g8-f35.** Say that plain `doctor` is offline and reads stored probe results; `delphi endpoints test --probe` or a fix you accept runs the probes. Evidence: crates/delphi/src/doctor.rs:145,172-183; 006/5#2, 006/5#10, 006/3.5#8. Items: X-554.
- **g8-f36.** Say that the previous program is kept as `delphi.prev` beside the installed one. Evidence: 006/4#16; 006/3.1#3 is out of date. Items: X-555.
- **g8-f37.** Show the installer amendment as approved on 2026-12-16. Evidence: 006/9#1, 006/9#2; 006/0#5 and 006/2.2#7 are stale. Items: X-556.
- **g8-f38.** Use the code's message: 'if the repository is private, run `gh auth login` ...'. Evidence: install.sh:50; crates/delphi/src/selfupdate.rs:77; 076/5#2. Items: X-558.
- **g8-f39.** Mark the installer amendment as approved, not built. Evidence: no commit mode in self_install.rs, no managed-targets.json in selfupdate.rs, restart code in main.rs:878-896; tracker/006 holds only E1. Items: Q-493.
- **g8-f40.** Note that #1267 and #1268 merged on 2026-12-17 as spec text only, and tie the interim behaviour to the slices being built, not to those merges. Evidence: gh pr view 1267, 1268; 006 A7.10#3-#7. Items: Q-502.
- **g8-f41.** Define `--only-newer` as the app's update flag: it installs nothing and exits with its own code when the release is not newer. Evidence: crates/delphi/src/selfupdate.rs:659,723-727; delphi update synopsis in main.rs:221; spec 120 section 13.2. Items: Q-503.
- **g8-f42.** Renumber the install chapter's rules once, after your decisions are applied. Evidence: chapter install/01-install-and-update.md (INST-54 to INST-151). Items: Q-504.
- **g8-f43.** Say that Homebrew checks the formula's checksum, not a build record; also note that the formula job failed in the last three releases, because GitHub Actions may not open pull requests. Evidence: Formula/delphi.rb:10-24; 059/3.1#2; GitHub run 50699112318, job `formula`. Items: Q-510.
- **g8-f44.** Use the built command names, `retract` and `republish --old <did>`, and mark `endorse --all-pending` as not built. Evidence: crates/delphi/src/xenia_cmd.rs:33-43; no `all-pending` in xenia_cmd.rs or xenia_action.rs; 011/1.4#11, 011/1.4#14, 011/5.2#3. Items: X-330.
- **g8-f45.** Remove 'not built yet' for the tier field from the Xenia docs page. Evidence: docs/xenia/README.md:22; schemas/messenger-envelope.schema.json:7,13. Items: X-567.
- **g8-f46.** Add `report.json` to the files left out of a bundle's file list. Evidence: crates/delphi-bundle/src/files.rs:12; 023/3.4#3. Items: X-333.
- **g8-f47.** Say that search data is limited to 256 MiB for each file, 64 files and 1 GiB in all. Evidence: crates/delphi-bundle/src/archive.rs:23-24; 024/10.4#8, 023/8#7. Items: X-568.
- **g8-f48.** Add the separate limits for `sources/` to the archive rule: 20,000 files and 1 GiB. Evidence: crates/delphi-bundle/src/archive.rs:33,48-51; 023/2.1#8. Items: X-569.
- **g8-f49.** State the unknown-format check as step 0, before all others. Evidence: crates/delphi-bundle/src/lib.rs:175-176; 023/12#12. Items: X-570.
- **g8-f50.** Say that the bundle lock file is written only by Delphi's own commands, under a lock. Evidence: 024/10.1#2, 024/10.1#4; 024/4.1#3 and 024/6#13 are out of date. Items: X-571.
- **g8-f51.** Say that the red-team role gets the organisation block on any task that uses tools and is not a Council seat. Evidence: 026/11.1#3; crates/delphi-engine/src/org_context.rs:98-104. Items: X-572.
- **g8-f52.** Say that an agent reaches a bundle's imported sources through library search, not by opening a bundle path. Evidence: 024/4.1a#3; crates/delphi-core/src/pathguard.rs:55. Items: Q-528.
- **g8-f53.** Mark the ranking penalty for a bundle that does not match your projects as not built. Evidence: 024/10.1#6, 026/11.1#7; no match penalty found in kb.rs or retrieval.rs. Items: Q-529.
- **g8-f54.** Say that only the bundle's own review date affects ranking today. Evidence: 024/10.1#6; crates/delphi-core/src/bundles.rs:201-203; 024/4.6#2. Items: Q-531.
- **g8-f55.** Say that `--auto-update-bundles` is a built flag for one sync run, not a stored setting. Evidence: crates/delphi/src/xenia_cmd.rs:31,43,263-269; 024/4.3#2. Items: Q-532.
- **g8-f56.** Add `endorsed` and `member-signed` to the levels `bundle serve` accepts; the code already serves them. Evidence: crates/delphi-engine/src/bundle_serve.rs:45; 025/10.2#6. Items: X-94.
- **g8-f57.** Drop 'the one exception', because Delphi now has its own MCP server. Evidence: 025/4.4#7; crates/delphi/src/main.rs:176. Items: X-338.
- **g8-f58.** Mark `bundle sources add` as built; it is dispatched outside the bundle command's own file. Evidence: crates/delphi/src/main.rs:1585; crates/delphi/src/bundle_sources.rs; docs/reference/cli.md. Items: X-339.
- **g8-f59.** Mark `package --vectors` as built; only the test with the real model is left. Evidence: 027/10.2#10; crates/delphi/src/bundle_cmd.rs:261; bundle_pack.rs:136. Items: X-574.
- **g8-f60.** Use the built download limits: 2,064 files and 1 GiB plus 64 MiB. Evidence: crates/delphi/src/bundle_fetch.rs:33-38. Items: X-575.
- **g8-f61.** Say that `plugin.json` never carries the bundle's hash, because that would be circular, and correct the table. Evidence: 025/10.1#7, 025/2.2#10. Items: X-576.
- **g8-f62.** Say that team rules reach `distill` as `context/team-heuristics.md`, and drop the separate entry. Evidence: crates/delphi-engine/src/distill.rs:27,350,372; 027/10.2#4. Items: X-577.
- **g8-f63.** Quote the current 'daemon not running' sentence from the code once, in the chapter that owns it. Evidence: crates/delphi-engine/src/mcp_daemon.rs:183,228,295-301; 154/1.1#7, 154/3.2#2. Items: X-326.
- **g8-f64.** Add codex and copilot to the table of tools the capabilities map covers. Evidence: crates/delphi/src/host_caps.rs:3,265-283,316; 038/1#2. Items: X-329.
- **g8-f65.** State the general advice as `delphi setup`, and the Copilot-only case as also naming `delphi bridge setup copilot`. Evidence: 154/4.3#4, 154/10#15. Items: X-559.
- **g8-f66.** Drop 'restores the earlier entry': each attempt uses a fresh keychain entry, and undo deletes only that one. Evidence: 154/4.2#24, 154/4.2#31, 154/15#59; older text 154/9#35, 154/15#19, 154/15#28, 154/15#47. Items: X-560.
- **g8-f67.** Word the Council check as 'the whole result holds exactly one JSON object'. Evidence: 154/9#6, 154/3.2#10, 154/1.1#8. Items: X-562.
- **g8-f68.** Say that `delphi status` shows only how many tasks run, so it cannot identify a question sent to another model. Evidence: crates/delphi/src/status.rs:14-30; service.rs:109 (asks kept in their own map); 154/5.2#5, 154/13#17. Items: Q-511.

## Not an issue (88)

- **g1-n01.** The sources already call the seat check a guard against mistakes and name the real boundary, so nothing needs to change. Items: T-2.
- **g1-n02.** The rule already says that a service missing a credential names the unusable endpoint and the reason. Items: Q-4.
- **g1-n03.** The rule already covers it: when a host's policy cannot be seen, it counts as unknown and the finding becomes an open question. Items: Q-7.
- **g1-n04.** The app keeps live text separately for each task by tracking which seat wrote it (app/src/live.ts); only the frozen console mixes the words. Items: Q-9.
- **g1-n05.** The app has a screen to keep or revert provisional decisions (app/src/screens/Review.tsx), and the terminal commands stay too. Items: Q-19.
- **g1-n06.** The plan for retiring the console keeps `/ratify`, `/decisions` and `/merge` in `delphi chat`, and the app has ratify and review screens. Items: Q-20.
- **g1-n07.** The operator already decided that timers stay at the terminal; the app answers merge cards, and `/merge` in chat raises one again after a headless run. Items: Q-24.
- **g1-n08.** The publication routes, the check after publishing and the contested state are all present in another chapter (agents/06-host-worker-reach.md, REACH-112 to REACH-115 and the rules after them). Items: Q-40.
- **g1-n09.** The approved text leaves this open on purpose as a later option, and the current behaviour is clear: read-only tasks keep the pasted project notes. Items: Q-47.
- **g2-n01.** You decided on 2026-12-16 to keep the old name 'integrator' only for reading old records, so its presence in the record format is intended; whether the test that no writer emits it exists is a build check (I did not find it by its planned name). Items: X-137.
- **g2-n02.** The two texts do not conflict: one says that spec adds no write path of its own, and the other adds a separate tool that no role holds yet. Items: X-380.
- **g2-n03.** You approved these added cards explicitly on 2026-12-22, and they guard files that Delphi still obeys directly; the writer also proposes keeping them for now. Items: T-54.
- **g2-n04.** This was already decided, for a stated reason: on that host the orchestrator's read-only worker could otherwise start a worker with edit and shell tools. Items: T-57.
- **g2-n05.** The read count is advice that blocks nothing, so the rule stops no work you direct. Items: T-34.
- **g2-n06.** The librarian's trigger is not met by count: the three folders hold about 120 tracked Markdown files against a limit of about 150, and anyone can count them. Items: Q-60.
- **g2-n07.** The librarian is not built, and the text says it only proposes such fixes through the normal write path; the details belong to its build. Items: Q-61.
- **g2-n08.** Whether earlier findings can be found by area is a check for the builder, already listed as unverified, and needs no choice from you. Items: Q-74.
- **g2-n09.** The text already tells the builder of that slice to name the example set before running the test. Items: Q-83.
- **g2-n10.** The accepted form of a record id and the storage of the writer field are build details for an unbuilt command. Items: Q-106.
- **g2-n11.** You already accepted leaving the check of quoted merge words to a separate, later amendment. Items: Q-107.
- **g2-n12.** The two ways to thread belong to different message kinds, and the typed kind is only an unbuilt draft. Items: Q-109.
- **g2-n13.** The full list of readers of approved text is already required before release, so it is work to do, not a question. Items: Q-117.
- **g2-n14.** These are technical checks the text already lists as unverified, for the builder to settle. Items: Q-118.
- **g2-n15.** This is a builder's test of each sandbox, already listed as unverified. Items: Q-119.
- **g2-n16.** These are facts about git versions for the builder to look up, already listed as unverified. Items: Q-120.
- **g2-n17.** The text deliberately leaves a stronger Linux sandbox as future work and says it is not designed there. Items: Q-121.
- **g3-n01.** These are measurements nobody has taken, not choices; the present values stay until a run shows a problem, and the code reads diff batches one after another. Items: Q-128, Q-131, Q-234, Q-236.
- **g3-n02.** These are build questions that a test settles, and the slice they were blocking is recorded as built. Items: Q-130.
- **g3-n03.** The repository copy is only a fallback: its server then does not start, while `delphi connect agy` writes the program's full path; the message the operator sees was not run. Items: Q-155.
- **g3-n04.** The hash only spots a repeated prompt, sits in a private local file, and anyone who can read it could probably read the host's own session log. Items: Q-156.
- **g3-n05.** This is an implementation detail for the builder of a slice that is not built. Items: Q-164.
- **g3-n06.** The full version of a role's instructions is sent only when asked for, and the limits were meant for the short one. Items: Q-166.
- **g3-n07.** Both belong to a scorecard spec that is still a draft, so they can wait until it is taken up. Items: Q-223, Q-224.
- **g3-n08.** Council seats no longer have the tool that raised such a card. Items: Q-226.
- **g3-n09.** It is an unexplained one-off with a count in place to catch the next case; there is nothing to choose until it recurs. Items: Q-227.
- **g3-n10.** That setting limits the separate bridge credentials, not Copilot seats, as far as its description in the code shows. Items: Q-235.
- **g4-n01.** The later model classes and ranking by results already replace a single ability score for choosing models, so this old open idea needs no answer now. Items: Q-177.
- **g4-n02.** The Atlassian connector is not built, and these are facts about the vendor to look up when someone builds it. Items: Q-196.
- **g4-n03.** This is a check on an installed hook that an existing acceptance test covers, not a rule to decide. Items: Q-198.
- **g4-n04.** These are unmeasured facts about outside providers, and the text already says how to act until they are known. Items: Q-200, Q-206, Q-208, Q-218.
- **g4-n05.** Start-at-login is not built, and its own plan runs these checks before building. Items: Q-416, Q-417.
- **g5-n01.** These are facts for the builder to look up while building the 'needs a spec' message; none changes a rule. Items: Q-243, Q-244, Q-245.
- **g5-n02.** The text already says the author's family is only declared and proves nothing; no rule changes. Items: T-119.
- **g5-n03.** This is a build-time lookup of which message carries the model name; until it is known, an unreported model already earns no credit. Items: Q-253.
- **g5-n04.** The refusal does not block the work: asking with read tools off accepts uncommitted files, and the operator chose this split in December. Items: T-120.
- **g5-n05.** The review still runs and says that the tests did not; the operator can run the same commands in their own tool, and the sandbox guards against code from others with nobody watching. Items: T-121.
- **g5-n06.** The operator chose on 2026-12-18 to keep one set of review rules, for the home project only; the text already says that reads in other projects stay advisory. Items: Q-259.
- **g5-n07.** A fixed reserve for each tool's output was already chosen and built on 2026-12-19; calls that Delphi cannot see are a stated limit for the builder to measure. Items: Q-260.
- **g5-n08.** The text already calls the review marker a visible record and not proof, and tying it to a review receipt is already the agreed next step. Items: T-124.
- **g5-n09.** The text already says that a quote is only the agent's report; it guards merges as a record, and no change is proposed beyond keeping it. Items: T-126.
- **g5-n10.** The rule is already described as an extra safeguard and not as the control, which is all the item asks for. Items: T-127.
- **g5-n11.** The refusal prints the one command that does the same job, so nothing is blocked, and it keeps the tool away from pull requests that change merge controls. Items: T-128.
- **g5-n12.** It touches only unattended seats, where a limit is reasonable, and does not affect the operator's own sessions. Items: T-135.
- **g6-n01.** The rule guards a real boundary: a host that read hostile text could steer Delphi to an address carrying your data, and the host can still read the page itself and hand it over. Items: T-139.
- **g6-n02.** You chose to deny all fetches in this rare case on 2026-12-18, with the argument against it in front of you, and the message says how to repair the list. Items: T-140.
- **g6-n03.** It carries out your own rejection of a website, asks nothing, and already states what it does not cover. Items: T-141.
- **g6-n04.** This tool list is your own choice; it shapes the scout's role and does not claim to be protection. Items: T-142.
- **g6-n05.** The card guards what leaves the machine, since an address written by a model can carry private text, and an attended host session can already use its own fetch tool. Items: T-143.
- **g6-n06.** The limit controls which files Delphi opens for a caller that has only Delphi's tools, which is a real boundary; it does not claim to limit the host. Items: T-157.
- **g6-n07.** The direct actions are built and available when the app holds the grant to request work; the clipboard is only the fallback without that grant. Items: T-161.
- **g6-n08.** It stops Delphi's own agents from widening what they may read, which is a kept boundary, and the rules already say a host can read files directly. Items: T-165.
- **g7-n01.** The daemon's update code sets this itself; it never reaches you. Items: Q-420.
- **g7-n02.** These are test questions about moving to the new key store, which is not built; if you choose the plain confirmation above most fall away, otherwise the builder answers them in tests. Items: Q-427, Q-428, Q-429, Q-430, Q-431, Q-432, Q-433, Q-434, Q-435, Q-436, Q-437, Q-438.
- **g7-n03.** A builder's compatibility test for the update output, with no effect on what you do. Items: Q-439.
- **g7-n04.** Passage and typed pins were moved to a later slice with its own review; the daemon refuses them until then. Items: Q-454.
- **g7-n05.** You decided on 2026-12-11 that the app has no timers. Items: Q-455.
- **g7-n06.** A technical check of one line of the window's security policy, which also has other protections; the builder can test it. Items: Q-456.
- **g7-n07.** It is defined as four hours; crossing midnight does no harm. Items: Q-477.
- **g7-n08.** The check only guards against accidents on trust-raising acts, the text says so, and no change is proposed. Items: T-232.
- **g7-n09.** These concern the frozen console; the second key press protects an approval mode, and the refused paths come from model text. Items: T-235, T-236.
- **g7-n10.** This applies only to the frozen console's reader; the app opens such links, and the chapter already follows the later rule. Items: X-84, X-550, T-238.
- **g7-n11.** The daemon's own code and tests hold the current list of reads; the old count was for its day. Items: Q-485.
- **g7-n12.** Row 49 of the checklist is open and already records this as a check to make before the console goes. Items: Q-480.
- **g7-n13.** Chat already compares against the current budget; which call it uses is a builder's detail. Items: Q-481.
- **g7-n14.** The title row says 'not checked' for such a workspace; the badge holds only numbers by design. Items: X-523.
- **g7-n15.** The rules already order the sends and run each turn as its own task; the history detail is the builder's. Items: Q-442.
- **g7-n16.** Cancelling one mission's tasks is available to the app but no screen needs it yet; nothing is broken. Items: Q-443.
- **g7-n17.** These are details of closing missions, which is not built; the builder settles them within the rules above. Items: Q-444, Q-445, Q-446, Q-447.
- **g7-n18.** No release ships a Linux app. Items: Q-449.
- **g7-n19.** An app change can still fail before its commit point and roll back, so the reply stays possible; the later text governs only what happens after that point. Items: X-298.
- **g7-n20.** You decided on 2026-12-15 'not now' for editing plain settings without the ratify permission, which is given once. Items: T-223.
- **g7-n21.** The block protects secrets in a diff from an old daemon, and updating the daemon clears it; the item itself proposes no change. Items: T-228.
- **g7-n22.** Editing by connector name is not built; the plan has you pick a connector from a list, and the names need the private permission. Items: Q-458.
- **g7-n23.** Reference and naming questions for the builder of settings editing; the unbuilt inventory answers them and none changes a rule. Items: Q-460, Q-461, Q-467, Q-468, Q-469.
- **g7-n24.** Internal commit bookkeeping; the app is told 'may or may not be in effect', and the daemon settles it by itself. Items: Q-463, Q-464.
- **g8-n01.** The librarian is a reserved name for a role that is not built, so it needs no lessons file, and the amendment already says so. Items: Q-371.
- **g8-n02.** The text already chooses exact matching and says the candidates list will show whether that is enough; there is nothing to decide until that list is built. Items: Q-373.
- **g8-n03.** The text deliberately leaves showing images to a model for a later spec, and nothing in this chapter depends on it. Items: Q-399.
