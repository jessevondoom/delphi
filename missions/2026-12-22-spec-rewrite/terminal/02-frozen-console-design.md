---
id: rewrite-frozen-console-design
title: "Frozen: the console and narrator windows"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, terminal]
---

# Frozen: the console and narrator windows

**This code is due for deletion.** The full-screen console in `ui/` is frozen and will be removed. The freeze, what still counts as allowed upkeep, and the checklist that ends in deletion are in "delphi chat and retiring the console". The narrator window, its companion, is already gone. Use this chapter to fix a bug without breaking a rule. Do not use it to plan new work.

The **console** is the operator's screen in a terminal: a chat, a prompt and a deck of pending decisions. It is a TypeScript program, `delphi-ui`, started by `delphi chat`. It talks to the **daemon**, the background process that runs the agents and keeps the log. Two smaller Rust consoles stand behind it: the **inline console** (`--inline`), which prints into the terminal's normal scrollback, and the **plain console** (`--plain`), which is line based. The **narrator** was a second, read-only window that showed the team at work.

A **deck** is one of the console's three full-width panes. A **badge** is an agent's five-column face, such as `⟦•_•⟧`. A **card** is a request for the operator's approval. **Amber** and **Red** are the two approval tiers that ask.

Neighbouring chapters:

- Links, the knowledge window, the renderer, contrast and the later visual language: "Frozen: links, panes, search pages and rendering".
- Approval tiers and what an answer means: "Approval tiers, cards and answers".
- The daemon itself: "The daemon, one per workspace".
- Badge faces and role names: "Names, badges, headers and personas".

## What is already gone

- **FCON-1.** The terminal's narrator window, `delphi observe` and `/observe` are retired. The desktop app shows what they showed. The older Rust Observer (`--classic`) is retired too. [005/4#2, 005/5#2, 005b/4#2, 005c/3#2, 005d/7#2, 005e/9#2, 005f/7#2, 005f/8#2, 005f/9#2, 005f/10#2, 005g/0#1, 005b/2.4#7, 005e/9.2#36, 005e/16#8]
- **FCON-2.** The live diff is dropped. The daemon's `observe.diff` call and the worktree `live_diff` behind it are deleted, and a call to it is an error. [005g/6#2, 005g/7#2]
- **FCON-3.** The console's left deck is the knowledge window. It replaced an activity deck that showed running and finished work. [005g/6#2]

## The console as a client

