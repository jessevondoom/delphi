---
id: spec-146-retire-the-ink-console-delphi-opens-the-app-and-delphi-chat-is-a-line-mode-terminal
title: "146: Retire the Ink console: `delphi` opens the app, and `delphi chat` is a line-mode terminal"
author: architect
timestamp: "2026-12-05T00:00:00Z"
status: approved
approved_by: operator (2026-12-05)   # "when the app is ready to be a control plane i think we should remove the TUI entirely to save compilation and testing steps and reduce the potential for conflicts. we shift the "delphi" command to launch the app, with "delphi chat" still as a terminal interface. make sense?"; then, on the plan this spec writes down: "yes please do draft as proposed. your plan is good and approved"; and OD-1 to OD-8 decided as recommended: "146 decisions as recommended and merge 1001"
reviewed_by: []   # no Council and no Panel has reviewed this text; the operator approved the plan directly (section 9)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the parity checklist (section 5) was built by reading `ui/src`, `ui/src/commands.json`, `crates/delphi/src/chat.rs`, `app/src` and the console specs on main at df113871; nobody has used the app as the only interface for a working day yet
source_mission: 2026-11-22-app-control-plane
tags: [spec, console, tui, app, control-plane, chat, ci, retirement]
---

# Spec 146: Retire the Ink console

