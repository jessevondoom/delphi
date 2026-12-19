---
id: spec-155-daemon-login-service
title: "155: The daemon starts at login when the operator turns it on, and the session brief says when it is down"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: draft
reviewed_by: []   # no Council, Panel or cross-family read yet
source_type: internal_generated
confidence: medium   # every code fact below was read at main 3f1ec1fa7; nothing was run, and no login item has been tried on a real login
source_mission: 2026-12-19-host-lessons
tags: [daemon, starter, login, launchd, systemd, brief, hooks, doctor]
amends: "specs/137 §4.2 and AC-11: the rule that nothing is written to ~/Library/LaunchAgents is scoped to the per-start job; one login item, written only by an explicit operator command, is allowed beside it. This changes an approved spec and needs the operator's approval (OD-1)."
---

# Spec 155: The daemon starts at login when the operator turns it on

> **Status: draft.** Nothing here may be built before the operator approves it. It amends spec 137 §4.2 and AC-11 (approved 2026-12-01), which needs the operator's approval as a spec change in its own right (OD-1). It applies to every Delphi install on macOS and Linux.

## 1. Scope and problem

Scope: an opt-in login item that runs the existing starter, and one line in the session brief when no daemon runs. Nothing else about how a daemon starts or stops changes.


An operator reported, verbatim: "the daemon does not restart itse;f after a system reboot i started it manually".

What is true at `main` 3f1ec1fa7:

1. **No start survives a reboot.** The one starter (spec 137 §4.2; `crates/delphi-core/src/starter.rs`) picks a backend in `choose` (`starter.rs:59-77`): on macOS a launchd job whose plist is in `<home>/run/`, "never in `~/Library/LaunchAgents`" (`plist_path`, `starter.rs:84-87`; 137 AC-11); on Linux with a user systemd a `systemd-run --user --collect` unit (`starter.rs:6`, `:110-112`); otherwise `setsid`. A scratch home always uses `setsid` (`starter::scratch`, `:44`). None of these is loaded again at login, so after a reboot no daemon runs until someone starts one.
2. **The record has no login start.** `started_from` is one of `launchd`, `systemd`, `setsid`, `direct-authorized` (`crates/delphi-core/src/presence.rs:107`). No code writes a login item.
3. **A host cannot start one.** `delphi mcp` never starts a daemon (`crates/delphi-engine/src/mcp_daemon.rs:4`; spec 154 OD-2). A tool that needs one answers `daemon_not_running` with a `next` line for the operator.
4. **The brief does not say the daemon is down.** `brief_with` (`crates/delphi-engine/src/host_hooks.rs:415-459`) prints the roster, the header line, the spec lines and several one-time notices, including one for background jobs that could not run (`daemon_notice::take_brief_line`, `host_hooks.rs:445`; spec 143 §2.7), but nothing about whether a daemon is running. A host learns it only when a tool call fails.

## 2. Non-goals

- No supervisor: no `KeepAlive`, no restart after a crash (OD-2).
- No agent path: no MCP tool, no hook, no `--yes` and no app button installs a login item in this spec (OD-3).
- No Windows design. Delphi's daemon code is Unix-only today (`presence.rs:9` uses `std::os::unix`).

## 3. Design

### 3.1 `delphi daemon login enable | disable | status [--workspace <name>] [--home <dir>]`

