---
id: rewrite-chat-and-retirement
title: "delphi chat and retiring the console"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, terminal]
---

# delphi chat and retiring the console

`delphi chat` is Delphi's terminal interface. It reads a line, sends it to the team, and prints what comes back as ordinary lines. It serves an operator at a terminal, over SSH or on Linux, for which no release ships a desktop app.

The desktop app is the operator's main interface. Bare `delphi` opens the app when it can, and runs `delphi chat` when it cannot.

Two older terminal interfaces are still in the repository and are due for removal:

- **The full-screen console:** the Ink and TypeScript program in `ui/`, shipped as `delphi-ui`.
- **The inline console:** `crates/delphi/src/console.rs` and `observer.rs`, drawn with `ratatui`.

The full-screen console is frozen now. Both are deleted later, in one pull request, once everything the full-screen console does has a proven place elsewhere, or the operator has waived what is still open.

This chapter covers `delphi chat`, what bare `delphi` opens, the freeze, the gate before the deletion, and the deletion itself.

Terms used here:

- **The retirement pull request (R1):** the one pull request that deletes both old consoles.
- **The parity checklist:** the table of everything the full-screen console does, with the place that covers each act.
- **The parity ledger:** the file that holds the evidence for each checklist row.
- **The bundled app:** the `Delphi.app` that a release ships.
- **The driver seat:** the claim that lets one interface at a time drive a workspace. It exists only until R1.
- **A pipe:** any standard input that is not a terminal.
- **Slice names** such as `138a L1` or `138b P7`: units of app work, named by an old spec number and a slice id. The ledger uses these names as evidence.

## 1. What delphi chat is for

`delphi chat` does the minimum: it drives work and answers cards.

- **CHAT-1.** `delphi chat` is the plain line console in `crates/delphi/src/chat.rs`. It behaves the same on a terminal and off one, except where section 5 says otherwise. Its scope is driving work and answering cards. `[146/2.2#2, 146/1#17, 146/11#3]`
- **CHAT-2.** It has no knowledge-base, Council-watching or research views, because the app has them and adding them to chat would rebuild part of what is being removed. At a terminal, `delphi kb search`, `delphi council`, `delphi pages` and `delphi research` remain. `[146/1.1#4, 146/11#3, 146/11#13]`
- **CHAT-3.** There is one terminal mode. No full-screen or pinned terminal view of any kind is built, because a redrawing view needs its own drawing layer, dependencies and pseudo-terminal tests, and two modes double the tests. `[146/1.1#3, 146/1.3#6, 146/11#14]`
- **CHAT-4.** A terminal interface must remain. No release ships an app for Linux, no app opens over SSH, and `delphi run` answers no card interactively, so without `delphi chat` a card raised there could not be answered at a terminal. Which terminals count for an answer, SSH included, is in **Approval tiers, cards and answers**. `[146/1.3#4, 146/1.3#6, review:g7-f27, review:g1-d02]`
- **CHAT-5.** `delphi chat` is the "console" in which the charter's synchronous approval (`GOVERNANCE.md` §5.4) is given at a terminal. The same holds wherever a text says to answer "in the console". `[146/1.1#5, 146/3#3, 146/7#23, 146/7#27]`

## 2. How it prints

It prints whole lines and never redraws.

- **CHAT-6.** `delphi chat` works in line mode only: it reads a line, sends it, and prints what comes back as whole lines. It never writes control sequences for cursor movement, erase, the alternate screen, mouse reporting or bracketed paste. It never rewrites a printed line with a carriage return. This keeps its output ordinary scrollback, so it works over SSH, inside tmux or screen, on Linux and macOS, and with a screen reader. `[146/2.2#3, 146/1.1#3, 146/0#2]`
- **CHAT-7.** It needs no Node or JavaScript. It is part of the `delphi` program and starts no other program to draw. `[146/2.2#4, 146/1#17]`
- **CHAT-8.** Reply text is printed as the daemon's `delta.frame` events arrive. Writes are joined to at most one each 16 ms (`REVIEW.md` `REV-TRAP-03`) and only append. A finished reply is not printed again. `[146/2.2#6, 146/7#26]`
- **CHAT-9.** A reply longer than a screenful is cut and saved whole. `/more` prints the rest. `[146/2.2#6]`
- **CHAT-10.** `delphi chat` has no animation in any mode: no spinner, blinking badge, live line or clock. `DELPHI_REDUCE_MOTION=1` and `NO_COLOR` therefore change nothing about motion. `/reduce-motion` is accepted and says so in one line. `[146/2.2#18, 146/6#7]`
- **CHAT-11.** It writes no colour codes when `NO_COLOR` is set, when `TERM=dumb`, or when standard output is not a terminal. Otherwise it may colour role names and tiers. `[146/2.2#18]`

## 3. Driving work

A typed line is a prompt to the team.

- **CHAT-12.** A line is a prompt to the team. `@role text` addresses one role. `[146/2.2#5]`
- **CHAT-13.** `/stop` cancels this console's running tasks through `task.cancel`. Ctrl+C does the same while a task runs. A task waiting on a card is cancelled too, and its action never runs. `[146/2.2#5, 146/6#6]`
- **CHAT-14.** With nothing running, one Ctrl+C says how to leave, and two within two seconds leave. Leaving never stops the daemon. `[146/2.2#5, 146/6#6]`

### Cards

The tiers, the exact prompt words, the input boundary and the terminals that give no approval evidence are in **Approval tiers, cards and answers**. This section holds what `delphi chat` does with a card. A yes typed at the terminal counts while seats and the operator's own commands run, and inside tmux or screen on this machine (decided, not built). When Delphi can see that the session came in over SSH, a yes there is refused, and the operator answers in the app or by a relay reply. `[review:g1-d01, review:g1-d02]`

- **CHAT-15.** When a card arrives, `delphi chat` prints the card text the daemon built and then one prompt line that lists the answers. `[146/2.2#7]`
- **CHAT-16.** The answers are these. The slash forms `/y /a /s /n /d` also work. `[146/2.2#8, 146/2.2#9, 146/2.2#10, 146/6#4]`

  | Typed | Effect | Offered on |
  | :-- | :-- | :-- |
  | `y`, `yes` | allow | every card |
  | `n`, `no`, an empty line | deny; the default is the safe answer | every card |
  | `a` | allow similar | cards that are not Red |
  | `s` | allow for this session | cards that are not Red |
  | `d` | show the full payload; answers nothing | every card |

- **CHAT-17.** A Red card takes no similar or session answer; the daemon refuses them. At a terminal `y` allows it, as it does any card. `[146/2.2#9, review:g7-f24, review:g1-c29]`
- **CHAT-18.** Any other line is not an answer. It is handled as an ordinary prompt or command, and the prompt line is printed again under it. `[146/2.2#11]`
- **CHAT-19.** A line that arrives within 300 ms of the card being printed is ignored as an answer, and the prompt is printed again. No line typed before a card appeared answers it. This is the focus guard, `chat::FOCUS_GUARD`. `[146/2.2#12, 146/3#7]`
- **CHAT-20.** An answer goes through `approval.resolve` and carries the blake3 hash of the payload that was printed. It is bound to the workspace, the card, the exact action and the expiry. The daemon refuses the answer if the card's action has changed. `[146/2.2#13, 146/3#3]`
- **CHAT-21.** Red cards always ask the operator. No flag, setting, environment variable or `allow_session` answers a Red card in `delphi chat`, and none answers a card of any tier for the operator. A Red card is answered only by the operator's typed allow, by the app, by the relay, or by an authorization under `GOVERNANCE.md` §5.4, §5.10 and §5.12. `[146/2.2#14, 146/3#7]`
- **CHAT-22.** From a pipe, `delphi chat` answers no card of any tier, because a pipe is a script and not the operator at a keyboard. It prints the card and `answer it in the app, or run delphi chat at a terminal`. The card then takes its normal course: another client answers it, or it is denied on timeout. `[146/2.2#14, 146/11#6, 146/11#16]`
- **CHAT-23.** A script that needs a card answered uses `delphi run` with a policy (Amber) or with an authorization the operator ratified (Red). See **Headless runs, timers and pre-authorized tests**. `[146/3#4, 146/11#16]`

