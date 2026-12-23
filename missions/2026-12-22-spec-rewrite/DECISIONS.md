---
id: rewrite-decisions
title: "Decisions from the operator's review"
author: orchestrator
timestamp: 2026-12-23T06:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Decisions from the operator's review

What was decided for each of the 1,032 entries in `REVIEW-LIST.md`, and by whom. The chapters cite these ids as `review:<id>`.

- **Operator**: answered on the review page, one by one (decisions) or for a whole list at once (cleanups and "no change").
- **Followed**: not answered there. The architect's recommendation was followed on the operator's instruction of 2026-12-22, verbatim except that the architect's theme name is replaced by the role id in brackets: "i've been doing the rules review and i've agreed with [@architect] nearly every time. can you use what's done and follow [@architect]' recommendation for the rest?"

That instruction settles the text of these drafts. It approves no spec, merges nothing and changes no charter. A rule marked "waits for the charter change" does not hold until the operator ratifies that change.

| Kind | Operator | Followed |
| :-- | --: | --: |
| Decisions | 91 | 141 |
| Agreed changes | 0 | 319 |
| Text cleanups | 393 | 0 |
| No change needed | 88 | 0 |

## Where the operator chose differently from the architect

- **g3-d26. Unattended Antigravity work without a proven sandbox** B: Allow all of it and accept the gap, stated plainly
- **g4-d02. May GitHub Copilot build, or only read?** B: Allow it as the code does now and correct the guide (no extra step, less proof)
- **g4-d24. Memory in folders that are not projects** B: Use the default project everywhere, as you first decided (consistent, but lessons from unrelated folders meet)
- **g4-d25. What '/new' forgets** A: Keep the short digests and say so at '/new' (continuity)

## Still open

- **g1-c06.** Whether a yes in Delphi's own chat on this machine may also answer a card that raises trust or creates a standing permission is still the operator's question. Apply the rest of the change.
- **g1-c14.** What a woken agent may do besides reading (for example, write marked local notes) is an open question with the other questions on watches; until answered it is read-only.
- **g8-c24.** Whether the 'wait for the real-documents report' condition is waived is still the operator's to say. Keep the condition as it stands and list the question.

## Where two results clashed

- **g2-d06 and g8-d19.** The first lets the operator's own approval widen a role; the second keeps a ban on doing so in one workspace. The operator answered the first, so it holds, in one workspace too. Team and bundle overrides may still only narrow.
- **g2-d18 and g5-f06.** The operator dropped the special commit path one by one (g2-d18) and approved a cleanup that mentions it in a list (g5-f06). The first holds.
- **g4-d22 and g7-d03.** Both are the architect's recommendations. The architect chose g4-d22: the app sets a host session's project under the existing `request` permission, with no permission of its own and no charter change.
- **g3-d21 and g4-c15.** For a Council the operator attends, the operator's answer holds: it pauses at the ceiling, shows the tokens and continues in one step.

## Waiting for a charter change

Each needs its own ratification by the operator.

- **g1-c12.** The charter would say that the launcher makes the fresh home for an authorized run and copies in the release files and a reduced configuration without credentials; you would ratify this wording separately (unattended-work)
- **g1-d05.** Unattended commands outside the sandbox (access-and-tools)
- **g1-d29.** Charter list of what the red team protects (posture-and-invariants)
- **g2-c06.** There are thirteen canonical roles, listed in one place; the charter's role table gains the missing ones in a separate change you make (roles-and-manifests)
- **g2-d11.** Asking the orchestrator to make an edit itself (the-orchestrator)
- **g2-d18.** Who commits a spec the architect wrote (host-worker-reach)
- **g4-d03.** Destructive shell commands inside a task's own work folder (access-and-tools, approvals-and-cards)
- **g5-c04.** The charter, the spec template and the spec-writing skill would state the current review rule for new specs: a review by another model family or a full Council, a Panel or waiver only by your words (approving-a-spec)
- **g5-c19.** Only you remove the 'needs human review' label; otherwise it stays until the pull request closes (merging)
- **g5-d01.** What replaces numbered specs once chapters take over (spec-gate-and-current-set)
- **g5-d04.** Choosing a Panel when another family is available (approving-a-spec)
- **g5-d10.** What counts as software too small for a spec (spec-gate-and-current-set)
- **g6-d22.** Scripts in the scratch folder (retrieval, spec-gate-and-current-set)
- **g7-d17.** Answers given through screen sharing (chat-and-retirement, driving-from-the-app, posture-and-invariants)
- **g8-c10.** The charter would name the real tool, `suggest_rule`, and say that proposals are kept as events in the mission log (learning, memory)
- **g8-d02.** May an unattended run accept new release files? (install-and-update)

## Decisions

