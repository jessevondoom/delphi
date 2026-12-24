---
id: rewrite-approvals-and-cards
title: "Approval tiers, cards and answers"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, authority]
---

# Approval tiers, cards and answers

Delphi's agents ask before they do certain things. This chapter says which actions need no question, which need one, and how the operator answers.

The question is a **card**: one exact action, shown to the operator with who asked, the tool and the tier. The **operator** is the person Delphi works for. The **broker** is the part of the daemon that holds the cards and decides whether an answer counts. A **span** is one run of one agent.

The parts fit together like this:

- Every action has a **tier**: Green (no question), Amber (a question that can be settled ahead of time) or Red (always asks the operator).
- A card is answered in the desktop app, at a terminal in `delphi chat`, or from away through a **relay**, which carries cards out by email or Telegram. A headless run can also answer some Amber cards from a policy fixed when the run starts.
- **Parking** raises an unanswered card again instead of failing the task.
- An **optimistic build** decides small edits on its own branch and blocks the merge until the operator has reviewed them.

In the relay and optimistic sections, the **console** is the operator's own client on this machine, as opposed to a relay.

Other chapters hold the neighbouring rules. "Driving work from the app" covers answering in the app. "delphi chat and retiring the console" covers the rest of the terminal. "Headless runs, timers and pre-authorized tests" covers work with no operator present. "Merging to main" covers merges in Delphi's own repository.

## The three tiers