## 4. Sessions, the seat and commands

- **CHAT-24.** `/new` calls `session.new`. The screen is not cleared. A line such as `session 4 began` is printed only after the daemon acknowledges. If the daemon cannot be reached, the session stays as it was and `delphi chat` says so. `[146/2.2#15, 146/6#8, 146/7#14]`
- **CHAT-25.** `/context` and `/context full` print the report of `session.context`. `[146/2.2#15, 146/6#8]`
- **CHAT-26.** `/missions` and `/mission` work as today, and `--mission <id>` reopens a mission. On attach, `delphi chat` prints the history of the session it joins. `[146/2.2#15, 146/6#9]`
- **CHAT-27.** `/export` is not in `delphi chat`. The app exports; `delphi sessions --full` prints a mission's sessions at a terminal. `[146/2.2#15, review:g7-f26]`
- **CHAT-28.** `delphi chat` claims the driver seat with both of its connections, and `--take` takes it. While another console holds the seat, `delphi chat` is refused with the seat's own words and exit code 4 unless `--take` is given. The app never holds, takes or frees the seat ("Driving work from the app"). This rule holds until R1. The driver seat goes with the full-screen console, and `delphi chat` gets none of its own: after that the app and `delphi chat` can be open together, and the first answer to a card counts (decided, not built). The seat itself is in **The daemon, one per workspace**. `[146/2.2#16, 146/6#8, 146/7#22, review:g4-d18]`
- **CHAT-29.** When the daemon restarts, `delphi chat` reattaches, prints one line saying so, and picks up the session. `[146/2.2#17]`
- **CHAT-30.** After the operator has answered yes to the project-history question, `delphi chat` shows the first-run history notice once, on attach, through `history.notice`. `[146/17.1#27, 146/17.1#28, 146/17.1#32]`
  - It is shown only when standard input and output are a terminal and the chat is not inside an agent seat or a host's shell. `[146/17.1#29]`
  - It is marked shown only after it was written to that terminal. An attach that fails the check, or a chat that ends before the write, leaves it unshown. `[146/17.1#29, 146/17.1#30]`
  - Two attaches at the same moment may both show it, because a repeat is preferred to a loss. `[146/17.1#30]`
  - The app may show it too; that is not required here. `[146/17.1#31]`

### Commands

- **CHAT-31.** `delphi chat` has these commands. `[146/2.2#19, 146/11#7]`

  | Group | Commands |
  | :-- | :-- |
  | Driving work | `/build`, `/merge`, `/council`, `/distill`, `/timer`, `/resume`, `/pause`, `/stop`, `/more` |
  | Cards and decisions | `/y`, `/a`, `/s`, `/n`, `/d`, `/decisions`, `/ratify` |
  | Sessions | `/new`, `/context`, `/mission`, `/missions` |
  | Limits and roles | `/budget`, `/permissions`, `/solo`, `/quarantine`, `/unquarantine` |
  | Settings and curation (section 5) | `/settings`, `/pace`, `/attest`, `/validate` |
  | Reading and leaving | `/help`, `/usage`, `/models`, `/agents`, `/sources`, `/reduce-motion`, `/quit` |

  `/distill` leaves `delphi chat` when the full-screen console is deleted. Distilling is then a terminal command that the app shows (row 75). (decided, not built) `[review:g8-d33]`

- **CHAT-32.** Any other console command answers `not in delphi chat: <where it is>`, naming the app screen or the terminal command that does the act. `[146/2.2#19]`
- **CHAT-33.** Every such hint must reach something that works. The hints for `/pin`, `/notes`, `/follow`, `/resume-host` and `/export` are to name the app, which now has these acts. The first four name `delphi chat --full-screen`, a flag that R1 deletes, and the last names `delphi sessions --full`, which prints and does not export. The hint that says `/sources` is not in chat is removed, because chat has its own `/sources`. (decided, not built) A test parses each hint's command against the `CMDS` table and holds each app screen name to a screen that exists. (approved, not built) `[146/17.2#2, review:g7-f26, review:g7-f29]`

### Flags

- **CHAT-34.** The flags are as follows. Until R1 deletes the old consoles, every flag works as it does today. The inline console goes in R1 too. `[146/2.2#20, 146/11#5, 146/11#15, review:g7-f30]`

  | Flag | What it does |
  | :-- | :-- |
  | `--workspace`, `--mission`, `--home` | stay |
  | `--take` | takes the driver seat until R1, when the seat goes (CHAT-28) |
  | `--full-screen` | opens the frozen full-screen console until R1, which removes the flag |
  | `--plain`, `--inline`, `--no-mouse` | until R1: work as today. For one minor release after R1: accepted and ignored, with one line saying so. After that: refused |

## 5. Settings, pace, key facts and held research

Four commands carry the console's settings and curation acts. Each uses the same daemon method and parameters as the console, or the same library call as the terminal command.

- **CHAT-35.** `/settings`, `/pace`, `/attest` and `/validate` are listed in `/help` from `chat.rs` (`CHAT_ONLY`), not from the frozen `ui/src/commands.json`. `[146/12.5#2]`
- **CHAT-36.** Text that did not come from the operator is drawn through `chat::flat`: a proposal's text, reason and value; key-fact cards; titles and URLs of held research. A proposal's reason can be agent text, and it must not be able to draw a fake prompt. `[146/12.5#5, 146/12.5#17, 146/12.5#26, 146/12.8#9]`
- **CHAT-37.** Until R1, the changing acts of `/settings` and of `/validate` need the driver seat (CHAT-28). Without it they are refused with the seat's own words. `[146/12.5#39, 146/12.8#6]`

### /settings

- **CHAT-38.** With no argument, `/settings` prints `settings.get` as lines: each role's tier, `pace`, `reduce_motion`, the budget, and the waiting proposals with their ids. `[146/12.5#4]`
- **CHAT-39.** The changing forms send these calls. A change is printed once, from the daemon's event. `[146/12.5#6, 146/12.5#7, 146/12.1#8, 146/12.8#5]`

  | Form | Call |
  | :-- | :-- |
  | `/settings set <key> <value>` | `settings.set` |
  | `/settings accept <id>` | `settings.accept` |
  | `/settings dismiss <id>` | `settings.dismiss` |
  | `/settings reset <role>` | `settings.set {key: "role_tier.<role>", value: "default"}` |

### /pace

- **CHAT-40.** With no argument, `/pace` prints the current pace and the three words. `sprint`, `balanced` or `frugal` sends `settings.set {key: "pace", value}`. The daemon holds the pace, which lasts until the daemon stops. `[146/12.5#9, 146/12.5#10, 146/12.5#11]`

### Which settings moves narrow

- **CHAT-41.** One function decides whether a settings move narrows: `settings_narrow::allowed(current, key, value)` in `crates/delphi-core`. Every interface that needs the distinction uses it. `[146/12.5#12, 146/12.5#15, 146/12.8#12]`

  | Allowed as narrowing | Refused |
  | :-- | :-- |
  | `reduce_motion`, either value | `role_tier.<role>` and `reset` |
  | `pace` toward `frugal` from the current value | `pace` away from `frugal` |
  | `solo` on | `solo` off |
  | | `mission_budget_usd` |
  | | any key the function does not list |

  `[146/12.5#13, 146/12.5#14, 146/12.8#11]`
- **CHAT-42.** At a terminal and from a pipe, `/settings` and `/pace` send the full set of moves, narrowing or not. Only inside an agent seat are they held to the narrowing ones (CHAT-52). The other moves need a place to be made, and these commands are it, along with `/solo` and `/budget`. `[146/12.9#3, 146/12.9#12, 146/12.2#52, 146/12.2#53, 146/12.2#54, 146/12.2#55, 146/12.2#56, 146/12.2#57, 146/12.2#58, review:g7-d16]`

### /attest

