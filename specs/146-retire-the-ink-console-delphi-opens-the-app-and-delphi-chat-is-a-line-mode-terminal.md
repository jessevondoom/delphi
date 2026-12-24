---
id: spec-146-retire-the-ink-console-delphi-opens-the-app-and-delphi-chat-is-a-line-mode-terminal
title: "146: Retire the Ink console: `delphi` opens the app, and `delphi chat` is a line-mode terminal"
author: architect
timestamp: "2026-12-05T00:00:00Z"
status: approved
approved_by: operator (2026-12-05)   # "when the app is ready to be a control plane i think we should remove the TUI entirely to save compilation and testing steps and reduce the potential for conflicts. we shift the "delphi" command to launch the app, with "delphi chat" still as a terminal interface. make sense?"; then, on the plan this spec writes down: "yes please do draft as proposed. your plan is good and approved"; and OD-1 to OD-8 decided as recommended: "146 decisions as recommended and merge 1001"; amendment 146-A1 (section 12) approved 2026-12-05: "approve 1020, merge 1020 and 1021"; amendment 146-A7 (§18, revision 11): operator 2026-12-18, "short code works. 4 characters, letters and numbers. 1330 is approved", read with its condition from 1317 (approved "once it has no p0 issues"); follow-up "leave off the \"y \" and just do the code it makes more sense"; met by the red-team read of revision 11 (0 P0, accept) at 3d74fd4b6; amendment 146-A8 (§19, revision 4): operator 2026-12-19, "approve 058-A15" (paired); amendment 146-A9 (§20): operator 2026-12-23, "merge all three, approve 146-A9, those four worked, go on both", accepting its one outside review as answered in §20.6
reviewed_by: []   # no Council and no Panel has reviewed this text; the operator approved the plan directly (section 9). Amendment 146-A1 had a single red-team seat's read (section 12.11), not cited here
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
> **Amendment 146-A1 (§12) was approved by the operator on 2026-12-05:** "approve 1020, merge 1020 and 1021". It is the companion that approved spec 138b depends on (138b §2.6). It makes R1's gate take evidence per row, the six no-fallback workflows rehearsed on the bundled app and the one-day trial (§12.3), corrects rows 19, 22, 27, 28, 41 and 43 and adds row 66 (§12.2), and adds a `delphi chat` slice, A1-C3, for `/settings`, `/pace`, `/attest` and `/validate` and one pipe rule over chat's widening acts (§12.5). Edits elsewhere in this text are marked **146-A1 (approved)**. A1-C3 may be claimed once this is on `main`. The operator decided the amendment's OQ-1 to OQ-7 as recommended on 2026-12-05 ("1020 decisions as recommended"; §12.9). A red-team read of fecf9d58 found no P0 ("approve with these P1 edits"); its findings were folded in at ad1cff4e (§12.11). The operator then approved the amendment.
> **Amendment 146-A3 (§14) was approved by the operator on 2026-12-11:** "146-A3 is approved, but run the red team review to ensure there are no p0s". It reclasses rows 10, 22, 28, 29, 30, 41 and 43 (138b C1-C3) to `terminal` with named commands, so R1 no longer waits on C1-C3; 138b P4b and P6 go ahead.
> **Amendment 146-A4 (§15) was approved by the operator on 2026-12-11** ("yes i approve 146-A4 and please do run red team passes"): row 9 (timers) is kept at a terminal (chat `/timer`, `delphi timers`); the app has no timers, and 138b P6 is narrowed to the restart banner.
> **Amendment 146-A5 (§16) was approved by the operator on 2026-12-12** ("1139 and 1140 are approved, merge them. 1137 has conflicts — get it ready and i'll merge it"): row 12 is met by the app's in-place "Show all"; rows 40 and 53 are brought into the app by 138b's new slices P8 and P9 (138b-A7).
> **Amendment 146-A7 (§18, revision 11) was approved by the operator on 2026-12-18** ("1330 is approved", met once the red-team read found no P0): a card that `delphi chat` can allow carries a 4-character code, and typing the code allows it. The console stays in line mode with no paste markers. It pairs with 058-A14.
> **Amendment 146-A9 (§20) was approved by the operator on 2026-12-23** ("merge all three, approve 146-A9, those four worked, go on both"): it drops row 51 (the mission notebook) from the parity gate, because the operator doesn't use pinning. The rehearsal covers five rows.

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
5. **146-A1 (approved):** item 1's rule ("closed when its covering work is merged") is replaced by §12.3: a row closes only with evidence of its kind (§12.3 item 1). For a slice's row, that is the merged pull request, a named test and its tracker row. For an `app (main)` or `terminal` row, it is a named test or a recorded check. The six no-fallback rows also need a pass in 138b H6's rehearsal on the bundled app, with the operator's words. The 138a rows need H6's live checks. T1's test migration and the one-day trial of section 8 are hard gates. `delphi lint` checks the parity ledger. Merged slices alone close no row.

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

**146-A1 (approved)** adds one slice and widens two (§12.6): **A1-C3** (`delphi chat`'s `/settings`, `/pace`, `/attest` and `/validate`, plus one pipe rule over chat's existing widening acts; 6-8 h; after C1, before T1). **T1** gains the parity ledger and its lint check (+2-3 h). **R1** turns the lint's open-row failure on by deleting `ui/` (+0.5 h). With them and the amendment's own text (A1-S0, 2-3 h), the retirement's own total is about 36-51 h.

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
| 19 | The decisions pane: everything the operator owes, not only cards (044) | `decisions-pane.ts` | cards: rows 15-18; proposals, lesson cards and Council choices are not listed in the app | **gap**: list them read-only in L1's needs-you, each with where to act (138b, 1-2 h). **146-A1 (approved):** wider than this; every raised decision and digest item must also be answerable, closed by 138b P1 and P2 (§12.2) |
| 20 | Approval mode (`/permissions`, Shift+Tab) | `mode.ts` (005e §10.3) | 138a AC-12 refuses `permissions.set` on the app socket | terminal: chat `/permissions` |
| 21 | `/ratify` proposals (config, manifests, specs) | `run.ts` | 138a AC-12 refuses `ratify.apply`; governed edits stay at a terminal (136 §3.7 item 1) | terminal: chat `/ratify` |
| 22 | `/decisions`: an optimistic build's provisional decisions (015) | `decisions.ts` | 138b's curation and review item | 138b; terminal meanwhile: `delphi decisions`, chat `/decisions`. **146-A1 (approved):** 138b C3, with `delphi decisions` and chat `/decisions` kept (§12.2) |
| 23 | `/merge`: the gates and merge card again for a kept branch | `run.ts` | the merge card is answered in the app (row 15); starting it again is not | terminal: chat `/merge` |
| 24 | `/budget`: show, change | `run.ts` | show: the app's Settings (`session.snapshot`, main); change: 138a AC-12 refuses `budget.set` | app (main) to show; terminal: chat `/budget` to change |
| 25 | `/xenia`: the org store and the steward's signing card | `xenia.ts` (011) | signing stays with the operator at a terminal | terminal: `delphi xenia` |
| 26 | `/org`: bundles, goals, perspectives; add, update, remove | `org.ts` | none in the app | terminal: `delphi bundle`; **gap** for the read view (138b, 2 h) |
| 27 | `/attest`: check facts taken from a saved summary | `run.ts` | 138b's curation and review item | 138b. **146-A1 (approved):** `terminal`: `delphi kb attest` (on main) and chat `/attest` (A1-C3), per 138b OD-6 (§12.2) |
| 28 | `/validate`: held-back research, promote, ratify, discard | `run.ts` | the app reads `validation.pending` (jobs grant); acting is 138b's review item | 138b; terminal meanwhile: `delphi validation`. **146-A1 (approved):** `delphi validation` does not reach held research; 138b C3, with chat `/validate` (A1-C3) as the terminal fallback (§12.2) |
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
| 41 | `/settings`: change one, or accept a proposed one | `run.ts` | 138b's settings item (a fixed list that never widens authority) | 138b. **146-A1 (approved):** 138b C1 for the narrowing moves, chat `/settings` (A1-C3) for the rest (§12.2) |
| 42 | `/reduce-motion` | `reduce-motion.ts`, `motion.ts` | the app follows the system setting and `DELPHI_REDUCE_MOTION` (138a AC-9; `app/test/motion.test.ts`); chat never animates (C1) | app (main); 138a L1 for the Work view (not built); chat (146 C1) |
| 43 | `/pace sprint|frugal` | `run.ts` | 138b's settings item | 138b. **146-A1 (approved):** 138b C1 for moves toward `frugal`, chat `/pace` (A1-C3) for the rest (§12.2) |
| 44 | `/models`, `/agents`, `/usage` | `run.ts` | the app's Team and Activity rosters, `usage.get`; chat has all three | app (main); chat (exists) |
| 45 | `/connectors`, `/mcp` | `run.ts` | none in the app | terminal: `delphi connectors`, `delphi mcp --check` |
| 46 | `/resume-host`: carry a coding tool's handoff into the session as a task | `run.ts` | none | **gap**: a Resume button in the app under `control` (138b, 1-2 h) |
| 47 | `/distill`: the writer drafts bundle knowledge | `run.ts` (027) | none in the app | terminal: chat `/distill` |
| | **Knowledge and research** | | | |
| 48 | Search the knowledge base (`/search`, ctrl+k), preview, read | `archives.ts`, `panel.ts` (028, 043) | the app's Knowledge screen (111 §5 item 3, 117) | app (main) |
| 49 | Cite a document into the prompt (`@path`) | `panel.ts`, `complete.ts` | needs the app's composer | **gap**: "Cite in prompt" into D2's composer (138b, 1 h) |
| 50 | `/sources`: where answers came from | `research.ts` | the app's Activity shows what each agent read (111 §5 item 1) | app (main) |
| 51 | `/pin`, `/notes`: the mission notebook (dropped by 146-A9, §20) | `run.ts` | none | **gap**: the notebook in the app, read and pin (138b, 2-3 h) |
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
| 66 | Say which project a host session works in: `/workspace set`, `show`, `clear`, `sessions` (062-A2 Rule 4, proposed) | none (new in 062-A2) | the app's selector, `delphi workspace`, and `delphi chat`'s `/workspace` | the app (proposed, not approved); chat (proposed, not approved) |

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
| 51 | The mission notebook: read and pin (dropped by 146-A9, §20) | 2-3 |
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
| One working day on the app and `delphi chat` alone | by hand, before R1: the operator drives a day's work with no `delphi-ui`; anything reached for and missing becomes a row (section 2.1 item 4). **146-A1 (approved):** a hard gate, recorded in the parity ledger (§12.3 item 4) |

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

## 12. Amendment 146-A1: the parity gate takes evidence, and `delphi chat` gains `/settings`, `/pace`, `/attest` and `/validate` (APPROVED)

**Status: approved by the operator, 2026-12-05.** The operator's words, verbatim: "approve 1020, merge 1020 and 1021". The spec keeps its approval of 2026-12-05. The marked edits now bind, and slice A1-C3 (with the widening of T1 and R1) may be claimed once this is on `main`. The history:
- The operator asked for a draft, not an approval: "merge 1012 and draft the 146 amendment" (2026-12-05, verbatim).
- The operator then decided OQ-1 to OQ-7 as recommended: "1020 decisions as recommended" (2026-12-05, verbatim; §12.9).
- Under OQ-7, one red-team read comes before approval. **Red-team read requested 2026-12-05; approval follows.**
- The read of fecf9d58 found no P0 and gave the verdict "approve with these P1 edits". Its findings were folded in at ad1cff4e (§12.11).
- The operator approved the amendment: "approve 1020, merge 1020 and 1021" (2026-12-05, verbatim).