1. **One login item per workspace.** It runs the existing starter once at login: `<stable delphi path> daemon start --workspace=<name>`, with `--home=<dir>` when the home is not the default. The stable path is the launcher path of spec 074 §10.1, so an update does not break the item. There is still one start path (137 §4.2 item 2). The argument form is the one the desktop app already uses, so a name that begins with `-` is never read as a flag (`CMDS`, `crates/delphi/src/main.rs:208`).
2. **macOS:** a plist in the user's `~/Library/LaunchAgents/`, labelled `<starter label>.login` (`starter::label`, `starter.rs:80-82`), mode 0600, `RunAtLoad` true, `KeepAlive` false, `ProgramArguments` only: no environment block and no value, so 137 §4.1 item 5 and AC-8 hold. `enable` loads nothing now; the item runs at the next login. `--now` also runs `daemon start` once.
3. **Linux with a user systemd:** `$XDG_CONFIG_HOME/systemd/user/delphi-<h>-login.service` (`Type=oneshot`, `ExecStart=<stable path> daemon start --workspace=<name>`, `WantedBy=default.target`), then `systemctl --user enable` on it. `status` says that user units start at the operator's first login unless lingering is on. Delphi never runs `loginctl enable-linger`, which needs an administrator.
4. **Elsewhere** (no user systemd, another Unix): `enable` refuses, names the cause, and prints the one command line the operator can add to their own login mechanism. It writes nothing.
5. **Refused:** for a scratch home (`starter::scratch`), inside an agent seat (the same refusal other operator-only commands use, such as `delphi connect`), and without a terminal. Under 137 §2 item 3 these confirm the operator's intent; they are not a defence against a process with the operator's reach.
6. **`disable` removes only what `enable` wrote:** the label and path are computed again, and the file must carry Delphi's marker comment on its first line.
7. **Before enabling, the command says what a login start lacks.**
   - A launchd login job gets a minimal `PATH` (137 P1b). Without a ratified `[daemon] path`, `enable` warns and shows `delphi doctor`'s proposal (137 §4.1 item 2).
   - An endpoint whose credential is `env:NAME` has no value after a login start, because no terminal passed one (137 §4.1 items 3 and 6). Each such endpoint is listed by name, with a `keychain:` or `command:` reference suggested.
8. **The record.** `started_from` keeps its closed list: the starter still reports `launchd` or `systemd`. The start attempt carries `origin: login`, and `delphi daemon status` shows "started at login".

### 3.2 The brief says when the daemon is down

1. `session-start` reads the workspace's presence file and checks that its pid is alive. It sends nothing to the daemon (105 §2) and stays within the 400 ms budget.
2. With no live daemon it adds one fixed line: `Delphi's daemon for this workspace is not running: tools that need it (search_kb, ask_family, Councils, handoffs, research) will answer daemon_not_running. Tell the operator; they can run delphi daemon start at a terminal, or delphi daemon login enable to start it at each login. Do not start it yourself.` When a login item is installed and no daemon runs, the line says so instead: `the login item is installed but no daemon is running; the operator can look at delphi logs`.
3. The MCP tool `session_brief`, which returns the same brief, carries the same line.

## 4. Authority

- Delphi gives an agent no way to install the item: no MCP tool, no hook, no `--yes`. Under 137 §2, a process with the operator's reach could still write such a file itself; Delphi neither claims nor tries to prevent that.
- The item runs the same starter, with the same cleared environment, as a start at a terminal. It widens nothing a start can do.
- The brief's line is fixed words and a yes or no from a file Delphi wrote. It carries no text another session wrote (105 A1).

## 5. Simpler alternative considered

**Document it.** Tell operators to add `delphi daemon start --workspace=<name>` to their own login items or shell profile, and add only the brief's line (3.2). It costs almost nothing and covers the brief. It is not the whole answer because a hand-written item easily names a versioned binary path that the next update removes, a shell-profile start runs only when a terminal opens, and nothing checks `[daemon] path` or `env:` credentials beforehand. The brief's line (slice S3) can ship alone and first.

## 6. Options considered

1. **A login item that runs the starter once (chosen).** Conventional; tested by AC-1 to AC-6 with stand-in `launchctl` and `systemctl`.
2. **Remove the constraint that the per-start job is temporary:** write the per-start plist into LaunchAgents with `KeepAlive`, so launchd both starts it at login and restarts it. Rejected for this cut: it turns every start into an install, reverses 137 AC-11 for all starts rather than one opt-in item, and adds crash restart (OD-2). Its test would be a reboot with no explicit command run.
3. **Start on demand (inversion):** let `delphi mcp` start the daemon when a host first calls a tool that needs it. Rejected: spec 154 OD-2 decided that `delphi mcp` never starts one. Its test would be a tool call with no daemon running.