**CARD-1. Every action has one of three tiers.** Tiers exist to prevent approval blindness: field reports of parallel agents describe operators "wiped out by 11 AM" by the number of questions. [008/4#2, 008/4#3]

| Tier | What it means | What the operator sees |
| :-- | :-- | :-- |
| 0, Green | Allowed automatically | No interruption; narrated live |
| 1, Amber | Inside an envelope the operator ratified | One batch approval, or a card |
| 2, Red | The operator decides each time | A prominent card with a diff preview and a blast-radius badge |

**CARD-2. Green covers** [008/4#4]:

- read-only tools (`scout`, `investigator`);
- Markdown writes to `missions/`;
- test and build execution inside `.delphi/worktrees/<task-id>/`, when the OS sandbox is enabled and active;
- a small built-in list of read-only commands whose paths stay inside the worktree.

**CARD-3. Amber covers** [008/4#5]:

- worktree creation and local branch commits declared in an `approved` spec;
- test and build execution when the sandbox is off or unavailable (CARD-4);
- dependency installs whose exact versions are already pinned in a committed lockfile.

Amber actions are approved in one batch when the operator ratifies the Stage 1 spec. `/permissions mission-auto` may approve Amber actions automatically. Commands that run without the sandbox follow CARD-4 instead. [review:g1-d05]

**CARD-4. A command that runs without the sandbox is Amber.** This is the default state, because the sandbox is off by default. Each command shows a card unless a ratified `allow` rule matches it (CARD-99) or the permission mode covers it. A `deny` rule refuses it outright. [008/4#5, 008/4#21, review:g1-d05, review:g1-d06]

- While the operator is present and has chosen `mission-auto`, ordinary commands run without a card (decided, waits for the charter change). It applies only to a mode the operator turns on, as host tools offer.
- Destructive commands still ask. A task that has read untrusted text still may not run commands this way. Unattended runs keep the card.
- Until the operator ratifies the charter change, code runs without approval only inside a sandbox, except that `shell-auto` and `mission-auto` skip the card for shell lines Delphi judges safe.

**CARD-5. Red covers** [008/4#6]:

- outbound changes to outside services through the `messenger` (`gh pr create`, `gh pr merge`, webhooks);
- edits to `GOVERNANCE.md`, `REVIEW.md` or `heuristics.md`, including ratifying staged proposals;
- new or changed dependencies, because install scripts run arbitrary code;
- merges into the operator's branch;
- destructive shell commands on the host;
- any dispatch requested by a span tainted L1 or lower. "Taint, provenance and launching a turn" and "What the orchestrator may read and plan from" hold the taint rules.

No `/permissions` mode ever approves a Red action. Red cards always ask the operator. [008/4#6, 146/19.1#15]

**CARD-6. A timeout denies, in every tier.** A card's normal timeout is 600 seconds, set by `approval_timeout_sec`. [008/4#6, 008/4#7, review:g1-f18]

**CARD-7. The broker has four permission modes: `default`, `accept-edits`, `shell-auto` and `mission-auto`.** `accept-edits` skips the card for worktree edits; it records nothing and blocks nothing, so the operator learns what happened only by reading the diff. CARD-4 says what `shell-auto` and `mission-auto` do for commands. An optimistic build is not a permission mode: `optimistic` is not a value of `/permissions` or `delphi run --permissions`, nor a `Shift+Tab` stop. [015/7#3, 015/10#2, 015/1.2#2, review:g1-f06]

## Running commands and protecting the worktree

**CARD-8. The OS sandbox is optional and off by default.** `[exec] sandbox` is `off` (default), `prefer` or `required`. It uses `sandbox-exec` on macOS and `bubblewrap` on Linux. `doctor` reports the active mode. An unavailable sandbox is a warning under `prefer` and a failure under `required`; otherwise it does not matter. Apple has deprecated `sandbox-exec`, which the macOS path relies on. [008/4#4, 008/4#17, 008/4#21]

**CARD-9. When it is on, the sandbox denies by default, for reads as well as writes.** [008/4#4, 008/4#11]

- Only the worktree, a temp directory and the toolchain are exposed. Only the worktree and the temp directory can be written. Secrets under `$HOME` and the shared `.git/` are out of reach.
- Protected files elsewhere in `$DELPHI_HOME` cannot be named, so they cannot be hard-linked either.
- The macOS profile says `(deny default)` explicitly, because `sandbox-exec` otherwise allows reads.
- `$DELPHI_HOME/run/**` is always denied, Unix-socket connections included, so no sandboxed process can reach the daemon socket.

**CARD-10. No sandboxed process can write any `.git`.** The profile denies writes on `<repo>/.git/**` and on any path segment named `.git` inside the worktree, file or directory. In a linked worktree `.git` is a file, and rewriting it would redirect git. macOS does this with path-based deny rules, since `sandbox-exec` has no mounts. Linux uses read-only binds. [008/4#10, 008/4#11]

**CARD-11. When the sandbox is off, the files that decide what git runs are guarded by snapshot.** `.git/hooks`, `.git/config` and `info/attributes`, for the project and the worktree, are snapshotted around every command. If the command changed them they are restored, and the model and the operator are warned. [008/4#10]

**CARD-12. A sandboxed command has no network.** A subscription CLI is different: it runs outside Delphi's sandbox, so its own shell and web tools reach whatever the operator's machine can, unless the carrier's own sandbox limits them. See "The carrier contract and each CLI". [008/4#4, 008/4#19]

**CARD-13. Execution policy lives in a ratified `[exec]` table.** It is pinned in `local/ratified.lock` with the endpoint blocks, because it widens what a sandboxed process can read. [008/4#17]

| Key | Meaning |
| :-- | :-- |
| `sandbox` | `off`, `prefer` or `required` |
| `allow`, `deny` | Patterns over the arguments joined by spaces, with `*` as wildcard. An `allow` rule for a wrapper such as `sh`, `env` or `sudo`, or for an interpreter, must be an exact command (CARD-99) |
| `toolchain` | Read-only, executable paths such as `~/.cargo` |
| `env` | The whole environment; nothing is inherited |
| `timeout_secs`, `max_output_bytes`, `cpu_secs` | Limits on one run |
| `host_exec_paths` | More files to treat as host-executed (CARD-16) |
| `test_command` | Merge gate 1 |
| `check_command` | Merge gate 2 |

Without the sandbox, the two gate commands also ask, unless a rule covers them. [008/4#17]

**CARD-99. A ratified `allow` rule that names an interpreter or wrapper works when it is an exact command.** (decided, not built) An example is `python3 -m pytest`. Ratifying the rule is the operator's approval. [review:g1-d06]

- Ratifying such a rule shows one warning. It says that the files the command runs can still change afterwards.
- A rule with a wildcard after an interpreter or wrapper is refused when it is ratified, with the reason. It is not silently ignored later.
- Until this is built, a rule that names one of these programs never matches, and the card always appears.

**CARD-14. `run_command` takes an `argv` array; there is no shell.** It runs under the `[exec]` policy with no network. At the timeout, or when its output passes the cap, it is killed with its whole process group. Each run is bracketed by `action.intent` and `action.result` events. Files it creates or changes are stamped with the span's taint tier. [008/4#17]

**CARD-15. Delphi's core runs git itself, outside the sandbox, and hardens every call.** This covers commits, branch creation and checkpoints. [008/4#12, 008/4#13, 008/4#14, 008/4#15, 008/4#16]

- `--git-dir=<repo>/.git/worktrees/<id>` and `--work-tree` are explicit, never discovered from the worktree.
- `GIT_CONFIG_NOSYSTEM=1` and `GIT_CONFIG_GLOBAL=/dev/null` are set.
- `-c core.fsmonitor=false -c core.hooksPath=/dev/null -c protocol.file.allow=never -c diff.external= -c core.pager=cat` is passed.
- It refuses to proceed if the repository's config gained `include.path`, filter drivers or `core.*` command settings since the last ratified snapshot.

**CARD-16. Files the host will run are Red at merge.** An IDE, a shell or git runs some files outside any sandbox once they are merged. These are `build.rs`, `.cargo/config*`, `rust-toolchain*`, `.envrc`, `.gitattributes`, `.gitmodules`, `.github/**`, `.vscode/**`, `.idea/**`, `package.json` `scripts`, `Makefile`, and anything in `host_exec_paths`. A diff that touches one carries a Red **host-execution** badge at merge gate 5, with that part of the diff shown first. Worktrees live outside the project checkout, so the operator's IDE never opens them before the merge. [008/4#20]

**CARD-17. Symlinks and submodule entries get the host-execution badge too.** A symlink merged into the operator's checkout can point anywhere on their disk. [008/4#18]

## What every answer must satisfy

**CARD-18. The evidence behind an answer has a named origin.** [058/27.3#3, 058/27.3#4, 058/27.3#5, 058/26.3#6, 058/27.3#7, 058/27.3#11, 058/27.3#29, 058/28.2#7]

| Origin | What it is | What it can do |
| :-- | :-- | :-- |
| `app_button` | The app's button | Allow a card |
| `app_composer` | Words typed in the app's composer | Count as the operator's instructions; never an answer to a card (CARD-98) |
| `tty_confirm` | A `y` at a waiting card's prompt in `delphi chat` (CARD-28) | Allow a card, within CARD-21 |
| `tty_line` | An ordinary line of terminal chat | Count as the operator's words for planning; never an answer |
| `run_policy` | A policy pinned to a headless run (CARD-70) | Allow a named Amber card once |
| The relay, logged as `relay:<channel>:<sender>` | A reply sent from away (CARD-44) | Deny any card, and allow a card within CARD-44 and CARD-45. It never allows a card that raises trust, creates or uses a standing permission, or belongs to a terminal-only step |
| `tty_key`, `tty_card_code` | Not issued | Refused as `origin_not_issued` |

`tty_key` and `tty_card_code` are withdrawn (CARD-72). [058/27.3#3, 058/27.4#10, review:g1-c05, review:g1-c09, review:g1-c29]

**CARD-98. Typed words in the app do not answer a card, but a typed "yes" brings the card forward.** When the operator types yes in the app while a card is waiting, the app brings that card's button forward and says that the button answers it, so the operator is not left stuck. (decided, not built) [review:g1-c09]

**CARD-19. `tty_line` can never bind anything.** It is a line that `delphi chat` read in ordinary line mode from a TTY it opened itself, under the same conditions as CARD-28, when no card prompt was waiting for it. A paste cannot be told apart from typing. So it is never an answer, an edit's binding, a decision that raises trust, or a match for a standing-policy entry. [058/26.3#6, 058/26.3#7, 058/27.3#5]

**CARD-20. The broker resolves a card in one step.** In one critical section it checks that the card is pending, that the card hash, plan hash and edit hash match what was shown, that the deadline has not passed, and that the workspace is right. The allow carries its action: `once`, `similar` or `session`. "Similar" means the same tool and pattern in the same task and work folder. "This session" means the same tool and pattern until the Delphi service stops or the grant is revoked. The broker issues one token for exactly that action, and the token is used once. A token presented for a different action is refused. An answer to a changed action is refused. [058/27.3#9, 058/27.3#18, 146/19.1#15, review:g1-f19]

**CARD-21. The broker decides what a terminal allow may cover, not the client.** It refuses a `tty_confirm` allow as `scope_refused`, and leaves the card pending, when the action [058/27.3#8, 058/28.2#6, review:g1-c06]:

- matches a standing-policy entry;
- answers a terminal-only gate;
- is "similar" or "this session" on a card that raises trust or creates a standing permission;
- is "similar" or "this session" on a Red card. One exception will be "this session" for a destructive command that clearly stays inside the task's own folder (ACCESS-168; decided, waits for the charter change) [review:g4-d03]. Until the operator ratifies it, every Red card is allowed once only.

Until CARD-23 is built, the broker also refuses every terminal allow that raises trust or creates a standing-policy entry. [review:g1-c06]

The client's own classification of the card is display only. [058/27.3#8]

**CARD-22. Denying a card and asking for its details need no evidence of origin.** They need only an authenticated approval client: the peer's credentials plus the console's per-session secret. [058/27.3#10, 058/27.3#19, 058/26.3#15]

**CARD-23. A card that raises trust or creates a standing permission is answered in the app or in `delphi chat` at a terminal on this machine.** (the chat answer: decided, not built) [058/26.3#45, review:g1-c06]

- In chat the answer is a `y` at the waiting card's prompt. It counts as `tty_confirm`, under the same conditions as any terminal allow (CARD-20, CARD-28, CARD-30, CARD-34). It allows that one card once.
- A relay, a host session, a pipe, an answer over ssh, words typed in the app's composer, an ordinary chat line and a line pasted before the input boundary still do not answer it.
- What is given up: a terminal answer is weaker proof than the app's button. `delphi chat` reads whole lines, so it cannot show that a line was typed and not pasted (CARD-40).
- Until this is built, only the app answers such a card.
- A terminal-only step is a command the operator types. It is never a card, in the app or in chat.

**CARD-24. The ledger records the origin of every allow.** It holds `tty_confirm` or `app_button` with the binding fields. It never records the line's text beyond the form of the answer. [058/27.3#28]

**CARD-25. The first answer wins.** When a terminal allow and an app allow race for the same card, one resolves it and the other gets `card_resolved`. [058/27.4#12]

## Answering at the terminal

At the terminal, `y` at the card's prompt allows it and Enter denies it.

**CARD-26. The prompt line names the possible answers.** [146/19.1#3, 146/19.1#4, 146/19.1#5]

- Amber and other non-Red cards: `allow? y = allow  (a = similar, s = this session, d = details, Enter = deny, \ sends a line as chat)`
- Red cards: `allow? y = allow  (d = details, Enter = deny, \ sends a line as chat)`

There is no separate `Proceed? [Y/n]` prompt; a launch card is answered at this prompt like any other. [058/27.3#39]

**CARD-27. While a prompt is waiting, `delphi chat` sorts each line in this order, before it sends anything.** [146/19.1#6, 146/19.1#7, 146/19.1#8, 146/19.1#9, 146/19.1#10, 146/19.1#11, 058/27.3#33, 058/27.3#34]

| Order | The line | What happens |
| :-- | :-- | :-- |
| 1 | Starts with `\` | Ordinary chat, with the `\` removed |
| 2 | `y`, `yes` or `/y` | Allows once |
| 3 | `a`, `s`, `/a` or `/s` | Allows "similar" or "this session". On a Red card, or where the daemon refuses the scope, the refusal and the prompt are printed |
| 4 | `n`, `no`, an empty line or `/n`; `d` or `/d` | Denies; shows details |
| 5 | Anything else | Ordinary chat, sent as usual. It does not answer the card, and the prompt is printed again |

"go" and "yes <role>" are not answers. [058/27.3#33]

**CARD-28. A terminal allow counts only from a direct terminal.** `delphi chat` must have read the line at a waiting card's prompt, in ordinary line mode, from a TTY it opened itself, after the input boundary (CARD-30). stdin and stdout must both be that TTY's device, with nothing piped and no relay detected. A relay counts as detected when `SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY` is set, or when `script`, `expect` or `sshd` is among the parent processes. [058/27.3#4, 058/26.3#6, review:g1-d02]

- **tmux and screen on this machine are accepted** (decided, not built). Until then, `TMUX`, `STY` or a multiplexer among the parent processes also counts as a relay, and the app approves.
- **An answer over ssh is an answer from off the machine.** The operator uses the app, or a relay reply with a code.
- **Limit.** A tmux session that was opened locally and later attached over ssh may look local, and Delphi may not notice.

**CARD-29. Where the terminal cannot allow, it says so.** [146/19.1#13, 058/27.3#10, 058/27.3#27, 058/27.3#36]

- **Over ssh, with stdout redirected, or when the daemon refuses the answer:** the card is printed with `approve in the Delphi app` and the reason. Deny and details still work, the card stays pending, and the app's button approves.
- **When stdin is not a terminal:** `delphi chat` sends no answer at all, deny included.

**CARD-30. Input typed before the prompt, or in the 300 ms after it, is never an allow.** [058/27.3#12, 058/27.3#13, 058/27.3#14, 058/27.3#15, 058/27.3#17, 058/27.3#35, 146/19.1#12]

- **Generations.** Each new or replacement card starts a new generation. Every line is tagged with the generation current when its read completed, and an allow carries that tag. A line from an older generation is never an answer. A `y` read before a replacement prompt's second discard answers neither card.
- **Two discards.** Right after printing the prompt, and again when the 300 ms focus guard ends (by a monotonic clock), `delphi chat` discards its own unread input, any partial line included, and the terminal's, with `tcflush(TCIFLUSH)`. Only a line whose read completes after the second discard can be an answer.
- **One reader.** A single reader performs every terminal read and both discards, in one order. A discard happens only between reads. Reads do not block: the reader waits with `poll` for at most 50 ms, so an idle terminal never stalls a discard. Each read is stamped with the discard count when it started. A line from a read that started before the second discard is never an answer, whenever it completes.

**CARD-31. If either discard fails, that card cannot be allowed from the terminal,** and the app line is printed. [058/27.3#15]

**CARD-32. An early answer is dropped, and the operator is told.** For a `y`, `yes`, `a` or `s` read before the second discard, `delphi chat` prints `too soon: type y again`. [058/27.3#16]

**CARD-33. `delphi chat` stays in line mode.** It never writes bracketed-paste, cursor or erase sequences. Raw mode with paste detection is not used, because a terminal cannot prove that it marks every paste, or that leftover pasted input stays out of the shell after `delphi chat` exits. Spotting a paste by its timing is a guess, not evidence. [146/19.1#2, 058/26.1#2, 146/18.2#2, 146/18.5#5]

### What the daemon checks

**CARD-34. The daemon accepts a terminal allow only if all of these hold,** in the broker's critical section, together with CARD-20. Otherwise it refuses with a reason, the card stays pending, and the app can still approve. [058/27.3#18, 058/27.3#19, 058/27.3#20, 058/27.3#26, 058/27.3#27, 058/28.2#2, 058/28.2#6]

- The peer's credentials match the console session's, and it presents that session's secret.
- The peer is not a descendant of any span or host session that Delphi launched. The daemon knows those process ids. This is defence in depth, since ancestry misses a process that was given a new parent.
- The client's report shows no relay.

| Refusal | When |
| :-- | :-- |
| `unsupported_client` | No session secret, a wrong one, or other peer credentials |
| `span_descendant` | The peer descends from a span Delphi launched |
| `no_terminal_evidence` | The report shows a relay |
| `plan_changed` | The card hash or plan hash differs |
| `card_replaced` | The card was replaced |
| `scope_refused` | The action is one of CARD-21's |
| `origin_not_issued` | The origin is `tty_key` or `tty_card_code` |
| `card_resolved` | Another answer came first |

[058/27.4#3, 058/27.4#4, 058/28.4#2, 058/27.4#6, 058/27.4#7, 058/27.4#8, 058/27.4#9, 058/27.4#10, 058/27.4#12, 058/27.3#25]

**CARD-35. A running program that Delphi started does not turn the terminal "yes" off.** (decided, not built) [058/28.2#2, 058/28.2#4, review:g1-d01, review:g1-f20]

- Typing `y` in the operator's own chat works while seats and the operator's own commands run. The session and ancestry checks of CARD-34 keep the approval the operator's.
- What is given up is an extra layer against a program that slipped out of tracking, which Delphi does not claim to stop.
- Until this is built, the older check, which is built, still runs. While a process group that any daemon of this home launched outside the sandbox is alive, or such a launch is in flight, the daemon refuses the answer as `sandbox_off`. The card prints the app line and the reason, and the app's button approves.

**CARD-36. The launch record serves only that older check and goes with it.** While the check is there, the launch is recorded before the child runs. The record is home-wide and is written under the lock the broker uses to resolve cards. If it cannot be written, the launch does not happen. [058/28.2#2]

**CARD-37. While the older check is there, a lost record is not a clean home.** Each launch also adds a durable entry to the ledger, with the group id and its leader's start time. A daemon that finds the record missing, unreadable or malformed rebuilds the state from those entries. It refuses the terminal "yes" if a named group is still alive, if an entry has no recorded group, or if the ledger cannot be read either. If every named group has exited, the home is clean. [058/28.2#3]

**CARD-38. A verified exit is never held against the home.** There is no lasting mark on the home, no clearing by reboot and no "re-enable" button. A lasting mark kept the terminal "yes" off for the rest of the boot after any host CLI seat or `!` line. It stopped only a deliberate forger, who could rewrite the record anyway; a process that escaped tracking by accident does not forge a "yes". The operator's own `!` line is the operator acting. [058/28.1#2, 058/28.1#3, 058/28.1#4, 058/28.1#5, 058/28.2#3, 058/28.2#5]

### What the terminal "yes" does not prove

**CARD-39. Against a sandboxed agent the boundary is the sandbox, not the terminal.** A span that cannot reach the daemon's socket cannot answer a card by any route. On macOS the sandbox profile denies the connection. On Linux the run directory is not visible. A host agent, such as a Claude Code or Copilot session, runs as the operator under its own host's prompts and can already act directly, so no terminal check changes what it can do. [058/27.1#4, 058/27.1#5, 058/26.3#24]

**CARD-40. The operator accepts that a terminal "yes" proves less than the app's button.** `delphi chat` reports its own evidence. The daemon can check credentials, the session secret and ancestry, but not what was typed or by whom. The accepted cases are [058/27.2#2, 058/27.2#3, 058/28.3#2, 058/27.3#35]:

- a process of the same user that Delphi did not launch, which finds the session secret and reaches the socket;
- a process Delphi launched outside the sandbox that leaves tracking (by `setsid` or a new parent), finds the secret and reaches the socket;
- a line pasted after the focus guard, which cannot be told from a typed one;
- a same-user process outside the sandbox that rewrites the launch record, the ledger or the home's files. No state Delphi keeps in user space is protected from it (see "Security posture and authority invariants").

**CARD-41. That risk is accepted for ordinary approvals, and for cards that raise trust or create a standing permission** (the second part: decided, not built). It is not accepted for a match of a standing-policy entry or for any terminal-only gate. [058/27.2#3, 058/28.3#2, 058/26.2#3, review:g1-c06]

## Answering from away: the relay

A **relay** is a process the operator starts. It carries cards to them by email or Telegram and brings back a yes or a no. It lets a build wait for a person who is away without weakening any property of a card. [014/1#2]

**CARD-42. A reply is a verb and a code, nothing else.** Starting work from a message is out of scope, because taking commands from a chat channel invites prompt injection. [014/1.1#2]

**CARD-43. The console is not forwarded over the network.** That would hand a remote device the console's authority over budget, permissions, ratification and rewind just to answer yes or no, and it would need an inbound port or a tunnel. The relay needs only an outbound connection and can do one thing. [014/1.2#2]

### What a relay may answer

**CARD-44. A relay can deny any card, but its approvals are limited by tier.** [008/4#8, 014/1.1#3, 014/2#8, 014/3#2, 014/3#3, 014/3#4, 014/3#5, 014/2#9]

| Card | Console | Relay |
| :-- | :-- | :-- |
| Amber | approve, allow similar, deny | approve, deny |
| Red: merge, pull request | approve, deny | deny only, even with step-up |
| Red: outbound, destructive, other | approve, deny | deny; approve only with step-up (CARD-55) |

"Allow similar" is never a relay decision. A relay also never allows a card that raises trust, creates or uses a standing permission, or belongs to a terminal-only step. [014/2#9, review:g1-c05]

**CARD-45. A relay never approves a merge.** The operator answers a merge card in the app or at a terminal on this machine. The daemon refuses a relayed `allow` for [014/10#2, 014/10#3, review:g1-c08]:

- a card whose tool is `merge` or `pull_request`;
- a Red `harness_bash` or `run_command` card whose command looks like a merge;
- a connector call whose tool name contains `merge`.

After splitting the command at shell separators and quotes, "looks like a merge" means any of: `git merge`; `git rebase` onto a protected or unnamed branch; `git push` to a protected branch, with a force, `--all`, `--mirror` or `--delete` flag, or with no explicit destination; `gh pr merge`; `gh pr create` with a merge flag or `--auto`; `gh api` with a merge path or mutation. [014/10#3]

The refusal says the card is answered in the app or at a terminal on this machine (this wording: decided, not built). It holds with or without a valid step-up code and comes before the step-up check, so no code is spent. Denying stays open. A command the check does not understand can evade it: answering on this machine is the only complete boundary, and the check only widens what a relay refuses. [014/10#3, review:g1-c08]

**CARD-46. Changes to the charter and the review rules are Red and are answered by ratifying them.** The operator ratifies at the terminal, or in the app with the ratify permission. They are not approval cards, so no relay carries them. [014/10#3, review:g1-c07]

**CARD-47. A Red card is still sent, so the operator knows it is waiting.** Without step-up, its text says to approve it in the app or at a terminal on this machine, or to deny it by reply, and has no approve link. With step-up, the card says it can also be approved by reply with an authenticator code. A merge card never says so: it is answered in the app or at a terminal on this machine. (this wording: decided, not built) [014/3#6, review:g1-c08]

**CARD-48. A relayed answer is bound like any other.** It is bound to the payload hash, loses to an earlier answer and cannot revive a card that timed out. The log names who answered as `relay:<channel>:<sender>`; for a console answer it names `console-<id>`. [014/2#10, 014/2#11]

### The relay's reach into the daemon

**CARD-49. The relay has its own client scope and socket.** The socket is `<run>/<hash>.relay.sock`, mode `0600`. The relay may start without a terminal, so the operator can run it as a background service (decided, not built; until then the daemon gives a relay token only to a peer with a controlling terminal). No token is stored on disk. A relay token is refused on the console and narrator sockets, and their tokens are refused here. [014/2#2, 014/2#3, 014/2#7, review:g1-d26]

- The relay's narrow powers, the card codes, the authenticator codes and the ratified sender list guard its answers. A terminal requirement stopped only careless scripts, since a script running as the operator can create a terminal.
- The app and `delphi doctor` show that a relay is running (decided, not built).

**CARD-50. A relay can call five methods.** They are `session.ping`, `events.subscribe`, `approval.list`, `approval.relay_resolve` and `budget.get`. Anything else is refused by name. `approval.relay_resolve` takes `approval_id`, `payload_blake3`, `decision` (`allow` or `deny` only), `channel` and `sender`, and the step-up code when there is one. [014/2#4, 014/2#6, 014/7.1#5]

**CARD-51. A relay receives six events and never live model text.** They are `approval.requested`, `approval.resolved`, `approval.parked`, `task.completed`, `task.failed` and `decisions.review_requested`. It carries cards to a person and has no need to see what agents say. [014/2#5, 015/4#8]

### Running it

**CARD-52. `delphi relay` runs the relay; `delphi relay check` tests the setup.** For email, `check` logs in to the mailbox and reports, sending and reading nothing. For Telegram, it asks the bot who it is. [014/4#2, 014/8#6, 014/5.1#8]

- On start it attaches, announces cards already waiting, then forwards each new card and polls for replies.
- On start it also reads and discards unseen mail already in the inbox, which answers cards that no longer exist.
- It reconnects by itself if the daemon restarts. [014/4#5, 014/4#6]
- If a card is resolved elsewhere or times out, the operator gets one short notice, so that an old message does not look live. Expired cards are forgotten. [014/4#8]
- At most `max_outstanding` cards wait at once, and at most `max_per_hour` messages go out in any hour. Past either limit cards are not sent; they still time out normally. The relay then sends the operator one notice that cards are waiting, even past the hourly limit, so that a card does not time out as denied without the operator knowing (the notice: decided, not built). [014/4#7, review:g1-c31]
- If the relay restarts, it loses its table of outstanding codes. This only loses pending replies, and the card must be sent again. It can approve nothing, because the daemon still needs the card's payload hash and, for a Red card, a fresh code. Saving that table is deferred. [014/10#5]

**CARD-53. The relay's configuration is ratified.** `[relay]` is one of the pinned `config.toml` blocks, and the relay reads the ratified copy. No local edit, and no agent, can therefore add an address that may answer a card. With no ratified `[relay]`, the command refuses to start and says so. [014/4#3]

```toml
[relay]
channel = "email"
detail = "summary"            # "full" also sends the card's payload (truncated)
poll_secs = 30                # how often to read replies (minimum 5)
max_outstanding = 20          # cards waiting at once
max_per_hour = 60             # messages sent in any hour, notices included
notify_tasks = true           # also say when a task finishes or fails
require_auth = true           # refuse replies the mail provider did not authenticate

[relay.email]
mailbox = "delphi.relay@gmail.com"      # the dedicated mailbox: cards are sent from it, replies read from it
operator = "you@example.com"            # where cards go, and the sender whose replies count
also_allow = []                         # more addresses whose replies count
imap_host = "imap.gmail.com"            # port 993 with tls = "implicit" (default); 143 with "starttls"
smtp_host = "smtp.gmail.com"            # port 465 with "implicit"; 587 with "starttls"
credential = "keychain:delphi-relay-mail"   # keychain:, env: or command:; never the secret itself
authserv_id = "mx.google.com"           # the id your provider writes in Authentication-Results
```

[014/4#4]

**CARD-54. By default only a summary leaves the machine:** the card's one-line summary, the role, task and tool, and a hash prefix. The provider that carries the message sees that. `detail = "full"` adds the payload. Everything passes through the daemon's redactor first. [014/5#11]

### Step-up: approving a Red card by reply

**CARD-55. A Red approval by relay needs a six-digit code from the operator's authenticator app.** A stolen mailbox or chat account must not be enough. Step-up does not open merges, pull requests, or constitution or ratification changes. Without `step_up` a relay cannot approve any Red card. Amber approvals and Red denials need no code. [014/7.1#2, 014/7.1#6, 014/9#4]

**CARD-56. Setting it up.** `delphi relay totp-enroll` makes a secret and shows it once, as a key and an `otpauth://` link, with the keychain command to store it. The ratified `[relay]` block then holds `step_up = "totp"` and `totp_credential = "keychain:delphi-relay-totp"` (any `keychain:`, `env:` or `command:` reference; never the secret itself). `delphi relay totp-check <code>` confirms that the phone and the stored key agree. [014/7.1#3]

**CARD-57. Using it.** The operator replies `APPROVE <card code> <6 digits>`. [014/7.1#4, 014/7.1#6, review:g1-c30]

- `APPROVE <card code>` alone leaves the card code unspent and tells the operator what to add.
- An authenticator code on a `DENY`, or a malformed one, is not a reply.
- A wrong authenticator code spends the card code: one guess per card. That card can no longer be answered by reply.
- After a first wrong code, the relay sends the card once more, with a new identity and a new card code, so that one mistyped code away from the desk does not end as a denial (decided, not built). The limit on wrong codes in CARD-58 still counts every guess.
- After a wrong code on the card sent again, the operator answers in the app or at the terminal, or the card times out as denied. The reply says so. Until sending again is built, this holds after the first wrong code.

**CARD-58. The daemon checks the code, not the relay.** It follows RFC 6238 with HMAC-SHA1, 30-second steps and one step of drift either side. Each code works once. Five wrong codes in five minutes lock step-up for five minutes, even for the right code. The card can still be answered in the app or at a terminal on this machine. The log shows `relay:<channel>:<sender>+totp`. [014/7.1#5]

**CARD-59. A restart resets neither the used codes nor the lockout.** They are kept in `local/totp-state` and loaded at start. [014/7.1#5, 014/10#4]

- **Writing.** Each write goes to a fresh, exclusively created temp file, so a planted symlink is never followed. The file is forced to mode 0600, synced and renamed over the state file. Stale temp files are removed at start. The file holds at most 16 KiB and is pruned by the code window.
- **Failing closed.** The first run also creates a marker, `local/totp-state.armed`. If the state file cannot be read or parsed, or the marker exists without it, step-up is locked for five minutes from the first check. If the file cannot be written, the check refuses.
- **Limit.** Someone who can delete both files can reset the state, but they already own the workspace.

**CARD-60. Step-up does not protect against someone who holds both the mailbox and the phone.** The secret is as safe as the credential store it sits in. [014/7.1#7]

### The email channel

**CARD-61. Mail uses a dedicated mailbox, never the operator's own.** It goes out by SMTP and comes in by IMAP, over TLS (implicit or STARTTLS). Plain text is allowed only to a mailbox on this machine. No inbound port is opened. Each poll opens a new session, reads up to 50 unseen messages in `INBOX`, skips anything over 256 KiB and marks it read, marks what it read as seen, and logs out. It never deletes, moves or sends through IMAP. [014/1.1#4, 014/5#2, 014/8#2]

**CARD-62. A card goes out as plain text:** no HTML, images or tracking links. [014/5#3]

- The subject is `[delphi:<approval_id>] <summary>`.
- The body has the summary, who asked, the tool, the tier, a prefix of the payload hash and how long the card waits. Then come the two lines the operator may send back, and `mailto:` links that open a pre-filled reply.
- `Auto-Submitted: auto-generated` and `X-Auto-Response-Suppress: All` stop out-of-office replies.
- Control characters are removed from anything that reaches a header.

**CARD-63. An email counts as an answer only if all of these hold** [014/5#4, 014/5#5, 014/5#6, 014/5#7, 014/5#8, 014/5#9]:

1. It is not auto-generated (`Auto-Submitted`, `Precedence: bulk|junk|list`, `X-Auto-Response-Suppress`, `List-Id`, an empty return path, `mailer-daemon@`, `postmaster@`), and its `Message-ID` has not been seen before.
2. The sender is `operator` or in `also_allow`.
3. With `require_auth`, the receiving provider vouches for the sender. The topmost `Authentication-Results` header from the configured `authserv_id` reports `dmarc=pass`, or `dkim=pass` or `spf=pass` aligned with the `From` domain. With no `authserv_id` configured, the topmost header of any server is used, which is weaker. A header lower down, or from another server, is ignored.
4. The first non-blank line of new text is exactly `APPROVE <code>` or `DENY <code>`, where the code is 32 hex characters (CARD-57 adds the step-up digits). Text below it, quoted history, signatures and attachments are never read. A reply written below a quote is not accepted. An HTML-only reply is read by its first visible line.
5. The code matches a card still waiting. Codes are 128 random bits per card, held only as a hash, and single-use. A code is gone when the card is resolved, expires or times out. A re-raised card has a new one.

**CARD-64. The code is the secret; the address is a filter.** A message that fails any step is ignored and its sender gets nothing back, so the relay cannot be used to send mail to a stranger. The one exception is a message from an allowed address that fails authentication: the operator gets at most one notice per ten minutes. [014/5#10]

### The Telegram channel

**CARD-65. `channel = "telegram"` carries the same cards to a Telegram bot.** It polls the Bot API (`getUpdates`), so no port is opened. The single-use codes, rate limits, notices and step-up are the same. [014/5.1#2, 014/5.1#3, 014/5.1#4, 014/5.1#5, 014/5.1#6, 014/5.1#7]

- **Cards** are plain text, so nothing in a summary can format itself, with **Approve** and **Deny** buttons. A tap sends the same `APPROVE <code>` or `DENY <code>` line. With step-up, tapping Approve on a Red card asks for the authenticator code, and the operator types `APPROVE <code> <123456>`.
- **The sender** is the numeric user id Telegram attaches (`from.id`), not a username, which can change hands. The allowlist is `chat_id` and `also_allow`.
- **Only a private chat with that user counts.** A message in a group or channel, or in a chat that is not the sender's own, is ignored, and the operator is told once. A bot's message is never acted on.
- **A reply** is the button's data or the first non-blank line of a typed message. Updates are acknowledged by offset, so none is delivered twice.
- **The bot token** is a credential reference (`keychain:`, `env:`, `command:`), never in the file. It is part of every request URL, so it is removed from every error message. Plain `http` is accepted only for a server on this machine.

```toml
[relay]
channel = "telegram"

[relay.telegram]
chat_id = 123456789                      # your numeric user id
also_allow = []                          # more numeric ids whose replies count
credential = "keychain:delphi-relay-telegram"   # the token BotFather gave you
```

[014/5.1#8]

**Slack** is not built. It needs a WebSocket client (Socket Mode). The channel interface is two functions, `send` and `poll`, and the rules live once in the core, so it is only an adapter. [014/7#2, 014/7#3]

### Setting it up

**CARD-66. The steps.** [014/8#2, 014/8#3, 014/8#4, 014/8#5, 014/8#6, 014/8#7, 014/8#8, 014/8.2#2, 014/8.2#3, 014/8.2#4, 014/8.2#5, 014/8.2#6, 014/5.1#8]

| Step | Email | Telegram |
| :-- | :-- | :-- |
| 1. Account | Make a dedicated mailbox. A free Gmail account works: turn on 2-Step Verification and make an app password | Send `/newbot` to @BotFather and keep the token. Open a chat with the bot and press **Start**, since a bot cannot message someone who has not. Get your numeric id from @userinfobot |
| 2. Secret (macOS; it prompts) | `security add-generic-password -s delphi -a delphi-relay-mail -w` | `security add-generic-password -s delphi -a delphi-relay-telegram -w` |
| 3. Config | Add `[relay]` and `[relay.email]` | Add `[relay]` and `[relay.telegram]` |
| 4. Ratify | `/ratify` (shown as a Red `config-access` proposal) | `/ratify` |
| 5. Test | `delphi relay check` | `delphi relay check` |
| 6. Run | `delphi relay` in a terminal or tmux pane, or as a background service (CARD-49); leave it running | The same |

For unattended work, start it with `delphi run "…" --on-card relay`, optionally with parking (CARD-68). [014/8#8]

**CARD-67. To work on another machine, run all of Delphi there.** There is no remote execution backend, on purpose: a second sandbox is a second thing to get wrong. Over `ssh`, install Delphi, run `delphi init`, set up model access and the relay. In one `tmux` pane run `delphi relay`, which keeps running after you disconnect. In another, start `delphi run "…" --on-card relay`, or `delphi run "/build --optimistic …"` to review everything at the end. Then detach. Cards and notices arrive by message, and Amber cards are answered by reply. Red cards other than merges and pull requests can be approved by reply with an authenticator code, or answered in the app. Merge cards are answered in the app or at a terminal on that machine. A `y` typed over `ssh` allows no card, because it comes from off the machine (CARD-28). The review of provisional decisions is done at the console when you next attach. Nothing here opens a port. [014/8.1#2, 014/8.1#3, 014/8.1#4, 014/8.1#5, 014/8.1#6, 014/8.1#7, review:g1-d02, review:g1-c08]

### Parking

**CARD-68. Parking raises an unanswered card again instead of telling the agent no.** `[away] approval_park_max_sec` is how long a card may stay outstanding across re-raises. The default is 0, which is off. [014/6#2, 014/6#3, 014/6#4, 014/6#5]

- Each card still times out and is denied at its normal timeout. Its id is then dead, and a late answer cannot revive it.
- A fresh card for the same action is raised with a new id, and the event records `reraised_from`. Between cards nothing is spent: the task waits on the operator, not on a model.
- When the time is used up, the last card's denial goes to the agent.

**CARD-69. `delphi run --on-card relay` answers nothing and waits.** The run's `--timeout` bounds how long. The run still denies the merge card, so that it can end at "ready to merge". [014/6#6]

## Answering from a run's policy

**CARD-70. `delphi run --on-card policy:<file>` answers through its own origin, `run_policy`.** The daemon gives a run identity (workspace, mission and task) to the connection that started the task, and pins the policy to it by digest. Each answer carries the run identity, the digest, the card's plan hash and instance, and `action: once`. Only an Amber card that a pinned rule names is accepted, and only once. CARD-21's classes are excluded, and so is any card that raises trust or creates a standing permission. [058/28.2#7, review:g1-c06]

**CARD-71. The policy is the choice of whoever started the run, not a grant from the operator.** An agent that starts its own run sets its own policy. A per-run operator grant is deferred to 0.7.6 (not built). See "Headless runs, timers and pre-authorized tests". [058/28.2#7]

## No card code

**CARD-72. Delphi has no short code to type at the terminal to allow a card.** The design is withdrawn: the client itself reports the evidence that would decide who gets a code, so a code adds friction without protection, and a plain `y` does the job. [058/27.1#2, 058/27.1#6, 058/27.3#29, 058/27.3#30, 058/27.3#31, 146/19.1#14, 146/19#2, review:g1-c29]







## Optimistic builds: deciding now, reviewing before the merge

An **optimistic build** carries on past cards whose every effect stays inside the task's branch. An **approver** decides each such card, each decision is logged, and the merge waits for the operator's review.

**CARD-79. A provisional decision is not an approval.** It lets work proceed on a branch that can be thrown away. It has no effect on the operator's checkout, an outside service or the host. The operator's later review is the approval, and the merge stays the operator's alone. [015/1#2, 015/1#3, 008/4#7]

**CARD-80. The mode is chosen per build and is never a default.** `/build --optimistic` is the only way to start one. It suits an operator who wants the work done and an itemised account to approve afterwards; where `accept-edits` is enough, that is the simpler choice. [015/1.1#3, 015/7#3, 015/10#2, 015/1.2#2]

**CARD-81. The OS sandbox is required.** `build.start` with `optimistic` is refused without it, because everything an optimistic task does happens before the review, and a worktree is not a sandbox. Gate commands that would run unsandboxed still ask. [015/7#2]

### What may be decided

**CARD-82. Only an Amber card for a file edit inside the task's own worktree is eligible.** The rule is `provisional::eligible`, and it defaults to no: a new kind of action stays ineligible until someone adds it. [015/2#2, 015/2#10, 008/4#7, 015/1.1#2]

| Not eligible | Why |
| :-- | :-- |
| Unsandboxed commands on the host | The branch does not contain them |
| Writes outside the worktree, specs, mission artifacts | They are not on the branch, and ratifying a spec is the operator's act |
| Pinned dependency installs | They run code |
| Outbound actions, connector writes, dispatching agents | Not reversible |
| Merge, pull request, constitution edits, anything Red | Always the operator's |
| Edits by a CLI harness (`harness_edit`) | The approver cannot yet judge their absolute paths |

[015/2#3, 015/2#4, 015/2#5, 015/2#6, 015/2#7, 015/2#8, 015/2#9]

### The approver

**CARD-83. The approver takes up to three steps in a fixed order, and each can only be stricter.** A failure at any step raises the normal card. It can slow the build but never widen what the build may do. [015/3#2]

**CARD-84. Step 1: the rules decide first, without a model.** [015/3#3]

| Verdict | For |
| :-- | :-- |
| Allow, `routine` | An ordinary edit under `@worktree/` |
| Allow, `elevated` | Dependency manifests and lockfiles |
| Refuse | A path that is not plain and inside the worktree (`..`, absolute, empty); protected governance files (`GOVERNANCE.md`, `REVIEW.md`, `agents/`, `skills/`, `.github/`, memory); files the host runs once merged (`build.rs`, `Makefile`, `.cargo/config`, `.envrc`, `.gitattributes`, anything in `host_exec_paths`) |

A refusal is final: no model is asked. [015/3#3]

**CARD-85. Step 2: the `strategist` judges what the rules allowed.** Its question is whether the edit serves the task and the spec and stays inside their scope. [015/3#4, 015/7#5]

- It sees the daemon's classified facts (tool, file, size, hash, the rules' verdict), the `builder`'s task, the linked spec, and the proposed content fenced as data, not instructions. It does not read agents' prose.
- It answers in two lines: `DECISION: ALLOW|DENY` and `REASON: …`.
- It can refuse what the rules allowed and never allow what they refused. So an injection in the content can at most make it agree with the rules.
- It runs with no tools. A tool call it makes anyway is refused by the engine.
- Routine questions use the `workhorse` tier. `approver = "rules"` skips this step and costs nothing.

**CARD-86. Step 3: an elevated edit gets a second seat, when one exists.** This applies only when the approver is the `strategist`. [015/3#5]

- `second_seat` is `cross-family` (default: the `red-team` on a model family other than the `builder`'s), `any` (the `red-team` in a fresh context on any family; weaker) or `off`.
- It is never required. With one provider there is no other family, and no reviewer is faked.
- With no second reviewer, `unseconded` decides. `park` (default) sends the normal card to the operator. `allow` allows it provisionally, records it `unseconded` and lists it first at review.
- If the second reviewer disagrees, the card always goes to the operator. The `strategist` does not break ties.

**CARD-87. An unusable answer is not an answer.** If it is missing, unreadable or contradicts itself, or its span failed, the log records `decision.deferred` with the reason and the operator is asked as usual. A refusal goes back to the `builder` with its reason ("do not retry it; propose an alternative") and is recorded. It needs no review. [015/3#6]

**CARD-88. The settings are ordinary, not pinned,** because none of them can let anything reach the operator's checkout without review. [015/6.1#2]

```toml
[optimistic]
approver = "strategist"      # or "rules"
second_seat = "cross-family" # or "any", "off"
unseconded = "park"          # or "allow"
review_wait_sec = 86400      # how long a finished build waits for your review
max_decisions = 200          # provisional decisions one task may make; past it, cards go to you
max_approver_calls = 100     # model calls one task may spend on decisions; past it, cards go to you
```

### The record of decisions

**CARD-89. The daemon writes the record from the card it classified, never from anything an agent says.** So an agent cannot leave an entry out. [015/4#2, 015/4#3, 015/4#4, 015/4#5, 015/4#6, 015/4#7, 015/5#6]

| Event | Holds |
| :-- | :-- |
| `decision.provisional` | `decision_id`, `tool`, `tier`, `pattern`, `summary`, `payload_blake3`; `effects` (`worktree_edit` with path, size and content hash); `decided_by` (`rule` or `strategist`, and the asking role); `second` (empty, `concurred:red-team` or `unseconded`); `outcome` (`allow` or `deny`); `rationale`; `risk` |
| `decision.reviewed` | `decision_id`, `resolution` (`ratified` or `rejected`), `note`, `by` (`console-<id>`), `payload_blake3`. The latest review wins until the merge |
| `decision.deferred` | `decision_id`, `tool`, `summary`, `reason` |
| `decision.reverted` | A decision whose edit was rolled back; it no longer counts toward gate 6 |
| `decisions.review_requested` | Sent once when a finished build is waiting: the task and the pending decisions with their summaries, risk and rationale |
| `build.merge_finished` | A merge started with `build.merge` has ended |

**CARD-90. The relay mails the operator a notice when a review is waiting,** with the summaries. The review itself happens at the console. [015/4#8]

### Review and merge

**CARD-91. Merge gate 6 holds the merge until every allowed decision is ratified.** For a task with no provisional decisions it is green ("no provisional decisions were made"). It is red while any allowed decision is unreviewed ("N await the operator's review"), and red if any was rejected. The merge card and gates 1 to 5 still apply. [015/5#2, 015/7#4, 008/4#7]

**CARD-92. The flow.** [015/5#3, 015/5#4, 015/5#5, 015/5#6, 015/5#7, 015/5#8, 015/5#9]

1. Eligible edits are decided and logged without a card. Tests, checks, the spec gate and the audit run as usual.
2. With gates 1 to 4 green, the build raises `decisions.review_requested` and waits for the operator (24 hours by default). The merge card is not shown yet. The build wakes as soon as a review arrives.
3. When all are ratified, the merge card appears and lists the decisions. The operator answers it as usual.
4. If any is rejected, the merge card is not shown (CARD-93).
5. If the wait ends with decisions unreviewed, the build stops with `DecisionsPending`. Nothing is merged and the branch is kept.
6. After the merge card is answered, gates 1 to 4 and gate 6 are checked again. A decision made or changed meanwhile refuses the merge ("gate 6 is no longer green… nothing was merged").
7. A kept branch can be resumed with `/merge <task>`. It adopts the worktree again, checks every gate against the current record, and raises the merge card if they are green.

**CARD-93. A rejected edit is rolled back, and the `builder` tries again if attempts are left.** Each rejected file goes back to the base commit, or is removed if the base never had it. Every allowed decision on that file is marked `decision.reverted`, and the revert is committed. The next attempt is told which edits were rejected and what the operator said. Decisions not yet reviewed stay pending. With no attempts left, the build stops with `DecisionsRejected`: nothing is merged, the branch is kept, and the outcome names the rejected ids. [015/5#6]

**CARD-94. A rejection never buys a stronger model.** It counts toward the cap of three attempts, but the retry keeps the same tier, thinking budget and family. The retry ladder climbs only on failures: a failed gate 1 or 2, a run that ran out of turns, or an audit with open P0 or P1 findings. A rejection is a judgement about the edits, not evidence that the model was too weak, and it must not let a rejected build spend more or switch vendors. [015/11#2]

**CARD-95. A headless run stops when the review begins, because it cannot review.** It cancels the waiting task, keeps the branch and the record, ends with outcome `awaiting_decision_review` and exit code 5, and says to run `/decisions` and then `/merge <task>`. [015/5#10]

**CARD-96. How the operator reviews.** [015/6#2, 015/6#3, 015/6#4, 015/6#5, 015/6#6]

| Where | Commands |
| :-- | :-- |
| Console | `/build --optimistic <request>`, `/decisions`, `/decisions show <id>`, `/decisions ratify <id…\|all-routine>`, `/decisions reject <id> [why]`, `/merge <task>` |
| Shell | `delphi decisions list\|show\|ratify\|reject` |
| RPC, console scope only | `decisions.list`, `decisions.review`, `build.merge`; `build.start` takes `optimistic` |

- Decisions and the review request are shown as they happen.
- The narrator and relay sockets refuse these methods by name.
- A review names the payload hash it was shown. A mismatch is refused ("changed after you reviewed it").
- Only a decision that allowed something is reviewed.
- Bulk ratify covers routine decisions only. Elevated ones are reviewed by id.

**CARD-97. Not built:** a separate cap on spend (the mission budget still applies), recording how long the operator spent on each decision, review by email with a second factor, and decisions for edits made by a CLI harness. [015/7#6]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| At the daemon, over the real socket, a terminal allow is refused with its reason and the card left pending for each refusal in CARD-34's table [058/27.4#2, 058/27.4#3, 058/27.4#4, 058/28.4#2, 058/27.4#6, 058/27.4#7, 058/27.4#8, 058/27.4#9] | CARD-21, CARD-34 |
| `tty_key` and `tty_card_code` are refused as `origin_not_issued`; a valid allow is accepted once; a second use of its token, or a `once` token presented for `session`, is refused [058/27.4#10] | CARD-18, CARD-20 |
| While a host CLI seat or a command of the operator's runs outside the sandbox, a `y` in the operator's own chat allows an ordinary card; the same answer from a descendant of a span Delphi launched is refused as `span_descendant` [review:g1-d01] | CARD-34, CARD-35 |
| With `mission-auto` chosen and the operator present, an ordinary command runs without a card; a destructive command, a task that has read untrusted text and an unattended run do not get this [review:g1-d05] | CARD-4 |
| A ratified `python3 -m pytest` rule matches exactly that command, and ratifying it shows the warning; a rule with a wildcard after an interpreter is refused at ratification with the reason [review:g1-d06] | CARD-99 |
| "Yes" typed in the app's composer with a card waiting leaves the card pending, brings its button forward and says so [review:g1-c09] | CARD-98 |
| A terminal allow racing an app allow: one resolves the card, the other gets `card_resolved`; deny and details need no evidence [058/27.4#12] | CARD-22, CARD-25 |
| The ledger entry holds `tty_confirm` and the binding fields. A `y` at the prompt of a card that raises trust or creates a standing permission allows it once. The same answer from a relay, a host session, a pipe or an ordinary chat line is refused, and so are "similar" and "this session" (decided, not built) [058/27.4#13, review:g1-c06] | CARD-21, CARD-23, CARD-24 |
| `spec_146_a8_a_card_is_allowed_with_y`, on a pseudo-terminal: every allow form works on an Amber card; `a` and `s` are refused on a Red one and it stays pending; `\yes` is sent as `yes`; `ok` is chat; deny and details work [146/19.2#2] | CARD-26, CARD-27 |
| `spec_146_a8_early_input_is_never_an_answer`, with a controlled clock: a `y` queued before the prompt, already in the client's buffer, partly typed before the prompt, typed inside the guard, read before a replacement's second discard, or delivered late from an earlier read allows nothing; nor does one after a failed flush; an idle terminal delays the second discard by no more than 50 ms; a `y` after it allows once [146/19.2#3] | CARD-30, CARD-31 |
| `spec_146_a8_no_evidence_means_no_terminal_allow`: with `SSH_TTY`, a `script` parent or stdout redirected, `y` allows nothing and the app line is printed; with only `TMUX` or `STY` set, `y` allows once; with stdin not a terminal no RPC is sent; a daemon refusal prints its reason and the app line [146/19.2#4, review:g1-d02] | CARD-28, CARD-29 |
| No bracketed-paste, cursor or erase sequence is written with a card shown and answered; the payload hash still binds the answer; the golden transcript shows the current prompt [146/19.2#5, 146/18.3#2, 146/18.3#26] | CARD-20, CARD-26, CARD-33 |
| With VoiceOver and without looking, the operator hears the card's action, scope and prompt, and allows with `y` [146/19.2#6] | CARD-26 |
| A run policy pinned from a connection that did not start the task is refused. An answer with another run's identity, another digest, a stale plan hash or instance, an action other than `once`, an unnamed card or an excluded class is refused and the card stays pending; a second answer is refused [058/28.4#4] | CARD-70 |
| Relay core: a card goes out with a code and only its summary by default; the code approves once; strangers get no answer; a forgery does not use up the real code and the operator is told once; a duplicate message id does nothing; what the daemon says back reaches the operator; a card resolved elsewhere is closed and its code is dead; a re-raised card has a new code; caps hold; header injection is neutralised [014/9#2] | CARD-52, CARD-54, CARD-62, CARD-63, CARD-64 |
| Email replies: only the first line counts; forged, failed or sender-written authentication does not vouch; DKIM and SPF alignment; out-of-office, bounce and bulk mail; HTML-only, quoted-printable and multipart bodies; no panic on garbage; no way to approve Red without step-up [014/9#3] | CARD-47, CARD-63 |
| Email network, against local fake servers: delivery with headers, login failures, unseen-only reads, oversize skipped, mark-seen; plain text refused for any host but localhost; the password never in `Debug` output [014/9#3] | CARD-61 |
| Step-up: the RFC 6238 and RFC 4226 vectors match; base32 is read as authenticator apps show it; one step of drift and no more; a code works once; five wrong codes lock for five minutes; a Red approval is refused with no, wrong or replayed code or an unusable secret, and logged `+totp` when valid; a missing code does not spend the card code and a wrong one does; after a first wrong code the card is sent once more with a new identity, and after a second it cannot be answered by reply and the reply says so [014/9#4, review:g1-c30] | CARD-55, CARD-57, CARD-58 |
| Telegram: buttons carry the reply; text is plain and cut to Telegram's limit; a tap is acknowledged; no update repeats; a group, a chat not the sender's, a bot and an unknown update kind are not answers; the token's shape and the `https` rule are checked; failures are reported; the token is never in an error message [014/9#5] | CARD-65 |
| Daemon: each socket accepts only its own token; the relay's method and event lists are fixed; a wrong hash and a second answer are refused [014/9#6, 015/9#6] | CARD-48, CARD-49, CARD-50, CARD-51 |
| A relay started with no terminal gets its token and only its five methods, and the app and `delphi doctor` show it running [review:g1-d26] | CARD-49, CARD-50 |
| When a limit holds cards back, the operator gets one notice that cards are waiting [review:g1-c31] | CARD-52 |
| Parking re-raises under a new id, the old id stays dead, no model call is made while parked, and the window ends [014/9#6] | CARD-68 |
| End to end: a headless run raises a card, the relay mails it, a forged reply is ignored, the real reply approves it, the write runs and the log names `relay:email:<sender>`; an unratified `[relay]` is ignored [014/9#7] | CARD-48, CARD-53, CARD-69 |
| Still to do before relying on email: a live run against a real mailbox, since no provider-specific behaviour (app-password login, the exact `Authentication-Results` text, delivery delay) has been seen [014/9#8] | CARD-61, CARD-63, CARD-66 |
| Eligibility and rules: only an Amber worktree edit is eligible; the rules allow ordinary edits, refuse protected, host-executed and non-plain paths, and flag dependency files [015/9#2] | CARD-82, CARD-84 |
| Gate 6 is green with none or all ratified, and red for pending or rejected; a rejection outranks a pending one; the latest review wins [015/9#2] | CARD-89, CARD-91 |
| The whole build runs in order with no card for its edits, and the merge card waits for every review; a rejection stops the merge; a kept branch resumes after review; late work refuses the merge; an ended window names the unreviewed ids; a spec draft still raises its card; without the sandbox the mode refuses to start [015/9#3] | CARD-81, CARD-82, CARD-92 |
| Approver, with a scripted model: every outcome of CARD-84 to CARD-87, including a rule refusal that never reaches a model, a refused tool call, a disagreeing second seat, one provider with no faked reviewer, and contradictory or malformed answers [015/9#4] | CARD-84, CARD-85, CARD-86, CARD-87 |
| Past `max_decisions` or `max_approver_calls` the next edit goes to the operator with the reason logged; a rejected edit is restored or removed, its decisions are marked reverted, and the next attempt is told why; odd paths are refused [015/9#5] | CARD-88, CARD-93 |
| After a rejection the next `build.attempt` event has no `tier` or `thinking_budget` and `homogeneous_retry` is false; gate failures still escalate; three attempts still halt [015/11#2] | CARD-94 |
| Only the console lists and reviews decisions; a wrong hash, unknown id, bad resolution or a refused decision is rejected; `build.merge` needs a kept branch; the commands send the hash that was shown; a run awaiting review exits 5 [015/9#6] | CARD-95, CARD-96 |
| No code path lets a provisional decision reach the operator's branch, an outbound action or the host (a `REVIEW.md` check) [015/8#7] | CARD-79 |
