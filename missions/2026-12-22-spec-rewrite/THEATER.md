---
id: rewrite-theater
title: "Possible theater found while rewriting the specs"
author: orchestrator
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Possible theater

A refusal, card or confirmation on work the operator directs that guards no kept boundary, or a check that cannot stop what it claims to stop. The writers removed nothing. Each is a candidate for the operator to judge, not a finding.

84 in all.

## Security posture and authority invariants

### T-1. The daemon drops every PreToolUse and PermissionRequest hook the operator ratified in the Claude harness settings.

Rule: POST-85

- **Why it may be theater:** The operator's own Claude Code runs such hooks without asking, and the block also drops hooks that only deny.
- **Boundary considered:** Delphi's own approvals, and unattended work: an allow-capable hook could answer in place of Delphi's cards. That boundary is kept, so the block has a basis; only its breadth is in question.
- **Proposed:** Keep, unless the operator wants deny-only native hooks. The [[hooks.deny]] replacement does not cover the harness paths (POST-84), so today there is no substitute guard for a native tool call.
- **Sources:** 018/6#2, 018/1.1#4, 018/4#6

### T-2. inside_an_agent_seat() refuses an act when an environment variable marks the process as a seat.

Rule: POST-94

- **Why it may be theater:** A seat with a shell can clear the variable, so it cannot stop such a process.
- **Boundary considered:** Delphi's approvals and ratification: the real boundary is the RPC scope check and the bridge's tool list. The sources already class this check as a confirmation.
- **Proposed:** Keep as a confirmation against mistakes, and make sure no message or spec calls it a boundary.
- **Sources:** 093/9#6, 137/1.1#5

### T-3. DYLD_* and LD_* are refused in the ratified [daemon] env_pass.

Rule: POST-41

- **Why it may be theater:** An operator who needs a library path for a tool can set it freely in their own shell or host.
- **Boundary considered:** Unattended work and loading code into the daemon that holds credentials. The DELPHI_* reserved names clearly guard Delphi's own authorization marker and bridge; the sources give no separate reason for the loader names.
- **Proposed:** Keep the DELPHI_* names. Ask the operator whether loader variables could be allowed per harness when ratified, or record the reason for refusing them.
- **Sources:** 137/4.1#5

## Approval tiers, cards and answers

### T-4. The terminal 'yes' is refused while any process Delphi launched outside the sandbox is alive, the operator's own `!` command included.

Rule: CARD-35

- **Why it may be theater:** The sandbox is off by default and subscription CLIs run outside it. As written, a card raised by a live CLI seat can never be allowed at the terminal, because the asking process is itself alive. The sources also accept that a same-user process can rewrite the record, and that the client reports its own evidence. It mostly refuses honest answers.
- **Boundary considered:** Delphi's own approvals: it stops a tracked, live, unsandboxed child from answering a card as the console. The session secret and the ancestry check already address that child.
- **Proposed:** Remove the live-launch refusal and keep the secret and ancestry checks. CARD-36 and CARD-37 then go too. At the least, do not count the operator's `!` lines.
- **Sources:** 058/28.2#2, 058/28.2#3, 058/28.2#4, 058/27.2#3

### T-5. No allow is accepted in tmux, screen or ssh, or with `script`, `expect` or `sshd` among the parents.

Rule: CARD-28

- **Why it may be theater:** The client reports this about itself, so a forger can report no relay. An honest operator who works in tmux or over ssh is refused their own approval.
- **Boundary considered:** Input that is not the operator's. The check cannot stop a process that already has the operator's reach, which CARD-40 accepts.
- **Proposed:** Accept `y` there for ordinary cards. Keep the refusal for piped stdin.
- **Sources:** 058/27.3#4, 058/27.3#26, 058/27.3#36, 146/19.1#13

### T-6. A card for every unsandboxed test or build command, which no permission mode turns off.

Rule: CARD-4

- **Why it may be theater:** The operator directs the work, the sandbox is off by default, and a host tool lets the operator choose a mode that allows commands without asking.
- **Boundary considered:** Unattended work, which can keep the card; attended work crosses no kept boundary.
- **Proposed:** Let `mission-auto` cover these commands in attended work.
- **Sources:** 008/4#5, 008/4#21

### T-7. The deferred card code, with its challenge, strikes, held chat and privacy rules.

Rule: CARD-72

- **Why it may be theater:** The sources say it adds friction without moving the boundary, and that a client can claim the evidence that unlocks it.
- **Boundary considered:** Delphi's own approvals; the sandbox and the session secret hold that boundary.
- **Proposed:** Withdraw it, delete CARD-73 to CARD-78, and keep one sentence saying why it was rejected.
- **Sources:** 058/27.1#2, 058/27.1#6, 058/27.3#29

### T-8. An `allow` rule naming a wrapper or interpreter never matches, even when the operator wrote and ratified it.

Rule: CARD-13

- **Why it may be theater:** The operator ratified the rule, and a host tool honours such a rule.
- **Boundary considered:** Ratification is already satisfied. A broad wrapper rule does allow anything, which is worth a warning.
- **Proposed:** Warn at `/ratify`, then honour the rule when it names an exact command.
- **Sources:** 008/4#17

### T-9. A relay token is given only to a peer with a controlling terminal.

Rule: CARD-49

- **Why it may be theater:** A script running as the same user can open its own pseudo-terminal, so this does not stop what it claims to stop. It also blocks an operator who wants to run the relay as a service.
- **Boundary considered:** Input that is not the operator's; the ratified `[relay]` block, card codes and step-up hold that.
- **Proposed:** Keep the narrow scope and method list, and drop the terminal requirement.
- **Sources:** 014/2#3

## Headless runs, timers and pre-authorized tests

### T-10. A rewind the operator orders is blocked after a side effect and needs a Red approval to override