- **CHAT-43.** `/attest [<page-id>]` lists the open key-fact cards exactly as `delphi kb attest --list [<page-id>]` does. `/attest y <claim-id>` and `/attest n <claim-id>` confirm or reject one, as `delphi kb attest --yes|--no` does. `[146/12.5#17, 146/12.5#18]`
- **CHAT-44.** It calls the same library functions in process. It starts no program, and it calls no daemon method. `[146/12.5#19]`
- **CHAT-45.** This is the key-fact check, not the steward's signing card. The signing card uses `xenia.attest.prepare` and `xenia.attest.decide` and belongs to `delphi xenia`. `[146/12.1#15, 146/12.7#4, 146/12.7#5]`

### /validate

- **CHAT-46.** `/validate [list | pass | ratify <n…> | discard <n…>] [project=<name>]` works on research held back from the knowledge base. `[146/12.5#22]`
  - `list` numbers the held entries, through `pending.list`. `[146/12.5#23]`
  - `pass` runs `pending.pass`. `[146/12.5#25]`
  - `ratify` and `discard` take numbers from the last list of the same project and send each entry's `rel`. A number not in that list is refused. `[146/12.5#24]`
- **CHAT-47.** Ratified entries are noted, not validated. `[146/12.5#26]`
- **CHAT-48.** `delphi validation` does not reach held research. It works on validated facts and the claim queue. `[146/12.1#18]`

### From a pipe, or inside an agent seat

- **CHAT-49.** From a pipe, `delphi chat` refuses each act below with one line that names where to act, and sends nothing. The rule is the same as for cards: a script is not the operator at a keyboard. Attesting, approvals and ratification therefore stay at a terminal. Changes to pace, solo mode, settings and the budget are sent, so that the operator's own scripts work (decided, not built). Reading forms are always sent. At a terminal every act is sent. `[146/12.5#27, 146/12.5#37, 146/12.8#50, 146/12.8#51, 146/12.8#52, 146/12.8#57, review:g7-d16]`

  | Refused from a pipe | Still sent from a pipe |
  | :-- | :-- |
  | | `/budget <usd>`, higher or lower |
  | `/permissions <mode>` | `/permissions revoke` |
  | `/ratify` apply | reject |
  | `/unquarantine` | |
  | | `/solo on`, `/solo off`, and a bare `/solo` |
  | `/merge` | |
  | `/decisions ratify` | revert |
  | | every `/settings` and `/pace` move, accepting or dismissing a proposal included |
  | `/attest y`, `/attest n` | the list |
  | `/validate pass`, `ratify`, `discard` | `list` |

  `[146/12.5#28, 146/12.5#29, 146/12.5#30, 146/12.5#31, 146/12.5#32, 146/12.5#33, 146/12.5#34, 146/12.5#35, 146/12.5#36]`
- **CHAT-50.** A bare `/solo` flips the mode, from a pipe as at a terminal. Inside an agent seat it is refused, because it could turn solo off. (decided, not built) `[146/12.5#32, review:g7-d16]`
- **CHAT-51.** Inside an agent seat, if `delphi chat` cannot read the current budget, it refuses `/budget <usd>`, because it cannot tell whether the cap would rise. (decided, not built) `[146/12.5#44, review:g7-d16]`
- **CHAT-52.** Inside an agent seat, `delphi chat` refuses the acts of `/attest` and `/validate`, and every `/settings` or `/pace` move that `settings_narrow::allowed` refuses. It also refuses `/solo off`, a bare `/solo`, and a `/budget` above the current cap (decided, not built). Solo off and a higher budget can spend other model families' tokens, so an agent does not make those changes for the operator. It takes itself to be in a seat when `DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN` or `DELPHI_SEAT` is set. `[146/12.5#38, 146/12.1#25, review:g7-d16]`
- **CHAT-53.** Neither check is a security boundary. A pseudo-terminal counts as a terminal, a command can unset the seat variables, and a script with a console token can reach the daemon directly. A script can also run `delphi kb attest --yes <claim-id>` itself, so the `/attest` refusal adds little and is kept so that the rule is uniform. `[146/12.5#37, 146/12.5#38, 146/12.5#25, 146/12.5#21, 146/12.8#58, 146/12.8#59, 146/12.8#60, 146/12.8#61]`

## 6. What bare delphi opens

`delphi` with no subcommand opens the app when it can, and otherwise runs `delphi chat`.

- **CHAT-54.** `delphi` first runs `start::preflight`, which sets up whatever is missing at a terminal, and asks the project-history question. `[146/2.3#2]`
- **CHAT-55.** It then opens the app when all of these hold. Otherwise it runs `delphi chat` with the same arguments. `[146/2.3#3]`

  | Condition | Detail |
  | :-- | :-- |
  | The app is found | `app_cmd::find_app` looks at `DELPHI_APP`, the build beside this program, `/Applications/Delphi.app` and `~/Applications/Delphi.app`; and `app_cmd::START_ENABLED` is on |
  | No opt-out | the operator has not run `delphi app opt-out` |
  | A display is available | macOS: none of `SSH_CONNECTION`, `SSH_CLIENT`, `SSH_TTY` is set. Linux: `DISPLAY` or `WAYLAND_DISPLAY` is set and no SSH variable is. Elsewhere: never |
  | A terminal | standard input and output are both a terminal; a script gets `delphi chat` |
  | Not in an agent seat | inside an agent seat `delphi` opens `delphi chat`, never the app `[review:g7-f28]` |
  | No console-only flag | none of `--take`, `--mission`, `--plain`, `--inline`, `--no-mouse`, `--full-screen` |
  | The default home | `--home` was not given, or names the default home |

  `[146/2.3#4, 146/2.3#5, 146/2.3#6, 146/2.3#7, 146/2.3#8, 146/2.3#9]`
- **CHAT-56.** A `--home` other than the default runs `delphi chat`, so that a scratch run stays in its terminal and never pairs the app to a temporary home. `delphi app --home <dir>` still opens the app on a scratch home when asked for. `[146/11#5, 146/11#15]`
- **CHAT-57.** Releases build the app for macOS only. No release ships a Linux app, so on Linux `delphi` runs `delphi chat`. If an app is present there, the code opens it when the conditions of CHAT-55 hold. `[146/1.1#6, review:g7-f27]`
- **CHAT-58.** Opening uses the start path of `delphi app`, with the same ticket and pairing. No new place starts a process. It prints `opened the Delphi app on workspace "<name>"; delphi chat is the terminal interface` and exits 0. The app keeps running and the terminal is free. `[146/2.3#10, 146/3#5]`
- **CHAT-59.** On a workspace that is not paired, `delphi` pairs the app, as `delphi app` does. The key gets the grants that pairing gives; see **The app's boundary, key and grants**. `[146/11#8, 146/11#18, 146/3#5]`
- **CHAT-60.** If opening fails, because the app exits at once or pairing is refused, `delphi` says why in one line and runs `delphi chat`. `[146/2.3#11]`
- **CHAT-61.** The decision is one pure function, `start::interface(env, flags, found, opted_out)`, which returns `App` or `Chat` and is tested on its own. `[146/2.3#12]`
- **CHAT-62.** The SSH variables are the only signal that a macOS session is remote. A session reached another way, such as a remote desktop, opens the app and cannot be detected. The operator's own answer given there is to count as an answer at this machine (decided, waits for the charter change). Until the operator ratifies that wording, it counts as a relay answer under `GOVERNANCE.md` §5.4. Delphi cannot see who moves the mouse, and an agent that controls the screen must never answer for the operator. `[146/10#6, review:g7-d17]`

## 7. The freeze

- **CHAT-63.** `ui/` is frozen. A pull request may change it only to fix a bug, a flaky test included, or to keep it working after a daemon protocol change. It gets no new command, view, key or setting. `[146/2.4#2, 146/0#2]`
- **CHAT-64.** A new operator-facing feature goes to the app. It goes to `delphi chat` only if it is needed to drive work or answer a card. `[146/2.4#2]`
- **CHAT-65.** The console is being retired rather than repaired because its costs do not end with its flaky tests. It needs its own CI job and a second build in every release. Its pseudo-terminal tests are the main source of flaky runs, and each fix has found a new cause. Its golden screens conflict between parallel pull requests. Every feature is built twice. `[146/1#10, 146/1#11, 146/1#12, 146/1#13, 146/1#14, 146/1.2#3]`

## 8. The parity gate