| Id | By | Result |
| :-- | :-- | :-- |
| g1-d01 | Operator | **Terminal "yes" while a Delphi-started program is running.** Remove the refusal. Typing yes in your own chat works while seats and your own commands run. Keep the checks that the answer comes from your chat session and not from a program Delphi started. |
| g1-d02 | Operator | **Answering cards inside tmux, screen or ssh.** Accept yes in tmux and screen on this machine. When Delphi can see that you came in over ssh, treat it as an answer from off the machine: use the app, or a relay reply with a code. Fix the remote-work guide to say this. |
| g1-d03 | Operator | **Web searches after a task reads something private.** Web searches and fetches run without a card after a private read, and the run record shows each query. Connector writes, relay and mail still ask. A task that has also read untrusted text still gets that separate card, so say in the text that some cards will remain. |
| g1-d04 | Operator | **Saving, printing or copying a private page locally.** Save, print or copy the page on your machine when you ask, with its label on the output and no question. Keep refusing bundles, publishing, public repositories and clients on other machines. Keep the separate limit on long quotes from stored sources. |
| g1-d08 | Operator | **Building after the chat has read web text.** Show one Red card and, on yes, start the worker at the lowered trust level once the safety check is built. Until then, replace the refusal with a clear message and the next step, such as starting the build from a fresh message. |
| g1-d10 | Operator | **Isolating the no-tools reader of untrusted text.** Let Claude read untrusted text with all tools, connectors and hooks off, and drop the planned isolation. Subscription-only users keep the reader. Record that this replaces your earlier answer. |
| g1-d11 | Operator | **Web access for unattended seats.** Block the shell's network in unattended seats, except for a list of sites you ratify. Offer a ready list of common package registries at setup so builds do not fail. Web research keeps its own tools, and agy is recorded as not controlled until tested. |
| g2-d01 | Operator | **Talking to a specialist directly from the first message.** Remove the interactive list. You name any role and it answers from the first message, unless you have put it on your forbidden list. |
| g2-d02 | Operator | **What the administrator's action card checks and covers.** Delphi builds the exact command from the chosen action and checked fields, shows any outside folder on the card, and runs it once you approve. A refresh or scaffold you asked for just happens; adding a bundle or pinning a connector still asks. The missing step that runs the approved command must be part of this work. |
| g2-d18 | Operator | **Who commits a spec the architect wrote.** Drop the special path. The session you are in commits the architect's text, names the author, and checks that the change equals that text; you approve once, at the merge. |
| g2-d19 | Operator | **Letting the architect's worker save its own drafts.** First build the check that Delphi obeys only approved text. Then the architect's worker saves drafts with the host's normal tools, amendments are ordinary pull request edits, and an approval-like line gives a warning. |
| g2-d20 | Operator | **Merging on GitHub instead of through Delphi.** Your merge on GitHub counts. The next Delphi merge command lists all such spec changes, you confirm them together once, and they are recorded; until then Delphi says clearly that it is still using the older text. |
| g2-d24 | Operator | **Agent notes used before you have reviewed them.** A role may find its own recent notes when it searches, labelled 'unreviewed', for about 30 days. Notes touched by outside text stay out, and always-loaded instructions still need your approval. |
| g3-d01 | Operator | **Label unproven notes and handoffs as private?.** Store every note and handoff at once and mark it private unless the text is shown to be public. You see no question, and you can clear the mark in one step. |
| g3-d02 | Operator | **Read-only Delphi workers can edit files in Copilot.** Give Copilot its own worker files, with one worker per role and one set of hooks. If both the plugin and the files are present, the files win. Until that is built, say plainly in the connect output and the guide that the limits do not hold there. |
| g3-d26 | Operator | **Unattended Antigravity work without a proven sandbox.** B: Allow all of it and accept the gap, stated plainly |
| g4-d01 | Operator | **Subscription CLIs in projects that contain untrusted files.** Start the CLI as a trusted builder. Lower its trust only when it opens or searches a file marked untrusted, and say which file caused it. Write down that reads made through the CLI's own shell are not seen. |
| g4-d02 | Operator | **May GitHub Copilot build, or only read?.** B: Allow it as the code does now and correct the guide (no extra step, less proof) |
| g4-d03 | Operator | **Destructive shell commands inside a task's own work folder.** Add 'allow for this session' to the card for destructive commands that clearly stay inside the task's own folder. Keep asking every time for unattended runs, for work that has read untrusted text, for commands Delphi cannot fully read, and for anything outside the folder. You must approve the small charter change yourself. |
| g5-d01 | Operator | **What replaces numbered specs once chapters take over.** Make the chapter the thing you approve, cite, claim and build against, using a short readable chapter id. Change the tools first; until they accept chapters, the numbered specs stay in force. Then retire the numbers in one step. |
| g5-d02 | Operator | **What evidence approves a new spec today.** Delphi shows you the review, its result, the exact revision and the line 'asking family not verified'. Your approval naming that revision accepts it, and Delphi writes the review id into the record so you never have to say it. |
| g5-d03 | Operator | **How exact your words must be to waive review.** Say in your own words that you waive the review. The session records your words and the exact text version they cover, and a later edit needs a new waiver or a review. |
| g5-d12 | Operator | **Automatic merging started by an agent.** Only you can start automatic merging, at a terminal, and the command refuses a quote. In chat you can still approve named pull requests, the whole current queue or named slices. |
| g5-d14 | Operator | **How agents run the final checks.** An agent may run the finish command with its checks option when your tool allows it. It never uses it to get past a prompt or a refusal. AGENTS.md, the skill and the stop check all say the same thing. |
| g5-d16 | Operator | **Builds from tools Delphi cannot count.** Copilot, agy and Codex sessions may build when the machine's load allows it and their own tool permits it. The agent says the build may not be counted. |
| g5-d17 | Operator | **Your word against the machine's load limit.** When you say 'build it now', the agent tells you the load in one line, uses the existing override and starts. The override is recorded, and an agent never uses it on its own idea. The skill's 'never override' line changes to match. |
| g6-d01 | Operator | **Publishing a page that contradicts a validated fact.** Publish the page and show the statement under 'Contested' beside the validated fact, with the fact named first. Never drop the statement silently, because the model that spotted the conflict can be wrong. |
| g7-d01 | Operator | **The app's Connect button cannot finish.** The app shows the exact plan, and one click on Confirm & Run connects, updates or removes the host with no typed phrase. The daemon passes on consent tied to that one plan and it works once. Add Remove and Copy Command. Do not add a public command-line option that skips the question. |
| g8-d01 | Operator | **Does clearing the prompt history clear every copy?.** Correct the promise. Purge clears the prompt history, then lists every other log that still holds your prompts, with its path and size. Give the artifact prompt log a stated keeping time as well. |
| g8-d02 | Operator | **May an unattended run accept new release files?.** A run with nobody at a terminal goes ahead on the files you already approved and prints one line saying new release files wait for `delphi update`. An interactive start may accept them. The charter names only `delphi update` today, so add one line to it for interactive starts. |
| g8-d03 | Operator | **Refuse unsigned tagged releases by default now?.** Look at the doctor on your installs first, because that half of your condition is unchecked. Then refuse unsigned tagged releases by default, with `--allow-unsigned` as the way past. Development and source builds are not affected. |
| g8-d04 | Operator | **What checks a download made by delphi update?.** `delphi update` runs the installer's build-record check by itself and asks nothing. If that check cannot run on a machine, a valid release signature is enough, so nobody needs an extra tool to update. |
| g8-d05 | Operator | **Who vouches for text published to a shared store?.** Publish reads the trust level from the file's own record and never raises it. A file with no record is still publishable, at agent-made at most, and the preview says its history is unknown. Remove `--promoted`. |
| g8-d06 | Operator | **Must trust approvals be typed at a terminal?.** One approval for each act, at a terminal or in the paired app, covering the exact bytes. For a service, it covers the address and the exact tool list, and Delphi asks again only if they change. Publish signs in the same step. Typing a token or key stays at the terminal. |
| g1-d05 | Operator | **Unattended commands outside the sandbox.** While you are present and have chosen mission-auto, ordinary commands run without a card. Destructive commands still ask, and tasks that read untrusted text still may not run them. Unattended runs keep the card. You must approve the charter change first. |
| g1-d06 | Operator | **Always-allow rules for python, node, bash and similar.** Honour a ratified rule that names an exact command, such as python3 -m pytest, and show one warning when you ratify it. A rule with a wildcard after an interpreter is refused at that moment with the reason, not silently ignored later. |
| g1-d07 | Operator | **Your deny hooks on Claude Code seats.** Run your deny hooks on every action Delphi sees from these seats, including those a mode lets through. Keep dropping native hooks that could approve. If a seat's action does not reach Delphi, say so in the run record. |
| g1-d09 | Operator | **What the chat may see of untrusted text.** Give the orchestrator the passages, search results and its own earlier replies as labelled text, and lower the turn's trust. Turn this on only when the mid-turn trust check is built. Then "do what you just suggested" works. |
| g1-d12 | Operator | **Changing privacy labels on your words.** An agent may add private or confidential on your words. When you ask it to clear a label or mark something internal, it prepares the change and you confirm once in the app or with a yes in Delphi's own chat. You never need to type the terminal command, though it still works. |
| g1-d13 | Operator | **Asking before private material goes in a document.** If your request names the item, use it without asking. Otherwise write the draft with placeholders and ask once for the whole document, paraphrases included. The document keeps its private label. |
| g1-d16 | Operator | **Checking connector identity at each Claude launch.** Match connectors by tool name and keep the card for each call that writes or sends. Drop the version list and the id check, so a Claude update no longer takes your connectors away. |
| g1-d17 | Operator | **Finishing the "trust this sender" design.** Keep it as a plan marked not built, with the missing parts listed. One-item approvals work until then. Finish the design before anyone builds it. |
| g1-d21 | Operator | **Run limits in dollars.** Let the run limit take a token count or a share of your plan. Keep dollars only for paid API access. If the plan share cannot be read, say so and use tokens. |
| g1-d28 | Operator | **When macOS blocks a background start.** Start from the terminal instead, and say what macOS blocked and how to fix it for good. For a repeated keychain question after an update, show a message that names the cause, because a fallback does not help there. Test both on a real Mac first. |
| g2-d03 | Operator | **Administrative cards that expire after five minutes.** Use the one common card limit and drop the five-minute rule. When a card expires, let you raise it again in one step, as a new card with a new identity. |
| g2-d04 | Operator | **Administrative proposals after reading outside text.** Once Delphi builds the command itself, show the card with a clear 'influenced by outside text' mark, and point out any value that came from that text. Until that is built, keep the refusal and have the administrator give you the command to run. |
| g2-d05 | Operator | **Defining your own roles.** Remove the promise, and say plainly that you add a craft as a bundle specialist under a shipped role. Have the orchestrator offer to draft that specialist when no role fits. |
| g2-d06 | Operator | **Widening a shipped role's permissions yourself.** Your own override may give a role more, such as one more folder. The approval shows the full change, labelled as a widening. Team and bundle overrides may still only narrow. |
| g2-d07 | Operator | **Who answers when you name a role in an inquiry.** The role you name leads and gives the answer. The scout, red-team and validator still do their inquiry steps behind it. |
| g2-d08 | Operator | **Small changes without a spec: one approval or two.** When you are present, Delphi makes the isolated copy at once and asks you only at the merge. Unattended work keeps both approvals. |
| g2-d09 | Operator | **The default five-dollar limit on a mission.** While you are present, show a warning in tokens or plan share and keep working. Unattended runs keep a hard stop in the same units, and other model families' seats keep their own caps. |
| g2-d10 | Operator | **Using personal details in an inquiry on your word.** When you say so, the orchestrator may put the detail you named in a brief to a worker of the same model family and provider. Records, web queries, scratch files and other families never get it. |
| g2-d11 | Operator | **Asking the orchestrator to make an edit itself.** The orchestrator still hands work on by default, but makes a small code or docs edit itself when you tell it to. Specs and other governed files keep their own rules. |
| g2-d14 | Operator | **New homes for controls that live in the old console.** The app gets theme review, the administrative card and the switches for solo mode, blocking and addressing roles. Chat keeps its commands and can also answer the administrative card; drop the floor notice, and do not delete the old console until these work. |
| g2-d23 | Operator | **A spec without an 'Options considered' section.** Keep a missing 'Options considered' section as a warning for good, shown when you approve the spec. Change the repository test so that it no longer fails on it. |
| g2-d25 | Operator | **File paths in messages between your own projects.** Messages between your projects on this machine may name file paths and ordinary projects. A private project's name is still refused, and the refusal says which word to change. |
| g2-d26 | Operator | **Messaging when one app holds two conversations.** Allow sending, shown as 'one of N sessions in this app', and tell the sender that replies cannot be read there yet. Reading stays refused until the host can tell the conversations apart; if any of the N has read outside messages, the message carries that label. |
| g3-d03 | Operator | **Protect plugin files you edited when removing Delphi.** Let the host's own uninstall do the work. Have the removal plan say in one line that edits inside the plugin folder are lost, and point to your own skills and settings as the place for changes that last. |
| g3-d04 | Operator | **How you confirm a connect or update.** Show the plan, then ask one [Y/n], the same for every host. A yes to updating the plugin after a Delphi update covers the whole act. Keep the typed phrase only for a plugin source other than the default. |
| g3-d05 | Operator | **Let a session you are driving run connect.** When you ask in a session you are driving, it shows the change and makes it, and the host's own permission prompt applies. The daemon, Delphi's own tools and unattended runs are still refused. A plugin source other than the default still needs your typed phrase. |
| g3-d06 | Operator | **Refusing when Copilot's plugin looks different.** Show what is different or left over, ask one [Y/n], then finish the job and record what was found. You never have to copy commands out of a refusal. |
| g3-d07 | Operator | **Which copy of a host program Delphi will run.** Find the program on your PATH when it is not in a known folder, show the resolved path in the plan, and only caution about group-writable folders. Installs through nvm, mise or a custom folder then just work. Still refuse folders anyone can write to and programs owned by another user. |
| g3-d08 | Operator | **Limits that stop a host's own work.** Remove the prompt caps, accept long questions, set the open-Panel cap high enough that only a runaway loop meets it, and adjust an odd reading budget with a note. Reading still stops at its token budget. |
| g3-d09 | Operator | **Messaging, GitHub and tool-setup instructions for hosts.** Serve the three skills and the messenger role to your host, each opening with a line that Delphi's approval cards do not apply there and the host's approvals do. Keep Council moderation inside Delphi, and drop the listed name that has no skill file. |
| g3-d12 | Operator | **Unbuilt extra checks at merge time.** Check that a newly approved spec cites its review or your written waiver, and accept any review the current rules accept. Report a missing citation in the ordinary pre-commit check, so it never surprises you at merge. Drop the switch and the hook comparison. |
| g3-d13 | Operator | **When to repeat live checks of each host.** Before a release, run the checks only for hosts whose version changed, and do the open list once. Let the health report show the last version checked. A check that cannot run is listed as unproven and does not hold the release. |
| g3-d14 | Operator | **Size ceilings on role instructions.** Keep size plus 10 percent and the orchestrator's hard cap, and retire the tighter ceiling. A raise goes in the same pull request as the text, shows its token cost in the report, and merges on your words in chat. |
| g3-d18 | Operator | **Earlier rulings during a Council's blind first round.** Leave past Council records out of everything a first-round seat can search, including file search and remembered notes, not only the knowledge base. Agents find them everywhere else, and later rounds still see matching rulings. If you name a ruling in the question, the seats may read it. |
| g3-d20 | Operator | **Confirming your choice again after a one-family Panel.** The choice you give your host settles the decision in both cases. The record says the host reported it and that the Panel was one family, and you can reopen it. |
| g3-d21 | Operator | **Token ceiling that ends a Council you started.** When you are present, pause at the ceiling, show the tokens used, and let you continue in one step. Without you, stop as today but keep the seats' answers in the record, so you can finish it later without paying twice. |
| g3-d22 | Operator | **Default budget for seats from other model families.** Allow three seats and 400,000 tokens per call by default, so a three-family Panel works without setup. Set no mission limit while you are present, but keep the 20 seats per mission you approved for unattended runs. |
| g4-d04 | Operator | **Usage limits on jobs you start yourself.** Jobs you start show the expected tokens and share of plan, then run. No typed word and no built-in ceiling. Jobs that start by themselves, or that Delphi's own agents start, keep the limits, and any limit you set yourself still holds. |
| g4-d05 | Operator | **What happens when only a weaker model is left.** When you are present and a task is under way, continue on the weaker model with a clear notice, and keep the approval mode you chose. Mark the result with the model that made it. New and unattended tasks still wait and ask. |
| g4-d06 | Operator | **Default block on expensive models.** Set no cost limit by default. A model you chose works at once, and the health check names the expensive ones. When Delphi picks the model itself, it prefers standard-rate models and says so if it goes higher. |
| g4-d07 | Operator | **Extra confirmations on commands you type yourself.** The four commands print what they will use or create, then run. When one of Delphi's agents starts them, they still refuse or ask. |
| g4-d10 | Operator | **Commands your host agent may not run for you.** Let your coding tool run all three when you ask, and keep refusing them to Delphi's own agents. Sign-in works only for a connector you already ratified, and you finish it in your browser. The health check shows when start-at-login is on and how to turn it off. |
| g4-d11 | Operator | **Two-worker cap when spending is unknown.** Do not build the two-worker cap. Keep your 90% line, estimate running work from the session's average, and label the figure as an estimate. Unattended runs are held by their own token limits instead. |
| g4-d12 | Operator | **What a spending limit covers.** The limit applies to each session, and every place that shows it says 'this session only'. Show it in tokens or share of plan where those figures exist. |
| g4-d14 | Operator | **Token and dollar stops on work you are watching.** When you are present, warn at the limit and keep going, with a stop button in reach. Unattended runs still stop there. State the built-in limits in tokens, not dollars, and always obey a limit you set yourself. |
| g4-d15 | Operator | **Card on first use of a connected service.** Reads you ratified run without a card. The ratify screen names the model providers that will see the data. Delphi asks again if a different provider would see it, or if an untrusted task wants to send a search. |
| g4-d17 | Operator | **Stopping an agent that repeats itself.** When you are present, warn the agent, alert you, and let it continue. With nobody watching, stop it as now. Reading many different files should not count as repeating. |
| g4-d24 | Operator | **Memory in folders that are not projects.** B: Use the default project everywhere, as you first decided (consistent, but lessons from unrelated folders meet) |
| g4-d25 | Operator | **What '/new' forgets.** A: Keep the short digests and say so at '/new' (continuity) |
| g4-d26 | Operator | **When a CLI updates itself overnight.** After an update, run the small test automatically at the next use or when idle, and tell you the tokens it used. Until it passes, the CLI works at the limited level. If it fails, say what to do. |
| g4-d27 | Operator | **Deleting Copilot's leftover task files.** Delete the folder once the task and all its retries have ended, after the log has what it needs. If Delphi crashed, remove leftovers at the next start. |
| g4-d29 | Operator | **Live signals the app needs before the console goes.** Before the old console is deleted, the app must show live tokens, 'quiet for 3 minutes' and 'repeating itself', with a stop button beside them. Drop the cap meter. |
| g5-d04 | Operator | **Choosing a Panel when another family is available.** Accept a Panel whenever you say so. Delphi still suggests another family first, and the record says it was a Panel and not an independent review. |
| g5-d08 | Operator | **Whether to block Delphi's own builds without a spec.** Delphi refuses to start a software build on its own seats when no approved spec is named, and the refusal offers to draft one. Documents, notes and anything you do in your own tool are never stopped. |
| g5-d09 | Operator | **How much machinery decides the 'needs a spec' message.** Show the rule in Delphi's own repository and in projects you opted in. Everywhere else Delphi says a spec is optional. |
| g5-d10 | Operator | **What counts as software too small for a spec.** Changes with no effect on behaviour need no spec. A bug fix that restores what an approved spec already says needs no new spec or amendment; its pull request names that spec. A fix that names no spec stays inside the limit the merge command already applies: at most 2 files and 100 lines, and no protected files. |
| g5-d15 | Operator | **The check that stops an unfinished builder once.** Keep one refusal, but only for a missing tracker or commit line, and only on the branch the builder worked on. Stop asking for the test record until the rule on running checks is settled, then add it back and count how often it helps. |
| g5-d18 | Followed | **The unbuilt session notes and start summary.** Build a short summary at session start showing who is building what and which claims are live. Drop the separate notes and remove the empty notes list from the status command. |
| g6-d02 | Followed | **Approval card when a Delphi agent asks for research.** When you ask an agent something and it has read nothing untrusted, it starts the research at once and tells you the topic. The card stays when it has read outside text or acts on its own. Delphi's own record decides which case applies, never the agent's word. |
| g6-d03 | Followed | **Token limits on work you start yourself.** Work you ask for shows its spend in tokens and plan share and carries on. Limits still stop background work, automatic pages and work an agent starts. Using another model family's tokens keeps its own rule. |
| g6-d04 | Followed | **Volume limits on research handed to Delphi.** Keep the size limit on each call. Past an hourly, per-run or workspace figure, save the research anyway and show one notice naming the session and the amount. |
| g6-d05 | Followed | **Copying and printing text kept for reading only.** Copying, printing and writing a local document or deck work, with a short notice that the licence is unknown. The file keeps its mark, so Delphi still refuses to send, bundle or publish long passages from it. |
| g6-d08 | Followed | **Older research pages still waiting for review.** Show a dry-run list, then convert the old pages to library sources marked not validated and retire the one-by-one review. Pages you already rejected stay out, the original files are kept, and you can discard any converted page. |
| g6-d09 | Followed | **Agents searching text you chose to keep private.** Index the private text so your own agents can find it, labelled private. Follow your existing setting on whether private text may reach models, and keep it out of web queries, bundles and exports. |
| g6-d10 | Followed | **Trusting or rejecting a website from the app.** Give the app a list of waiting websites, each with its claims and the choices trust, reject and not now. Chat shows the waiting count and the exact command to type. |
| g6-d11 | Followed | **Second approval after an approved search.** Approving the search also approves reading its results, within the usual page limits, and the card says so. Websites you rejected stay refused, and links found on the pages are not followed. |
| g6-d16 | Followed | **Review before facts are validated automatically.** Run one Council review before the first use, and have it check that the four requested changes are built. Schedule it when you want the feature, so it does not become an open-ended block. |
| g6-d17 | Followed | **Facts whose expiry date has passed.** An expired fact or library claim stays in results marked 'review due', does not count as validated, and can be confirmed again in one step. Retire it only when it is shown to be wrong or replaced. |
| g6-d19 | Followed | **Turning automatic page building back on.** Use the shorter test and finish only its open parts: serious errors in the openings, and tokens per page. You already judged the pages good. You can switch automatic rebuilding on for your own install at any time. |
| g6-d23 | Followed | **Shared research that names something private.** Show the result with a private label and mark the session, so later outgoing actions are checked. Keep hiding it when you have set private text to stay away from models or marked the project private. |
| g6-d24 | Followed | **Confidential claims across projects.** A confidential claim appears only in its own project. Other projects see a count of what was held back, so you know to open that project. The check must be built, since none was found. |
| g7-d02 | Followed | **Deleting the old console with open checklist rows.** You can waive any open checklist row, or the one-day trial, by saying so. Your words, the date and the row are recorded, and the old console can then be deleted. You still merge the deletion yourself at a terminal. |
| g7-d03 | Followed | **In-app consent for host project pinning.** The app asks once, in plain words, and then gives itself only the permission to set a host session's project. It uses the key it already has and logs the change. Approving a spec commit from the app relied on the same unbuilt second key, so that act stays at the terminal until it gets its own design. The charter keeps permissions at a terminal, so it needs one narrow exception. |
| g7-d04 | Followed | **What a paired app key may do.** Approving a pairing code at the terminal offers the same permissions as pairing from the terminal, including the private question with yes as the default. The terminal lists what the key will get before you accept. Where the sandbox is off, the code gives read and request, as terminal pairing does. |
| g7-d05 | Followed | **Typing a code for each app-started update.** Once you give an app key the update permission, one click installs the newest stable release. The typed code becomes an option for people who want it. The terminal says this when you give the permission. Keys that already hold it keep the code until you agree once, so no old key gains power silently. |
| g7-d07 | Followed | **Settings the app refuses to change.** The app can change every setting except a short list: secrets, remote access and its second factor, untrusted folders and the dollar budget. Changes that widen what Delphi may do show the full diff and take one confirm. Pace and solo mode work in both directions. Block by kind of setting, so a new setting that touches one of those kinds is blocked from the start. |
| g7-d08 | Followed | **Saving a reply that quotes you.** The save works, and the entry is labelled private when it quotes you or carries private text. Build the read side first: every knowledge search and read, including those for host tools, bundles and exports, must skip private entries unless the reader may see them. Until that works, keep the refusal. |
| g7-d17 | Followed | **Answers given through screen sharing.** Reword the charter so that your own answer on this machine's screen counts as local, even when you reach the screen through screen sharing. Say plainly that Delphi cannot see who moves the mouse. Do not write 'whoever moves it': an agent that controls the screen must still never answer for you. You approve the new wording yourself. |
| g7-d18 | Followed | **Dependency checks for the app.** The app's native part gets the same daily and pull-request check for licences and security advisories. Existing findings are fixed, or waived with an end date, in the same change, so other work is not blocked. |
| g7-d19 | Followed | **System notifications for Red items.** You get a system notice when a Red item arrives and the window is hidden, and clicking it opens the item. Test this first in the unsigned release build. If macOS refuses it, keep the Dock bounce and badge and say so. The notice uses fixed words only, because it can show on a locked screen. |
| g8-d07 | Followed | **Does the second part of artifact capture need its review?.** Start the first part now. Run the one outside review while it is being built, so the second part does not wait. You are not asked about its tokens. |
| g8-d08 | Followed | **Exporting files made in a host session.** When 'inputs unknown' is the only reason, your export goes ahead and shows the label. It still stops when a known private or held source went into the file. |
| g8-d09 | Followed | **Keep copies of files with active content?.** Keep the copy, mark it as having active content, and refuse only the preview inside Delphi. You can still open the file yourself in your own viewer. |
| g8-d10 | Followed | **Web links in pages Delphi makes.** Allow ordinary links with the full address visible. When the task has read untrusted text, allow links only to addresses it really fetched and recorded as sources; any other address appears as plain text. Still refuse anything that loads by itself. |
| g8-d11 | Followed | **Bundle rules that block commands and reads.** While you are present, show the bundle's warning and carry on if you say so. In unattended runs, keep refusing, and treat 'ask' as a refusal. State plainly that host sessions get the guidance but not these rules. |
| g8-d12 | Followed | **The word filter for 'weakens the rules' text.** Text you wrote gets a warning that shows the matched words, and it is saved. Agents' proposals and outside bundles are still refused, with the line named. Call it a check for mistakes, never protection. |
| g8-d13 | Followed | **Confirming your own lesson commands.** No typed yes for text you typed yourself, at any scope: Delphi saves it, prints the rule and where it applies, and gives the undo command. Ask once only when an agent or Delphi worded the text and it will apply to every workspace. Merge the two teach commands. |
| g8-d14 | Followed | **Commands that ask again for what you typed.** The doctor lists the safe fixes and asks once for all of them. Naming a version is consent for the program and the workspace files together. A token command you type is run; one that came from a file or a bundle is still shown first. |
| g8-d16 | Followed | **Outside review before a rule applies everywhere.** Run the review only when an agent proposes a change to team files or to a role's instructions, and show the result beside the proposal. Rules you write, keep or promote apply without it. |
| g8-d17 | Followed | **What a lesson for all projects may mention.** Show the path, project name or private term that was found and save the lesson anyway. Agents' proposals are still refused. Sharing or publishing the text later still runs its own scan. |
| g8-d18 | Followed | **When a role's lessons file is full.** Keep the limit of 25, but let you merge or replace a rule in the same step. Name every rule that will not be loaded, both when you keep one and in the doctor. |
| g8-d19 | Followed | **May you widen what a role can do?.** Keep it. When a role lacks a permission, the message names the role that has it and offers to hand the work over, so you are not stuck. |
| g8-d22 | Followed | **The experiment that hides a new rule.** Remove the setting and its line in the report. Bring it back only as a finished feature when you want the measurement. |
| g8-d23 | Followed | **Search-test questions with only private answers.** Leave those questions out of the score and print how many were left out. |
| g8-d25 | Followed | **Spending limits for training runs.** Each case has a token cap and a timeout. Before it starts, the run prints the largest total those caps allow. A session total is optional, and dollars appear only where a provider reports them. |
| g8-d29 | Followed | **Updating a Homebrew or linked install.** If Homebrew owns the program, print the exact `brew upgrade` command and change nothing. For any other link, print one line with the real file and replace it. |
| g8-d30 | Followed | **Updating while work is running.** Wait with a progress line, but not forever: after a set time, or if a task is waiting for your answer, finish everything else, leave the busy workspace as it is, and print the command that completes it. A flag goes ahead at once. |
| g8-d33 | Followed | **Where console-only actions go next.** The app shows each of these, and a terminal command does each one. `delphi chat` gets only what is needed to answer a card. Make this list part of the check before the console is deleted. |
| g8-d35 | Followed | **The two-week trial of shared memory.** Keep the trial as the condition for new features that share between people. It does not hold back fixes, bundles, or sharing between your own agents on one machine. |
| g8-d37 | Followed | **When to confirm source-licence warnings.** Packaging prints the licence warnings and finishes. Publish, upload or mirror shows them in its one approval, not as a separate question. |
| g8-d39 | Followed | **Importing a single skill.** When you import a skill yourself, Delphi shows the full text and the roles and asks once; that is the approval and the skill loads. An import by an agent still waits for you. |
| g8-d40 | Followed | **Bundle skills too long to load.** A role can open a listed skill by name and read its full text, at the bundle's own trust level. Its scripts stay closed. |
| g8-d45 | Followed | **May the host start Delphi's daemon for you?.** First make the start command drop everything from the environment that Delphi does not need, and test it. Then the message may let your host agent start Delphi when you ask. Until that test passes, the present message stays. |
| g1-d14 | Followed | **Confidential material in PRDs and decks.** Keep the refusal for product requirement documents and decks when they are written out, and keep drafting free. The message names the confidential items and offers two ways on: drop them, or clear their label yourself. |
| g1-d15 | Followed | **Private mark on handoff notes.** Carry the private mark with the handoff note into the next session that reads it, and show one line saying why. Connector writes and mail then ask. Searches do not, if you accept the change to searches. |
| g1-d18 | Followed | **Limits on your own trust decisions.** Replace both hourly limits on your own decisions with a notice, and drop the 10-minute wait. Keep the limit on items that arrive by themselves. |
| g1-d19 | Followed | **Event watches and task rewind are only plans.** Keep both as plans marked not built, with the open questions written beside them. Nothing changes for you today. |
| g1-d20 | Followed | **Rewinding a task after something already left.** Do the rewind and list what stays in place, such as a sent message or an open pull request. If the rewind itself would delete unsaved work, that part still asks. |
| g1-d22 | Followed | **"Auto" harness setting and your chat's reader.** Keep the code and correct the text. On auto, your own chat turn may use the subscription to read. Off is still obeyed. |
| g1-d23 | Followed | **Who may start workers after a reading step.** Once the reader's answer reaches the orchestrator, only the orchestrator starts workers. The reader may suggest one in its answer. Until that change, the reader keeps its present way of asking. |
| g1-d24 | Followed | **Second authenticator code for authorized test runs.** Keep the code at the start and the present checks, and add no more. Also let you authorize and start a run in one go with a single code. State the limit plainly, and later hold the secret behind Touch ID. |
| g1-d25 | Followed | **Scripted run while Delphi is already running.** Build the limited pass. You create it once, and a script can then start a task in the running workspace and read that task's result. It can never answer a card, change trust or see other sessions. Until it exists, keep the refusal and its message. |
| g1-d26 | Followed | **Running the email relay as a service.** Let the relay start without a terminal, so you can run it as a background service. Keep its narrow powers, the card codes, the authenticator codes and the ratified sender list. Show in the app and in delphi doctor that a relay is running. |
| g1-d27 | Followed | **Loader variables for the Delphi service.** Keep refusing these variables for the service, write down the reason, and make the error message say it. Add a per-tool exception only when someone needs one. |
| g1-d29 | Followed | **Charter list of what the red team protects.** Add the two missing items to the charter: other model families' tokens and seats, and records that are later trusted. You ratify the change, and the red team's instructions then point to that one list. |
| g2-d12 | Followed | **Claiming work after you have already started.** In its own work folder and branch, a session with uncommitted changes gets a warning and its claim is recorded. In a shared folder the claim is still refused. |
| g2-d13 | Followed | **How sure Delphi must be before suggesting a role.** Aim for 9 in 10 on at least 30 real tasks. Delphi drafts the labels from past sessions and you only correct them in one pass; until then show the role as a suggestion, and fix the pricing-strategy miss. |
| g2-d15 | Followed | **How strictly a new theme is checked.** Show wording problems as warnings beside the theme when you approve it, and offer the red-team read as an option. Still refuse hidden characters, over-long text and phrases aimed at rules or tools. |
| g2-d16 | Followed | **Small commands an agent may not run for you.** When you ask, the session sets Claude Code's colours itself with a yes flag. Clearing the 'read outside messages' label stays a command you run at a terminal. |
| g2-d17 | Followed | **Keep the drawn characters after the console goes.** Drop the drawn characters with the old console and keep the small badges. Give the scout an alarm badge, and show surprise and alarm as still faces until the state changes. |
| g2-d21 | Followed | **Read tools on a host Delphi does not know.** Delphi's git and section-reading tools work inside the current project on any host. Anything sent to another model family is still refused when the host's read limits are unknown. |
| g2-d22 | Followed | **A writer worker on hosts with coarse tool control.** Make the writer worker on every host and tell it to use only the page tool. You can then hand writing to a worker anywhere. |
| g2-d27 | Followed | **Hourly limits on messages between sessions.** A message to a whole project counts once for the sender. The project limit still counts each receiver, and you can change both limits in settings. |
| g2-d28 | Followed | **Logging outside consultations in the mission.** Drop the promise of a log in the mission folder. Findings and session summaries remain the record of outside consultations. |
| g3-d10 | Followed | **Cancel a job started by another session.** A session stops its own jobs by default. When you ask it to stop another session's job, it names the job and its owner, then stops it. The app and Delphi's chat are the other routes. |
| g3-d11 | Followed | **Learning from a session log you point at.** Run the command when you type it, with no switch first. Keep the switch for learning that runs by itself when a session ends. |
| g3-d15 | Followed | **Which commands may trigger a skill.** Let your own skills name any program, such as terraform or docker, and warn on shell words like cd or echo. Keep the short list for skills Delphi ships. |
| g3-d16 | Followed | **Summary reminder when Delphi cannot tell who typed.** Count uncertain messages for this one reminder, so it still appears once, at the eighth message, on every host. They count as yours for nothing else. |
| g3-d17 | Followed | **Reminder after a long pause in Antigravity.** First check that Antigravity gives no signal. Then repeat the one-line reminder on your next message after a 30-minute gap, once per gap. If a signal turns up, use that instead of the guess. |
| g3-d19 | Followed | **A cheaper, quicker Council on request.** Let you ask for a quick Council on smaller models and label the ruling that way in its record. It never becomes the default and Delphi never lowers a Council by itself. It does not count as the required review of a spec unless you say so. |
| g3-d23 | Followed | **Two Copilot seats in one Panel.** Start the second Copilot seat when the first one's charge is settled, and show it as waiting. You get both answers, only later. If the first charge never settles, report the second seat as not run and do not wait forever. |
| g3-d24 | Followed | **Asking before a Panel on the host's own tokens.** The host says the plan in one line and starts when only its own model takes part. It asks you once when another family joins. |
| g3-d25 | Followed | **Throwing away an answer after a stray write.** Keep the answer and open it with a warning that names the changed files. Do not count it as an independent review or toward a Council's result until you accept it. |
| g3-d27 | Followed | **Tools for the seat that writes the ruling.** Leave its reading tools in place, so it can check a fact before it writes the ruling. Nothing changes for you. |
| g4-d08 | Followed | **Raising or lowering a role's model rank.** Show the exact change and take one yes at a terminal. That yes ratifies only this one setting. Any other waiting edit in the file stays waiting and is listed. |
| g4-d09 | Followed | **The '!' shell shortcut after the old console goes.** Drop the shortcut with the old console and say so in the release notes. Use a normal terminal for your own commands. |
| g4-d13 | Followed | **Reading the spending of your own sessions.** Your typed command works on every session, private ones too. When Delphi cannot match your coding tool's session, the tool may name it and gets the figure marked 'declared'. Private sessions stay refused to agents, and a declared figure never counts as a confirmed reading. |
| g4-d16 | Followed | **A 20% ceiling on Copilot use.** Do not block Copilot work you start. Show the share of the allowance it is expected to use. Unattended runs stop at 20% unless you set another share. |
| g4-d18 | Followed | **Only one console at a time.** Remove the rule with the old console. The app and chat can be open together, and the first answer to a card counts. Remove the unused part from the code too. |
| g4-d19 | Followed | **Blocking new windows while an unsandboxed command runs.** Remove the rule and the unused check. You can always open a new window, as today. |
| g4-d20 | Followed | **Reopening your last workspace in the app.** Open the last workspace if it is running, and show its name clearly with the list one click away. Otherwise show the list. |
| g4-d21 | Followed | **How much works in a moved, unlinked project folder.** Let your explicit choice of another project lift the hold. Allow reviews and Councils from the moved folder, marked as run without project memory. Keep refusing notes, findings and research there, and show the one command that relinks it. |
| g4-d22 | Followed | **A separate permission for choosing the active project.** Put project switching under the existing 'request' permission. An app that can only read still cannot switch. This replaces something you approved, so record it as your new decision. |
| g4-d23 | Followed | **Size limit on shared memory.** Save the entry you accepted. Past 200 entries or 256 KB, warn and suggest which entries to retire. |
| g4-d28 | Followed | **Small local models in a Council.** Use a small local model only when nothing else can fill the seat. Label its answer, and do not count it towards having enough voices. |
| g4-d30 | Followed | **Database queries that cost money.** Check the size first and run small queries at once. Ask above a limit stated in data scanned, with a starting value you can change. If the size cannot be checked, show the query and ask; an unattended run refuses it. |
| g4-d31 | Followed | **Trying out models nobody has rated.** Try unrated models automatically only on building tasks whose results are tested. You can still choose any model for research yourself. |
| g5-d05 | Followed | **Who may add a new model family mapping.** A new model is added on your word in chat, and Delphi shows you the model and the family it will be given. Changing or removing an existing entry needs your terminal. |
| g5-d06 | Followed | **Whether a small re-review needs the strategist too.** A re-review runs only the red-team. The strategist joins when the edit adds or removes a feature, a boundary or a slice, or when you ask. |
| g5-d07 | Followed | **The overdue check of the new spec template.** Close the old check as dropped, with the reason. Set one new check after the first three chapters have been built against. |
| g5-d11 | Followed | **Reading a pull request by its number.** Drop the number option in the review tool. You can still say 'review pull request 123'; the agent fetches the branch and names it. |
| g5-d13 | Followed | **Repeating the same words to approve slice merges.** Keep refusing the exact same sentence, but make the refusal helpful: it says the old approval ran out and shows a short line you can send, such as the same words with today's date. The new words must come from you. |
| g5-d19 | Followed | **Stopping after more than ten code conflicts.** More than 10 conflicts becomes a warning. The agent carries on and reports how many there were and which files. It still stops for files that control merging, or when it cannot tell which side is right. |
| g5-d20 | Followed | **Spending tokens to test Delphi's command hints.** Wait until the rewritten instructions are in place, then run the test once on two families, inside its token limit. Delphi asks before it spends the tokens. |
| g5-d21 | Followed | **Who looks for tests that keep failing at random.** Add one line to the release steps: run the script, and give each test that failed at random in two or more runs an owner. The agent preparing the release does it, not you. |
| g6-d06 | Followed | **Old size limits on saved quotations.** Drop both older limits wherever the full text is already kept. Keep only the total share limit for pages that Delphi deliberately keeps as excerpts, such as those with a rights notice or a summary-only entry. |
| g6-d07 | Followed | **Confirmation when packaging a bundle.** Packaging prints the licence warnings and finishes. Publishing, uploading and mirroring still ask, and show the same warnings again. |
| g6-d12 | Followed | **Logging the text of approved searches.** Keep the words of an approved search in the local log, as for every other search. A search withheld by the privacy check still leaves no text. |
| g6-d13 | Followed | **Agents running read-only reports.** Agents can run reports that only print. Allow the re-test of failed drafts once it really calls no model. Anything that changes trust, limits, modes or private test data stays refused. |
| g6-d14 | Followed | **Who may answer a disputed page statement.** Agents can read the disputed list and attach a suggested answer with a reason. You accept or change it in one step. |
| g6-d15 | Followed | **Raising the validator to write facts itself.** Keep the one terminal command with a reason, and remove the old console route and its typed word. The app can show the current mode and the command to copy. |
| g6-d18 | Followed | **How many validator verdicts you audit.** Keep the built method, but show the verdicts as one list you can work through together, not one card each. Look at risk-based auditing again once there are real numbers. |
| g6-d20 | Followed | **Marking a page as reviewed by you.** Drop the 'reviewed' state. Readers rely on the mark on each statement and the spot-check line. |
| g6-d21 | Followed | **Agents reading imported summary pages.** Agents can find and read imported summaries, labelled untrusted, with links to the sources behind them. The instructions tell them to cite the originals, not the summary. |
| g6-d22 | Followed | **Scripts in the scratch folder.** Allow an ordinary script such as .sh or .py with the usual approval when you asked for it. Keep refusing built programs, links, paths outside the folder, and names that tools load by themselves, such as .envrc, Makefile and package.json. |
| g6-d25 | Followed | **Bringing existing research files into the library.** Do the dry run, show you the list, and add the files you agree to as private sources. The originals stay where they are. |
| g6-d26 | Followed | **Live checks of connected accounts.** In one Claude Code sitting, check that workers can read your connected accounts and that a write through a connector is blocked. Use a harmless draft to yourself for the write test. Leave Copilot for later and mark it unproven. |
| g6-d27 | Followed | **Tracking which websites keep failing.** Withdraw the feature and keep the failed-fetch count in the weekly digest. If the digest shows a real problem, write a small new rule from those numbers. |
| g6-d28 | Followed | **How a validated fact is shared between installs.** State that sharing facts is not built and that the record type will be chosen when it is. |
| g7-d06 | Followed | **Hourly limits on things you click.** Keep 30 requests an hour and four at once. Drop the update waits and the hourly pairing limit, so you can retry at once. Keep one update at a time, newer releases only, and three open pairings. When a limit stops you, the app says which one and when it clears. |
| g7-d09 | Followed | **Copying from History.** Add copy, pin and save to History. Pinned and saved items keep the private label, and bulk exports leave history out. Turn on save only after private entries are skipped by readers without the permission. |
| g7-d10 | Followed | **Closing a mission.** You can tell a host session to close a mission and it does. Closing the default mission moves you to the next one. The idle sweep closes and prints what it closed, with a preview option. An agent may not close a mission without your words, and reopening stays yours. |
| g7-d11 | Followed | **Resuming only some tasks after a restart.** After a restart you tick the tasks to resume, with all of them ticked at first. The rest stay paused. Above 64 tasks, show them in pages instead of offering no resume. |
| g7-d12 | Followed | **Confirming a stop.** Stopping one task or the workspace you are in stays instant. Stop all, and stopping another workspace with running tasks, ask once and say how many tasks will stop. |
| g7-d13 | Followed | **Asking before opening a rejected site.** Links to rejected sites open at once and keep the visible mark. When the list cannot be read, show one notice and do not ask about every link. |
| g7-d14 | Followed | **The half-second guard on routine clicks.** Keep the half-second guard on every button. Show the button as not ready during that time, so an early click is not lost without a sign. Describe it only as protection against misclicks. |
| g7-d15 | Followed | **The 20,000-character prompt limit.** You can paste a prompt as long as the chosen model can take, and the app shows its size in tokens. If it is too long, the app offers to attach it as a file and keeps your text. The daemon must use the same limit as the app. |
| g7-d16 | Followed | **Piping commands into terminal chat.** Your scripts may change pace, solo mode, settings and budget through delphi chat. Attesting, approvals and ratification stay at a terminal. Keep the check that refuses these changes from inside an agent's seat, and extend it to budget and solo mode, which it does not cover today. |
| g7-d20 | Followed | **Naming work threads after the console goes.** Remove the naming tool, its reminder and its records together with the old console. If the app later groups work, use the first task's title, which costs no tokens. |
| g7-d21 | Followed | **Unbuilt search helpers.** Cancel both. You ask for a summary or for similar sources in Chat. If you later miss 'more like this', plan it for the app as its own small item. |
| g7-d22 | Followed | **The app adoption forecast.** Drop the rule that would hold back app controls. On 15 January the orchestrator gives you one line with the share of cards answered in the app. |
| g8-d15 | Followed | **Six small refusals that guard little.** Turn all six into defaults or warnings that your direction overrides. A chart override is noted beside the chart, and a skipped `bin/` folder is named in the import result. |
| g8-d20 | Followed | **Getting back a note marked wrong or expired.** Your own keep command always works, even on a note marked wrong; the 180-day block applies to agents only. Let the existing notes list show moved-aside notes with a flag, so you can find one and keep it. |
| g8-d21 | Followed | **Is a separate lesson inbox still wanted?.** Drop the separate inbox. The app's present review screens hold every lesson action in one place; add to them if one is missing. |
| g8-d24 | Followed | **Building the search-test questions.** An agent may build the draft in your session when no model is used. Accepting it stays yours. The model question keeps its token estimate and takes `--yes` when you run it. |
| g8-d26 | Followed | **Default opinions shown to the judge model.** Show starter opinions to the judge with their label. Changing one marks the case as changed since you verified it. |
| g8-d27 | Followed | **How much must a judge agree with people?.** Set no number. Every model-judged score is labelled advisory until you have scored a sample and picked a figure. |
| g8-d28 | Followed | **Outcome label on a whole session.** Drop the session label and correct the later rule that mentions it. Each prompt keeps its own label. |
| g8-d31 | Followed | **Updates after installing from a fork.** Record where the install came from. When the next update would move you from the fork to the project, say so in one line first, and name the command that brings the old version back. |
| g8-d32 | Followed | **How long a shared record stays fresh.** Make 180 days the default, as built, and let the publisher set a shorter date for facts that change quickly. |
| g8-d34 | Followed | **Undoing a former member's 'sensitive' withdrawal.** Keep the record hidden, and have the message say how to republish the content as a new record. |
| g8-d36 | Followed | **Is `delphi sync` still wanted?.** Drop the command and remove it from the needs report. A team folder uses plain git, and changes to protected files wait for your approval. |
| g8-d38 | Followed | **Bundles that bring a local tool server.** Keep refusing, and print the ready-to-paste command that adds the server to your host tool, together with the program it would run. |
| g8-d41 | Followed | **What shipped search data covers.** Ship search data for knowledge files only, and say that reference notes are processed on each machine. |
| g8-d42 | Followed | **Bundles from a marketplace.** State both limits. When you try to update a marketplace bundle, print the exact command that adds the new version. |
| g8-d43 | Followed | **Naming the services a bundle needs.** Match by exact name. Otherwise say 'unknown' and show the names of the services you do have, so you can judge. |
| g8-d44 | Followed | **First start in an unknown folder.** Start in the default workspace and print one line with the exact command that registers this folder. Ask nothing. |
| g8-d46 | Followed | **Suggesting a first question to new users.** Show one or two suggested first questions in the app's first screen, as plain text you can edit or ignore. You choose the wording. Drop the timing condition and treat it as low priority. |