Rule: UNAT-52

- **Why it may be theater:** The operator typed the command, a host tool would let them reset their own worktree, and the approval prevents no effect, since the effects have already happened
- **Boundary considered:** None of the kept boundaries. The value is information: some effects stay in place
- **Proposed:** Do the rewind and print the list of effects that stay in place, instead of blocking
- **Sources:** 008/3#6, 008/5#4

### T-11. A run without a terminal is refused when a daemon is already running

Rule: UNAT-5

- **Why it may be theater:** It claims to stop a same-user script taking over the session, but the refusal itself says to run `delphi daemon stop`, which a script may also be able to do before starting its own daemon
- **Boundary considered:** Delphi's own approvals (who holds console scope) and unattended work
- **Proposed:** Keep the token rule. Consider the runner token of UNAT-6, so that an operator's own script can share the daemon
- **Sources:** 016/2#2, 016/2#4, 016/2#6

### T-12. A second authenticator code at launch, after one at `authorize`

Rule: UNAT-89

- **Why it may be theater:** The sources say a same-user agent with a shell can compute valid codes from the login keychain, so it cannot stop the process it is mainly aimed at
- **Boundary considered:** Delphi's own approvals, and unattended work. It does stop a launcher that lacks the code, which was demonstrated against a detached child
- **Proposed:** Keep it, always with the limit stated beside it, and prioritise the user-presence keychain item
- **Sources:** 092/3#6, 092/10#2

### T-13. Ancestry, terminal, environment and init-parent checks on the launcher

Rule: UNAT-91

- **Why it may be theater:** A detached child with its own pseudo-terminal and a scrubbed environment passes all of them, by the sources' own account
- **Boundary considered:** Unattended work, and an agent starting its own authorized run
- **Proposed:** Keep them only as cheap hygiene behind the code, and build no more of them
- **Sources:** 092/3#6, 092/6#14, 092/6#15

## Taint, provenance and launching a turn

### T-14. The Linux reader isolation: sealed memfd, one supervised exec, seccomp filter, control child, non-dumpable daemon; claude is ineligible for below-threshold text when any part fails

Rule: TAINT-92 to TAINT-100

- **Why it may be theater:** The reader's lack of tools (TAINT-87, TAINT-101) is what protects against hostile text. These rules defend the reader's memory and pipes against another process of the same user, and the code's own note on 058 §28 says such a process outside the sandbox can rewrite any file of the home. The gate also withholds a capability the operator's own host tool would give.
- **Boundary considered:** taint and promotion of trust; what leaves the machine
- **Proposed:** Ask the operator whether the posture of parity with the host agent covers this. If yes, keep the command line, the init validation, the clean environment and the network limit, and drop the same-user process defence.
- **Sources:** 058/24.14#91, 058/24.14#94, 058/24.14#115, 058/24.14#143, 058/24.14#148

### T-15. No terminal answer when a multiplexer or relay is detected; the operator must use the app

Rule: TAINT-108

- **Why it may be theater:** It stops an honest operator who works in tmux, while the detection (TMUX, STY, parent process) can be avoided by the process it is aimed at. 058/24.16#14 itself accepts that an undetected process controlling the terminal can answer.
- **Boundary considered:** Delphi's own approvals; input that is not the operator's
- **Proposed:** The boundary is a kept one, so it stays unless the operator decides. Put the question plainly: accept the same residual risk inside tmux, or keep the one click in the app.
- **Sources:** 058/24.14#291, 058/24.14#296, 058/24.14#335, 058/24.16#13, 058/24.16#14

### T-16. The config.id launch pin and executable hash for exact-name connector bindings; a mismatch refuses the launch

Rule: TAINT-76

- **Why it may be theater:** By its own text the pin does not authenticate the account, prove routing or detect a later rebind. It detects drift at one moment. Each new Claude release also needs a new table row before its connectors work in exact-name mode.
- **Boundary considered:** what leaves the machine; the spread of credentials
- **Proposed:** Keep the binding by tool name and the per-call policy. Ask whether the pin and the per-release table are worth withheld connectors after every CLI update.
- **Sources:** 058/24.17#4, 058/24.17#5, 058/24.17#6

## Private, internal and confidential

### T-17. A card for every web query or fetch by a task that read a private entry, or whose parent did

Rule: LABEL-116

- **Why it may be theater:** The operator directed the research, the host's own web search runs with no such card, and the later rulings call web search safe. It cannot stop what it claims to stop when the host searches with its own tools. The source itself says it stops public searches started by a marked task.
- **Boundary considered:** What leaves the machine. The guard acts on the task, not on the query, so it cannot tell whether anything private leaves; the query cleaning and the identifier guard do act on the text.
- **Proposed:** Replace it with the logged notice (`planned_under_mark`, `planned_with`). Keep the hold for connector writes, relay and mail.
- **Sources:** 103/7.1#5, 103/7.1#9, 119/15#3, 141/1#4, 141/2.5#3

### T-18. Outright refusal, with no override, of export to a file, print, copy to the clipboard or a document write for a page with a private, confidential or library-private mark

Rule: LABEL-68

- **Why it may be theater:** The operator asks for it and can open the same page and copy it with any other tool; a host can write the same file unasked. One private item makes the whole page unexportable, and the source's own premortem rates this as likely to end trust in labels.
- **Boundary considered:** What leaves the machine. A local file, a print or a clipboard copy does not leave by itself. Bundles, Xenia, remote serve and pushes do, and keep their refusals.
- **Proposed:** For local sinks, send labelled when the operator asks directly. Keep refusal for sinks that really transmit.
- **Sources:** 141/2.4#4, 141/2.4#7, 141/2.4#8, 141/8#7, 141/8#8, 141/6.1#4