R1 starts only when every row of the checklist in section 9 is closed with evidence or waived by the operator, the console's tests have moved, and a one-day trial has passed or been waived.

### Closing a row

- **CHAT-66.** Merged work alone closes no row. A row closes only with evidence of its kind, written on its ledger line. `[146/12.3#3, 146/12.3#24, 146/2.1#12, 146/12.3#2]`

  | Row status | Evidence that closes it |
  | :-- | :-- |
  | covered by a slice | the merged pull request; one named test that exercises the row's act; the slice's tracker row in state `built` or `merged` |
  | `app (main)`, `terminal`, or chat as it exists | the feature or command as it is on `main`, and either a named test that exercises it or a recorded check |
  | `dropped` | the decision that dropped it: the operator accepted the drop |
  | `waived` | the operator's own words waiving the row, with the date and the row (CHAT-116) |
  | `gap`, `owed`, or evidence that is missing, failed or was not run | none; the row stays open |

  `[146/12.3#4, 146/12.3#5, 146/12.3#6, 146/12.3#7, 146/12.9#7, 146/2.1#8]`
- **CHAT-67.** A recorded check states the date, `delphi --version`, what was run on a scratch home, and what it did. It is enough for the rows covered on `main` where no test exists, because a new test for each old row would protect little that the one-day trial does not. `[146/12.3#5, 146/12.9#7, 146/12.9#16]`
- **CHAT-68.** A named test must exist as a function under `crates/`, `app/test` or `ui/test`, and must not be ignored or skipped. The code that finds test titles in TypeScript files states its limits. `[146/12.3#8, 146/12.10#6]`
- **CHAT-69.** A `terminal` row is kept at a terminal on purpose and counts as covered. Parity means every act has a place, not that every act is in the window. A `terminal` row records only that a terminal way exists; it does not say that the app lacks the act. The app may change and ratify settings. `[146/2.1#7, 146/11#9, 146/11#19, 146/5#3, review:g7-c02]`
- **CHAT-70.** Naming a terminal command for a row does not close it. The evidence must show the act succeeding, not only being refused, and must cover each outcome the row names. `[146/14.3#2, 146/15.2#2]`
- **CHAT-116. The operator may waive an open row.** The operator can waive any open checklist row, or the one-day trial, by saying so in their own words. No spec change is needed. The ledger records the words verbatim, the date and the row, with the status `waived`; for the trial, `day-trial:` says `waived`. A waived row or trial needs no other evidence, rehearsal or live check. Only the session that holds the operator's words may write the waiver, because it is a record and not proof of who wrote it. The operator still merges the deletion at a terminal. (decided, not built) `[review:g7-d02]`
- **CHAT-71.** Apart from `waived`, a row changes status only by an approved change to this checklist. Making it `terminal` names a command with a recorded check; making it `dropped` needs the operator's acceptance. Halting the app work changes no row's status. `[146/12.4#5, 146/12.4#6, 146/5.3#2, 146/12.8#47]`
- **CHAT-72.** A gap may be closed by a different means than the one the checklist names, if R1's pull request says so. `[146/2.1#9]`
- **CHAT-73.** Something the console does that the checklist missed is added as a new row, open until closed. `[146/2.1#11, 146/10#7]`

### Evidence some terminal rows must show

- **CHAT-74.** These rows need the following evidence. `[146/14.3#2]`

  | Row | The evidence shows |
  | :-- | :-- |
  | 7, 11 | a named test of chat `/build` and of chat `/quarantine` `[146/13.2#2]` |
  | 9 | a timer set with chat `/timer`, listed and cancelled, with `delphi timers list` agreeing `[146/15.2#2]` |
  | 10 | `/solo` on, and `/solo off`, at a terminal; and the refusal of `/solo off` and a bare `/solo` inside an agent seat `[146/14.3#3, review:g7-d16]` |
  | 12 | the entire reply drawn inert after `Show all`, not only its start. The test is `app/test/parity_146_rows.test.tsx::spec 146 row 12 mounted: a long reply in Chat shows its start, and Show all draws the whole reply in place, inert` `[146/16.1#5, 146/16.1#6, 146/16.2#2]` |
  | 22 | `delphi decisions ratify` and `reject` on real provisional decisions, each on its own fixture, with the outcome recorded and an unratified decision still blocking the merge. A parse test of `/decisions` is not evidence `[146/14.3#7, 146/14.3#12]` |
  | 28 | `/validate` `list`, `pass`, `ratify` and `discard` on held entries, with a number from another project's list refused. The console's "promote" is `pass`, not a separate act `[146/14.3#6]` |
  | 29 | `delphi retro accept` refused while the daemon runs, with nothing applied; then accepted after a clean stop with a typed yes, and the rule still there after a restart. `reject` is exercised separately and applies nothing. The ledger line notes that accepting needs the daemon stopped `[146/14.3#8, 146/14.3#12, 146/14.5#5]` |
  | 30 | `delphi teach` at a terminal, with no typed yes, printing the rule, where it applies and the undo command; the lesson kept with its provenance (decided, not built; today it asks for a typed yes) `[146/14.3#9, review:g8-d13]` |
  | 41 | `/settings set` and `reset` on a role tier, read back; a real proposal accepted, with the change applied; and one dismissed, with the setting unchanged `[146/14.3#5]` |
  | 43 | `/pace` moving to `sprint` and to `frugal`, read back from `settings.get` `[146/14.3#4]` |

- **CHAT-75.** Rows 10, 28, 41 and 43 have named tests in `crates/delphi/tests/chat_line.rs` and `chat.rs`, and the ledger names one for each. Row 30 has `teach_and_unteach_refuse_stdin_that_is_not_a_terminal_and_write_nothing` in `crates/delphi/tests/cli.rs`, and `ac1_teach_writes_the_lesson_with_its_goal_and_provenance_and_the_next_pack_carries_it` in `learn_teach_tests.rs`. `[146/14.3#10, 146/14.3#11]`

### The rehearsal and the live checks

- **CHAT-76.** Six rows have no terminal fallback: 19, 33, 36, 39, 46 and 51. Each also needs a passing rehearsal on the bundled app of a release that carries the slices: the workflow end to end, in the app only. `[146/12.3#9]`
- **CHAT-77.** Each rehearsal line records: `[146/12.3#10]`
  - the date, `delphi --version` and the app's version;
  - the outcome: `pass`, `fail` or `not run`;
  - whether the key held `private`, and how it got it: the pairing offer or `delphi app grant <name> private`;
  - `operator-said:`, the operator's own words accepting the result, verbatim.
- **CHAT-78.** All six rows need `private`. Row 33 needs it because choosing opens the Council's decision through `app.decision_get`, which is under `private`. A run with `private: no` leaves the row open until it is rehearsed again. `[146/12.3#11]`
- **CHAT-79.** Row 19's rehearsal answers three things and records whether the key held `review`, which `app.digest_review` needs: `[146/12.3#12]`
  - a raised decision that is not a Council's (a `question` or `release` decision), from the generic card;
  - one digest item through `app.digest_answer` (a claim review or a staged note);
  - one through `app.digest_review` (an acquisition, a consolidation proposal, a provisional note or the accept-all card).
- **CHAT-80.** Row 33's rehearsal answers a Council's request to choose, not only Follow. `[146/12.3#13]`
- **CHAT-81.** Rows 1, 2, 4, 5, 6, 14, 18, 42 and 57 also need a recorded live check, passed on the bundled app. Between them the checks cover driving, cancel and Stop all, the Work view, reconnecting, reduced motion, and the title and Dock badge, each as its row needs. `[146/12.3#14]`

### The one-day trial

- **CHAT-82.** The operator drives a working day from the app and `delphi chat` alone, with no `delphi-ui`. This is a gate, because nobody has shown that the app is usable as the only interface; only the operator's waiver lifts it (CHAT-116). Anything reached for and missing becomes a row, and each such row is closed or waived before R1. `[146/12.3#23, 146/8#17, 146/10#2, review:g7-d02]`
- **CHAT-83.** The ledger's `day-trial:` line records the date, the versions, `pass`, `fail` or `waived`, the rows the day added, and `operator-said:`. `[146/12.3#23, review:g7-d02]`

### The ledger