- **FCON-4.** The console is the operator's instrument, not an agent, so it has no persona. Its window label comes from the active theme. [005/3#2]
- **FCON-5.** The console is a client of the daemon, not a layer of it. It holds no authority that the socket does not give it. The runtime is a separate process so that closing a terminal window does not kill a running build. [005d/1#2, 005d/2#2, 005/1.2#3]
- **FCON-6.** A bug fix changes the renderers and the event fold. It does not change the daemon protocol or the approval semantics. [005f/0_2#2, 005e/1#4]
- **FCON-7.** `delphi-ui` asks for its own token over the daemon's console socket, which checks that the caller is on an interactive terminal. No token is passed in an argument or in the environment. The console and relay scopes need a terminal. The narrator scope does not, because it is read-only. [005d/2#2]
- **FCON-8.** The terminal check is a **broker boundary** for an agent that has only Delphi's tools: it cannot get a console token through them. Against a process with the operator's own reach it is only a confirmation, because that process can open a terminal as the operator does. Do not claim more for it. [005d/2#2, 005/6#19]
- **FCON-9.** `delphi chat` starts `delphi-ui`, found next to `delphi` or at `$DELPHI_UI`, with one JSON `--info` argument that carries the socket paths, mission, workspace, role names and colours, and version. If the executable is absent, the terminal is not interactive, or `--inline` or `--plain` is given, a Rust console runs instead. [005d/2#3]
- **FCON-10.** The release version is baked into `delphi-ui`. A console from another release than `delphi` exits with code 3, and `delphi` falls back to the inline console. `install.sh`, `delphi update`, `delphi rollback` and Homebrew install and restore both files together. [005d/2#4]
- **FCON-11.** Dependencies have pinned exact versions and a committed lockfile, and install with `npm ci --ignore-scripts`. A production-dependency allowlist, hash checks and no-install-script checks (`npm run check-deps`) run in CI. [005d/2#5]
- **FCON-12.** Windows is not supported. [005e/1#4, 005d/11#2]

## Drawing, state and recovery

- **FCON-13.** The screen is a pure function of the console's model. `frame(model, w, h)` returns exactly `h` lines of at most `w` columns, and the renderer only paints them. This is what makes every screen a golden-file test. [005d/2#6, 005f/0_2#2, 005e/14#4, 005e/3~What-is-good-and-must#2]
- **FCON-14.** Daemon notifications fold into state (`fold.ts`). History is rebuilt from the mission's events when a mission is opened or the daemon comes back. [005d/2#6]
- **FCON-15.** When the daemon is lost, calls fail at once. The console re-attaches by itself and rebuilds the conversation when the daemon returns. [005d/9#2]
- **FCON-16.** The terminal is given back on every exit path, including crashes, closed input and signals: the alternate screen is left, paste and mouse modes are off, the cursor is shown and raw mode is cleared. [005d/9#2, 005f/0_2#6, 005e/3~What-is-good-and-must#2]
- **FCON-17.** Redraws stay cheap in long sessions: finished messages are cached and only the visible window is built. [005d/9#2]
- **FCON-18.** Everything a model wrote is stripped of control sequences before it is drawn. Model text cannot widen a row or move the cursor, at any size or scroll. [005d/6#2, 005g/5#4]
- **FCON-19.** Live reasoning is held in memory only. It is never written to `events.jsonl` or anywhere else, never replayed, and not part of a snapshot. A Council's blind round stays blind: no seat's text is shown until every seat has answered. [005d/3#7, 005c/3#2, 005e/8.2#10]
- **FCON-20.** Keystrokes are never dropped while output prints. [005c/2.1#5]

## The screen

The console uses the alternate screen. It has no boxes, only hairlines. [005d/3#2]

| Region, top to bottom | Holds |
| :-- | :-- |
| Badge strip | One badge per role; see FCON-21 |
| Title row | `delphi v<version> · <path> · <pane>`, directly under the strip |
| Blank row | Exactly one |
| Body | The open deck |
| Status row | Only while something runs |
| Prompt | Grows with its text |
| Footer | Tokens, mode and counts at the left; the deck hint at the right |

- **FCON-21.** The strip shows badges only: no names, no state words, no alert text. The order is fixed: orchestrator, architect, builder, red-team, strategist, scout. A badge's animation carries its agent's state. [005b/2.4#3, 005e/10.2#3, 005e/16#9]
- **FCON-22.** A pending decision is not announced on a header line. The `⟦x?x⟧` badge, the footer's `N waiting` and the card in the chat carry it. The countdown is in the inbox. [005e/16.1#3, 005e/15#2]
- **FCON-23.** There is no blank row between the strip and the title row, and exactly one after the title row. The title row clips the path from the left and never the pane name, because the pane name is the part that changes. Below 48 columns it reads `delphi · <pane>`. [005e/10.2#2, 005e/10.2#12, 005b/2.4#3]
- **FCON-24.** The footer's left side is the token count, then the approval mode, always shown, then `no model` and `N waiting` when they apply. `default` is dim, `accept edits` is plain, and `auto` is in the warning-red colour, never reverse video. [005b/2.4#4, 005e/7.2#21, 005e/10.2#13, 005e/16.1#4, 005e/6.6#2]
- **FCON-25.** The footer's right side is `← / ? →  ·  ○ ● ○` at 64 columns and wider, and only the dots below that. It is the single place with navigation hints. The dots have no brackets, so that they are not mistaken for badges. Every separator in the footer is two spaces, a middle dot and two spaces. [005b/2.3#5, 005b/2.4#4, 005e/10.2#14, 005b/3.1~Footer-Global-Anatomy#4]
- **FCON-26.** The footer shows no money, because cost figures distract there. [005b/3.1~Footer-Global-Anatomy#2, 005d/3#6]
- **FCON-27.** While anything runs, the status row shows a spinner, the elapsed time, how much is running or queued, and `esc to stop`. [005d/3#5, 005e/8.2#11]
- **FCON-28.** Below 28 columns or 9 rows, the window says that it is too small instead of drawing. [005d/3#8, 005e/11#9]

### Badge animation

- **FCON-29.** Each badge shows its agent's state with these frames. A badge is always five columns wide, and the scout never has a mouth. [005e/10.2#4, 005e/10.2#5, 005e/10.2#6, 005e/10.2#7, 005e/10.2#8, 005e/10.2#9, 005e/10.2#10, 005f/0_2#6]

| State | Trigger | Frames (scout) | Cadence |
| :-- | :-- | :-- | :-- |
| idle | resting | `⟦•_•⟧` (`⟦•••⟧`) | blinks to `⟦-_-⟧` (`⟦---⟧`) for 150 ms, at random, 7-30 s apart |
| thinking | reasoning in the last 1.5 s | `⟦•• ⟧` and `⟦ ••⟧` (`⟦…  ⟧` and `⟦  …⟧`) | swaps every 600 ms |
| working | a tool call or build runs | `⟦•─•⟧` (`⟦···⟧`) | static |
| waiting on you | `approval.requested` | `⟦x?x⟧` | static |
| escalated | the task escalated | `⟦x_x⟧` | until its attention card has been on screen for 10 s, or a new task starts |
| success | a task completed, or a Council verdict | `⟦^─^⟧` (`⟦^^^⟧`) | 3 s, then idle |

- **FCON-30.** One timer drives all badge animation. It computes each frame every 150 ms and redraws only when a frame changed, so an idle window does not repaint. It is cleared on every exit path. [005e/10.2#11, 005f/3#6]
- **FCON-31.** `DELPHI_REDUCE_MOTION=1`, `NO_COLOR` and `TERM=dumb` pin every badge to its static frame: thinking shows `⟦•• ⟧` and idle never blinks. Otherwise animation is on everywhere, including over SSH and in tmux. [005e/10.2#11, 005e/11#13, 005e/16#14]

## The chat deck

- **FCON-32.** A message is a tinted, square block with no frame. One label row above it carries the badge, the name and the time. The operator's messages are at the right in dim text, labelled `you · <time>`. Agents' messages are at the left in the default foreground, the most readable text on screen. The role colour appears in the label only. [005b/2.4#5, 005e/7.2#6, 005e/7.2#9, 005e/7.2#10, 005e/7.2#12, 005e/16#4, 005e/4#4]
- **FCON-33.** A block hugs its longest line: at least 12 text columns, at most `floor(w * 4 / 5)` columns with one column of padding on each side. Text wraps at `floor(w * 4 / 5) - 2`. The cap rows, `▄` above and `▀` below, span the full width of the block, end cells included. One blank row separates messages. [005e/7.2#6, 005e/7.2#7, 005e/7.2#8, 005e/7.2#11]
- **FCON-34.** Replies are rendered as Markdown with highlighted code. Tool calls are one dim line each, at the end of the agent block that follows them, because the event log cannot recover where they fell inside a finished reply. A key opens their full output (`Ctrl+O`; see the table of keys). [005d/3#4, 005e/7.2#12, 005e/16.1#6]
- **FCON-35.** While a reply streams, its block grows and ends in an accent `▊`, and its label says `writing` until the task ends. [005e/7.2#13, 005e/7.2#10]
- **FCON-36.** When a reply begins and the operator is at the bottom, the view pins the reply's label row at the top of the body, so a long answer does not push its own start off screen. While lines wait below, the last body row reads `↓ N more lines · pgdn or space · enter jumps to the end`. `Space` and `PgDn` page. `Enter` on an empty prompt jumps to the end and follows again. Typing also follows again. A reply shorter than the body needs no pin. [005e/7.2#14, 005b/3.2~less-Style-Mechanics#2, 005e/3~P1#4]
- **FCON-37.** Scrolling up freezes the view. New output never moves what is being read. The chat has a scroll position of its own, shared with no other deck. [005d/3#4, 005f/4#7, 005e/8.2#7]
- **FCON-38.** Command output and system notes are dim lines, not blocks. They start with `·` for information, `✖` in the alert colour for an error, or `✔` in the success colour for something done. [005e/10.6#2, 005e/7.2#16]
- **FCON-39.** Approval cards are drawn unboxed in the chat. The inbox is the place to decide. [005e/7.2#18]
- **FCON-40.** `✔ finished` never appears in the chat. [005e/7.2#15, 005b/2.4#5]
- **FCON-41.** After the operator sends a prompt and until the reply begins, a bubble labelled `· typing` shows three dots, one lit at a time every 300 ms with a rest beat. It appears after a random wait of 500-850 ms. The wait is a pure function of the prompt's id, so a repaint never changes it. The first streamed text or the finished reply replaces the bubble in place. With reduced motion the wait stays, and all three dots are lit and still. [005e/7.7#2]

## No model, stopped tasks and the empty screen

- **FCON-42.** Guided setup is offered once per run. If the operator declines, the doctor's own `Setup` remedy is skipped in the same run, so the same question is not asked twice. [005e/6.2#2, 005f/1#4]
- **FCON-43.** The console calls `models.get` on attach, when a task is submitted and when a `model.recovered` event arrives. While the pool is empty, the empty chat shows a no-model card and the footer says `no model`. [005e/6.2#3]
- **FCON-44.** The no-model card is titled `delphi · no model configured`. It names `delphi setup` and `delphi models`, and is at most 76 columns wide. [005e/6.3#2, 005e/6.3#3, 005e/6.6#3]
- **FCON-45.** `task.submit` with an empty pool fails with the distinct error `no_model_configured`. The wording "throttled or unavailable" is kept for a pool that exists and is all down. [005e/6.2#4]
- **FCON-46.** A task that escalated or failed is drawn as an **attention card**, not as a reply, because an operator would read a reply as the agent's opinion. The card has the escalated badge and the label `needs you`, and shows the reason without its `[escalated to the operator: …]` wrapper. The Rust consoles use the same wording. The engine still logs its own text. [005e/6.2#5, 005e/7.2#17, 005e/3~P0#3, 005f/1#8, 005e/6.6#4]
- **FCON-47.** The card's text is: [005e/6.6#5, 005e/6.6#6, 005e/6.6#7, 005e/6.6#8, 005e/6.6#9]

| Reason | First line | What the operator can do |
| :-- | :-- | :-- |
| `no_model_configured` | `Stopped: no model is configured for this workspace.` | `delphi setup` connects one; `/models` shows the pool and what is usable |
| `budget` | `Stopped: this mission's ceiling of $N is reached.` | `/budget <dollars>` raises it; `/usage` shows where it went |
| `reauth_required` | `Stopped: <endpoint> needs you to sign in again.` | `aws sso login` (or the provider's command), then send again |
| all endpoints exhausted | `Stopped: every usable model is out of quota or down.` | `/models` shows when each is back |
| anything else | `Stopped: <reason>` | `/resume to try again · /models · /usage` |

- **FCON-48.** `/models` and `delphi models` with an empty pool print `no model is configured for this workspace — run delphi setup` instead of an empty table. [005e/6.6#10, 005f/1#5]
- **FCON-49.** A console that has a model and no messages yet shows a short text on what to type. It disappears at the first message and never comes back for that mission. [005e/6.5#2, 005e/6.5#3]

## Keys

| Keys | Does |
| :-- | :-- |
| `Enter` | Sends the prompt |
| `Alt+Enter`, `Ctrl+J`, and `Shift+Enter` where the terminal reports it | Newline |
| `Esc` | Clears the prompt; with an empty prompt, stops what is running |
| `↑` `↓`, `Ctrl+R` | History, and reverse history search |
| `/`, `@`, then `Tab` or `Enter` | Command menu; `@` completes roles and `@specs/…` paths |
| `←` `→` with an empty prompt | Move one deck |
| `Shift+←` `Shift+→` | Move one deck at any time |
| `PgUp` `PgDn`, the wheel | Scroll |
| `Shift+Tab` | Changes the approval mode |
| `Ctrl+K`, `Ctrl+S`, `Ctrl+O` | Search the knowledge base; sources; open tool output |
| `Ctrl+L` | Jumps to the end |
| `?` with an empty prompt | Help |
| `Ctrl+Z` | Suspends; `fg` returns and redraws |
| `Ctrl+C` twice, or `Ctrl+D` on an empty prompt | Leaves; the daemon keeps running |

- **FCON-50.** The keys above are the console's keys. The prompt also takes bracketed paste and kill keys. [005d/4#3, 005d/4#4, 005d/4#5, 005d/4#6, 005d/4#7, 005d/4#8, 005d/4#9, 005d/4#10, 005d/4#11, 005e/7.3#2, 005e/10.1#3, 005d/3#6]
- **FCON-51.** `←` and `→` move between decks only when nothing is typed, and stop at the ends. With any text in the prompt they move the cursor. The reason is that some terminals send nothing distinct for a shifted arrow. `Shift` with an arrow moves one deck whatever the prompt holds, and the draft stays. `Alt` and `Ctrl` with an arrow are left to the line editor. [005b/2.2#3, 005b/2.2#4, 005b/2.2#5, 005b/2.2#9]
- **FCON-52.** `Ctrl+C` must be pressed twice within two seconds to leave, whatever is on screen. The first press crosses the eyes of the strip's badges until the window lapses. This holds in the inline console too. [005e/10.5#2, 005e/16.1#11]
- **FCON-53.** A message sent while a task runs is queued and goes out when the task finishes. Stopping drops the queue. [005d/4#12]
- **FCON-54.** `?` on an empty prompt, or `/help`, opens a help card up to 76 columns wide, labelled `keys · esc closes`. `?` or `Esc` closes it. `PgUp` and `PgDn` leave it open, and it never scrolls the transcript. Any other key closes it and is then handled normally. Inside text, `?` types `?`. [005e/10.1#2, 005e/10.7#2, 005f/3#9]
- **FCON-55.** The mouse can be left to the terminal with `--no-mouse` or `/mouse`, so that text can be selected. [005d/4#12]

## Commands

- **FCON-56.** `ui/src/commands.json` is the single list of commands. The Rust consoles generate their help from it, so the consoles cannot disagree. `/exit` is an alias of `/quit`, and `/perm` of `/permissions`. [005e/10.4#2, 005e/16.1#9]
- **FCON-57.** The menu shows up to 8 items and a `· N more` line. Below 100 columns a description wraps to a second dim line instead of being cut in the middle of a word. [005e/10.4#2]
- **FCON-58.** Each prompt becomes a root handoff with `caller_agent: "operator"`, so that every task, even a direct one, has a contract, pointers and taint accounting. [005/3.1#3]
- **FCON-59.** `@<role>`, or `@` and the role's name in the theme, sends the prompt directly to that role if it is enabled, and logs the interaction. [005/3.1#4]
- **FCON-60.** These commands behave as follows. What they start is described in the chapters on that subject. [005/3.1#6, 005/3.1#7, 005/3.1#13, 005/3.1#14, 005/3.1#15, 005/3.1#16, 005/3.1#17, 005/3.1#19, 005/4.1#2, 005d/4#12]

| Command | Does |
| :-- | :-- |
| `/usage [mission\|task\|role]` | Token and cost totals from the usage ledger |
| `/budget` | Shows and changes the mission's cost ceiling |
| `/ratify` | Reviews pending proposals (config endpoint and access changes, manifests, constitution, specs, theme). Each shows its diff and is ratified or rejected on its own, at Red tier. The console announces new proposals on attach |
| `/scale <role> <tier>` | Overrides the scaler's choice for a role. It cannot leave `allowed_endpoints` |
| `/council "<topic>"` | Convenes a Council |
| `/build [--optimistic] <request>` | A builder task. `--optimistic` lets an approver decide the build's worktree edits provisionally and logs each one as it is made. The merge waits until the operator has reviewed them all |
| `/decisions [list\|show <id>\|ratify <id…\|all-routine>\|reject <id> [why]]` | Reviews an optimistic build's provisional decisions. Bulk ratify covers routine decisions only. A review names the payload hash it was shown |
| `/merge <task>` | Runs the gates and the merge card again for a kept branch |
| `/retro` | The coaching pass, then one batched ratification list |
| `/agents` | Every running agent: its task, the model its latest call went to, and what it waits for |
| `/new` (`/clear`) | Starts a new session |

## The approval mode

- **FCON-61.** `Shift+Tab` cycles `default`, `accept-edits`, `auto` and back, through `permissions.set`. `auto` is the label for `mission-auto`. `optimistic` is not a mode; it is chosen for one build with `/build --optimistic`, which is refused when no OS sandbox is available. [005d/13#2, 005e/10.3#2, 005d/4#8, 005/3.1#12]

| Mode | Runs without asking |
| :-- | :-- |
| `default` | No Amber action |
| `accept-edits` | Amber worktree file and branch edits only |
| `mission-auto` | Also dependency installs pinned in a committed lockfile |

- **FCON-62.** The table above gives what each mode allows. No mode approves a Red action, a command run outside the sandbox, or an unbridged harness diff. A command skips its card only through a ratified `allow` rule, the built-in read-only list, or "allow similar" for the task. [005/3.1#8, 005/3.1#9, 005/3.1#10, 005/3.1#11]
- **FCON-63.** Entering `auto` takes a second `Shift+Tab`. The first posts `· auto runs Amber actions without asking this mission — press Shift+Tab again to confirm, any other key cancels`. The reason is that one stray key would otherwise let Amber actions run without asking. Every other change is immediate. [005e/10.3#2, 005d/13#2, 005e/3~P0#4]
- **FCON-64.** Each change posts one dim note: `· approval mode: auto — Amber actions run without asking this mission; Red actions always ask`, `· approval mode: accept edits — file edits run without asking; commands and Red actions still ask`, or `· approval mode: default`. [005e/10.3#3]

## The Decision Inbox

The inbox is the right deck. It lists what waits for the operator and shows one card at a time. "Approval tiers, cards and answers" holds the rules for every surface; these are the ones the console's code must keep.

- **FCON-65.** Every role and every gate uses the same keyboard-driven card: taint-gated dispatches, Amber and Red actions, and ratifications. [005/3.1#20]
- **FCON-66.** List mode shows each card's tier, summary, requester and time left. Focus mode shows one card, its options, and its diff or payload. There is **one approval per option**: Approve once, Allow similar actions this task (Amber only), Reject. A Red card offers only Approve once and Reject. [005d/5#2]
- **FCON-67.** In list mode `←` returns to the chat and `→` does nothing. In focus mode `←` and `→` move between cards, and `Esc` or `Tab` leaves focus mode. `Shift+←` returns to the chat from either mode. `Enter` opens a card, `y` approves once, `n` rejects, `d` shows the payload. [005b/2.2#6, 005e/10.1#3, 005c/2.1#7]
- **FCON-68.** A card never captures keys typed into the prompt, and never takes focus from it. The inbox owns the keyboard only while its deck is open, which is an explicit change by the operator. Keys that answer are ignored for 300 ms after the deck opens and after a card appears. [005d/5#2, 005/3.1#21, 005b/6#4]
- **FCON-69.** An answer carries `(approval_id, payload_blake3)` for the exact payload shown. A changed payload is a new approval. [005/3.1#22, 005d/5#2]
- **FCON-70.** The first answer wins, by `approval_id`. Other attached consoles see who answered and how. [005/3.1#24]
- **FCON-71.** "Allow similar" covers only `(task_id, tool, the normalized argument pattern shown on the card, worktree)` for the rest of that task. It never covers a whole mission, a Red action or unsandboxed execution. `/permissions` lists it. [005/3.1#23]
- **FCON-72.** `a` pressed twice approves every Amber card, each by its own hash, and never a Red one. [005d/5#2]
- **FCON-73.** A card that nobody answers within `approval_timeout` (default 10 minutes) resolves to deny, whether or not a console is attached. The agent receives a structured denial, so it does not hang. [005/3.1#25]

## Research panels

- **FCON-74.** A panel owns the keyboard while it is open. [005d/6#2]

| Panel | Shows |
| :-- | :-- |
| `/search` | Knowledge base search with a preview. `Enter` puts the hit's `@path` in the prompt; `p` pins it |
| `/sources` | Files the agents read this session and documents their replies cite, also after a reopen |
| `/pin`, `/notes` | The mission notebook, `missions/<id>/notes.md`, with the frontmatter every workspace document has and where each entry came from |
| `/connectors` | The command line's offline report |

- **FCON-75.** Previews and the notebook touch workspace documents only. Paths with `..`, absolute paths, and `@project` and `@payload` paths are never opened. [005d/6#2]

## Colour and small windows

- **FCON-76.** The terminal's own theme is the palette: its default foreground and background, the 16 ANSI colours, and attributes. The exceptions are a role's own colour, its eyes and the message tint. [005e/4#2, 005e/5#3, 005e/5#4, 005e/5#5, 005e/5#6, 005e/5#7, 005e/5#8, 005e/5#9, 005e/5#10, 005e/5#12, 005e/5#14]

| Meaning | Colour | Without colour |
| :-- | :-- | :-- |
| Agent text | default foreground | same |
| Operator text, hints, notes | dim | dim |
| Accent, links | ANSI 6; links underlined | links underlined |
| Success | ANSI 2 | the glyph alone |
| Warning, Amber, countdowns under 60 s | ANSI 3 | bold |
| Alert, Red, errors, escalations | ANSI 1, bold | bold, and reverse on the one word that matters |
| Mode `auto` | ANSI 9, bold, or the theme's orange under true colour | bold |

- **FCON-77.** Every state is also carried by a glyph, a position or an attribute, so a terminal without colour loses only emphasis. [005e/4#3]
- **FCON-78.** `NO_COLOR` set to any value, or `TERM=dumb`, means no colour codes at all. Attributes stay unless `TERM=dumb`. This is decided once at start, and the Rust consoles decide the same way. [005e/5#16, 005f/2#8]
- **FCON-79.** No hex colour appears outside `ui/src/theme.ts`, which exports functions named by meaning. A test enforces it. [005e/5#19, 005f/0_2#5]
- **FCON-80.** A role's colour, and its fallback for 16-colour terminals, live in the avatar library (`avatar::ROLES`, `chassis_ansi`): `orchestrator` 13, `architect` 14, `builder` 11, `red-team` 9, `strategist` 10, `scout` 3. A theme pack carries names, epithets and personas only, never colours, because a pack could otherwise recolour roles and break the badge rules. [005e/5#11, 005e/5#18]
- **FCON-81.** The message tint is the terminal's background moved 8 % toward white on a dark terminal, or 6 % toward black on a light one. In 256 colours it is the grey-ramp entry (232-255) two to three steps from the background. In 16 colours it is ANSI 8 on dark or 7 on light, if that differs from the background. [005e/5#13, 005e/7.2#20]
- **FCON-82.** The tint needs the terminal's own answer to an `OSC 11` query. Without that answer, or without colour, messages have no fill and no caps, and each text row starts with a dim `│`, so nothing is ever invisible. `DELPHI_THEME` fixes dark or light but cannot supply the colour. Dark or light decides only the tint and the eye colour. [005e/16#13, 005e/7.2#20, 005e/5#17]
- **FCON-83.** The console gives up space in these steps and never overflows. [005e/4#7, 005e/11#3, 005e/11#4, 005e/11#6, 005e/11#7, 005e/11#8, 005e/11#11, 005e/11#12, 005e/7.2#19]

| Window | Change |
| :-- | :-- |
| 72 columns and wider | Everything; blocks hug their text up to 80 % |
| 48 to 63 columns | The footer shows only the dots; labels drop the time |
| 40 to 47 columns | Blocks are at most `w - 6` wide; the title row is `delphi · <pane>`; labels are badge and name |
| 28 to 39 columns | Blocks are the full width minus two; no footer hint |
| Fewer than 16 rows | No blank row between messages or under the title; the caps stay |

## The inline and plain consoles

The inline console's design is `(draft, not approved)` as a text of its own, but the approved design of the full-screen console keeps it as the fallback. [005c/0#2, 005d/0#2]

- **FCON-84.** The inline console clears the screen once, at start. Finished lines go into the terminal's normal scrollback above a small pinned block that holds a two-line header, the prompt and the footer. Selection, search, tmux and screen readers therefore keep working. [005c/2.1#2]
- **FCON-85.** When the terminal flickers because output prints above the block while the operator types, output is batched between key events. [005c/7#3]
- **FCON-86.** A reply prints at most **24 lines**. A longer one is saved to `missions/<mission>/replies/<task>.md`; the console prints the first lines and then `… N more lines · <path>`, where the path is a clickable link. `/more` prints the rest. The console's root handoff also asks agents to answer briefly and to put detail in a file. [005c/2.1#6]
- **FCON-87.** The inbox opens upward from the pinned block with `Shift+Right` or `/operator`, to at most 60 % of the screen. `Esc` or `Shift+Left` closes it. The rules of the Decision Inbox hold there as well. [005c/2.1#7]
- **FCON-88.** `Esc` clears the prompt, then stops the running task. [005e/16.1#11, 005e/10.5#2]
- **FCON-89.** `delphi chat --plain` is the line-based console. It is also used when standard output is not a terminal. Both Rust consoles share one command layer, so commands behave the same. [005c/2.1#9]
- **FCON-90.** The Rust consoles took only the wording and state changes of the redesign, not its layout. [005e/1#3]

## What the daemon keeps for a client

These calls and events were built for the console and the narrator. They are part of the daemon, so deleting `ui/` does not by itself remove them.

- **FCON-91.** `task.cancel` works in the console scope only. It stops one task or all of them. [005d/8#2]
  - The task ends as `task.cancelled`, and recovery never offers it again.
  - The model call in flight is charged its full reservation, because its real usage cannot be known. A crash follows the same rule.
  - Approvals that wait on the task are closed.
  - A build's worktree is kept and nothing is merged.
  - A command already running in a sandbox finishes or times out on its own, and its result is ignored.
  - Each event commit runs as its own task, so an abort can never leave a gap in the sequence.
- **FCON-92.** `observe.state` is read-only. The daemon computes the picture once, so every client agrees. Streamed text is never part of it. [005d/8#3]
- **FCON-93.** Each node in `observe.state` carries `endpoint`, `model`, `tier`, `waiting`, `started_ms`, `ended_ms` (absent while it runs) and `after`, the ids of the nodes it follows. `after` comes from the event when the plan records it; otherwise it is derived from the parent and the order of creation, and the field's documentation says so. `pace` holds the last twelve per-minute token totals. Each task carries its `tokens`. [005/4.1#2, 005f/7#4, 005e/9.3#2, 005e/16#12, 005g/4#7]

### Naming a thread of work

A **thread** is a group of tasks about one thing. Only the orchestrator knows what the work is about, so it names each one.

- **FCON-94.** The tool `name_thread {thread, label, tasks[]}` is offered to every role and accepted only from the orchestrator. Another role gets an error that tells it to say so in its report. It is Green tier, because it touches only the overview. It logs a `thread.named` event. Calling it again with the same `thread` renames the thread or changes its tasks. [005g/4#2, 005g/7#3]
- **FCON-95.** `observe.state` keeps `threads: [{id, label, tasks}]`, replaced by id. Control characters are removed and whitespace is collapsed. A label is at most 80 characters and an id 60. There are at most 40 threads of 50 tasks. [005g/4#3]
- **FCON-96.** The orchestrator calls it when it plans, again when the plan changes, and before the first dispatch of a thread, with a label a person would say. `agents/orchestrator/AGENT.md` tells it so. [005g/4#4]
- **FCON-97.** Seats on the harness bridge get the tool too. Their call runs through the same path as an API seat's, so the event is logged. Bad arguments log nothing. [005g/4#5]
- **FCON-98.** When two or more of a mission's tasks are in no named thread, the orchestrator's next span gets a context slice, `@runtime/unnamed-threads`. It lists those tasks (id and a 100-character request, marked as data) and the existing threads, at most eight of each, sanitised. Other roles never get it, one lone task does not cause it, and it stops when the tasks are named. [005g/4#6]
- **FCON-99.** `delphi tools`, `--json` and `--prom` report tokens, tool calls and failed calls by thread. When two threads list one task, the newest `thread.named` wins. Everything else is under `(not in a named thread)`, so the rows add up. The metrics are `delphi_thread_tokens_total{thread}`, `delphi_thread_tool_calls_total{thread}` and `delphi_thread_tool_errors_total{thread}`. [005g/4#7]
- **FCON-100.** `delphi tools` reports the share of tasks that sit in a thread the orchestrator named, and `--prom` exports `delphi_tasks_total` and `delphi_tasks_in_named_threads_total`, so that it can be seen whether models really name their work. [005g/4#8]

## A document viewer (not built)

Two designs exist for reading a document outside the terminal. No current slice builds either.

- **FCON-101.** *Native window (draft, not approved; not built).* `delphi view <path>` and `/view <path>` open a small window drawn in Rust, with no web engine, no server and no generated HTML. It is not to be built until the operator schedules it. [005c/4#2, 005c/4#3]
  - It uses `egui` through `eframe`, with `egui_commonmark`; SVG goes through `resvg`, and PNG and JPEG through the `image` crate. [005c/4#4]
  - Nothing in it runs scripts or touches the network. Raw HTML is shown as plain text. A link to another workspace document opens in the same window. Any other link is only shown, until the operator clicks it, and then goes to the system's handler. [005c/4#4, 005c/4#5]
  - Images fit the window, with zoom (`+`, `-`, `0`) and pan. `j`, `k` and the arrows scroll, `Space` and `PageDown` page, `/` searches, `r` reloads, `q` or `Cmd/Ctrl+W` closes. It follows the system's light or dark appearance and has no menu bar. Changes on disk are picked up when it regains focus. [005c/4#6, 005c/4#7]
  - It runs as `delphi __viewer <file>` in its own process, so that a crash never takes the console down. The process receives a file path and nothing else, and has no daemon connection. [005c/4#8, 005c/4#9]
  - A `viewer` cargo feature, on in release builds for macOS and Linux, keeps its dependencies out of other builds. Without it, `delphi view` opens the system's default application. [005c/4#8]
  - Only paths the operator could read through the path guard open. Any other path is refused before the window starts. [005c/4#9]
  - It needs a display server on Linux, which CI cannot provide, so it is tested by drawing to an offscreen image. [005c/4#11]
- **FCON-102.** *Browser window (not built).* A server on `127.0.0.1:4242`, or an ephemeral port if that is taken, serves documents to a browser window without browser controls. It is bound to the loopback interface only and rejects cross-origin requests. The page reloads over `ws://127.0.0.1:4242/ws/events`, on `{ "event": "reload", "path": … }`, without losing the scroll position. [005b/5.1#2, 005b/5.1#3, 005b/5.1#4, 005b/5.1#9, 005b/5.3#2, 005b/5.3#3, 005b/5.3#4, 005e/1#4]
- **FCON-103.** The console's file links use the terminal's OSC 8 sequence and point at files on disk. [005c/4#10, 005b/5.2#2]

## Changing this code

- **FCON-104.** Never commit past a failing gate. The gates are `cd ui && npm ci --ignore-scripts && npm run typecheck && npm test`, `cargo test`, `cargo run -- lint --repo .` and `cargo run -- check tui ui/src`. [005f/0_2#3]
- **FCON-105.** Golden screens change only on purpose: run `UPDATE_SNAPSHOTS=1 npm test`, then read the diff before committing it. [005f/0_2#3]
- **FCON-106.** A `delphi` command run by hand needs `--home <tmp dir>`, because even `init --help` creates a real workspace. [005f/0_2#4]
- **FCON-107.** Where a mockup and a later decision by the operator differ, the decision wins and the text is updated. The pictures in `specs/assets/005e/` are not redrawn for every such change. [005e/15#2]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| Input parsing (paste, wheel, split sequences, modifyOtherKeys), the composer, the event fold and every screen at several sizes pass in `ui/test`, with a seeded fuzz over window sizes and hostile text and a performance bound [005d/10#2, 005e/14#4] | FCON-13, FCON-17, FCON-18 |
| Real-daemon pseudo-terminal tests attach, send, replay history, restart the daemon under a running console, and check that the terminal is restored; CI runs them from source and with the built executable [005d/10#2] | FCON-14, FCON-15, FCON-16 |
| A console of another release hands over to the inline one [005d/10#2] | FCON-10 |
| A process without a token has its connection closed before any event, snapshot or Round 1 stream is sent [005/6#22] | FCON-7 |
| An unsandboxed process running as the operator's user sends `approval.resolve` for a Red action without a console token: it is refused and no state changes [005/6#19] | FCON-7, FCON-8 |
| With an empty prompt `←` and `→` switch decks and stop at the ends; with text they move the cursor; `Shift` with an arrow keeps the draft; `Alt+←` does not switch decks [005b/2.2#10, 005b/6#2] | FCON-51 |
| A strip frame contains only badges separated by single spaces, and the title row is directly below it [005e/10.7#4] | FCON-21, FCON-23 |
| At 80 columns with a 70-column path, the title row ends in the pane name [005e/10.7#3] | FCON-23 |
| With a fake clock, a thinking badge changes across 600 ms and nothing else repaints [005e/10.7#5] | FCON-29, FCON-30 |
| At 80, 100 and 120 columns no block is wider than `floor(w * 4 / 5)`, none is wider than its text plus two columns unless its label is longer, caps span the full block, and the label starts in the block's first column [005e/7.4#2, 005e/7.4#3, 005e/7.4#4] | FCON-32, FCON-33 |
| A reply longer than the body starts at its label row; the marker appears; `Space` pages; `Enter` jumps [005e/7.4#6] | FCON-36 |
| The text `✔ finished` never appears in the chat [005e/7.4#7] | FCON-40 |
| With `NO_COLOR=1` a session has no colour codes and no caps, and each text row starts with `│` [005e/7.4#5, 005e/14#5] | FCON-78, FCON-82 |
| Declining setup asks exactly once and opens the console with the no-model card [005e/6.7#2, 005e/14#6] | FCON-42, FCON-43 |
| A prompt with no model gives a card whose first line is `Stopped: no model is configured for this workspace.`; "throttled" and "[escalated" never appear on screen [005e/6.7#3] | FCON-45, FCON-46, FCON-47 |
| `delphi doctor` and `/models` agree on the wording [005e/6.7#5] | FCON-48 |
| The help card opens only from an empty prompt [005e/10.7#2] | FCON-54 |
| A change of mode posts its note and shows in the footer, and `auto` is the only mode in the warning-red colour [005e/10.7#6] | FCON-24, FCON-61, FCON-64 |
| The console and the Rust help list the same command names [005e/10.7#7] | FCON-56 |
| `Esc` stops a task that waits on an approval, and the queued message is dropped [005d/10#2] | FCON-53, FCON-91 |
| Two consoles answer one approval with `y` and `n` at once: exactly one is applied. With no client attached, the approval resolves to deny at the timeout [005/6#5] | FCON-70, FCON-73 |
| An answer whose `payload_blake3` does not match is rejected; keys typed into the prompt while a card renders do not answer it; `a` does not cover a second command outside the shown pattern [005/6#24] | FCON-68, FCON-69, FCON-71 |
| A Red approval that arrives animates its badge without taking focus from typing [005b/6#4] | FCON-22, FCON-68 |
| No hex colour outside `theme.ts`; the capability decision and the tint are tested for each kind of terminal [005f/2#9] | FCON-78, FCON-79, FCON-81 |
| Inline console: 200 printed lines are all in the scrollback, with the block at the bottom; the screen is cleared exactly once; every key typed while 2,000 tokens stream arrives in order [005c/6#2, 005c/6#3, 005c/6#4] | FCON-20, FCON-84 |
| Inline console: a 100-line reply prints 24 lines and a link, the file holds all 100, and `/more` prints the other 76 [005c/6#5] | FCON-86 |
| No frame characters and no emoji-width glyphs in console output [005c/6#9] | the screen layout |
| Nothing in a mission's files or in a snapshot contains reasoning text after a Council [005c/6#10] | FCON-19 |
| The same commands give the same results in both Rust consoles [005c/6#12] | FCON-89 |
| `thread.named` folds, cleans, replaces and is bounded; `name_thread` is orchestrator-only and logs the event [005g/5#5] | FCON-94, FCON-95 |
| Viewer, if built: `<script>`, `<img onerror=…>`, a `javascript:` link and escape sequences are inert text; an outside path is refused before a window starts; the process opens no network socket. A sample document drawn offscreen matches a stored picture within a tolerance, light and dark; `r` shows an edit; zoom changes the image scale [005c/6#11] | FCON-101 |

### Daemon checks recorded with the console

The rules these prove are in "The daemon, one per workspace" and, for reasoning blocks, in the models chapters.

| Check | Expected |
| :-- | :-- |
| 5 agents each stream 500 token deltas a second [005/6#2] | At most 60 frames a second per client, under 1 % CPU, no sequence number dropped |
| 10 clients start at once on a cold workspace [005/6#4] | One daemon starts and all 10 attach |
| A client is paused for 60 s during a 5-agent Council [005/6#6] | Daemon memory stays bounded, other clients are unaffected, the resumed client resyncs |
| `SIGKILL` the daemon mid-write 100 times [005/6#7] | Every restart gives a valid log, with a torn line truncated, and a consistent `state.db` |
| A client at protocol major N+1 meets a daemon at N [005/6#8] | It refuses to attach and shows the restart hint |
| `state.db` is deleted and `events.jsonl` replayed [005/6#9] | `usage_ledger` totals per mission, role and task match exactly |
| `SIGKILL` at each row of the recovery table [005/6#11, 005/6#12, 005/6#13, 005/6#14, 005/6#15, 005/6#16] | No duplicate `gh pr create`; re-raised approvals are not granted automatically; Round 1 reruns with no peer leakage; discarded partial calls are not strikes; the recovered diff equals the worktree changes since the checkpoint |
| Power loss during a 3-node graph with a pending approval [005/6#17] | `delphi resume` rebuilds the graph, the summary lists the approval, and `status.md` matches the log |
| The daemon dies between `action.intent` and `action.result` for an action with no idempotency check [005/6#18] | The node waits for the operator and is never retried automatically |
| The daemon dies before Round 1 release, or mid-Round 2 [005/6#20] | Before release, Round 1 reruns and no Round 2 output survives; mid-Round 2, Round 1 is kept and only unfinished seats rerun |
| The same turn crashes twice in a row [005/6#21] | The first interruption is retried and the second escalates; each interrupted call is charged its reservation |
| A thinking block contains a registered credential [005/6#23] | It is stored redacted, `replayable: false`, without a signature. The live loop replays the exact block from memory. After a crash it returns only as a read-only `<prior_reasoning_note>` with thinking disabled, so no signature is sent with altered text |
| The log rotates at its size limit; replay meets an unknown `v` major [005/6#25] | `seq` stays contiguous; the unknown major is refused |