### T-19. Confirmation, at a terminal or in the app only, before an internal page is written to a local file, printed or copied

Rule: LABEL-70

- **Why it may be theater:** The operator already asked for the export. From a host session with no terminal the same request is refused, although the host could write the file itself.
- **Boundary considered:** What leaves the machine; a file on disk has not left. For a publish or a push the confirmation guards the boundary.
- **Proposed:** For local files, prints and copies, write the visible line and do not ask. Keep the confirmation for publishing.
- **Sources:** 141/2.4#17, 141/2.4#4, 141/2.4#8

### T-20. `delphi handling set` and `clear` refused outside a terminal, even when the operator tells the host agent to do it

Rule: LABEL-17

- **Why it may be theater:** Adding `personal` or `confidential` only restricts, and an agent may already add them. Refusing the operator's own words in a host session sends them to a terminal for nothing.
- **Boundary considered:** Records later trusted: an operator-set `internal` gives research weight, and clearing lowers a label a sink reads. That part does guard a boundary.
- **Proposed:** Allow `set` of `personal` and `confidential` from a host on the operator's words. Record operator weight and clears with the operator's quoted turn instead of a terminal check.
- **Sources:** 121/17#6, 121/3#15

### T-21. Placeholder and ask before private material appears in a document or deck

Rule: LABEL-58

- **Why it may be theater:** The document stays local, and a host can write it with its own tools, as the source itself says. When the operator asked for the material to be used, the ask repeats their instruction.
- **Boundary considered:** What leaves the machine: a document is often meant to be shared, and the operator asked for this rule in their own words, so it may be a wanted courtesy and not a gate.
- **Proposed:** Keep it for material the operator did not mention. Skip it when the operator's request already names the item.
- **Sources:** 121/5#5, 121/5#6, 121/5#10

## How the architect, strategist and other roles work

### T-22. A hold on revising a design area until the premise check is recorded

Rule: METHOD-38

- **Why it may be theater:** No exception is written for an operator who directs the revision. In the host, any session could edit the text without asking. The hold is prompt text, so it also cannot stop what it holds.
- **Boundary considered:** Spec status and approval. The hold does not guard these: the review and approval gates stay whatever it does.
- **Proposed:** Keep it as a working method, and add that the operator's word lifts it.
- **Sources:** 124/20.1#11

### T-23. The read count restarts only on the operator's explicit decision

Rule: METHOD-47

