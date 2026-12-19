---
id: spec-155-daemon-login-service
title: "155: The daemon starts at login when the operator turns it on, and the session brief says when it is down"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: approved   # by the operator, 2026-12-19
approved_by: operator (approved 2026-12-19, PR #1338, at 36deb6bb0, "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8")
reviewed_by: []   # no Council or Panel; cross-family red-team reads t_0005 and t_0010 (Copilot, gpt-6.2-sol)
source_type: internal_generated
confidence: medium   # every code fact below was read at main a6c80e813; nothing was run, and no login item has been tried on a real login
source_mission: 2026-12-19-host-lessons
tags: [daemon, starter, login, launchd, systemd, brief, hooks, doctor]
amends: "specs/137 §4.2 and AC-11: the rule that nothing is written to ~/Library/LaunchAgents is scoped to the per-start job; one login item, written only by an explicit operator command, is allowed beside it. This changes an approved spec; the operator approved it on 2026-12-19 (OD-1): \"approve 155's amendment to spec 137 (OD-1)\"."
---

# Spec 155: The daemon starts at login when the operator turns it on

> **Status: approved** by the operator on 2026-12-19 (PR #1338, at 36deb6bb0), in their words: "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8". It amends spec 137 §4.2 and AC-11 (approved 2026-12-01), which the operator approved as a spec change in its own right on 2026-12-19 (OD-1): "approve 155's amendment to spec 137 (OD-1)". It applies to every Delphi install on macOS and Linux.

## 1. Scope and problem

Scope: an opt-in login item that runs the existing starter, and one line in the session brief when no daemon runs. Nothing else about how a daemon starts or stops changes.


An operator reported, verbatim: "the daemon does not restart itse;f after a system reboot i started it manually".

What is true at `main` a6c80e813:

1. **No start survives a reboot.** The one starter (spec 137 §4.2; `crates/delphi-core/src/starter.rs`) picks a backend in `choose` (`starter.rs:60-77`): on macOS a launchd job whose plist is in `<home>/run/`, "never in `~/Library/LaunchAgents`" (`plist_path`, `starter.rs:84-87`; 137 AC-11); on Linux with a user systemd a `systemd-run --user --collect` unit (`starter.rs:6`, `:110-112`); otherwise `setsid`. `choose` first honours `DELPHI_DAEMON_BACKEND` from the launcher's environment (`BACKEND_VAR`, `:41`: `setsid` anywhere, `launchd` only on macOS, `systemd` only elsewhere), and only then sends a scratch home (`starter::scratch`, `:44`) to `setsid`. So a scratch home started with `DELPHI_DAEMON_BACKEND=launchd` on macOS gets a launchd job. None of these is loaded again at login, so after a reboot no daemon runs until someone starts one.
2. **The record has no login start.** `started_from` is one of `launchd`, `systemd`, `setsid`, `direct-authorized` (`crates/delphi-core/src/presence.rs:107`). No code writes a login item.
3. **A host cannot start one.** `delphi mcp` never starts a daemon (`crates/delphi-engine/src/mcp_daemon.rs:4`; spec 154 OD-2). A tool that needs one answers `daemon_not_running` with a `next` line for the operator.
4. **Three environments, not one.** The process that runs `delphi daemon start` (the launcher) chooses the backend from its own environment; the daemon then runs under the backend's environment, which 137 §4.1 clears and rebuilds. A login item's launcher has launchd's or systemd's user environment, not a terminal's. A variable the operator exports in a shell, `DELPHI_DAEMON_BACKEND` included, is therefore present at a terminal start and absent at a login start, unless the operator set it in the login session some other way (`launchctl setenv`, `environment.d`).
5. **The brief does not say the daemon is down.** `brief_with` (`crates/delphi-engine/src/host_hooks.rs:415-459`) prints the roster, the header line, the spec lines and several one-time notices, including one for background jobs that could not run (`daemon_notice::take_brief_line`, `host_hooks.rs:445`; spec 143 §2.7), but nothing about whether a daemon is running. A host learns it only when a tool call fails.
6. **A live pid is not a live daemon.** The presence file is "data a reader never trusts"; a reader confirms the daemon over its socket (`presence.rs:1-5`). Its pid check (`alive`, `presence.rs:175-179`) counts `EPERM` as alive, and a pid can be reused after a crash.

## 2. Non-goals

- No supervisor: no `KeepAlive`, no restart after a crash (OD-2).
- No agent path: no MCP tool, no hook, no `--yes` and no app button installs a login item in this spec (OD-3).
- No Windows design. Delphi's daemon code is Unix-only today (`presence.rs:9` uses `std::os::unix`).

## 3. Design

### 3.1 `delphi daemon login enable | disable | status [--workspace <name>] [--home <dir>]`

1. **One login item per workspace.** It runs the existing starter once at login: `<stable path> daemon start --workspace=<name> --origin=login`, with `--home=<dir>` when the home is not the default (item 9 says what `--origin` records). There is still one start path (137 §4.2 item 2). The argument form is the one the desktop app already uses, so a name that begins with `-` is never read as a flag (`CMDS`, `crates/delphi/src/main.rs:209`).
2. **The stable path, per install method.** The item names `~/.local/bin/delphi`, the launch path of spec 074 §10.1: for an `install.sh` install it is the binary that `delphi update` replaces in place; for a custom directory or Homebrew it is a link to that install's stable path, made only by `delphi connect` or by the operator. If `~/.local/bin/delphi` does not resolve to a regular executable, `enable` refuses and prints the cure 074 §10.1 item 3 prints. A versioned or build-tree path is never written.
3. **macOS:** a plist in `~/Library/LaunchAgents/`, labelled `<starter label>.login` (`starter::label`, `starter.rs:80-82`), mode 0600, `RunAtLoad` true, `KeepAlive` false, and `ProgramArguments` only, each argument its own string, so no shell reads it and a space in a home or workspace name needs no quoting. No environment block. `enable` loads nothing now; the item runs at the next login. `--now` also runs `daemon start` once.
4. **Linux with a user systemd:** `$XDG_CONFIG_HOME/systemd/user/delphi-<h>-login.service` (`Type=oneshot`, `WantedBy=default.target`), then `systemctl --user enable` on it. `ExecStart` quotes each argument by systemd's rules and escapes `%` as `%%` and `$` as `$$`, so specifier and variable expansion cannot change it. `status` says that user units start at the operator's first login unless lingering is on; Delphi never runs `loginctl enable-linger`.
5. **Elsewhere** (no user systemd, another Unix): `enable` writes nothing, names the cause and prints the one command line the operator can add to their own login mechanism.
6. **Refused:** for a scratch home (`starter::scratch`), inside an agent seat (as `delphi connect` refuses), and without a terminal. Under 137 §2 item 3 these confirm the operator's intent; they are not a defence against a process with the operator's reach.
7. **Lifecycle.** Each command is idempotent and reports each step it took:
   - **Ownership first.** Before any service-manager call, `enable` and `disable` read the file at the item's path and check Delphi's marker comment on its first line. Without the marker, the item is foreign: the command makes no `launchctl` or `systemctl` call at all (no load, enable, unload or disable), changes no file, and refuses, naming the path.
   - `enable` writes the file only if nothing is at its path or the file carries the marker (then it is rewritten).
   - `disable`, on a marked file, first unloads (macOS `launchctl bootout gui/<uid>/<label>`; Linux `systemctl --user disable` on the unit), then removes the file. An unload that fails because nothing was loaded is not an error; any other unload error stops the command before the file is removed, and the error is reported.
   - A partial failure (unloaded but not removed, or written but not enabled) is reported as such, with the command that finishes it; running the same command again finishes it. `status` shows a partial state as `partial: <what is left>`.
   - `disable` does not stop a running daemon; it says so and names `delphi daemon stop`.
8. **Before enabling, the command says what a login start may lack.** It does not promise what the login environment holds, because the operator may have set variables there (1 item 4).
   - A launchd login job gets a minimal `PATH` (137 P1b). Without a ratified `[daemon] path`, `enable` warns and shows `delphi doctor`'s proposal (137 §4.1 item 2).
   - Each endpoint whose credential is `env:NAME` is listed by name, with "may have no value after a login start" and a `keychain:` or `command:` reference suggested (137 §4.1 items 3 and 6).
   - If `DELPHI_DAEMON_BACKEND` is set in the shell that runs `enable`, it says that the login start does not inherit the terminal's value, and that the login environment may set its own (`launchctl setenv`, `environment.d`), which the login start would then use.
9. **The record.** `started_from` keeps its closed list: the starter still reports `launchd` or `systemd`. The origin travels as an argument of the generated item, `--origin=login`, which `daemon start` accepts with one value besides its default `terminal`; it is not an environment variable, so nothing in the login environment can supply or remove it. The starter writes it into the attempt's record. `delphi daemon status` tells the cases apart:
   - `started at login`: the running daemon's attempt carries `origin: login`;
   - `started from a terminal`: `origin: terminal`, which covers `enable --now` (it runs a plain `daemon start`) and any start by hand;
   - `login item ran; a daemon was already running`: the login run found a daemon answering, so it started nothing and recorded only that outcome, with its time. The running daemon keeps its own origin.

### 3.2 The brief says when the daemon is down

1. `session-start` reads the workspace's presence file. It sends nothing to the daemon (105 §2) and stays within the 400 ms budget.
2. It prints a line only when it detects no running daemon: no presence file, or a presence file whose pid is gone. A live pid is not taken as a live daemon (1 item 6): with one, the brief says nothing about the daemon, rather than claiming it is up. A presence file it cannot read or parse also gets no line, since it cannot tell. While a start is in progress (the starter's start lock is held, or an attempt's handoff file exists, with no presence file yet), the line says `a daemon start is in progress` instead.
3. The line is fixed words: `No running Delphi daemon was detected for this workspace: tools that need it (search_kb, ask_family, Councils, handoffs, research) will answer daemon_not_running. Tell the operator; they can run delphi daemon start at a terminal, or delphi daemon login enable to start it at each login. Do not start it yourself.` When a login item is installed, it ends instead: `the login item is installed but no running daemon was detected; the operator can look at delphi logs`.
4. The MCP tool `session_brief`, which returns the same brief, carries the same line.
5. `delphi daemon login status` and `delphi daemon status`, which may connect, confirm over the socket; when only the pid check answers, they show `unconfirmed (pid alive, no answer)`.

## 4. Authority

- Delphi gives an agent no way to install the item: no MCP tool, no hook, no `--yes`, and the command refuses inside a seat. AC-9 tests that Delphi's own mediated tools cannot create or enable it. Under 137 §2, a process with the operator's reach could still write such a file itself; Delphi neither claims nor tries to prevent that.
- The item runs the same starter, with the same cleared environment, as a start at a terminal. It widens nothing a start can do.
- The brief's line is fixed words and a yes or no from a file Delphi wrote. It carries no text another session wrote (105 A1).

## 5. Simpler alternative considered

**Document it.** Tell operators to add `delphi daemon start --workspace=<name>` to their own login items or shell profile, and add only the brief's line (3.2). It costs almost nothing and covers the brief. It is not the whole answer because a hand-written item easily names a versioned binary path that the next update removes, a shell-profile start runs only when a terminal opens, and nothing checks `[daemon] path` or `env:` credentials beforehand. The brief's line (slice S3) can ship alone and first.

## 6. Options considered and review

1. **A login item that runs the starter once (chosen).** Conventional; tested by AC-1 to AC-6 and AC-9 to AC-11 with stand-in `launchctl` and `systemctl`.
2. **Remove the constraint that the per-start job is temporary:** write the per-start plist into LaunchAgents with `KeepAlive`, so launchd both starts it at login and restarts it. Rejected for this cut: it turns every start into an install, reverses 137 AC-11 for all starts rather than one opt-in item, and adds crash restart (OD-2). Its test would be a reboot with no explicit command run.
3. **Start on demand (inversion):** let `delphi mcp` start the daemon when a host first calls a tool that needs it. Rejected: spec 154 OD-2 decided that `delphi mcp` never starts one. Its test would be a tool call with no daemon running.

**Cross-family red-team read t_0005** (Copilot carrier, `gpt-6.2-sol`, verdict `changes`, no P0), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P1: no negative test that Delphi's mediated tools cannot create or enable the item | Added AC-9: no MCP tool, hook or `--yes` path reaches it, the command refuses in a seat, and a seat's file tools cannot write either location. Stated in §4 as a check of Delphi's own paths, not a boundary against the operator's reach |
| P1: starter claims wrong (`choose` checks the backend override before scratch; launcher, helper and daemon environments differ); `env:` values not promised absent | Corrected 1 item 1; new 1 item 4 on the three environments; 3.1 item 8 now says "may have no value" and warns about an exported `DELPHI_DAEMON_BACKEND` |
| P1: test enable, then update, then login per install method, and quoting for homes and names with spaces or systemd expansion characters | 3.1 item 2 fixes the stable path per install method and refuses without one; AC-10 covers `install.sh`, custom directory and Homebrew with an update in between; 3.1 items 3 and 4 and AC-11 cover spaces, `%`, `$` and a leading `-` |
| P1: lifecycle (unload on disable, partial failure, no overwrite of an unrelated file, disable does not stop the daemon) | New 3.1 item 7; AC-4 widened and AC-12 added |
| P1: a live pid is not a live daemon | New 1 item 6; the brief prints only when sure the daemon is down and never claims it is up (3.2 item 2); `status` shows `unconfirmed` for a pid-only answer (3.2 item 5); AC-7 widened |

**Cross-family red-team re-read t_0010** (verdict: earlier P0s resolved, no new P0), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P1: check ownership before any service-manager change, the unload included; AC-4 asserts no unload of a foreign item; AC-12 covers a retry after a real unload error | Changed: 3.1 item 7 checks the marker first and makes no service-manager call on a foreign item; a real unload error stops before removal; AC-4 and AC-12 widened |
| P1: how the generated item carries `origin: login`, and how `status` tells login, `enable --now` and an already-running daemon apart; AC-6 runs the generated invocation | Changed: the item passes `--origin=login` as an argument (3.1 items 1 and 9); `status` has three named outcomes; AC-6 runs the arguments parsed from the generated files |
| P1: say "no running daemon detected"; test unreadable records and a start in progress | Changed: 3.2 items 2 and 3; an unreadable presence file gets no line, a start in progress gets its own line; AC-7 widened |
| P2: the terminal's backend export is not inherited and the login environment may set its own; align AC-5; AC-9 exercises generic mediated command and file tools | Changed: 3.1 item 8 and AC-5 reworded; AC-9 now covers the generic file-writing and command tools |

The review asked for no new guard against a process with the operator's reach, and none was added. The brief change is a simplification: it no longer reports "up".

## 7. Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | On macOS, `enable` writes one plist of mode 0600 in the LaunchAgents folder of a temporary home, holding `~/.local/bin/delphi` and `daemon start --workspace=<name>` as separate strings, with no environment block | `crates/delphi/tests/daemon_login.rs` `mac_item_has_args_only` (stand-in `launchctl`) |
| AC-2 | On Linux, `enable` writes one unit and calls `systemctl --user enable` on it | `daemon_login.rs` `linux_unit_is_enabled` (stand-in `systemctl`) |
| AC-3 | `enable` refuses a scratch home, a call inside an agent seat, a call without a terminal and a missing stable path, each naming its cause; elsewhere it refuses and prints the command line | `daemon_login.rs` `refusals_name_their_cause` |
| AC-4 | With an unmarked file at the item's path, `enable` and `disable` each refuse and make no `launchctl` or `systemctl` call at all (the stand-ins record every call; none is recorded, no unload included); `disable` on a marked item unloads, then removes it; a second `disable` succeeds with nothing to do; `disable` leaves a running daemon running and says so | `daemon_login.rs` `lifecycle_touches_only_its_own_item` |
| AC-5 | Without `[daemon] path`, with an `env:` credential, or with `DELPHI_DAEMON_BACKEND` exported, `enable` lists what a login start may lack, and for the backend says it is not inherited and the login environment may set its own | `daemon_login.rs` `enable_lists_what_a_login_start_may_lack` |
| AC-6 | The arguments parsed from the generated plist and unit, run against a stand-in backend, record `origin: login`, and `daemon status` shows `started at login`; `enable --now` shows `started from a terminal`; running the generated invocation while a daemon answers starts nothing and `status` shows the already-running outcome | `daemon_login.rs` `status_names_a_login_start_from_the_generated_item` |
| AC-7 | The brief prints the "no running daemon detected" line with no presence file and with a dead pid; prints nothing about the daemon with a live pid (even one that is not a daemon) and with an unreadable or unparsable presence file; prints the start-in-progress line while the start lock is held or a handoff file exists; never connects to a socket; `session_brief` returns the same | `host_hooks::tests::brief_says_only_when_the_daemon_is_surely_down` |
| AC-8 | 137 AC-11 still holds for per-start jobs: no start writes to LaunchAgents | the existing starter tests, unchanged |
| AC-9 | No MCP tool, hook or `--yes` reaches `daemon login`; the command refuses inside a seat; Delphi's generic mediated tools cannot do it either: a seat's file-writing tool is refused writing to `~/Library/LaunchAgents` and to `$XDG_CONFIG_HOME/systemd/user`, and its mediated command tool is refused running `delphi daemon login enable`, `launchctl` and `systemctl --user enable` | `daemon_login.rs` `no_mediated_path_installs_the_item`, `mcp_host::tests::no_tool_names_daemon_login` |
| AC-10 | For an `install.sh` install, a custom-directory install and a Homebrew install (stand-in layouts), `enable`, then a simulated update that replaces the binary behind the stable path, then the item's command run as login would run it, starts the updated binary | `daemon_login.rs` `item_survives_an_update_per_install_method` |
| AC-11 | A home and a workspace name holding spaces, `%`, `$` and a leading `-` produce a plist and a unit whose parsed arguments equal the intended ones (the unit checked with `systemd-analyze verify` where present) | `daemon_login.rs` `arguments_survive_quoting` |
| AC-12 | With a stand-in `launchctl` or `systemctl` that fails at each step, the command reports the partial state and the command that finishes it; `status` shows `partial: ...`; rerunning finishes it. An unload that fails with a real error (not "nothing loaded") leaves the file in place, and a rerun after the stand-in recovers unloads and removes it | `daemon_login.rs` `partial_failure_is_reported_and_finishable` |

## 8. Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-1 to AC-6, AC-9 to AC-12 | `crates/delphi/tests/daemon_login.rs`, with stand-in `launchctl` and `systemctl` programs on `PATH` and a temporary home; no real login item is written by a test |
| AC-7 | a unit test in `host_hooks.rs` with no presence file, one whose pid is gone, one whose pid is alive but not a daemon, an unreadable one, a held start lock and a handoff file; a socket that panics if connected to |
| AC-8 | the existing starter tests, unchanged |
| P1 (S0) | by hand, on a real macOS login and a real Linux login, including enable, `delphi update`, then log out and in; the result is written into §11 before S1 or S2 merges |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, `delphi check spec` on this file |

## 9. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this text (on approval, a one-line pointer from 137 §4.2 and AC-11 to this spec, in its own pull request); probe P1 by hand: a LaunchAgent that runs `daemon start` at a real macOS login, and a user unit at a real Linux login, each across an update, with the result written into §11 | none | 3-4 |
| S1 | the macOS item, `enable`, `disable`, `status`, the lifecycle, the refusals and the checks | AC-1, AC-3 to AC-6, AC-9 to AC-12 (macOS) | 8-10 |
| S2 | the Linux unit, its quoting, and the refusal elsewhere | AC-2, AC-10 to AC-12 (Linux) | 5-7 |
| S3 | the brief's down line and `session_brief` | AC-7 | 2-3 |
| S4 | `CMDS`, the generated reference, `docs/reference/config.md`, a doctor hint | none | 2 |

S3 does not depend on S1 or S2 and may be built first once this spec is approved. S1 and S2 wait for S0's probe.

## 10. Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | Amend 137 §4.2 and AC-11 to scope "nothing in `~/Library/LaunchAgents`" to per-start jobs, allowing one opt-in login item | yes; needs the operator's approval as a spec change | yes **Approved by the operator, 2026-12-19: "approve 155's amendment to spec 137 (OD-1)".** |
| OD-2 | Restart after a crash (`KeepAlive` on an unsuccessful exit) | no, not in this spec | yes |
| OD-3 | Let the app offer `enable` behind its own confirm button | later, under spec 120's grants | yes |

## 11. Not verified

- That a LaunchAgent running a one-shot `delphi daemon start` at login reaches the `gui/<uid>` domain and the daemon starts (S0 probe P1).
- That `launchctl bootout` of a `RunAtLoad`-only job that already ran behaves as 3.1 item 7 assumes (S0).
- 137 P16's open cases (a project in a protected folder, keychain prompts after an update, no GUI session) as they apply to a start at login.
- Linux behaviour on a real machine (137 P15 is still open).
- No person has run the Homebrew install (074 §10.1 item 5); AC-10 uses a stand-in layout.
- That reading the presence file and one signal-0 call fit the brief's 400 ms budget on every machine; not measured.