- **CHAT-84.** The parity ledger is `missions/2026-12-03-app-control-plane-138a/146-parity-ledger.md`. `[146/12.3#15, 146/12.10#7]`
  - It has one line for each checklist row, with the row, its status, what closed it, its evidence and its tracker row. `[146/12.3#16]`
  - It has a rehearsal column for the six rows, and a live-check column for the rows of CHAT-81. `[146/12.3#17]`
  - It holds the table of moved tests (section 10), the `day-trial:` line, and a `halt:` line with the date and the operator's words if the operator halts the remaining app work. `[146/12.3#18, 146/12.3#19, 146/12.4#6]`
- **CHAT-85.** Any pull request may add evidence. The ledger is a mission note, so no spec changes when it does. It exists because different sessions close rows over weeks, and a checked file keeps "merged" from passing for "closed". `[146/12.3#20, 146/12.9#15]`
- **CHAT-86.** An agent never writes an `operator-said:` field. Only the operator does, or a session that copies the operator's words verbatim from the operator's own turn. The ledger's head says so. The field is a record of attribution, not proof: the check sees that it is present, not who wrote it. `[146/12.3#21, 146/12.8#63]`
- **CHAT-87.** `delphi lint` checks the ledger (`check_parity_ledger` in `crates/delphi/src/lint.rs`). A cargo test would not do, because ledger edits take CI's fast path, which runs the lint and no cargo test. `[146/12.3#22, 146/12.1#26, 146/12.9#6]`
- **CHAT-88.** The check fails when any of these holds: `[146/12.8#26]`
  - a checklist row has no ledger line; `[146/12.8#27]`
  - a line's status is not one the checklist allows for that row (`waived` is allowed for every row, with `operator-said:` and a date); `[146/12.8#28, review:g7-d02]`
  - a closed line lacks evidence of its kind; `[146/12.8#29]`
  - a named test is not found, or is ignored or skipped; `[146/12.8#30]`
  - a cited tracker row is not `built` or `merged`; `[146/12.8#31]`
  - the table of moved tests is missing. `[146/12.8#32]`
- **CHAT-89.** The checklist's rows and the statuses each may take are kept in a file that the check can read until the old console is deleted, not in a list in code. Today the check reads them from the old spec's text, so replacing that spec first would break the build. (decided, not built) `[146/12.8#45, review:g7-c21]`
- **CHAT-90.** Once `ui/` no longer exists, the check also fails on any open row, and on a `day-trial:` line that is absent, neither `pass` nor `waived`, or without `operator-said:`. A waived row is not open. R1's own CI therefore enforces the gate. `[146/12.3#26, 146/12.8#41, 146/12.8#42, review:g7-d02]`
- **CHAT-91.** R1's pull request carries the ledger, with a link for each row to the merge that closed it, or the waiver. The operator checks it when merging at the terminal. `[146/2.1#10, 146/12.3#25, 146/12.3#27]`

### What R1 waits on

- **CHAT-92.** R1 waits on the work below. Evidence may come in any pull request before R1 starts. `[146/12.3#29, 146/14.4#3]`

  | Group | Slices |
  | :-- | :-- |
  | App prerequisites | 138b H1, H2, H3 `[146/12.3#30]` |
  | App slices that close rows | 138b P1, P2, P3, P4a, P4b, P6, P7, P8, P9 `[146/12.3#31, 146/12.3#32, 146/15.3#2, 146/16.3#2]` |
  | Live checks and rehearsal | 138b H6 `[146/12.3#33]` |
  | This chapter's work | C2, O1, T1, A1-C3, G1, G2, G3, G4 `[146/12.3#34, 146/17.3#7]` |
  | Rows 73, 74, 75 and 76 | no slice is named yet `[review:g4-d29, review:g2-d14, review:g8-d33, review:g3-c14]` |
  | The two frozen-console chapters | the live daemon rules in both have moved to other chapters, before those chapters are deleted `[review:g7-c20]` |

- **CHAT-93.** R1 does not wait on 138b K1, K2, H4 or H5, on the app's batch-answer work (138c), or on 138b P5, C1, C2 and C3. P5 and the C slices are not built for this retirement. A later one would add app coverage and change no gate. `[146/12.3#35, 146/13.3#2, 146/14.4#2, 146/14.4#3]`

## 9. The parity checklist

The status words are:

- `app`: covered in the app. A slice name is what the row's evidence must show merged.
- `terminal`: kept at a terminal on purpose, with the command named.
- `chat`: covered by `delphi chat`.
- `dropped`: not carried over.
- `waived`: still open, and accepted as it is by the operator's own words (CHAT-116).

- **CHAT-94.** Driving work: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 1 | Type a prompt to the team | app (138a D1, D2); chat `[146/5.1#4]` |
  | 2 | Address one role with `@role` | app (138a D1); chat `[146/5.1#5]` |
  | 3 | See a reply as it is written | app (138b P7): draw `delta.frame` in the Work view `[146/5.1#6, 146/12.2#33]` |
  | 4 | Hold the driver seat; `--take` | app (138a D1, D2); chat `[146/5.1#7]` |
  | 5 | Stop a task | app (138a C1, L1); chat `/stop` `[146/5.1#8]` |
  | 6 | See every task, its state and why it stopped | app (138a L1, the Work view) `[146/5.1#9]` |
  | 7 | `/build [--optimistic]` | terminal: chat `/build [--optimistic]`. The app sends no build request `[146/13.1#3]` |
  | 8 | `/resume`, `/pause` after a restart | app (138b P6): a restart banner with Resume and Leave paused `[146/5.1#11, 146/15.1#6]` |
  | 9 | `/timer` set, list, cancel | terminal: chat `/timer [@role] <span> <note>`, `/timer list`, `/timer cancel <id>`; `delphi timers [list \| set \| cancel]` `[146/15.1#2, 146/15.1#3, 146/15.1#4]` |
  | 10 | `/solo` | terminal: chat `/solo` `[146/14.2#4]` |
  | 11 | `/quarantine`, `/unquarantine` | terminal: chat `/quarantine`, `/unquarantine`. The app has no quarantine yet (row 74) `[146/13.1#4]` |
  | 12 | `/more` | app: a long reply shows its start, and `Show all` draws the whole reply in place, inert. A separate reply page is not required for this gate `[146/16.1#2, 146/16.1#3, 146/16.1#4]` |
  | 13 | First run; no model yet | app (the Start screen) and terminal (`start::preflight`) `[146/5.1#16]` |
  | 14 | Reattach after a daemon restart | app (138a L1); chat `[146/5.1#17]` |

- **CHAT-95.** Cards and decisions: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 15 | Allow or deny any card, Red included | app (138a A1, A2) `[146/5.1#19]` |
  | 16 | Allow similar, allow for the session | app (138a A1, A2) `[146/5.1#20]` |
  | 17 | See a card's full payload | app (138a A2) `[146/5.1#21]` |
  | 18 | Every waiting card in one list | app (138a A2, L1) `[146/5.1#22]` |
  | 19 | Everything the operator owes, and answering every raised decision (`spec`, `question`, `council`, `release`, `budget`) and every digest item (claim reviews, staged notes, provisional notes, acquisitions, consolidation proposals, the accept-all card) | app (138b P1, the owed list; P2, the generic decision card: `app.decision_get`, `app.decision_resolve`, `app.digest_answer`, `app.digest_review`). No fallback `[146/12.2#7, 146/14.4#4]` |
  | 20 | Approval mode | terminal: chat `/permissions` `[146/5.1#24, 146/7#11]` |
  | 21 | `/ratify` proposals | terminal: chat `/ratify`. The app ratifies settings too `[146/5.1#25, review:g7-c02]` |
  | 22 | An optimistic build's provisional decisions | terminal: `delphi decisions`; chat `/decisions`. The app lists them read-only `[146/14.2#7]` |
  | 23 | `/merge`: the gates and merge card again for a kept branch | terminal: chat `/merge`. The merge card itself is answered in the app `[146/5.1#27]` |
  | 24 | `/budget` | app to show; terminal: chat `/budget` to change `[146/5.1#28]` |
  | 25 | `/xenia`: the org store and the steward's signing card | terminal: `delphi xenia`. Signing stays with the operator at a terminal `[146/5.1#29]` |
  | 26 | `/org`: bundles, goals, perspectives | app (138b P7) for the read view; terminal: `delphi bundle` to add, update and remove. `delphi bundle list` shows bundles only, so it does not replace the read view `[146/5.1#30, 146/12.2#39, 146/12.4#15]` |
  | 27 | `/attest`: check facts taken from a saved summary | terminal: `delphi kb attest`; chat `/attest` `[146/12.2#9, 146/12.9#5]` |
  | 28 | `/validate`: held research | terminal: chat `/validate`. The app shows what is pending `[146/14.2#8]` |
  | 29 | `/retro`: accept or reject proposed rules | terminal: `delphi retro accept` and `reject`; both need a terminal and a typed yes, and `accept` needs the daemon stopped. The app lists proposed rules `[146/14.2#9]` |
  | 30 | `/teach`: a lesson as typed | terminal: `delphi teach`, which will ask for no typed yes (decided, not built) `[146/14.2#10, review:g8-d13]` |