- **Why it may be theater:** The counts are advice and block nothing (124/21.4#2), so the operator is asked for a decision that changes only when an advisory rethink fires.
- **Boundary considered:** Delphi's own approvals and spec status. The count feeds neither.
- **Proposed:** Let the architect restart the count with a stated reason and tell the operator, or keep it as is, since it asks nothing in ordinary work. Low priority.
- **Sources:** 124/21.1#11, 124/21.4#2

### T-24. The missing 'Options considered' section becomes a lint error

Rule: METHOD-30

- **Why it may be theater:** It refuses a spec the operator has already approved and merged. This happened: spec 158 was merged without the section, main failed, and an erratum had to be written and approved to add a record that changed nothing. The check sees a heading, not whether options were considered.
- **Boundary considered:** Spec status and ratification. The operator's approval is the control; a heading is not.
- **Proposed:** Keep it a warning for good, like the premise-check warning.
- **Sources:** 124/7#4, 158/8#2

### T-25. An edit by the strategist outside its three paths is refused

Rule: METHOD-24

- **Why it may be theater:** When the operator directs this role to write somewhere else, the host's own tool would allow it.
- **Boundary considered:** Unattended seats and ratified files. The refusal is justified for a daemon seat working alone and for ratified files and specs, not for an attended host session on an ordinary mission file.
- **Proposed:** Settle this with the chapter on what a role's worker may read and write. The same question applies to METHOD-84.
- **Sources:** 124/16.2#3, 124/16#4

### T-26. A custom, team or bundle role may not use a retired role ID

Rule: METHOD-90

- **Why it may be theater:** An operator who names their own role 'integrator' is told it is a conflict, though only confusion is prevented.
- **Boundary considered:** Records later trusted or reloaded (the ratified lock). The provenance check in METHOD-91 already tells a custom role from the retired one.
- **Proposed:** Keep doctor's report as information, and do not refuse the role.
- **Sources:** 158/3.3#2

## The plugin, the launch path and delphi connect

### T-27. The operator must type or paste CONNECT/UPDATE <host> <plan-hash> before Delphi runs the host's own install or update command.

Rule: PLUG-55

- **Why it may be theater:** The operator has already typed `delphi connect <host>`. The host's own `claude plugin install` or `update` runs the same commands with no question. The text itself says the phrase does not stop an agent with the operator's reach.
- **Boundary considered:** Records later trusted or loaded (skill text that steers the host); input that is not the operator's. The structural refusal from MCP and the daemon (PLUG-52, PLUG-53) guards those without the phrase.
- **Proposed:** Show the plan and take [Y/n] for the default source. Keep the plan-bound phrase for a source other than the default, if at all.
- **Sources:** 074/3#7, 074/3#21, 074/10.2#4

### T-28. After the operator answers yes to `update the Delphi plugin in <host> now?`, a plan with a typed phrase follows.

Rule: PLUG-102

- **Why it may be theater:** Two confirmations for one update that the operator directed, at the same terminal, seconds apart.
- **Boundary considered:** None beyond PLUG-55.
- **Proposed:** Print the plan first and let the one yes be the consent.
- **Sources:** 074/12.4#3

### T-29. connect and --update are refused inside any agent session and without a terminal, even when the operator asked that session to do it.

Rule: PLUG-52

- **Why it may be theater:** The operator's host can run `claude plugin update delphi@delphi` in the same session. The refusal sends the work around Delphi's plan and audit instead of stopping it.
- **Boundary considered:** Unattended work and input that is not the operator's. These are real for the daemon and MCP paths, weaker for a host session that the operator is driving.
- **Proposed:** Keep the refusal for the daemon, MCP and headless runs. Consider allowing --update from an attended host session, under that host's own permission prompt.
- **Sources:** 074/3#6, 074/14#108

### T-30. connect refuses to run a host CLI that sits under a group-writable folder.

Rule: PLUG-62

- **Why it may be theater:** The operator runs that same program every day, and the refusal prints the commands to run by hand, which execute the same file. It protects nothing after that. PLUG-63 exists only to make a common case of it bearable.
- **Boundary considered:** Another user of a shared machine who replaces the program. That user is already served whenever the operator starts the host.
- **Proposed:** Turn the refusal into the caution already used for the launch path (PLUG-30), for every group-writable component. Keep the refusal for world-writable or foreign-owned ones if wanted.
- **Sources:** 074/3#10, 074/13.2#7, 074/13.2#9

### T-31. A host CLI outside five fixed directories is refused, and the operator's PATH is never used.

Rule: PLUG-61

- **Why it may be theater:** An npm, nvm, mise or custom install is refused although it is the program the operator uses. The manual commands then run it from PATH anyway.
- **Boundary considered:** A planted program on PATH. The plan already shows the resolved path and digest before anything runs.
- **Proposed:** Fall back to PATH, show the resolved path in the plan, and apply the same path rule.
- **Sources:** 074/3#10

## What differs by host

### T-32. delphi connect copilot --remove refuses on any difference in the installed plugin.

Rule: HOST-39

- **Why it may be theater:** An ordinary plugin update changes the digest, so an honest operator who asks for removal is refused; copilot plugin uninstall does it without asking.
- **Boundary considered:** None of the kept boundaries: it is removal of Delphi's own plugin on the operator's machine.
- **Proposed:** Show the difference and remove on the operator's command.
- **Sources:** 074/9#4, 074/9#6

### T-33. connect refuses on a leftover folder, a disabled entry or any delphi marketplace.

Rule: HOST-40

- **Why it may be theater:** It blocks an install the operator directs and that Copilot's own command would do.
- **Boundary considered:** Records later trusted: the install record. Naming the leftover in the record would protect that as well.
- **Proposed:** Report the state and offer to continue or clean up.
- **Sources:** 074/9#6

### T-34. Writing the marked block needs a terminal and a typed yes, with no override.

Rule: HOST-26

- **Why it may be theater:** A host agent can edit the same file on the operator's word, so the terminal check does not protect it.
- **Boundary considered:** Records later reloaded: the file is loaded into every session, so this one may be worth keeping.
- **Proposed:** Operator to decide; if parity applies, accept the operator's word in chat after showing the block.
- **Sources:** 110/3#4, 110/9#5

### T-35. Removing the duplicate global server needs a terminal and a typed yes.

Rule: HOST-108

- **Why it may be theater:** It is one reversible host command that a host agent could run when told to.
- **Boundary considered:** None: no credential, approval or trust record is involved.
- **Proposed:** Keep showing the conflict; let the operator's command or word be enough.
- **Sources:** 147/2.6#10, 147/3#11

### T-36. A second [Y/n] question at a terminal after the operator typed delphi connect agy --statusline.

Rule: HOST-116

- **Why it may be theater:** The command already states the wish, it touches one display key, and --remove undoes it.
- **Boundary considered:** None. The refusal to overwrite a custom status line (HOST-117) protects the operator's own data and is hygiene.
- **Proposed:** Print the change and apply it.
- **Sources:** 147/2.7#7

### T-37. search_web is left off the assistant to prevent private text leaving in a web query.

Rule: HOST-86

- **Why it may be theater:** The same agent has call_mcp_tool across every inherited MCP server, so any search or messaging server there gives the same way out.
- **Boundary considered:** What leaves the machine: a real boundary, but this setting does not hold it.
- **Proposed:** Keep the setting, and describe it as reducing the risk and not as preventing it.
- **Sources:** 147/2.4#15, 147/2.4#17, 147/3#8

### T-38. At most six model calls per live-check script.

Rule: HOST-124

- **Why it may be theater:** It caps a check the operator starts.
- **Boundary considered:** Tokens of other families: this probably justifies a default.
- **Proposed:** Keep six as a default that the operator can raise.
- **Sources:** 110/5#3

## Quota meters and session spend

### T-39. At most 2 new dispatches while the balance is unknown, with atomically reserved slots

Rule: QUOTA-92

- **Why it may be theater:** It holds back work the operator directs, although the operator has already chosen to continue below 90 percent. The source says the bound is the builder's wording of red-team bounds, not the operator's. The orchestrator works in the host, which can start a worker without taking a slot, and the tool gates nothing, so the cap cannot stop what it counts.
- **Boundary considered:** Unattended work: it could matter in a headless run. In an attended session no kept boundary is involved.
- **Proposed:** Drop the cap for attended sessions and keep the 90 percent line and the recheck. If a cap is wanted for headless runs, state it in the chapter on unattended work.
- **Sources:** 149/10.5#19, 149/10.10#21, 149/10.9#25

### T-40. The private-read mark refuses the operator's own delphi spend --session command

Rule: QUOTA-73

- **Why it may be theater:** The operator names one session of their own at a terminal and asks for token counts and model names. The answer holds no text and stays on the machine. The operator could read the same store with sqlite3.
- **Boundary considered:** Private text leaving the machine or reaching a model: not involved in a terminal command that prints counts.
- **Proposed:** Keep the refusal for the MCP tool, whose answer reaches a model. Drop it for the operator-run command.
- **Sources:** 149/10.4#5, 149/10.4#6, 149/10.6#6

### T-41. Session binding by process identity, lock file and store check before session_spend answers

Rule: QUOTA-71

- **Why it may be theater:** The text says itself that a same-user process in the host tree can forge it. The host's own shell can read the same store directly without asking. What is protected is counts and model names of the operator's own sessions. The binding also serves correctness, by picking the right session, and that part is worth keeping.
- **Boundary considered:** Private data (metadata only, and marked sessions are checked separately); input that is not the operator's (the id cannot come from the model).
- **Proposed:** Keep the lock lookup as the way to find the right session. Consider letting the host name its own session id, labelled as declared, when the lookup fails, instead of refusing.
- **Sources:** 149/10.4#2, 149/10.4#3, 149/10.4.1#5, 149/10.4.1#10

## The turn loop, context and single-turn calls

### T-42. A random word typed at a terminal before an operator's own command may pass the rolling window or the daily cap; a dialog in the app.

Rule: TURN-141

- **Why it may be theater:** The operator directs the work and it spends their own subscription; their host tool would run the same calls with no word. It also cannot stop what it claims to stop: a host agent's shell can open a pseudo-terminal, read the word and type it.
- **Boundary considered:** Unattended work and the spread of spend started by an agent. Idle work is already held by its own share, the pause and the caps, none of which needs this word.
- **Proposed:** Print the expected spend and proceed on an explicit flag or an ordinary yes. Keep the caps for idle jobs. This was the operator's decision, so ask before changing it.
- **Sources:** 143/2.8#11, 143/5#20, 143/7#6

### T-43. The daily cap and the absolute ceiling, applied to work the operator starts.

Rule: TURN-133

- **Why it may be theater:** Nothing passes the ceiling, not even the operator's confirmed command. The numbers are admitted guesses, and the provider enforces the real quota. The operator can only pass it by ratifying a larger ceiling_factor.
- **Boundary considered:** Unattended work: valid for idle jobs. Other families' tokens: does not apply to the operator's own subscription.
- **Proposed:** Hold idle jobs to the limits; for operator-started jobs show use and warn.
- **Sources:** 143/2.3#10, 143/2.3#13, 143/8#10

### T-44. A span is ended and escalated after one unanswered nudge: 6 more calls of the same tool, or 8 writes to one file.

Rule: TURN-72

- **Why it may be theater:** In attended work this stops honest work the operator directed, such as many reads or shell runs in a row. The operator's host tool sets no such stop.
- **Boundary considered:** Unattended work: a stuck span with no operator watching should stop.
- **Proposed:** Keep the hard stop for headless runs. In attended work keep the nudge and the alert to the operator, and let the span go on.
- **Sources:** 045/3#3, 045/8#3

### T-45. delphi bridge setup is refused inside an agent seat.

Rule: TURN-117

- **Why it may be theater:** The check is the presence of two variables, which a host agent's own shell does not have, so it does not stop a host agent from running the command.
- **Boundary considered:** The spread of credentials: kept. The hidden prompt for the token does the real work.
- **Proposed:** Keep the refusal as hygiene and do not describe it as proof of the operator.
- **Sources:** 143/2.9#2, 143/7#6

## The Council

### T-46. A Council asked for below a seat's default tier is refused, for the console and for a host.

Rule: COUN-4

- **Why it may be theater:** The operator may want a cheap quick Council, and a host tool would run one without asking. The refusal protects ruling quality, not a boundary.
- **Boundary considered:** Records later trusted or reloaded: records are untrusted L3 anyway, and the card can state the tier.
- **Proposed:** Allow a lower tier when the operator asks, and label it on the card as a homogeneous Council is labelled.
- **Sources:** 003/4.2#4, 123/6#4

### T-47. After a same-family Panel, a choice the host relays does not resolve the decision; the operator must confirm it again.

Rule: COUN-64

- **Why it may be theater:** The operator has already chosen. The effect is only a record entry, and the same relay resolves the decision after a daemon Council, so the step does not test whether the choice is genuine; it tests which models sat.
- **Boundary considered:** Input that is not the operator's, and Delphi's own approvals. Neither differs between the two cases.
- **Proposed:** Resolve both with by: host-relayed and keep the same-family label. The operator chose this split on 2026-11-17, so ask before changing it.
- **Sources:** 123/15#6, 123/15#7

### T-48. A default 400,000-token ceiling stops a Council the operator raised, after the tokens are spent, with nothing decided.

Rule: COUN-55

- **Why it may be theater:** Host tools do not stop such work, and stopping before the synthesis throws away what was paid for.
- **Boundary considered:** Unattended work and other families' tokens and seats: it does guard these when no operator is present or a foreign family sits.
- **Proposed:** Keep it for unattended Councils. For an attended one, report at the ceiling and let the operator continue. 0 already turns it off.
- **Sources:** 123/4#2, 123/15#11

### T-49. A second ceiling in dollars, 20.0 by default.

Rule: COUN-56

- **Why it may be theater:** It duplicates the token ceiling and contradicts the standing rule on units.
- **Boundary considered:** Unattended work, already covered by the token ceiling.
- **Proposed:** Remove the default, or remove the key.
- **Sources:** 123/4#3, 123/16#6

## The spec gate and the current set

### T-50. An approved spec is demanded for software in an outside project during a host session (the text in force today).

Rule: GATE-1

- **Why it may be theater:** It is advice only. Nothing enforces it, and it makes an agent refuse or detour where the host's own tool would not.
- **Boundary considered:** Spec status and ratification: not touched, because outside work needs no Delphi approval record. Delphi's own repository stays gated by CI, the trailer and the merge flow.
- **Proposed:** Put the already approved opt-in into force (GATE-14 to GATE-34).
- **Sources:** 070/2#3, 070/10#7, 070/10#11

### T-51. A builder run that Delphi dispatches on software is refused with no spec.

Rule: GATE-3

- **Why it may be theater:** The daemon guard is not built, so the check cannot stop what it claims to stop. For an outside project, it would also hold back work the operator directs.
- **Boundary considered:** Unattended work and spec status: both may apply to dispatched builds in Delphi's own repository. Neither clearly applies to an attended build the operator directs in an outside project.
- **Proposed:** The operator decides whether to build the guard for Delphi's repository and unattended builds, and whether an attended, operator-directed outside build should need a spec. Until then do not call it enforced.
- **Sources:** 070/6#8, 070/10#10, 070/10#41, 070/10#54

### T-52. The identity walk, registry field, lock-state table and 11 checks that decide whether an advice sentence appears.

Rule: GATE-17

- **Why it may be theater:** The sources say the strings are advice and that Delphi's repository is enforced elsewhere. The machinery guards wording, not an action, and has an accepted gap.
- **Boundary considered:** Delphi's own spec gate: held by CI, the merge flow and the trailer, none of which reads this.
- **Proposed:** Consider a simpler form: show the rule in Delphi's repository (root commit match) and in ratified opt-ins, and otherwise show the ungated sentence, which already says that Delphi's repository keeps its rule.
- **Sources:** 070/10#14, 070/10#19, 070/10#24, 070/10#25

## Writing and approving a spec

### T-53. Draft: the operator's words must contain a fixed clause with 16-character hex digests, in a sentence with no negation word, for a ruling, a Panel or a waiver

Rule: APPR-76

- **Why it may be theater:** It makes the operator recite a machine string to approve. An agent able to write invented words can also write the printed clause, so it adds friction for the honest operator and does not stop the actor it is aimed at; the source keeps that residual gap.
- **Boundary considered:** Spec status and ratification
- **Proposed:** Keep the digests as fields the session fills and the verifier compares. Keep said as the operator's free words. Check negation when writing the entry, not with a word list.
- **Sources:** 153/13.2#14, 153/13.2#18, 153/13.2#19, 153/13.2#35, 153/13.6#5

### T-54. A Panel the operator approved still fails unless why_unavailable names a listed reason

Rule: APPR-58

- **Why it may be theater:** If the operator prefers a Panel while a foreign family is available, the check refuses the operator's own choice, although the operator may waive all review with no reason. The stricter path is thus applied to the choice that keeps more evidence.
- **Boundary considered:** Spec status; other families' tokens
- **Proposed:** Record why_unavailable when there is one, and let the operator's words carry the Panel without it.
- **Sources:** 153/3.4#3, 153/1#8, 153/1#9

### T-55. Adding a model to the family table needs the operator at a terminal

Rule: APPR-69

- **Why it may be theater:** Every new model family or id stops routine upkeep, and new served ids are unknown, so reads do not count until then. The source accepts this price.
- **Boundary considered:** Spec status: a wrong mapping could make a same-family read count
- **Proposed:** Keep the verifier's source gated. Consider letting additions to the table merge on the operator's words in chat, gating only changes to existing mappings.
- **Sources:** 153/3.6#6, 153/14#12

### T-56. author_family is declared by the session whose read is being judged

Rule: APPR-37

- **Why it may be theater:** A wrong declaration passes, so the comparison cannot stop a mislabelled author. The source says so and leans on asking_family, which is itself host-declared today.
- **Boundary considered:** Spec status
- **Proposed:** Keep it as hygiene and never describe it as proof.
- **Sources:** 153/2#3, 153/2#5, 153/7#3, 153/14#23

## Red-team reads and cross-family review

### T-57. Refusal (`uncommitted`) of a pointer to a file with uncommitted changes when the seat has read tools

Rule: READ-38

- **Why it may be theater:** The operator's host can show the same bytes to another model without asking, and a toolless ask accepts them. For a plain advisory question the refusal only forces a work-in-progress commit.
- **Boundary considered:** What leaves the machine (the secret list and redactor still apply) and records later trusted (only a required review needs committed text)
- **Proposed:** Keep it for reviews. For plain questions, send the filtered live bytes and record their hash.
- **Sources:** 135/21#18, 135/21#119

### T-58. With no OS sandbox, the operator's own configured review commands do not run

Rule: READ-70

- **Why it may be theater:** The host runs the same test command on the same branch without asking.
- **Boundary considered:** Unattended work and input that is not the operator's: the branch may hold code from others and nobody watches the run. This may justify it.
- **Proposed:** Keep it for commands the seat requests. Ask the operator whether their own configured commands may run unsandboxed on a branch of their own.
- **Sources:** 135/6.2#4

### T-59. At 40 accepted entries or 16 KiB, a risk the operator has accepted is not recorded and its finding keeps coming back

Rule: READ-100

- **Why it may be theater:** It overrides a decision the operator just made, to keep a file short.
- **Boundary considered:** Records later reloaded: the cap limits size, not trust
- **Proposed:** Record the entry and let lint warn over the cap.
- **Sources:** 124/22.2#12

### T-60. The approval check counts no record with a host-declared family, which today is every record

Rule: READ-62

- **Why it may be theater:** It cannot tell an honest read from a misdeclared one, so it blocks both and leaves the operator's waiver as the usual route. The cross-family requirement then has no code path that satisfies it.
- **Boundary considered:** Spec status, a kept boundary, so refusing is legitimate; the concern is that it always refuses
- **Proposed:** Do not build this check before the operator has a checked way to rule on a record, or before the family is derived from the connection.
- **Sources:** 153/12.2#26, 153/12.6#9

## Merging to main

### T-61. The red-team marker comment required for a slice-quote merge

Rule: MERGE-120

- **Why it may be theater:** The check cannot show that a read happened: the merging agent can post the marker itself with the same credential. The source says so.
- **Boundary considered:** Delphi's own merges, and review evidence
- **Proposed:** Keep it as a visible record, and make it a real check by binding it to a seat receipt for the diff hash as already agreed
- **Sources:** 094/22.4#7, 094/22.12#8

### T-62. The same words are refused for ever after a slice quote expires or reaches its cap

Rule: MERGE-123

- **Why it may be theater:** An operator who honestly says the same sentence again is refused until they change a word. The check does not stop a dishonest caller, who can alter the text because the quote is self-attested.
- **Boundary considered:** Merges, and replay of an old approval
- **Proposed:** Let a fresh operator turn open a new entry, for example keyed by a turn id or date the command records
- **Sources:** 094/22.5#7, 094/22.8#7

### T-63. --operator-said as an approval

Rule: MERGE-34

- **Why it may be theater:** The command cannot tell the operator's words from an agent's invention, so it cannot stop an agent merging on its own.
- **Boundary considered:** Delphi's own merges: a kept boundary, and the source states the limit openly
- **Proposed:** Keep it as a labelled record; do not add further quote parsing in the belief that it is a control
- **Sources:** 094/3.2#6, 094/5#3, 094/5#5

### T-64. The deny rule for gh pr merge

Rule: MERGE-3

- **Why it may be theater:** It stops one command spelling in one host; the same credential merges through gh api or another tool
- **Boundary considered:** Delphi's own merges
- **Proposed:** Keep it only as the described convention
- **Sources:** 094/3.8#2, 094/5#4

### T-65. refresh refuses a gate-changing pull request

Rule: MERGE-57

- **Why it may be theater:** Refresh only pushes a merge commit that is checked for widening, and never merges. The operator can do the same with gh pr update-branch, and the merge still needs the terminal and the whole diff.
- **Boundary considered:** Merges: the terminal approval guards them already
- **Proposed:** Consider allowing it when the operator runs it by hand, still refusing conflicts on gate paths
- **Sources:** 094/11.3#4, 094/11.6#6

## Search and retrieval

### T-66. `[library.pages] per_day` cap and budget on a new page that the operator's own search starts

Rule: RETR-101

- **Why it may be theater:** The operator directed the search; a host tool would write the page without a daily cap.
- **Boundary considered:** unattended work: the page starts on submit without a separate request, so tokens are spent the operator may not have meant to spend
- **Proposed:** Keep a cap only on pages that start automatically; an explicit request for a page should pass.
- **Sources:** 064/8#2

### T-67. Refusal of executable extensions, execute bits, and config and manifest names in `scratch/`

Rule: RETR-109

- **Why it may be theater:** A host tool writes a script into a scratch folder when asked, without a card. An operator who asks for a throwaway script there is refused.
- **Boundary considered:** input that is not the operator's: an agent could plant a file that later runs
- **Proposed:** Make these ordinary writes at the ordinary tier when the operator's own turn asks; keep the refusal of symlinks, hard links and path escapes, which is hygiene.
- **Sources:** 064/6#3

### T-68. `research_sharing` is a config key an agent may not write

Rule: RETR-81

- **Why it may be theater:** A host agent with the operator's reach can edit the file from its shell, so the check stops only Delphi's own tools. The sources themselves say a host can read files directly.
- **Boundary considered:** what leaves the machine: the host's model sees shared research
- **Proposed:** Keep it for Delphi's own agents and state the limit in the rule, as RETR-99 does for the terminal default.
- **Sources:** 115/8#2, 109/13.1#4

### T-69. Results from the operator's other projects that contain a privacy identifier are withheld from the operator's own session

Rule: RETR-84

- **Why it may be theater:** The text belongs to the operator, and a host tool that reads the file would show it.
- **Boundary considered:** what leaves the machine: the result goes to the host's model provider
- **Proposed:** Consider a label and the private-read mark, as for internal-source claims, with the check at the exits instead of the read.
- **Sources:** 115/3#7, 115/2#8

## Learning and teaching

### T-70. `delphi customize note` needs a terminal and a typed `yes`

Rule: LEARN-39a

- **Why it may be theater:** The operator has just typed the note, and a staged note never loads into a prompt. Any agent can stage a note through the `note` tool without being asked anything
- **Boundary considered:** Records later trusted or reloaded: the note is L5 at its source but still needs a separate accept
- **Proposed:** Drop the typed yes for `note`
- **Sources:** 031/7.1#59

### T-71. `delphi teach` needs a typed `yes` with no way to skip it

Rule: LEARN-50

- **Why it may be theater:** `delphi learn teach` stores the same kind of operator-typed text with no yes (LEARN-51), so in workspace scope the confirmation protects nothing the other command does not already allow
- **Boundary considered:** Records later reloaded. Operator scope reaches every workspace, which is a reason to keep the yes there
- **Proposed:** Merge the two commands: accepted on creation in workspace scope, typed yes only for --scope operator
- **Sources:** 129/5.1#3, 129/5.1#5, 129/16#2

### T-72. Terminal and typed `yes` on `delphi retro accept`, described as stopping a script or an agent's shell

Rule: LEARN-37

- **Why it may be theater:** The source itself notes that a host agent or a seat's native shell can drive a terminal and type yes, so it cannot stop what the older sentence claims
- **Boundary considered:** Delphi's own approvals and records later loaded: it does hold for agents that have only Delphi's tools, so the gate has a use
- **Proposed:** Keep it, described only as LEARN-39b does
- **Sources:** 031/7.1#43, 031/7.1#61

### T-73. `delphi retro reject` needs a terminal and a typed `yes`

Rule: LEARN-37

- **Why it may be theater:** Rejecting loads nothing and raises no trust, and the event stays in the log
- **Boundary considered:** Delphi's own approvals: an agent could hide a proposal from the operator, but it would need the operator's reach to do so
- **Proposed:** Consider dropping the typed yes for reject
- **Sources:** 031/7.1#43

### T-74. Skills and rules cannot be accepted in the app

Rule: LEARN-62

- **Why it may be theater:** The operator directs it, and the app already accepts always-loaded lessons under the same grant
- **Boundary considered:** Records later loaded, and the spread of the app key's reach; the source gives no reason
- **Proposed:** Remove for rules, which 138b C2 appears to have done; keep for skills only with a stated reason
- **Sources:** 129/6#8

## Experiments, benchmarks and the golden set

### T-75. build is refused inside an agent seat, --real-only included

Rule: EVAL-105

- **Why it may be theater:** build --real-only calls no model, sends nothing, and writes only a draft that counts for nothing until the operator accepts it. The operator may well ask an agent to build it.
- **Boundary considered:** Records later trusted: the acceptance step guards that, not the build. Synthetic builds call a model, which is a separate case.
- **Proposed:** Allow build --real-only in a seat the operator directs; keep accept for the operator.
- **Sources:** 140/2.3#3, 140/5#4

### T-76. the synthetic build asks before it sends (on another install by the text; always, as a y/N prompt, in kb_eval.rs)

Rule: EVAL-100

- **Why it may be theater:** The operator typed the command at a terminal, and the model is one they configured. The host tool would not ask again.
- **Boundary considered:** What leaves the machine: the operator ruled that a configured model route is not a leak. On a different install that ruling was not made, so the question there may still inform.
- **Proposed:** Keep the printed line with the model and cost; drop the y/N on installs where the ruling holds, or add --yes.
- **Sources:** 140/3#2, 140/2.1#10

### T-77. train run needs a dollar budget or an explicit --no-session-cap

Rule: EVAL-50

- **Why it may be theater:** It caps work the operator starts. Dollars do not measure subscription seats at all, so there the cap does not bind on what is really spent.
- **Boundary considered:** Unattended work: a long study does run with nobody watching, which supports the per-case cap and timeout, not a second total in dollars.
- **Proposed:** Keep the per-case cap and the timeout, in tokens; make the session total optional.
- **Sources:** 037/8#2, 037/8#5, 037/12#37

### T-78. the operator's verification stamp on a truth pack

Rule: EVAL-42

- **Why it may be theater:** The verify command takes any name through --by, and a hand-written stamp with no fingerprint still counts. So it cannot prove that the operator reviewed the pack, nor that the pack is unchanged since.
- **Boundary considered:** Records later trusted.
- **Proposed:** Refuse a stamp with no fingerprint. Say plainly that the name is a statement, not a proof, or take the stamp only at the operator's terminal.
- **Sources:** 037/12#46

### T-79. a judge never scores its own model

Rule: EVAL-60

- **Why it may be theater:** A judge with no declared models cannot be checked and is allowed, so the rule does not hold exactly where nothing is known.
- **Boundary considered:** None: this is measurement quality.
- **Proposed:** Require expect_models for a judge, or mark its verdicts unchecked in the report.
- **Sources:** 037/12#23

### T-80. eval_waived in the tracker file

Rule: EVAL-116

- **Why it may be theater:** The session that made the change writes its own waiver, so the before-and-after rule holds only as long as someone reads the reason.
- **Boundary considered:** Merges: the operator still merges and sees the reason in the body.
- **Proposed:** Keep it as advice and do not describe the rule as enforced.
- **Sources:** 140/2.4#4, 140/6.1#5

## The daemon, one per workspace

### T-81. A second console is refused (exit 4) unless it uses --take, with fencing, generations and driver_not_allowed around it

Rule: DAEM-92

- **Why it may be theater:** It blocks a terminal the operator opened, and by its own text guards only against confusion. The operator said of the app's use of the seat that it adds friction for little gain
- **Boundary considered:** None kept. One answer per card is enforced separately (DAEM-107). It does prevent two consoles typing into one session, which the operator asked for on 2026-11-21
- **Proposed:** Remove the seat when the full-screen console is deleted, and do not give one to delphi chat
- **Sources:** 136/3.2#27, 136/3.2#72, 136/13.1#8, 136/1.2#3, 136/13#2

### T-82. A new console or narrator attachment needs confirmation from an attached console while an unsandboxed command runs

Rule: DAEM-26

- **Why it may be theater:** The unsandboxed command already runs as the operator and can read the operator's files or stop the daemon, so the check cannot stop what it is for. It can block the operator's own new window
- **Boundary considered:** Delphi's own approvals: a command could otherwise obtain a console token. DAEM-25 calls this a confirmation only, against such a process
- **Proposed:** Drop it for the read-only narrator. The operator decides for the console
- **Sources:** 005/2.1#18, 005/2.1#17

### T-83. daemon login enable and disable are refused in an agent seat and without a terminal

Rule: DAEM-117

- **Why it may be theater:** An operator who tells their host agent to turn it on is refused, though the host could write the same file after its own prompt. The text says it is no defence
- **Boundary considered:** Unattended work: a login item starts the daemon with nobody present. It only runs the ordinary starter, and disable adds nothing unattended
- **Proposed:** Allow both from a host session on the operator's words, or at least allow disable and status anywhere
- **Sources:** 155/3.1#7, 155/4#2, 155/2#3

### T-84. The brief tells the host agent 'Do not start it yourself'

Rule: DAEM-128

- **Why it may be theater:** delphi daemon start is an ordinary command that the operator's host may run when asked. The line reads as a ban even when the operator directs it
- **Boundary considered:** Unattended work, weakly: it stops an agent starting a daemon unasked
- **Proposed:** Change to 'Do not start it unless the operator asks'
- **Sources:** 155/3.2#4
