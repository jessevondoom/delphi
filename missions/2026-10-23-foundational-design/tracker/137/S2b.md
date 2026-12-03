---
state: built
date: 2026-12-03
title: "delphi daemon start: launchd, systemd --user and setsid backends, attempt-scoped rollback, every start path through it"
---

Built 2026-12-03 on S2a, to §4.2 items 1-2, 6-9. Not gate-changing since spec 094 §20: `spawn_sites.toml` merges on the operator's words in chat.

- `crates/delphi-core/src/starter.rs`: the backends. macOS: `launchctl bootout` of the workspace's earlier job, then `launchctl bootstrap gui/<uid> <home>/run/<h>.plist` (0600, `O_EXCL`, `RunAtLoad`, no `KeepAlive`, no environment block; never in `~/Library/LaunchAgents`). Linux with a reachable user systemd (`$XDG_RUNTIME_DIR/systemd/private`): `systemd-run --user --collect --unit=delphi-<h>-<attempt>`, standard error appended to the daemon log. Otherwise `setsid`. Both run with a cleared environment. A service-started daemon's environment travels in the handoff file, which the daemon applies before it starts a thread; reserved names are never applied.
- Choice (`starter::choose`): a home under the system's temporary folders (a scratch run, every test) always uses `setsid`, so no launchd job outlives the folder it names; `DELPHI_DAEMON_BACKEND=setsid|launchd|systemd` picks one the platform has.
- Rollback: a never-ready attempt boots out its own launchd label or stops its own unit, removes its job file and handoff file, under the start lock (so no later attempt exists), and the error names the reason and the log path.
- P16, the defined part: a refused bootstrap (no `gui/<uid>` domain, as over SSH) or an unreachable user systemd falls back to `setsid`, and the start says why (`Started.fallback`, printed by `delphi daemon start`, logged as `start_fallback`).
- `delphi daemon start` (new) and `restart` use `spawn::start` with `Want::Ready`: no terminal needed, no console token. `delphi update`'s restart runs `delphi daemon restart`, so it replaces a pre-137 daemon (`started_from` unknown) with a starter-started one. `delphi daemon status` says how the daemon was started. The console, `delphi run` and every command that attaches go through `connect_or_spawn`, which uses the starter.
- `delphi mcp` has no auto-start: it never starts a daemon (its help says so), so it holds no console token; a source test keeps it that way.
- `spawn_sites.toml`: `crates/delphi-core/src/starter.rs`, one site, class `self`.

Verified, all with stand-in `launchctl`, `systemd-run` and `systemctl` programs in a temporary home (no test touches the real launchd or systemd): `crates/delphi-engine/tests/daemon_starter.rs` (AC-11 launchd: bootout then bootstrap of `<home>/run/<h>.plist`, 0600, no environment block, the environment in the handoff file with the named credential and without the stray token or loader variable, no value in any run file, argument or call; AC-11 systemd: one collected unit per attempt, no value in its arguments; AC-13: a never-ready attempt boots out its own label or stops its own unit, removes its job and handoff file, names the log; P16: a refused bootstrap falls back to `setsid` and says why), `starter.rs` unit tests (backend choice, job file and unit arguments carry no value), `handoff.rs` (no reserved name applied), `crates/delphi/tests/daemon_start_paths.rs` (AC-12: the direct spawn is spec 092's path only; `delphi mcp` starts nothing and holds no token; `daemon start|restart` use the starter).

Not verified:
- A real `launchctl bootstrap` on macOS (the daemon's parent is launchd, nothing in `~/Library/LaunchAgents`): a check by hand for the operator.
- A real `systemd-run --user` and a real `setsid` start on Linux, each in its own session (P15).
- P16's other cases: a project in `~/Documents`, `~/Desktop` or `~/Downloads` under a launchd-started daemon, and keychain prompts after the binary is updated. No fallback or refusal is defined for them yet.
- The daemon's environment after the handoff file is applied, read from outside the process (the OS shows the environment at exec).
- AC-13's "a daemon started by a later attempt while the failed one timed out": attempts are serialized by the start lock, so this is argued, not tested.
- The old-and-new-daemon exclusion across a real upgrade (the lock path is unchanged; AC-9's loser test covers two daemons of this build).