- **CHAT-96.** Councils and sessions: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 31 | Start a Council | app (138b P2): `council.start` under `control`; also chat `/council` `[146/5.1#36, 146/12.2#40]` |
  | 32 | Watch a Council | app (the Council screen) `[146/5.1#37]` |
  | 33 | Follow a Council, and choose when it asks | app (138b P2). No fallback `[146/5.1#38, 146/12.2#41]` |
  | 34 | `/new` | app (138b P3): New session under `control`; chat `[146/5.1#40, 146/12.2#42]` |
  | 35 | `/context [full]` | app (138b P3); chat `[146/5.1#41, 146/12.2#43]` |
  | 36 | `/export`, `/export all` | app (138b P4a): `app.export` under `private`, every session of the mission. No fallback `[146/12.2#16]` |
  | 37 | List missions, reopen one | app (138b P3) to reopen; terminal: chat, `delphi missions` `[146/5.1#43, 146/12.2#45]` |
  | 38 | Switch project | app (the workspace switcher) `[146/5.1#44]` |
  | 39 | `/history`: the project history, read-only | app (138b P1). No fallback; `delphi history` does not print the records `[146/5.1#45, 146/12.2#46]` |

- **CHAT-97.** Settings and what is running: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 40 | See each role's settings | app (138b P8): `app.settings_get` and the Settings view in the app's prototype layout. The view can also change and ratify settings `[146/16.1#7, 146/16.1#8, review:g7-c02]` |
  | 41 | Change a setting, or accept a proposed one | terminal: chat `/settings`. The app changes settings too; this row records only that a terminal way exists `[146/14.2#5, 146/16.1#9, review:g7-c02]` |
  | 42 | `/reduce-motion` | app: follows the system setting and `DELPHI_REDUCE_MOTION` (138a L1 for the Work view); chat never animates `[146/5.1#49]` |
  | 43 | `/pace` | terminal: chat `/pace` `[146/14.2#6]` |
  | 44 | `/models`, `/agents`, `/usage` | app (Team and Activity, `usage.get`); chat `[146/5.1#51]` |
  | 45 | `/connectors`, and the state of `/mcp` | terminal: `delphi connectors`, `delphi mcp --check` `[146/5.1#52, 146/17.1#6]` |
  | 46 | `/resume-host`: carry a coding tool's handoff into the session as a task | app (138b P3): a Resume button under `control`. No fallback `[146/5.1#53, 146/12.2#47]` |
  | 47 | `/distill`: the writer drafts bundle knowledge | terminal: chat `/distill` `[146/5.1#54]` |

- **CHAT-98.** Knowledge and research: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 48 | Search, preview and read the knowledge base | app (the Knowledge screen) `[146/5.1#56]` |
  | 49 | Cite a document into the prompt | app (138b P4b): "Cite in prompt" into the composer. No terminal fallback is verified: whether the daemon resolves `@<path>` from chat as the console's cite does is unchecked `[146/5.1#57, 146/12.2#48, 146/12.4#16, 146/12.5#43]` |
  | 50 | `/sources`: where answers came from | app (Activity); chat `/sources` `[146/5.1#58, review:g7-f29]` |
  | 51 | The mission notebook | app (138b P1 to read, P4a to pin). No fallback `[146/5.1#59, 146/12.2#49]` |
  | 52 | Save a reply or a file into the knowledge base | app (138b P4b); also `delphi kb import` at a terminal `[146/5.1#60, 146/12.2#50]` |
  | 53 | `/research`, and expanding research | app (138b P9): a new question from the Research front page, and `app.research_cancel`, beside `app.research_ask` and `app.research_continue` `[146/16.1#10, 146/16.1#11, 146/16.1#12]` |
  | 54 | Sources and claims, search pages, the encyclopedia | app (Encyclopedia, DocView) `[146/5.1#62]` |
  | 55 | Links, the reader and pictures | app (DocView) `[146/5.1#63]` |

- **CHAT-99.** Look, terminal mechanics and late additions: `[146/5#3]`

  | # | What the console does | Covered by |
  | :-- | :-- | :-- |
  | 56 | Badges and avatars, animated | app for the small badges; the three-line drawn characters are dropped with the old console `[146/5.1#65, review:g2-d17]` |
  | 57 | The count in the terminal title | app (138a L1): the window title and Dock badge `[146/5.1#66]` |
  | 58 | Palette, contrast, light and dark | app (its own theme) `[146/5.1#67]` |
  | 59 | The help overlay, slash menu, Tab completion, deck navigation | dropped `[146/5.1#68]` |
  | 60 | `/mouse`, text selection | dropped `[146/5.1#69]` |
  | 61 | `/pictures` | dropped `[146/5.1#70]` |
  | 62 | The `!` shell command | dropped; the release notes say so (CHAT-113) `[146/5.1#71, review:g4-d09]` |
  | 63 | Handing over to the inline console on a release mismatch (exit 3) | dropped `[146/5.1#72]` |
  | 64 | The console's half of the error log | chat, through the Rust log (`delphi logs`); the app logs its own errors `[146/5.1#73]` |
  | 65 | `/quit`, the console's form | dropped; chat keeps `/quit` `[146/5.1#74, 146/11#7]` |
  | 66 | The decisions pane's other acts | app (138b P2) for an answer with conditions (`conditions` in `app.decision_resolve`). Dropped: the bulk answer, `decision.retry_brief`, `decision.reply` `[146/12.2#17]` |
  | 67 | `/mcp on\|off` | terminal: `delphi mcp --enable on\|off` (G1) `[146/17.1#7]` |
  | 68 | Refresh a cached search page | terminal: `delphi pages search <query> --refresh` (G2) `[146/17.1#12]` |
  | 69 | Allow every seen Amber card at once | dropped `[146/17.1#16]` |
  | 70 | The learning signal when the operator pins or exports a reply | app, once G3 merges `[146/17.1#20]` |
  | 71 | The first-run history notice | chat (G4) `[146/17.1#27]` |
  | 72 | Say which project a host session works in: `/workspace set`, `show`, `clear`, `sessions` | the app's selector, `delphi workspace` and chat `/workspace` (proposed, not approved) `[146/5.1#75, review:g7-f25]` |
  | 73 | Live signs of a working agent | app: live tokens, "quiet for 3 minutes" and "repeating itself", with a stop button beside them. The cap meter is dropped (decided, not built) `[review:g4-d29]` |
  | 74 | Controls that only the console has: theme review, the administrative card, and the switches for solo mode, blocking and addressing roles | app; chat keeps its commands and can also answer the administrative card. The floor notice is dropped (decided, not built) `[review:g2-d14]` |
  | 75 | The acts specified only for the full-screen console: the change log; the "since you left" recap; the report's operator view; the history notices; reading untrusted shared records; showing a steward what they attest; managing and distilling bundles, with the `/org` views and actions and `/distill` | app to show each; a terminal command does each one. `delphi chat` gets only what is needed to answer a card (decided, not built) `[review:g8-d33]` |
  | 76 | Resume a handoff that has no host envelope | app (decided, not built) `[review:g3-c14]` |

### Why some acts are dropped or left out