**Provenance.** Drafted by the architect seat in a Claude Code session on 2026-12-05, from:
- spec 138b §2.6 (approved and merged in #1012), which states what this amendment must carry, together with 138b §2.2, §2.3, §2.5 H6, §4 (its order and the P4b checkpoint) and §6 (P9-P11);
- Council t_0013's record (`missions/2026-12-03-app-control-plane-138a/councils/002-council-review-of-spec-138b.md`):
  - the architect's P1: rows 41 and 27 need a verified terminal command and an owning slice;
  - the red-team's retirement paragraph: reconcile rows 22 and 28, name a working `/attest` path, require per-row evidence, the test migration and a bundled-app rehearsal;
  - the risk "premature R1: rows get marked closed while only partly covered";
- the red-team read of 138b at ded0c990 and its re-check, as 138b §11 records them (P0: raised and digest decisions would lose their only answer surface at R1);
- the code on main at 8913ed0c, read and not run (§12.1).

**What it does not change.**
- No new grant, daemon method, app method or process-start site, and no change to `.github/`.
- Sections 2.2 to 2.5 stand, except for the chat pipe rule of §12.5 item 6, which is marked as a change to existing behaviour.
- The OD-1 to OD-8 decisions stand.
- The 18 gap rows stay assigned to 138b (OD-8); this amendment only names the owning slice of each.

### 12.1 What is true on main today (8913ed0c)

1. **`delphi chat` has no `/settings`, `/pace`, `/attest` or `/validate`.**
   - Its parsed inputs are `Agents`, `Answer`, `Budget`, `Build`, `Council`, `Decisions`, `Distill`, `Help`, `Merge`, `Mission`, `Missions`, `Models`, `More`, `Pause`, `Permissions`, `Prompt`, `Quarantine`, `Quit`, `Ratify`, `ReduceMotion`, `Resume`, `Solo`, `Stop`, `Timer`, `Unquarantine` and `Usage` (`crates/delphi/src/chat.rs`).
   - There is no `delphi settings` command (138b §6 P9).
   - Chat sends these acts today whatever its standard input is: `budget.set`, `permissions.set`, `ratify.apply` (`ratify_console::handle`), `agents.unquarantine`, `session.solo` (a bare `/solo` sends `{}` and flips it), `build.merge`, and `decisions.review` (`/decisions ratify`).
2. **The console's `/settings` and `/pace`** call the daemon's console-scope `settings.get`, `settings.set`, `settings.accept` and `settings.dismiss` (`ui/src/run.ts`).
   - `/pace <word>` is `settings.set {key: "pace"}`.
   - `/settings reset <role>` is `settings.set {key: "role_tier.<role>", value: "default"}`.
   - `settings.set`, `settings.accept` and `settings.dismiss` are on the seat lists (`crates/delphi-core/src/seat.rs`).
   - `settings.get` returns the current `pace` (`service.rs`, `settings_get`).
3. **The console's `/attest` is `delphi kb attest`.**
   - `attestCommand` in `ui/src/save.ts` runs `delphi kb attest --list [<page-id>]` or `delphi kb attest --yes|--no <claim-id>`.
   - These reach `kb_extract::attest_cmd` (`crates/delphi-engine/src/kb_extract.rs`), which lists open key-fact cards and calls the library's `attest_claim` or `reject_claim`.
   - `delphi kb attest` is on main and in the CLI reference. `cmd_kb` refuses it inside an agent seat.
   - **It is not `xenia.attest.prepare` and `xenia.attest.decide`.** Those are the steward's signing card, reached by the console's `/xenia` (row 25, `terminal: delphi xenia`). 138b §2.6 item 1 and §6 P9 say otherwise (§12.7).
4. **The console's `/validate` (row 28)** calls `pending.list`, `pending.pass`, `pending.ratify` and `pending.discard` (`ui/src/run.ts`, `validate`).
   - `pending.ratify` and `pending.discard` take the entry's `rel` (`service.rs`, `pending_decide`).
   - **No terminal command reaches them.** `delphi validation`'s subcommands (`score`, `audit`, `report`, `latch`, `retract`, `unquarantine`, `more`, `queue`, the `tier` set and `accept-all`) work on validated facts and the claim queue, not on held research.
   - So row 28's "terminal meanwhile: `delphi validation`" names no working fallback, and 138b §2.6 item 3 repeats it.
5. **Row 22's acts exist at a terminal:** `delphi decisions [list|show|ratify|reject]` and chat `/decisions` are on main. So are row 29's `delphi retro accept|reject` and row 30's `delphi teach`.
6. **Raised decisions and digest items are answered only by the console's decisions pane** (`ui/src/inbox.ts` and `ui/src/app.tsx`, through `decision.resolve` and `digest.act`; 138b §6 P10, P11). Row 19 as written lists proposals, lesson cards and Council choices read-only, and misses them.
   - The same pane also calls `decision.retry_brief`, `decision.reply` and `decision.confirm`, and answers ticked recommendations in bulk (`ui/src/app.tsx`, the `retry`, `reply` and `accept` actions; spec 044).
   - Section 5 has no row for these (§12.2, row 66).
7. **Every 138a slice is built** (tracker: A1, A2, C1, D1, D2, L1, W1, X). The 138a slices that rows 1, 2, 4, 5, 6, 14, 18, 42 and 57 name are on main; under §12.3 those rows still need their evidence.
8. **`xenia_terminal::inside_an_agent_seat`** is true when `DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN` or `DELPHI_SEAT` is set. Its own comment says a command can unset them: "a confirmation under the parity posture, not a boundary".
9. **Mission notes and tracker files take CI's fast path** (`.github/scripts/docs_only.sh`: `missions/*.md` runs the lint and spec checks, no cargo test). A cargo test over the ledger would never run on a pull request that edits only the ledger. `delphi lint` does run on that path.

### 12.2 Row corrections

These replace the status column of section 5.1 for the rows named.
- Rows 19, 22, 27, 28, 41 and 43 carry a **146-A1 (approved)** mark in section 5.1.
- Rows 10, 29, 30 and 36 are only made precise here (their owning slice and fallback).
- Row 66 is new (section 2.1 item 4).

| Row | What | Was | Now: closed by | Terminal fallback after R1 |
| --: | :-- | :-- | :-- | :-- |
| 19 | Everything the operator owes. Now also **answering** every decision an agent raises (`raise_decision`: `spec`, `question`, `council`, `release`, `budget`) and every digest item (claim reviews, staged notes, provisional notes, acquisitions, consolidation proposals, the `accept-all-…` card) | gap: a read-only list | 138b P1 (the owed list) and P2 (the generic decision card: `app.decision_get`, `app.decision_resolve`, `app.digest_answer`, `app.digest_review`) | none: no fallback, rehearsal required (§12.3) |
| 22 | `/decisions`: an optimistic build's provisional decisions (015) | 138b; terminal meanwhile | 138b C3 (`app.decisions_review`) | `delphi decisions`, chat `/decisions` (both on main) |
| 27 | `/attest`: check key facts taken from a saved summary | 138b | **`terminal`** (138b OD-6): `delphi kb attest` (on main), plus chat `/attest` (A1-C3) | the same |
| 28 | `/validate`: held research: list, pass, ratify, discard (058 §14) | 138b; terminal meanwhile `delphi validation` | 138b C3 (`app.pending_*`) | chat `/validate` (A1-C3); none until A1-C3 merges (§12.1 item 4) |
| 10 | `/solo` | 138b | 138b C1 (solo on, `app.session_solo`) | chat `/solo` (on main) |
| 41 | `/settings`: change one, or accept a proposed one | 138b | 138b C1, for the moves `settings_narrow::allowed` permits | chat `/settings` (A1-C3) for everything else: `role_tier.<role>`, `reset <role>`, an off-list proposal accepted or dismissed, `mission_budget_usd` |
| 43 | `/pace sprint|frugal` | 138b | 138b C1, for moves toward `frugal` | chat `/pace` (A1-C3) for every other move |
| 29 | `/retro` | 138b; terminal meanwhile | 138b C2 | `delphi retro` (on main) |
| 30 | `/teach` | 138b; terminal meanwhile | 138b C2 | `delphi teach` (on main) |
| 36 | `/export`, `/export all` | gap ("`delphi sessions --export` at a terminal (1-2 h) or an Export button") | 138b P4a (`app.export`, under `private`, every session of the mission). **The `delphi sessions --export` option of section 5.1 is not taken** (below) | none: no fallback, rehearsal required |
| 66 (new) | The decisions pane's other acts (044): `decision.confirm` (an answer with conditions), `decision.retry_brief` (ask a model for a brief again), `decision.reply` (a typed reply a model reads), and answering ticked recommendations in bulk | (missing) | `decision.confirm`'s answer with conditions: 138b P2 (`app.decision_resolve`'s `conditions`). The other three: **dropped** (below), taking effect when the operator approves this amendment | none needed for the dropped three |

**Rows 22 and 28, re-paired.**
- Each row now pairs its app slice with a terminal command that does the same acts: row 22 with `delphi decisions`, row 28 with chat `/validate`.
- Before this amendment both rows had a "meanwhile" fallback, and row 28's (`delphi validation`) did not reach the acts it names.
- The fallback stays after C3 merges, and it is what a reclass would name on a halt (§12.4).

**Row 36: why `delphi sessions --export` is not taken.**
- It would take row 36 out of the no-fallback six.
- But it adds a second export sink beside 138b P4a's. That sink would need its own label gate at the sink, its own exclusion of history, private-scope and unlabeled items, and its own every-session test (138b AC-9).
- And it would be built before the one it duplicates.
- The recommendation is to prove P4a's export in the rehearsal. A terminal twin over P4a's daemon-built export can follow by its own amendment if the day trial shows the need.

**Row 66: what is dropped, and why.**
- **The bulk answer** is 138c's "batch answers" (138b §10), deferred until 138a §2.7's counts.
- **`decision.retry_brief`** starts a model call, which no app read may do (138b §2.1 item 5). The generic card shows the raised record itself.
- **`decision.reply`** hands typed text to a model to read. At a terminal, the same is a prompt to the orchestrator in `delphi chat`.

Each drop loses only a convenience, never an answer. Every decision stays answerable by P2's card.

**The 18 gap rows, by owning 138b slice.** OD-8 assigned them to 138b, and 138b §2.2 named the slices:
- 3: P7
- 7: P5
- 8: P6
- 9: P6
- 11: P5
- 19: P1, P2
- 26: P7
- 31: P2
- 33: P2
- 34: P3
- 35: P3
- 36: P4a
- 37: P3
- 39: P1
- 46: P3
- 49: P4b
- 51: P1 (read), P4a (pin)
- 52: P4b

Each row's "closes it" is its owning slice's merge plus §12.3's evidence.

**Off-list settings.** These are the moves `settings_narrow::allowed` refuses (138b §2.3 C1 item 1, AC-12):
- `pace` away from `frugal`;
- `role_tier.<role>` and `reset <role>`;
- `solo` off;
- accepting or dismissing a proposal whose move is off the list;
- `mission_budget_usd`.

They have no app path, by design. Their owning slice is A1-C3 (chat `/settings`, `/pace`), along with chat `/solo` and `/budget` on main. Their verified fallback is AC-14's test, which changes each one at a terminal and reads it back. Until A1-C3 merges, rows 41 and 43 have no terminal fallback.

### 12.3 The gate for R1, with evidence

This replaces section 2.1 item 1's rule that a row is "closed when its covering work is merged". Items 2 to 4 of section 2.1 stand.

1. **A row is closed only with evidence of its kind**, written on its ledger line (item 4). The kinds are:
   - **A slice's row** (a 138a, 138b or 146 slice): the merged pull request; one named test that exercises the row's act (a test the slice's own criteria name, or one added for the row); and the slice's tracker row, with state `built` or `merged`. **For most rows the slice's own test is the whole evidence.** Only the six no-fallback rows (item 2), the 138a rows (item 3) and the day trial (item 6) add anything.
   - **`app (main)` or `terminal`** (the 22 rows covered on main, row 27 included): the feature or command as it is on main, and either a named test that exercises it or a recorded check (OQ-5): the date, `delphi --version`, what was run on a scratch home, and what it did.
   - **`dropped`:** OD-5 (rows 59-63, 65), or this amendment (row 66's dropped acts), or a later amendment that drops the row.
   - **`gap`, `owed`, or any row whose evidence is missing, fails or was "not run"** stays open.

   A named test must exist as a function under `crates/`, `app/test` or `ui/test`, and must not be `#[ignore]`d (or skipped). The lint checks both (AC-18).
2. **The six no-fallback rows** (19, 33, 36, 39, 46) also need **a pass in 138b H6's rehearsal** on the bundled `Delphi.app` of a release carrying the slices: each workflow end to end, in the app only. Row 51 was the sixth until 146-A9 (§20) dropped it; the words "six no-fallback rows" stay because `delphi lint` finds the list by them.
   - **Each rehearsal line records:** the date; `delphi --version`; the app's version; the outcome (`pass`, `fail` or `not run`); **whether the key held `private`, and how it got it** (the pairing offer or `delphi app grant <name> private`); and **`operator-said:`**, the operator's own words accepting the result, verbatim.
   - **All six need `private`.** Row 33's Choose opens the Council's decision through `app.decision_get`, which is under `private`; 138b §1's "five of six" leaves it out (§12.7). A run with `private: no` leaves the row open until it is rehearsed again with `private`.
   - **Row 19's rehearsal answers three things:** a non-Council raised decision (a `question` or `release` decision) from the generic card; one digest item through `app.digest_answer` (a claim review or a staged note); and one through `app.digest_review` (an acquisition, a consolidation proposal, a provisional note or the accept-all card). It also records **whether the key held `review`**, which `app.digest_review` needs.
   - **Row 33's rehearsal** answers a Council's request to choose, not only Follow.
3. **The 138a rows** (1, 2, 4, 5, 6, 14, 18, 42, 57) also need their part of **138b H6 item 1's live checks** to be recorded as passed on the bundled app: drive, Take over, cancel and Stop all, the Work view, reconnect, reduce motion, and the title and Dock badge, each as its row needs.
4. **The parity ledger.** T1 creates `missions/2026-12-03-app-control-plane-138a/146-parity-ledger.md` (the folder of the mission that holds 138a and 138b; §12.10 item 6).
   - It has one line per row of section 5.1, every row added later included. Each line holds the row, its status, what closed it, its evidence and its tracker row.
   - It has a rehearsal column for the six rows and a live-check column for the 138a rows.
   - It holds **T1's AC-11 table**: each console-only test of section 2.5 with its replacement and result.
   - It holds a `day-trial:` line, and a `halt:` line if the operator halts at 138b's checkpoint (§12.4).
   - Any pull request may add evidence to it. The ledger is a mission note: no spec changes when it does.
   - Its head says, and the lint enforces, that **an agent never writes an `operator-said:` field**: only the operator does, or a session copying the operator's words from the operator's own turn, verbatim, as for `--operator-said` (AGENTS.md).
5. **The ledger is checked by `delphi lint`**, not by a cargo test. Ledger edits take CI's fast path, which runs the lint and no cargo test (§12.1 item 9). T1 adds `check_parity_ledger` to `crates/delphi/src/lint.rs`, with its unit tests (AC-18 to AC-21). **No change to `.github/`.**
6. **The one-day trial of section 8 is a hard gate.** The operator drives a working day from the app and `delphi chat` alone, with no `delphi-ui`. The ledger's `day-trial:` line records the date, the versions, `pass` or `fail`, the rows the day added, and `operator-said:`. Each row the day adds (section 2.1 item 4) is closed before R1.
7. **Merged slices alone close no row.** R1 starts only when items 1 to 6 hold.
   - R1's pull request carries the ledger.
   - Once `ui/` is gone, `check_parity_ledger` fails on any open row, a missing AC-11 table, or a missing or failed day trial (AC-20). So R1's own CI enforces the gate.
   - The operator checks the ledger at the terminal when merging R1 (section 2.1 item 3).

**138b's dependencies, as they bear on R1.**
- R1 waits on the slices that close rows:
  - 138b H1, H2 and H3 (prerequisites);
  - P1, P2, P4a and P3 (the six no-fallback rows, and rows 34, 35 and 37);
  - P4b, P5, P6, P7, C1, C2 and C3;
  - H6 (the live checks and the rehearsal).
- It also waits on 146's own C2, O1, T1 and A1-C3.
- **R1 does not wait on** 138b K1, K2, H4, H5 or spec 138c (138b §1, §4).

### 12.4 A halt at 138b's checkpoint

138b §4 puts a checkpoint, not a stop, before P4b. There, 138a §2.7's counts go to the operator. If 138a §2.7 item 4's tripwire has fired, the operator decides whether the rest of 138b proceeds.

1. **If the operator halts there**, P1, P2, P4a and P3 are already built (they come before the checkpoint), so rows 19, 31, 33, 34, 35, 36, 37, 39, 46 and 51 can close.
   - The rows the remaining slices would close stay open: 3, 7, 8, 9, 11, 26, 49 and 52, and C's rows 10, 22, 28, 29, 30, 41 and 43.
   - **R1 stays blocked** unless a later amendment to this spec reclasses each such row: as `terminal`, naming a command with a recorded check, or as `dropped`, with the operator's acceptance.
   - A halt reclasses nothing by itself. The ledger's `halt:` line records the date and the operator's words.
   - 138b §4 item 3 lists rows 34, 35 and 37 among those left open; P3 closes them before the checkpoint (§12.7).
2. **The command each row would name, for that later amendment's use** (not a reclass now), and what is verified:

| Row | Command a reclass would name | Verified? |
| --: | :-- | :-- |
| 3 | chat streams `delta.frame` (C1) | yes: C1's `spec_146_ac_5_deltas_are_coalesced_and_appended` |
| 7 | chat `/build [--optimistic]` | on main (`Input::Build`); no test named yet |
| 8 | chat `/resume`, `/pause` | on main; no test named yet |
| 9 | chat `/timer`; `delphi timers` | on main; no test named yet |
| 11 | chat `/quarantine` | on main; no test named yet |
| 26 | `delphi bundle list` | on main, but it lists bundles only; goals and perspectives (`org.view`) have no terminal read. **Not a full fallback** |
| 49 | none verified: chat sends `@<path>` as prompt text, and whether the daemon resolves it as the console's cite does is unchecked | **no** (A1-C3's build check C-B3) |
| 52 | `delphi kb import` | on main; no test named yet |
| 10, 41, 43 | chat `/solo`; chat `/settings`, `/pace` | `/solo` on main; the others in A1-C3 |
| 22 | `delphi decisions`; chat `/decisions` | on main; no test named yet |
| 28 | chat `/validate` | A1-C3 |
| 29, 30 | `delphi retro`; `delphi teach` | on main; no test named yet |

3. **The six no-fallback rows have no command to name.** 138b orders P1, P2, P4a and P3 before the checkpoint, so a halt there leaves them built. A halt before they merge (the operator stopping 138b earlier) leaves R1 blocked unless the operator drops a row by amendment. Dropping a row loses its act.

### 12.5 Slice A1-C3: `/settings`, `/pace`, `/attest`, `/validate`, and one pipe rule in `delphi chat`

A1-C3 is built on C1's line mode (`Shared::say`, the waiting-card prompt, and `chat::answer_refusal`'s check of standard input). Each new command is the console's twin: the same daemon method and parameters, or the same library call as the terminal command. Each is listed in `/help` from `chat.rs` (`CHAT_ONLY`), not from the frozen `ui/src/commands.json`, and is removed from the "not in delphi chat" answers of section 2.2 item 10.

1. **`/settings`.**
   - With no argument: `settings.get`, printed as lines. These are each role's tier, `pace`, `reduce_motion`, the budget, and the waiting proposals with their ids.
   - **Every proposal's text, reason and value is drawn through `chat::flat`**, since a proposal's reason can be agent text.
   - `set <key> <value>`, `accept <id>`, `dismiss <id>` and `reset <role>` send what the console sends (§12.1 item 2).
   - A change is printed once, from the daemon's event, as in the console.
2. **`/pace`.**
   - With no argument: the current pace and the three words.
   - `sprint`, `balanced` or `frugal` sends `settings.set {key: "pace", value}`.
   - The pace is held by the daemon and lasts until the daemon stops, as today.
3. **One function decides which settings move narrows:** `settings_narrow::allowed(current, key, value)`, in `crates/delphi-core`.
   - It allows `reduce_motion` (either value), `pace` toward `frugal` from the current value, and `solo` on.
   - It refuses every other move, and any key it does not list.
   - 138b C1's `SETTINGS_FROM_APP` is this function. Whichever slice lands first writes it, and the other uses it (AC-15). 138b's text does not yet name it (§12.7).
4. **`/attest`.**
   - `/attest [<page-id>]` lists the open key-fact cards exactly as `delphi kb attest --list [<page-id>]` does, through `chat::flat`.
   - `/attest y <claim-id>` and `/attest n <claim-id>` confirm or reject one, as `delphi kb attest --yes|--no` does.
   - It calls the same library functions **in process**. There is no new process-start site (`crates/delphi/tests/spawn_sites.toml` unchanged) and no daemon method.
   - `y` and `n` are refused from a pipe (item 6) and inside an agent seat (item 7).
   - **The pipe refusal adds little under parity:** a script can run `delphi kb attest --yes <claim-id>` itself. It is kept so that chat's rule is uniform.
5. **`/validate`** takes `[list | pass | ratify <n…> | discard <n…>] [project=<name>]`, as the console does.
   - `pending.list` numbers the held entries.
   - `ratify` and `discard` take numbers from the last list of the same project and send each entry's `rel`, as the console does. A number not in that list is refused.
   - `pass` runs `pending.pass`.
   - Ratified entries are noted, not validated (058 §14). Every title and URL is drawn through `chat::flat`.
6. **One pipe rule for every seat-only act that widens** (a **change to existing chat behaviour**, marked; it extends OD-4). When standard input is not a terminal, `delphi chat` refuses each of these with one line naming where to act, and sends nothing:
   - `/budget <usd>` above the current cap (`budget.set` raises; a lower cap is sent);
   - `/permissions <mode>` (`permissions.set`; `/permissions revoke` is sent);
   - `/ratify` apply (`ratify.apply`; reject is sent);
   - `/unquarantine` (`agents.unquarantine`);
   - `/solo off`, and a **bare `/solo`**: from a pipe it is refused with "from a pipe, say /solo on" (it would flip, possibly off); `/solo on` is sent;
   - `/merge` (`build.merge`);
   - `/decisions ratify` (`decisions.review` keeping a provisional decision; revert is sent);
   - every `/settings` and `/pace` move `settings_narrow::allowed` refuses, including `/settings accept` and `dismiss` of an off-list proposal;
   - `/attest y|n`, and `/validate pass|ratify|discard`.

   Reading forms are always sent. At a terminal, every act is sent as today. **"A terminal" is any standard input that is a terminal, a pseudo-terminal included**, so a process that opens a pty passes the check. This is hardening, not a boundary (Authority, below).
7. **The agent-seat check** (`xenia_terminal::inside_an_agent_seat`: `DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN` or `DELPHI_SEAT`) refuses the `/attest` and `/validate` acts, and every `/settings` or `/pace` move that `settings_narrow::allowed` refuses, when `delphi chat` runs inside an agent seat. It is **a confirmation, not a boundary**: a command can unset the variables (§12.1 item 8).
8. **The seat.** `settings.set`, `settings.accept`, `settings.dismiss` and the `pending.*` acts are seat-only for a console. `delphi chat` holds the seat; without it they are refused with spec 136's words, as every seat-only method is in chat.
9. **Build-time checks**, each written into A1-C3's tracker row before its code:
   - **C-B1 (answered on main):** `pending.ratify` and `pending.discard` take `rel` (§12.1 item 4).
   - **C-B2 (answered on main):** `settings.get` returns `pace` (§12.1 item 2).
   - **C-B3 (open):** whether a chat prompt containing `@<kb pointer>` is resolved by the daemon as the console's cite is (row 49; §12.4). The answer is recorded, not built.
   - **C-B4 (open):** how chat reads the current mission budget for the `/budget` comparison (`session.snapshot` or `settings.get`'s budget). If it cannot read the budget, a piped `/budget` is refused.

### 12.6 Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A1-S0 | (this amendment) | this file, `compiled/`, the tracker (`146/A1-S0.md`, `146/A1-C3.md`) | (docs) | 2-3 | none | none (approved 2026-12-05) |
| A1-C3 | AC-14, AC-15, AC-16, AC-17, AC-22 | `crates/delphi/src/chat.rs` (the four commands, the pipe rule over existing commands, the agent-seat check, `CHAT_ONLY`), `crates/delphi-core/src/settings_narrow.rs` (new, unless 138b C1 wrote it), `crates/delphi/tests/chat_line.rs`, `docs/reference/` regenerated if the help text is listed | 380-480 | **6-8** (3-5 for `/settings`, `/pace` and `/attest`, as 138b §2.6 estimated; about 1 for `/validate`, OQ-2 decided; about 2 for the pipe rule over existing commands and its tests) | C1 (built) | none (146-A1 approved 2026-12-05) |
| T1 (widened) | AC-11, **AC-18, AC-19, AC-21** | as section 4, plus the ledger file (§12.3 item 4) and `check_parity_ledger` in `crates/delphi/src/lint.rs`, with its unit tests | +180-240 | +2-3 (T1 becomes 5-7) | C2, O1, A1-C3 | none (146-A1 approved 2026-12-05) |
| R1 (widened) | AC-12, AC-13, **AC-20** | as section 4; the lint's open-row failure takes effect when `ui/` is deleted | +20-40 | +0.5 (R1 becomes 5.5-7.5) | T1, the gate (§12.3) | the gate; gate paths: the operator merges at a terminal |
| | **Added by 146-A1** | | | **10.5-14.5** (A1-S0 included); section 4's 25-36 h becomes about 36-51 h | | |

- The rehearsal and the live checks are 138b H6's (3-4 h plus the operator's time), counted in 138b.
- Writing the evidence lines for the rows already covered is about 2-4 h of a builder's time (about 34 rows: 22 on main, row 27 among them, and 12 by 138a slices; OQ-5 decided: a recorded check is enough for the 22 rows on main where no test exists). It is not in the figures above. It falls in T1, or in whichever pull request adds the lines.
- A1-C3 may travel with C2, O1 and T1 as one same-spec bundle (CONTRIBUTING's rules). R1 still travels alone.

### 12.7 Notes on spec 138b's text (not edited here: one spec per pull request)

Decided (OQ-6, "1020 decisions as recommended", 2026-12-05): these are corrected in 138b by an erratum, sent as its own pull request on 138b after this amendment.

1. **138b §2.6 item 1 and §6 P9** describe chat `/attest` as "the console's `xenia.attest.prepare` and `xenia.attest.decide`, with its code", and say no CLI command covers it.
   - The console's `/attest` is `delphi kb attest`, on main (§12.1 item 3). The `xenia.attest.*` card is `/xenia`'s, row 25.
   - This amendment follows the console: chat `/attest` is the key-fact check.
   - 138b's build is unaffected: it builds nothing for row 27 (OD-6).
2. **138b §2.6 item 3** names `delphi validation` as row 28's terminal fallback. It does not reach held research (§12.1 item 4). This amendment names chat `/validate` instead.
3. **138b §4 item 3** lists rows 34, 35 and 37 among the rows a halt at the checkpoint leaves open. P3, which closes them, comes before the checkpoint (§12.4 item 1).
4. **138b §1 and H6** say `private` is needed for five of the six no-fallback rows. Row 33's Choose opens the Council's decision through `app.decision_get`, under `private`, so it is six of six (§12.3 item 2).
5. **138b §2.3 C1** should name `settings_narrow::allowed` as the one function behind `SETTINGS_FROM_APP`, shared with chat (§12.5 item 3).

### 12.8 Acceptance criteria (146-A1)

14. **AC-14 (`/settings` and `/pace` at a terminal):**
    - Each form sends the console's method and parameters (§12.1 item 2).
    - A change is printed once, from the daemon's event.
    - `reset <role>` sends `role_tier.<role>` = `default`.
    - Without the seat, each change is refused with spec 136's words.
    - For each off-list setting of §12.2, a change made at a terminal reads back through `settings.get`.
    - Proposal text is drawn through `chat::flat`.

    Tests: `chat::tests::spec_146_ac_14_settings_and_pace_send_the_consoles_calls` (a table of forms), `chat::tests::spec_146_ac_14_a_proposal_reason_cannot_draw_a_fake_prompt`, `chat_line.rs::spec_146_ac_14_each_off_list_setting_changed_at_a_terminal_reads_back`.
15. **AC-15 (one narrowing function):**
    - `settings_narrow::allowed` permits `reduce_motion`, `pace` toward `frugal` from the current value, and `solo` on, and refuses every other move: `frugal` → `balanced`, `balanced` → `sprint`, `role_tier.*`, `reset`, `mission_budget_usd`, `solo` off, and any unlisted key.
    - Chat and 138b C1 decide through it.

    Tests: `settings_narrow::tests::spec_146_ac_15_only_moves_toward_frugal_and_the_listed_keys`, `chat_line.rs::spec_146_ac_15_a_piped_pace_sprint_is_refused_and_nothing_changes`.
16. **AC-16 (`/attest`):**
    - `/attest [<page-id>]` prints the cards `delphi kb attest --list` prints for the same library.
    - `y` and `n` confirm or reject through the same library calls, and are refused from a pipe and inside an agent seat.
    - Card text passes `chat::flat`.
    - No process is started (`spawn_sites.toml` unchanged) and no daemon method is called.

    Tests: `chat::tests::spec_146_ac_16_attest_lists_what_kb_attest_lists`, `chat::tests::spec_146_ac_16_attest_answers_are_refused_from_a_pipe_and_inside_an_agent_seat`, and the existing `crates/delphi/tests/spawn_sites.rs`.
17. **AC-17 (`/validate`):**
    - `list`, `pass`, `ratify <n…>` and `discard <n…>`, with `project=<name>`, send the console's calls.
    - A number not in the last list of the same project is refused.
    - The acts are refused from a pipe and inside an agent seat.
    - Titles and URLs pass `chat::flat`.

    Tests: `chat::tests::spec_146_ac_17_validate_sends_the_consoles_calls`, `chat::tests::spec_146_ac_17_validate_acts_are_refused_inside_an_agent_seat`, `chat_line.rs::spec_146_ac_17_a_held_entry_is_ratified_by_its_number_and_is_noted_not_validated`.
18. **AC-18 (the ledger's form, in the lint):** `delphi lint` (`check_parity_ledger`) fails when any of these holds:
    - a row of section 5.1 has no ledger line;
    - a line's status is not one that row's section 5.1 entry, as amended, allows;
    - a closed line lacks evidence of its kind (§12.3 item 1);
    - a named test is not found as a function under `crates/`, `app/test` or `ui/test`, or is `#[ignore]`d or skipped;
    - a cited tracker row's state is not `built` or `merged`;
    - T1's AC-11 table is not in the ledger.

    Tests: `lint::tests::spec_146_ac_18_the_ledger_has_every_row_and_evidence_of_its_kind`, `lint::tests::spec_146_ac_18_a_missing_or_ignored_test_or_an_unbuilt_tracker_row_fails`. The check runs on CI's fast path for every ledger edit.
19. **AC-19 (the rehearsal):**
    - Rows 19, 33, 36, 39, 46 and 51 are closed only with a rehearsal line holding `pass`, the date, `delphi --version`, the app's version, `private: yes` and how it was given, and a non-empty `operator-said:`. (146-A9, §20, drops row 51: this no longer applies to it.)
    - Row 19's line also records a non-Council raised decision, one `app.digest_answer` item, one `app.digest_review` item, and `review: yes|no`. Row 33's line records a Choose.
    - The 138a rows need their H6 item-1 live check recorded as passed.
    - A `fail`, a `not run`, `private: no`, or a missing `operator-said:` keeps the row open.

    Tests: `lint::tests::spec_146_ac_19_a_no_fallback_row_closes_only_on_a_rehearsal_pass_with_the_operators_words`, `lint::tests::spec_146_ac_19_a_138a_row_needs_its_live_check`.
20. **AC-20 (R1 refuses an open gate):**
    - When `ui/` no longer exists, `check_parity_ledger` fails on any open row, a missing AC-11 table, or a `day-trial:` line that is absent, not `pass`, or without `operator-said:`.
    - R1's own CI therefore fails on an open gate, and the operator checks it at the terminal.

    Tests: `lint::tests::spec_146_ac_20_without_ui_an_open_row_or_a_missing_day_trial_fails`, then R1's CI.
21. **AC-21 (a halt reclasses nothing):**
    - The statuses each row may take are read from `specs/146` itself (section 5.1 and §12.2), not from a list in code.
    - A ledger with a `halt:` line keeps §12.4's rows open.
    - A line may say `terminal` or `dropped` only where the spec does.

    Test: `lint::tests::spec_146_ac_21_a_row_is_terminal_or_dropped_only_where_the_spec_says_so`.
22. **AC-22 (the pipe rule over existing commands):**
    - With standard input not a terminal, each act of §12.5 item 6 is refused with one line, and nothing is sent.
    - A lower `/budget`, `/permissions revoke`, a `/ratify` reject, `/solo on`, a `/decisions` revert and every reading form are sent.
    - At a terminal or a pty, all are sent as before.

    Tests: `chat::tests::spec_146_ac_22_from_a_pipe_each_widening_act_is_refused_and_nothing_is_sent` (a table, bare `/solo` included), `chat_line.rs::spec_146_ac_22_a_piped_permissions_set_is_refused_and_the_mode_is_unchanged`.

**Verification.** AC-14 to AC-17 and AC-22 are verified by the tests named, run by CI's Linux integration job (`chat_line.rs` is a pty test) and the workspace tests. AC-18 to AC-21 are verified by `delphi lint`'s unit tests in the workspace run, and by the lint itself on every pull request, fast path included. AC-19 and AC-20 also take the operator's check at R1.

**Authority (146-A1).** No widening.
- A1-C3's new commands call console-scope methods the console calls today, from the operator's terminal holding the seat, or the library calls `delphi kb attest` makes at a terminal.
- It adds narrowings, all of the OD-4 kind. From a pipe, every seat-only act that widens is refused (§12.5 item 6), and the same moves are refused inside an agent seat (§12.5 item 7).
- **These are hardening, not a boundary:**
  - the pipe check passes for any process whose standard input is a terminal, a pseudo-terminal included;
  - the agent-seat check is a confirmation that a command can unset;
  - a script can reach the daemon's console scope with a console token directly.
- No new process-start site, daemon method, app method or grant, and no change to `.github/`.
- The `operator-said:` field is the operator's words, verbatim, and an agent never writes one. Like `--operator-said`, it is a record of attribution and not proof of it: the lint checks that it is present, not who wrote it.
- The gate changes (§12.3) only add conditions to R1.

### 12.9 Decisions for the operator

**Decided** by the operator on 2026-12-05, all seven as recommended: "1020 decisions as recommended". OQ-7 put one red-team read before approval, and that read's findings are folded in (§12.11).

- **OQ-1, decided:** chat `/settings` and `/pace` apply 138b C1's narrowing only from a pipe (and, as a confirmation, inside an agent seat). At a terminal they send the console's full set (§12.5 items 3, 6, 7).
- **OQ-2, decided:** `/validate` is in A1-C3. Row 28's terminal fallback is chat `/validate` (§12.2, §12.5 item 5).
- **OQ-3, decided:** chat `/attest` is built in A1-C3. Row 27 is `terminal` through both `delphi kb attest` and chat `/attest` (§12.5 item 4).
- **OQ-4, decided:** the evidence is kept in the parity ledger and checked. After the red-team read, the checks are in `delphi lint` rather than a cargo test (§12.3 item 5).
- **OQ-5, decided:** for the 22 rows covered on main (`app (main)`, `terminal` and chat as it exists, row 27 included), a recorded check is enough evidence where no test exists. Rows closed by a slice (138a, 138b, 146) need a named test (§12.3 item 1).
- **OQ-6, decided:** 138b is corrected by an erratum, sent as its own pull request on 138b after this amendment (§12.7, now five items).
- **OQ-7, decided:** one red-team read of this amendment before the operator's approval. **Red-team read requested 2026-12-05; approval follows.** The read is done (§12.11). The operator then approved the amendment: "approve 1020, merge 1020 and 1021" (2026-12-05).

The questions as they were put:

| OQ | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OQ-1 | Should chat `/settings` and `/pace` apply 138b C1's narrowing rules everywhere, or only where OD-4 applies (a pipe), with the console's full set at a terminal? | **Only from a pipe.** At a terminal, the console's full set. Off-list settings (`role_tier`, `pace` away from `frugal`, off-list proposals) have no app path by design and no CLI command (138b §6 P9). Narrowing chat too would leave them with no place after R1, which is the parity leak the Council's architect seat found. From a pipe, the narrowing matches OD-4. | proposed: yes; **decided as recommended, 2026-12-05** | A1-C3 |
| OQ-2 | Add `/validate` to A1-C3 (about 1 h)? Without it, row 28 has no terminal fallback (§12.1 item 4), and 138b C3 becomes a no-fallback slice that needs a rehearsal pass. | **Add it.** The console's twin calls exist; it keeps row 28 closable by a terminal command if 138b halts at the checkpoint. | proposed: yes; **decided as recommended, 2026-12-05** | A1-C3, row 28 |
| OQ-3 | `delphi kb attest` already covers row 27 at a terminal. Build chat `/attest` anyway, as 138b §2.6 and OD-6 say? | **Build it** (under 1 h): 138b, as approved, names it, and it keeps the key-fact check in the one terminal interface. If the operator prefers, drop it: row 27 still closes by `delphi kb attest` with a recorded check. | proposed: yes; **decided as recommended, 2026-12-05** | A1-C3 |
| OQ-4 | Keep the evidence in a ledger file with form tests (§12.3 item 4, AC-18 to AC-21), or only as a table in R1's pull request (section 2.1 item 3)? | **The ledger with tests.** Rows are closed over weeks by different sessions; a file that CI checks keeps "merged" from passing for "closed", the Council's "premature R1" risk. | proposed: yes; **decided as recommended, 2026-12-05** | T1, R1 |
| OQ-5 | For the 22 rows covered on main (`app (main)`, `terminal` and chat as it exists, row 27 included), is a recorded check (date, version, command, outcome) enough evidence where no test exists, or must each have an automated test? | **A recorded check is enough for those rows**; a slice's rows (138a, 138b, 146) need a named test. Writing a test for each old row is about 6-10 h more and protects little that the day trial does not. | proposed: yes; **decided as recommended, 2026-12-05** | T1 |
| OQ-6 | Correct 138b §2.6 items 1 and 3 and §6 P9 (the `/attest` and `delphi validation` errors, §12.7) by a one-line erratum pull request on 138b? | **Yes, after this amendment is decided.** The errors misdirect a builder but change no 138b slice. | proposed: yes; **decided as recommended, 2026-12-05** | none |
| OQ-7 | Review before approval: a single red-team read of this amendment, or the operator's approval directly, as for 146 itself? | **One red-team read (about 1 h).** It changes the retirement's gate and adds pipe rules. The 138b reads did not see this text. | proposed: yes; **decided as recommended, 2026-12-05** | approval |

### 12.10 What is not verified

1. The facts of §12.1 were read from the code on main at 8913ed0c, not run. `delphi kb attest`'s list output was read from `kb_extract::attest_cmd`, not printed.
2. Row 49's terminal path (C-B3), and how chat reads the budget for the pipe rule (C-B4).
3. The hours. The three commands follow 138b §2.6's 3-5 h; the pipe rule and the lint check are estimates, not measured.
4. That about 34 rows' evidence can be written in 2-4 h (OQ-5, decided: recorded checks for the 22 rows covered on main).
5. That the lint can find a named test in `app/test` and `ui/test` (TypeScript test titles) as reliably as a Rust function name. T1 writes the matcher and states its limits.
6. **The ledger's folder.** 146's front matter names `source_mission: 2026-11-22-app-control-plane`, and no such folder exists on main. The ledger goes in `missions/2026-12-03-app-control-plane-138a/`, the mission folder that holds 138a's and 138b's Council records. The front matter is not changed here.

### 12.11 Review

**Red-team read of fecf9d58, 2026-12-05.** A single red-team seat read §12. Verdict: no P0, "approve with these P1 edits". All findings below were folded in.

- **P1:**
  1. Ledger edits take the fast path, so a cargo test would never run on them: the checks moved into `delphi lint` (§12.3 item 5, AC-18 to AC-21), with no `.github/` change.
  2. An `operator-said:` field is required on every rehearsal `pass` and on `day-trial:`; agents never write it (§12.3 items 2, 4, 6; AC-19, AC-20).
  3. AC-18 checks that each named test exists and is not ignored, and that each cited tracker row is `built` or `merged`.
  4. One pipe rule covers every seat-only act that widens, marked as a change to existing chat behaviour; A1-C3's hours rose from 4-6 to 6-8 (§12.5 item 6, AC-22).
  5. The agent-seat check (with `DELPHI_SEAT`) covers the `/validate` acts and the refused settings and pace moves, called a confirmation (§12.5 item 7).
  6. Row 19's rehearsal answers one `app.digest_answer` item and one `app.digest_review` item, and records `review` (§12.3 item 2).
- **P2:**
  - Slice rows' evidence is the slice's own test.
  - The 138a rows need H6 item 1's live checks.
  - Row 33 needs a Choose, so six of six rows need `private`.
  - The halt list for rows 34, 35 and 37 is fixed, and the 138b error is listed for the erratum.
  - T1's AC-11 table goes in the ledger.
  - AC-21 reads the allowed statuses from the spec.
  - The Authority text names the pty case.
  - `/settings` proposals go through `chat::flat`.
  - A bare `/solo` from a pipe is refused and tested.
  - The decisions pane's other acts are row 66: `decision.confirm` is covered, and the other three are dropped by name.
- **P3:**
  - §2.1 item 5 now follows §12.3's wording.
  - Row 36's `delphi sessions --export` option is marked and weighed: not taken, with the reason given.
  - The `/solo` change is marked.
  - `settings_narrow::allowed` is added to the erratum list.
  - The `/attest` pipe refusal is noted to add little.
  - C-B1 and C-B2 are answered.
  - The ledger's folder is checked against `source_mission`.

Nothing from the read was left out.

**Review trail:**
1. The draft at 67ae9a75.
2. The operator's decisions, "1020 decisions as recommended", folded in at fecf9d58.
3. The red-team read of fecf9d58, folded in at ad1cff4e.
4. The operator's approval, 2026-12-05: "approve 1020, merge 1020 and 1021".

## 13. Amendment 146-A2 (operator, 2026-12-07): rows 7 and 11 are kept at a terminal

**Status: approved.** `approved_by: operator (2026-12-07)  # on the operator's words, "merge 1083, approve and merge 1081 and 1082"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-07 by the orchestrator session that holds the operator's turn, after the operator decided not to build 138b's slice P5 (a build request and quarantine in the app). The operator's words were "skip p5 — not interested in those features". As in §12, sections 1 to 11 are not edited: where they differ, this section's text governs once approved.

### 13.1 The correction

The two parity rows P5 would have closed are reclassed from `gap` to `terminal`, with the command named (§4 status words; OD-7: a `terminal` row counts as covered):

1. **Row 7** (`/build [--optimistic]`): `terminal`, chat `/build [--optimistic]` (on main, `Input::Build`). There is no build request from the app.
2. **Row 11** (`/quarantine`, `/unquarantine`): `terminal`, chat `/quarantine` and `/unquarantine`. There is no quarantine in the app. Unquarantine was already terminal-only.

### 13.2 Evidence (§12.3)

A `terminal` row closes with a named test or a recorded check. Rows 7 and 11 in §12.3's ledger need a named test of chat `/build` and chat `/quarantine`. Today the ledger says "on main; no test named yet". T1 (widened) names or adds those tests; nothing else changes.

### 13.3 What it changes

- 138b P5 (4-6 h) is not built, and 146's gap list loses rows 7 and 11.
- R1's gate is unchanged apart from those two rows now counting as covered once their tests are named.
- No slice is added, and no gate path changes.

## 14. Amendment 146-A3 (operator, 2026-12-11): the C group's rows are kept at a terminal; P4b and P6 go ahead

**Status: approved.** `approved_by: operator (2026-12-11)  # "146-A3 is approved, but run the red team review to ensure there are no p0s"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). The cross-family red-team read the operator asked for is recorded in §14.6. Drafted on 2026-12-11 by the orchestrator session that holds the operator's turn. The operator asked for a plan to finish the parity work, so that the app becomes the main point of control and the console can go. The session proposed this split, and the operator's words were "yes go", in answer to "Should I take the lean path: draft the 146-A3 amendment and start T1 now, with P4b and P6 to follow once the app session's bundle B merges?". As in §12 and §13, sections 1 to 11 are not edited: where they differ, this section's text governs once approved.

### 14.1 Why

138b §4 puts a checkpoint before P4b. §12.4 says what follows if the operator halts there: the rows the remaining slices would close stay open, and R1 stays blocked unless an amendment to this spec reclasses each one as `terminal` with a named command, or as `dropped`. §12.4 item 2 already lists the command for each row.

This amendment is the operator's answer at the checkpoint. The answer is not a whole halt, and not a whole go:

1. **Go for P4b and P6.** P4b covers saving, dropping and citing (rows 49 and 52). P6 covers recovery after a restart and timers (rows 8 and 9). The app becomes the main interface, and it needs these. Neither row 49 nor any other has a verified terminal fallback (§12.4 item 2).
2. **No build of C1, C2 or C3.** Their rows are settings, lessons and review queues: curation, which already works in `delphi chat` and at the terminal. The operator decided the same way for P5 (§13).

### 14.2 The correction

The seven rows C1, C2 and C3 would have closed are reclassed from `138b` to `terminal`, with the command named (§4 status words; OD-7: a `terminal` row counts as covered).

| Row | What | `terminal` command | What the app keeps |
| --: | :-- | :-- | :-- |
| 10 | `/solo` | chat `/solo` (on main, decided by `settings_narrow::allowed` since A1-C3) | nothing new |
| 41 | `/settings`: change one, or accept a proposed one | chat `/settings` (A1-C3) | the read-only Settings view (row 40, app (main)) |
| 43 | `/pace sprint|frugal` | chat `/pace` (A1-C3) | nothing new |
| 22 | `/decisions`: an optimistic build's provisional decisions | `delphi decisions`; chat `/decisions` | the needs-you list names them, read-only (138b P1, row 19) |
| 28 | `/validate`: held-back research | chat `/validate` (A1-C3) | the app reads `validation.pending` (jobs grant) |
| 29 | `/retro`: proposed rules, accept or reject | `delphi retro accept` and `reject` (a terminal and a typed yes; `accept` needs the daemon stopped) | proposed rules are listed in needs-you (138b P1, AC-5) |
| 30 | `/teach`: a lesson as typed | `delphi teach` (a terminal and a typed yes) | nothing new |

Rows 8, 9, 49 and 52 stay as 138b P6 and P4b close them. They are not reclassed.

### 14.3 Evidence (§12.3)

A `terminal` row closes with a named test or a recorded check, on its ledger line. **Reclassing a row does not close it.** Under §12.3 items 1 and 7, a row whose evidence is missing, fails or was not run stays open, and R1 does not start while it is open. The evidence for each row shows the act succeeding, not only a refusal, and covers each outcome the row names (from §14.6's read):

- **Row 10:** chat `/solo` on, and `/solo off` at a terminal. From a pipe, `/solo off` and a bare `/solo` are refused by A1-C3's pipe rule, and the evidence also shows that refusal.
- **Row 43:** chat `/pace` moving to `sprint` and to `frugal`, read back from `settings.get`.
- **Row 41:** chat `/settings set` and `reset` on a role tier, read back, and a real proposal accepted (the change applied) and dismissed (the setting unchanged).
- **Row 28:** chat `/validate` `list`, `pass`, `ratify` and `discard` on held entries, with a number from another project's list refused. The console's "promote" is `pass` (`ui/src/commands.json`), not a separate act.
- **Row 22:** `delphi decisions ratify` and `reject` on real provisional decisions, each on its own fixture, with the outcome recorded and an unratified decision still blocking the merge. The parse test of chat `/decisions` is not evidence of either act.
- **Row 29:** `delphi retro accept` refused while the daemon runs, with nothing applied. After a clean stop it is accepted with a typed yes, and the rule is still there after a restart. `reject` is exercised separately and applies nothing.
- **Row 30:** the shipped `delphi teach` command at a terminal with its typed yes, the lesson persisting with its provenance (`learn_teach_tests.rs` exercises the writer; the CLI test covers the refusal).


- **Rows 10, 41, 43 and 28** have A1-C3's named tests in `crates/delphi/tests/chat_line.rs` and `chat.rs`, such as `spec_146_ac_15_a_piped_pace_sprint_is_refused_and_nothing_changes` and `spec_146_ac_17_a_held_entry_is_ratified_by_its_number_and_is_noted_not_validated`. T1's ledger names one for each row.
- **Row 30** has `teach_and_unteach_refuse_stdin_that_is_not_a_terminal_and_write_nothing` (`crates/delphi/tests/cli.rs`) and `learn_teach_tests.rs`'s `ac1_teach_writes_the_lesson_with_its_goal_and_provenance_and_the_next_pack_carries_it`.
- **Rows 22 and 29** have no named test of the act on main today, only a parse test of chat `/decisions`. Each needs a named test or a recorded check before its ledger line closes: `delphi decisions ratify` or `reject` on a scratch home with a provisional decision, and `delphi retro accept` or `reject` on a proposed rule. T1, or any later pull request, adds it to the ledger.

### 14.4 What it changes

- **138b C1, C2 and C3 (17-23 h) are not built for this retirement.** 138b's text is not edited here (one spec per pull request), and any of them may still be built later under 138b. If one is, it adds app coverage to its rows and changes no gate.
- **§12.3's list of what R1 waits on loses C1, C2 and C3** (and P5, per §13), and nothing else. Every other dependency stays: 138b H1-H3, P1-P4a, P4b, P6, P7 and H6; 146 C2, O1, T1 and A1-C3; the ledger and its lint; the evidence of §12.3 items 1 to 6, this section's rows included; and the one-day trial. Evidence that T1 does not carry may come in any later pull request, but before R1 starts.
- **Row 19 is unchanged.** Raised decisions and digest items stay answerable in the app (138b P1, P2), including `app.digest_review`. What stays at a terminal is only these seven rows' acts: settings changes and proposals, solo and pace, provisional decisions, held research, the retro queue and typed lessons.
- **The ledger needs no `halt:` line** (§12.4): this is not a halt. The ledger's lines for these seven rows cite this section.
- **The app, as the main interface,** drives work, answers every card and raised decision, and shows what is owed. Changing settings, ratifying lessons and working the review queues stay at a terminal, as do the rows §5.1 and §13 already keep there.
- No slice is added, and no gate path changes.

### 14.5 Decisions for the operator

| # | Question | Recommendation |
| :-- | :-- | :-- |
| OQ-1 | Reclass rows 10, 22, 28, 29, 30, 41 and 43 to `terminal` as in §14.2? | **Yes.** Each has a command on main. Curation is rare, and building it in the app costs 17-23 h plus three red-team reads. |
| OQ-2 | Build P4b and P6 rather than reclass rows 8, 9, 49 and 52? | **Yes.** Row 49 has no verified fallback. Restart recovery and save, drop and cite are what a primary interface cannot do without. |
| OQ-3 | Should row 29's `delphi retro accept`, which needs the daemon stopped, count as a fallback? | **Yes, with the limit noted on its ledger line.** Accepting a rule is rare and deliberate. |

### 14.6 Review

The operator approved this amendment on the condition that a red-team read found no P0. **One cross-family read** (the OpenAI family, `gpt-6.2-sol` through the copilot carrier, seated as strategist, read-only with no tools; ask `t_0002`, 2026-12-11) read a packet of §14, §12.3, §12.4, the affected §5.1 rows and A1-C3's tracker notes. A first read (`t_0001`) was shown a packet missing §14 by mistake, and it said so; only `t_0002` counts.

- **P0: none.** The read named one possible P0: row 28's "promote", if it were a separate act with no surviving path. It is not: it is `pass` (§14.3).
- **P1, folded in above:**
  - Reclassing a row is not closing it.
  - Each row's evidence shows the act succeeding and covers each of its outcomes (§14.3).
  - §14.4 is an explicit change to the dependency list.
  - Evidence is due before R1.
- **P2, folded in above:** row 19's app path is kept distinct from the seven terminal rows (§14.4).
- **Not verified:** the read worked from the packet alone and did not check main, so it verifies no command. The ledger's evidence does that.

## 15. Amendment 146-A4 (operator, 2026-12-11): row 9 (timers) is kept at a terminal

**Status: approved.** `approved_by: operator (2026-12-11)  # "yes i approve 146-A4 and please do run red team passes"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-11 by the orchestrator session that holds the operator's turn, on the operator's decision while 138b P6 was in review. The words were "drop timers entirely for now — we can revisit later but for now let's just not worry about them". It came after the session explained P6's timer fence: a timer set from the app is dropped when the app itself reconnects. As in §12 to §14, sections 1 to 11 are not edited: where they differ, this section's text governs once approved.

### 15.1 The correction

1. **Row 9** (`/timer` set, list, cancel) is reclassed from `gap` (owed by 138b P6) to `terminal`, with the commands named (OD-7: a `terminal` row counts as covered):
   - chat `/timer [@role] <span> <note>`, `/timer list` and `/timer cancel <id>` (on main, `Input::Timer`, through `timers_cmd`);
   - `delphi timers [list | set | cancel]`.
2. **The app has no timers.** It sets, lists and cancels none, and its key holds no timer method. 138b P6 is narrowed to the restart banner for tasks (row 8). That is a separate erratum to 138b (one spec per pull request).
3. **Row 8 is unchanged:** P6's restart banner, Resume and Leave paused, closes it.

### 15.2 Evidence (§12.3)

Row 9 closes with a named test or a recorded check on its ledger line. The test shows the act succeeding, as §14.3 asks: a timer set with chat `/timer`, listed, and cancelled, with `delphi timers list` agreeing. On main today the ledger cites `timers_cmd::tests::setting_a_timer_sends_the_role_the_time_and_the_whole_note` and `chat_words_become_timers_arguments`, which build the arguments, plus a parse test of `/timer`. None of them is evidence of the act. T1's ledger, or a later pull request, adds the test or the check before R1.

### 15.3 What it changes

- §12.3's list of what R1 waits on is unchanged: P6 is still a dependency, for row 8.
- The timer fence of 138b §2.2 P6 item 3 (the seat generation, and holding a timer after a restart) is not built. Timers set at a terminal keep the daemon's existing behaviour.
- **Revisiting it later** is a new amendment: timers in the app, with a decided rule for what a timer does when the seat changes hands, the app's own reconnect included. Nothing here forecloses it.
- No slice is added, and no gate path changes.

### 15.4 Review

The operator approved it and asked for red-team passes. It is read in the same cross-family pass as 138b P6, the narrowed slice, and the result is recorded here.

## 16. Amendment 146-A5 (operator, 2026-12-12): row 12 met in place; rows 40 and 53 owned by 138b

**Status: approved.** `approved_by: operator (2026-12-12)  # "1139 and 1140 are approved, merge them. 1137 has conflicts — get it ready and i'll merge it"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-12 by the orchestrator session that holds the operator's turn, from the operator's decisions on the three app rows that T1-app (#1136) found short. The operator's words were "2. follow your recommendation, 3. in the app please, following the prototype layout". As in §12 to §15, sections 1 to 11 are not edited: where they differ, this section's text governs.

### 16.1 The corrections

1. **Row 12** (`/more`): app (main), met in place.
   - Its app column ("the app shows a whole reply on its own page", 111 §5 item 3) is met by the app's view: a long reply shows its start, and `Show all` draws the whole reply in place, inert.
   - **An explicit exception:** for this gate, a separate reply page is not required. This replaces the "own page" of 111 §5 item 3 for 146's checklist only (the operator's decision, "follow your recommendation", 2026-12-12). Spec 111 itself is not edited.
   - The row's test must show the entire reply drawn inert after `Show all`, not only its start. The ledger's evidence is checked for that before the row closes. This row is not evidence for 138b's AC-24.
   - Evidence, on main since #1136: `app/test/parity_146_rows.test.tsx::spec 146 row 12 mounted: a long reply in Chat shows its start, and Show all draws the whole reply in place, inert`.
2. **Row 40** (`/settings`, see each role's settings) is reclassed from `app` to `138b`.
   - It is owed by 138b P8 (138b-A7 §18.2): `app.settings_get` and a read-only Settings in spec 151's prototype layout.
   - Changing a setting stays where §14 put it (rows 10, 41 and 43).
3. **Row 53** (`/research`, research expand) is reclassed from `app` to `138b`.
   - It is owed by 138b P9 (138b-A7 §18.2): a new question from the Research front page, and `app.research_cancel`.
   - `app.research_ask` and `app.research_continue` stay as they are.

### 16.2 Evidence (§12.3)

- Row 12 closes on its ledger line with the test named in §16.1 item 1.
- Rows 40 and 53 close as 138b rows: P8 and P9 merged, a test that exercises each row's act, and their tracker rows.

### 16.3 What it changes

- §12.3's list of what R1 waits on gains 138b P8 and P9.
- No gate path changes in this text. P8 and P9 each change `app_grants.toml` and merge at a terminal.
- The ledger's rows 12, 40 and 53 are updated when this is approved, in the same pull request as the approval.

### 16.4 Review

A cross-family red-team read of this text with 138b-A7 (ask `t_0012`, 2026-12-12) found no P0 in it. Its P2 on row 12 is answered in §16.1 item 1: the exception is explicit and scoped, and the test must show the whole reply. Rows 40 and 53 stay open until P8 and P9 merge with their tests.

## 17. Amendment 146-A6 (operator, 2026-12-13): five console acts the checklist missed

**Status: approved.** `approved_by: operator (2026-12-13)  # "approve and merge 1199"` (PR #1199 at `5f74c284`), recorded by the orchestrator session that holds the operator's turn (135 §20.3), after the cross-family read t_0008 (no P0, every finding answered in §17.6).
- **Source.** A coverage audit of `ui/src` against the terminal and the app, run by the investigator on 2026-12-13 at main (finding `is-every-operator-action-of-the-ink-console-ui-covered-by-th`), found five acts that §5.1 and the ledger do not list.
- **The operator's rulings,** 2026-12-13: "merge 1197 and follow your recommendation". The recommendation was to build four and drop one, as below.
- **Scope.** As in §12 to §16, sections 1 to 11 are not edited: where they differ, this section's text governs.

### 17.1 The corrections

The ledger gains rows 67 to 71 when this is approved.

1. **Row 45 is corrected.**
   - It counts `/mcp` as covered by `delphi mcp --check`, but that only reads the host's plugin state.
   - The console's `/mcp on|off` calls `mcp.set`, which edits `[mcp] enabled` in `config.toml` (`crates/delphi-engine/src/host_rpc.rs` ~166-178). Today nothing else sets it except a hand edit.
   - Row 45 keeps `delphi connectors` and `delphi mcp --check`. The switch becomes row 67.
2. **Row 67** (`/mcp on|off`): terminal, slice G1.
   - `delphi mcp --enable on|off` calls `mcp.set` through the daemon only, which keeps the console's checks: it is refused inside an agent seat, as `mcp.set` is.
   - With no daemon, or on any connection error, it changes nothing. It says how to start the daemon, or that `[mcp] enabled` can be edited by hand. It fails closed and never writes `config.toml` itself.
   - It prints the new state the daemon reports.
   - `delphi mcp --check` is unchanged.
3. **Row 68** (refresh a cached search page, the console's `r` in `ui/src/pages.ts` ~270): terminal, slice G2.
   - `delphi pages search <query> --refresh` asks `pages.refresh` for that query instead of serving the cached page. It is the same daemon method the console used, with the same authorization, outbound policy, budget and workspace scope; the flag adds no other path.
   - A refused or failed refresh leaves the cache as it was, and the output never labels a stale page as refreshed.
   - Without `--refresh`, nothing changes.
4. **Row 69** (allow every seen amber card at once, the console's `a` after a confirm, `ui/src/inbox.ts` ~108-113): dropped.
   - This matches row 66, whose bulk answers 146-A1 dropped.
   - Chat and the app answer one card at a time. Each card shows its exact action, scope and expiry, and keeps its deny and timeout behaviour (rows 18 and 19). Provisional allows stay reviewable where they were (row 22, at a terminal).
   - What is lost is the shortcut only, which made blind approval easier.
5. **Row 70** (the `answer.accepted` learning signal): `app (main)` once slice G3 merges.
   - The console sends `answer.accept` when the operator pins or exports a reply (`ui/src/app.tsx` ~190, ~317, ~334). Its handler is the only writer of `answer.accepted` (`service.rs` ~5709-5724), which `learn.rs` reads (~789).
   - The app's `app.notes_pin` and `app.export` (138b P4a, merged in #1071) append the same `answer.accepted` event, with the same fields, so that role learning keeps its signal after R1.
   - **Who and what.** The daemon appends it only after the pin or export succeeded, bound to the shown answer, on the paired app socket under the `control` key. It derives the answer's id, mission and author from the bound target, never from the request.
   - **Once per answer.** The key is (mission, answer id). A pin followed by an export, a retry, or two concurrent calls append one event in all.
   - **A failed event write** does not undo the pin or export. It is written to the error log with the answer's id.
   - **What it is not.** The event is a learning signal, as the console's was. It is not ratification, it raises no taint and no trust, and `learn.rs` weighs it exactly as before. Nothing new is granted: the app methods already hold the act.
6. **Row 71** (spec 102's first-run history notice, item 7, "in the console"): chat, slice G4.
   - The console calls `history.notice` once after a yes (`ui/src/app.tsx` ~202). After R1, `delphi chat` shows it on attach.
   - **Who can consume it.** Only an attach that passes the shared gate (154 §4.4: stdin and stdout are a terminal, not inside an agent seat or a host's shell) shows it. The notice is marked shown only after it was written to that terminal.
   - An attach that fails the gate, or a chat that ends before the write, leaves it unshown. Two concurrent attaches may both show it: a repeat is preferred to a loss.
   - The app may show it too; that is not required here.
   - This keeps spec 102 item 7 true once the console is gone. "The console" in that item reads as "the terminal console, `delphi chat`".

### 17.2 R1 also fixes chat's stale hints

`NOT_IN_CHAT` (`crates/delphi/src/chat.rs` ~298-308) sends `/pin`, `/notes`, `/follow` and `/resume-host` to `delphi chat --full-screen`, which R1 deletes. Its `/export` hint names `delphi sessions --full`, which prints and does not export. R1 rewrites each hint to name the app screen or the terminal command that does the act (rows 31, 37, 38, 44 and 48). A test parses each hint's command against the `CMDS` table (as 154 AC-D1c does) and holds each app screen name to a screen that exists. For `/pin` and `/notes`, §20.2 item 5 (146-A9) says what the hint must be.

### 17.3 Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| G1 | AC-A6-1 | `crates/delphi/src/main.rs` (`CMDS`), the `mcp` command's module, generated `docs/reference/` | 120 | 1-2 | none | none |
| G2 | AC-A6-2 | `crates/delphi/src/pages_cmd.rs`, generated `docs/reference/` | 80 | 1 | none | none |
| G3 | AC-A6-3 | `crates/delphi-engine/src/service.rs` (the P4a pin and export handlers), their tests | 150 | 2 | 138b P4a (merged) | none |
| G4 | AC-A6-4 | `crates/delphi/src/chat.rs` (attach), its tests | 80 | 1 | none | none |

They may go in one same-spec bundle. Four slices take the cross-family review (AGENTS.md). G3 is the riskiest, since it touches learning input, so it goes last. R1 waits on all four, and §12.3's list gains them.

### 17.4 Acceptance criteria

- **AC-A6-1.**
  - `delphi mcp --enable off` then `on`, with a daemon, sets `[mcp] enabled` and prints the state.
  - Without a daemon, or with a connection error, `config.toml` is byte for byte unchanged and the message names the cures.
  - A value other than `on` or `off` is refused.
  - Inside an agent seat it is refused, as `mcp.set` is.
- **AC-A6-2.**
  - With a fake page cache, `delphi pages search q --refresh` calls `pages.refresh` for `q` and not `pages.search`. Without the flag, the cached page is served.
  - A refused `pages.refresh` leaves the cache unchanged, and the output does not say "refreshed".
- **AC-A6-3.**
  - A pin through `app.notes_pin` and an export through `app.export` append exactly one `answer.accepted` event per answer in all, with the console's fields derived from the bound target.
  - Pin then export, a retry, and two concurrent pins each leave one event.
  - A failed event write leaves the pin done and an error-log entry.
  - The event changes no taint, trust or ratified state.
  - `learn.rs`'s reader counts both.
  - A refused pin (unbound, private without `private`) appends nothing.
- **AC-A6-4.**
  - On a home where the history question was answered yes and the notice was never shown, the first gated `delphi chat` attach prints the notice and marks it shown. The second prints nothing.
  - An attach failing the gate (no terminal, an agent seat marker) neither prints nor marks.
  - A write failure leaves it unmarked.
  - A home with history off prints nothing.

### 17.5 Options considered

- **Build all five.** Bulk allow would add a bulk answer path to chat or the app, which 146-A1 declined for row 66, and a wider act for one keystroke. Rejected.
- **Drop all five, with hand edits as the fallback.** It would lose the learning signal silently (row 70) and break spec 102 item 7 (row 71). Rejected.
- **Chosen: build four small terminal or event paths, and drop bulk allow.**

### 17.6 Review

A cross-family red-team read (t_0008, openai gpt-6.2-sol, 2026-12-13) found **no P0** and returned `verdict: changes`. Each finding is answered in §17.1 and §17.4:

| Finding | Answer |
| :-- | :-- |
| P1: G1's offline write bypasses the daemon's checks | Daemon only; fails closed with no daemon or a connection error; refused in an agent seat |
| P1: G3, pinning is not operator acceptance; once-key; a failed write | Appended after a bound, successful pin or export under `control`; ids from the target; key (mission, answer id); no taint, trust or ratification effect; failures logged |
| P1: G4, an attach could consume the notice unseen | Only a gated attach shows it; marked after the write; a repeat is preferred to a loss |
| P1: G2 must keep network and cache limits | The same daemon method and policy; a refusal leaves the cache and the label honest |
| P2: row 69, per-card answers must keep action, scope and expiry | Stated, with rows 18, 19 and 22 |
| P2: hints must reach a working command | The hint test parses against `CMDS`; G3's dependency on P4a is named |


## 18. Amendment 146-A7 (approved 2026-12-18, revision 11): a terminal allow is the card code

**Status: approved** by the operator on 2026-12-18: "1330 is approved", conditional on no P0, met by read 13 (§18.6).
- **Drafted** on 2026-12-18 by the orchestrator session, after the builder of spec 058 E3-S2 part 2 found that the two specs conflict.
- **Scope.** As in §12 to §17, sections 1 to 11 are not edited. Where they differ, this section's text governs once it is approved.

### 18.1 The conflict (as it stood before this amendment)

- **Spec 058 §24.14 E3-6 item 3** reads `tty_key` and `tty_line` evidence only when `delphi chat` reads the answer "from a TTY it opened itself, in raw mode, after the card was printed and past the focus guard, with no paste marker". A detected multiplexer or relay means no evidence.
- **Spec 058 §24.16 (A12-E4)** records the operator keeping the terminal "yes".
- **Detecting a paste** needs the terminal's bracketed-paste mode: `ESC[?2004h` turns it on and `ESC[?2004l` turns it off.
- **§2.2 item 1 and AC-1 of this spec** forbid `delphi chat` from writing any bracketed-paste control sequence, and the line console reads cooked lines.

So under 058 as written the terminal "yes" could not carry evidence, and once approvals go through the ledger (058 E3-S2 part 2), `delphi chat` could no longer allow a card at all. AC-3 would then fail. Amendment 058-A14 (058 §26) resolves the conflict on 058's side.

### 18.2 The correction (revisions 7 to 11: typing the card code allows)

Revisions 1 to 5 tried to prove a terminal "yes" was typed by using raw mode and bracketed paste. Five red-team reads found that a terminal can't prove either of two things: that it frames every paste, and that leftover pasted input can't reach the shell after `delphi chat` exits. On 2026-12-18 the operator chose a different design: "short code works. 4 characters, letters and numbers". Revision 7 also takes the operator's follow-up: "leave off the "y " and just do the code it makes more sense".

1. **§2.2 item 1 stands unchanged.** `delphi chat` stays in line mode and reads cooked lines. It never writes bracketed-paste, cursor or erase sequences. AC-1 is unchanged.
2. **A card that the terminal may allow carries a card code** of 4 characters from the 31-character alphabet `23456789ABCDEFGHJKMNPQRSTUVWXYZ`: digits and capital letters, without `0 1 I L O`, which look alike or sound alike to a screen reader.
   - The daemon draws, holds and checks the code (058 §26.3 items 3 to 5). `delphi chat` asks for it with `approval.challenge` on its own authenticated connection, after the card is printed. It is never in `render_card`'s text, the card's details or any shared event.
   - `delphi chat` writes the code only to the `/dev/tty` it opened, never to stdout or stderr when either is redirected, and never to its logs or transcript.
3. **The prompt line names the code.**
   - Amber and other non-Red cards: `allow? type 4KQ7 to allow  (a 4KQ7 = similar, s 4KQ7 = this session, d = details, Enter = deny, \ sends a line as chat)`.
   - Red cards: `allow? type 4KQ7 to allow  (d = details, Enter = deny, \ sends a line as chat)`.
   - The code is also printed spaced out, on its own line, for a screen reader: `code: 4 K Q 7`.
4. **What counts as an answer while a card's prompt is waiting.** `delphi chat` sorts each line it reads, in this order, before anything is sent anywhere, and before the guard and pre-card rules of item 6. "Code-shaped" means exactly 4 characters of the alphabet once spaces are removed, matched without regard to case, so `4kq7` and `4 K Q 7` are the same.
   0. **A line that contains the live code** anywhere (ignoring case and spaces) and isn't form 2 or 3 is dropped: never sent as chat, stored or logged, escaped or not, and no strike. `delphi chat` prints `that line holds the card's code: type the code alone to allow`, and the prompt again. `4KQ7.` and `ok 4KQ7` are this form.
   1. **A line starting with `\`** is ordinary chat with the `\` removed. It is the escape for sending a short word such as `NEXT` while a card waits.
   2. **A code-shaped line** is a code attempt for allowing once. `A BCD` is this form, not a scoped one.
   3. **`a`, `s`, `/a` or `/s`, a space, then a code-shaped rest** is a code attempt for "similar" or "this session". A Red card, or a card where the scope isn't allowed (058 §26.3 item 4), refuses it with no strike and no comparison.
   4. **`n`, `no`, an empty line, `d`, `/n`, `/d`** deny or show details, with no code.
   5. **`y`, `yes` or `/y`, alone or followed by anything,** isn't an answer and spends no strike. `delphi chat` prints `type the card's code to allow it`, and the prompt again. The line is dropped, never sent as chat, since it may hold the code.
   6. **Any other line** is ordinary chat, but it is **held**, not sent, while the card's code is live. `delphi chat` prints `(held until this card is answered)` and the prompt again. Held lines are sent in order only after the daemon confirms the challenge is over for good: the card is resolved, expires or is answered in the app, its strikes are spent, or the daemon acknowledges `approval.challenge_withdraw` (058 §26.3 item 4). If `delphi chat` fails locally (a failed flush) or loses the connection without that confirmation, it discards the held lines and says so, rather than sending them. Escaped (`\`) lines are held and released by the same rule. So whether a line is sent never depends on the code while the code can still allow the card. `a moment` is this form.

   A code attempt goes only to `approval.attempt` (058 §26.3 item 4), never to the planner, the transcript or a log. A wrong one spends one strike (item 5) and prints `that code doesn't match this card (n strikes left): type the 4 characters shown`, then the prompt again. While a card waits, a short chat word that happens to be code-shaped is read as an attempt; the prompt line says so with `(\ sends a line as chat)`.
5. **Three strikes per card.** The daemon counts them across every client, reconnect and replacement of the same request, and decides a last-strike race in its own order (058 §26.3 item 4). After the third, `delphi chat` prints `too many wrong codes: approve this card in the Delphi app`, and the card can't be allowed from the terminal. Deny and details still work, and so does the app.
6. **The input boundary.** A line counts as typed against the prompt only if `delphi chat` reads it after printing the prompt and after the 300 ms focus guard. That shows when the line was read, not when typing began.
   - **Once for each new or replacement challenge,** right after writing the prompt, `delphi chat` discards all terminal input it hasn't read yet, complete lines and an unfinished line alike, with `tcflush(TCIFLUSH)`. If the flush fails, `delphi chat` sends `approval.challenge_withdraw`, the terminal can't allow that card, and the app line is printed. If `FIONREAD` reported unread bytes just before, it prints `(input typed before this card may have been discarded)`; the notice is a courtesy, and the tests check the discard, not the notice. Lines it had already read are handled as pre-card input. Input that arrives between the check and the flush may be discarded without the notice; nothing discarded is ever an answer.
   - **Pre-card input and lines inside the guard** are never answers and spend no strike. A line of forms 0, 2, 3 or 5 among them is dropped: it isn't sent, stored or logged, and `delphi chat` prints `too soon: type the code again`. Other lines are held, as form 6 says.
   - **When a card is replaced,** its old code stops working and the new card's prompt is printed through the same boundary. A line read after the new prompt is checked against the new card and, if wrong, spends a strike, since the budget is shared.
7. **Where the terminal has no evidence.**
   - **stdin isn't a terminal** (piped or redirected): `delphi chat` prints the card with no code and sends no answer at all, deny included (OD-4; 058 §26.3 item 2). The card takes its normal course.
   - **An interactive terminal without evidence** (058 §26.3 item 3: a relay or multiplexer, ssh, a redirected stdout, or a refused challenge): `delphi chat` prints the card with no code, followed by `approve in the Delphi app, or run delphi chat directly in a terminal (not inside tmux, screen or ssh)`. Deny and details still work.
8. **Unchanged:**
   - the meaning of allow, similar, session, deny and details
   - the default deny
   - the payload hash on the answer, and the refusal of a changed action
   - "Red cards always ask the operator"
   - every rule of §2.2 except item 5's prompt text and its allow forms

**What the code guarantees.** It is drawn after the card exists, so text written before then can match it only by chance: a pasted "yes", a piped or scripted line, or text an agent prepared or injected. A blind guess allows one request with a chance of at most 3 in 923,513, per request (058 §26.2). A match doesn't prove the code was displayed, when the line was typed, or who typed it. A process that can read the operator's screen and also write to its input is G-4's undetected process controlling terminal I/O (058 §24.16), accepted for ordinary E3-6 approvals only, not for E4 trust decisions, standing-policy decisions or any terminal-only gate. A detected multiplexer gives no code, because a multiplexer can expose the screen to another process, for example through `tmux capture-pane`.

**What it changes for the operator:**
- To allow a card at the terminal, type the 4-character code shown. Denying is still Enter.
- Inside tmux or screen, or over ssh, a card is allowed in the app or in `delphi chat` run directly in a terminal. `delphi chat` inside tmux still drives work.
- §1.3's promise of terminal coverage for cards holds for a direct terminal.

### 18.3 Acceptance criteria

- **AC-1 is unchanged.** `spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor` still checks that no bracketed-paste, cursor or erase sequence is written, with a card shown and answered.
- **AC-A7-1 (the code allows; nothing else does).** The test is `spec_146_a7_a_card_is_allowed_only_with_its_code`. It runs on a pseudo-terminal for stdin and stdout, with the code fixed by a test seam at `4KQ7`.
  - **These allow,** each recording `tty_card_code` evidence and the matching action: `4KQ7`, `4kq7`, ` 4 K Q 7 `, `A BCD` when the code is `ABCD`; and on an Amber card, `a 4KQ7`, `s 4kq7`, `/a 4KQ7` and `/s 4 K Q 7`.
  - **Not answers, no strike, the hint and the prompt again, nothing sent:** `y`, `yes`, `/y`, `y 4KQ7`.
  - **Wrong attempts, one strike each, the mismatch line and the prompt again:** `4KQ8`, `NEXT`, `a 4KQ8`.
  - **Ordinary chat, held until the card is answered, no strike:** `\NEXT` (then sent as `NEXT`), `a moment`.
  - **Dropped as holding the code (form 0), no strike, nothing sent or recorded:** `s 4KQ77`, `4KQ7.`.
  - **On a Red card,** `a 4KQ7` and `s 4KQ7` are refused with no strike.
- **AC-A7-2 (the input boundary).** The test is `spec_146_a7_early_input_is_never_an_answer`. In each case, no attempt or answer is sent, no strike is spent, and the code-shaped line is in no chat message, transcript or log:
  - a `4KQ7` line queued unread before the prompt is printed
  - a partial `4KQ` typed before the prompt and finished with `7` and Enter after it (the partial is discarded; the notice isn't asserted)
  - a failing `tcflush` (by the test seam): the card can't be allowed from the terminal, and held lines are sent only after the daemon acknowledges the withdrawal
  - a dropped connection with lines held: they are discarded, not sent
  - a `4KQ7` read inside the focus guard (the `too soon` line is printed)
  - a `y 4KQ7` read inside the focus guard
  - an `a 4KQ7` read inside the focus guard
  - `4KQ7.` and `ok 4KQ7`, before and after the guard (dropped with the code line, no strike)
  - `\4KQ7` after the guard (dropped; the escape doesn't send the live code)
  - a card replaced while `4KQ7` is typed: with the test seam forcing the replacement's draw to `4KQ7`, the daemon draws another code, and `4KQ7` spends a strike on the new card
- **AC-A7-3 (deny, details and strikes).** The test is `spec_146_a7_three_wrong_codes_end_terminal_allows_for_the_card`. `n`, `no`, an empty line, `/n`, `d` and `/d` work as AC-3 says today. After three wrong codes, `4KQ7` allows nothing and the app line is printed; Enter still denies. A different, later card takes its own code. The cross-client, reconnect, replacement and race cases are 058 AC-A14-2, at the daemon.
- **AC-A7-4 (the code stays private).** The test is `spec_146_a7_the_card_code_is_not_in_any_record`. On a pseudo-terminal for stdin and stdout, with stderr redirected to a file and RPC tracing on, a card gets a guarded `4KQ7`, a wrong code, `y 4KQ7`, and then its code. The code is searched for in: the daemon's event log and the ledger entry; the transcript; the stderr file; the client's and the daemon's logs; the MCP card summary; the app's card payload; and the host session's view. It appears in none of them, only on the pseudo-terminal.
- **AC-A7-5 (no evidence, no code).** The test is `spec_146_a7_no_evidence_means_no_code_and_no_allow`. In each case the card is printed without the code, and the code the daemon holds allows nothing.
  - On an interactive terminal, with the app line printed and deny still working: `TMUX` set; `STY` set; `SSH_TTY` set; a `script` parent with no variable set; stdout redirected to a file (the file doesn't contain the code).
  - stdin not a terminal: no RPC is sent at all, `n` included.
- **AC-3 carries forward** with the allow forms of item 4. The payload hash still binds the answer, and a changed action is still refused.
- **The transcript is pinned.** A golden transcript, marked synthetic and using the test seam's fixed code, covers a `yes` hint, a wrong code, a re-prompt and an allow.
- **The screen-reader walkthrough** (VoiceOver), recorded as a check in the parity ledger (§12.3), passes when the operator, without looking at the screen: hears the card's action and scope and all four characters of the code; enters the code as spoken, with spaces; hears the mismatch line after a wrong code and the strikes left; and allows the card on the next try.

### 18.4 Where the work goes (no new slice)

No new slice. The work is spec 058 E3-S2 part 2a, now *the card code*:
- the daemon's challenge and attempt paths, drawing and strikes (058 §26)
- `delphi chat` asks for the code, prints it to its TTY and reads it
- the AC-A7 tests go in `crates/delphi/tests/chat_line.rs`

No raw-mode reader is built. No gate path changes.

### 18.5 Options considered

- **The plain console never allows a card.** That drops the terminal "yes" the operator kept (058 §24.16). Rejected.
- **Keep cooked lines, with no evidence.** That contradicts 058 E3-6. Rejected.
- **Raw mode and bracketed paste** (revisions 1 to 5). Five red-team reads, two receipted (`ask_family` t_0002 and t_0003), found that a terminal can't prove framing or isolate leftover input. Rejected by the operator on 2026-12-18.
- **Spot a paste by timing.** That is a heuristic, not evidence. Rejected.
- **`y` and the code** (revision 6). The operator preferred the code alone on 2026-12-18.
- **Chosen:** the 4-character card code alone, drawn after the card exists and shown only on the operator's terminal.

### 18.6 Review

| Read | Revision | Verdict |
| :-- | :-- | :-- |
| 1 to 3 | revisions 1 to 3 (paste markers) | changes; run by the orchestrator's red-team subagent on openai gpt-6.2-sol, not receipted |
| 4 | revision 4, `377395709` | changes, P0 2 · P1 3 · P2 1; receipted, `ask_family` t_0002 (openai, gpt-6.2-sol, cross-family) |
| 5 | revision 5, `547d16cdb` | changes, P0 2 · P1 4; receipted, `ask_family` t_0003 (openai, gpt-6.2-sol, cross-family) |
| 6 | revision 6, `b7257c944`, 146 only | changes, P0 0 · P1 4 · P2 2; receipted, `ask_family` t_0004 (openai, gpt-6.2-sol, cross-family) |
| 7 | revision 6 with 058-A14 | changes, P0 1 · P1 3 · P2 1; the red-team subagent on openai gpt-6.2-sol, not receipted |
| 8 | revision 7, `30b1f4c37`, 146 only | changes, P0 1 (058-A14 not in the batch: an evidence gap, not a bypass) · P1 4 · P2 2; receipted, `ask_family` t_0005 (openai, gpt-6.2-sol, cross-family) |
| 9 | revision 7 with 058-A14 revision 2 | changes, P0 1 · P1 2 · P2 2; the red-team subagent on openai gpt-6.2-sol, not receipted |
| 12 | revision 10 with 058-A14 revision 5, `f6c5317db` | changes, P0 0 · P1 1 · P2 1; the red-team subagent on openai gpt-6.2-sol, not receipted |
| 11 | revision 9 with 058-A14 revision 4, `e1b1bf440` | changes, P0 1 · P1 2 · P2 1; the red-team subagent on openai gpt-6.2-sol, not receipted |
| 10 | revision 8, `a064b8d48`, 146 only | changes, P0 1 (058-A14's excerpt pointer wasn't on the branch: an evidence gap) · P1 3 · P2 1; receipted, `ask_family` t_0006 (openai, gpt-6.2-sol, cross-family) |

Revision 7 answered reads 6 and 7. Revision 8 answers reads 8 and 9:
- guarded and early code-shaped input is dropped, never routed as chat (P0, items 4 and 6, AC-A7-2);
- one parsing order with a `\` chat escape, narrow scoped attempts, and `A BCD` pinned (item 4);
- a defined input boundary, with the unfinished line discarded and no claim about when typing began (item 6);
- piped stdin sends no answer at all, deny included (item 7, OD-4);
- the privacy test runs on a pseudo-terminal, with stdout redirection kept as a negative case (AC-A7-4, AC-A7-5);
- the walkthrough has a pass condition, and the `y 4KQ7` hint is in the grammar;
- the attempt carries its action, and a match resolves the card in one step (058 §26.3 item 4).

Revision 9 answers read 10: a line holding the live code is never sent as chat, escaped or not (item 4, form 0); the prompt boundary is one flush of all unread input with a notice that claims nothing it can't observe (item 6); a replacement excludes every earlier code of the request (058 §26.3 item 5); the guarantee says "only by chance"; AC-A7-2 adds the scoped, malformed, escaped and replacement cases. Inventory row 66, raised by reads 8 and 10, came from `main`; `main` is merged in and it is no longer in this pull request's diff. Revision 10 answers read 11: form 0 is checked before every other rule, and `s 4KQ77` moves to the dropped cases (P0); ordinary chat is held while the code is live, so sending never reveals a match (form 6); replacements are capped (058 §26.3 item 5) and the bound restated; the flush runs once per challenge, fails closed, and the tests don't assert the notice. Revision 11 answers read 12, which found no P0: held chat is released only after the daemon confirms the challenge is over, and discarded otherwise (form 6, item 6, AC-A7-2); the cap gets its test (058 AC-A14-3). The receipted reads of revisions 9 and 10 got no answer from the daemon under a machine load near 87. Read 13, the red-team subagent on revision 11 at `3d74fd4b6`, found P0 0 · P1 0 and accepted; the operator's approval took effect then. The operator's approval ("1330 is approved", 2026-12-18) takes effect once a red-team read finds no P0.

## 19. Amendment 146-A8: a terminal allow is "y" again; the card code is deferred (approved 2026-12-19, revision 4)

**Status: approved** by the operator on 2026-12-19 with 058-A15 ("approve 058-A15"). It is paired with 058-A15 (058 §27), whose reasons (058 §27.1) and accepted risk (058 §27.2) it shares. Where §18 differs, this section governs once it is approved. §18's card code is deferred, not withdrawn (058 §27.3 item 6).

### 19.1 The change

1. **§2.2 item 1 stands unchanged.** `delphi chat` stays in line mode, reads cooked lines, and never writes bracketed-paste, cursor or erase sequences.
2. **The prompt line.**
   - Amber and other non-Red cards: `allow? y = allow  (a = similar, s = this session, d = details, Enter = deny, \ sends a line as chat)`.
   - Red cards: `allow? y = allow  (d = details, Enter = deny, \ sends a line as chat)`.
3. **What counts as an answer while a card's prompt is waiting**, sorted in this order before anything is sent:
   1. **A line starting with `\`** is ordinary chat with the `\` removed.
   2. **`y`, `yes` or `/y`** allows once, with `tty_confirm` evidence (058 §27.3 item 1).
   3. **`a`, `s`, `/a` or `/s`** allows "similar" or "this session". On a Red card, or where the daemon refuses the scope (058 §27.3 item 2), `delphi chat` prints the refusal and the prompt again.
   4. **`n`, `no`, an empty line, `d`, `/n`, `/d`** deny or show details.
   5. **Any other line** is ordinary chat, sent as today. It doesn't answer the card, and the prompt is printed again.
4. **The input boundary** is 058 §27.3 item 3: one reader serialised with the discards, prompt generations, and two discards (`delphi chat`'s own buffered input and the terminal's) at the prompt and at the end of the 300 ms focus guard, with `too soon: type y again` for an early answer.
5. **Where the terminal has no evidence** (§18.2 item 7, unchanged in effect): with stdin not a terminal, no answer is sent at all. In tmux, screen or ssh, with stdout redirected, or when the daemon refuses `tty_confirm` (058 §27.3 items 2 and 4, for example `sandbox_off` or `scope_refused`), the card is printed with `approve in the Delphi app` and the reason, and deny and details still work. Scope refusals come from the daemon; `delphi chat`'s own hints are display only.
6. **Superseded while this section governs:** §18.2 items 2 to 7 (the code, its prompt, grammar, strikes and boundary) and AC-A7-1 to AC-A7-5, the code's golden transcript and the walkthrough's code steps. They are suspended with 058 §26, not deleted.
7. **Unchanged:** the meaning of allow, similar, session, deny and details; the default deny; the payload hash on the answer and the refusal of a changed action; "Red cards always ask the operator".

### 19.2 Acceptance criteria

- **AC-A8-1 (the answers).** The test is `spec_146_a8_a_card_is_allowed_with_y`, on a pseudo-terminal for stdin and stdout. `y`, `yes` and `/y` allow once with `tty_confirm`; on an Amber card `a`, `s`, `/a` and `/s` allow their scope; on a Red card `a` and `s` are refused and the card stays pending; `\yes` is sent as chat `yes` and answers nothing; `ok` is sent as chat and answers nothing; deny and details work as AC-3 says.
- **AC-A8-2 (the input boundary).** The test is `spec_146_a8_early_input_is_never_an_answer`, with a controlled monotonic clock. Each of these allows nothing: a `y` line queued unread before the prompt; a `y` already in `delphi chat`'s own read buffer when the prompt is printed; a partial `y` typed before the prompt and finished after it; a `y` typed inside the guard and read after it; a failing `tcflush` at either discard (by the test seam); after a replacement card, a `y` read before the new prompt's second discard (it answers neither card); and a read started before the second discard whose result the test seam delivers only after it (the read itself isn't delayed). An idle terminal doesn't delay the second discard past 50 ms. A `y` typed after the guard's discard allows once.
- **AC-A8-3 (no evidence).** The test is `spec_146_a8_no_evidence_means_no_terminal_allow`. With `TMUX`, `STY` or `SSH_TTY` set, a `script` parent, or stdout redirected, `y` allows nothing and the app line is printed; with stdin not a terminal, no RPC is sent. A daemon refusal of `sandbox_off` prints its reason and the app line.
- **AC-1 and AC-3 carry forward**, with the allow forms of item 3. The golden transcript is updated for the new prompt.
- **The screen-reader walkthrough** (VoiceOver, §12.3) passes when the operator, without looking, hears the card's action and scope and the prompt, and allows with `y`.

### 19.3 Where the work goes (no new slice)

The work is 058 E3-S2 part 2a, now *the terminal yes* (058 §27.3 item 8). The tests go in `crates/delphi/tests/chat_line.rs`. No raw-mode reader is built, and no gate path changes.

### 19.4 Review

Revision 4 adds the non-blocking reader and moves the test's delay to the result's delivery. Revision 3 adds the serialised reader and the delayed-read test (item 4, AC-A8-2), answering the confirming read of revision 2. Revision 2 answers the red-team read of revision 1 together with 058-A15 (058 §27.5): the two-discard boundary and generations (item 4, AC-A8-2), daemon-side scope refusal (item 5), and the explicit suspension of §18's code text (item 6).

## 20. Amendment 146-A9: row 51 (the mission notebook) is dropped from the gate (operator, 2026-12-23)

**Status: approved** by the operator on 2026-12-23: "merge all three, approve 146-A9, those four worked, go on both". Asked for by the operator on 2026-12-23: "also i don't care about pinning. if that's all that we're waiting on to delete the ui folder i'd like to not delay."

### 20.1 Why

- Row 51 is "the notebook in the app, read and pin" (§5.4). It is one of the six rows that also need a rehearsal by the operator (§12.3 item 2).
- **The row can't pass today.** In 0.7.5 a reply can be pinned from its ⋯ menu, but no menu item, button or link opens the screen that lists the pins (`app/src/screens/Notes.tsx`). This was read in the source of `v0.7.5`. The operator pinned a reply in the running app (0.7.5) on 2026-12-23 and marked it as working.
- Closing the row would need a route to that screen, and a release that carries it, before R1 could start. The operator doesn't use the notebook and doesn't want R1 to wait for it.

### 20.2 The change

1. **Row 51** (`/pin`, `/notes`: the mission notebook) is reclassed from `gap` (138b P1 and P4a) to `dropped`.
2. **The rehearsal covers five rows:** 19, 33, 36, 39 and 46. §12.3 item 2 and AC-19 no longer apply to row 51, and 138b H6 doesn't rehearse it. Wherever this spec says "six no-fallback rows", or 138b says it of this gate (138b §1, §2.2 and H6), row 51 is no longer one of them. No 138b deliverable is dropped: P1 and P4a are merged, and rows 19, 36, 39 and 70, which rest on them, are untouched.
3. **What is lost.**
   - After R1 no Delphi screen or command shows a mission's pins as a list. They stay readable as text in the mission's `notes.md`. The app doesn't say where that file is.
   - After R1 nothing pins from a terminal, so someone working only in `delphi chat` (over SSH, or on Linux) can't pin at all. OD-1 already kept pins out of `delphi chat` (section 11); this amendment removes the check that the app replaces them in full.
4. **What stays.** Nothing is removed from the app or the daemon: "Pin to notebook", `app.notes_pin`, `app.notes_get`, `Notes.tsx` and the `notes.md` files stay as they are, with their tests. Row 70 is unchanged and still gates R1: its tests cover a pin, an export and both together (AC-A6-3).
5. **The hints R1 rewrites (§17.2).** For these two commands this item says what the hint must be; §17.2's general rule stands for the rest.
   - `/pin` names "Pin to notebook" in the app's Chat.
   - `/notes` says that the pins are in the mission's `notes.md` and gives the file's full path. With no mission, or no `notes.md` yet, it says that nothing is pinned and gives no path.
   - Neither names the notebook screen, because nothing opens it.
6. **Nothing else about the gate changes.** Every other row, its evidence, the rehearsals of the five rows, the 138a live checks and the one-day trial (§12.3 item 6) stand.
7. **Later.** `Notes.tsx` stays as a screen that nothing opens. Approved app work may add a route to it, after a live check of the screen against the daemon of that day. It isn't a condition of R1.

### 20.3 The edits that go with approval

One commit records the approval and makes these edits, so the spec, the ledger and the check never disagree on `main`:

- **This section and the line about 146-A9 at the top of this spec:** approved, with the operator's words.
- **§5.1 and §5.4, row 51, and AC-19:** a short note that 146-A9 drops the row. §5.1's status cell isn't edited: the lint takes the later amendment's word over it, as it does for rows 7, 9 and 69.
- **§17.2:** a note that §20.2 item 5 governs `/pin` and `/notes`.
- **§12.3 item 2:** the list that `delphi lint` reads becomes `(19, 33, 36, 39, 46)`. The words before it stay as they are, because the lint finds the list by them. A note after the sentence says that row 51 was the sixth until this amendment.
- **The ledger's row 51:** `closed`, kind `dropped`, closed by `146-A9`, with no rehearsal line. The ledger's own rule for `rehearsal` names the five rows.
- **The lint's test** `spec_146_the_rows_and_their_statuses_are_read_from_the_spec_and_the_ledger_passes`: row 51 is `dropped`, and the rehearsal list is the five rows. The test gains the comparison of AC-A9-2. The lint's own code doesn't change: it already refuses a ledger kind that the spec doesn't give the row.

### 20.4 Acceptance criteria

- **AC-A9-1 (the gate reads it).** The test named in §20.3 finds row 51 `dropped` and the rehearsal list exactly 19, 33, 36, 39 and 46, and `delphi lint` has no failure on the ledger.
- **AC-A9-2 (nothing else loosened).** The same test reads the spec with this section and without it. The allowed kinds of rows 1 to 50 and 52 to 71, the live-check rows and the halt rows are equal in both. In the ledger's diff, only row 51's line and the rule for `rehearsal` change. The existing tests that a rehearsal row can't close without its pass, and that R1 fails without a passed day trial, stay unchanged and pass.
- **AC-A9-3 (the hints, in R1).** §17.2's hint test checks both commands: `/pin` names "Pin to notebook"; `/notes` prints the full path of an existing `notes.md`; with no mission, and with no file, it says that nothing is pinned and prints no path; neither names `--full-screen` or the notebook screen.

### 20.5 Options considered

- **Add a route to the screen, release it and rehearse it.** It keeps the feature whole, but R1 waits for work on something the operator doesn't use. Not chosen.
- **Drop only the reading half and still rehearse pinning.** The row would keep a rehearsal whose result the operator has no use for. Row 70 already covers what a pin records. Not chosen.
- **Remove pinning altogether.** It would delete working code and tests, and the learning signal that a pin records (row 70), for no gain to R1. Not chosen.
- **Chosen: drop the row and leave the feature as it is.**

### 20.6 Review

A red-team seat of another family (`gemini`, ask t_0001) read the draft at `5517fab91` on 2026-12-23. It found no P0, four P1 and one P2, and its verdict was "changes". It saw only this section and the top of the spec.

- **P1, the lint might not read the change, or might let any row be dropped:** not so. The lint reads a later amendment's "reclassed" line and refuses a ledger kind that the spec doesn't give. The approval edits were tried on a local copy: the ledger check passed, and failed when row 51 stayed on the rehearsal list.
- **P1, texts left contradicting each other:** §20.2 items 2 and 5, and the wider edit list in §20.3.
- **P1, losses not admitted:** §20.2 item 3 (pinning from a terminal) and item 5 (no mission, no file).
- **P1, criteria that could pass on a wrong change:** AC-A9-1 to AC-A9-3 now name exact lists and results. The operator's own try of pinning is in §20.1.
- **P2, a screen nothing opens:** §20.2 item 7.