> **Status: approved** by the operator on 2026-12-05, on a plan proposed in the session and approved as drafted ("yes please do draft as proposed. your plan is good and approved"). No Council or Panel has reviewed it (section 9). The operator decided OD-1 to OD-8 on 2026-12-05, each as recommended ("146 decisions as recommended and merge 1001"; section 11).
> **Takes effect in two steps.** When this spec merges, the full-screen console in `ui/` is **frozen**: bug fixes only, no new features (section 2.4). It is **deleted** in one later pull request (slice R1), and only once the parity checklist of section 5 has no open row (the gate, section 2.1).
> **Builds on:** spec 138a (the app answers cards, stops work, shows live status and holds the driver seat), spec 136 §3.2 (the driver seat), spec 120 (the app key and its grants), spec 122 (the app in the release, macOS only), spec 111 §10 (the narrator's retirement, the precedent for this one), spec 005 §3 and `crates/delphi/src/chat.rs` (the plain line console, which becomes `delphi chat`).
> **Supersedes or amends, at R1:** section 7 lists every section, rule and file.

---

## 1. Scope and objectives

The operator's words (2026-12-05): "when the app is ready to be a control plane i think we should remove the TUI entirely to save compilation and testing steps and reduce the potential for conflicts. we shift the "delphi" command to launch the app, with "delphi chat" still as a terminal interface."

Today Delphi has three terminal consoles and an app:

| Interface | Where | Started by |
| :-- | :-- | :-- |
| The full-screen console (Ink and TypeScript, 005d/005e) | `ui/`, shipped as `delphi-ui` | `delphi` and `delphi chat` on a terminal, when `delphi-ui` sits beside the program |
| The inline console (ratatui, 005c) | `crates/delphi/src/console.rs`, `observer.rs` | `delphi chat` on a terminal without `delphi-ui`, or `--inline` |
| The plain line console (005 §3) | `crates/delphi/src/chat.rs` | `delphi chat` when piped, or `--plain` |
| The desktop app (111, 120, 130, 136, 138a) | `app/` | `delphi app`; the app's own icon |

The full-screen console costs:

- **a CI job** (`ui (node)` in `.github/workflows/ci.yml`: npm install, dependency gate, typecheck, about 50 test files, and two runs of the pty end-to-end tests);
- **the pty end-to-end tests**, the main source of flaky runs (spec 136's AC-20 runs, the daemon-reaper work, and the e2e flake notes kept since #154);
- **golden screen snapshots** (`ui/test/snapshots`, `ui/test/snapshots-screens`) that change with every visual edit and conflict between parallel pull requests;
- **a second build in every release** (`ui/dev/build.sh` with Bun, in `release.yml` and `dev.yml`);
- **a duplicate of every screen the app also has**: knowledge base, Council, activity, cards, settings.

This spec:

1. **Sets a parity gate** (section 2.1): the full-screen console is removed only after the app, or a named terminal command, covers each thing it does today. Section 5 is the checklist.
2. **Makes `delphi chat` a line-mode terminal interface in Rust** (section 2.2): no full screen, no Node or JavaScript toolchain, working over SSH and on Linux. It is the existing plain console of `chat.rs`, made the default on a terminal and given the few things it lacks to drive work and answer cards.
3. **Makes `delphi` with no subcommand open the app** when the app is installed and a display is available, and run `delphi chat` otherwise (section 2.3).
4. **Freezes the full-screen console now and deletes it later** (section 2.4), in one pull request that touches `.github/**` and so is merged by the operator at a terminal.
5. **Lists what it supersedes** (section 7) and where each console-only test moves (section 2.5).

### 1.1 Non-goals

- **No new app feature.** The app's work belongs to 138a (on main or in flight) and 138b (not written). Section 5 names which rows each must close; this spec builds none of them.
- **No full-screen or pinned terminal view of any kind.** `delphi chat` prints lines; it never moves the cursor, redraws, or takes the alternate screen.
- **No knowledge-base, Council-watching or research views in `delphi chat`** (OD-1): the app has them, and `delphi kb search`, `delphi council`, `delphi pages` and `delphi research` remain at a terminal.
- **No change to authority.** `delphi chat` answers cards as the plain console does today, through `approval.resolve` bound to the payload it showed; this spec narrows one case (OD-4) and widens none. GOVERNANCE §5.4's "console" is `delphi chat` after R1; the charter's wording needs no change.
- **No Linux build of the app.** The release builds it on macOS only (spec 122). On Linux, `delphi` runs `delphi chat`.

### 1.2 Simpler alternative considered

- **Alternative:** keep the full-screen console and fix its flaky tests one at a time.
- **Why rejected:** the flakes are one cost of five (section 1). Each new feature is still built twice, once in `ui/` and once in `app/`, and the golden screens still conflict. Recent flake fixes (#154 and later) each found a new cause; the pty layer stays a source of them while it exists.

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | Remove `ui/`; the existing plain console (`chat.rs`) becomes `delphi chat` on a terminal; `delphi` opens the app or falls back to it. | Section 5's checklist has no open row; `delphi chat` runs over SSH on Linux with no Node; CI has no `ui` job. |
| B | constraint removed: "a terminal interface must remain" | Remove every console; `delphi` opens the app; a terminal user runs `delphi run` for one task. | Every card raised while no app runs is denied on timeout. Rejected: Linux and SSH have no app (spec 122), and `delphi run` answers no card interactively. |
| C | inversion: keep the richest terminal view in Rust instead of the plainest | Keep the inline console (005c, ratatui) as `delphi chat`. | It pins a live block and redraws it (cursor movement, a live line), so it carries a terminal-rendering layer, the `ratatui` and `crossterm` dependencies and its own pty tests. |

Chosen: A. B leaves Linux and SSH with no way to answer a card. C keeps much of what the retirement removes: a redrawing screen, its dependencies and its pty tests. Flagged by the guard (a new layer of abstraction with no test of its own): none; A removes layers.

## 2. Design

### 2.1 The parity gate

1. Slice R1 (the deletion) starts only when **every row of section 5 is closed**. A row is closed when its covering work is merged on `main`:
   - `app (main)`: already on main;
   - `138a <slice>`: that slice's tracker file says `merged` or `built` on main;
   - `138b`: the 138b spec is approved and the slice that covers the row is merged;
   - `chat (146 <slice>)`: that slice of this spec is merged;
   - `terminal`: the named command exists on main (these rows are kept at a terminal on purpose; OD-7, decided 2026-12-05: such a row counts as covered);
   - `dropped`: the operator accepted the drop (OD-5, decided 2026-12-05: rows 59-63 and 65 are dropped).
2. A row marked `gap` stays open until its "closes it" column is built. A gap may be closed by a different means than the one proposed, if R1's pull request names it.
3. R1's pull request carries section 5 as a table with a link per row to the merge that closed it. The operator checks it when merging at the terminal (R1 touches `.github/**`).
4. A row found after this spec merges (something the console does that section 5 missed) is added to section 5 by an amendment, as `gap` until closed.

### 2.2 `delphi chat`: the line-mode terminal interface

`delphi chat` is `chat::run` (the plain console of spec 005 §3, `crates/delphi/src/chat.rs`), on a terminal and off one alike. Its scope is the minimum to drive work and answer cards:

1. **Line mode only.** It reads a line, sends it, and prints what comes back as whole lines. It never writes cursor movement, erase, alternate-screen, mouse-reporting or bracketed-paste control sequences, and never rewrites a printed line with a carriage return. It keeps working over SSH, inside tmux or screen, on Linux and macOS, and with a screen reader, because it is ordinary scrollback.
2. **No Node or JavaScript.** It is part of the `delphi` program and starts no other program to draw (the `launch_ui` spawn site leaves with R1).
3. **Driving work.** A line is a prompt to the team; `@role text` addresses one role (today's `parse_input`). `/stop` cancels this console's running tasks through `task.cancel`. Ctrl+C while a task runs does the same; Ctrl+C with nothing running, twice within two seconds, leaves (once says how to leave). Leaving never stops the daemon.
4. **Streaming.** Reply text is printed as the daemon's `delta.frame` events arrive, coalesced to at most one write each 16 ms (REVIEW `REV-TRAP-03`), appended only; a finished reply is not reprinted. A reply longer than a screenful is cut and saved whole, with `/more` (today's behaviour).
5. **Cards inline.** When a card arrives, `delphi chat` prints the daemon-built card (`render_card`, today's text) and then one prompt line:
   - Amber and other non-Red cards: `allow? [y/N]  a = similar, s = this session, d = details`.
   - Red cards: `allow? [y/N]  d = details` (no similar or session answer, as today: the daemon refuses them for Red).
   - `y` or `yes` allows; `n`, `no` or an empty line denies (the default is the safe answer); `a`, `s` and `d` as above; the slash forms `/y /a /s /n /d` still work.
   - Any other line is **not an answer**: it is handled as an ordinary line (a prompt or command), and the card's prompt line is printed again under it.
   - A line that arrives within 300 ms of the card being printed is ignored as an answer and the prompt is printed again (the focus guard, `chat::FOCUS_GUARD`, unchanged).
   - The answer carries the blake3 of the payload printed (`approval.resolve` as today), so a card whose action changed is refused by the daemon.
   - **Red cards always ask the operator.** No flag, setting, environment variable or `allow_session` answers a Red card in `delphi chat`; a Red card is answered only by the operator's typed `y`, or by the app, the relay or an authorization under GOVERNANCE §5.4, §5.10 and §5.12. When standard input is not a terminal, `delphi chat` answers no card at all (OD-4): it prints the card and `answer it in the app, or run delphi chat at a terminal`, and the card takes its normal course (another client answers it, or it is denied on timeout).
6. **Sessions.** `/new` (`session.new`; the screen is not cleared, a line `session 4 began` is printed after the daemon acknowledges), `/context [full]` (`session.context`), `/missions` and `/mission` (today's), and `--mission <id>` to reopen one. `/export` stays out (OD-1); `delphi sessions --full` prints a mission's sessions at a terminal.
7. **The driver seat.** `delphi chat` claims spec 136's seat with both its connections exactly as today's plain console (`chat::connect`, 136 §3.2 item 1); `--take` takes it. When the app holds the seat (138a D1), `delphi chat` is refused with 136's words and exit code 4 unless `--take` is given, and the app's "Take over" takes it back. One admission function decides for both (138a AC-10).
8. **Reattach.** When the daemon restarts, `delphi chat` reattaches as the plain console does today, prints one line saying so, and picks up the session.
9. **Reduce motion, colour.** `delphi chat` has no animation in any mode: no spinner, no blinking badge, no live line, no clock. So `/reduce-motion`, `DELPHI_REDUCE_MOTION=1` and `NO_COLOR` change nothing about motion; `/reduce-motion` is accepted and says so. With `NO_COLOR` set, `TERM=dumb`, or standard output not a terminal, it writes no colour codes; otherwise it may colour role names and tiers (the `skills/tui-design` palette, which R1 moves into `chat.rs`).
10. **Commands kept as they are.** The commands `chat.rs` handles today stay, unchanged: `/help /quit /usage /models /agents /budget /permissions /ratify /mission /missions /resume /pause /y /a /s /n /d /build /decisions /timer /merge /council /distill /more /solo /quarantine /unquarantine`. This spec adds only `/stop`, `/new`, `/context`, `/reduce-motion` (a no-op that says why) and the inline card prompt. Any other console command answers `not in delphi chat: <where it is>` naming the app screen or the terminal command from section 5.
11. **Flags.** `--take`, `--workspace`, `--mission` and `--home` stay. `--plain` and `--inline` and `--no-mouse` are accepted and ignored, with one line saying so, for one minor release after R1, then refused (OD-3). Until R1, `--full-screen` opens the frozen full-screen console (section 2.4); R1 removes the flag.

### 2.3 `delphi` with no subcommand

1. `delphi` keeps its first step: `start::preflight` (set up whatever is missing, at a terminal) and the history question (spec 102 §7), unchanged.
2. Then it **opens the app** when all of these hold, and otherwise runs `delphi chat` with the same arguments:
   - the app is found by `app_cmd::find_app` (`DELPHI_APP`, the build beside this program, `/Applications/Delphi.app`, `~/Applications/Delphi.app`), and `app_cmd::START_ENABLED` is on;
   - the operator has not opted out (`delphi app opt-out`, spec 122 §10.3);
   - a display is available: on macOS, no `SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY` in the environment; on Linux, `DISPLAY` or `WAYLAND_DISPLAY` set and no SSH variable; elsewhere, never;
   - standard input and output are a terminal (a script gets `delphi chat`, which answers no card from a pipe);
   - no console-only flag was given (`--take`, `--mission`, `--plain`, `--inline`, `--no-mouse`, `--full-screen`);
   - `--home` was not given, or names the default home (OD-3: a scratch run with `--home <tmpdir>` stays in the terminal).
3. **Opening** is `delphi app`'s start path (`app_cmd::run` with `Action::Start`): the existing, listed spawn site in `crates/delphi/tests/spawn_sites.toml`, the same ticket and pairing (spec 120). No new spawn site. It prints one line, `opened the Delphi app on workspace "<name>"; delphi chat is the terminal interface`, and exits 0. The app keeps running; the terminal is free.
4. If opening fails (the app exits at once, or pairing is refused), `delphi` says why in one line and runs `delphi chat`.
5. The decision is one pure function, `start::interface(env, flags, found, opted_out) -> Interface::{App, Chat}`, tested on its own (AC-10).

### 2.4 Freeze now, delete later

1. **When this spec merges**, `ui/` is frozen: a pull request may change it only to fix a bug (a flaky test included) or to keep it working after a daemon protocol change. No new command, view, key or setting. A new operator-facing feature goes to the app, and to `delphi chat` only if it is needed to drive work or answer a card (section 2.2). AGENTS.md says so from this pull request on.
2. **The deletion is one pull request** (R1), after the gate (section 2.1) and after slices C1, C2, O1 and T1 are merged. It touches `.github/**`, a gate path in `merge-gates.toml`, so the operator merges it at a terminal (spec 094 §20.4).
3. **What R1 removes:**
   - `ui/` whole (sources, tests, golden screens, `package.json`, `package-lock.json`, `dev/build.sh`, the notes `PLAN.md`, `FINDINGS.md`, `AVATARS.md`, `TERMINALS.md`);
   - the `ui (node)` job in `ci.yml`; the `delphi-ui` build and packaging steps in `release.yml` and `dev.yml`; `delphi-ui` in the Homebrew formula step; the fast-path rules that name `ui/`;
   - `delphi-ui` in `install.sh` and `selfupdate.rs`: an update removes a `delphi-ui` it installed beside the program, and says so in one line;
   - `chat::launch_ui`, `ui_executable`, `ui_info`, `relaunch_target` and the version handover (exit code 3); `--full-screen`;
   - the inline console, `console.rs` and `observer.rs`, and with them the `ratatui` and `crossterm` dependencies (OD-2);
   - the pty end-to-end tests of the full-screen and inline consoles in `crates/delphi/tests/e2e.rs` (section 2.5 says where each goes);
   - `skills/tui-design` (its `load_when: paths: ["ui/**"]` has nothing to match; the palette for `delphi chat`'s few colours moves into `chat.rs`); the catalog regenerated.
4. **What R1 moves:** `ui/src/commands.json` to `crates/delphi/src/commands.json` (`chat.rs` includes it); `avatar.rs`'s fixture check from `ui/test/fixtures/avatar-spec.json` to `app/src/avatar-spec.json`, which the app already reads.
5. **What R1 rewrites:** AGENTS.md's reduce-motion rule (section 7); CONTRIBUTING's note that e2e console tests need `ui/node_modules`; `README.md`, `docs/getting-started.md`, `docs/how-it-works.md`, `docs/troubleshooting.md`; the CLI reference (`docs/reference/`, regenerated); a "superseded by spec 146" note at the head of each section listed in section 7, as spec 111 §10 did.
6. **What R1 keeps:** the daemon's console socket and scope (`delphi chat` and `delphi run` use them), `session.*` methods, the narrator socket (the app), the avatar library (the app), and `[tui]` config keys, which still load without error and do nothing (as 111 §10 kept `auto_spawn_narrator`).

### 2.5 Where the console-only tests move

| Test today | What it proves | Moves to |
| :-- | :-- | :-- |
| `ui/test/seat.test.ts`; e2e `hands_over` | the console claims, holds and loses the driver seat | the app: 138a D1's `driver_refused_on_app_socket` and AC-10 tests; `delphi chat`: AC-7 here |
| `ui/test/reduce-motion.test.ts` (and AGENTS.md's rule) | nothing in the console moves under reduce motion | the app: `app/test/motion.test.ts` (on main) and 138a AC-9; `delphi chat`: AC-6 here (it never animates) |
| e2e `decision_inbox`, `esc_stops` | a card is answered bound to its payload; a task waiting on a card is stopped and nothing runs | `delphi chat`: AC-3, AC-4 and AC-5 here; the app: 138a AC-3, AC-4 (built in A1, A2) |
| e2e `full_screen` (attach, send, replay), `survives_a_daemon_restart` | the console attaches, sends a task, replays history, reattaches after a restart | `delphi chat`: AC-8 here; the plain-console test `the_plain_console_is_still_there_and_gives_the_same_answers` (kept) |
| e2e `research_panels`; `ui/test/research.test.ts`, `archives.test.ts`, `library.test.ts`, `pages.test.ts`, `links*.test.ts` | the knowledge window searches, cites and pins | the app's own tests under `app/test/` (on main); no terminal replacement (OD-1) |
| e2e `terminal_is_given_back`, NO_COLOR runs (`no_colour_session`), the inline console's three tests | the screen is restored; no colour code under NO_COLOR | `delphi chat`: AC-1 (never takes the screen) and AC-6 (no colour code) |
| e2e `a_new_session_clears_the_screen_and_the_context_and_export_all_covers_both_sessions` | `/new` and `/export all` | `delphi chat`: AC-7's `/new` test; `/export all` drops with the console (row 36 of section 5) |
| the remaining `ui/test/*.test.ts` and golden screens | the full-screen console's own drawing | deleted with it |

Slice T1 writes the replacements before R1 deletes anything, so no criterion is ever untested on `main`.

## 3. Authority

What changes:

- **`delphi chat` becomes the terminal place where cards are answered** (GOVERNANCE §5.4's console). It answers through the same `approval.resolve` call the plain console uses today, bound to workspace, card, exact action and expiry (137 K).
- **One narrowing (OD-4):** `delphi chat` answers no card when its standard input is not a terminal. Today the plain console does not check where its input comes from before it sends an answer (`parse_input` turns a piped `y` into an answer like a typed one; only the daemon's terminal policy may refuse the attach). A script that needs a card answered uses `delphi run` with a policy (Amber) or an operator-ratified authorization (Red, spec 092).
- **`delphi` opening the app** starts it through the existing `delphi app` spawn site, pairing as `delphi app` does: the key's grants are spec 120's and 138a §2.1's, unchanged.

What it may never do:

- No flag, setting or environment variable makes `delphi chat` answer a card for the operator, and no line typed before a card appeared answers it (the focus guard and the bound payload, AC-3).
- Removing the full-screen console removes no check: every check it relied on lives in the daemon (the broker, `resolve_bound`, the seat's admission function), and the app and `delphi chat` go through the same ones.

## 4. Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| S0 | (the spec and the parity checklist) | this file, `compiled/`, the tracker, the freeze line in `AGENTS.md` | (docs) | 3-4 | none | none (approved 2026-12-05) |
| C1 | AC-1, AC-2, AC-3, AC-4, AC-5, AC-6 | `crates/delphi/src/chat.rs` (the card prompt, `/stop`, Ctrl+C, the 16 ms coalescing, the no-pipe-answers rule, colour off), `crates/delphi/src/main.rs` (`cmd_chat`: line mode on a terminal; `--full-screen` until R1; `CMDS`), `docs/reference/` regenerated, tests in `chat.rs` and `crates/delphi/tests/chat_line.rs` (new) | 250-350 | 7-10 | S0 | none (OD-4 decided 2026-12-05) |
| C2 | AC-7, AC-8 | `chat.rs` (`/new`, `/context`, `/reduce-motion`, the "not in delphi chat" answers, the reattach line), `chat_line.rs`, the seat tests ported from `ui/test/seat.test.ts` | 200-300 | 5-8 | C1 | none (OD-1 decided) |
| O1 | AC-9, AC-10 | `crates/delphi/src/start.rs` (`interface`), `crates/delphi/src/main.rs` (`cmd_start` opens the app or runs chat; `CMDS` synopsis and about), `app_cmd.rs` (the start path called from `cmd_start`), `docs/reference/` regenerated, tests | 100-150 | 2-3 | C1 | none (OD-3, OD-6 decided) |
| T1 | AC-11 | `crates/delphi/tests/e2e.rs` (each pty test of section 2.5 rewritten against `delphi chat`, or marked for deletion in R1), `crates/delphi/src/avatar.rs` (the fixture path), app tests where section 2.5 names one not yet on main | 150-250 | 3-4 | C2, O1 | none |
| R1 | AC-12, AC-13 | section 2.4 items 3 to 6: `ui/` deleted; `.github/workflows/ci.yml`, `release.yml`, `dev.yml`; `install.sh`; `selfupdate.rs`; `chat.rs`, `console.rs`, `observer.rs`, `crates/delphi/Cargo.toml`, `Cargo.lock`; `skills/tui-design`; `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/`; the superseded-section notes of section 7; `compiled/`, the catalog | 150-250 hand-written (the deletion of `ui/` itself is not counted) | 5-7 | T1, and the gate (section 2.1) | the gate; gate paths: the operator merges at a terminal |
| | **Total** | | | **25-36** | | |

The operator's plan grouped C1 and C2 as one `delphi chat` slice of 12-18 hours; they are split here to keep each pull request near 300 lines. Much of `delphi chat` exists already (the plain console answers cards, routes `@role`, holds the seat and reattaches), so the low end of each range is the likelier one. The hours above are the retirement's own; closing the gap rows of section 5 is app work, counted in section 5.3, not here.

Order: C1, then C2 and O1 (in either order), then T1. R1 waits for the gate. C1 to T1 may be one same-spec bundle (CONTRIBUTING's rules); R1 travels alone because it changes gate paths.

## 5. The parity checklist

Built on 2026-12-05 from `ui/src/commands.json` (52 commands), the modules of `ui/src`, the console specs (005, 005a-e, 028, 029, 030, 044, 053, 061, 073, 096, 136) and the app on main (`app/src/screens`, `crates/delphi/tests/app_grants.toml`, the 138a tracker).

**Status words:** `app (main)` on main today; `138a X` covered by that 138a slice (built or not, as stated); `138b` an item of 138a §10, a spec not yet written; `terminal` kept at a terminal on purpose, with the command named (OD-7, decided: it counts as covered); `chat (146 X)` this spec's `delphi chat`; `dropped` a terminal mechanic with no meaning in a window (OD-5, decided: dropped); `gap` nothing covers it yet, with what would close it.

### 5.1 The checklist

| # | What the console does today | Where (console) | Covered by | Status |
| --: | :-- | :-- | :-- | :-- |
| | **Driving work** | | | |
| 1 | Type a prompt to the team | composer (`composer.ts`, 005e §7) | 138a D1, D2 (the composer, `app.task_submit`); chat | 138a D1, D2 (not built); chat (exists) |
| 2 | Address one role with `@role` | `complete.ts`, `parse_input` | 138a D1 (`target`, AC-11); chat | 138a D1 (not built) |
| 3 | See a reply as it is written | `delta.frame` in the chat deck | the app draws finished replies (Activity); live text is not drawn (111 §9) | **gap**: draw `delta.frame` in the Work view (138b, 2-3 h) |
| 4 | Hold the driver seat; `--take` | `seat.ts` (136 §3.2) | 138a D1, D2 (seat, "Take over"); chat C2 | 138a D1, D2 (not built) |
| 5 | Stop a task (Esc) | `app.tsx`, `run.ts` | 138a C1 (methods, built), L1 (buttons, not built); chat C1 `/stop` | 138a C1 built, L1 not built |
| 6 | See every task and its state, why a task stopped | activity deck (005e §8), `attention.ts` (005e §6.6) | 138a L1 (the Work view) | 138a L1 (not built) |
| 7 | `/build [--optimistic]` | `run.ts` | `app.task_submit` takes only `target` and `prompt` (138a AC-11) | **gap**: a build request from the app under `control` (138b, 3-4 h); terminal: chat `/build` |
| 8 | `/resume`, `/pause` after a restart | `run.ts` | none in the app | **gap**: a restart banner with Resume and Leave (138b, 2-3 h); terminal: chat |
| 9 | `/timer` set, list, cancel | `run.ts` (017) | `delphi timers` lists | **gap** in the app (138b, 2 h); terminal: chat `/timer`, `delphi timers` |
| 10 | `/solo` | `run.ts` (063 §3.3) | 138b's settings item (it narrows dispatch, never widens authority) | 138b |
| 11 | `/quarantine`, `/unquarantine` | `run.ts` (063 §3.2) | none in the app | **gap**: quarantine in the app (narrows; 138b, 1-2 h); unquarantine stays `terminal`: chat |
| 12 | `/more` | `run.ts` | the app shows a whole reply on its own page (111 §5 item 3) | app (main) |
| 13 | First run, the no-model state | 005e §6 | `delphi` keeps `start::preflight` at the terminal (O1); the app's Start screen (130) | app (main) and terminal |
| 14 | Reattach after a daemon restart | `rpc.ts`, `attach.ts` | the app reconnects (130; 138a L1 resync); chat C2 | app (main); 138a L1 (not built) |
| | **Cards and decisions** | | | |
| 15 | Answer any card, Red included: allow, deny | inbox, `/y /n` | 138a A1, A2 | 138a A1, A2 (built) |
| 16 | Allow similar, allow for the session | `/a`, `/s` | 138a A1, A2 (OD-2 of 138a) | 138a A1, A2 (built) |
| 17 | See a card's full payload | `/d` | 138a A2 (the card view) | 138a A2 (built) |
| 18 | Every waiting card in one list (the Decision Inbox, 005d §5) | `inbox.ts` | 138a A2 (open a card from Activity, built), L1 (each task's waiting card; needs-you, not built) | 138a A2 built, L1 not built |
| 19 | The decisions pane: everything the operator owes, not only cards (044) | `decisions-pane.ts` | cards: rows 15-18; proposals, lesson cards and Council choices are not listed in the app | **gap**: list them read-only in L1's needs-you, each with where to act (138b, 1-2 h) |
| 20 | Approval mode (`/permissions`, Shift+Tab) | `mode.ts` (005e §10.3) | 138a AC-12 refuses `permissions.set` on the app socket | terminal: chat `/permissions` |
| 21 | `/ratify` proposals (config, manifests, specs) | `run.ts` | 138a AC-12 refuses `ratify.apply`; governed edits stay at a terminal (136 §3.7 item 1) | terminal: chat `/ratify` |
| 22 | `/decisions`: an optimistic build's provisional decisions (015) | `decisions.ts` | 138b's curation and review item | 138b; terminal meanwhile: `delphi decisions`, chat `/decisions` |
| 23 | `/merge`: the gates and merge card again for a kept branch | `run.ts` | the merge card is answered in the app (row 15); starting it again is not | terminal: chat `/merge` |
| 24 | `/budget`: show, change | `run.ts` | show: the app's Settings (`session.snapshot`, main); change: 138a AC-12 refuses `budget.set` | app (main) to show; terminal: chat `/budget` to change |
| 25 | `/xenia`: the org store and the steward's signing card | `xenia.ts` (011) | signing stays with the operator at a terminal | terminal: `delphi xenia` |
| 26 | `/org`: bundles, goals, perspectives; add, update, remove | `org.ts` | none in the app | terminal: `delphi bundle`; **gap** for the read view (138b, 2 h) |
| 27 | `/attest`: check facts taken from a saved summary | `run.ts` | 138b's curation and review item | 138b |
| 28 | `/validate`: held-back research, promote, ratify, discard | `run.ts` | the app reads `validation.pending` (jobs grant); acting is 138b's review item | 138b; terminal meanwhile: `delphi validation` |
| 29 | `/retro`: proposed rules, accept or reject | `run.ts` (031) | 138b's curation item (lesson accept and unteach) | 138b; terminal meanwhile: `delphi retro` |
| 30 | `/teach`: a lesson as typed | `run.ts` (129) | 138b's typed-lesson composer | 138b; terminal meanwhile: `delphi teach` |
| | **Council** | | | |
| 31 | Start a Council (`/council`) | `run.ts` | the app watches Councils but cannot start one | **gap**: `council.start` from the app under `control` (138b, 2-3 h); terminal: chat `/council` |
| 32 | Watch a Council | (the narrator, retired by 111 §10) | the app's Council screen (111 §5 item 2) | app (main) |
| 33 | `/follow`, and a Council that asks the operator to choose | `run.ts` | none in the app; chat has no `/follow` | **gap**: Follow and Choose on the app's Council screen (138b, 2-3 h) |
| | **Sessions** | | | |
| 34 | `/new` | `session.ts` (030 §6) | chat C2; nothing in the app | chat (146 C2); **gap** in the app: New session under `control` (138b, 1-2 h) |
| 35 | `/context [full]` | `session.ts` | chat C2 | chat (146 C2); **gap** in the app (`session.context` is console scope; 138b, 1-2 h) |
| 36 | `/export`, `/export all` | `session.ts` | none | **gap**: `delphi sessions --export` at a terminal (1-2 h) or an Export button (138b) |
| 37 | `/missions`, `/mission`, reopen with `--mission` | `missions.ts` | chat (exists); the app shows the current mission | terminal: chat, `delphi missions`; **gap** to reopen one in the app (138b, 1-2 h) |
| 38 | `/projects`: switch project | `run.ts` | the app's workspace switcher (136 S5, 130) | app (main) |
| 39 | `/history`: the project history, read-only (102 §5.1) | `history.ts` | `delphi history` manages it but does not print the records | **gap**: a read-only History view in the app (138b, 2-3 h) |
| | **Settings and what is running** | | | |
| 40 | `/settings`: see each role's settings | `run.ts` | the app's Settings (111 §5 item 5, read-only) | app (main) |
| 41 | `/settings`: change one, or accept a proposed one | `run.ts` | 138b's settings item (a fixed list that never widens authority) | 138b |
| 42 | `/reduce-motion` | `reduce-motion.ts`, `motion.ts` | the app follows the system setting and `DELPHI_REDUCE_MOTION` (138a AC-9; `app/test/motion.test.ts`); chat never animates (C1) | app (main); 138a L1 for the Work view (not built); chat (146 C1) |
| 43 | `/pace sprint|frugal` | `run.ts` | 138b's settings item | 138b |
| 44 | `/models`, `/agents`, `/usage` | `run.ts` | the app's Team and Activity rosters, `usage.get`; chat has all three | app (main); chat (exists) |
| 45 | `/connectors`, `/mcp` | `run.ts` | none in the app | terminal: `delphi connectors`, `delphi mcp --check` |
| 46 | `/resume-host`: carry a coding tool's handoff into the session as a task | `run.ts` | none | **gap**: a Resume button in the app under `control` (138b, 1-2 h) |
| 47 | `/distill`: the writer drafts bundle knowledge | `run.ts` (027) | none in the app | terminal: chat `/distill` |
| | **Knowledge and research** | | | |
| 48 | Search the knowledge base (`/search`, ctrl+k), preview, read | `archives.ts`, `panel.ts` (028, 043) | the app's Knowledge screen (111 §5 item 3, 117) | app (main) |
| 49 | Cite a document into the prompt (`@path`) | `panel.ts`, `complete.ts` | needs the app's composer | **gap**: "Cite in prompt" into D2's composer (138b, 1 h) |
| 50 | `/sources`: where answers came from | `research.ts` | the app's Activity shows what each agent read (111 §5 item 1) | app (main) |
| 51 | `/pin`, `/notes`: the mission notebook | `run.ts` | none | **gap**: the notebook in the app, read and pin (138b, 2-3 h) |
| 52 | `/save`: a reply or a file into the knowledge base | `save.ts` (068) | none in the app | terminal: `delphi kb import`; **gap** in the app (138b, 2-3 h) |
| 53 | `/research`, research expand (028-A1) | `research.ts`, `archives.ts` | `app.research_ask`, `app.research_continue` (120, `request` grant); the Knowledge screen | app (main) |
| 54 | The library's sources and claims, search pages, the encyclopedia (055, 057, 097) | `library.ts`, `pages.ts` | the app's Encyclopedia and DocView | app (main) |
| 55 | Links and the reader, pictures (029) | `links.ts`, `external.ts`, `image.ts` | the app's DocView (links and images drawn natively) | app (main) |
| | **Look and terminal mechanics** | | | |
| 56 | Badges and avatars, animated (005a, 087) | `motion.ts`, `theme.ts` | the app draws them (`Badge.tsx`, the avatar library) | app (main) |
| 57 | The terminal title's count | `title.ts` | 138a L1 (the window title and the Dock badge, AC-16) | 138a L1 (not built) |
| 58 | Palette, contrast, light and dark (053, 073) | `theme.ts`, `blocks.ts` | the app's own theme (111 §4) | app (main) |
| 59 | `?` help, the slash menu, Tab completion, deck navigation (005b, 005e §10) | `help.ts`, `commands.ts`, `complete.ts`, `decknav.ts` | the app's menu; chat's `/help` | dropped |
| 60 | `/mouse`, text selection | `select.ts`, `input.ts` | a window selects text itself | dropped |
| 61 | `/pictures`: quadrant or half blocks | `image.ts` | the app draws real pixels | dropped |
| 62 | The `!` shell bang (061 §6) | `shell.ts` | the operator's own shell, one window away | dropped |
| 63 | Hand over to the inline console on a release mismatch (exit 3) | `main.tsx` | nothing to hand over to | dropped |
| 64 | The console's half of the error log (039) | `elog.ts`, `boundary.tsx` | chat writes through the Rust log (`delphi logs`); the app logs its own errors | chat (exists) |
| 65 | `/quit` | `run.ts` | close the window; chat `/quit` | dropped |

### 5.2 Summary

65 rows. Counting each row by its least-finished part:

| Status | Rows | Count |
| :-- | :-- | --: |
| Covered on main (app, or chat as it exists, or a terminal command kept on purpose) | 12, 13, 20, 21, 23, 24, 25, 32, 38, 40, 44, 45, 47, 48, 50, 53, 54, 55, 56, 58, 64 | 21 |
| Covered by a built 138a slice | 15, 16, 17 | 3 |
| Covered by a 138a slice not yet built (L1, D1, D2) | 1, 2, 4, 5, 6, 14, 18, 42, 57 | 9 |
| Covered by this spec's `delphi chat` (C1, C2) and nothing else needed | (none: rows 34 and 35 also have an app gap) | 0 |
| Covered by an item already in 138b's list (138a §10) | 10, 22, 27, 28, 29, 30, 41, 43 | 8 |
| Dropped (OD-5, decided 2026-12-05) | 59, 60, 61, 62, 63, 65 | 6 |
| **Gap** (nothing covers it in the app yet) | 3, 7, 8, 9, 11, 19, 26, 31, 33, 34, 35, 36, 37, 39, 46, 49, 51, 52 | **18** |

So on 2026-12-05: **30 rows are closed**: 21 on main (the 7 `terminal` rows among them count as covered, OD-7 as decided), 3 by built 138a slices, and 6 dropped (OD-5 as decided). **17 are owed by planned work** (9 by 138a L1, D1 and D2; 8 by 138b items already listed), and **18 are gaps**, assigned to 138b as its first group (OD-8 as decided, section 5.4). Of the 18 gaps, 12 have a terminal fallback today (`delphi chat` or a CLI command); 6 have none after R1 unless built (rows 19, 33, 36, 39, 46, 51).

### 5.3 What closing the gaps would cost

The "closes it" estimates of the 18 gap rows add to about **29-44 hours**, on top of 138a's unbuilt slices (L1, D1, D2: about 20-27 h) and 138b's listed items. Decided (OD-8, 2026-12-05, "146 decisions as recommended and merge 1001"): they go into 138b as its first group, "parity with the console" (section 5.4), not into a separate spec. 138b is not written yet; whoever writes it starts from section 5.4. A gap with a terminal fallback is not closed by that fallback alone: OD-7 covers only the seven rows kept at a terminal on purpose (20, 21, 23, 24, 25, 45, 47), and a gap row needs an amendment here to become one of them.

### 5.4 The first 138b group: parity with the console

OD-8 as decided: when spec 138b is written (it is not yet; 138a §10 lists its other items), its first group is these 18 rows, ordered before 138a §10's items because they gate this retirement. The hours are the guesses of section 5.1.

| Row | Item | Hours (guess) |
| --: | :-- | --: |
| 3 | Draw `delta.frame` (live reply text) in the Work view | 2-3 |
| 7 | A build request (`/build [--optimistic]`) from the app under `control` | 3-4 |
| 8 | A restart banner with Resume and Leave (`/resume`, `/pause`) | 2-3 |
| 9 | Timers: set, list, cancel | 2 |
| 11 | Quarantine a role (unquarantine stays at a terminal) | 1-2 |
| 19 | List proposals, lesson cards and Council choices read-only in needs-you, each with where to act | 1-2 |
| 26 | A read view of the org's bundles, goals and perspectives | 2 |
| 31 | Start a Council (`council.start` under `control`) | 2-3 |
| 33 | Follow and Choose on the Council screen | 2-3 |
| 34 | New session (`session.new` under `control`) | 1-2 |
| 35 | The context report (`session.context`) | 1-2 |
| 36 | Export a session or a mission (or `delphi sessions --export` at a terminal) | 1-2 |
| 37 | Reopen an earlier mission | 1-2 |
| 39 | A read-only History view (102 §5.1) | 2-3 |
| 46 | Resume a coding tool's handoff as a task | 1-2 |
| 49 | "Cite in prompt" into the composer (138a D2) | 1 |
| 51 | The mission notebook: read and pin | 2-3 |
| 52 | Save a reply or a file into the knowledge base | 2-3 |
| | **Total** | **29-44** |

## 6. Acceptance criteria

1. **AC-1 (line mode):** on a terminal, `delphi chat` writes no cursor-movement, erase, alternate-screen, mouse or bracketed-paste control sequence and no bare carriage return, through a whole session that sends a prompt, streams a reply, shows a card and leaves. Test: `spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor` (one pty test in `chat_line.rs`, run in the Linux integration job), and the renderer's unit test `spec_146_ac_1_rendered_output_has_no_control_sequence`.
2. **AC-2 (no other program):** `delphi chat` starts no program to draw; with `delphi-ui` beside the program and `DELPHI_UI` set, it still runs line mode unless `--full-screen` is given (until R1). Test: `spec_146_ac_2_chat_runs_line_mode_whatever_ui_is_installed`.
3. **AC-3 (cards inline, bound):** a card prints the daemon-built text and the prompt of section 2.2 item 5; `y` allows with the blake3 of the payload printed; `n` and an empty line deny; `a` and `s` are offered and accepted only for non-Red cards; `d` shows the payload and answers nothing; a line within 300 ms of the card is not an answer; any other line is handled as a line and the prompt is printed again; an answer to a card whose action changed is refused by the daemon. Tests: `spec_146_ac_3_*` in `chat.rs` (six cases) and `spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload` in `chat_line.rs`.
4. **AC-4 (Red always asks the operator):** a Red card is never answered by `a`, `s`, a flag, a setting or an environment variable; with standard input not a terminal, `delphi chat` answers no card of any tier, prints that it cannot, and the card is denied on timeout when nobody else answers it. Tests: `spec_146_ac_4_a_red_card_takes_only_a_typed_y`, `spec_146_ac_4_no_card_is_answered_from_a_pipe`.
5. **AC-5 (stop and stream):** `/stop`, and Ctrl+C while a task runs, cancel this console's running tasks with `task.cancel` (a task waiting on a card is cancelled and its action never runs); Ctrl+C twice at idle leaves and the daemon keeps running; streamed text is written at most once each 16 ms, appended only. Tests: `spec_146_ac_5_stop_cancels_a_task_waiting_on_a_card_and_nothing_runs`, `spec_146_ac_5_ctrl_c_at_idle_leaves_and_the_daemon_stays`, `spec_146_ac_5_deltas_are_coalesced_and_appended`.
6. **AC-6 (no motion, no colour where asked):** across a session, `delphi chat` writes the same bytes with and without `DELPHI_REDUCE_MOTION=1` (no animation exists to reduce); under `NO_COLOR`, `TERM=dumb` or a non-terminal standard output it writes no colour code; `/reduce-motion` answers in one line and changes nothing. Tests: `spec_146_ac_6_reduce_motion_changes_no_byte`, `spec_146_ac_6_no_colour_code_under_no_color`.
7. **AC-7 (sessions and the seat):** `/new` calls `session.new` and prints `session <n> began` only after the daemon acknowledges (a daemon that cannot be reached leaves the session as it was and says so); `/context` and `/context full` print `session.context`'s report; `--mission <id>` reopens that mission; `delphi chat` claims the seat with both connections, is refused with spec 136's words and exit code 4 when the app or another console holds it, and takes it with `--take`. Tests: `spec_146_ac_7_new_session_after_the_ack`, `spec_146_ac_7_context_report`, `spec_146_ac_7_seat_refused_while_the_app_drives_and_taken_with_take` (with 138a D1; before D1 merges, against a second console).
8. **AC-8 (attach and reattach):** `delphi chat` attaches, sends a task, prints the history of the session it joins, and after a daemon restart reattaches and prints one line saying so. Test: `spec_146_ac_8_chat_reattaches_after_a_daemon_restart` (replacing e2e `survives_a_daemon_restart`).
9. **AC-9 (`delphi` opens the app):** with an app found, a display, a terminal, no console flag and the default home, `delphi` runs preflight, starts the app through `delphi app`'s spawn site with a pairing ticket, prints the one line of section 2.3 item 3 and exits 0; when starting fails it says why and runs `delphi chat`. Test: `spec_146_ac_9_delphi_opens_the_app_through_the_app_start_path` (with a stub app, as `app_cmd`'s tests do).
10. **AC-10 (the decision):** `start::interface` returns `Chat` when any one of section 2.3 item 2's conditions fails (no app; opted out; an SSH variable; no `DISPLAY` or `WAYLAND_DISPLAY` on Linux; a pipe; a console flag; a non-default `--home`), and `App` only when all hold. Test: `spec_146_ac_10_the_interface_is_the_app_only_when_every_condition_holds` (a table of cases).
11. **AC-11 (tests moved first):** every test in section 2.5's first column has the replacement its last column names on `main` before R1 merges, or is listed there as deleted with its reason. Verified by T1's pull request carrying the table with each replacement's name and result (spec 133 §2.1), and by R1's re-checking it.
12. **AC-12 (gone):** after R1 no file outside `specs/`, `compiled/`, `missions/` and `specs/history/` names `delphi-ui`, `ui/src`, `ui/test` or `--full-screen`; `Cargo.lock` has no `ratatui` or `crossterm` (OD-2); CI has no `ui` job; `cargo test -p delphi --test docs` passes with the regenerated reference. Test: `spec_146_ac_12_nothing_names_the_retired_console` (a repository scan in `crates/delphi/tests/`), plus CI's own run.
13. **AC-13 (an update removes it):** `delphi update` on an install with a `delphi-ui` beside the program removes that file and prints one line saying so; it removes nothing else. Test: `spec_146_ac_13_update_removes_an_installed_delphi_ui`.

## 7. What this supersedes or amends

Effective at R1 unless a line says "now". Each section below gets a note at its head pointing here, in R1.

| Spec or file | Section | Change |
| :-- | :-- | :-- |
| `AGENTS.md` | "Every animation obeys reduce motion" | **Now:** a line saying `ui/` is frozen (section 2.4). **At R1:** the rule names the app (its motion helpers and `app/test/motion.test.ts`) and `delphi chat` (which never animates) instead of `ui/src/motion.ts` and `ui/test/reduce-motion.test.ts`. |
| `ui (node)` CI job, the pty end-to-end tests | `.github/workflows/ci.yml`; `crates/delphi/tests/e2e.rs` | Removed; replacements per section 2.5. |
| 005 (console and narrator) | §3 (Window 1, the console) | The console is `delphi chat` in line mode; `delphi` opens the app (section 2.3). §2 (daemon, socket, envelope, durability) is unchanged. |
| 005a (avatars and badges) | the terminal rendering of badges and their animation (§7 and amendment A1) | Superseded for the terminal; the app draws the avatars. The avatar library stays. |
| 005b (decks, inbox, viewer) | whole | Superseded: no decks in the terminal; the inbox is the app's (138a) and `delphi chat`'s inline prompt. |
| 005c (inline console) | whole | Superseded (OD-2). |
| 005d (full-screen console) | whole, with amendments A1 and A2 | Superseded. |
| 005e (console UX review and redesign) | §5-§10 (palette, first run, chat deck, activity deck, keyboard flow, approval-mode keys); §9 was already superseded by 111 §10 | Superseded. §3's findings stay as history. The approval-mode change (§10.3) survives as `/permissions` in `delphi chat`. |
| 005f (redesign build plan) | whole | Superseded (built, and now removed). |
| 028 and 029 (knowledge window; links and reader) | their console sections (the archives deck, the terminal reader, pictures in cells) | Superseded for the terminal; the app's Knowledge screen and DocView are the reader. |
| 030 (sessions) | §6 (console): the footer, the screen clear on `/new`, `/export` | Amended: `/new` and `/context` in `delphi chat` (section 2.2 item 6), no footer, no screen clear; `/export` is row 36's gap. §3-§5 (events, preamble, trust) unchanged. |
| 044 (decisions pane) | the console pane | Superseded for the terminal; row 19's gap. |
| 053, 073 (console visual language; adaptive contrast) | whole, for the terminal | Superseded; the app keeps its own theme (111 §4). |
| 060 (OpenTUI renderer and runtime) | whole | Superseded. |
| 061 (shell tool, the `!` bang) | §6 (the bang) | Superseded (OD-5). The shell tool and its permission modes are unchanged. |
| 096 (the console's left deck) | whole | Superseded. |
| 111 | §10's kept list: "the console's knowledge deck (`archives.ts`)" | Removed with `ui/`. |
| 122, 006 (release; installer and updater) | `delphi-ui` in the tarball, install and update | Amended: no `delphi-ui`; an update removes an old one (AC-13). |
| 136 | §3.2 item 1 (the full-screen console's `cmd` and `ev` connections claim the seat) and §3.7 item 3 (as amended by 138a) | Amended: the seat's claimants are `delphi chat` (both connections) and the app (138a D1). The full-screen console's lines go. |
| 130 §4 item 2 (as amended by 138a) | "answer it in the console" | The console is `delphi chat`. |
| `skills/tui-design` | whole | Retired in R1 (section 2.4 item 3). |
| `CONTRIBUTING.md` | the note that e2e console tests need `ui/node_modules` | Removed. |
| REVIEW `REV-TRAP-03` | 16 ms coalescing toward the console | Unchanged: it now binds `delphi chat` (AC-5). |
| GOVERNANCE §5.4 | "a synchronous approval in the console" | Unchanged text; the console is `delphi chat`. |

## 8. Verification plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1 | the pty test and the renderer unit test named in AC-1 (Linux CI) |
| AC-2 | `spec_146_ac_2_*` |
| AC-3 | `spec_146_ac_3_*` (unit and one pty) |
| AC-4 | `spec_146_ac_4_*` |
| AC-5 | `spec_146_ac_5_*` |
| AC-6 | `spec_146_ac_6_*` |
| AC-7 | `spec_146_ac_7_*`; the seat test against the app once 138a D1 merges |
| AC-8 | `spec_146_ac_8_*` |
| AC-9 | `spec_146_ac_9_*` with a stub app |
| AC-10 | `spec_146_ac_10_*` |
| AC-11 | T1's pull request table (spec 133 §2.1), re-checked in R1 |
| AC-12 | `spec_146_ac_12_*` and CI |
| AC-13 | `spec_146_ac_13_*` |
| The gate (section 2.1) | R1's pull request: section 5 with a merge link per row; the operator checks it at the terminal |
| One working day on the app and `delphi chat` alone | by hand, before R1: the operator drives a day's work with no `delphi-ui`; anything reached for and missing becomes a row (section 2.1 item 4) |

## 9. Review

No Council and no Panel has reviewed this spec. The operator approved the plan it writes down directly in the session on 2026-12-05 ("yes please do draft as proposed. your plan is good and approved"). The `reviewed_by` field is therefore empty. R1 changes gate paths and is merged by the operator at a terminal, which is the review point for the deletion itself.

## 10. What is not verified

1. **That the app is usable as the only interface.** Nobody has driven a day's work from the app alone; 138a's L1, D1 and D2 are not built. The by-hand day in section 8 is the check.
2. **That removing the console removes the flakes.** The pty tests are the main flake source by the e2e notes, but the remaining pty test (AC-1) and the daemon-based tests may keep some. Shown by the flaky-test summary in CI for a month after R1.
3. **The CI time saved.** Not measured. Shown by the run times of the integration jobs and the absent `ui` job, before and after R1.
4. **That `delphi chat` works over SSH and on Linux** in practice; the design uses nothing terminal-specific, but no one has run it there as their main interface.
5. **The display check on macOS.** `SSH_*` variables are the only signal used; a GUI session reached another way (for example a remote desktop) opens the app, which then is a relay-class answer under GOVERNANCE §5.4 as 138a OD-4 found. Not detectable; stated, not fixed.
6. **Section 5 is complete.** It was built by reading code and specs; something the operator does by habit may be missing. Section 2.1 item 4 adds it when found.

## 11. Decisions for the operator

**Decided** by the operator on 2026-12-05, all eight as recommended: "146 decisions as recommended and merge 1001".

- **OD-1, decided:** `delphi chat` only drives work and answers cards; no knowledge-base views in it.
- **OD-2, decided:** the inline console (005c, `console.rs`, `observer.rs`, ratatui and crossterm) is retired in R1 with the Ink console.
- **OD-3, decided:** a `--home` other than the default runs `delphi chat`, never the app; `--plain`, `--inline` and `--no-mouse` are accepted and ignored for one minor release after R1, then refused; `--take`, `--workspace` and `--mission` stay; `delphi app --home <dir>` still opens the app on a scratch home.
- **OD-4, decided:** `delphi chat` answers no card when its standard input is not a terminal.
- **OD-5, decided:** rows 59-63 and 65 are dropped (the help overlay and slash menu, `/mouse`, `/pictures`, the `!` bang, the release handover, `/quit`'s console form); `delphi chat` keeps `/help` and `/quit`.
- **OD-6, decided:** where `delphi` opens the app on an unpaired workspace, it pairs, as `delphi app` does.
- **OD-7, decided:** rows 20, 21, 23, 24, 25, 45 and 47 count as covered by the terminal commands named in them.
- **OD-8, decided:** the 18 gap rows go into 138b, when it is written, as its first group, "parity with the console" (section 5.4).

The questions as they were put:

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | Does `delphi chat` need the knowledge-base views (search, sources, pin, notes, export), or only to drive work and answer cards? | **Only drive and answer.** The app has the knowledge base; at a terminal, `delphi kb search`, `delphi pages` and `delphi research` remain. Adding views to chat rebuilds part of what is being removed. If SSH use shows a need, a `/search` that prints results as lines is about 2 h. | proposed: yes; **decided as recommended, 2026-12-05** | C2 |
| OD-2 | Retire the inline console (005c, `console.rs`, ratatui) with the Ink console, or keep it as a second terminal mode? | **Retire it in R1.** It pins and redraws a block (motion and cursor control), it carries `ratatui` and `crossterm` (compile time, the operator's first reason) and its own pty tests, and two terminal modes double the tests. `delphi chat` is one mode. | proposed: yes until R1 merges; **decided as recommended, 2026-12-05** | R1 |
| OD-3 | What do `delphi --home <dir>` scratch runs and the old console flags do? | **`--home` other than the default runs `delphi chat`**, never the app, so scratch runs stay in their terminal and never pair the app to a temporary home (AGENTS.md's scratch rule holds). `--plain`, `--inline` and `--no-mouse` are accepted and ignored with one line for one minor release after R1, then refused; `--take`, `--workspace`, `--mission` stay. `delphi app --home <dir>` still opens the app on a scratch home when asked for explicitly. | proposed: yes; **decided as recommended, 2026-12-05** | O1, C1 |
| OD-4 | Should `delphi chat` answer cards when its input is a pipe? (The plain console does not check today.) | **No: no card from a pipe.** A pipe is a script, not the operator at a keyboard; Red cards must always ask the operator, and Amber cards from a script belong to `delphi run --policy`. This narrows authority; the e2e tests that answer through a pipe move to a pty (T1). | proposed: yes; **decided as recommended, 2026-12-05** | C1 |
| OD-5 | Drop the terminal-only mechanics with no app meaning: the help overlay and slash menu, `/mouse`, `/pictures`, the `!` shell bang, the release handover, `/quit`'s console form (rows 59-63, 65)? | **Drop them.** Each exists to work around a terminal; a window does it natively, and the operator's own shell is one window away from the bang. `delphi chat` keeps `/help` and `/quit`. | proposed: yes; **decided as recommended, 2026-12-05** | R1 |
| OD-6 | Where `delphi` opens the app but the workspace is not paired, should it pair (a new key, `read` and `request` only until 138a's terminal-pairing proof) or run `delphi chat`? | **Pair, as `delphi app` does.** It is the same spawn site and ticket, and the operator is at a terminal. The pairing gives what spec 120 and 138a §2.1 give; the app says when a card needs `delphi app grant <name> answer`. | proposed: yes; **decided as recommended, 2026-12-05** | O1 |
| OD-7 | May a row be closed by a terminal command kept on purpose (rows 20, 21, 23, 24, 25, 45, 47: approval mode, ratify, merge again, raise the budget, signing, connectors, distill), rather than by the app? | **Yes.** 138a AC-12 and 136 §3.7 item 1 keep governed edits, mode and budget changes off the app socket on purpose; `delphi chat` and the named commands hold them. Parity means every act has a place, not that every act is in the window. | proposed: yes; **decided as recommended, 2026-12-05** | the gate |
| OD-8 | Put the 18 gap rows (about 29-44 h) into 138b when it is written, or into a new spec? | **Into 138b**, as a "parity with the console" group, so the app's remaining work is one spec and one decision about its order. 138a §10 already says 138b waits for two weeks of 138a's friction counts; the gap rows could go first in it, since they gate this retirement. | proposed: yes; **decided as recommended, 2026-12-05** | the gate |