- **CHAT-100.** Rows 59 to 63 and 65 are dropped because each works around a limit of a terminal. A window does these things itself, and the operator's own shell is one window away. `[146/11#7, 146/11#17]`
- **CHAT-101.** Row 66's dropped acts lose only a convenience, because every decision can still be answered from the generic card. Asking for a brief again starts a model call, which no app read may do. A typed reply for a model to read is, at a terminal, a prompt to the orchestrator in `delphi chat`. The bulk answer waits for later evidence of use. `[146/12.2#28, 146/12.2#29, 146/12.2#30, 146/12.2#31]`
- **CHAT-102.** Row 69 is dropped because the shortcut made blind approval easier. `delphi chat` and the app answer one card at a time. Each card shows its exact action, scope and expiry, and keeps its deny and timeout behaviour. `[146/17.1#17, 146/17.1#18, 146/17.1#19]`
- **CHAT-103.** There is no `delphi sessions --export`. It would be a second way for content to leave, beside the app's export, and would need its own label check, its own exclusion of history, private-scope and unlabelled items, and its own test that every session is included. `[146/12.2#24, 146/12.2#25, 146/12.2#26]`
- **CHAT-104.** The app has no timers: it sets, lists and cancels none, and its key holds no timer method. Timers set at a terminal keep the daemon's existing behaviour. Timers in the app would first need a decided rule for what a timer does when the seat changes hands, the app's own reconnect included. `[146/15.1#5, 146/15.3#3, 146/15.3#4]`

### Replacements that are not in chat

Four acts of the console needed a small replacement. The history notice is CHAT-30. The other three are here.

- **CHAT-105.** `delphi mcp --enable on|off` sets `[mcp] enabled` by calling `mcp.set` through the daemon, which keeps the daemon's checks. `[146/17.1#8]`
  - It is refused inside an agent seat, and it refuses any value but `on` or `off`. `[146/17.1#8, 146/17.4#5]`
  - With no daemon, or on any connection error, it changes nothing. It says how to start the daemon, or that `[mcp] enabled` can be edited by hand. It never writes `config.toml` itself. `[146/17.1#9]`
  - It prints the new state the daemon reports. `delphi mcp --check` is unchanged; it only reads the host's plugin state. `[146/17.1#10, 146/17.1#11, 146/17.1#4]`
- **CHAT-106.** `delphi pages search <query> --refresh` asks `pages.refresh` for that query instead of serving the cached page. The authorization, outbound policy, budget and workspace scope are the same as for the console's refresh. A refused or failed refresh leaves the cache as it was, and the output never calls a stale page refreshed. Without the flag nothing changes. `[146/17.1#13, 146/17.1#14, 146/17.1#15]`
- **CHAT-107.** `app.notes_pin` and `app.export` append the `answer.accepted` event with the same fields as the console did, so that role learning keeps its signal after R1. `[146/17.1#21, 146/17.1#22]`
  - The daemon appends it only after the pin or export succeeded, bound to the answer shown, on the paired app socket under the `control` key. It takes the answer's id, mission and author from the bound target, never from the request. A refused pin appends nothing. `[146/17.1#23, 146/17.4#16]`
  - There is one event per answer. The key is (mission, answer id), so a pin then an export, a retry, or two calls at once leave one event in all. `[146/17.1#24]`
  - A failed event write does not undo the pin or export. It is written to the error log with the answer's id. `[146/17.1#25]`
  - The event is a learning signal. It ratifies nothing, raises no taint or trust, and grants nothing new. `[146/17.1#26]`

## 10. The retirement pull request

R1 deletes both old consoles in one pull request. (approved, not built)

- **CHAT-108.** R1 is one pull request and travels alone. It touches `.github/**`, a path in `merge-gates.toml`, so the operator merges it at a terminal. It comes after the gate of section 8. `[146/2.4#3, 146/4#12, 146/9#2]`
- **CHAT-109.** Every console-only test has its replacement on `main` before R1 deletes anything, or is listed as deleted with a reason, so that no criterion is ever untested. The ledger's table holds each replacement's name and result, and R1 checks it again. `[146/2.5#11, 146/6#12]`

  | Test of the old console | What it proves | Where the proof moves |
  | :-- | :-- | :-- |
  | `ui/test/seat.test.ts`; e2e `hands_over` | the seat is claimed, held and lost | the app's seat tests; the chat seat test `[146/2.5#3]` |
  | `ui/test/reduce-motion.test.ts` | nothing moves under reduced motion | `app/test/motion.test.ts`; chat never animates `[146/2.5#4]` |
  | e2e `decision_inbox`, `esc_stops` | a card is answered bound to its payload; a task waiting on a card is stopped and nothing runs | chat card and stop tests; the app's card tests `[146/2.5#5]` |
  | e2e `full_screen`, `survives_a_daemon_restart` | attach, send, replay, reattach | chat attach test; `the_plain_console_is_still_there_and_gives_the_same_answers`, which stays `[146/2.5#6]` |
  | e2e `research_panels`; `research`, `archives`, `library`, `pages` and `links*` tests in `ui/test/` | search, cite and pin in the knowledge window | the app's tests under `app/test/`; no terminal replacement `[146/2.5#7]` |
  | e2e `terminal_is_given_back`, the `NO_COLOR` runs, the inline console's three tests | the screen is restored; no colour under `NO_COLOR` | chat line-mode and colour tests `[146/2.5#8]` |
  | e2e `a_new_session_clears_the_screen_and_the_context_and_export_all_covers_both_sessions` | `/new` and `/export all` | the chat `/new` test; `/export all` goes with the console `[146/2.5#9]` |
  | the other `ui/test/*.test.ts` files and golden screens | the console's own drawing | deleted with it `[146/2.5#10]` |

- **CHAT-110.** R1 removes: `[146/2.4#4]`
  - `ui/` whole; `[146/2.4#5]`
  - the `ui (node)` job in `ci.yml`, the `delphi-ui` build and packaging steps in `release.yml` and `dev.yml`, `delphi-ui` in the Homebrew formula step, and the fast-path rules that name `ui/`; `[146/2.4#6]`
  - `delphi-ui` in `install.sh` and `selfupdate.rs`; `[146/2.4#7]`
  - `chat::launch_ui`, `ui_executable`, `ui_info`, `relaunch_target`, the version handover with exit code 3, and `--full-screen`; `[146/2.4#8]`
  - the inline console, `console.rs` and `observer.rs`, and with them the `ratatui` and `crossterm` dependencies; `[146/2.4#9, 146/11#4]`
  - the pseudo-terminal tests of both consoles in `crates/delphi/tests/e2e.rs`; `[146/2.4#10]`
  - `skills/tui-design`, whose load rule would have nothing to match. The few colours `delphi chat` uses move into `chat.rs`, and the catalog is regenerated; `[146/2.4#11]`
  - the driver seat, with the code that serves only it; (decided, not built) `[review:g4-d18]`
  - the tool that names groups of tasks, its reminder and its records. (decided, not built) `[review:g7-d20]`
- **CHAT-111.** After R1, `delphi update` removes a `delphi-ui` it installed beside the program and says so in one line. It removes nothing else. `[146/2.4#7, 146/6#14, 146/7#21]`
- **CHAT-112.** R1 moves `ui/src/commands.json` to `crates/delphi/src/commands.json`. It moves the fixture check of `avatar.rs` from `ui/test/fixtures/avatar-spec.json` to `app/src/avatar-spec.json`, which the app already reads. `[146/2.4#12]`
- **CHAT-113.** R1 rewrites: `[146/2.4#13]`
  - the reduce-motion rule in `AGENTS.md`, which will name the app's motion helpers, `app/test/motion.test.ts` and `delphi chat`; `[146/7#4]`
  - the note in `CONTRIBUTING.md` that console tests need `ui/node_modules`, which goes; `[146/7#25]`
  - `README.md`, `docs/getting-started.md`, `docs/how-it-works.md`, `docs/troubleshooting.md` and the generated command reference; `[146/2.4#13]`
  - the spec text that describes the old consoles, which is marked as superseded. `[146/2.4#13, 146/7#2]`

  The release notes say that the `!` shortcut is gone and that a normal terminal takes its place. (decided, not built) `[review:g4-d09]`
