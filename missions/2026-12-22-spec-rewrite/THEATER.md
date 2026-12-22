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

263 in all.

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

## What the orchestrator may read and plan from

### T-17. In the attended chat turn, Delphi's read tools and retrieval give a pointer instead of below-threshold text

Rule: PLAN-22

- **Why it may be theater:** The same turn already receives below-threshold text as a child's result, with the turn tainted. The planner can dispatch a scout and get the same words, so the withholding protects nothing the taint rules do not. A host CLI reads the file without asking, and the source itself calls a read gate stricter than the host theater.
- **Boundary considered:** Taint: it is kept by lowering the ceiling, as for child results. The remaining reason is the launch refusal and the unbuilt mid-run step.
- **Proposed:** Deliver these reads as labelled data that taints the turn, once the mid-run ceiling step is built. Treat the pointer as a temporary limit, not a principle.
- **Sources:** 058/24.13#9, 058/24.19.2#28, 058/24.19.9#3, 058/24.19.1#25

### T-18. A tool-holding child from a turn at L1 or lower is refused before any card, with no way for the operator to allow it

Rule: PLAN-81

- **Why it may be theater:** Web research followed by a build is a core workflow. The host would start the subagent and ask per call. Here the operator cannot say yes at all, and is pushed to work around Delphi.
- **Boundary considered:** Taint: the child would start at the lowered tier anyway, and a Red card for its off-list grants already exists for turns at L2.
- **Proposed:** Show the Red launch card at L0 and L1 as at L2, with the child at the lowered tier, as soon as the launch gate can admit it. The source leaves this to a separate erratum; prioritise it.
- **Sources:** 058/24.20.2#24, 058/24.20.4#6, 058/24.20.8#4

### T-19. The attended orchestrator turn sees its own earlier tainted reply only as a pointer

Rule: PLAN-45

- **Why it may be theater:** The operator has the reply on screen and refers to it. The host's model keeps its whole conversation. Reading a result as text in one turn and withholding it in the next adds friction without a new boundary.
- **Boundary considered:** Taint: kept if the later turn takes the earlier turn's tier. Other acting roles are a different case.
- **Proposed:** For the attended orchestrator turn only, include earlier turns as labelled data and lower the ceiling.
- **Sources:** 058/24.8#18, 058/24.19.7#5

### T-20. Five trust cards and 25 item raises per rolling hour, refused whole beyond that

Rule: PLAN-101

- **Why it may be theater:** Each decision is already made by the operator, one item at a time, through a verified input path. A cap then refuses the operator's own verified decision. It cannot tell a careful operator from a careless one.
- **Boundary considered:** Promotion of trust: guarded by the verified path, the token and the per-item choice. The source's reason is habituation, which a quiet notice serves as well.
- **Proposed:** Keep the per-principal admission limit, which bounds unattended intake. Replace the two operator caps by a notice.
- **Sources:** 058/24.15#84, 058/24.15#108

### T-21. The source entry must be 10 minutes old before items already received can be raised

Rule: PLAN-98

- **Why it may be theater:** No reason is given, and the operator has just decided to trust the source.
- **Boundary considered:** Promotion of trust: the separate card, the item-by-item choice and the inspection already guard it.
- **Proposed:** Remove the wait, or state what it stops.
- **Sources:** 058/24.15#84

## Private, internal and confidential

### T-22. A card for every web query or fetch by a task that read a private entry, or whose parent did

Rule: LABEL-116

- **Why it may be theater:** The operator directed the research, the host's own web search runs with no such card, and the later rulings call web search safe. It cannot stop what it claims to stop when the host searches with its own tools. The source itself says it stops public searches started by a marked task.
- **Boundary considered:** What leaves the machine. The guard acts on the task, not on the query, so it cannot tell whether anything private leaves; the query cleaning and the identifier guard do act on the text.
- **Proposed:** Replace it with the logged notice (`planned_under_mark`, `planned_with`). Keep the hold for connector writes, relay and mail.
- **Sources:** 103/7.1#5, 103/7.1#9, 119/15#3, 141/1#4, 141/2.5#3

### T-23. Outright refusal, with no override, of export to a file, print, copy to the clipboard or a document write for a page with a private, confidential or library-private mark

Rule: LABEL-68

- **Why it may be theater:** The operator asks for it and can open the same page and copy it with any other tool; a host can write the same file unasked. One private item makes the whole page unexportable, and the source's own premortem rates this as likely to end trust in labels.
- **Boundary considered:** What leaves the machine. A local file, a print or a clipboard copy does not leave by itself. Bundles, Xenia, remote serve and pushes do, and keep their refusals.
- **Proposed:** For local sinks, send labelled when the operator asks directly. Keep refusal for sinks that really transmit.
- **Sources:** 141/2.4#4, 141/2.4#7, 141/2.4#8, 141/8#7, 141/8#8, 141/6.1#4

### T-24. Confirmation, at a terminal or in the app only, before an internal page is written to a local file, printed or copied

Rule: LABEL-70

- **Why it may be theater:** The operator already asked for the export. From a host session with no terminal the same request is refused, although the host could write the file itself.
- **Boundary considered:** What leaves the machine; a file on disk has not left. For a publish or a push the confirmation guards the boundary.
- **Proposed:** For local files, prints and copies, write the visible line and do not ask. Keep the confirmation for publishing.
- **Sources:** 141/2.4#17, 141/2.4#4, 141/2.4#8

### T-25. `delphi handling set` and `clear` refused outside a terminal, even when the operator tells the host agent to do it

Rule: LABEL-17

- **Why it may be theater:** Adding `personal` or `confidential` only restricts, and an agent may already add them. Refusing the operator's own words in a host session sends them to a terminal for nothing.
- **Boundary considered:** Records later trusted: an operator-set `internal` gives research weight, and clearing lowers a label a sink reads. That part does guard a boundary.
- **Proposed:** Allow `set` of `personal` and `confidential` from a host on the operator's words. Record operator weight and clears with the operator's quoted turn instead of a terminal check.
- **Sources:** 121/17#6, 121/3#15

### T-26. Placeholder and ask before private material appears in a document or deck

Rule: LABEL-58

- **Why it may be theater:** The document stays local, and a host can write it with its own tools, as the source itself says. When the operator asked for the material to be used, the ask repeats their instruction.
- **Boundary considered:** What leaves the machine: a document is often meant to be shared, and the operator asked for this rule in their own words, so it may be a wanted courtesy and not a gate.
- **Proposed:** Keep it for material the operator did not mention. Skip it when the operator's request already names the item.
- **Sources:** 121/5#5, 121/5#6, 121/5#10

## Roles, manifests and the registry

### T-27. The operator can address only roles in interactive (default: the orchestrator) until the orchestrator has introduced a specialist

Rule: ROLE-30

- **Why it may be theater:** The operator naming a role is the operator directing work. The block refuses it until an agent acts first, and in a host the operator may call any role's worker at once.
- **Boundary considered:** None applies. forbidden is different: it is the operator's own choice.
- **Proposed:** Let the operator address any role that is not forbidden from the first turn, and remove interactive.
- **Sources:** 063/3.1#2, 063/3.2#2, 063/3.2#4

### T-28. An Amber card for project init, project index --refresh, connectors pin and setup scaffolding

Rule: ROLE-51

- **Why it may be theater:** In a host the operator can ask for the same command and the host's own permission is the only question. Refreshing an index changes only derived data.
- **Boundary considered:** Unattended work, input that is not the operator's, and records later reloaded. The last covers bundle add, and perhaps a connector pin, but not an index refresh or a scaffold the operator asked for.
- **Proposed:** Run index refresh and scaffolding without a card when the operator's own turn asked for them. Keep the card for bundle add and connector pins.
- **Sources:** 069/4.2#3, 069/4.2#9

### T-29. A card with no answer for 5 minutes becomes denied

Rule: ROLE-61

- **Why it may be theater:** The operator is penalised for stepping away. A card that simply waits also changes nothing on the machine, so the timeout protects nothing.
- **Boundary considered:** Unattended work: waiting is as safe as denying, because nothing runs either way.
- **Proposed:** Let the card wait and stay answerable, in line with the approvals-and-cards chapter.
- **Sources:** 069/4.2#10, 069/9#3

### T-30. A span that has read outside text may not even propose an administrative action

Rule: ROLE-56

- **Why it may be theater:** The operator still sees the exact command on a card and decides. After the administrator reads one provider help page, it could no longer propose the fix the operator asked for.
- **Boundary considered:** Taint is a kept boundary, and this may be deliberate: outside text would write the card's words.
- **Proposed:** Operator decision: keep the refusal, or show the card with a taint label and Delphi's own rendering of the command.
- **Sources:** 069/2#5, 069/4.2#6

### T-31. Operator commands refuse to run inside any agent seat, by reading the seat's environment

Rule: ROLE-62

- **Why it may be theater:** The source itself says that a process with the operator's reach can start a terminal without those variables, so the check cannot stop what 'strictly refused inside any agent seat' claims.
- **Boundary considered:** Delphi's own approvals and ratification, kept for seats that have only Delphi's tools.
- **Proposed:** Keep it as a confirmation, and drop the wording 'strictly' and 'any'; ROLE-63 already says what it is.
- **Sources:** 069/2#3, 069/4.3#4

### T-32. The operator cannot widen a built-in role's scope, even through ratification

Rule: ROLE-21

- **Why it may be theater:** The operator may edit any agent file of a host tool. Here an operator who wants a role to write one more folder has no route except an outside change to the release.
- **Boundary considered:** Ratification and records later reloaded. The ratified hash already covers these; the absolute ban goes further, to prevent accidental approval.
- **Proposed:** Operator decision: keep the ban for team and bundle overrides, and consider a ratified, clearly labelled widening for the operator's own override.
- **Sources:** 001/2.3#4, 001/6A#2

## How the architect, strategist and other roles work

### T-33. A hold on revising a design area until the premise check is recorded

Rule: METHOD-38

- **Why it may be theater:** No exception is written for an operator who directs the revision. In the host, any session could edit the text without asking. The hold is prompt text, so it also cannot stop what it holds.
- **Boundary considered:** Spec status and approval. The hold does not guard these: the review and approval gates stay whatever it does.
- **Proposed:** Keep it as a working method, and add that the operator's word lifts it.
- **Sources:** 124/20.1#11

### T-34. The read count restarts only on the operator's explicit decision

Rule: METHOD-47