## Agreed changes

| Id | By | Result |
| :-- | :-- | :-- |
| g2-c28 | Followed | If main gained an unrecorded edit to a spec before your merge, the merge goes through, records no approval for that file and tells you. With the architect's exception: Do not only report the missing approval: show the unrecorded edit in the merge step and let one confirmation from you record it, the same way as a merge made on GitHub. |
| g1-c06 | Followed | Cards that raise trust or create a standing permission would be answered in the app only, and terminal-only steps would be typed commands, never cards sent to the app. With the architect's exception: This is a choice: app-only leaves someone without the app unable to raise trust, so ask whether a yes in Delphi's own chat on this machine should also work, since the charter treats both only as proof of intent. |
| g1-c09 | Followed | Words typed in the app's chat box would count as your instructions, never as an answer to a card; the card's button answers it. With the architect's exception: Keep the rule that typed words do not answer a card, but when someone types yes in the app with a card waiting, bring that card's button forward and say so, instead of leaving them stuck. |
| g1-c14 | Followed | An agent woken by an event would be read-only because nobody is watching, as that feature's own rule. With the architect's exception: This is a choice that limits a feature not yet built: list it with the open questions on watches, and consider letting a woken agent also write marked local notes, because read-only may leave it unable to save what it found. |
| g1-c18 | Followed | One decision step would decide when starting a worker needs a card, and a standing permission or trusted sender would never remove that card. With the architect's exception: Keep one decision step for when a card is needed, but move the sentence that a standing permission never removes the card to the unfinished trusted-sender design, because it decides whether that feature would save you any work. |
| g2-c02 | Followed | The messenger only drafts, and the assistant only reads and drafts from what it is given or what the host's connectors return; neither sends, posts or changes a calendar. With the architect's exception: Keep that these two roles never send, but say that when you ask for a send or a calendar change, the session you are in may do it with the host's own tools and the host's own prompt. |
| g2-c18 | Followed | Requests that begin with words such as rename, remove or delete count as software work and get the spec and gate lines. With the architect's exception: Add the spec line only when the request is about software in a project that requires specs; 'remove this paragraph' or work in your other projects should not get it. |
| g3-c39 | Followed | A change in your files during a Council would no longer discard answers from seats that could not have made it; the whole rule would live in the Panels chapter. With the architect's exception: Write this together with g3-d25: if you choose to keep and flag answers there, this text must not still say that the remaining cases are discarded. |
| g4-c13 | Followed | An unratified settings edit has no effect and raises no card; it waits for you to ratify it. With the architect's exception: Keep the rule, but do not leave the edit silent: the next command, the app and the health check should say 'this change is waiting for you to ratify it' and show how. |
| g4-c15 | Followed | The 500,000-token figure applies to one CLI run, and a Council follows only its own 400,000-token ceiling. With the architect's exception: This is partly a choice. A Council you asked for now stops at 400,000 tokens and decides nothing, so treat both figures like the stops on watched work: warn and finish when you are present, and stop only unattended runs or at a limit you set yourself. |
| g5-c22 | Followed | Agents may run the test commands exactly as written in AGENTS.md, including the two settings in front of cargo; nothing else may be put in front. With the architect's exception: Keep the two settings allowed, but also allow a job or thread limit that you or your tool set, because 'nothing else in front' blocks a harmless way to lighten the load and your tool still judges the command. |
| g6-c14 | Followed | The rule would say there are two source lists: one says which websites Delphi may read and trust, the other how strong a website is as evidence. With the architect's exception: Keep the two lists, but do not leave the second to hand editing: when you trust a website in the app or at a terminal, let the same step optionally set how strong it is as evidence. |
| g6-c17 | Followed | The rule would say that an unknown licence alone gives a warning, but long passages of text kept for reading only are refused wherever they would leave the machine. With the architect's exception: This depends on your answer about copying and printing: define 'leave the machine' as sent, bundled or published, so that local copying, printing and writing a file give only a notice. |
| g8-c34 | Followed | The rule would say that the app may start an update with your consent and the installer may finish one, but only an update you type yourself approves files; the limits on plain self-install do not cover its commit mode. With the architect's exception: An update started in the app would leave files waiting in another place; when the app has your permission to ratify, show that approval as one action right after the update. |
| g8-c50 | Followed | Adding a second bundle with the same skill or agent name would fail unless it declares that it replaces the first; order applies only then. For skills, your team's file wins and the overlap is printed. With the architect's exception: You cannot fix a name clash between two publishers' bundles yourself; let you choose at add time which one wins, and record the choice. |
| g1-c30 | Followed | After a wrong authenticator code, that emailed card could no longer be answered by reply; you would answer it in the app or at the terminal, or it times out as denied, and the reply would say so. With the architect's exception: One mistyped code away from your desk can turn into a timed-out denial, so consider sending the card once more with a new identity after a wrong code, with total wrong guesses still limited. |
| g2-c05 | Followed | Only the orchestrator starts other roles, and solo mode means no dispatches and no requests for help while it is on; the librarian's helpers are decided when that role is built. With the architect's exception: Say that this limits agents, not you: a role you name yourself still starts, also while solo mode is on. |
| g2-c09 | Followed | Adding a bundle that would take one role past 24 skills is refused, naming the bundle and the count. With the architect's exception: This is a choice: rather than refuse the whole bundle, add it with a warning, leave the skills past 24 off the role's standing list, and let the role find them by search. |
| g2-c41 | Followed | The inbox returns only unread messages, and its undefined 'since' option is dropped; you read old messages with the messages command. With the architect's exception: Dropping 'since' is fine, but let a session read its own already-read messages again while they are kept, because a compacted session may have lost them. |
| g3-c11 | Followed | The outcome of an agenda you ran yourself would be described as a file under missions/agendas/ that you open, not something shown at the next review. With the architect's exception: Having to know a folder and open a file is harder to use: keep the file, but also show finished agendas as one line in the app or the session brief. |
| g3-c14 | Followed | The console-only controls would be given their current homes: the app for resuming a handoff and cancelling, a command for turning host access on or off, and `delphi council watch` for following progress. With the architect's exception: Do not only write the gap down: let the app resume a handoff that has no host envelope before the old console is deleted, or you lose that ability. |
| g3-c21 | Followed | No host would have a worker file for the writer role, so there would be 11 workers and not 12; the writer works in the main session. With the architect's exception: Record this as today's state and not a lasting rule: once Copilot has its own worker files (g3-d02), recheck whether Claude Code can have a writer worker again. |
| g3-c33 | Followed | A seat would count toward the number of model families only if it was heard in both rounds; a first-round-only seat is listed but not counted. With the architect's exception: This is a real choice: a seat heard only in the first round still gave an independent opinion, and the second round is skipped when the token ceiling is reached, so I would count its family and label it "round 1 only". |
| g4-c16 | Followed | Creating a meeting with no invitees counts as a draft and asks once each time; adding invitees makes it a full outside action with the strictest card. With the architect's exception: This is a choice. A meeting with no invitees reaches nobody else, so let you allow such drafts for the session instead of asking each time, and keep the strictest card once invitees are added. |
| g5-c19 | Followed | Only you remove the 'needs human review' label; otherwise it stays until the pull request closes. With the architect's exception: This is a choice: let an agent also remove the label when you say so in chat and name the pull request, so you need not open GitHub; it never does so on its own, and protected files still need your terminal. |
| g5-c24 | Followed | The finish command would follow what was built: an interrupted run frees its place at the next read, it waits for a quieter machine only up to its set limit, the cargo that launched it is not counted, and a check fails if its process cannot be recorded. With the architect's exception: Accept the first three points, but do not fail a check because its process could not be recorded: let the check finish, report its true result and warn that the build was not counted, since the count is only advisory. |
| g5-c29 | Followed | One form of slice id is valid everywhere: letters, digits, dots and hyphens, up to 32 characters. With the architect's exception: Use the one form for new ids, but keep accepting existing ids that contain an underscore or a section sign, which the claim code allows today, so that no current work becomes impossible to claim or finish. |
| g6-c24 | Followed | The rule would say that a page containing something the parser cannot read, such as raw HTML, fails. With the architect's exception: This is a choice, because one unreadable block costs a whole page: remove the block, say on the page that it was removed, and publish the rest; fail only if the opening or most of the page is lost. |
| g6-c26 | Followed | The rule would say that a research sub-question counts as answered only when two independent sources support it, even if one is a primary source. With the architect's exception: This is a choice, because it is stricter than the rule for validating a fact: let one primary source answer a sub-question when it is a fixed document or an official record, and ask for two sources otherwise. |
| g7-c07 | Followed | Starting an optimistic build and putting a role in or out of quarantine stay at a terminal and leave the app's plan. With the architect's exception: This is really a choice, because it makes the app less capable just as it becomes the main interface: let the app put a role in quarantine and lift it, with the review permission and one confirm, and keep only starting an optimistic build at a terminal. |
| g8-c11 | Followed | The rule would keep the typed yes for accepting an agent's proposal, described as a limit on agents that have only Delphi's tools and a confirmation for everyone else. With the architect's exception: Keep one confirmation, but let it be a click in the app or a yes at the terminal, to match the rule that the app may accept proposals; a typed yes should not be the only form. |
| g8-c19 | Followed | The before-and-after search check would be described as advice: the finisher reports it and prints no body without it, a session may waive it with a reason, and no merge is blocked. With the architect's exception: You decided this check is advisory, so holding back the pull request text without it is still a gate; print the text anyway, with a line saying 'search check not run'. |
| g8-c24 | Followed | The 'wait for the real-documents report' condition on creating documents would be removed, and the reading claims would stay marked as not yet measured on real documents. With the architect's exception: This is a choice, because no waiver is recorded in the repository; ask the operator to say whether the condition is waived, and record their words. |
| g8-c52 | Followed | Connecting a bundle's outside service would be removed from the console screen's list of actions and stay a command. With the architect's exception: Removing it from the old console is fine, but 'stay a command' conflicts with letting you approve a connection in the app; say command or paired app, following the decision on trust approvals (g8-d06). |
| g1-c10 | Followed | Before an authorized run's temporary home is removed, its log of each use (both command forms and the purpose) would be copied to a lasting log in your home. |
| g2-c29 | Followed | Approval records are written by the Delphi merge command and, for the files a release ships, by the update or installer you run; the undefined 'approve step' is removed. |
| g2-c30 | Followed | If writing an approval record is interrupted, the next run finishes it without asking again when the landed change matches what you approved; it asks for a new approval only when it does not match. |
| g3-c01 | Followed | The rule would say that private entries may enter the prompts of every configured model family by default, with a setting to deny it. |
| g5-c01 | Followed | A spec is optional for work in outside projects during a session in your own tool, unless you opted that project in; the exact charter sentence decides, and the brief and status messages must be changed to match. |
| g5-c04 | Followed | The charter, the spec template and the spec-writing skill would state the current review rule for new specs: a review by another model family or a full Council, a Panel or waiver only by your words. |
| g5-c09 | Followed | The branch review tool applies the same secret-file list and secret redaction as the question tool, and gives the reviewer the same ratified rules, before anything is sent to another model family. |
| g5-c18 | Followed | A combined pull request is refused if its branch contains newer commits from main than the starting point it declares. |
| g6-c09 | Followed | The rule would say that one primary source is enough only for a fixed document or version, or an official record; anything that can change needs two independent sources or your approval. |
| g6-c19 | Followed | The rule would allow private research on a topic page, with the page marked private and stopped at every exit. |
| g6-c20 | Followed | The rule would say that private, internal and personal items may go to every model you have configured, other companies' models included, unless you change the setting. |
| g7-c01 | Followed | An app key holding the ratify permission may change settings and governed files; merging, releasing, specs, pairing, permissions and gate-path merges stay out. |
| g8-c05 | Followed | The rule would say that lessons from an isolated workspace are never listed, offered or promoted anywhere else. |
| g8-c39 | Followed | The rule would say that once a key is declared stolen, nothing it signed counts, including its disputes and withdrawn endorsements. |
| g1-c01 | Followed | The fixed reminder would say that a tool's own sandbox covers its shell only, and that its file tools stay under Delphi's approval cards. |
| g1-c03 | Followed | A Claude Code seat whose sandbox cannot start would be a failed launch that names the cause and the setting that turns the sandbox off; "still runs" would cover only tools with no sandbox or an unproven one. |
| g1-c04 | Followed | Usage totals would leave out calls with an unknown price and show how many were left out; until that is built, the chapter keeps the known-defect note. |
| g1-c05 | Followed | The list of ways to answer a card would include the relay, which can never allow a card that raises trust, creates or uses a standing permission, or belongs to a terminal-only step. |
| g1-c07 | Followed | Changes to the charter and review rules would be Red and answered by ratifying them, at the terminal or in the app with the ratify permission, and would be removed from the relay table. |
| g1-c08 | Followed | Rules and relay messages would say that a merge card is answered in the app or at a terminal on this machine, and that other Red cards can also be approved by reply with an authenticator code. |
| g1-c11 | Followed | The "not ratified" notes on the wording for symbolic file paths in authorized commands would be removed. |
| g1-c12 | Followed | The charter would say that the launcher makes the fresh home for an authorized run and copies in the release files and a reduced configuration without credentials; you would ratify this wording separately. |
| g1-c15 | Followed | A worker's result that rests on untrusted text would enter your chat turn as labelled text after the turn's trust is lowered; other trusted planning steps would still never receive it. |
| g1-c19 | Followed | A trusted sender would be suspended only when an item looks hostile or asks for authority; an unclear item would just stay at its lower trust level. |
| g1-c24 | Followed | The design that hid confidential material from agents until you granted access would be withdrawn. |
| g1-c26 | Followed | Delphi's own agents could search all text kept in the library, including sources kept under the older private-text setting; the text still could not leave the machine beyond short quotes. |
| g1-c28 | Followed | The rules for the private-read mark would be recorded as in force, not as a draft, when you approve this chapter. |
| g1-c31 | Followed | When the relay holds cards back because of its limits, it would send you one notice that cards are waiting. |
| g2-c01 | Followed | The administrator looks after the workspace only: it does not sequence work, break down tasks, vote in a Council or break ties. |
| g2-c03 | Followed | Shipped reference files carry the ordinary 'made inside Delphi' trust label; the special 'curated' labels are dropped. |
| g2-c06 | Followed | There are thirteen canonical roles, listed in one place; the charter's role table gains the missing ones in a separate change you make. |
| g2-c07 | Followed | The check that keeps sovereign commands out of an agent seat is described as a boundary for seats that have only Delphi's tools, and otherwise as a confirmation that catches mistakes; the word 'strictly' goes. |
| g2-c10 | Followed | When you run delphi update, an unchanged built-in theme is updated with it; only a theme you customised waits for your approval. |
| g2-c11 | Followed | When an inquiry also asks for a change, it stays an inquiry at the middle level with the inquiry roles, and it also carries the spec rule, the gate lines and both sets of done items for the change. |
| g2-c12 | Followed | An inquiry's result needs an objection and a checked source only when it is marked complete. |
| g2-c14 | Followed | The 'No Spec, No Build' line in a briefing also mentions the exemption for small bounded changes. |
| g2-c15 | Followed | A handoff uses the current field names, and work that fails on one model family never moves automatically to another family through it. |
| g2-c19 | Followed | Fixed strings that cite old spec sections cite the new rule ids instead, changed in the same release that replaces the old specs. |
| g2-c31 | Followed | When a spec has an unapproved edit, compiling uses its last approved text; with no approved text, it compiles the draft and labels it untrusted. |
| g2-c36 | Followed | The strategist's limit to three mission folders binds seats Delphi runs; in a host session you attend, the host's own permissions decide. |
| g2-c43 | Followed | A message whose text was altered is never delivered; it is recorded once, the refusal line shows at each inbox check until the message expires, and clearing it stops the line. |
| g2-c48 | Followed | In Delphi's own task flow, the approved-spec check does not apply to documents and other non-software work. |
| g3-c02 | Followed | The merge check would be described as accepting a pull request that only adds a spec with its own approval, and an edit to roles or skills that names an approved spec. |
| g3-c03 | Followed | The rule would say that a host never merges on its own, but may run Delphi's merge command for a named pull request when your own message says so. |
| g3-c04 | Followed | A spec may be drafted anywhere, and what is required is a red-team read by another model family before approval. |
| g3-c05 | Followed | The rule would say hooks never block, with two named exceptions: a page on a site you rejected, and a builder that stops with its work unfinished; the site block holds even with hooks switched off. |
| g3-c06 | Followed | Delphi's MCP server would be described as opening no network and writing only a short list of its own files: the adopted-role marker, imported agendas, session messages and a spec read counter. |
| g3-c07 | Followed | The host connection would be allowed exactly the registered list of host methods, checked by a test, and not five named ones. |
| g3-c08 | Followed | Delphi's own research may fetch trusted sites and also any address its search returned in the same run, but not links found inside pages. |
| g3-c17 | Followed | Removal would be written as a table: nothing kept, unregister; something kept and a safe unregister, unregister; something kept and a destructive one, disable or leave it and print the command. |
| g3-c20 | Followed | Leaving web search off the Antigravity assistant would be described as lowering the risk of private text leaving, not preventing it. |
| g3-c30 | Followed | A serious but non-blocking finding (P1) would be shown in the dissent section and would not by itself send the Council's decision to you. |
| g3-c31 | Followed | An unreadable second-round answer would escalate only when it is the red team's, and a red team that disagrees without listing a serious finding would also escalate. |
| g3-c32 | Followed | The dollar ceiling on a Council would apply only when you set one, with no default. |
| g3-c37 | Followed | The time during which a Copilot launch can still be charged would come from that seat's own time limit, not a fixed 600 seconds. |
| g3-c43 | Followed | An agent would trace what Council seats, other-family seats and app chat can write, before the chapter states it as fact. |
| g4-c01 | Followed | A subscription CLI has Delphi's tools when its tool link is on, and it may write only with an approval link or a gate proven for the installed version. |
| g4-c02 | Followed | When a model runs out, the replacement follows the later ladder (same model elsewhere, then the closest capable model, own maker first), across the allowed accounts; a call in progress never changes maker, but a new assignment may. |
| g4-c03 | Followed | A Council seat may be given only Delphi's eight reading tools, and never tools that write or start work. |
| g4-c04 | Followed | Old spending figures are shown with their age and marked stale, one bad or empty row never blanks the other figures, and the sum of the readable rows is a separate labelled figure. |
| g4-c05 | Followed | A fresh 'limit reached' reading rests that account until it resets only when the setting is 'avoid'; a stale reading is ignored; allowed paid overage prevents the rest, but Delphi never buys or switches it on; a seat with no alternative is still offered with a note. |
| g4-c09 | Followed | Your spending limits are ordinary live settings: you, or the orchestrator quoting your words, may write them without a ratify step. |
| g4-c12 | Followed | A Claude builder keeps its own shell, answered through Delphi's approvals, and Delphi's own shell tool is offered to a Gemini-CLI builder instead. |
| g4-c17 | Followed | Kimi and Microsoft's MAI models count as model families of their own. |
| g4-c21 | Followed | For Copilot, the temporary-folder switch is not counted as protection, and the read watchdog is described as detection after the fact; the deny rules do the blocking. |
| g4-c24 | Followed | Page building through your subscription runs only when you start it, by default; the other background jobs stay automatic. |
| g4-c25 | Followed | For single background questions, Codex is never used, and Copilot is used only after its own test, with the token and setup command given in the settings reference. |
| g4-c26 | Followed | Single background questions run with tools off and an empty home, but without an operating-system sandbox, and this is stated as a limit. |
| g4-c31 | Followed | The app may start a workspace, stop work, answer cards and send messages, each under its own permission. |
| g4-c33 | Followed | A program that starts the daemon gets its access token by presenting a one-use secret from a private file; the token itself is never in a file. |
| g4-c35 | Followed | After an update, a client may replace an older daemon by itself only when no task runs and no card waits. |
| g4-c45 | Followed | The open choices on model testing are settled as recommended: test results may guide model choice within the stated one-step limit; only the default cost block is asked about separately. |
| g5-c06 | Followed | If a cited review id matches more than one committed record, the citation is refused until it names one record. |
| g5-c07 | Followed | The review skill loads your ratified copy of the review rules first, then the base branch's copy, and never the pull request's own. |
| g5-c08 | Followed | Both review tools use one severity scale, P0, P1 and P2, with P0 the most serious. |
| g5-c10 | Followed | A required review that has no branch to compare is asked for with an explicit 'required review' field, so that the review rules are sent with it. |
| g5-c11 | Followed | When you accept a risk, it is always recorded, even when the list is over its size limit; Delphi only warns about the size. |
| g5-c14 | Followed | The accepted risk about the key for teaching lessons is reopened if anything other than a program running as you can reach the app's review credential. |
| g5-c21 | Followed | The skill for working beside other sessions points to the build-slot steps and no longer teaches starting cargo first and registering it afterwards. |
| g5-c28 | Followed | The finish command treats a slice marked only 'approved' as unfinished, as the stop check does. |
| g5-c31 | Followed | New slices of an amendment must carry the amendment's prefix, and a claim is refused while that amendment is a draft. |
| g5-c32 | Followed | Finishing work may renew only a claim that is still alive, and undoing a failed claim may release only the claim that attempt made; one small amendment would do both. |
| g6-c01 | Followed | The rule would say that research started from the console or by one of Delphi's agents waits in line like a host's request, and is refused only for a real reason such as a missing project folder. |
| g6-c02 | Followed | The rule would say that what a connected account returned may be recorded in Delphi as private through any local recording tool, and may never go into a web query, an address, a research topic or anything sent out. |
| g6-c04 | Followed | The rule would say that when your website list cannot be read, counting sources uses the last good copy, while Delphi's own page requests are still refused. |
| g6-c05 | Followed | The rule would say plainly that a terminal command (trusting a website, raising the validator's mode) records your intent and does not protect against another program running as you. |
| g6-c10 | Followed | The rule would label a statement that a known source merely made as 'not validated'. |
| g6-c12 | Followed | The rule would add a way to withdraw one fact, or one batch, instead of only all of them. |
| g6-c23 | Followed | The rule would say that reading a summary page marks what the agent writes and makes outgoing actions ask you, but no longer removes its tools. |
| g6-c25 | Followed | The rule would let a host tool's search return validated facts from the facts folder, with their label. |
| g6-c30 | Followed | The rule would say that a research run asks the web archive only about an address its own search returned; being on your trusted list is not enough. |
| g7-c02 | Followed | The app may change and ratify settings; the terminal checklist rows only record that a terminal way exists too. |
| g7-c03 | Followed | Settings shows the app key's real permissions instead of always saying 'read-only'. |
| g7-c04 | Followed | No app method needs the driver seat, the lock that lets one console drive a workspace. |
| g7-c05 | Followed | Decisions may be answered only by a console, a relay, or an app key with the answer permission; agents, briefs and timers never can. |
| g7-c16 | Followed | The interim answers for interrupted settings changes stand: refuse to start on an unresolved change, accept one lost notice in a rare crash, keep the newest 1,000 receipts or 30 days, and remove the temporary 'leave it to the daemon' step. |
| g7-c17 | Followed | A console note about 'auto' mode says it runs file edits, safe shell commands and lockfile installs without asking, not 'Amber actions'. |
| g7-c20 | Followed | Live daemon rules move out of the old-console chapters before those are deleted: search service, document kinds, file index, browser handoff, image reading, tool report, alerts and task times. |
| g7-c21 | Followed | The parity check's rows and allowed statuses are kept in a file that the check can still read until the old console is deleted. |
| g8-c01 | Followed | The rule would say that proposed notes and session summaries from a host are marked untrusted and, while the short-term tier is on, are also kept as short-term notes that only an explicit search finds. |
| g8-c02 | Followed | The rule would say that only always-loaded memory needs your approval to retire; short-term notes, task episodes and findings may leave the index by rule, and nothing is deleted. |
| g8-c08 | Followed | The rule would say that the app may accept or reject proposed rules and store a lesson you type, under its review permission; skills stay at a terminal. |
| g8-c10 | Followed | The charter would name the real tool, `suggest_rule`, and say that proposals are kept as events in the mission log. |
| g8-c13 | Followed | The search-quality report would show real and model-written questions separately. |
| g8-c17 | Followed | A human-check stamp with no fingerprint would no longer count, and the name in it would be described as a statement, not proof. |
| g8-c29 | Followed | The installer rule would follow the code: a verified build record, or else a lookup that is openly called weaker, or else stop unless you skip the check; it never runs the download to ask who made it. |
| g8-c30 | Followed | The old rule that refuses every unsigned build, with its separate signature file and flag, would be retired in favour of your later decision on signing. |
| g8-c31 | Followed | The rule would say that running `delphi update` approves the release's charter unless you ask to review; the older stop to show the difference is retired. |
| g8-c33 | Followed | The program would be replaced first and the app and console after it, with each failed part reported and resumable; a bad app bundle stops the update before anything changes. |
| g8-c37 | Followed | Before the installer amendment is built, its design would state how pack versions relate to today's folders, which files hosts read directly, where its two folders are, what no-restart leaves running, and that an unanswered merge question keeps your copy. |
| g8-c38 | Followed | Joining a store would work when the admin was active at the pinned point and the chain continues validly, with a warning if that admin has since been removed. |
| g8-c40 | Followed | The rule would say that shared records must be signed, while a bundle is trusted because you added it, and its signature is optional. |
| g8-c41 | Followed | The sharing chapter would drop its own load numbers and point to the shared-machine rules, which never pause a running test. |
| g8-c46 | Followed | The rule would remove 'signed teammate, commit and build proof' as a working route to a higher trust level and mark it as reserved. |
| g8-c49 | Followed | The trust ceiling for bundles from a folder or archive would apply only to knowledge at its default level, so your add and your raise keep their effect. |
| g8-c60 | Followed | The health cache would be described as covering only the program version and the settings file; changed protected files are counted each time an interface connects, and a revoked credential is found by the doctor or the next call. |
| g8-c61 | Followed | The doctor would report a stored token that no setting refers to, left by a crash during setup, and offer to delete it. |
| g1-c02 | Followed | Codex would be written as its own case: always read-only with its shell off, whatever the sandbox setting, and recorded as "requested"; the need for a writable work folder would apply only to seats given write tools. |
| g1-c13 | Followed | The refusal message in an authorized run would say that the run's authorization does not cover this action. |
| g1-c16 | Followed | Files shipped in a Delphi release would have the highest trust level, with no mention of a per-file level in a signed list. |
| g1-c17 | Followed | The three December amendments on typed data and trusted senders would count as approved, and their leftover "needs approval" lines would go. |
| g1-c20 | Followed | Spam would fail the inspection for trusted senders everywhere, without suspending the sender. |
| g1-c21 | Followed | Claims from the library would follow the same rule as other passages: text when their recorded trust is high enough, otherwise a pointer. |
| g1-c22 | Followed | If more than 1 in 5 worker starts after reading untrusted text show a card, Delphi would report it to you and change nothing by itself. |
| g1-c23 | Followed | All current roles, including administrator, assistant, advocate, validator and librarian, would be valid authors in knowledge and memory files. |
| g1-c25 | Followed | Copied titles would keep the label they had when copied, a topic's label could be lowered only by you by name, and the older checks on replaced source items would go. |
| g1-c27 | Followed | A document that uses private material with your permission would keep its private label; only dropping the material or clearing the item's label removes it. |
| g1-c29 | Followed | The postponed design for typing a short code to allow a card would be withdrawn, with one sentence saying why. |
| g2-c04 | Followed | The unbuilt tool with which a role inside Delphi asks the orchestrator for help gets a new name; request_help stays the name of the host tool. |
| g2-c08 | Followed | Two bundles' groups of the same name stay separate, and the command to merge them is marked as not specified and not built. |
| g2-c13 | Followed | Automatic routing by action phrase switches off when the request holds any markup, quotation marks or a negative word. |
| g2-c16 | Followed | The check for 'done when' and 'stop when' applies to handoffs a person or agent writes, not to those that code builds. |
| g2-c17 | Followed | An inquiry starts with at most three sub-questions by default, and more are allowed when you say so; the format no longer refuses a fourth. |
| g2-c20 | Followed | The recommendations in the open-inquiry decision table stand as decided, including that working reports live in the session's scratch space. |
| g2-c21 | Followed | On light backgrounds, a role's text colour must reach a contrast of 4.5 to 1, and a separate brighter colour is used for fills. |
| g2-c22 | Followed | A roster line stands alone or comes under the message's header; it never replaces the header. |
| g2-c23 | Followed | When a theme has no pool of extra names, a one-off agent gets no personal name and is shown by its role. |
| g2-c24 | Followed | Chat and the app show the full header line, including 'via delphi', drawn by the one shared function. |
| g2-c25 | Followed | All three built-in themes count as approved at release, not only the default one. |
| g2-c26 | Followed | If a theme loads but one role's voice text fails its check, that role runs without the voice text and the error is logged. |
| g2-c27 | Followed | The one pool face whose eyes look closed gets a new open-eyed face, and the check refuses such faces from then on. |
| g2-c32 | Followed | Delphi's read-only git tools are offered to roles whose worker reads the project directly, not to every role by definition. |
| g2-c33 | Followed | The skill for sharing build capacity stays available on demand, and no role gets it permanently. |
| g2-c34 | Followed | The red-team role has no shell and asks the builder to run code; in a required cross-family review, Delphi's own code runs the tests, not the reviewing model. |
| g2-c35 | Followed | The architect pauses revising a design area until it has tested its basic assumption, unless you tell it to go on. |
| g2-c37 | Followed | The orchestrator keeps the list of review reads and open findings for a spec in its mission notes, as one Markdown table per spec. |
| g2-c38 | Followed | After a session's context is compacted, the 'unread messages' notice is shown again even if it was shown before. |
| g2-c39 | Followed | Messages are wrapped by Delphi's own code, meaning the daemon or the MCP server, and never by the sending model. |
| g2-c40 | Followed | The repository's agent instructions must carry the meaning of the relay rule, not one exact sentence. |
| g2-c42 | Followed | A message to a whole project that would pass a limit is refused as a whole, and one with no other live session is refused with a clear reason. |
| g2-c44 | Followed | Clearing a session's 'read outside messages' label requires the host name whenever the same session id exists on two hosts. |
| g2-c45 | Followed | A message may be addressed with the short session id that Delphi displays, as long as it matches exactly one session; otherwise it is refused as ambiguous. |
| g2-c46 | Followed | Notices and other helper rows are cleaned up after 30 days, except the latest notice and any row that cancels a label still kept; without a daemon, the store warns at a size limit and deletes nothing unlogged. |
| g2-c47 | Followed | In the messages view, 'refused' means altered messages; a send refused by a limit is reported to the sender and not stored. |
| g3-c09 | Followed | A second Council at the same time would no longer be described as refused. |
| g3-c10 | Followed | The rule would say that no setting limits how often a host may call Delphi, instead of saying the on/off switch is the only setting. |
| g3-c12 | Followed | New sources would reach you as a list and one digest line, with cards only if you turn that setting on. |
| g3-c13 | Followed | A closing summary after a Panel or red-team review would be expected and its absence reported, but the result would not be held back. |
| g3-c15 | Followed | The dissent section of an imported agenda would need to be non-empty, with "Unanimous" as the suggested wording and no exact marker. |
| g3-c16 | Followed | The session brief would name the differing versions and the update command; the version-free text would stay only for the start-up message. |
| g3-c18 | Followed | Connecting Codex would mean Delphi's own files plus Codex's own command to add the server; the plugin route would be only a manual option that Delphi can update. |
| g3-c19 | Followed | Running the connect command would count as consent for Delphi's own folder, and a yes would be needed only for files you own. |
| g3-c22 | Followed | Copilot's instruction text would tell the session to watch for role names itself, without claiming that no hook does it. |
| g3-c23 | Followed | The rule against taking a role from delivered text would not stop the orchestrator from giving your own work to a fitting role. |
| g3-c24 | Followed | The prompt hook would be held to its 150 ms target, and the list of files it may open would be dropped. |
| g3-c25 | Followed | The older worker names would be accepted without an end date. |
| g3-c26 | Followed | The three size limits that were missed would be replaced by the ceilings now held in the tests. |
| g3-c27 | Followed | The two agreed lines about reading one skill section at a time and about command advice would be added to AGENTS.md. |
| g3-c28 | Followed | The eighth-message reminder would keep its present text and would not mention recording a finding. |
| g3-c29 | Followed | A Council in which too few seats answered would be reported as not decided, not as needing you to choose. |
| g3-c34 | Followed | A wider file excerpt of up to 1,000 lines would be offered as a setting that is off by default. |
| g3-c35 | Followed | Unknown fields in a file pointer would be named in a warning and not refused. |
| g3-c36 | Followed | Whoever starts a Council in Delphi could name three to five different available roles, but not the orchestrator. |
| g3-c38 | Followed | A Copilot launch whose charge is still unknown would stay on record until its pause ends, even after it stops counting toward the total. |
| g3-c40 | Followed | A Panel brief would contain the question and excerpts of the files named; seats fetch their role instructions and memory themselves. |
| g3-c41 | Followed | A Delphi-run seat that gives no first-round answer would be shown as abstained at once. |
| g3-c42 | Followed | A host could require a number of model families when opening a Panel, and that would win over the setting; without it the setting applies. |
| g3-c44 | Followed | The old checklist for an installer that edits host files would apply to new work only where the later Codex, Gemini and Antigravity rules do not already cover it. |
| g4-c06 | Followed | A Claude usage reading taken from the last run also stops guiding model choice after 10 minutes. |
| g4-c07 | Followed | The health check shows only whether the spending store can be read and when its file last changed, not the newest event of any session. |
| g4-c08 | Followed | Every coding tool without a spending reader gets the answer 'unsupported', with its name when known. |
| g4-c10 | Followed | 'Not available on this tool' is added to the listed reasons for an unknown limit. |
| g4-c11 | Followed | In a CLI's settings block an unknown key is an error, while a known key with a bad value is skipped with a notice. |
| g4-c14 | Followed | The unused 'strict' CLI profile is dropped in favour of the CLI's own sandbox setting. |
| g4-c18 | Followed | Between two accounts for the same model family, Delphi takes the one whose input limit fits, then the higher tested limit, then the order in your settings. |
| g4-c19 | Followed | The two tool levels of a CLI seat are renamed so that they no longer share names with the trust levels. |
| g4-c20 | Followed | Before any Codex builder exists, a new test fixes the approval setting to use and what happens on an unanswered request; until then an unanswered card means no. |
| g4-c22 | Followed | The check for 'inside an agent's seat' stays as protection against accidents, and the text never calls it proof that you are the one typing. |
| g4-c23 | Followed | The message that the daemon is down tells the agent 'Do not start it unless the operator asks'. |
| g4-c27 | Followed | The 'more results' count counts documents, not passages. |
| g4-c28 | Followed | A session summary's token use is recorded in the subscription ledger and not charged to the mission or shown as an agent. |
| g4-c29 | Followed | The latest exchange is always kept, but it is cut to the space left when it is too long, with a small minimum. |
| g4-c30 | Followed | Text trimmed from a prompt can be recovered until the mission ends or the store's own limit is reached, and a lost piece says so. |
| g4-c32 | Followed | The read-only watcher can only read; it cannot pause anything. |
| g4-c34 | Followed | In printed commands, a workspace name is quoted only when it contains characters the shell treats specially. |
| g4-c36 | Followed | Registering a project fails with a clear message if its small identity file cannot be written. |
| g4-c37 | Followed | A copied project is fixed only by 'clone', and if the old folder exists but cannot be read, relink refuses until you make it readable. |
| g4-c38 | Followed | Registering a project creates only its identity file; the index file comes with 'init'. |
| g4-c39 | Followed | The project list will also say whether each folder can be found; this is marked as not built. |
| g4-c40 | Followed | 'The project changed' is returned for any use of an outdated project link, except reading a finished result. |
| g4-c41 | Followed | The command that sets the active project finds its workspace like other commands and refuses a folder from a different workspace, naming that workspace. |
| g4-c42 | Followed | When a sandboxed session cannot take the lock file, the daemon applies the fallback ownership rule in place of the lock check. |
| g4-c43 | Followed | Two stored times with no reader, 'fallback since' and a project's 'last seen', are dropped. |
| g4-c44 | Followed | Delphi ships the maker of each known model, and your own setting overrides it. |
| g4-c46 | Followed | A Council on one model differs by role and prompt only; the mention of varying 'temperature' (randomness) is removed. |
| g4-c47 | Followed | The list of available models is worked out afresh when a model is chosen, so no refresh timer is needed. |
| g5-c02 | Followed | When Delphi checks whether a folder is its own repository, only a 'yes' is remembered; a 'no' is checked again. |
| g5-c03 | Followed | Stage 2 of the spec compile (ids for each requirement, and how those ids are scoped) stays stopped until you make a new decision. |
| g5-c05 | Followed | When Delphi cannot tell which family is asking for a review, it suggests a Panel only; when only the author's family is unknown, it may also suggest a Council. |
| g5-c12 | Followed | A finding that depends on an unknown rule of your own tool is marked 'fix' until that rule is known. |
| g5-c13 | Followed | To tell whether a reviewer's family differs from the author's, the agent reads the author's family from the spec's own header; if it is missing, the review is not shown as independent. |
| g5-c15 | Followed | The command that repairs stale generated files on main asks for no confirmation. |
| g5-c16 | Followed | For a conflict in Cargo.lock, take the base branch's file, let cargo add what the branch needs, then build with the lock enforced; never edit it by hand. |
| g5-c17 | Followed | A second merge on the same machine waits up to 3 minutes for its turn, and the older separate lock for slice merges is removed. |
| g5-c20 | Followed | The idea of a git setting that joins both sides of the spec group list automatically is dropped. |
| g5-c23 | Followed | The next release removes the words 'room', 'wait' and 'pause', their two load settings and the advice to pause your own work; the load band alone says what may start. |
| g5-c25 | Followed | The administrator and the orchestrator may load the skill that explains how to clean up finished worktrees. |
| g5-c26 | Followed | Agents use build slots for cargo, and the general heavy-work register only for other heavy jobs such as training runs or large installs. |
| g5-c27 | Followed | The finish command sets no limit on test threads; it passes on any limit the caller has set. |
| g5-c30 | Followed | When your own expired claim is claimed again, Delphi says that it had expired instead of 'renewed'. |
| g5-c33 | Followed | The recommended answers on claims for other work are adopted: no clean-folder check, 8 hours for every kind, a manual check of older versions, and an amendment for any new kind. |
| g5-c34 | Followed | AGENTS.md tells agents to run the preflight command before asking you for a merge, and to follow its next step. |
| g6-c03 | Followed | The rule would say that an address turned away before any request is recorded as 'refused' with its reason, and 'fetch failed' means a request really went out. |
| g6-c06 | Followed | The rule would say that the 30-day check on whether website review is worth continuing also counts your answers given at a terminal. |
| g6-c07 | Followed | The rule would say that opening a saved source may re-check its stored address after 30 days without a new search. |
| g6-c08 | Followed | The rule would use one fixed list of reasons why a place gave no results, including 'refused by the host tool'. |
| g6-c11 | Followed | The rule would allow one retry for a submitted claim and at most two attempts for a background check. |
| g6-c13 | Followed | The rule would say that until you set an error limit, only a clear failure or your own word rolls back a trust tier, and that batch acceptance is switched off by rolling back the 'vetted' tier rather than having a switch of its own. |
| g6-c15 | Followed | The rule would state the validator limits that are built (300 characters a claim, 5 pages a claim, 20 claims a call, 100,000 background tokens a day), and mark limits without a value as not set. |
| g6-c16 | Followed | The rule would keep agents' file tools away from the facts folder, but say the list of who read a fact covers only reads made through Delphi. |
| g6-c18 | Followed | The rule would let a draft page on this machine show longer passages of text kept for reading only, and check them only when the page leaves. |
| g6-c21 | Followed | The rule would close two open questions: research keeps openly licensed pictures by default, and the app shows them at up to 1,600 pixels. |
| g6-c22 | Followed | The rule would name two actions for old summaries: 'renew' is automatic, uses no model, and works at most four minutes at a time; 'rewrite' uses a writer and happens only on request. |
| g6-c27 | Followed | The rule would say that a question closely matching an earlier topic continues that topic by default, says so, and can be told to start fresh. |
| g6-c28 | Followed | The rule would say that the scout asks for no more output than the chosen model allows. |
| g6-c29 | Followed | The rule would say that your searches and a host's searches update the index first, agents' searches never do, and the terminal search command updates it itself. |
| g7-c06 | Followed | A code-bound one-time token is needed for acts tied to shown content (answers, rule acceptance, ratification), not for reject, discard, dismiss or the validator's pass. |
| g7-c08 | Followed | Asking the validator to check a claim, or promoting a staged note, is offered in the app under the review permission. |
| g7-c09 | Followed | An answered item stays marked until you move on, then leaves the inbox and is found in History. |
| g7-c10 | Followed | Defer on a decision is a snooze shared by all sessions; on a card or a Red item it only moves the row down your list, and the expiry never changes. |
| g7-c11 | Followed | Work Output previews pictures and PDFs through a daemon read limited to files on the Work Output list. |
| g7-c12 | Followed | Specs in Work Output are grouped by their subject folder, not by number ranges. |
| g7-c13 | Followed | When a task fails, is cancelled, is blocked or ends with no answer, one built-in line saying so replaces the three dots. |
| g7-c14 | Followed | The 'no private text on disk' check covers rows that were private when written. |
| g7-c15 | Followed | After an update, 'restart needed' is true exactly when the installed program differs from the running one, once that part is built. |
| g7-c18 | Followed | The separate document viewer window is dropped. |
| g7-c19 | Followed | The by-hand check of the old console on real terminal programs is waived and noted as never done. |
| g8-c03 | Followed | The rule would say that daily tidying merges exact and near-exact duplicate notes directly, and that only the model's suggestions wait for you. |
| g8-c04 | Followed | The rule would say that no daemon reads another workspace's memory, but your own terminal command may read its ratified lessons, and the older hash list is dropped. |
| g8-c06 | Followed | The rule 'every change is a proposal accepted at the review' would cover agents' changes only; your own keep, teach, promote and ratify commands write directly. |
| g8-c07 | Followed | The rule would set the start budget at six passages and 4,000 characters, as defaults you can change. |
| g8-c09 | Followed | The rule would say that a new lesson overlapping an old one stops until you merge them or confirm both stay; an agent's overlapping proposal is refused and names the old rule. |
| g8-c12 | Followed | The rule would say that when an agent guesses why you want a lesson, the goal line itself starts with '(guess)' until you confirm or retype it. |
| g8-c14 | Followed | The rule 'a lower number never blocks' would cover your private question set only; for the repository's set, a fall over 0.02 must be accepted by changing the baseline file in the same commit. |
| g8-c15 | Followed | The rule that no agent sees a report would cover figures about models, overrides and rules only; agents may still see search-quality results. |
| g8-c16 | Followed | The rule would say that a 'solo' test uses one model for the whole team, and that a true single-agent test is needed before comparing a team with one agent. |
| g8-c18 | Followed | When a judge does not declare its model, its verdicts would be marked 'not checked for self-judging' in the report. |
| g8-c20 | Followed | The rule would say that Delphi reports when a technique no longer earns its place, and you turn it off. |
| g8-c21 | Followed | The rule would say that the committed search baseline covers keyword search only, so a fall in meaning-based ranking is caught by your own question set, not by the automatic test. |
| g8-c22 | Followed | The record would say that loading the search model early was accepted at 94.5 percent, although the target was 95. |
| g8-c23 | Followed | The rule would say that the artifact prompt log keeps your words exactly, except for secrets masked before writing, and the open question about masking is closed. |
| g8-c25 | Followed | The rule would say that a long paragraph Delphi saw you type is kept as text, up to 2,000 characters; text it did not see typed is kept only as a hash. |
| g8-c26 | Followed | The capture log would give one count of excluded files per session, one line for each refused or missing file, and one line when an old copy is evicted. |
| g8-c27 | Followed | The rule would keep `after-write` as a separate hook name, limited to the file-writing tools, beside the existing hook for finished subagents. |
| g8-c28 | Followed | The fallback change note and the Council's 'what would change this' question would stay unbuilt until their already written measurements are done. |
| g8-c32 | Followed | The review rubric would be approved by an update only while your copy equals the release's, and an update would never rewrite your team's copy. |
| g8-c35 | Followed | The rule would say that development builds are signed with the same release key until someone outside installs releases. |
| g8-c36 | Followed | The file listing owners of trusted files would be described as a marker; the list of merge paths that need you at a terminal is the actual control. |
| g8-c42 | Followed | A teammate's rules arriving through plain git would be labelled one trust level lower, and would still wait for your approval. |
| g8-c43 | Followed | Three small sync rules would follow the main trust text: an identical copy is accepted again, a clock may be 5 minutes ahead, and of two duplicate files the one with the smaller id survives. |
| g8-c44 | Followed | The claim that agents cannot read the local copy of a shared store would be limited to agents that have only Delphi's tools; the copy stays outside the workspace. |
| g8-c45 | Followed | The rule would say that endorsing a bundle changes only the origin label you see, not its trust level. |
| g8-c47 | Followed | If live delegation between installs is ever built, its daily limit would be in tokens. |
| g8-c48 | Followed | The rule would say that a store's freshness statement is accepted for at most 14 days, and that this cannot be changed yet. |
| g8-c51 | Followed | Search data over the size limit would fail when a bundle is packaged, and would be ignored with a note when one is added. |
| g8-c53 | Followed | The rule would say that an organisation's goals are never cut, so the block may exceed its size limit, and that the bundle check warns the author when they are too long. |
| g8-c54 | Followed | Approving the redaction report would be described as a step the authoring skill asks for; the enforced approval is the one at publish. |
| g8-c55 | Followed | The rule would say that Delphi does not put the missing-services report into agent results, without promising that no agent can ever see it. |
| g8-c56 | Followed | The 0.98 match check for shipped search data and the example bundle's thresholds would stay as provisional values until one run with the real model is recorded. |
| g8-c57 | Followed | The privacy scan would take member names from the store's member list as well as from your settings, and disputes and endorsement counts would be added to the bundle report later. |
| g8-c58 | Followed | The dated line that fixes a study's plan in advance would go in that study's own mission folder, not in a spec. |
| g8-c59 | Followed | Plain `delphi` would open the desktop app when it is installed and there is a display and a terminal, and otherwise `delphi chat`; the installer would report whether the app is present, not the console. |
| g8-c62 | Followed | Guided setup would be offered once per launch while no model is set up, not once ever. |
| g8-c63 | Followed | The list of your tools would skip a missing settings file silently, but note one that exists and cannot be read. |
| g8-c64 | Followed | After a Claude Code plugin update, the help would advise restarting the session, and would not claim that a reload is enough. |

## Text cleanups

| Id | By | Result |
| :-- | :-- | :-- |
| g1-f01 | Operator | Say that "only the sandbox class may run commands chosen by an agent" is a documented review rule that no test enforces, and use the class name `sandbox`. |
| g1-f02 | Operator | Limit "Red is always denied" to the deny and policy settings; with the relay setting a Red card that is not a merge is left for the operator. |
| g1-f03 | Operator | Say that the script in an authorized command is always `@snapshot/<path>`, and drop the other two locations. |
| g1-f04 | Operator | Say that only subscription logins can serve an authorized run, because no API key reaches it. |
| g1-f05 | Operator | State the process limit of an authorized command as the current count plus 128; both 512 and 256 are out of date. |
| g1-f06 | Operator | List four permission modes, `default`, `accept-edits`, `shell-auto` and `mission-auto`, and drop the sentence about `auto`, which is no longer a mode. |
| g1-f07 | Operator | Remove the two "not in force" remarks on the companion texts; they were approved by name on 2026-12-16. |
| g1-f08 | Operator | Point the rule on terminal answers to the approvals chapter, which states the current refusal while an unsandboxed program is running. |
| g1-f09 | Operator | Drop "refused" for writes by an untrusted task to normally trusted paths; they are allowed and marked, as the later text says it replaces. |
| g1-f10 | Operator | Correct the header comment and the `read_untrusted` tool description in the code, which still describe the old approval and trust on yes. |
| g1-f11 | Operator | Say that real Linux starts, and the environment each method passes, are untested; the tests use stand-in programs. |
| g1-f12 | Operator | State the service start timeout as 15 seconds. |
| g1-f13 | Operator | Name the display variables passed to the service: `DISPLAY`, `WAYLAND_DISPLAY` and `XAUTHORITY`. |
| g1-f14 | Operator | State that 4,096 bytes of a hook's output are kept, and that deny hooks run in configuration order until the first one objects. |
| g1-f15 | Operator | Keep the list of error texts from tools that fail but report success marked as a guess until real output is captured. |
| g1-f16 | Operator | State that the mail-library security exceptions were extended by the operator to 2027-05-22; the upgrade is still pending. |
| g1-f17 | Operator | Keep the rule that the operator's own reading never counts as use in this chapter, marked approved and not built; I found no other spec that carries it. |
| g1-f18 | Operator | State a card's normal timeout as 600 seconds, set by `approval_timeout_sec`. |
| g1-f19 | Operator | Define "similar" as the same tool and pattern in the same task and work folder, and "this session" as the same tool and pattern until the Delphi service stops or the grant is revoked. |
| g1-f20 | Operator | Mark the live-program check for terminal answers as built. |
| g1-f21 | Operator | Mark the rewind rules as not built. |
| g1-f22 | Operator | State that authorization-request limits are separate: 3 waiting per run, 5 per mission, one new request per 5 minutes per run, plus workspace-wide limits. |
| g1-f23 | Operator | State that a command with symbolic paths is always retyped, and that a request at the `internal_empirical` trust level or higher without them needs only the code; the same holds for a record made without a request. |
| g1-f24 | Operator | Say that matching commands no longer write the trial log or its `would_use` event; other Red cards are only logged as not matching, so the unused parts can be removed. |
| g1-f25 | Operator | Record that I found no evidence of the acceptance run from the operator's own terminal, so it stays an open check. |
| g1-f26 | Operator | Mark three things as not complete: the proven-hook check, the architect's card-free spec route, and the reader's answer reaching the chat turn. |
| g1-f27 | Operator | Add the findings folders to the list of places that default to the lowest trust level. |
| g1-f28 | Operator | State that the amendments on trusted senders, protected spec writes and the span lock are all approved; approval does not mean built. |
| g1-f29 | Operator | State that the `deny` and `allow` settings hold back library-private entries only, not the personal, internal or confidential marks. |
| g1-f30 | Operator | State the order of the visible label: confidential, private, library-private, internal, text-held. |
| g1-f31 | Operator | State the total limit on quoted text from one held source: 1,200 characters or a tenth of the source, whichever is less, with at most 300 in one run. |
| g2-f01 | Operator | Remove the banner that calls the 'who writes what' amendment proposed; it was approved on 2026-12-16. |
| g2-f02 | Operator | Take skill names out of the roles chapter and point to the generated skills catalog. |
| g2-f03 | Operator | Say that bundle groups, registry entries and search are built, and that role extensions are not. |
| g2-f04 | Operator | Mark the role-extension example 'not built' and say that bundle validation refuses the table today. |
| g2-f05 | Operator | Remove the auth_guide call from the diagram; the tool takes action_type with five fixed values. |
| g2-f06 | Operator | State the role-guidance limit once as 4 KiB per role across all bundles, marked not built; the code still uses 2 KiB. |
| g2-f07 | Operator | Delete the old enabled = [...] line from the example config; it has no effect beside the interactive list. |
| g2-f08 | Operator | State the measured role colours: validator green #22c55e and messenger lime #84cc16. |
| g2-f09 | Operator | Correct the builder's mascot mouth to the anvil shape that the code draws. |
| g2-f10 | Operator | Name both ASCII badge switches as final: DELPHI_ASCII_BADGES=1 and [mcp] badge_ascii. |
| g2-f11 | Operator | Use the pool's own face in the one-off agent example. |
| g2-f12 | Operator | Say that a Level 2 chain has 2 to 3 steps. |
| g2-f13 | Operator | Remove the orchestrator chapter's own form of the identity line and point to the identity chapter: badge, name, then role and 'via delphi' in parentheses. |
| g2-f14 | Operator | Record the librarian's chosen display name in the Greek theme's notes until the role is built, since the chapters may not use theme names. |
| g2-f15 | Operator | Mark the collaboration measures and the single push-back as built in code; no display for the measures was found. |
| g2-f16 | Operator | Add dispatch_when, persona_core and default_tier to the role-file contract, with persona_core described in the identity chapter. |
| g2-f17 | Operator | Add the validator to the listed role ids, and say that most execute names are labels only, as the generated reference does. |
| g2-f18 | Operator | State the 'no specialist found' cut-off as 0.25: the highest value at which word matching alone still met the recall bars. |
| g2-f19 | Operator | Give the escalated agent's face as x_x, a still face. |
| g2-f20 | Operator | Say that a sender with no adopted role is stored as 'host' and shown as 'role unknown'. |
| g2-f21 | Operator | Add the base tool lists of all workers to the worker-reach chapter, taken from the current worker lists in code. |
| g2-f22 | Operator | Mark the architect's larger rethink 'approved, not built' until its text is added to the spec-authoring skill. |
| g2-f23 | Operator | List four on-demand skills, adding load-aware-scheduling. |
| g2-f24 | Operator | Say that the strategist's worker holds the three research tools and record_finding beyond the read tools. |
| g2-f25 | Operator | Say that the 'untested abstraction' guard is a checklist in the skill's text, not a check in code. |
| g2-f26 | Operator | Say that the investigator's fast-triage profile sets only its thinking budget, and that its tier and turn limit are set separately. |
| g2-f27 | Operator | Move the three rules on empty research results to the research chapter, beside the other 18 words. |
| g2-f28 | Operator | Say that the project-folder amendment the message tools waited for is approved (2026-12-21) and its slice is recorded as built. |
| g2-f29 | Operator | Say that the outside-message counter is read from the store, and that no write waits for it or fails because of it. |
| g2-f30 | Operator | Drop the old wording that records carry 'after messages'; they carry the writer, and that line is worked out when shown. |
| g2-f31 | Operator | Use one test for an agy subagent everywhere: a conversation id that differs from the root id, or no root id. |
| g2-f32 | Operator | Remove the count of hook events here and point to the hooks chapter; the code has seven today. |
| g3-f01 | Operator | Mark the project-pointer change as approved on 2026-12-16, with its first part built and the pointer part not recorded as built. |
| g3-f02 | Operator | Let the identity chapter own the signature text, which is now `(role, via delphi)`. |
| g3-f03 | Operator | Say that a help request returns a help_id, not a handoff id. |
| g3-f04 | Operator | Say that answered_by names the author of the answer; the roles consulted are listed separately. |
| g3-f05 | Operator | Remove the two banners that still call the 2026-12-16 connect amendment proposed. |
| g3-f06 | Operator | Record that the Copilot release comparison was proven on Copilot CLI 1.0.123, and drop the waiting condition. |
| g3-f07 | Operator | Add the Antigravity plugin folder and its SVG logo to the layout table. |
| g3-f08 | Operator | Say that ~/.claude/local is searched for Claude Code only. |
| g3-f09 | Operator | Use one form for the Codex plugin source in all printed text; both were run, and `--ref` is the later one. |
| g3-f10 | Operator | Drop the old Copilot finding: a folder writable only by the Mac admin group now passes with a printed caution. |
| g3-f11 | Operator | Use `jessevondoom/delphi#stable` as the Copilot plugin source. |
| g3-f12 | Operator | Say that dev/hosts/agy.sh only validates the plugin; it has no live check. |
| g3-f13 | Operator | Drop the repository rules from the list of what Antigravity's rules file holds. |
| g3-f14 | Operator | Say that AGENTS.md merges on the operator's words in chat, not only at a terminal. |
| g3-f15 | Operator | Take the size figures from the test constants (orchestrator 27,555, architect 21,503) and keep none in the text. |
| g3-f16 | Operator | Record that the pre-tool hook matches Bash and WebFetch. |
| g3-f17 | Operator | Say that a hook writes only its own small per-session files and its trigger cache. |
| g3-f18 | Operator | Remove "nothing is built" from the prompt-budget and heard-seat rules; all six slices are recorded as built, the ceiling probe included. |
| g3-f19 | Operator | Correct the code comments that say a decline is never read by a decision: it makes a seat not heard, which can end a Council. |
| g3-f20 | Operator | Name lint_artifact in place of the missing lint_spec.py script. |
| g3-f21 | Operator | Add that with three or more usable model families, seats are spread across them unless the operator chose two. |
| g3-f22 | Operator | Add convening and cancelled to the list of Council states. |
| g3-f23 | Operator | State the late-reading exception once: a late final reading may clear an unknown charge and may only raise the amount. |
| g3-f24 | Operator | Say that ask_family takes a strategist or red-team seat, and that a Claude CLI seat which passed its probe may read files on its first attempt. |
| g3-f25 | Operator | Drop the sentence about 16 Copilot launches at once; only one may be unsettled at a time. |
| g3-f26 | Operator | Drop the test that merges equal dissent items; the record stays word for word and only the card groups them. |
| g3-f27 | Operator | List request_review with ask_family and Panel seats under standing permission. |
| g3-f28 | Operator | Say that the operator profile is left out of host packs and that no setting to include it exists yet. |
| g3-f29 | Operator | Say that operator/<host>-installed.json is the record for hosts whose files Delphi writes, and delivery-manifest.json is for plugin hosts, where it is still switched off. |
| g3-f30 | Operator | State the snapshot limits: 4,096 entries and 64 MiB. |
| g3-f31 | Operator | Remove the open condition about a plugin folder with no manifest; a later decision in the same text closes it. |
| g3-f32 | Operator | State the current removal phrase, REMOVE <host> <plan-hash>, unless the consent decision replaces it. |
| g3-f33 | Operator | State the exit codes: 2 for a refusal, 1 for a failure or partial result. |
| g3-f34 | Operator | State that connect waits 10 seconds for its lock and then refuses. |
| g3-f35 | Operator | Say that a Codex refresh rewrites only files in Delphi's own install record; the server entry in config.toml is reported, not rewritten. |
| g3-f36 | Operator | State what gives way when the brief is too long: whole lines that do not fit are skipped, the pointer stays if it fits, and project lines are cut and then dropped. |
| g3-f37 | Operator | State how long a ceiling-probe record is trusted by pointing to the gate record's constant. |
| g3-f38 | Operator | State that an abandoned Panel is dropped after six hours and that 32 may be open on one machine. |
| g3-f39 | Operator | Point to docs/reference/host-subagents.md for host results: Claude Code, Copilot and Codex show partly verified results from 2026-11-07. The fixed "not yet verified" sentence does not read that file. |
| g3-f40 | Operator | State that preflight fails a pull request with no spec named, unless it is only Markdown or a small exempt change. |
| g4-f01 | Operator | Say that the persona slot is empty by default and is filled as the 'persona' setting says, up to 400 characters. |
| g4-f02 | Operator | Say that live usage meters exist and can order seats when the quota setting allows it, and that automatic assignment treats a seat as nearly spent when you marked it so or it was recently throttled. |
| g4-f03 | Operator | Say that the shipped role table sets the preferred class: quick for investigator and scout, steady for roles not listed. |
| g4-f04 | Operator | Name the routing event model.assigned, with fields class, floor and evidence; drop scaling_rationale. |
| g4-f05 | Operator | Use homogeneous_retry for a build retry and 'Homogeneous (low diversity)' for a Council. |
| g4-f06 | Operator | State the retry limit for a busy provider: 60 seconds in total, then failover. |
| g4-f07 | Operator | Mark the ratified effort ceiling per kind of task as not built; no such setting was found. |
| g4-f08 | Operator | Say that the OpenAI Responses format is still not built and is deferred; OpenAI-style services use the compatible chat format. |
| g4-f09 | Operator | Use one incomplete-row count in each unit and separate unit and credit counts in each group, and list callers in the group's 'initiators' field. |
| g4-f10 | Operator | Say that remaining quota is always shown beside each seat, and that the setting changes only the order. |
| g4-f11 | Operator | Remove the test case with an estimate of 89 and the row limit reached at 100; it cannot happen. |
| g4-f12 | Operator | State that the live Copilot session check has not been run and only the first part of the spending reader is built. |
| g4-f13 | Operator | Describe connectors as shipped: login and identity names, three tool classes (read, draft, write), 30 calls a minute and 20,000 characters a result by default. |
| g4-f14 | Operator | Remove the sentence that says moving from a CLI to an API account within one run is not built. |
| g4-f15 | Operator | Say that '--permission-prompt-tool stdio' turns on Claude's approval link. |
| g4-f16 | Operator | Remove the old statement that Delphi will not act as a tool server for other tools; it does. |
| g4-f17 | Operator | For a Gemini-CLI builder, say that commands go through Delphi's command tool and rules, and that file edits follow your approval mode, so 'accept-edits' raises no card. |
| g4-f18 | Operator | State that connector support is built but has never been run against the real services, and that Google, Slack and Zoom are unproven. |
| g4-f19 | Operator | State the idle stop as 300 seconds by default and 900 for the Gemini CLI, adjustable from 60 to 1,800. |
| g4-f20 | Operator | Say that a project with its own .agents folder cannot be built with the Gemini CLI and that the task must use another account. |
| g4-f21 | Operator | Mark the JSON-in-text fallback and the full account test as built. |
| g4-f22 | Operator | Take the state of each CLI option from the committed coverage lists, including the labels used, planned and operator-only, and correct the stale Codex and Copilot rows. |
| g4-f23 | Operator | Record that the live re-test of 2026-11-21 passed: Copilot's deny rules stop reads in the temporary folder, so the fallback was not needed. |
| g4-f24 | Operator | State that a CLI test result is valid for 14 days and only for the tested version. |
| g4-f25 | Operator | State that Copilot request fractions are kept as whole thousandths. |
| g4-f26 | Operator | Add the recorded reasons for the refused options: they reach outside the run, load other code, or change your own settings. |
| g4-f27 | Operator | Add launch, empty and provider to the listed causes of a daemon notice. |
| g4-f28 | Operator | Remove the wording about version checks at start; tools are only looked up, not run. |
| g4-f29 | Operator | Say that background limits are per login, not per endpoint, and that a notice appears once per cause a day across all jobs. |
| g4-f30 | Operator | Say that all three safeguard parts must be merged before repeats can be skipped. |
| g4-f31 | Operator | State that in the app starting a new session needs the 'control' permission and viewing its context needs 'private'. |
| g4-f32 | Operator | Name the trimming settings, state that the last 6 turns are kept, and describe the fall from whole turns to one line to a count using the code's budget split. |
| g4-f33 | Operator | Mark the separate sign-in folder as not built, since the token method works, and point to the code's list of instruction file names. |
| g4-f34 | Operator | Update build state: app job buttons are built; 'sessions summarize' is not; progressive tools, family notes, trace review, context breakdown and result handles are deferred. |
| g4-f35 | Operator | Use the code's list of read methods for the watcher: it has kb.get and not observe.diff. |
| g4-f36 | Operator | State five daemon sockets, 15 seconds for the normal start and 5 seconds for the direct path. |
| g4-f37 | Operator | Change the refused console's advice to 'or use the desktop app', since the app can also send messages. |
| g4-f38 | Operator | Take the console rules from the code: a takeover that carries an old session number is refused as 'seat lost', and the two method lists are fixed there. |
| g4-f39 | Operator | State that the watcher's greeting still has no daemon id, so the process number is matched, and add the update and restart fields to the presence table. |
| g4-f40 | Operator | Name the session record as the source of the fallback owner, add --workspace to the long relink usage, use 'delphi project list', and point the health line to its new chapter instead of '§17'. |
| g4-f41 | Operator | Say that the in-app consent amendment is approved (2026-12-16) and includes enrolling the consent credential. |
| g4-f42 | Operator | State that a folder held because of a broken identity file is stamped 'held:' with an empty id. |
| g4-f43 | Operator | Define 'part 5' as the work that ties each call to its project, protects old results and adds the per-method table; switching projects through the host's folders waits for it. |
| g5-f01 | Operator | Tell agents to read specs with the show command or its tool, not by opening the compiled file, so the read is counted and stale files are refused. |
| g5-f02 | Operator | Say that the compile removes output files with no source, and only the check mode reports them as errors. |
| g5-f03 | Operator | Say that only the specs commands, their tool versions and the page renderer read the compiled files. |
| g5-f04 | Operator | Remove the tier column from the description of the index. |
| g5-f05 | Operator | List the governed paths as the code has them: specs, memory, agents, skills, themes, context/heuristics, and the files GOVERNANCE, SPEC, REVIEW, AGENTS, CLAUDE, GEMINI, HEURISTICS and .github/copilot-instructions. |
| g5-f06 | Operator | Say that the builder never writes, rewords or approves a spec, but may ask the daemon to commit the architect's exact text. |
| g5-f07 | Operator | Say that when another family than the one asked answered, the seat counts as unanswered and its text is withheld; the substitution flag is only a detail of that result. Correct the tool description to match. |
| g5-f08 | Operator | Say that ask-family seats lose read tools when the tool's version changes, while branch reviewers keep them for 5 days. The operator chose this split on 2026-12-19. |
| g5-f09 | Operator | Correct the branch review tool's description: the reviewer may have read tools, and the answer already says which ones ran. |
| g5-f10 | Operator | Say that a reviewer's edits and shell calls are always refused; the approval route applies only to future writer seats. |
| g5-f11 | Operator | Say that read tools are the default for ask-family seats and drop the older 'no tools offered' test for seats that read. |
| g5-f12 | Operator | Add that a tool version that fails its test is tried once more after 24 hours, and that three undecided tests also end read access. |
| g5-f13 | Operator | Say that the working directory is sent by Delphi's connection and is not an argument of the review tool. |
| g5-f14 | Operator | Say that a reviewer whose model is not reported or not in the family table earns no credit as another family. This covers agy too, if it reports none. |
| g5-f15 | Operator | Add the two app permission files to the list of paths that need your terminal; the committed list already has them, on your decision of 2026-12-11. |
| g5-f16 | Operator | Remove the slice tracker from the list of conflicts that the refresh command settles by itself. |
| g5-f17 | Operator | Say that a normal pull request needs the queue label, and one that changes merge controls never has it and is merged by you directly. |
| g5-f18 | Operator | Say that automatic merging stops after two errors in a row; nothing resumes it. |
| g5-f19 | Operator | Say that a conflicting pull request in a slice merge is refused, not refreshed; after someone refreshes it, all checks run again. |
| g5-f20 | Operator | State the quote check: not empty, at most 2,000 characters, no control characters, and the pull request number present as its own number. |
| g5-f21 | Operator | Say that cleanup keeps and reports a branch that another open pull request uses as its base; it does not redirect that pull request. |
| g5-f22 | Operator | Say that cleaning up all merged branches only prints its plan until --yes is added. |
| g5-f23 | Operator | State the size limit of a slice merge as exactly 1,200 changed lines, not counting compiled files, the reference docs, tracker files, snapshots and lock files. |
| g5-f24 | Operator | Say that Delphi always makes a merge commit, and remove the setting that claims to change this; I found no such key in the config files searched. |
| g5-f25 | Operator | Remove the claim that a build slot records its target folder. A cache is kept if the slot's text mentions it, if a process uses it, or if it changed in the last 24 hours. |
| g5-f26 | Operator | Say that the holder name decides ownership only for an entry with no recorded session; otherwise it is just a label. |
| g5-f27 | Operator | Use the code's warning line for a forced start, 'recorded over the slot admission with --force'. |
| g5-f28 | Operator | Say that each removable worktree gets one printed line and that no branch is deleted. |
| g5-f29 | Operator | Name the setting that gives the place of the old hand-kept slots file, [forge] legacy_slots_file; when it is not set, nothing is read. |
| g5-f30 | Operator | Say that when the load cannot be read, no new cargo run may start. |
| g5-f31 | Operator | Say that when the process list cannot be read at all, the slot commands change nothing and exit with code 4. I relied on the writer's reading for the exit code. |
| g5-f32 | Operator | Give the exact reasons shown for a kept cache: 'modified N min ago' and 'live slot'. |
| g5-f33 | Operator | Print the GitHub ruleset command with the strict setting off. The live setting is off, and the old text would turn it back on. |
| g5-f34 | Operator | Add the app job to the CI table as always required, with its steps skipped on the fast path, and add it to the gate script's self-test. |
| g5-f35 | Operator | Say that CI retries a failed test once by itself, and that rerunning the whole job after that is a person's choice, made after reading the failure. |
| g5-f36 | Operator | Say that the 'why did CI fail' command counts random failures only on main and this pull request, while the separate script covers all recent runs. |
| g5-f37 | Operator | Remove the statement that the final CI job checks out no code; it checks out only its scripts folder. |
| g5-f38 | Operator | Give the test report cache path with the attempt number, ci/junit/<run>/<attempt>/. |
| g5-f39 | Operator | Say that a real failure decides the result even when another test passed on its retry, and that a run whose only oddity is such a retry is green. |
| g5-f40 | Operator | List what each CI job runs, taken from the workflow file (for example, lint runs Clippy, the repository lint and four data or script checks). |
| g5-f41 | Operator | Add that a failure in GitHub's own artifact or cache service is recognised from three known error texts, even when the status page is green. |
| g5-f42 | Operator | Add the three optional search-test keys (eval_before, eval_after, eval_waived) to the list of tracker file fields. |
| g5-f43 | Operator | Say that a pull request that is only behind main may merge on its own green CI; only a conflict needs an update. |
| g5-f44 | Operator | Correct the messages section: a claim has no session handle, and the holder is a label that is never shown in the brief. |
| g5-f45 | Operator | Correct AGENTS.md: a claim is also stored on the shared Git remote, so other machines see it. |
| g5-f46 | Operator | Say that the finish command renews a claim only when it is run with its body option. |
| g5-f47 | Operator | Say that preflight waits while GitHub is still working out the merge state, and gives its own next step for a merged or closed pull request. |
| g5-f48 | Operator | Say that a test record made with uncommitted changes does not count for the stop check. |
| g5-f49 | Operator | Test the draft-amendment refusal with a sample spec, because the amendment named in the test is now approved. |
| g5-f50 | Operator | Say that the finish command exits with code 1 when a check fails. |
| g5-f51 | Operator | Name the orchestrator chapter as the owner of the rules on where a slice may be claimed, and point to it from claims. |
| g5-f52 | Operator | Point to the approved rule on protected approval records instead of calling it a proposal; it was approved on 2026-12-16. |
| g5-f53 | Operator | Put the fast path's list of file paths in the merging chapter and point to it from finishing. |
| g5-f54 | Operator | Renumber the lettered claim rules (53a to 53k) with plain numbers before adoption. |
| g6-f01 | Operator | State that a session under the private-read mark researches the web like any other, may receive the planned queries, and the reply says 'planned_under_mark'. |
| g6-f02 | Operator | State the default research depth as 'survey' for every caller. |
| g6-f03 | Operator | Remove 'want' and 'context_pointers' from the research request; neither is in the tool. |
| g6-f04 | Operator | State that a command-line model with its tools off may serve the scout's single calls when no other endpoint can, and correct the tool description that says it cannot. |
| g6-f05 | Operator | State the default for text of unknown licence as 'local_text', in the library chapter only. |
| g6-f06 | Operator | State the signature form as 'Name (role, via delphi)'. |
| g6-f07 | Operator | Point picture formats and storage to the library chapter: WebP is accepted, SVG is off by default, and new pictures stay with their library source. |
| g6-f08 | Operator | State that retraction checks, archived copies and citation chaining are on by default with no setup question, drop the undefined exit criteria and the search_log key, and correct the settings guide sentence about setup questions. |
| g6-f09 | Operator | State that links found on a page are never followed, citation chaining aside. |
| g6-f10 | Operator | State that Delphi may also read addresses its own search returned, not only listed websites. |
| g6-f11 | Operator | State that the validator uses the keyless Parallel engine only when background validation is on. |
| g6-f12 | Operator | State the overlap bar: half of the question's words and a search score of 0.003, both settings. |
| g6-f13 | Operator | State the refresh period: 90 days by default, set per topic, held between 7 and 730 days. |
| g6-f14 | Operator | State that a run whose checking budget runs out ends as 'partial'. |
| g6-f15 | Operator | State that only Delphi's own searches count as seen addresses, that these are kept for the same host session as 'search:earlier', and that one-time grants are never restored. |
| g6-f16 | Operator | State that Delphi's fetcher reaches trusted websites and any address its own search returned. |
| g6-f17 | Operator | State that the connected-account workers and skill are built, that only the live checks are open, and that the worker file is scout.md. |
| g6-f18 | Operator | List the six website kinds: standards, government, journal, encyclopedia, documentation, news. |
| g6-f19 | Operator | State the values: a domain is young for 180 days (does not act yet, as nothing supplies an age), and first sightings within 24 hours count once. |
| g6-f20 | Operator | State that at most 3 remembered-page searches are proposed (a setting, 0 to 10) inside the card's 10 items, and each one sent costs a step. |
| g6-f21 | Operator | State that pages to fetch are approved only in the app; elsewhere the card can only be declined. |
| g6-f22 | Operator | State that no failure word names a bot challenge: the run stops at once on 'http_429' or 'cloaked', and after a second 401, 403, redirect or network failure. |
| g6-f23 | Operator | State that only the validator may use the fact-validation skill, and that its skills are fact-validation and spec-driven-build. |
| g6-f24 | Operator | State both record types: 'validator.verdict' carries each outcome with its claim, and 'validator.event' carries audits, checks and fact reads; the validator's instructions are right as they are. |
| g6-f25 | Operator | State that saved page copies used as evidence live under the install home, in validation/snapshots. |
| g6-f26 | Operator | State that statements merely attributed to a source are left out of search unless the internal 'include_attributed' option is set. |
| g6-f27 | Operator | Give the reason for the two safety latches as 'the daemon never changes a ratified setting by itself', since the app can now write settings. |
| g6-f28 | Operator | State that you accept one claim with 'delphi claims validate' and all vetted claims with 'delphi validation accept-all', and that acceptance is recorded on the library claim, not in the facts folder. |
| g6-f29 | Operator | Replace 'closed list of definitional statements' with the skill's actual rule: a definitional, arithmetic or purely logical claim is trivial. |
| g6-f30 | Operator | Treat the source text cache as built, pin and re-extract commands included. |
| g6-f31 | Operator | State that a research run may look up archived copies and records them in its own status, while the manual command stays separate. |
| g6-f32 | Operator | State that a retraction or an expression of concern stops a paper counting, while a correction is only a label. |
| g6-f33 | Operator | Drop 'only the console' and point to the approvals chapter for where cards are answered. |
| g6-f34 | Operator | Correct the archive table: a run never sends an address with a query string; your own lookup sends the address exactly as the source had it. |
| g6-f35 | Operator | State the one exception wherever the rule appears: the first https address in a DOI's own record is read once. |
| g6-f36 | Operator | State that nothing is stored for an address Delphi may not read when no text is handed over. |
| g6-f37 | Operator | State the source folder as library/sources/<id>/. |
| g6-f38 | Operator | State the commands as 'delphi sources cache list\|purge\|pin\|unpin', with '--older-than' kept and the older 'private' spelling still accepted. |
| g6-f39 | Operator | Correct the settings guide row that says a host's run keeps no pictures. |
| g6-f40 | Operator | State the re-check limits: 20 a day, fixed in code; no per-website delay is needed because one opening makes one request. |
| g6-f41 | Operator | List the eight reasons a result was not kept: page_cap, budget, refused, fetch_failed, capture_failed, lead_not_stored, not_followed, lead. |
| g6-f42 | Operator | State that retraction data is imported from a file only; an address is refused. |
| g6-f43 | Operator | State that when nothing else can go, a new capture gives up its own text, and that pinning protects both the text and the raw file. |
| g6-f44 | Operator | State the 8 MiB size limit for a picture, and list the licence checks by the fixed words the code records ('commons' and 'figure_link' were found; take the rest from the code). |
| g6-f45 | Operator | Add one table naming the separate marks (private, internal, personal, confidential, held text) and point every outgoing check to the shared label function. |
| g6-f46 | Operator | Drop the sentence holding back rebuilds after a writer change; that work is built. |
| g6-f47 | Operator | Treat 'a citation on every statement' as writing guidance; an uncited statement passes as 'unchecked' on a search page. |
| g6-f48 | Operator | Use the banner 'Generated, not validated' for topic pages, exports included. |
| g6-f49 | Operator | State that Delphi writes the reference list for every page and the writer adds none. |
| g6-f50 | Operator | Add the two marks the code has: 'states no fact' for headings and 'supported (repaired)'. |
| g6-f51 | Operator | State the threshold for a note to the writer: the same kind of mark on 3 pages among the last 10 builds, with the share test the code applies. |
| g6-f52 | Operator | State that the per-writer history file and quality document were replaced by each page's own history and one health line, and that the app panel shows those counts. |
| g6-f53 | Operator | State that you answer attestations with 'delphi kb attest' at a terminal. |
| g6-f54 | Operator | State the numbers: at least 35% of the text must be real content, and shared text is at most 1,200 characters or a tenth of the source. |
| g6-f55 | Operator | State that both happen when a source changes: the affected statements are re-checked, and the page becomes due for a rebuild. |
| g6-f56 | Operator | State that an agent starts with at most 6 passages, 2 from one document and 4,000 characters in all, and point to the memory rule for child tasks. |
| g6-f57 | Operator | State that a host's search returns Delphi's own documentation in a separate group, while agents' and your own search leave it out unless asked. |
| g6-f58 | Operator | State that project files are always indexed as untrusted, whatever they say about themselves. |
| g6-f59 | Operator | Add each role's own project memory to the list of what a project's index holds. |
| g6-f60 | Operator | Name what an agent's search does include by default: held library text, evidence packs and research material, all labelled untrusted. |
| g6-f61 | Operator | Widen the list of indexed material to include published topic pages; search pages stay out. |
| g6-f62 | Operator | State that the search service never re-ranks with the second model. |
| g6-f63 | Operator | List four search modes: hybrid, lexical, lexical-deadline, lexical-warming. |
| g6-f64 | Operator | State only the result: a saved change is seen by the next search. |
| g6-f65 | Operator | Mark the count of host reads as built; it stores fact ids and a hit count, not the query. |
| g6-f66 | Operator | Record the measurement: recall was 0.70 at both depths, so 200 is kept for every search. |
| g6-f67 | Operator | State the two weights (0.1 for a sentence, 0.15 for any-word matching) and take from the code whether they multiply; I did not settle that part. |
| g6-f68 | Operator | State the index's file size limit as 512 KiB, and take the long-section split (3,500 characters, from the writer's reading) from the code. |
| g6-f69 | Operator | State the setting '[projects] own_project_boost', 0.001 by default and at most 0.1. |
| g6-f70 | Operator | Replace the reader pool wording: there is one reader per index, and a search that waits past 800 ms gets the keyword answer. |
| g6-f71 | Operator | State that a host's search returns kept summary pages as text, in a labelled group, not as source lists. |
| g6-f72 | Operator | State that a host names the role it acts as; the search then reads that role's own memory and the shared summaries, never another role's. |
| g6-f73 | Operator | State that the project-roots amendment is in effect, and check the symlinked-folder wording against its tests. |
| g6-f74 | Operator | Point to the fixed list in the code: 44 file extensions and 31 file names. |
| g7-f01 | Operator | Say 'the release's checksum file, read and recorded by the daemon', and do not call it signature-verified. |
| g7-f02 | Operator | Say that no request method answers a card; the answer permission does, through app.approval_resolve. |
| g7-f03 | Operator | Say that the app starts a daemon when you click Start. |
| g7-f04 | Operator | State the terminal pairing list once: read, request, answer, control and review (private offered) where the carrier sandbox is on, else read and request; correct the 'not yet' comment in app_grants.toml. |
| g7-f05 | Operator | Say that the app writes only under <home>/app/ (key, marks, exports, and consent if built) plus its cache in the app data folder. |
| g7-f06 | Operator | Six knowledge reads, images included. |
| g7-f07 | Operator | The pairing code is six characters, shown with a dash. |
| g7-f08 | Operator | Say 'each writer in the list' instead of 'each of the six writers'. |
| g7-f09 | Operator | Fix the guide: a revoke cancels the key's running requests; only work past its last check, or an update being applied, runs on. |
| g7-f10 | Operator | Say that only the 180-day expiry uses the last-used time. |
| g7-f11 | Operator | State the built limits on unproven connections: 8 for the socket, 3 for one peer, and 16 waiting out a refusal. |
| g7-f12 | Operator | Correct the comment in app_grants.toml: a pin takes a finished reply or a whole document; the daemon refuses passages and typed text. |
| g7-f13 | Operator | Say that external_untrusted is the stored trust value and external_unvalidated is only label wording. |
| g7-f14 | Operator | Name the one-hour lifetime as the default when an item has no deadline. |
| g7-f15 | Operator | Say that Settings shows tokens and never dollars. |
| g7-f16 | Operator | The title bar shows a dot and one short word; permissions are in the popover. |
| g7-f17 | Operator | Three sidebar groups: NOW, KNOWLEDGE, ARCHIVE & TEAM. |
| g7-f18 | Operator | Role rows show Working now or Available; drop 'no seat' and 'not served yet'. |
| g7-f19 | Operator | Remove the configured tier from the not-served list; app.settings_get serves it. |
| g7-f20 | Operator | Start the breadcrumb with Library, not Research. |
| g7-f21 | Operator | The council list now serves where a verdict was chosen; stop calling that read missing. |
| g7-f22 | Operator | Record typed answers in your own words and bulk ticks as dropped. |
| g7-f23 | Operator | The mission notebook is a Missions view opened from a chapter of History. |
| g7-f24 | Operator | At a terminal, y allows; use the later prompt words; the four-character code is deferred. |
| g7-f25 | Operator | Keep checklist number 66 for the decisions pane and give the workspace row the next free number. |
| g7-f26 | Operator | Name the commands in place of the wrong row numbers, and fix chat's stale hints for pin, notes, follow, resume-host and export, which the app now has. |
| g7-f27 | Operator | Say that no release ships a Linux app; the code would open one if present. |
| g7-f28 | Operator | Add that delphi opens chat, never the app, inside an agent seat. |
| g7-f29 | Operator | List chat's own /sources command and remove the dead 'not in chat' hint. |
| g7-f30 | Operator | Say that until the console is deleted its flags work as today, and that the inline console goes with it. |
| g7-f31 | Operator | Old console: Ctrl+T opens tool output and Ctrl+O opens links; Ctrl+C leaves on the second press (fix ui/README.md). |
| g7-f32 | Operator | Four approval modes: default, accept-edits, shell-auto, mission-auto; the screen shows 'accept edits'. |
| g7-f33 | Operator | Remove /scale, /operator and /decide from the old console's text. |
| g7-f34 | Operator | Old console details follow the later text or the code: bulk approve covers only opened cards; DELPHI_THEME comes first; mode before 'no model'; the shorter budget stop line. |
| g7-f35 | Operator | The old console's left pane is the knowledge window; no agent reasoning is kept or shown. |
| g7-f36 | Operator | Untrusted documents are never offered over the HTTP service; a person at the window sees them labelled. |
| g7-f37 | Operator | Old console colours: describe the code and its test as they are, list the known low-contrast exceptions, and read NO_COLOR as 'no colour codes'. |
| g7-f38 | Operator | Only cards say 'needs you'; failures share the colour with a different sign. |
| g7-f39 | Operator | The result list shows a status column, and memory is a default filter chip. |
| g7-f40 | Operator | Cite section 4, not 7, for the reader's keys. |
| g7-f41 | Operator | The index of PDF, DOCX, EPUB and media names is built. |
| g7-f42 | Operator | Remove 'delphi kb search --online'; it does not exist and the web is reached by asking for research. |
| g7-f43 | Operator | Keep the fuller short-reply rule: five words or fewer, or an opening reply word. |
| g7-f44 | Operator | State the one-time token on app answers as built, not optional. |
| g7-f45 | Operator | The app's capability files and tauri.conf.json are gate paths; spawn_sites.toml is not. |
| g7-f46 | Operator | The app does not show where a turn went; an attached console prints one line. |
| g7-f47 | Operator | A stop does not deny open cards: they expire at the next start and the action is asked again. |
| g7-f48 | Operator | Mark the 'no daemon' against 'connecting' split as not built. |
| g7-f49 | Operator | Name all three single ratified keys: seats.spread, routing.max_cost_class and forge.ask_family_tools. |
| g7-f50 | Operator | Drop 'other keys are set in config.toml' from the Settings footer when editing of ordinary settings ships. |
| g7-f51 | Operator | You accepted that the app shows a copyable command that pushes a governed-file change and opens its pull request. |
| g8-f01 | Operator | Name the allowed `kind` values for each store: practice, pitfall, fact or preference for short-term notes; finding for findings; fact, episode or procedure for older entries. |
| g8-f02 | Operator | Correct the diagram: a task that has read nothing external does not receive an untrusted episode. |
| g8-f03 | Operator | Correct the `delphi mcp` help: the investigator's worker inherits the session's tools too, and on Claude Code five other workers inherit all but a named list. |
| g8-f04 | Operator | Mark `learn candidates`, `learn promote` and the doctor's lesson-file repairs as approved, not built. |
| g8-f05 | Operator | Use `missions/<id>/traces/<role>-<task>.md` for the episode file. |
| g8-f06 | Operator | Change the episode example's trust level to `internal_generated`, the highest an episode can have. |
| g8-f07 | Operator | Say that `learn keep` works while the daemon runs for a short-term note, and needs it stopped for a note that is only staged. |
| g8-f08 | Operator | List the zones searched at a start: core, context, specs, knowledge, library, bundles, research and short-term notes. |
| g8-f09 | Operator | State the note limits: three agent notes a task and 30 captured items a mission. |
| g8-f10 | Operator | State that disputes count once per role and mission, host disputes are shown but not counted, and you clear them. |
| g8-f11 | Operator | Leave out the retired arming, hourly limit and presence-proof text; keep the app label, the digest line and one-click unteach. |
| g8-f12 | Operator | Show the learning and training-experiment texts as approved on 2026-10-26, and drop the lines that say draft or that nothing has run. |
| g8-f13 | Operator | Say that a dismissed claim is offered again when its words, its trust level or, for a host note, its evidence change. |
| g8-f14 | Operator | Update the built list: the goal line, teach, lessons and unteach are built; the card inbox, the skill lines and the served-lesson count are not. |
| g8-f15 | Operator | State that the runner, reports and judge exist, and that seed suites, probe runs, grader calibration, `train propose`, its CI check and delivery in updates are deferred. |
| g8-f16 | Operator | State the connection limits: 3 unproven for one program, 8 for the socket, and 16 waiting after a refusal. |
| g8-f17 | Operator | State that revoking a key cancels a page rebuild at its next check; past the last check it runs to its end and says so. |
| g8-f18 | Operator | State that `learn drop` works only while the daemon is stopped, and that a short-term note is marked wrong instead. |
| g8-f19 | Operator | Say that judging uses one red-team call for each order, not a Council round. |
| g8-f20 | Operator | Say that `train validate` flags an unverified pack, and `train run` refuses it unless you allow it. |
| g8-f21 | Operator | Point to `arms-defs.toml` for the list of test setups, and drop the fixed list. |
| g8-f22 | Operator | Say that the view named `default` means 'without held text' and that the name is historical. |
| g8-f23 | Operator | State that a history series is one set version, one path and one view. |
| g8-f24 | Operator | State that `before` and `after` come from the run's `--label`. |
| g8-f25 | Operator | Mark the behaviour suites, the tool-count test and the effort-by-phase test as approved, not built. |
| g8-f26 | Operator | Say that all five committed research packs carry a verification stamp and a fingerprint; drop the text calling them unchecked. |
| g8-f27 | Operator | Point the evals chapter to the routing chapter for the seeded-defect cases, and assign the other two benchmarks an owner there. |
| g8-f28 | Operator | State that promoting a statement writes a claim, and that neither the handler nor the function called writes a log event of its own. |
| g8-f29 | Operator | Say that only a page with a free-form script always asks you; other files in the mission folder are written without a card and show their size and hash in the result. |
| g8-f30 | Operator | Say that image tags and `data:` addresses are refused in pages; the browser policy's allowance for `data:` images is unused. |
| g8-f31 | Operator | Correct the claim: the browser policy does not stop script-driven navigation, so the checker refuses it, forms are blocked, and you review every page with a script. |
| g8-f32 | Operator | Say that the 90-day age budget deletes nothing and is only counted; at 50 MB Delphi stops adding and says so. |
| g8-f33 | Operator | State how to turn a project's history on again: remove the marker file that `history off` prints. |
| g8-f34 | Operator | Write the new pack folders as `<workspace home>/gen/`, `current` and `aside/`. |
| g8-f35 | Operator | Say that plain `doctor` is offline and reads stored probe results; `delphi endpoints test --probe` or a fix you accept runs the probes. |
| g8-f36 | Operator | Say that the previous program is kept as `delphi.prev` beside the installed one. |
| g8-f37 | Operator | Show the installer amendment as approved on 2026-12-16. |
| g8-f38 | Operator | Use the code's message: 'if the repository is private, run `gh auth login` ...'. |
| g8-f39 | Operator | Mark the installer amendment as approved, not built. |
| g8-f40 | Operator | Note that #1267 and #1268 merged on 2026-12-17 as spec text only, and tie the interim behaviour to the slices being built, not to those merges. |
| g8-f41 | Operator | Define `--only-newer` as the app's update flag: it installs nothing and exits with its own code when the release is not newer. |
| g8-f42 | Operator | Renumber the install chapter's rules once, after your decisions are applied. |
| g8-f43 | Operator | Say that Homebrew checks the formula's checksum, not a build record; also note that the formula job failed in the last three releases, because GitHub Actions may not open pull requests. |
| g8-f44 | Operator | Use the built command names, `retract` and `republish --old <did>`, and mark `endorse --all-pending` as not built. |
| g8-f45 | Operator | Remove 'not built yet' for the tier field from the Xenia docs page. |
| g8-f46 | Operator | Add `report.json` to the files left out of a bundle's file list. |
| g8-f47 | Operator | Say that search data is limited to 256 MiB for each file, 64 files and 1 GiB in all. |
| g8-f48 | Operator | Add the separate limits for `sources/` to the archive rule: 20,000 files and 1 GiB. |
| g8-f49 | Operator | State the unknown-format check as step 0, before all others. |
| g8-f50 | Operator | Say that the bundle lock file is written only by Delphi's own commands, under a lock. |
| g8-f51 | Operator | Say that the red-team role gets the organisation block on any task that uses tools and is not a Council seat. |
| g8-f52 | Operator | Say that an agent reaches a bundle's imported sources through library search, not by opening a bundle path. |
| g8-f53 | Operator | Mark the ranking penalty for a bundle that does not match your projects as not built. |
| g8-f54 | Operator | Say that only the bundle's own review date affects ranking today. |
| g8-f55 | Operator | Say that `--auto-update-bundles` is a built flag for one sync run, not a stored setting. |
| g8-f56 | Operator | Add `endorsed` and `member-signed` to the levels `bundle serve` accepts; the code already serves them. |
| g8-f57 | Operator | Drop 'the one exception', because Delphi now has its own MCP server. |
| g8-f58 | Operator | Mark `bundle sources add` as built; it is dispatched outside the bundle command's own file. |
| g8-f59 | Operator | Mark `package --vectors` as built; only the test with the real model is left. |
| g8-f60 | Operator | Use the built download limits: 2,064 files and 1 GiB plus 64 MiB. |
| g8-f61 | Operator | Say that `plugin.json` never carries the bundle's hash, because that would be circular, and correct the table. |
| g8-f62 | Operator | Say that team rules reach `distill` as `context/team-heuristics.md`, and drop the separate entry. |
| g8-f63 | Operator | Quote the current 'daemon not running' sentence from the code once, in the chapter that owns it. |
| g8-f64 | Operator | Add codex and copilot to the table of tools the capabilities map covers. |
| g8-f65 | Operator | State the general advice as `delphi setup`, and the Copilot-only case as also naming `delphi bridge setup copilot`. |
| g8-f66 | Operator | Drop 'restores the earlier entry': each attempt uses a fresh keychain entry, and undo deletes only that one. |
| g8-f67 | Operator | Word the Council check as 'the whole result holds exactly one JSON object'. |
| g8-f68 | Operator | Say that `delphi status` shows only how many tasks run, so it cannot identify a question sent to another model. |