- **CHAT-114.** R1 keeps the daemon's console socket and scope, which `delphi chat` and `delphi run` use, and the `session.*` methods. It keeps the narrator socket and the small badges of the avatar library, which the app uses. The `[tui]` keys in `config.toml` still load without error and do nothing. `[146/2.4#14, 146/7#7, review:g2-d17]`
- **CHAT-115.** Removing the console removes no check. Every check it relied on lives in the daemon, and the app and `delphi chat` go through the same ones. `[146/3#8]`

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| Through a whole session (prompt, streamed reply, card, leave) on a pseudo-terminal, chat writes no cursor, erase, alternate-screen, mouse or bracketed-paste sequence and no bare carriage return; the renderer has a unit test for the same `[146/6#2]` | CHAT-6 |
| With `delphi-ui` beside the program and `DELPHI_UI` set, chat still runs line mode unless `--full-screen` is given (until R1) `[146/6#3]` | CHAT-7, CHAT-34 |
| A card prints the daemon's text and the prompt; each answer has its effect; `a` and `s` are accepted only on cards that are not Red; a line within 300 ms, or any other line, answers nothing; a changed action is refused `[146/6#4]` | CHAT-15 to CHAT-20 |
| No flag, setting, variable, `a` or `s` answers a Red card; from a pipe no card is answered, chat says it cannot, and the card is denied on timeout `[146/6#5]` | CHAT-21, CHAT-22 |
| `/stop`, and Ctrl+C during a task, cancel a task waiting on a card and nothing runs; Ctrl+C twice at idle leaves and the daemon stays; streamed text is joined to 16 ms and only appended `[146/6#6]` | CHAT-8, CHAT-13, CHAT-14 |
| Chat writes the same bytes with and without `DELPHI_REDUCE_MOTION=1`, and no colour code under `NO_COLOR`, `TERM=dumb` or a non-terminal output `[146/6#7]` | CHAT-10, CHAT-11 |
| `/new` prints only after the acknowledgement; `/context` prints the report; `--mission` reopens; until R1, the seat is refused with exit code 4 while another holds it, and taken with `--take` `[146/6#8]` | CHAT-24 to CHAT-26, CHAT-28 |
| Chat attaches, sends a task, prints the session's history, and reattaches after a daemon restart with one line `[146/6#9]` | CHAT-26, CHAT-29 |
| With a stub app, `delphi` runs preflight, starts the app through the `delphi app` path with a pairing ticket, prints its one line and exits 0; when starting fails it says why and runs chat `[146/6#10]` | CHAT-54, CHAT-58, CHAT-60 |
| A table of cases: `start::interface` returns `Chat` when any one condition fails, and `App` only when all hold `[146/6#11]` | CHAT-55, CHAT-61 |
| Each form of `/settings` and `/pace` sends the console's call; a change prints once; each off-list setting changed at a terminal reads back through `settings.get`; a proposal's reason cannot draw a fake prompt; until R1, without the seat each change is refused `[146/12.8#3, 146/12.8#4, 146/12.8#5, 146/12.8#6, 146/12.8#7, 146/12.8#8, 146/12.8#9]` | CHAT-36 to CHAT-40, CHAT-42 |
| `settings_narrow::allowed` permits only the listed moves; a piped `/pace sprint` is sent; inside an agent seat it is refused and nothing changes `[146/12.8#11, 146/12.8#12, 146/12.8#13, review:g7-d16]` | CHAT-41, CHAT-42, CHAT-49, CHAT-52 |
| From a pipe, `/solo off`, a bare `/solo`, `/settings set` and a higher `/budget` are sent. Inside an agent seat, `/solo off`, a bare `/solo` and a higher `/budget` are refused, and so is `/budget` when the current cap cannot be read `[review:g7-d16]` | CHAT-49 to CHAT-52 |
| `/attest` lists what `delphi kb attest --list` lists; `y` and `n` are refused from a pipe and inside an agent seat; no process starts and no daemon method is called `[146/12.8#15, 146/12.8#16, 146/12.8#17, 146/12.8#18, 146/12.8#19]` | CHAT-43, CHAT-44, CHAT-49, CHAT-52 |
| `/validate` sends the console's calls; a number not in the last list of that project is refused; the acts are refused from a pipe and inside an agent seat; a ratified entry is noted, not validated `[146/12.8#21, 146/12.8#22, 146/12.8#23, 146/12.8#24, 146/12.8#25]` | CHAT-46, CHAT-47, CHAT-49, CHAT-52 |
| From a pipe, each refused act gives one line and sends nothing; the forms in the second column of CHAT-49 and the reading forms are sent; at a terminal or pseudo-terminal all are sent `[146/12.8#50, 146/12.8#51, 146/12.8#52, 146/12.8#53]` | CHAT-49 |
| The first gated attach after a yes prints the history notice and marks it; the second prints nothing; an attach that fails the check, or a failed write, leaves it unmarked; with history off nothing prints `[146/17.4#18, 146/17.4#19, 146/17.4#20, 146/17.4#21]` | CHAT-30 |
| `delphi mcp --enable off` then `on` sets the key and prints the state; with no daemon `config.toml` is byte for byte unchanged and the message names the cures; another value, or an agent seat, is refused `[146/17.4#3, 146/17.4#4, 146/17.4#5, 146/17.4#6]` | CHAT-105 |
| With a fake cache, `--refresh` calls `pages.refresh` and not `pages.search`; without it the cached page is served; a refusal leaves the cache unchanged and never says "refreshed" `[146/17.4#8, 146/17.4#9]` | CHAT-106 |
| Pin then export, a retry, and two concurrent pins each leave one `answer.accepted` event with the console's fields; `learn.rs` counts pins and exports; a failed write leaves the pin done and an error-log entry; no taint, trust or ratified state changes; a refused pin appends nothing `[146/17.4#11, 146/17.4#12, 146/17.4#13, 146/17.4#14, 146/17.4#15, 146/17.4#16]` | CHAT-107 |
| Each "not in delphi chat" hint parses against `CMDS` or names a screen that exists `[146/17.2#2]` | CHAT-32, CHAT-33 |
| `delphi lint` fails on each form fault in the ledger, on CI's fast path too `[146/12.8#33]` | CHAT-66, CHAT-68, CHAT-87, CHAT-88 |
| A no-fallback row stays open on `fail`, `not run`, `private: no` or a missing `operator-said:`. Row 19's line records its three answers and `review: yes\|no`; row 33's records a choice. A CHAT-81 row needs its live check `[146/12.8#35, 146/12.8#36, 146/12.8#37, 146/12.8#38, 146/12.8#39]` | CHAT-76 to CHAT-81 |
| Without `ui/`, an open row, a missing table of moved tests, or a missing or failed day trial fails the lint; a row or trial marked `waived` with the operator's words and a date passes, and one without them fails `[146/12.8#41, 146/12.8#43, review:g7-d02]` | CHAT-90, CHAT-116 |
| The lint still reads the rows and allowed statuses when the old spec's text is gone `[review:g7-c21]` | CHAT-89 |
| A ledger line may say `terminal` or `dropped` only where the checklist does, and a `halt:` line closes nothing `[146/12.8#46, 146/12.8#47, 146/12.8#48]` | CHAT-71, CHAT-89 |
| Every console-only test has its named replacement on `main`, or a reason for deletion, before R1 merges `[146/6#12]` | CHAT-109 |
| After R1, no file outside `specs/`, `compiled/`, `missions/` and `specs/history/` names `delphi-ui`, `ui/src`, `ui/test` or `--full-screen`; `Cargo.lock` has no `ratatui` or `crossterm`; CI has no `ui` job; the generated reference passes its drift test `[146/6#13]` | CHAT-110, CHAT-113 |
| `delphi update` on an install with a `delphi-ui` removes that file, says so in one line, and removes nothing else `[146/6#14]` | CHAT-111 |
| By hand: one working day on the app and `delphi chat` alone, recorded in the ledger `[146/8#17]` | CHAT-82, CHAT-83 |
| By hand: the operator checks the ledger at the terminal when merging R1 `[146/8#16]` | CHAT-91, CHAT-108 |