- **Why it may be theater:** The counts are advice and block nothing (124/21.4#2), so the operator is asked for a decision that changes only when an advisory rethink fires.
- **Boundary considered:** Delphi's own approvals and spec status. The count feeds neither.
- **Proposed:** Let the architect restart the count with a stated reason and tell the operator, or keep it as is, since it asks nothing in ordinary work. Low priority.
- **Sources:** 124/21.1#11, 124/21.4#2

### T-35. The missing 'Options considered' section becomes a lint error

Rule: METHOD-30

- **Why it may be theater:** It refuses a spec the operator has already approved and merged. This happened: spec 158 was merged without the section, main failed, and an erratum had to be written and approved to add a record that changed nothing. The check sees a heading, not whether options were considered.
- **Boundary considered:** Spec status and ratification. The operator's approval is the control; a heading is not.
- **Proposed:** Keep it a warning for good, like the premise-check warning.
- **Sources:** 124/7#4, 158/8#2

### T-36. An edit by the strategist outside its three paths is refused

Rule: METHOD-24

- **Why it may be theater:** When the operator directs this role to write somewhere else, the host's own tool would allow it.
- **Boundary considered:** Unattended seats and ratified files. The refusal is justified for a daemon seat working alone and for ratified files and specs, not for an attended host session on an ordinary mission file.
- **Proposed:** Settle this with the chapter on what a role's worker may read and write. The same question applies to METHOD-84.
- **Sources:** 124/16.2#3, 124/16#4

### T-37. A custom, team or bundle role may not use a retired role ID

Rule: METHOD-90

- **Why it may be theater:** An operator who names their own role 'integrator' is told it is a conflict, though only confusion is prevented.
- **Boundary considered:** Records later trusted or reloaded (the ratified lock). The provenance check in METHOD-91 already tells a custom role from the retired one.
- **Proposed:** Keep doctor's report as information, and do not refuse the role.
- **Sources:** 158/3.3#2

## The orchestrator: routing, briefing and delegation

### T-38. The bounded exemption asks the operator twice: at worktree creation and again at gate 5

Rule: ORCH-91

- **Why it may be theater:** The operator directed the change, and a host would let its agent edit two files without asking. The merge approval already covers the result, and the first approval buys only a worktree.
- **Boundary considered:** Delphi's own approvals and merges. Gate 5 is the kept boundary; the first approval is not.
- **Proposed:** Keep the approval at gate 5 and drop the one at worktree creation for attended work.
- **Sources:** 003/3.1#11

### T-39. A mission halts at a default of 5 dollars

Rule: ORCH-98

- **Why it may be theater:** It caps work the operator directs, at a low default, in a unit subscription seats do not use. The operator's host has no such stop.
- **Boundary considered:** Unattended work, where a cap is kept.
- **Proposed:** Keep the reservation for headless and unattended runs. For attended work, warn, or express the cap in tokens or as a share.
- **Sources:** 003/3.2#8, 003/3.2#6

### T-40. The operator's consent never relaxes the abstraction rule, even for a same-family worker's brief or a scratch file

Rule: ORCH-132

- **Why it may be theater:** The operator may direct their own host's worker to use a personal detail, and the host would allow it. A same-family subagent brief crosses no new boundary. The rule is advice and says itself that it cannot be enforced.
- **Boundary considered:** What leaves the machine (web queries, other families) and records later reloaded. Both are real; same-family briefs and session scratch are neither.
- **Proposed:** Keep the default everywhere and keep it absolute for records and web queries, but let the operator's explicit word cover a same-family brief.
- **Sources:** 107/11.3#19, 107/11.3#9, 107/11.3#12

### T-41. maxItems: 3 on strands

Rule: ORCH-136

- **Why it may be theater:** The schema refuses a fourth strand that the field's own description allows on the operator's word.
- **Boundary considered:** None; the seats run on the host's own family.
- **Proposed:** Remove maxItems and keep three as the default in the text.
- **Sources:** 107/11.4#3, 107/11.8#12

### T-42. The orchestrator never edits code, specs or docs, with no exception for the operator's direct instruction

Rule: ORCH-74

- **Why it may be theater:** Read literally, an operator who asks for a one-line fix in the session is made to wait for a dispatch the host would not need.
- **Boundary considered:** Spec status is a kept boundary and is covered elsewhere. Code and docs edits by the host's own model are not.
- **Proposed:** Keep the default and add 'unless the operator tells you to do it yourself'.
- **Sources:** 107/10.2#3, 107/10.2#4

### T-43. A claim is refused in a dirty checkout, with no override

Rule: ORCH-150

- **Why it may be theater:** A claim is a courtesy notice. Refusing it to a session that has already started leaves the work unannounced, which is worse for the other sessions.
- **Boundary considered:** None of the kept ones. It guards against a worker in the wrong checkout, and rules 2 and 3 already catch most of those.
- **Proposed:** Make rule 1 a warning when the checkout is a worktree on its own slice branch.
- **Sources:** 107/10.3#3, 107/10.3#7

## Names, badges, headers and personas

### T-44. The voice lint rejects a theme's `voice` that holds any of 20 ordinary words (design, name, keep, report and so on), `you`, a sentence break or more than 10 words.

Rule: IDENT-28

- **Why it may be theater:** It refuses text the operator writes for their own pack and then ratifies. The source says the lint catches only obvious cases and that ratification is the real control, so it cannot stop what it is there to stop. With the default `persona = "off"` the voice reaches no prompt.
- **Boundary considered:** Records later trusted or reloaded: already held by ratify-before-load (IDENT-17). The length limit and the forbidden characters are worth keeping, because they stop hidden text.
- **Proposed:** Turn the word list, `you`, sentence and word-count checks into warnings shown when the pack is ratified. Keep the hard refusal for forbidden characters and lengths.
- **Sources:** 001/6G.1#8, 001/6G.1#9, 001/6G.1#10, 001/6G.1#11, 001/6G.9#6

### T-45. `delphi connect claude-code --theme` and its removal are refused inside an agent seat and need a terminal, with a `[Y/n]`.

Rule: IDENT-114

- **Why it may be theater:** It changes eight colours and one reversible setting in the operator's own host. If the operator asks a session to do it, the host's own tool could edit the file.
- **Boundary considered:** Input that is not the operator's, and unattended work: this justifies a refusal in a daemon seat with no operator present, not when the operator asked in the session.
- **Proposed:** Accept a flag such as `--yes` when the operator asked in the session. Keep the printed plan, the exact-edit check and `--remove`.
- **Sources:** 106/12#15, 106/12#20

### T-46. A red-team review of every new theme draft, before the operator ratifies it.

Rule: IDENT-22

- **Why it may be theater:** A theme is display text and one short phrase that is off by default. The operator reads the whole pack at ratification.
- **Boundary considered:** Taint: the draft may come from outside research, so ratification stays.
- **Proposed:** Make the red-team read optional.
- **Sources:** 001/6.5#4

## Messages between agents and sessions

### T-47. `delphi messages tombstone` refuses without an interactive terminal or when an agent-seat variable is set

Rule: MSG-99

- **Why it may be theater:** The source itself calls it a speed bump: any process running as the operator can write the store, and an agent can unset a variable or allocate a terminal. It protects a label that gates nothing. It does refuse the operator who asks a host agent to run the command.
- **Boundary considered:** Records later trusted or reloaded: provenance informs a person's later trust decision, but no code reads it, and a removed read shows as `unknown`, not as clean.
- **Proposed:** Drop the terminal and variable checks; keep the append-only tombstone and its logged event, which show the removal. Or keep it as a stated hint only.
- **Sources:** 001/6H.6#38, 001/6H.6#39, 001/6H.13#15

### T-48. A cross-session payload that holds an absolute path or a foreign project name is refused when it crosses to another workspace or project on the same machine

Rule: MSG-33

- **Why it may be theater:** The sources call the same check theater between sessions of one project, because every receiver runs as the same operator and can read the same paths and registry. That reason also covers two workspaces of one user on one machine.
- **Boundary considered:** What leaves the machine: these envelopes do not. Private projects: the label could still justify the refusal, since a name written into another project's records may travel later.
- **Proposed:** Ask the operator. Suggested: keep the refusal for a private project's name, and drop it for plain absolute paths and non-private project names while the message stays on the machine.
- **Sources:** 001/6E.5#4, 001/6H.3#32, 001/6E.8#9

### T-49. Two conversations at once in one host process get no messaging at all

Rule: MSG-53

- **Why it may be theater:** The sources flag it for the operator and leave it unchanged. The host itself would let both conversations work. An IDE or desktop app with several tabs may hit this constantly.
- **Boundary considered:** Correct identity of the sender and reader: a wrong binding would file one conversation's reads under another. That is correctness, not a security boundary.
- **Proposed:** Keep it until the host probe finds a signal, but consider letting `send_message` through with the sender shown as `one of N sessions in this process`, and refusing only `inbox`.
- **Sources:** 001/6H.2#26, 001/6H.6#27, 001/6H.16#40

### T-50. Hourly caps of 20 envelopes per session and 60 per project

Rule: MSG-77

- **Why it may be theater:** They can stop coordination the operator directed. A `project` send to six sessions uses six, so four broadcasts exhaust a session's hour.
- **Boundary considered:** Unattended loops between agents, whose input is not the operator's. The caps do bound a loop, which is a real purpose.
- **Proposed:** Keep a loop bound, but make the caps config keys, or count a `project` send once against the per-session cap.
- **Sources:** 001/6H.6#33, 001/6H.6#34, 001/6H.12#14

## What a role's worker may read and write

### T-51. A second factor or a signed app card for each spec text before the builder may commit it

Rule: REACH-93

- **Why it may be theater:** The committed text is only a proposal. The operator's own host session can commit the same text without asking, and that is the default path. The pull request and delphi merge still stand between it and approval.
- **Boundary considered:** Spec status and ratification: not touched, because approval state is refused in the body and the merge ratifies.
- **Proposed:** Drop the bound commit (REACH-88 to REACH-104). Let the builder commit the architect's text on the operator's words, with the scribe labels and a check that the diff equals the text.
- **Sources:** 107/12.2#5, 107/12.2#21, 107/12.2#23, 107/12.2#54

### T-52. A per-invocation capability before the architect's worker may save a draft, and denial of its native Write

Rule: REACH-77

- **Why it may be theater:** The host lets any ordinary subagent write the same file, and when the tool refuses, the session saves the text anyway. Hosts that share the parent's MCP connection always refuse, so the worker stays read-only there. Once Delphi obeys only approved bytes (REACH-122), a draft in the tree does no harm.
- **Boundary considered:** Spec status (held by the merge and the verified read) and taint (held by the provenance record).
- **Proposed:** Once the verified read is built, let the architect's worker write drafts with the host's own tools and drop the capability. Keep the rule that a file with no record is untrusted.
- **Sources:** 126/15#5, 126/15#10, 126/15#12, 126/15#18

### T-53. A text scan that refuses added lines beginning approved_by: or Status: approved

Rule: REACH-86

- **Why it may be theater:** The source says it is a guard, not a proof. The same line can be written by any other tool, and it confers nothing once approval is the ledger record.
- **Boundary considered:** Spec status: held by the ledger and the merge, not by this scan.
- **Proposed:** Keep it as lint once the ledger exists, or drop it. Do not count it as protection.
- **Sources:** 126/15#29

### T-54. A card for read lines such as ls and cat, off 6a, in the modes where the operator chose to run without cards

Rule: REACH-135

- **Why it may be theater:** The operator picked shell-auto or mission-auto, and host tools commonly run ls and cat without asking. On Linux every such line now asks, including cargo test. A grant reduces the asks but does not remove them.
- **Boundary considered:** Delphi's own approvals: a shell line might write a governed or trust-root file. Once the verified read is built, a changed file is not obeyed; the approval store itself is still exposed.
- **Proposed:** Revisit when the verified read ships. Until then keep it, since the operator approved these cards explicitly on 2026-12-22.
- **Sources:** 126/21#5, 126/21#6, 126/21#20

### T-55. grant_unknown refuses repo_* and the selectors on any host whose readable roots Delphi cannot establish

Rule: REACH-39

- **Why it may be theater:** The source admits it can be stricter than the host. The session can run git itself, and native reads are untouched, so for repo_* it withholds only convenience.
- **Boundary considered:** What leaves the machine: real for ask_family and request_review, which send bytes to another family. Not for local repo_* and specs_show.
- **Proposed:** Keep it for the tools that send. For local reads on an unmapped host, fall back to the session's working directory and the project.
- **Sources:** 157/4#37, 157/4#34, 157/14#5

### T-56. No writer worker at all on a host that cannot restrict a worker's tools

Rule: REACH-36

- **Why it may be theater:** The aim is to keep the writer off propose_kb_entry, but the same role adopted in the main thread there can still call it.
- **Boundary considered:** Promotion of trust: held by the operator's keep-or-discard review and the taint, which apply to staged entries anyway.
- **Proposed:** Generate the writer's worker everywhere and tell it to use propose_kb_page.
- **Sources:** 107/12.3#11, 107/12.3#15

### T-57. The orchestrator's worker is denied Agent

Rule: REACH-27

- **Why it may be theater:** The host would allow nested subagents, and any subagent it started would be bound by the host's own prompts.
- **Boundary considered:** Unattended work and the read-only design; neither is clearly crossed while the operator is present.
- **Proposed:** Low priority. Revisit when a host can restrict subagent types, as the source says.
- **Sources:** 126/14#12, 126/14#18

## Where agents run, and the MCP server

### T-58. Caps of 5 generated packs per task and 20 per session

Rule: MCP-31

- **Why it may be theater:** A pack spends no tokens, grants nothing, is refused as a seat and is never saved. A host can write the same prompt itself. The task name is the host's own word, so the per-task cap is also easy to pass.
- **Boundary considered:** Unattended work and records later reloaded: neither applies, since a pack is ephemeral and promotion needs ratification.
- **Proposed:** Remove both caps and keys, or make them a note in the answer.
- **Sources:** 098/9#5, 098/14#21

### T-59. A host must not run github-ops-sync, external-comms-dispatch or mcp-server-integration

Rule: MCP-11

- **Why it may be theater:** The operator's host can already use gh, mail or MCP configuration under its own approvals. The declaration cannot stop it, and following it only sends the operator elsewhere.
- **Boundary considered:** What leaves the machine: the host's own approvals cover that when the operator directs the work. The two Council skills are different, because they protect what may be called a Council.
- **Proposed:** Keep inside for the Council skills; make the other three either.
- **Sources:** 098/3.2#4, 098/14#18

### T-60. The messenger pack is refused to a host until a ratified override changes it

Rule: MCP-19

- **Why it may be theater:** A pack is advice and gives no send ability; the host's own send tools and approvals decide. The refusal stops a role text, not a message.
- **Boundary considered:** What leaves the machine: not guarded by withholding instructions.
- **Proposed:** Serve it, with a header line saying that Delphi's cards do not travel.
- **Sources:** 062/4.3#2, 062/12#9, 098/3.2#5

### T-61. delphi learn ingest refuses until --enable was run once in the project

Rule: MCP-104

- **Why it may be theater:** The operator typed the command naming the log and the role; asking for another command first adds nothing. Results are only staged.
- **Boundary considered:** Unattended work: the opt-in does matter for automatic ingest at session end.
- **Proposed:** Keep the marker for automatic ingest; let the typed command run without it.
- **Sources:** 062/8.3#3, 062/12#14

### T-62. cancel_job refuses a job another session raised

Rule: MCP-113

- **Why it may be theater:** An operator who asks a second session to stop a job is refused, and the stated alternative is the console, which is frozen and due for removal. Cancelling can only reduce what runs.
- **Boundary considered:** Input that is not the operator's: one steered session could stop another's work, which is a nuisance and not a loss of authority.
- **Proposed:** Keep own-session as the default; allow the operator's explicit request, and add a CLI or app cancel.
- **Sources:** 098/19#8

### T-63. Compare .git/hooks and .git/config with a baseline at merge

Rule: MCP-124

- **Why it may be theater:** It cannot stop what it claims to: a hook has already run by merge time, and a process with the operator's reach can rewrite the baseline. Honest hook installs would trip it.
- **Boundary considered:** Delphi's merges: the merge is judged on the pushed head and CI, not on the local hooks.
- **Proposed:** Drop the proposal, or make it one doctor information line.
- **Sources:** 098/10#13

### T-64. reading_budget over 200,000 is refused, and all reads stop at the budget

Rule: MCP-68

- **Why it may be theater:** The operator may direct a large read; an outright refusal costs a round trip. The stop at the budget itself has a real reason: an earlier task returned nothing.
- **Boundary considered:** Seats and tokens: the span cap and [budget] already bound the spend.
- **Proposed:** Keep the default and the stop; clamp an out-of-range value and say so instead of refusing.
- **Sources:** 062/6.5#6, 062/6.5#19

## The plugin, the launch path and delphi connect

### T-65. The operator must type or paste CONNECT/UPDATE <host> <plan-hash> before Delphi runs the host's own install or update command.

Rule: PLUG-55

- **Why it may be theater:** The operator has already typed `delphi connect <host>`. The host's own `claude plugin install` or `update` runs the same commands with no question. The text itself says the phrase does not stop an agent with the operator's reach.
- **Boundary considered:** Records later trusted or loaded (skill text that steers the host); input that is not the operator's. The structural refusal from MCP and the daemon (PLUG-52, PLUG-53) guards those without the phrase.
- **Proposed:** Show the plan and take [Y/n] for the default source. Keep the plan-bound phrase for a source other than the default, if at all.
- **Sources:** 074/3#7, 074/3#21, 074/10.2#4

### T-66. After the operator answers yes to `update the Delphi plugin in <host> now?`, a plan with a typed phrase follows.

Rule: PLUG-102

- **Why it may be theater:** Two confirmations for one update that the operator directed, at the same terminal, seconds apart.
- **Boundary considered:** None beyond PLUG-55.
- **Proposed:** Print the plan first and let the one yes be the consent.
- **Sources:** 074/12.4#3

### T-67. connect and --update are refused inside any agent session and without a terminal, even when the operator asked that session to do it.

Rule: PLUG-52

- **Why it may be theater:** The operator's host can run `claude plugin update delphi@delphi` in the same session. The refusal sends the work around Delphi's plan and audit instead of stopping it.
- **Boundary considered:** Unattended work and input that is not the operator's. These are real for the daemon and MCP paths, weaker for a host session that the operator is driving.
- **Proposed:** Keep the refusal for the daemon, MCP and headless runs. Consider allowing --update from an attended host session, under that host's own permission prompt.
- **Sources:** 074/3#6, 074/14#108

### T-68. connect refuses to run a host CLI that sits under a group-writable folder.

Rule: PLUG-62

- **Why it may be theater:** The operator runs that same program every day, and the refusal prints the commands to run by hand, which execute the same file. It protects nothing after that. PLUG-63 exists only to make a common case of it bearable.
- **Boundary considered:** Another user of a shared machine who replaces the program. That user is already served whenever the operator starts the host.
- **Proposed:** Turn the refusal into the caution already used for the launch path (PLUG-30), for every group-writable component. Keep the refusal for world-writable or foreign-owned ones if wanted.
- **Sources:** 074/3#10, 074/13.2#7, 074/13.2#9

### T-69. A host CLI outside five fixed directories is refused, and the operator's PATH is never used.

Rule: PLUG-61

- **Why it may be theater:** An npm, nvm, mise or custom install is refused although it is the program the operator uses. The manual commands then run it from PATH anyway.
- **Boundary considered:** A planted program on PATH. The plan already shows the resolved path and digest before anything runs.
- **Proposed:** Fall back to PATH, show the resolved path in the plan, and apply the same path rule.
- **Sources:** 074/3#10

## What differs by host

### T-70. delphi connect copilot --remove refuses on any difference in the installed plugin.

Rule: HOST-39

- **Why it may be theater:** An ordinary plugin update changes the digest, so an honest operator who asks for removal is refused; copilot plugin uninstall does it without asking.
- **Boundary considered:** None of the kept boundaries: it is removal of Delphi's own plugin on the operator's machine.
- **Proposed:** Show the difference and remove on the operator's command.
- **Sources:** 074/9#4, 074/9#6

### T-71. connect refuses on a leftover folder, a disabled entry or any delphi marketplace.

Rule: HOST-40

- **Why it may be theater:** It blocks an install the operator directs and that Copilot's own command would do.
- **Boundary considered:** Records later trusted: the install record. Naming the leftover in the record would protect that as well.
- **Proposed:** Report the state and offer to continue or clean up.
- **Sources:** 074/9#6

### T-72. Writing the marked block needs a terminal and a typed yes, with no override.

Rule: HOST-26

- **Why it may be theater:** A host agent can edit the same file on the operator's word, so the terminal check does not protect it.
- **Boundary considered:** Records later reloaded: the file is loaded into every session, so this one may be worth keeping.
- **Proposed:** Operator to decide; if parity applies, accept the operator's word in chat after showing the block.
- **Sources:** 110/3#4, 110/9#5

### T-73. Removing the duplicate global server needs a terminal and a typed yes.

Rule: HOST-108

- **Why it may be theater:** It is one reversible host command that a host agent could run when told to.
- **Boundary considered:** None: no credential, approval or trust record is involved.
- **Proposed:** Keep showing the conflict; let the operator's command or word be enough.
- **Sources:** 147/2.6#10, 147/3#11

### T-74. A second [Y/n] question at a terminal after the operator typed delphi connect agy --statusline.

Rule: HOST-116

- **Why it may be theater:** The command already states the wish, it touches one display key, and --remove undoes it.
- **Boundary considered:** None. The refusal to overwrite a custom status line (HOST-117) protects the operator's own data and is hygiene.
- **Proposed:** Print the change and apply it.
- **Sources:** 147/2.7#7

### T-75. search_web is left off the assistant to prevent private text leaving in a web query.

Rule: HOST-86

- **Why it may be theater:** The same agent has call_mcp_tool across every inherited MCP server, so any search or messaging server there gives the same way out.
- **Boundary considered:** What leaves the machine: a real boundary, but this setting does not hold it.
- **Proposed:** Keep the setting, and describe it as reducing the risk and not as preventing it.
- **Sources:** 147/2.4#15, 147/2.4#17, 147/3#8

### T-76. At most six model calls per live-check script.

Rule: HOST-124

- **Why it may be theater:** It caps a check the operator starts.
- **Boundary considered:** Tokens of other families: this probably justifies a default.
- **Proposed:** Keep six as a default that the operator can raise.
- **Sources:** 110/5#3

## Role packs, worker files and session hooks

### T-77. Turning the hooks back on needs a terminal, a typed yes with no --yes, and is refused in an agent seat

Rule: PACK-101

- **Why it may be theater:** It restores the default. The hooks are read-only, print ratified text and block nothing, and the source itself says any process running as the operator can edit config.toml, so the check cannot stop what it refuses.
- **Boundary considered:** Trust and injection: the output is already limited to ratified text, fixed words and fenced data. Delphi's own approvals: none is involved.
- **Proposed:** Let --hooks on work as --hooks off does.
- **Sources:** 105/2#3, 105/8#3, 105/12#4, 105/13#8

### T-78. A byte-exact ceiling on the orchestrator's pack, and pre-compaction ceilings on the others, that only an approved change may move

Rule: PACK-80

- **Why it may be theater:** It caps text the operator directs. A one-sentence charter change they approved needed an erratum and a cap raise, and the builder and writer packs have no room at all. The hard cap and pin plus 10 percent already catch growth.
- **Boundary considered:** Merges and records later reloaded: the text itself is already reviewed and ratified, and size alters no authority.
- **Proposed:** Retire these ceilings. Keep pin plus 10 percent and the hard cap.
- **Sources:** 106/18.10#8, 106/18.10#13, 106/18.10#18, 106/11#12

### T-79. Any change to a pack size number merges only with the operator at a terminal

Rule: PACK-88

- **Why it may be theater:** It puts a second approval on the size of text that is already reviewed, and the source says a branch can still change the test code, so it cannot stop a determined branch.
- **Boundary considered:** Merges are a kept boundary, but a size number grants no authority. A report line already makes a raise visible.
- **Proposed:** Keep the file, the base-SHA comparison and the report line. Let a raise merge on the operator's ordinary words in chat.
- **Sources:** 156/3#4, 156/3#6, 156/1#10

### T-80. delphi check skill refuses a command trigger on any program outside nine names

Rule: PACK-62

- **Why it may be theater:** An operator who writes a skill for terraform or docker is refused, although the trigger only adds ratified text to context.
- **Boundary considered:** Taint and promotion: only ratified skills are delivered, whatever the program.
- **Proposed:** Allow any first word in an operator's own skills, perhaps with a warning for shell builtins such as cd and echo. Keep the list for shipped skills.
- **Sources:** 106/15.3#5, 106/15.10#4, 106/15.10#11

## Choosing a model, and failing over

### T-81. Models over 1x are refused by default until the operator sets premium for the role and ratifies it

Rule: ROUTE-88

- **Why it may be theater:** The operator has already ratified the endpoint and mapped the model to a tier. The absent-key default then blocks that choice, and the task waits.
- **Boundary considered:** Other families' tokens and unattended spend: a cap the operator sets does serve unattended work. The default on an install that never set one guards only cost.
- **Proposed:** Make the default no cap when the key is absent (the stated alternative of OD-A1), and warn in doctor. Keep the ratified cap for operators who set it.
- **Sources:** 056/10.5#4, 056/10.11#10

### T-82. /council --tier below a seat's default is refused

Rule: ROUTE-35

- **Why it may be theater:** The operator types this command. The host tool would run the cheaper model without question.
- **Boundary considered:** None applies: it changes quality and cost only. The same refusal for the Orchestrator's own dispatch (ROUTE-34) limits an agent and is not listed.
- **Proposed:** Let the operator's own command lower a Council, with a note in the record. Keep the refusal for agents.
- **Sources:** 035/3#22, 035/6#20

### T-83. The operator's chosen automatic approvals are switched off for a task on a weaker model

Rule: ROUTE-66

- **Why it may be theater:** The operator set the permission mode and may just have accepted the weaker model on a card. Every worktree edit then asks again.
- **Boundary considered:** Unattended work and Delphi's own approvals: Red actions are never automatic anyway, and worktree edits stay in the worktree.
- **Proposed:** Keep it for optimistic and unattended builds. When an attending operator has accepted the card, keep the permission mode they chose.
- **Sources:** 035/3#14, 035/5#9

### T-84. The default on_weaker = ask stops a task for a card when only a weaker model is left

Rule: ROUTE-60

- **Why it may be theater:** The card guards quality, not a kept boundary. A host tool can switch to a fallback model with a notice.
- **Boundary considered:** Unattended work: silence does not downgrade, which matters there. The setting is already the operator's choice.
- **Proposed:** Keep the setting. Consider finish as the default for attended tasks under way, since the save-point already protects the work.
- **Sources:** 035/3#6, 002/4.1#34

### T-85. delphi agent promote or nerf, typed by the operator, still needs /ratify

Rule: ROUTE-85

- **Why it may be theater:** The operator gives the same instruction twice for a change that affects model choice only and cannot pass the floor.
- **Boundary considered:** Ratification and records later reloaded: the pin stops an agent's edit. The command is already refused inside an agent seat.
- **Proposed:** Let the command ratify its own one-block diff on a yes at a terminal. Keep the pin for direct edits of the file.
- **Sources:** 056/4#3, 056/4#4, 056/10#4

### T-86. Calibration concurrency above 2 is refused

Rule: ROUTE-100

- **Why it may be theater:** The operator starts and pays for this run. Calls already yield to near-cap seats through pool admission, which is the stated purpose of the limit.
- **Boundary considered:** Other families' tokens: the printed cost and the yes already cover them.
- **Proposed:** Keep 1 as the default and warn above 2 instead of refusing.
- **Sources:** 056/10.9#6, 056/10.10#14

## Quota meters and session spend

### T-87. At most 2 new dispatches while the balance is unknown, with atomically reserved slots

Rule: QUOTA-92

- **Why it may be theater:** It holds back work the operator directs, although the operator has already chosen to continue below 90 percent. The source says the bound is the builder's wording of red-team bounds, not the operator's. The orchestrator works in the host, which can start a worker without taking a slot, and the tool gates nothing, so the cap cannot stop what it counts.
- **Boundary considered:** Unattended work: it could matter in a headless run. In an attended session no kept boundary is involved.
- **Proposed:** Drop the cap for attended sessions and keep the 90 percent line and the recheck. If a cap is wanted for headless runs, state it in the chapter on unattended work.
- **Sources:** 149/10.5#19, 149/10.10#21, 149/10.9#25

### T-88. The private-read mark refuses the operator's own delphi spend --session command

Rule: QUOTA-73

- **Why it may be theater:** The operator names one session of their own at a terminal and asks for token counts and model names. The answer holds no text and stays on the machine. The operator could read the same store with sqlite3.
- **Boundary considered:** Private text leaving the machine or reaching a model: not involved in a terminal command that prints counts.
- **Proposed:** Keep the refusal for the MCP tool, whose answer reaches a model. Drop it for the operator-run command.
- **Sources:** 149/10.4#5, 149/10.4#6, 149/10.6#6

### T-89. Session binding by process identity, lock file and store check before session_spend answers

Rule: QUOTA-71

- **Why it may be theater:** The text says itself that a same-user process in the host tree can forge it. The host's own shell can read the same store directly without asking. What is protected is counts and model names of the operator's own sessions. The binding also serves correctness, by picking the right session, and that part is worth keeping.
- **Boundary considered:** Private data (metadata only, and marked sessions are checked separately); input that is not the operator's (the id cannot come from the model).
- **Proposed:** Keep the lock lookup as the way to find the right session. Consider letting the host name its own session id, labelled as declared, when the lookup fails, instead of refusing.
- **Sources:** 149/10.4#2, 149/10.4#3, 149/10.4.1#5, 149/10.4.1#10

## Access, credentials and the tool bridge

### T-90. Hard shell lines ask as Red every time, with no mode or grant, even for local work inside the worktree such as `git reset --hard`, `git clean`, `rm -rf` or `kill`

Rule: ACCESS-158

- **Why it may be theater:** An operator who told an agent to do this in their own host tool can allow it once or by rule. Here no setting lifts it, and the line can be written another way, for example as a script file.
- **Boundary considered:** Unattended work, and what leaves the machine (git push, a download piped to a shell)
- **Proposed:** Keep Red for git push, privilege, writes outside the worktree and downloads piped to a shell. Let the operator grant the local destructive ones for a session when present.
- **Sources:** 061/4#3, 061/5#2, 061/5#4

### T-91. `!` refuses the operator's own typed command when an [exec] deny rule matches

Rule: ACCESS-162

- **Why it may be theater:** The operator typed it and has a terminal beside it. The rule was written for agents.
- **Boundary considered:** The bundle deny policy, which an organization may intend for the person too
- **Proposed:** Show the matching rule and run it, or apply only the bundle policy to the operator's own line.
- **Sources:** 061/6#3

### T-92. A subscription span is killed at 500,000 tokens

Rule: ACCESS-47

- **Why it may be theater:** The same CLI started by the operator has no such cap, and the kill loses work the operator directed.
- **Boundary considered:** Unattended work
- **Proposed:** Keep the kill for unattended runs. For attended work warn at the figure and carry on, or raise the default.
- **Sources:** 009/7#20, 009/7#21, 009/7B#15

### T-93. A keyed harness span stops at $2.00 by default

Rule: ACCESS-104

- **Why it may be theater:** The operator's own CLI on the same key has no default ceiling.
- **Boundary considered:** Unattended work, and spend on a metered key
- **Proposed:** Keep it for unattended runs, or let the general mission budget cover it.
- **Sources:** 021/4#6

### T-94. Amber card on the first read per task per connector (first_use = "ask")

Rule: ACCESS-134

- **Why it may be theater:** The operator already ratified the connector, its account, scopes, roles and read tools, and signed in. Reads through the CLI's own account connectors raise no Delphi card by default, so the native route is stricter than the one beside it.
- **Boundary considered:** What leaves the machine: the card tells the operator that the model provider will see the content
- **Proposed:** Make "allow" the default for ratified read-only tools. Show the provider notice at ratification, and keep the card for queries from a tainted span.
- **Sources:** 010/6#3, 010/8#5, 020/5#2

### T-95. A terminal challenge before connector login and logout

Rule: ACCESS-129

- **Why it may be theater:** The source itself says that it is only a confirmation against a process with the operator's reach. The browser sign-in and the pinned account already need the operator.
- **Boundary considered:** The spread of credentials
- **Proposed:** Let a host agent start the login on the operator's word; the browser sign-in stays the real consent. Keep the rule that no Delphi tool given to a seat can do it.
- **Sources:** 010/4#11, 010/4#12

### T-96. An agy Builder gets an Amber card for every file write inside its own worktree

Rule: ACCESS-93

- **Why it may be theater:** The run already uses --mode accept-edits, and the diff goes through the merge gates.
- **Boundary considered:** Taint, and merges, which the diff classifier covers
- **Proposed:** Follow the permission mode, as a Claude Builder's edits do: no card under accept-edits.
- **Sources:** 020/8.7#4, 009/7B#6

## The carrier contract and each CLI

### T-97. Refuse a Copilot span that would take the ledger past 20% of the current window

Rule: CARR-116

- **Why it may be theater:** It blocks work the operator asked for on the operator's own subscription; the operator's own copilot CLI would run it.
- **Boundary considered:** Other families' tokens and unattended work. Foreign seats already have their own caps and standing consent, and unattended work has its own limits.
- **Proposed:** Not built. Show the share in the plan, and refuse only unattended spans, or drop it.
- **Sources:** 051/2.4#4, 051/4#4, 051/8#5

### T-98. A separate yes after the operator has already typed delphi endpoints test --probe

Rule: CARR-21

- **Why it may be theater:** When the operator types the command at a terminal, the command is the consent.
- **Boundary considered:** Other families' tokens. The gate does guard them when an agent starts the probe.
- **Proposed:** Always print calls and cost; keep the yes for agent-started runs; let an operator at a terminal pass a flag.
- **Sources:** 132/4.1#4, 132/9#6

### T-99. --disallow-temp-dir on the Copilot launch

Rule: CARR-80

- **Why it may be theater:** A view in the temporary directory ran unasked with this flag set, so for that read it does not stop what it claims to.
- **Boundary considered:** What leaves the machine: a file read here goes to another vendor's model. The boundary is real; this flag does not hold it.
- **Proposed:** Do not count it as a control. Rely on the deny rules only after the live check passes, or move the seat out of the temporary directory.
- **Sources:** 051/2.2#11, 132/17.1#6, 132/17.2#3

### T-100. The watchdog that stops a seat after an unasked read outside its places

Rule: CARR-82

- **Why it may be theater:** It sees the read in the stream, so the file may already have been read and sent to the vendor. It limits later harm; it does not prevent the read.
- **Boundary considered:** What leaves the machine.
- **Proposed:** Keep it, but describe it as detection, not as confinement.
- **Sources:** 132/17.2#5

## The turn loop, context and single-turn calls

### T-101. A random word typed at a terminal before an operator's own command may pass the rolling window or the daily cap; a dialog in the app.

Rule: TURN-141

- **Why it may be theater:** The operator directs the work and it spends their own subscription; their host tool would run the same calls with no word. It also cannot stop what it claims to stop: a host agent's shell can open a pseudo-terminal, read the word and type it.
- **Boundary considered:** Unattended work and the spread of spend started by an agent. Idle work is already held by its own share, the pause and the caps, none of which needs this word.
- **Proposed:** Print the expected spend and proceed on an explicit flag or an ordinary yes. Keep the caps for idle jobs. This was the operator's decision, so ask before changing it.
- **Sources:** 143/2.8#11, 143/5#20, 143/7#6

### T-102. The daily cap and the absolute ceiling, applied to work the operator starts.

Rule: TURN-133

- **Why it may be theater:** Nothing passes the ceiling, not even the operator's confirmed command. The numbers are admitted guesses, and the provider enforces the real quota. The operator can only pass it by ratifying a larger ceiling_factor.
- **Boundary considered:** Unattended work: valid for idle jobs. Other families' tokens: does not apply to the operator's own subscription.
- **Proposed:** Hold idle jobs to the limits; for operator-started jobs show use and warn.
- **Sources:** 143/2.3#10, 143/2.3#13, 143/8#10

### T-103. A span is ended and escalated after one unanswered nudge: 6 more calls of the same tool, or 8 writes to one file.

Rule: TURN-72

- **Why it may be theater:** In attended work this stops honest work the operator directed, such as many reads or shell runs in a row. The operator's host tool sets no such stop.
- **Boundary considered:** Unattended work: a stuck span with no operator watching should stop.
- **Proposed:** Keep the hard stop for headless runs. In attended work keep the nudge and the alert to the operator, and let the span go on.
- **Sources:** 045/3#3, 045/8#3

### T-104. delphi bridge setup is refused inside an agent seat.

Rule: TURN-117

- **Why it may be theater:** The check is the presence of two variables, which a host agent's own shell does not have, so it does not stop a host agent from running the command.
- **Boundary considered:** The spread of credentials: kept. The hidden prompt for the token does the real work.
- **Proposed:** Keep the refusal as hygiene and do not describe it as proof of the operator.
- **Sources:** 143/2.9#2, 143/7#6

## The Council

### T-105. A Council asked for below a seat's default tier is refused, for the console and for a host.

Rule: COUN-4

- **Why it may be theater:** The operator may want a cheap quick Council, and a host tool would run one without asking. The refusal protects ruling quality, not a boundary.
- **Boundary considered:** Records later trusted or reloaded: records are untrusted L3 anyway, and the card can state the tier.
- **Proposed:** Allow a lower tier when the operator asks, and label it on the card as a homogeneous Council is labelled.
- **Sources:** 003/4.2#4, 123/6#4

### T-106. After a same-family Panel, a choice the host relays does not resolve the decision; the operator must confirm it again.

Rule: COUN-64

- **Why it may be theater:** The operator has already chosen. The effect is only a record entry, and the same relay resolves the decision after a daemon Council, so the step does not test whether the choice is genuine; it tests which models sat.
- **Boundary considered:** Input that is not the operator's, and Delphi's own approvals. Neither differs between the two cases.
- **Proposed:** Resolve both with by: host-relayed and keep the same-family label. The operator chose this split on 2026-11-17, so ask before changing it.
- **Sources:** 123/15#6, 123/15#7

### T-107. A default 400,000-token ceiling stops a Council the operator raised, after the tokens are spent, with nothing decided.

Rule: COUN-55

- **Why it may be theater:** Host tools do not stop such work, and stopping before the synthesis throws away what was paid for.
- **Boundary considered:** Unattended work and other families' tokens and seats: it does guard these when no operator is present or a foreign family sits.
- **Proposed:** Keep it for unattended Councils. For an attended one, report at the ceiling and let the operator continue. 0 already turns it off.
- **Sources:** 123/4#2, 123/15#11

### T-108. A second ceiling in dollars, 20.0 by default.

Rule: COUN-56

- **Why it may be theater:** It duplicates the token ceiling and contradicts the standing rule on units.
- **Boundary considered:** Unattended work, already covered by the token ceiling.
- **Proposed:** Remove the default, or remove the key.
- **Sources:** 123/4#3, 123/16#6

## Panels and seats from other families

### T-109. A yes is needed for a Panel with no foreign seat when the host proposes it or the stakes are high

Rule: PANEL-16

- **Why it may be theater:** Such a Panel spends only the host's own tokens on its own read-only subagents, which the host starts without asking. The server cannot see whether the yes was given.
- **Boundary considered:** Other families' tokens and seats: not touched without a foreign seat
- **Proposed:** Ask only for a foreign seat. Otherwise state the plan in one line.
- **Sources:** 089/4#5, 089/15#4

### T-110. An answer is discarded when a known write or incomplete evidence meets a changed checkout

Rule: PANEL-128

- **Why it may be theater:** The write has already happened, so discarding the answer prevents nothing (089/20#7). It costs the operator a paid answer. The watchdog is the real protection.
- **Boundary considered:** Records later trusted: the answer is advice at L0. A flag would tell the reader as much.
- **Proposed:** Consider keeping the answer with a loud flag in every case, as was decided for commands.
- **Sources:** 089/20#7, 089/20#15, 089/18#6

### T-111. A question over 2,000 characters is refused

Rule: PANEL-19

- **Why it may be theater:** The operator's own words are refused for length, while the same text is accepted through a file pointer. The host itself has no such limit.
- **Boundary considered:** Input that is not the operator's: the question is fenced as data at any length
- **Proposed:** Raise the limit well above a normal question, or store the long text and point to it automatically.
- **Sources:** 089/5#5, 089/10#6

### T-112. At most four Panels open per session

Rule: PANEL-27

- **Why it may be theater:** It caps work on the host's own tokens, and no reason is given
- **Boundary considered:** None of the kept boundaries; it only bounds daemon memory
- **Proposed:** Treat it as a memory bound, set it high, and say how to close an abandoned Panel.
- **Sources:** 086/9#6

## The spec gate and the current set

### T-113. An approved spec is demanded for software in an outside project during a host session (the text in force today).

Rule: GATE-1

- **Why it may be theater:** It is advice only. Nothing enforces it, and it makes an agent refuse or detour where the host's own tool would not.
- **Boundary considered:** Spec status and ratification: not touched, because outside work needs no Delphi approval record. Delphi's own repository stays gated by CI, the trailer and the merge flow.
- **Proposed:** Put the already approved opt-in into force (GATE-14 to GATE-34).
- **Sources:** 070/2#3, 070/10#7, 070/10#11

### T-114. A builder run that Delphi dispatches on software is refused with no spec.

Rule: GATE-3

- **Why it may be theater:** The daemon guard is not built, so the check cannot stop what it claims to stop. For an outside project, it would also hold back work the operator directs.
- **Boundary considered:** Unattended work and spec status: both may apply to dispatched builds in Delphi's own repository. Neither clearly applies to an attended build the operator directs in an outside project.
- **Proposed:** The operator decides whether to build the guard for Delphi's repository and unattended builds, and whether an attended, operator-directed outside build should need a spec. Until then do not call it enforced.
- **Sources:** 070/6#8, 070/10#10, 070/10#41, 070/10#54

### T-115. The identity walk, registry field, lock-state table and 11 checks that decide whether an advice sentence appears.

Rule: GATE-17

- **Why it may be theater:** The sources say the strings are advice and that Delphi's repository is enforced elsewhere. The machinery guards wording, not an action, and has an accepted gap.
- **Boundary considered:** Delphi's own spec gate: held by CI, the merge flow and the trailer, none of which reads this.
- **Proposed:** Consider a simpler form: show the rule in Delphi's repository (root commit match) and in ratified opt-ins, and otherwise show the ungated sentence, which already says that Delphi's repository keeps its rule.
- **Sources:** 070/10#14, 070/10#19, 070/10#24, 070/10#25

## Writing and approving a spec

### T-116. Draft: the operator's words must contain a fixed clause with 16-character hex digests, in a sentence with no negation word, for a ruling, a Panel or a waiver

Rule: APPR-76

- **Why it may be theater:** It makes the operator recite a machine string to approve. An agent able to write invented words can also write the printed clause, so it adds friction for the honest operator and does not stop the actor it is aimed at; the source keeps that residual gap.
- **Boundary considered:** Spec status and ratification
- **Proposed:** Keep the digests as fields the session fills and the verifier compares. Keep said as the operator's free words. Check negation when writing the entry, not with a word list.
- **Sources:** 153/13.2#14, 153/13.2#18, 153/13.2#19, 153/13.2#35, 153/13.6#5

### T-117. A Panel the operator approved still fails unless why_unavailable names a listed reason

Rule: APPR-58

- **Why it may be theater:** If the operator prefers a Panel while a foreign family is available, the check refuses the operator's own choice, although the operator may waive all review with no reason. The stricter path is thus applied to the choice that keeps more evidence.
- **Boundary considered:** Spec status; other families' tokens
- **Proposed:** Record why_unavailable when there is one, and let the operator's words carry the Panel without it.
- **Sources:** 153/3.4#3, 153/1#8, 153/1#9

### T-118. Adding a model to the family table needs the operator at a terminal

Rule: APPR-69

- **Why it may be theater:** Every new model family or id stops routine upkeep, and new served ids are unknown, so reads do not count until then. The source accepts this price.
- **Boundary considered:** Spec status: a wrong mapping could make a same-family read count
- **Proposed:** Keep the verifier's source gated. Consider letting additions to the table merge on the operator's words in chat, gating only changes to existing mappings.
- **Sources:** 153/3.6#6, 153/14#12

### T-119. author_family is declared by the session whose read is being judged

Rule: APPR-37

- **Why it may be theater:** A wrong declaration passes, so the comparison cannot stop a mislabelled author. The source says so and leans on asking_family, which is itself host-declared today.
- **Boundary considered:** Spec status
- **Proposed:** Keep it as hygiene and never describe it as proof.
- **Sources:** 153/2#3, 153/2#5, 153/7#3, 153/14#23

## Red-team reads and cross-family review

### T-120. Refusal (`uncommitted`) of a pointer to a file with uncommitted changes when the seat has read tools

Rule: READ-38

- **Why it may be theater:** The operator's host can show the same bytes to another model without asking, and a toolless ask accepts them. For a plain advisory question the refusal only forces a work-in-progress commit.
- **Boundary considered:** What leaves the machine (the secret list and redactor still apply) and records later trusted (only a required review needs committed text)
- **Proposed:** Keep it for reviews. For plain questions, send the filtered live bytes and record their hash.
- **Sources:** 135/21#18, 135/21#119

### T-121. With no OS sandbox, the operator's own configured review commands do not run

Rule: READ-70

- **Why it may be theater:** The host runs the same test command on the same branch without asking.
- **Boundary considered:** Unattended work and input that is not the operator's: the branch may hold code from others and nobody watches the run. This may justify it.
- **Proposed:** Keep it for commands the seat requests. Ask the operator whether their own configured commands may run unsandboxed on a branch of their own.
- **Sources:** 135/6.2#4

### T-122. At 40 accepted entries or 16 KiB, a risk the operator has accepted is not recorded and its finding keeps coming back

Rule: READ-100

- **Why it may be theater:** It overrides a decision the operator just made, to keep a file short.
- **Boundary considered:** Records later reloaded: the cap limits size, not trust
- **Proposed:** Record the entry and let lint warn over the cap.
- **Sources:** 124/22.2#12

### T-123. The approval check counts no record with a host-declared family, which today is every record

Rule: READ-62

- **Why it may be theater:** It cannot tell an honest read from a misdeclared one, so it blocks both and leaves the operator's waiver as the usual route. The cross-family requirement then has no code path that satisfies it.
- **Boundary considered:** Spec status, a kept boundary, so refusing is legitimate; the concern is that it always refuses
- **Proposed:** Do not build this check before the operator has a checked way to rule on a record, or before the family is derived from the connection.
- **Sources:** 153/12.2#26, 153/12.6#9

## Merging to main

### T-124. The red-team marker comment required for a slice-quote merge

Rule: MERGE-120

- **Why it may be theater:** The check cannot show that a read happened: the merging agent can post the marker itself with the same credential. The source says so.
- **Boundary considered:** Delphi's own merges, and review evidence
- **Proposed:** Keep it as a visible record, and make it a real check by binding it to a seat receipt for the diff hash as already agreed
- **Sources:** 094/22.4#7, 094/22.12#8

### T-125. The same words are refused for ever after a slice quote expires or reaches its cap

Rule: MERGE-123

- **Why it may be theater:** An operator who honestly says the same sentence again is refused until they change a word. The check does not stop a dishonest caller, who can alter the text because the quote is self-attested.
- **Boundary considered:** Merges, and replay of an old approval
- **Proposed:** Let a fresh operator turn open a new entry, for example keyed by a turn id or date the command records
- **Sources:** 094/22.5#7, 094/22.8#7

### T-126. --operator-said as an approval

Rule: MERGE-34

- **Why it may be theater:** The command cannot tell the operator's words from an agent's invention, so it cannot stop an agent merging on its own.
- **Boundary considered:** Delphi's own merges: a kept boundary, and the source states the limit openly
- **Proposed:** Keep it as a labelled record; do not add further quote parsing in the belief that it is a control
- **Sources:** 094/3.2#6, 094/5#3, 094/5#5

### T-127. The deny rule for gh pr merge

Rule: MERGE-3

- **Why it may be theater:** It stops one command spelling in one host; the same credential merges through gh api or another tool
- **Boundary considered:** Delphi's own merges
- **Proposed:** Keep it only as the described convention
- **Sources:** 094/3.8#2, 094/5#4

### T-128. refresh refuses a gate-changing pull request

Rule: MERGE-57

- **Why it may be theater:** Refresh only pushes a merge commit that is checked for widening, and never merges. The operator can do the same with gh pr update-branch, and the merge still needs the terminal and the whole diff.
- **Boundary considered:** Merges: the terminal approval guards them already
- **Proposed:** Consider allowing it when the operator runs it by hand, still refusing conflicts on gate paths
- **Sources:** 094/11.3#4, 094/11.6#6

## Claims, preflight, finish and the tracker

### T-129. The stop check refuses a builder subagent's first stop when tracker, trailer or gates are missing

Rule: CLAIM-125

- **Why it may be theater:** It blocks a stop that the host would allow without asking, and nothing downstream trusts the result; CI and preflight find the same gaps. It also asks for full gates again when a builder stops for a good reason.
- **Boundary considered:** Merges: not guarded, because no gate, merge or check reads a receipt or stops.jsonl
- **Proposed:** Low concern: it yields after one refusal, fails open and has a switch. Keep it only if stops.jsonl shows that builders finish after a refusal; else make it advice.
- **Sources:** 135/16.4#8, 135/16.4#11, 135/16.4#12

### T-130. More than 10 code conflicts is a hard stop that hands the work to the operator

Rule: CLAIM-97

- **Why it may be theater:** A fixed count is a cap on ordinary work on the author's own branch, where nothing is pushed without --push. The host would let the agent carry on.
- **Boundary considered:** Merges and gate paths: the gate-path half is justified; the count half guards neither
- **Proposed:** Keep the hard stop for gate paths. Turn the count into advice.
- **Sources:** 135/15.3#14

### T-131. The amendment approval check looks only at slice ids that start with `A<n>-`

Rule: CLAIM-13

- **Why it may be theater:** It cannot stop what it claims to stop when a draft amendment names its slices without the prefix, as 135-A1 (P1) and 135-A2 (B1, T1) did. Those pass on the parent spec's approval alone.
- **Boundary considered:** Spec status: a kept boundary, so the aim is right
- **Proposed:** Require the prefix for new amendment slices by lint, or look the slice up in the amendment's own slice table.
- **Sources:** 135/22.8#2, 135/22.8#14

## Sharing one machine: builds, lanes and worktrees

### T-132. An agent on a host with no passing row in the attribution record runs no build, even when `slot take` succeeds and its host allows cargo.

Rule: MACH-91

- **Why it may be theater:** It blocks work the operator directs that the host would allow, in order to protect the accuracy of a count the sources themselves call advisory, with under-counting 'not a safety failure' (135/23#80). In code only `claude` has a passing row, so Copilot, agy and Codex sessions are told never to build.
- **Boundary considered:** None of the kept boundaries. The resource at stake is CPU, and the band still governs uncounted load.
- **Proposed:** Let such a host build under its slot, with a note that its cargo may be uncounted.
- **Sources:** 135/23.2.4#14, 135/23.5#26, 135/23#80

### T-133. `no session root` refuses the slot, and the skill then forbids building at all.

Rule: MACH-92

- **Why it may be theater:** The same block for a host whose process name is not on a fixed list. The operator's host allows the command.
- **Boundary considered:** None. Failing closed keeps ownership of the record honest, but forbidding the build does not follow from it.
- **Proposed:** Keep refusing the record; let the agent build when the band is `build`, saying the build is unrecorded.
- **Sources:** 135/23.2.4#15, 135/23.2.7#16, 135/23.7#23

### T-134. An agent may never use `--force` or `--no-slot`, or start cargo outside the `build` band or without a slot, with no exception for the operator's own instruction.

Rule: MACH-86

- **Why it may be theater:** When the operator says 'run the tests now', the host would run them without asking. As written, the skill tells the agent to wait or switch queues.
- **Boundary considered:** Not Delphi's approvals, taint or spend; only shared CPU. The limit itself is a reasonable default between sessions.
- **Proposed:** Keep the default and add: the operator's word in the session overrides it, using `--force`.
- **Sources:** 135/23.2.7#18, 135/23.2.7#23, 135/23.2.3#16

### T-135. `--no-slot` is refused inside a Delphi seat.

Rule: MACH-102

- **Why it may be theater:** It cannot stop what it claims to stop: the sources say a host session's shell is not a seat, and `slot take --force` is not refused in a seat.
- **Boundary considered:** Unattended work: a seat may run with no operator present. But the harm is load, not reach.
- **Proposed:** Low priority. Keep it as hygiene or drop it.
- **Sources:** 135/23.2.5#17, 135/23.2.5#18

## Running a piece of research

### T-136. An Amber card on every request_research from an inside agent, which no permission mode approves

Rule: RES-131

- **Why it may be theater:** The tool is for when the operator asks in chat for a subject to be looked up, so the card asks for what was just asked. A host's request raises no card at all (066/6#7), and the job is read-only, cleaned and bounded.
- **Boundary considered:** What leaves the machine (the topic goes to a search engine) and input that is not the operator's (a tainted agent could ask on its own).
- **Proposed:** Ask the operator whether an untainted span answering the operator's own turn may start the job without a card, keeping the card for a tainted or operator-absent span.
- **Sources:** 058/20#3, 066/6#7, 112/1.1#4

### T-137. record_research is refused past 40 claims, 40 sources or 10 calls per session per hour

Rule: RES-77

- **Why it may be theater:** It refuses work the operator directed in the host and loses research already done. The host could write the same text to a file and ingest it.
- **Boundary considered:** Records later trusted or reloaded: everything stored is `noted` and untrusted, so the cap bounds volume and not trust.
- **Proposed:** Keep the per-call size as input hygiene; consider dropping the hourly cap or turning it into a notice.
- **Sources:** 113/2#8

### T-138. At most 10 results a query and 12 queries a run in research_feed

Rule: RES-64

- **Why it may be theater:** A cap on the host's own searches. The daemon's fetches are already bounded by the step budget.
- **Boundary considered:** What leaves the machine: off-list addresses are not fetched in any case.
- **Proposed:** Keep the cap on results as input hygiene; review the cap on queries.
- **Sources:** 119/2.1#6

### T-139. A fed off-list address is never fetched by the daemon on a host's word

Rule: RES-65

- **Why it may be theater:** The host can fetch the same address with its own tool, so the rule does not stop the request, only the daemon's own verified capture of the page.
- **Boundary considered:** What leaves the machine and input that is not the operator's: a host that read hostile text could steer the daemon to an address that carries data. This is a kept boundary, so the entry is only a question of value.
- **Proposed:** Keep unless the red-team finds the host path makes it moot; then consider fetching under the existing per-host and per-run caps.
- **Sources:** 119/2.1#9, 119/13.1#5

## Reaching sources: connectors, triage and failed fetches

### T-140. Every host WebFetch is denied when the source list and its snapshot are both lost

Rule: SRC-111

- **Why it may be theater:** The host can still fetch with curl in Bash, so the block mostly costs the operator. The source itself makes this argument against the earlier deny-all rule.
- **Boundary considered:** None clearly: the host's own fetch is under the host's permissions, and Delphi's own paths stay fail-closed separately. The operator chose this option on 2026-12-18.
- **Proposed:** Ask the operator whether a warning in the brief is enough. Not to be removed without their word.
- **Sources:** 098/22.1#9, 098/22.1#18, 098/22.1#2

### T-141. The hook denies a WebFetch of a host the operator rejected

Rule: SRC-115

- **Why it may be theater:** It cannot stop curl in Bash, and it is advice only in other hosts, so the reject is not really enforced in a host
- **Boundary considered:** It carries out the operator's own reject and states its limits; it asks nothing
- **Proposed:** Keep as a convenience, described as such and not as a security control
- **Sources:** 098/20.11#20, 098/20.11#25, 098/20.11#27

### T-142. Edit and Bash are denied to the scout while Write is allowed

Rule: SRC-19

- **Why it may be theater:** Write can replace a whole file, so denying Edit does not stop file changes
- **Boundary considered:** None: the host's permissions govern writes. The list is the operator's own choice.
- **Proposed:** Describe the list as shaping the role, not as protection
- **Sources:** 126/3.2#2, 126/3.2#4

### T-143. A card on which the operator ticks each URL the scout named and no search returned, up to 10

Rule: SRC-69

- **Why it may be theater:** In a host the scout's own WebFetch may reach the same URL under the host's permissions, so the card binds only Delphi's daemon
- **Boundary considered:** What leaves the machine: a model-written URL can carry private text, and a daemon run may be unattended
- **Proposed:** Keep for daemon runs. Ask whether an attended host session should simply use the host's fetch.
- **Sources:** 098/20.10#20, 098/20.2#2

### T-144. In list mode, the default, the app cannot write trust or reject; the operator must go to a terminal

Rule: SRC-92

- **Why it may be theater:** The app is the operator's main interface and may write the same change in cards mode, so the difference guards nothing
- **Boundary considered:** Promotion of trust: kept in cards mode by a bound app answer
- **Proposed:** Build the app's list-mode write with its own grant row
- **Sources:** 098/22.2#5, 098/22.2#8

### T-145. delphi chat answers 'not now' only and prints a command for trust and reject

Rule: SRC-90

- **Why it may be theater:** The stated threat is a same-user process that holds the console token. Such a process could also drive delphi sources through a pseudo-terminal, so the restriction does not stop it.
- **Boundary considered:** Promotion of trust by input that is not the operator's. The operator chose 'Show + command'.
- **Proposed:** Put it to the operator again under the later same-user reasoning of 098/22.2#5
- **Sources:** 098/20.3#27, 098/20.3#28, 098/20.3#29

## The validator and the confidence ladder

### T-146. Per-entry `/validate ratify` before held research is even searchable

Rule: VALID-212

- **Why it may be theater:** The operator asked for the research. The result still reads 'noted, not validated', and search would show only a pointer, so ratifying changes no trust; it only lets the operator's own material be found.
- **Boundary considered:** Taint and promotion of trust; records later reloaded. Neither is relaxed by indexing at the research tier, because opening an item still taints.
- **Proposed:** Index held pages as noted and keep discard. Ask the operator.
- **Sources:** 058/14#2, 058/14#3, 058/14#4, 058/14#7

### T-147. The 15% mission cap, 20-claim cap and 5-fetch cap also apply to validation the operator directs

Rule: VALID-161

- **Why it may be theater:** A host tool would keep checking when asked. Past the cap the operator must run `delphi validation more` with a reason, repeatedly, 50,000 tokens at a time.
- **Boundary considered:** Unattended work, and other families' tokens. Both justify the background cap and a cap on scout requests, not a cap on checks the operator asks for in the turn.
- **Proposed:** Keep the caps for background and scout requests; for operator-directed checks show the spend instead.
- **Sources:** 040/20.1#2, 040/20.1#5, 040/20.3#2, 040/25#12, 040/25#14

### T-148. Typing the exact word `ratify` or `force ratify` after already giving a reason

Rule: VALID-174

- **Why it may be theater:** It confirms an act the operator has just requested with a reason; the terminal path has no such step in the text.
- **Boundary considered:** Promotion of trust and unattended work: raising the mode does need the operator's own act. The typed word is a second confirmation of the same act.
- **Proposed:** Keep the operator-only raise and the reason; let one confirmation be enough.
- **Sources:** 040/25#16

### T-149. Direct reads of `context/facts/**` denied to agents so that the reader list is complete

Rule: VALID-83

- **Why it may be theater:** It cannot do what it claims against a host agent or a seat's native file tools, which read the files freely. The list is then still a lower bound.
- **Boundary considered:** Records later trusted. The denial works for agents with only Delphi's tools.
- **Proposed:** Keep the denial for Delphi's own tools, but say that the reader list covers only reads through Delphi.
- **Sources:** 040/15.2#8, 040/23.4#2

### T-150. Refusal of `tier-*`, `score`, `more` and `unquarantine` inside an agent seat

Rule: VALID-198

- **Why it may be theater:** A host agent with the operator's shell can run the same command outside a seat; the sources admit this for `score` and `restore` only.
- **Boundary considered:** Promotion of trust. As a broker boundary it holds for agents with only Delphi's tools.
- **Proposed:** Keep, and state the same limit for every one of these commands. For read-only commands such as tier-report, consider dropping the refusal.
- **Sources:** 100/7.1#3, 100/7.3#7, 100/10#8, 040/23.7#4, 040/25#5, 040/25#14

## The library: sources, captures and pictures

### T-151. The app refuses to copy, print or export a held source's text past the bound

Rule: LIB-120

- **Why it may be theater:** The operator can open the same page in a browser and copy it, or read source.md on disk. Copying or printing on the operator's own machine sends nothing out, and a view that shows text cannot stop it being copied.
- **Boundary considered:** What leaves the machine: a copy or a print does not. A client off this machine is a separate rule and stays.
- **Proposed:** Keep the notice that the text is held and drop the copy and print refusals.
- **Sources:** 142/2.5#7, 142/5#10

### T-152. A document or deck, or a page written to a local file outside the library, is refused when it quotes too much held text

Rule: LIB-120

- **Why it may be theater:** It is work the operator directs that writes a local file. The host's own tools would write it without asking.
- **Boundary considered:** What leaves the machine: writing a local file does not. The exits that send it (push, bundle, export) have their own checks.
- **Proposed:** Warn at write time and refuse only at the sending exits.
- **Sources:** 142/2.5#7

### T-153. An excerpt over 4 KiB, or past 10% or 16 KiB of a restricted source, is refused

Rule: LIB-46

- **Why it may be theater:** By default the whole text of the same source is already kept on this machine, so the limit protects nothing locally and cannot stop the reassembly it names.
- **Boundary considered:** What leaves the machine: LIB-118 already bounds that.
- **Proposed:** Remove the storage limits and keep the bounds at the exits.
- **Sources:** 055/3.1#7, 055/12#4, 055/13#3

### T-154. bundle package asks for a typed confirmation at a terminal, with no --yes, and refuses an agent process

Rule: LIB-126

- **Why it may be theater:** Packaging writes a local file. The source itself says the refusal does not hold against a process with the operator's reach.
- **Boundary considered:** What leaves the machine: publish, the store upload and a mirror write do, and package does not.
- **Proposed:** Keep the confirmation at publish, upload and mirror. Let package only print the warnings.
- **Sources:** 055/11.1#4

### T-155. Passing the job limits in a backfill the operator started needs a typed confirmation, and nothing passes the ceiling

Rule: LIB-80

- **Why it may be theater:** The operator started the job, was shown the spend first, and spends the operator's own model tokens.
- **Boundary considered:** Unattended work and other families' tokens: neither applies to a command run by hand on the operator's own route.
- **Proposed:** Print the spend and let a flag stand for the yes. Keep the limits for idle work.
- **Sources:** 142/2.7#3, 142/5#29

### T-156. Hourly caps on sources and bytes handed over, by one session and by all sessions together

Rule: LIB-42

- **Why it may be theater:** They cap research the operator directs. The rule that a host capture cannot evict text in use, with the cache cap, already prevents the harm they were added for.
- **Boundary considered:** Records later reloaded, and input that is not the operator's: the text is stored untrusted with or without the caps.
- **Proposed:** Keep the per-item sizes and the cache-full refusal. Drop the hourly caps, or make them a notice.
- **Sources:** 142/2.2#16, 142/8#13

### T-157. A handed file must lie in the project or handover folder

Rule: LIB-34

- **Why it may be theater:** A host with a shell can copy any file into either folder, or pass its text, so the rule cannot stop an unwanted file from being handed over.
- **Boundary considered:** Records later reloaded: the daemon reading arbitrary paths for a caller that has only Delphi's tools is a real broker boundary, and the descriptor check is hygiene.
- **Proposed:** Keep it, and describe it as a limit on what the daemon opens for others, not on what the host can hand over.
- **Sources:** 142/2.2#4, 142/3#4

## Pages: search, summary and topic pages

### T-158. `delphi pages replay-failed` is refused inside an agent seat

Rule: PAGE-128

- **Why it may be theater:** It writes no page, changes no record and, under the later text, calls no model. An agent working for the operator could read the same logged drafts with its host's own tools.
- **Boundary considered:** Records later trusted, other families' tokens: neither applies to a read-only estimate
- **Proposed:** Remove the refusal.
- **Sources:** 144/11#8, 144/11#11

### T-159. The daily page limit also counts pages the operator asks for by searching

Rule: PAGE-56

- **Why it may be theater:** The operator's own host would write such a page without a limit. A cap is useful for builds nobody asked for.
- **Boundary considered:** Unattended work: applies only to idle and queued builds
- **Proposed:** Count and show operator-directed pages, and limit only unrequested ones.
- **Sources:** 057/6#2

### T-160. The weekly page budget and the daily limit are applied by one function to every page build

Rule: PAGE-112

- **Why it may be theater:** The text does not exempt a build the operator asks for with `delphi pages rebuild`, although the switches do not bind it.
- **Boundary considered:** Unattended work; the operator's own tokens are the operator's to spend
- **Proposed:** Say that a requested build runs past the budget with a notice.
- **Sources:** 139/2.3#9, 144/2.7#15

### T-161. Follow-up, research and rebuild from a page only put a command on the clipboard

Rule: PAGE-170

- **Why it may be theater:** The operator is at the app and directs the work; copying a command to a terminal protects nothing.
- **Boundary considered:** The app's grants, covered by the request grant
- **Proposed:** Make the buttons the rule and drop the clipboard path once the request grant is the normal state.
- **Sources:** 117/6#3, 117/6#4

### T-162. At most 2,000 summary pages in a workspace

Rule: PAGE-148

- **Why it may be theater:** It replaced a cap on agent proposals but also stops the operator's own import, which is otherwise said never to block.
- **Boundary considered:** Records later reloaded: import already labels them; flooding comes from proposals, not from the operator
- **Proposed:** Apply the cap to agent proposals only.
- **Sources:** 068/9#9, 068/2#8

## Search and retrieval

### T-163. `[library.pages] per_day` cap and budget on a new page that the operator's own search starts

Rule: RETR-101

- **Why it may be theater:** The operator directed the search; a host tool would write the page without a daily cap.
- **Boundary considered:** unattended work: the page starts on submit without a separate request, so tokens are spent the operator may not have meant to spend
- **Proposed:** Keep a cap only on pages that start automatically; an explicit request for a page should pass.
- **Sources:** 064/8#2

### T-164. Refusal of executable extensions, execute bits, and config and manifest names in `scratch/`

Rule: RETR-109

- **Why it may be theater:** A host tool writes a script into a scratch folder when asked, without a card. An operator who asks for a throwaway script there is refused.
- **Boundary considered:** input that is not the operator's: an agent could plant a file that later runs
- **Proposed:** Make these ordinary writes at the ordinary tier when the operator's own turn asks; keep the refusal of symlinks, hard links and path escapes, which is hygiene.
- **Sources:** 064/6#3

### T-165. `research_sharing` is a config key an agent may not write

Rule: RETR-81

- **Why it may be theater:** A host agent with the operator's reach can edit the file from its shell, so the check stops only Delphi's own tools. The sources themselves say a host can read files directly.
- **Boundary considered:** what leaves the machine: the host's model sees shared research
- **Proposed:** Keep it for Delphi's own agents and state the limit in the rule, as RETR-99 does for the terminal default.
- **Sources:** 115/8#2, 109/13.1#4

### T-166. Results from the operator's other projects that contain a privacy identifier are withheld from the operator's own session

Rule: RETR-84

- **Why it may be theater:** The text belongs to the operator, and a host tool that reads the file would show it.
- **Boundary considered:** what leaves the machine: the result goes to the host's model provider
- **Proposed:** Consider a label and the private-read mark, as for internal-source claims, with the check at the exits instead of the read.
- **Sources:** 115/3#7, 115/2#8

## Agent memory

### T-167. A red-team read of every operator-scope change before it is offered for ratification

Rule: MEM-18

- **Why it may be theater:** It puts a model review before a personal rule the operator asks for, and the operator can edit the same rule directly with delphi customize
- **Boundary considered:** records later reloaded; the operator's own act already ratifies them
- **Proposed:** Drop it for operator-authored and operator-kept text; keep it, if at all, for team files and overrides an agent proposes
- **Sources:** 004/5.2#15

### T-168. A deterministic linter claims that no rule text, profile or override body can relax governance

Rule: MEM-17

- **Why it may be theater:** It matches references to controls, so a paraphrase passes, and it can refuse honest rules that mention approvals. The real controls are in code, not in prompts
- **Boundary considered:** Delphi's own approvals; records later reloaded
- **Proposed:** Keep as a lint that warns the operator, and state that the enforcement is in the code gates
- **Sources:** 004/5.2#15, 004/6#10, 004/6#16

### T-169. A typed yes, --yes refused, to promote one named lesson

Rule: MEM-37

- **Why it may be theater:** The operator already ratified the text and names the exact rule in the command; delphi learn teach writes a new lesson with no yes at all
- **Boundary considered:** records later reloaded; the text is already ratified and no outside text enters
- **Proposed:** Keep the command terminal-only, show the rule and write; drop the second confirmation or accept --yes
- **Sources:** 006/7.2#10, 006/7.2#11, 006/7.2#15

### T-170. Refusing to promote a rule that contains $HOME, ~/ or a project root

Rule: MEM-37

- **Why it may be theater:** Operator scope never leaves the machine, so the path leaks nothing, and the operator may want such a rule everywhere
- **Boundary considered:** what leaves the machine
- **Proposed:** Warn that the rule names a path, and let the operator go on
- **Sources:** 006/7.2#12, 006/7.4#10

### T-171. One typed yes for each missing file, --yes refused, to write release bytes

Rule: MEM-41

- **Why it may be theater:** The operator ran the repair, the bytes are checked release content, and the install already trusts them
- **Boundary considered:** records later reloaded; the bytes are already trusted at release level
- **Proposed:** One question listing all the files and their rules, or accept --yes; keep the byte check and the terminal requirement
- **Sources:** 006/7.2#19, 006/7.2#20, 006/7.4#11

### T-172. A typed yes for each retired role's file before archiving

Rule: MEM-48

- **Why it may be theater:** The archive only moves files no role loads, keeps the bytes and is audited
- **Boundary considered:** records later reloaded; archiving takes text out of use
- **Proposed:** One confirmation for all of them, or none, with a printed list
- **Sources:** 006/7.2#28

### T-173. The 26th rule is refused even when the operator directs it

Rule: MEM-12

- **Why it may be theater:** It is a cap on the operator's own work; the prompt is already bounded by the 12 KB budget and trimming
- **Boundary considered:** none; it protects prompt size and quality, not trust
- **Proposed:** Keep the limit for proposals; for the operator's own keep, warn and name what would be trimmed
- **Sources:** 004/2.2#4, 108/3#5, 006/7.2#15

### T-174. An override may never widen a role's permissions

Rule: MEM-59

- **Why it may be theater:** The operator cannot give their own role a wider scope, although the host tool would allow it
- **Boundary considered:** merges and unattended work; the stated reason (code changed outside the isolated build, a waiver silent in every workspace) touches both
- **Proposed:** Keep it for inside, unattended runs; consider an explicit workspace-only grant the operator ratifies
- **Sources:** 004/5.3#4, 004/5.3#5

### T-175. At most 10 verify_source calls a task

Rule: MEM-119

- **Why it may be theater:** It caps checking work the operator directs, and each address off the trusted list already raises a card
- **Boundary considered:** what leaves the machine is covered by the card and the address guard
- **Proposed:** Make it a config default, or drop it for attended work
- **Sources:** 116/8.2#3

## Learning and teaching

### T-176. `delphi customize note` needs a terminal and a typed `yes`

Rule: LEARN-39a

- **Why it may be theater:** The operator has just typed the note, and a staged note never loads into a prompt. Any agent can stage a note through the `note` tool without being asked anything
- **Boundary considered:** Records later trusted or reloaded: the note is L5 at its source but still needs a separate accept
- **Proposed:** Drop the typed yes for `note`
- **Sources:** 031/7.1#59

### T-177. `delphi teach` needs a typed `yes` with no way to skip it

Rule: LEARN-50

- **Why it may be theater:** `delphi learn teach` stores the same kind of operator-typed text with no yes (LEARN-51), so in workspace scope the confirmation protects nothing the other command does not already allow
- **Boundary considered:** Records later reloaded. Operator scope reaches every workspace, which is a reason to keep the yes there
- **Proposed:** Merge the two commands: accepted on creation in workspace scope, typed yes only for --scope operator
- **Sources:** 129/5.1#3, 129/5.1#5, 129/16#2

### T-178. Terminal and typed `yes` on `delphi retro accept`, described as stopping a script or an agent's shell

Rule: LEARN-37

- **Why it may be theater:** The source itself notes that a host agent or a seat's native shell can drive a terminal and type yes, so it cannot stop what the older sentence claims
- **Boundary considered:** Delphi's own approvals and records later loaded: it does hold for agents that have only Delphi's tools, so the gate has a use
- **Proposed:** Keep it, described only as LEARN-39b does
- **Sources:** 031/7.1#43, 031/7.1#61

### T-179. `delphi retro reject` needs a terminal and a typed `yes`

Rule: LEARN-37

- **Why it may be theater:** Rejecting loads nothing and raises no trust, and the event stays in the log
- **Boundary considered:** Delphi's own approvals: an agent could hide a proposal from the operator, but it would need the operator's reach to do so
- **Proposed:** Consider dropping the typed yes for reject
- **Sources:** 031/7.1#43

### T-180. Skills and rules cannot be accepted in the app

Rule: LEARN-62

- **Why it may be theater:** The operator directs it, and the app already accepts always-loaded lessons under the same grant
- **Boundary considered:** Records later loaded, and the spread of the app key's reach; the source gives no reason
- **Proposed:** Remove for rules, which 138b C2 appears to have done; keep for skills only with a stated reason
- **Sources:** 129/6#8

## Experiments, benchmarks and the golden set

### T-181. build is refused inside an agent seat, --real-only included

Rule: EVAL-105

- **Why it may be theater:** build --real-only calls no model, sends nothing, and writes only a draft that counts for nothing until the operator accepts it. The operator may well ask an agent to build it.
- **Boundary considered:** Records later trusted: the acceptance step guards that, not the build. Synthetic builds call a model, which is a separate case.
- **Proposed:** Allow build --real-only in a seat the operator directs; keep accept for the operator.
- **Sources:** 140/2.3#3, 140/5#4

### T-182. the synthetic build asks before it sends (on another install by the text; always, as a y/N prompt, in kb_eval.rs)

Rule: EVAL-100

- **Why it may be theater:** The operator typed the command at a terminal, and the model is one they configured. The host tool would not ask again.
- **Boundary considered:** What leaves the machine: the operator ruled that a configured model route is not a leak. On a different install that ruling was not made, so the question there may still inform.
- **Proposed:** Keep the printed line with the model and cost; drop the y/N on installs where the ruling holds, or add --yes.
- **Sources:** 140/3#2, 140/2.1#10

### T-183. train run needs a dollar budget or an explicit --no-session-cap

Rule: EVAL-50

- **Why it may be theater:** It caps work the operator starts. Dollars do not measure subscription seats at all, so there the cap does not bind on what is really spent.
- **Boundary considered:** Unattended work: a long study does run with nobody watching, which supports the per-case cap and timeout, not a second total in dollars.
- **Proposed:** Keep the per-case cap and the timeout, in tokens; make the session total optional.
- **Sources:** 037/8#2, 037/8#5, 037/12#37

### T-184. the operator's verification stamp on a truth pack

Rule: EVAL-42

- **Why it may be theater:** The verify command takes any name through --by, and a hand-written stamp with no fingerprint still counts. So it cannot prove that the operator reviewed the pack, nor that the pack is unchanged since.
- **Boundary considered:** Records later trusted.
- **Proposed:** Refuse a stamp with no fingerprint. Say plainly that the name is a statement, not a proof, or take the stamp only at the operator's terminal.
- **Sources:** 037/12#46

### T-185. a judge never scores its own model

Rule: EVAL-60

- **Why it may be theater:** A judge with no declared models cannot be checked and is allowed, so the rule does not hold exactly where nothing is known.
- **Boundary considered:** None: this is measurement quality.
- **Proposed:** Require expect_models for a judge, or mark its verdicts unchecked in the report.
- **Sources:** 037/12#23

### T-186. eval_waived in the tracker file

Rule: EVAL-116

- **Why it may be theater:** The session that made the change writes its own waiver, so the before-and-after rule holds only as long as someone reads the reason.
- **Boundary considered:** Merges: the operator still merges and sees the reason in the body.
- **Proposed:** Keep it as advice and do not describe the rule as enforced.
- **Sources:** 140/2.4#4, 140/6.1#5

## Records of work, artifacts and documents

### T-187. Exporting any host artifact from the app is refused until the operator clears its marks one by one with a terminal command.

Rule: WORK-48

- **Why it may be theater:** Every host artifact starts with every mark, so this blocks ordinary work: the operator cannot export a deck they just had made. The same file is in the project folder, where the operator or the host can copy or send it without asking, so the refusal does not stop the text from leaving.
- **Boundary considered:** What leaves the machine.
- **Proposed:** Keep the label and the held-source check. For an artifact whose label_reason is inputs_unknown alone, let the operator's own export action in the app proceed with the label shown.
- **Sources:** 070/9.4#5, 070/9.4#11, 070/9.8#10

### T-188. A file with active content (a PDF with /OpenAction, an RTF with an object, a document with an external template) is refused a copy in the store.

Rule: WORK-70

- **Why it may be theater:** The store is daemon-only and runs nothing, so holding the bytes is harmless; the risk is in the preview, which has its own frame. The refusal loses the operator's work, and many ordinary PDFs would fail.
- **Boundary considered:** Records later trusted or reloaded; the copy enters no prompt and no index.
- **Proposed:** Keep the bytes with a mark such as active_content and refuse only the preview. This would also remove most of the ZIP and PDF parsing.
- **Sources:** 070/9.2#17, 070/9.2#18, 070/9.15#2, 070/9.8#4, 070/9.10#10

### T-189. Any http(s) link in a generated page's href is refused.

Rule: WORK-167

- **Why it may be theater:** An operator who asks for a report or deck with links to its sources cannot have them. A link sends nothing until a person clicks it, and the host's own tool would write the page without asking.
- **Boundary considered:** What leaves the machine: real for resources that load by themselves and for URLs an agent builds after reading untrusted text.
- **Proposed:** Keep the refusal for anything that loads by itself. Allow plain a href links with the address visible, at least when the span is not tainted.
- **Sources:** 095/7.3#3

### T-190. The Content-Security-Policy tag is said to guarantee that a linter bypass cannot reach the network.

Rule: WORK-170

- **Why it may be theater:** The policy allows inline script and has no control over top-level navigation, so script that sets location to an address with data in it would still send that data. The linter's list does not name navigation either. The check cannot stop all of what it claims.
- **Boundary considered:** What leaves the machine.
- **Proposed:** Add script-driven navigation, window.open and form submission to the linter's list and correct the claim, or drop free-form script and allow only the audited runtime with a hash-based script-src.
- **Sources:** 095/7.3#3, 095/7.3#6

### T-191. A chart type judged wrong for its data, and every dual axis, is refused.

Rule: WORK-176

- **Why it may be theater:** If the operator directly asks for that chart, the host's own tool would draw it. This is a judgement of quality, not of safety.
- **Boundary considered:** None applies.
- **Proposed:** Keep the refusal as the default for the agent's own choice, with the better type named. Allow an explicit override that is noted on the chart, as y_zero: false already is.
- **Sources:** 095/8.2#2, 095/8.2#6

## Projects: identity, scaffold, moves and resolution

### T-192. `project init` asks `[y/N]` before creating the scaffold

Rule: PROJ-29

- **Why it may be theater:** The operator typed the command that creates it. A host tool would create these folders without asking. Existing files are preserved in any case.
- **Boundary considered:** None of the kept boundaries: no approval, trust, egress or credential is involved.
- **Proposed:** Print the paths and create them; keep `--yes` as a harmless flag.
- **Sources:** 058/5#6

### T-193. `delphi relink` refuses without a terminal, so an operator cannot say 'relink this' in a host session or script it

Rule: PROJ-87, PROJ-101

- **Why it may be theater:** The spec itself says a terminal is not proof of intent and that a same-user process can open one. The copy refusal, the bounds and the checks at commit do the real work.
- **Boundary considered:** Input that is not the operator's (a planted marker), and the project layer that is later trusted. Both are guarded by the copy check, by R1 and by the sandbox or approval card.
- **Proposed:** Consider allowing a relink on the operator's word in a host session and keeping the seat refusals. The `workspace set` commands already need no TTY (PROJ-182).
- **Sources:** 058/23.2#11, 058/23.2#75, 058/23.3.2#4, 058/23.4#7

### T-194. `DELPHI_SEAT=1` makes `delphi relink` refuse

Rule: PROJ-102

- **Why it may be theater:** The spec says a command can unset it, so it cannot stop what it is aimed at.
- **Boundary considered:** Unattended work and seats: the sandbox, the path guard and the approval card hold that boundary.
- **Proposed:** Keep only as hygiene against accidents, or drop it.
- **Sources:** 058/23.2#76

### T-195. A held launch folder refuses even the operator's explicit pin to a different, healthy project

Rule: PROJ-113

- **Why it may be theater:** The held state is by its own words an accident guard. An explicit pin names a registered project that has nothing wrong with it, so no work lands in the wrong layer. The rule states that it is not one of the operator's choices.
- **Boundary considered:** Trust of records later reloaded: a pin moves work to a healthy layer, so it is not at risk. For roots, which are not the operator's word, the refusal is reasonable.
- **Proposed:** Let an operator's pin, and perhaps `--cwd`, lift a held launch folder; keep the refusal for roots.
- **Sources:** 062/3.3.1#22, 062/3.3.1#194, 058/23.2#34

### T-196. Work requests (`request_council`, `request_review`) are refused in a held folder, not only writes to a project layer

Rule: PROJ-76

- **Why it may be theater:** A review or Council the operator directs does not by itself write to the wrong project's layer. The host tool would do the review without asking.
- **Boundary considered:** Records later reloaded, and private research. These justify refusing notes, findings, knowledge and research writes, so keep those.
- **Proposed:** Keep the refusal for writes; consider allowing reviews and Councils at home scope.
- **Sources:** 058/23.2#32

### T-197. A separate `pin` grant, with a consent dialog, for an app key to choose the active project

Rule: PROJ-175, PROJ-176, PROJ-177

- **Why it may be theater:** The terminal and chat do the same with no key, grant or TTY, and on an unverified profile a direct file write works too. Choosing among the operator's own registered projects raises no trust.
- **Boundary considered:** The spread of authority to code-paired read-only keys. That is a real but small concern: the worst a forged pointer does is bounded by admission (PROJ-187).
- **Proposed:** Consider placing pinning under an existing grant such as `request`, with no consent flow of its own.
- **Sources:** 062/3.3.1#158, 062/3.3.1#161, 062/3.3.1#164, 062/3.3.1#182

### T-198. Promotion is refused past 200 entries or 256 KiB

Rule: PROJ-56

- **Why it may be theater:** It blocks an acceptance the operator has just made, and the sources give no reason for the numbers.
- **Boundary considered:** Records later reloaded: the size of loaded memory is a quality matter, not a trust one.
- **Proposed:** Warn and offer entries to retire, or record the reason for the cap.
- **Sources:** 058/7.4#4

## The daemon, one per workspace

### T-199. A second console is refused (exit 4) unless it uses --take, with fencing, generations and driver_not_allowed around it

Rule: DAEM-92

- **Why it may be theater:** It blocks a terminal the operator opened, and by its own text guards only against confusion. The operator said of the app's use of the seat that it adds friction for little gain
- **Boundary considered:** None kept. One answer per card is enforced separately (DAEM-107). It does prevent two consoles typing into one session, which the operator asked for on 2026-11-21
- **Proposed:** Remove the seat when the full-screen console is deleted, and do not give one to delphi chat
- **Sources:** 136/3.2#27, 136/3.2#72, 136/13.1#8, 136/1.2#3, 136/13#2

### T-200. A new console or narrator attachment needs confirmation from an attached console while an unsandboxed command runs

Rule: DAEM-26

- **Why it may be theater:** The unsandboxed command already runs as the operator and can read the operator's files or stop the daemon, so the check cannot stop what it is for. It can block the operator's own new window
- **Boundary considered:** Delphi's own approvals: a command could otherwise obtain a console token. DAEM-25 calls this a confirmation only, against such a process
- **Proposed:** Drop it for the read-only narrator. The operator decides for the console
- **Sources:** 005/2.1#18, 005/2.1#17

### T-201. daemon login enable and disable are refused in an agent seat and without a terminal

Rule: DAEM-117

- **Why it may be theater:** An operator who tells their host agent to turn it on is refused, though the host could write the same file after its own prompt. The text says it is no defence
- **Boundary considered:** Unattended work: a login item starts the daemon with nobody present. It only runs the ordinary starter, and disable adds nothing unattended
- **Proposed:** Allow both from a host session on the operator's words, or at least allow disable and status anywhere
- **Sources:** 155/3.1#7, 155/4#2, 155/2#3

### T-202. The brief tells the host agent 'Do not start it yourself'

Rule: DAEM-128

- **Why it may be theater:** delphi daemon start is an ordinary command that the operator's host may run when asked. The line reads as a ban even when the operator directs it
- **Boundary considered:** Unattended work, weakly: it stops an agent starting a daemon unasked
- **Proposed:** Change to 'Do not start it unless the operator asks'
- **Sources:** 155/3.2#4

## The app's boundary, key and grants

### T-203. Typing a code at a terminal for each update that the operator starts with a click in the paired app

Rule: APPB-78

- **Why it may be theater:** The operator's host tool, or the operator, can run `delphi update` with no question. The sources say a process running as the operator can file a request, open a pseudo-terminal and approve itself, so the code does not stop what it is there to stop. A paired key and the grant were already given at a terminal.
- **Boundary considered:** Delphi's own approvals and software installed on the machine. The version, channel and checks are fixed by the daemon, so the app adds no choice.
- **Proposed:** Ask the operator whether giving `update` should itself be the authorization (today's --auto), with the code kept as an option.
- **Sources:** 120/13.2#6, 120/8#8, 120/13.2#12

### T-204. One update an hour for each key, and an hour's wait after an install

Rule: APPB-81

- **Why it may be theater:** It caps something the operator directs and can do at once at a terminal. A failed update cannot be retried at once from the app.
- **Boundary considered:** Stolen key: only a newer stable release can be installed, so a repeat does nothing.
- **Proposed:** Keep only 'none while one runs' and the newer-only rule.
- **Sources:** 120/13.2#8

### T-205. 30 requests an hour and 4 running for each key

Rule: APPB-66

- **Why it may be theater:** It caps research and rebuilds that the operator starts by hand. The same commands at a terminal have no such cap, and the daemon's budgets already apply.
- **Boundary considered:** The blast radius of a stolen key. A process that can read the key can also run the terminal command.
- **Proposed:** Ask the operator: raise it well above human use, or drop it and rely on the budgets.
- **Sources:** 120/4.2#11, 120/8#6

### T-206. At most 6 pairing requests an hour and 3 pending, across all callers

Rule: APPB-48

- **Why it may be theater:** Any local process can use up the allowance and so stop the operator from pairing by code. That is the lockout problem that 120/3#5 removed from the proof path.
- **Boundary considered:** Spread of credentials: the typed code protects that, not the count.
- **Proposed:** Use a cost per caller, as APPB-55 does, instead of a shared cap.
- **Sources:** 120/13.1#5, 120/3#5

### T-207. A second signing key for consent, kept in the same folder and with the same mode as the pairing key

Rule: APPB-119

- **Why it may be theater:** A process that can read key.json can read consent.json, so it stops only a caller that holds one file and not the other. The source calls it a confirmation, not a defence. It brings enrollment, a second factor, epochs and the store move with it.
- **Boundary considered:** Delphi's own approvals: an act that widens a key. It guards against a raw call that needs only the pairing key.
- **Proposed:** Before building, ask the operator whether `delphi app grant <name> pin` or a plain confirmation in the app is enough.
- **Sources:** 120/15#4, 120/15#85

## Driving work from the app

### T-208. A key paired by code holds read only, so the operator must run delphi app grant twice more at a terminal, once for each grant

Rule: DRIVE-11

- **Why it may be theater:** The operator already approved the code at a terminal. The sources call a separate grant step after terminal pairing friction without security
- **Boundary considered:** unattended work and the spread of credentials: real where the carrier sandbox is off, not where it is on
- **Proposed:** Where the carrier sandbox is on, let the code's approval at the terminal offer answer and control in the same step
- **Sources:** 138a/2.1#7

### T-209. Stop all asks for a confirmation

Rule: DRIVE-54

- **Why it may be theater:** Stopping is work the operator directs, and the console's cancel does not ask. Stop workspace ends the same tasks with no question
- **Boundary considered:** none of the kept boundaries; it protects against a misclick only
- **Proposed:** Drop the confirmation, or keep it as the operator's stated preference (OD-7)
- **Sources:** 138a/2.3#4, 138a/9#9

### T-210. An agent may not close or reopen a mission even when the operator tells it to or answers a card

Rule: DRIVE-65

- **Why it may be theater:** A close is reversible and only narrows, and a host session told to do it could run delphi missions close in its own shell, which has no terminal check. So the block does not stop what it names
- **Boundary considered:** Delphi's own approvals: reopening could restart waiting timers, so an agent acting unasked is a fair worry; the operator's explicit words are not
- **Proposed:** Allow a close on the operator's own words in a host session, keep unasked closes out, and keep reopen with the operator
- **Sources:** 138a/15.2#2, 138a/15.5#2, 138a/15.9#7

### T-211. The daemon's default mission cannot be closed while the daemon runs

Rule: DRIVE-67

- **Why it may be theater:** The operator directs it and nothing kept is at risk. DRIVE-86 already picks another default
- **Boundary considered:** none; it is a convenience for the code
- **Proposed:** Let the close choose or make the next default and go on, or say which command switches the default first
- **Sources:** 138a/15.2#7, 138a/15.9#6

### T-212. close --idle asks y/N, has no --yes, and is refused without a tty

Rule: DRIVE-87

- **Why it may be theater:** The operator typed the command. The act is reversible and deletes nothing, and closing the same missions one at a time by id asks nothing
- **Boundary considered:** unattended work: a sweep by a script; a loop over the single close does the same
- **Proposed:** Print the list and close; offer --dry-run instead of a prompt
- **Sources:** 138a/15.4#3

### T-213. A prompt is capped at 20,000 characters

Rule: DRIVE-35

- **Why it may be theater:** A cap on the operator's own text that a host tool would accept; no reason is given
- **Boundary considered:** none
- **Proposed:** Raise it to the model's context limit, or offer to attach longer text as a file
- **Sources:** 138a/2.5#8, 138a/13.2#8

## The app's other actions and hardening

### T-214. A nonce and a 500 ms wait before new session, reopen mission, export, resume after a restart, pin and save

Rule: ACT-19

- **Why it may be theater:** The operator directs these acts, and the text itself says that code in the window can ask for a nonce and wait, so it cannot stop a scripted act
- **Boundary considered:** Input that is not the operator's; Delphi's own approvals. It has a real use against misclicks on cards, rules and ratification
- **Proposed:** Keep it for answers, rules and ratification; consider dropping it for the acts named here and keeping the content hash where there is one
- **Sources:** 138b/2.1#9, 138b/2.5#9, 138b/3#38, 138b/16.1#5, 138b/16.1#9, 138b/16.1#10, 138b/17.1#10, 138b/18.1#46

### T-215. A separate private grant before the app shows the operator their own history, notebook, decisions, context or export

Rule: ACT-26

- **Why it may be theater:** The records are on the operator's own machine, and the operator can read them in other ways; without the grant six workflows stop
- **Boundary considered:** Spread of credentials: a key paired by code holds read, and the grant keeps private bodies from it. That may justify the split
- **Proposed:** Keep the split for keys paired by code; ask the operator whether a key paired at a terminal should simply hold it
- **Sources:** 138b/3#4, 138b/3#7, 138b/9#6, 138b/12.2#18

### T-216. History offers no export, copy, pin or save

Rule: ACT-40

- **Why it may be theater:** It blocks the operator from keeping their own record, and the source gives no reason
- **Boundary considered:** Records later reloaded, and private text leaving through an export
- **Proposed:** Allow copy at least; decide pin and save with labels kept
- **Sources:** 138b/2.2#27, 138b/5#7

### T-217. A save is refused when the reply shares 40 characters with anything the operator typed, or is private or unlabelled

Rule: ACT-52

- **Why it may be theater:** The operator chose to save it, and the refusal itself tells them to do the same at a terminal
- **Boundary considered:** Sensitivity labels: the app's read grant does not skip private entries, so a save would widen who can read it
- **Proposed:** Make kb.search and kb.get skip private entries for the app, then save with the private label instead of refusing
- **Sources:** 138b/2.2#46, 138b/18.1#31, 138b/18.1#33, 138b/18.1#41

### T-218. The app may only narrow pace and solo mode; the widening direction needs a terminal

Rule: ACT-95

- **Why it may be theater:** The operator directs both directions and may do either at a terminal without a further check
- **Boundary considered:** Spend and review diversity; neither is a kept boundary for the operator's own change
- **Proposed:** Retire with the settings grant, or allow both directions
- **Sources:** 138b/2.3#3, 138b/2.3#4, 138b/18.2#12

### T-219. Lifting a quarantine only at a terminal

Rule: ACT-66

- **Why it may be theater:** The operator can put a role in quarantine from the app but not take it out, and no reason is given
- **Boundary considered:** Unattended work and trust promotion; a quarantined role may have been stopped for cause
- **Proposed:** Allow it from the app, or record the reason
- **Sources:** 138b/2.2#18, 138b/2.2#50

### T-220. Resume takes every task drawn, never a subset, and is not offered above 64 tasks

Rule: ACT-69

- **Why it may be theater:** It stops the operator from resuming only the tasks they want, which is a more careful act; no reason is given for the subset refusal
- **Boundary considered:** Binding to what was shown, which a subset of drawn ids would also satisfy
- **Proposed:** Allow a subset of the drawn ids under the same hash
- **Sources:** 138b/17.1#8, 138b/17.1#17

### T-221. A confirmation before stopping a workspace the app is not attached to

Rule: ACT-109

- **Why it may be theater:** Stopping narrows, and every other stop goes without a confirmation
- **Boundary considered:** None kept; it guards against stopping work in the wrong workspace
- **Proposed:** Drop it, or replace it with a line that says what was stopped
- **Sources:** 138b/2.5#14, 138b/9#7

### T-222. open_url asks before opening a link to a host the operator rejected

Rule: ACT-92

- **Why it may be theater:** The operator clicked the link and the browser would open it without asking; the mark already warns
- **Boundary considered:** Input that is not the operator's: a link in untrusted text. The rejection governs Delphi's fetches, not the operator's browsing
- **Proposed:** Keep the mark and drop the question
- **Sources:** 138b/14.2#6, 138b/14.3#3

## Settings and ratification in the app

### T-223. A plain live key (theme.name, retrieval ranges) can be changed in the app only by a key that holds `ratify`, given at a terminal

Rule: SET-35

- **Why it may be theater:** The operator can change the same key by editing the file with no ratification; the source says so itself (138b/20.8#5)
- **Boundary considered:** Ratification: these keys are not ratified. Input that is not the operator's: the paired key already identifies the window
- **Proposed:** Let plain live transitions run under a grant given at local pairing, through the same preview, apply and one writer. Reopens OD-A9-3, so it is the operator's call
- **Sources:** 138b/20.8#5, 138b/20.5#160, 138b/20.12#5

### T-224. Refusals that send the operator to a terminal: history.enabled = true, mcp.session_hooks = true, mcp.allow_remote = true, workspace.name, workspace.untrusted_paths, agents.forbidden, rag.engine, budget.mission_budget_usd

Rule: SET-36

- **Why it may be theater:** No reason is given for most of them, and the operator may make the same edit in the file
- **Boundary considered:** mcp.allow_remote may guard what leaves the machine and workspace.untrusted_paths guards taint: keep those two. History, session hooks, the workspace name, the engine and the budget guard no kept boundary that the sources name
- **Proposed:** Make them Red edits, or add the reason each must stay at a terminal
- **Sources:** 138b/20.5#182, 138b/20.5#183, 138b/20.5#196, 138b/20.5#205, 138b/20.3#11

### T-225. Any live key the inventory does not name for editing is refused until a spec names it

Rule: SET-31

- **Why it may be theater:** It blocks an edit the operator directs and could make in the file
- **Boundary considered:** A new key could widen reach, so failing closed has some value; Red would show that without refusing
- **Proposed:** Default an unnamed live key to Red and editable when its type is known, and keep `shown` for untyped keys
- **Sources:** 138b/20.5#18, 138b/20.5#206

### T-226. The 500 ms guard and no default focus on a Red Apply

Rule: SET-25

- **Why it may be theater:** It is a delay on the operator's own click; the source calls it a confirmation
- **Boundary considered:** Ratification: a guard against a mistaken click on a ratified change
- **Proposed:** Keep it for ratified keys and governed files; drop it for Red transitions of live keys
- **Sources:** 138b/19.9#6

### T-227. The operator's own connector names, addresses and paths are withheld from the operator's own window unless the key holds `private`

Rule: SET-57

- **Why it may be theater:** The window is the operator's, and any process with that reach can read the file (138b/20.8#19)
- **Boundary considered:** Spread of credentials: these are not credentials. What leaves the machine: the window is local. It matters for a key paired by code, which holds `read` only
- **Proposed:** Keep it for keys paired by code; consider showing names to a key paired at a terminal
- **Sources:** 138b/20.2#20, 138b/20.2#30, 138b/20.8#17

### T-228. The app and the bridge refuse every setting preview against a daemon that lacks ratify_preview.projected

Rule: SET-58

- **Why it may be theater:** It blocks edits that work today against such a daemon
- **Boundary considered:** Spread of credentials: an unprojected diff can carry an unrecognised secret from the same block, so there is a real reason
- **Proposed:** Keep. Recorded only because it blocks work the operator directs
- **Sources:** 138b/20.2#49, 138b/20.2#50

## Screens: chat, decisions, councils and work output

### T-229. The typed confirmation phrase before `app.connect_run`

Rule: SCREEN-167

- **Why it may be theater:** The operator has clicked an action on a host, seen the exact plan and holds a key with `control`. Their own host tool would run `delphi connect` without a typed phrase. The plan hash already ensures that what runs is what was shown; the phrase adds only typing.
- **Boundary considered:** Spread of credentials and records later reloaded: the command writes host configuration that is loaded later. The plan hash, digest check and grant cover that; the phrase does not add to it.
- **Proposed:** Keep the plan, the hash and the click guard. Replace the typed phrase with the Confirm & Run click, here and in the command, if the operator agrees.
- **Sources:** 152/2#5, 152/3#3, 152/5#3, 152/5#4

### T-230. `app.connect_run` refuses inside any agent seat

Rule: SCREEN-168

- **Why it may be theater:** The method runs in the daemon. If the refusal reads the environment of the process that runs the check, it sees the daemon and not the caller, so it cannot tell a call that began in a seat. I did not check the code.
- **Boundary considered:** Unattended work and Delphi's own approvals. The real boundary is that no agent token reaches an `app.*` method.
- **Proposed:** State the boundary as the app key and its `control` grant. Keep the seat check for the CLI, where it can see its caller.
- **Sources:** 152/3#3, 152/1.1#2

## delphi chat and retiring the console

### T-231. From a pipe, delphi chat refuses /budget above the cap, /solo off, a bare /solo, /pace away from frugal, off-list /settings moves and /attest y|n.

Rule: CHAT-49

- **Why it may be theater:** These are the operator's own settings and curation. A script the operator runs can open a pseudo-terminal, use the console token, or run delphi kb attest --yes; the source itself says the /attest refusal adds little and that the check is not a boundary.
- **Boundary considered:** Input that is not the operator's, and Delphi's own approvals and ratification. Those hold for cards, /ratify apply, /permissions, /merge, /decisions ratify, /unquarantine and /validate, but only weakly for pace, solo, budget, tiers and /attest.
- **Proposed:** Keep the rule for approval, ratification, permission and merge acts. Consider sending the settings, pace, solo, budget and /attest acts from a pipe.
- **Sources:** 146/12.5#21, 146/12.5#27, 146/12.5#28, 146/12.5#32, 146/12.5#35, 146/12.5#36, 146/12.5#37, 146/12.8#61

### T-232. Inside an agent seat, chat refuses /attest and /validate acts and settings or pace moves that do not narrow.

Rule: CHAT-52

- **Why it may be theater:** The check reads environment variables that any command in the seat can unset, so it cannot stop a seat that means to act.
- **Boundary considered:** Trust promotion by an agent. That is a kept boundary, but this check only confirms intent, as the source says.
- **Proposed:** Keep it as a guard against accidents, and never describe it as protection.
- **Sources:** 146/12.1#25, 146/12.5#38, 146/12.8#60

### T-233. The lint requires operator-said: on every rehearsal line and on the day trial before R1 can pass CI.

Rule: CHAT-86

- **Why it may be theater:** The lint sees that the field is present, not who wrote it, so it cannot stop what it is for: an agent claiming the operator's acceptance.
- **Boundary considered:** Records later trusted, and merges. The operator also merges R1 at a terminal with the ledger in front of them, which is the real check.
- **Proposed:** Keep the field as a record. Rely on the terminal merge as the approval.
- **Sources:** 146/12.3#10, 146/12.3#21, 146/12.3#23, 146/12.8#63

### T-234. R1 fails CI while any checklist row is open or the day trial has not passed, with no way for the operator to accept an open row at merge time.

Rule: CHAT-90

- **Why it may be theater:** The operator directs the deletion of the operator's own console. To go ahead with one row open, a spec change must be approved first.
- **Boundary considered:** Merges. The merge at a terminal is already the operator's own decision.
- **Proposed:** Keep the ledger, and consider a waived status that carries the operator's words, so one unimportant row does not need a spec change.
- **Sources:** 146/12.3#24, 146/12.3#26, 146/12.4#5, 146/12.8#41

## Frozen: the console and narrator windows

### T-235. A second Shift+Tab before entering auto

Rule: FCON-63

- **Why it may be theater:** The operator presses the key personally, the mode is always shown, and the change is reversible with one key. The operator first chose no confirmation; a Council later added it.
- **Boundary considered:** Delphi's own approvals: the mode decides which Amber cards are skipped, and a stray key can reach it. Red actions still ask in every mode.
- **Proposed:** Leave it in the frozen code. Do not copy it into the app without asking the operator.
- **Sources:** 005d/13#2, 005e/10.3#2, 005e/10.3#3

### T-236. Previews refuse absolute paths, paths with .. and @project paths

Rule: FCON-75

- **Why it may be theater:** A host tool lets the operator open any file they can read. When the operator picks the path, the refusal protects nothing.
- **Boundary considered:** Input that is not the operator's: these paths come from search hits and from documents that model replies cite, so a refusal there has a reason.
- **Proposed:** Keep it for paths that come from model text. Do not carry it to paths the operator types or picks.
- **Sources:** 005d/6#2

### T-237. delphi view refuses a path outside the workspace and registered projects

Rule: FCON-101

- **Why it may be theater:** The operator types the command and could open the file with any other program. The design already makes the content inert.
- **Boundary considered:** What leaves the machine, and input that is not the operator's: the window has no network and no daemon connection.
- **Proposed:** If the viewer is ever built, drop the path refusal for operator-typed paths and keep the inert rendering.
- **Sources:** 005c/4#9, 005c/6#11

## Frozen: links, panes, search pages and rendering

### T-238. The reader refuses to follow a link to a host that is not on the operator's allow lists

Rule: FPANE-47

- **Why it may be theater:** The operator chose the link, its address is on screen, and the operator's own browser opens it. The list decides what Delphi may read, not what a person may visit. The same address can be copied with y.
- **Boundary considered:** What leaves the machine: a planted link could carry data in its address. But the operator sees the full address and presses the key, and Delphi sends nothing itself.
- **Proposed:** Remove the refusal and keep the 'not on your list' label. As the console is frozen, apply this mainly to the app's reader if it copied the rule.
- **Sources:** 043/3.4#2, 029/2#9

## Releases, install and update

### T-239. Tier 2: the unpacked build reports its own signature

Rule: INST-54

- **Why it may be theater:** A hostile build can print the line, as the source says; it cannot stop the attacker it appears to guard against, and it runs the program before anything independent has checked it
- **Boundary considered:** trust in outside code
- **Proposed:** Drop it, as install.sh already has, or replace it with a public key the installer carries
- **Sources:** 076/3.3#4, 076/8#4

### T-240. --allow-downgrade is required even when the operator names an older version with --version

Rule: INST-54

- **Why it may be theater:** The operator has already stated the older version, so a second flag asks for the same decision twice
- **Boundary considered:** input that is not the operator's: the guard does protect the unnamed latest release from a mirror or API answer
- **Proposed:** Keep the guard for the default channel; let an explicit --version count as consent. The schema guard still applies
- **Sources:** 006/4#2, 036/2#9

### T-241. A one-time consent command before a linked or managed target is updated

Rule: INST-66d

- **Why it may be theater:** The operator typed `delphi update`; it guards against overwriting another tool's file, which is none of the kept boundaries
- **Boundary considered:** records later trusted: managed-targets.json exists only to serve this gate
- **Proposed:** Operator to choose: keep as protection from surprise, or replace the target with one printed line when it looks like a delphi
- **Sources:** 006/9~A7-7-v4-Symlink-and-ma#2, 006/9~A7-7-v4-Symlink-and-ma#7

### T-242. self-install is refused inside an agent seat

Rule: INST-57a

- **Why it may be theater:** An agent with a shell can copy the file itself, so the refusal does not stop what it claims to, and it blocks an operator who asked an agent to install
- **Boundary considered:** unattended work
- **Proposed:** Remove, or keep for unattended seats only
- **Sources:** 122/10.1#3

### T-243. The update pauses and asks when a task or build is running

Rule: INST-58c

- **Why it may be theater:** It is a confirmation on a command the operator just typed
- **Boundary considered:** unattended work: it does protect running work from being cut off
- **Proposed:** Keep the protection, but prefer waiting for the drain with a progress line, or a flag, so that a scripted update does not hang
- **Sources:** 006/4#3

### T-244. CODEOWNERS on trust files

Rule: INST-44

- **Why it may be theater:** Without the branch rule it only requests a review, and with one maintainer it cannot bind
- **Boundary considered:** merges and promotion of trust: a kept boundary, but the control does not enforce it alone
- **Proposed:** Describe it as a marker and rely on the merge gate paths in the merging chapter
- **Sources:** 036/5#2

## First run, setup and capabilities

### T-245. external_available refuses every role except the orchestrator

Rule: FIRST-114

- **Why it may be theater:** The tool is read-only, Green, shows only names and writes nothing. An agent in the operator's host can read the same lists by running the CLI's own list command.
- **Boundary considered:** What leaves the machine, taint and credentials: the answer carries none of them and does not lower the trust ceiling (038/11#8).
- **Proposed:** Offer it only to the orchestrator by default, to save prompt space, but do not refuse another role.
- **Sources:** 038/11#4

### T-246. doctor --fix asks before each fix

Rule: FIRST-76

- **Why it may be theater:** The operator typed --fix, so a second yes per item re-asks for work already directed.
- **Boundary considered:** Ratification, sign-in, spending on test calls and storing credentials are kept boundaries and should still ask. A fix that touches none of them guards nothing.
- **Proposed:** Keep the question for ratification, credentials, sign-in and spend; let any other fix run and be reported.
- **Sources:** 059/5#4

### T-247. A command: reference typed at the terminal is shown and needs a second yes, default no, before it runs

Rule: FIRST-62

- **Why it may be theater:** The operator has just named the program at the interactive prompt. A shell would run it without asking.
- **Boundary considered:** Spread of credentials: the command yields a token, but the operator chose it. The question's stated purpose is to keep the promise that a decline leaves no state (154/15#57).
- **Proposed:** State that promise's limit instead, or default to yes. Keep consent for a reference that came from a file rather than from the prompt.
- **Sources:** 154/4.2#25, 154/15#57

### T-248. Every next must be directed at the operator in a terminal, never at the host, even when the operator is asking the host to do it

Rule: FIRST-89

- **Why it may be theater:** The host's own shell can run delphi daemon start under the host's permissions when the operator says so. The wording only makes the operator type it.
- **Boundary considered:** The rule that the MCP server process itself never starts the daemon guards credentials and a clean environment, and is kept. Only the instruction to the host is in question. If the host's shell starts the daemon, its environment must be cleaned by the starter.
- **Proposed:** Keep 'the MCP server starts nothing'. Consider wording such as 'run this if the operator asks, or ask them to', once the single starter is confirmed to clean the environment.
- **Sources:** 154/3.3#2, 154/9#4, 154/10#10

## Xenia: federation, trust and records

### T-249. Only content already promoted by the operator can be published; the CLI requires the --promoted switch.

Rule: XEN-94

- **Why it may be theater:** In Action::build the promoted state is whatever the switch says. The caller asserts it and nothing looks up a promotion record there, so the switch does not show that a promotion happened.
- **Boundary considered:** What leaves the machine. The scope check (a file outside team or workspace is operator scope), the scan and the exact-bytes approval do guard it.
- **Proposed:** Read promotion from Delphi's own provenance record, or drop the switch and rely on scope, scan and the approval of exact bytes.
- **Sources:** 011/7.1#3

### T-250. Agents cannot read the store clone.

Rule: XEN-37

- **Why it may be theater:** The text now admits that this holds only for agents with Delphi's tools alone, but the test 011/10#25 and threat row 011/9#20 still claim that agents cannot read it. A host agent can.
- **Boundary considered:** Promotion of trust: keeping the clone out of workspace zones does stop its files taking a trusted tier.
- **Proposed:** Keep the location rule; reword the test to agents that have only Delphi's tools.
- **Sources:** 011/3.3#6, 011/10#25, 012/7#5

## Org bundles: format, trust and use

### T-251. A terminal-only confirmation on `bundle package` for a public bundle

Rule: BUND-38

- **Why it may be theater:** Packaging writes a local file; nothing leaves the machine. An operator who tells their host agent to package a public bundle is stopped, and must open a terminal, to acknowledge a licence warning that the same text calls information, not a gate.
- **Boundary considered:** What leaves the machine: applies to publish, store upload and mirror, not to package.
- **Proposed:** Print the warning at package and ask only at publish, upload or mirror.
- **Sources:** 023/2.1#6, 023/2.1#4

### T-252. An Amber card on Green reads that match a bundle's require_card pattern

Rule: BUND-153

- **Why it may be theater:** It raises a card on reads the operator directs, which the host tool would allow. It cannot stop what it claims to: it matches the path only as the agent wrote it, search returns the same content without a path, and run_command is not covered.
- **Boundary considered:** Input that is not the operator's: the pattern is the publisher's, and it guards the operator's own files. Unattended work is the one case where a card has value.
- **Proposed:** Turn it into a note on the read in attended work, or drop it; keep it for headless runs if wanted.
- **Sources:** 024/10.5#3, 023/6.5#2

### T-253. deny_commands refuses a run_command by a regular expression over the command line

Rule: BUND-152

- **Why it may be theater:** It blocks a command the operator directs with no way through except removing the bundle, and a script, a wrapper or a differently spelled command passes it. It advises an honest agent; it does not enforce.
- **Boundary considered:** Unattended work and what leaves the machine: a pattern over text does not hold either.
- **Proposed:** Describe it as guidance with a refusal the operator can override, or limit the refusal to unattended work.
- **Sources:** 024/10.3#5, 023/6.5#2

### T-254. The no-relaxation check is an error in agents, guidance, goals, perspectives and rules

Rule: BUND-76

- **Why it may be theater:** A keyword and pattern linter over single lines cannot stop a rephrased or multi-line instruction, so it does not prove that behavior text relaxes nothing. A perspective that merely mentions 'tools' or 'approvals' is refused.
- **Boundary considered:** Input that is not the operator's, and records later loaded: real here, since behavior loads at L5 from a publisher. The holding controls are the host role's scope and the schema.
- **Proposed:** Keep it, describe it as a lint for honest mistakes, and drop the word ban on perspectives to a warning.
- **Sources:** 023/14.1#4, 023/6.2#2, 023/5B#6

### T-255. Terminal check and typed name to raise a bundle to user_ratified

Rule: BUND-97

- **Why it may be theater:** The source itself says it is a confirmation, not a defence, against a process with the operator's reach. The operator cannot raise a bundle by saying so to their host agent.
- **Boundary considered:** Promotion of trust: this is a kept boundary, so logged only because the check cannot stop such a process.
- **Proposed:** Keep the operator's act; consider accepting the operator's own words in a host turn, recorded verbatim, as other approvals do.
- **Sources:** 024/3.7#5

## Making bundles, and outside plugins and skills

### T-256. Connector reports 'never into an agent's context'

Rule: AUTH-77

- **Why it may be theater:** The reports are printed by delphi bundle list, delphi doctor and add --dry-run. A host agent with a shell can run these and read the output, so the rule cannot stop what it claims to stop.
- **Boundary considered:** Input that is not the operator's, and what an agent can infer from the install; the host's own tool already shows an agent its connectors.
- **Proposed:** Restate as: Delphi does not put the report in agent-facing results. Drop 'never into an agent's context' as a guarantee.
- **Sources:** 027/12#23, 027/12#27

### T-257. Typing the connector name at a terminal, no --yes, refused from an agent or pipe, for a command whose flags already state everything; then pin and /ratify again

Rule: AUTH-175

- **Why it may be theater:** The operator directs the mapping, and a host tool adds an MCP server on one instruction. The operator confirms the same entry up to three times: map, pin and ratify.
- **Boundary considered:** Records later reloaded (config.toml) and what leaves the machine. Those justify one approval, not three, and not terminal-only.
- **Proposed:** Make it one approval that covers the entry and its pins, answerable in the app or on the operator's words in session.
- **Sources:** 025/4.1#3, 025/10.3#5

### T-258. map refuses every stdio server

Rule: AUTH-174

- **Why it may be theater:** The operator can add the same local server to their host in one command. The refusal only means the bundle's server is used outside Delphi.
- **Boundary considered:** Unattended execution and spread of credentials; an operator-directed, attended mapping of a named command is neither.
- **Proposed:** Ask the operator whether attended mapping of a stdio server should be allowed; keep 'never auto-launched'.
- **Sources:** 025/4.1#4, 025/10.3#4

### T-259. A skill the operator imports by command, naming its roles, still waits as a Red proposal for /ratify

Rule: AUTH-162

- **Why it may be theater:** A skill inside a bundle stages no proposal (AUTH-163), so wrapping the same skill in a bundle avoids the gate. Host tools load a skill the user copies in.
- **Boundary considered:** Records later trusted or reloaded: a kept boundary, but the bundle path already treats the operator's act as the approval.
- **Proposed:** Let the operator's own import be the ratification, with the text shown, as add is for a bundle; keep the proposal when an agent runs the import.
- **Sources:** 019/3#12, 019/0#2, 025/3#5

### T-260. import refuses a whole plugin because it has bin/

Rule: AUTH-146

- **Why it may be theater:** import copies only a named list of parts, so bin/ would never be copied. Hooks, which also execute, are ignored with a note.
- **Boundary considered:** Execution of foreign code; not copying already covers it.
- **Proposed:** Skip bin/ with a note at import; keep refusing it in a bundle at validate.
- **Sources:** 025/2.3#10, 025/10.1#6

### T-261. init refuses a directory inside a registered project

Rule: AUTH-10

- **Why it may be theater:** The operator names the directory, and any host tool would create the files there.
- **Boundary considered:** None of the kept boundaries. The sources give only the principle that Delphi keeps out of project repositories.
- **Proposed:** Warn instead of refusing.
- **Sources:** 027/2.1#2, 027/10.2#3

### T-262. sign needs a typed terminal challenge with no non-interactive mode, and publish then asks again

Rule: AUTH-44

- **Why it may be theater:** Signing sends nothing out, and the publish preview is the decision about what leaves. Someone who publishes answers two prompts about the same bytes.
- **Boundary considered:** Records others later trust: a kept boundary, since an archive can be carried by hand after signing.
- **Proposed:** Keep one human act on the signature, but let the app or the operator's session answer it; have publish offer to sign in the same step.
- **Sources:** 027/2.5#2, 027/8#4, 027/10.4#7

### T-263. The no-relaxation keyword filter on the AGENTS.md fragment

Rule: AUTH-195

- **Why it may be theater:** The source calls it a keyword check; reworded text passes, so it cannot stop what it is there to stop.
- **Boundary considered:** Untrusted text reaching another agent as instructions. The exclusion of guidance and rules is what does the work.
- **Proposed:** Keep it as hygiene with a note, and never count it as protection.
- **Sources:** 025/10.1#7, 025/10.1#12