## No change needed

| Id | By | Result |
| :-- | :-- | :-- |
| g1-n01 | Operator | The sources already call the seat check a guard against mistakes and name the real boundary, so nothing needs to change. |
| g1-n02 | Operator | The rule already says that a service missing a credential names the unusable endpoint and the reason. |
| g1-n03 | Operator | The rule already covers it: when a host's policy cannot be seen, it counts as unknown and the finding becomes an open question. |
| g1-n04 | Operator | The app keeps live text separately for each task by tracking which seat wrote it (app/src/live.ts); only the frozen console mixes the words. |
| g1-n05 | Operator | The app has a screen to keep or revert provisional decisions (app/src/screens/Review.tsx), and the terminal commands stay too. |
| g1-n06 | Operator | The plan for retiring the console keeps `/ratify`, `/decisions` and `/merge` in `delphi chat`, and the app has ratify and review screens. |
| g1-n07 | Operator | The operator already decided that timers stay at the terminal; the app answers merge cards, and `/merge` in chat raises one again after a headless run. |
| g1-n08 | Operator | The publication routes, the check after publishing and the contested state are all present in another chapter (agents/06-host-worker-reach.md, REACH-112 to REACH-115 and the rules after them). |
| g1-n09 | Operator | The approved text leaves this open on purpose as a later option, and the current behaviour is clear: read-only tasks keep the pasted project notes. |
| g2-n01 | Operator | You decided on 2026-12-16 to keep the old name 'integrator' only for reading old records, so its presence in the record format is intended; whether the test that no writer emits it exists is a build check (I did not find it by its planned name). |
| g2-n02 | Operator | The two texts do not conflict: one says that spec adds no write path of its own, and the other adds a separate tool that no role holds yet. |
| g2-n03 | Operator | You approved these added cards explicitly on 2026-12-22, and they guard files that Delphi still obeys directly; the writer also proposes keeping them for now. |
| g2-n04 | Operator | This was already decided, for a stated reason: on that host the orchestrator's read-only worker could otherwise start a worker with edit and shell tools. |
| g2-n05 | Operator | The read count is advice that blocks nothing, so the rule stops no work you direct. |
| g2-n06 | Operator | The librarian's trigger is not met by count: the three folders hold about 120 tracked Markdown files against a limit of about 150, and anyone can count them. |
| g2-n07 | Operator | The librarian is not built, and the text says it only proposes such fixes through the normal write path; the details belong to its build. |
| g2-n08 | Operator | Whether earlier findings can be found by area is a check for the builder, already listed as unverified, and needs no choice from you. |
| g2-n09 | Operator | The text already tells the builder of that slice to name the example set before running the test. |
| g2-n10 | Operator | The accepted form of a record id and the storage of the writer field are build details for an unbuilt command. |
| g2-n11 | Operator | You already accepted leaving the check of quoted merge words to a separate, later amendment. |
| g2-n12 | Operator | The two ways to thread belong to different message kinds, and the typed kind is only an unbuilt draft. |
| g2-n13 | Operator | The full list of readers of approved text is already required before release, so it is work to do, not a question. |
| g2-n14 | Operator | These are technical checks the text already lists as unverified, for the builder to settle. |
| g2-n15 | Operator | This is a builder's test of each sandbox, already listed as unverified. |
| g2-n16 | Operator | These are facts about git versions for the builder to look up, already listed as unverified. |
| g2-n17 | Operator | The text deliberately leaves a stronger Linux sandbox as future work and says it is not designed there. |
| g3-n01 | Operator | These are measurements nobody has taken, not choices; the present values stay until a run shows a problem, and the code reads diff batches one after another. |
| g3-n02 | Operator | These are build questions that a test settles, and the slice they were blocking is recorded as built. |
| g3-n03 | Operator | The repository copy is only a fallback: its server then does not start, while `delphi connect agy` writes the program's full path; the message the operator sees was not run. |
| g3-n04 | Operator | The hash only spots a repeated prompt, sits in a private local file, and anyone who can read it could probably read the host's own session log. |
| g3-n05 | Operator | This is an implementation detail for the builder of a slice that is not built. |
| g3-n06 | Operator | The full version of a role's instructions is sent only when asked for, and the limits were meant for the short one. |
| g3-n07 | Operator | Both belong to a scorecard spec that is still a draft, so they can wait until it is taken up. |
| g3-n08 | Operator | Council seats no longer have the tool that raised such a card. |
| g3-n09 | Operator | It is an unexplained one-off with a count in place to catch the next case; there is nothing to choose until it recurs. |
| g3-n10 | Operator | That setting limits the separate bridge credentials, not Copilot seats, as far as its description in the code shows. |
| g4-n01 | Operator | The later model classes and ranking by results already replace a single ability score for choosing models, so this old open idea needs no answer now. |
| g4-n02 | Operator | The Atlassian connector is not built, and these are facts about the vendor to look up when someone builds it. |
| g4-n03 | Operator | This is a check on an installed hook that an existing acceptance test covers, not a rule to decide. |
| g4-n04 | Operator | These are unmeasured facts about outside providers, and the text already says how to act until they are known. |
| g4-n05 | Operator | Start-at-login is not built, and its own plan runs these checks before building. |
| g5-n01 | Operator | These are facts for the builder to look up while building the 'needs a spec' message; none changes a rule. |
| g5-n02 | Operator | The text already says the author's family is only declared and proves nothing; no rule changes. |
| g5-n03 | Operator | This is a build-time lookup of which message carries the model name; until it is known, an unreported model already earns no credit. |
| g5-n04 | Operator | The refusal does not block the work: asking with read tools off accepts uncommitted files, and the operator chose this split in December. |
| g5-n05 | Operator | The review still runs and says that the tests did not; the operator can run the same commands in their own tool, and the sandbox guards against code from others with nobody watching. |
| g5-n06 | Operator | The operator chose on 2026-12-18 to keep one set of review rules, for the home project only; the text already says that reads in other projects stay advisory. |
| g5-n07 | Operator | A fixed reserve for each tool's output was already chosen and built on 2026-12-19; calls that Delphi cannot see are a stated limit for the builder to measure. |
| g5-n08 | Operator | The text already calls the review marker a visible record and not proof, and tying it to a review receipt is already the agreed next step. |
| g5-n09 | Operator | The text already says that a quote is only the agent's report; it guards merges as a record, and no change is proposed beyond keeping it. |
| g5-n10 | Operator | The rule is already described as an extra safeguard and not as the control, which is all the item asks for. |
| g5-n11 | Operator | The refusal prints the one command that does the same job, so nothing is blocked, and it keeps the tool away from pull requests that change merge controls. |
| g5-n12 | Operator | It touches only unattended seats, where a limit is reasonable, and does not affect the operator's own sessions. |
| g6-n01 | Operator | The rule guards a real boundary: a host that read hostile text could steer Delphi to an address carrying your data, and the host can still read the page itself and hand it over. |
| g6-n02 | Operator | You chose to deny all fetches in this rare case on 2026-12-18, with the argument against it in front of you, and the message says how to repair the list. |
| g6-n03 | Operator | It carries out your own rejection of a website, asks nothing, and already states what it does not cover. |
| g6-n04 | Operator | This tool list is your own choice; it shapes the scout's role and does not claim to be protection. |
| g6-n05 | Operator | The card guards what leaves the machine, since an address written by a model can carry private text, and an attended host session can already use its own fetch tool. |
| g6-n06 | Operator | The limit controls which files Delphi opens for a caller that has only Delphi's tools, which is a real boundary; it does not claim to limit the host. |
| g6-n07 | Operator | The direct actions are built and available when the app holds the grant to request work; the clipboard is only the fallback without that grant. |
| g6-n08 | Operator | It stops Delphi's own agents from widening what they may read, which is a kept boundary, and the rules already say a host can read files directly. |
| g7-n01 | Operator | The daemon's update code sets this itself; it never reaches you. |
| g7-n02 | Operator | These are test questions about moving to the new key store, which is not built; if you choose the plain confirmation above most fall away, otherwise the builder answers them in tests. |
| g7-n03 | Operator | A builder's compatibility test for the update output, with no effect on what you do. |
| g7-n04 | Operator | Passage and typed pins were moved to a later slice with its own review; the daemon refuses them until then. |
| g7-n05 | Operator | You decided on 2026-12-11 that the app has no timers. |
| g7-n06 | Operator | A technical check of one line of the window's security policy, which also has other protections; the builder can test it. |
| g7-n07 | Operator | It is defined as four hours; crossing midnight does no harm. |
| g7-n08 | Operator | The check only guards against accidents on trust-raising acts, the text says so, and no change is proposed. |
| g7-n09 | Operator | These concern the frozen console; the second key press protects an approval mode, and the refused paths come from model text. |
| g7-n10 | Operator | This applies only to the frozen console's reader; the app opens such links, and the chapter already follows the later rule. |
| g7-n11 | Operator | The daemon's own code and tests hold the current list of reads; the old count was for its day. |
| g7-n12 | Operator | Row 49 of the checklist is open and already records this as a check to make before the console goes. |
| g7-n13 | Operator | Chat already compares against the current budget; which call it uses is a builder's detail. |
| g7-n14 | Operator | The title row says 'not checked' for such a workspace; the badge holds only numbers by design. |
| g7-n15 | Operator | The rules already order the sends and run each turn as its own task; the history detail is the builder's. |
| g7-n16 | Operator | Cancelling one mission's tasks is available to the app but no screen needs it yet; nothing is broken. |
| g7-n17 | Operator | These are details of closing missions, which is not built; the builder settles them within the rules above. |
| g7-n18 | Operator | No release ships a Linux app. |
| g7-n19 | Operator | An app change can still fail before its commit point and roll back, so the reply stays possible; the later text governs only what happens after that point. |
| g7-n20 | Operator | You decided on 2026-12-15 'not now' for editing plain settings without the ratify permission, which is given once. |
| g7-n21 | Operator | The block protects secrets in a diff from an old daemon, and updating the daemon clears it; the item itself proposes no change. |
| g7-n22 | Operator | Editing by connector name is not built; the plan has you pick a connector from a list, and the names need the private permission. |
| g7-n23 | Operator | Reference and naming questions for the builder of settings editing; the unbuilt inventory answers them and none changes a rule. |
| g7-n24 | Operator | Internal commit bookkeeping; the app is told 'may or may not be in effect', and the daemon settles it by itself. |
| g8-n01 | Operator | The librarian is a reserved name for a role that is not built, so it needs no lessons file, and the amendment already says so. |
| g8-n02 | Operator | The text already chooses exact matching and says the candidates list will show whether that is enough; there is nothing to decide until that list is built. |
| g8-n03 | Operator | The text deliberately leaves showing images to a model for a later spec, and nothing in this chapter depends on it. |