## 7. Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | On macOS, `enable` writes one plist of mode 0600 in the LaunchAgents folder of a temporary home, holding the stable path and `daemon start --workspace=<name>`, with no environment block and no value | `crates/delphi/tests/daemon_login.rs` `mac_item_has_args_only` (stand-in `launchctl`) |
| AC-2 | On Linux, `enable` writes one unit and calls `systemctl --user enable` on it | `daemon_login.rs` `linux_unit_is_enabled` (stand-in `systemctl`) |
| AC-3 | `enable` refuses a scratch home, a call inside an agent seat and a call without a terminal, each naming its cause; elsewhere it refuses and prints the command line | `daemon_login.rs` `refusals_name_their_cause` |
| AC-4 | `disable` removes only Delphi's own marked item and leaves an unmarked file at the same path | `daemon_login.rs` `disable_removes_only_its_own_item` |
| AC-5 | Without `[daemon] path`, or with an `env:` credential, `enable` lists what a login start lacks | `daemon_login.rs` `enable_lists_what_a_login_start_lacks` |
| AC-6 | `daemon status` shows "started at login" for a login attempt | `daemon_login.rs` `status_names_a_login_start` |
| AC-7 | The brief prints the down line when no live presence exists, prints nothing about the daemon when one does, and never connects to a socket; `session_brief` returns the same | `host_hooks::tests::brief_says_when_the_daemon_is_down` |
| AC-8 | 137 AC-11 still holds for per-start jobs: no start writes to LaunchAgents | the existing starter tests, unchanged |

## 8. Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-1 to AC-6 | `crates/delphi/tests/daemon_login.rs`, with stand-in `launchctl` and `systemctl` programs on `PATH` and a temporary home; no real login item is written by a test |
| AC-7 | a unit test in `host_hooks.rs` with a presence file whose pid is alive, one whose pid is gone, and none; a socket that panics if connected to |
| AC-8 | the existing starter tests, unchanged |
| P1 (S0) | by hand, on a real macOS login and a real Linux login; the result is written into §11 before S1 or S2 merges |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, `delphi check spec` on this file |

## 9. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this text (on approval, a one-line pointer from 137 §4.2 and AC-11 to this spec, in its own pull request); probe P1 by hand: a LaunchAgent that runs `daemon start` at a real macOS login, and a user unit at a real Linux login, with the result written into §11 | none | 3-4 |
| S1 | the macOS item, `enable`, `disable`, `status`, the refusals and the checks | AC-1, AC-3 to AC-6 | 6-8 |
| S2 | the Linux unit and the refusal elsewhere | AC-2 | 4-6 |
| S3 | the brief's down line and `session_brief` | AC-7 | 3-4 |
| S4 | `CMDS`, the generated reference, `docs/reference/config.md`, a doctor hint | none | 2 |

S3 does not depend on S1 or S2 and may be built first once this spec is approved. S1 and S2 wait for S0's probe.

## 10. Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | Amend 137 §4.2 and AC-11 to scope "nothing in `~/Library/LaunchAgents`" to per-start jobs, allowing one opt-in login item | yes; needs the operator's approval as a spec change | yes |
| OD-2 | Restart after a crash (`KeepAlive` on an unsuccessful exit) | no, not in this spec | yes |
| OD-3 | Let the app offer `enable` behind its own confirm button | later, under spec 120's grants | yes |

## 11. Not verified

- That a LaunchAgent running a one-shot `delphi daemon start` at login reaches the `gui/<uid>` domain and the daemon starts (S0 probe P1).
- 137 P16's open cases (a project in a protected folder, keychain prompts after an update, no GUI session) as they apply to a start at login.
- Linux behaviour on a real machine (137 P15 is still open).
- That a pid check of the presence file fits the brief's 400 ms budget on every machine; it is one file read and one signal-0 call, not measured.
