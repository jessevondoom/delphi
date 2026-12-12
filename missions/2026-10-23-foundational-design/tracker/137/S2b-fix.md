---
state: built
date: 2026-12-12
title: "a service-started daemon keeps the release version delphi __core set for itself (§4.1 item 1, `DELPHI_RELEASE_VERSION` on every start path)"
---

Built 2026-12-12 as a fix to S2b. A daemon started by launchd or systemd gets its environment from the handoff file, and `core_main::apply_env` cleared every variable before applying it. `DELPHI_RELEASE_VERSION`, which `delphi __core` sets in its own process (the launcher's environment does not carry it), went with the rest, so the daemon's log and its `hello` reported the library crate's version (0.1.0), and `delphi daemon status`, `delphi chat` and the starter took every service-started daemon for a stale one.

- `crates/delphi-engine/src/core_main.rs`: `apply_env` keeps the value this process set for itself and sets it again after the handoff's environment; it wins over a value the handoff carries. Nothing else of the service manager's environment stays; the §4.1 allowlist (`handoff::applicable`) is unchanged.

Verified: `crates/delphi-engine/tests/daemon_starter.rs` `specs_137_a_handoff_environment_keeps_the_programs_release_version` (a daemon started with a handoff environment, as a service-started one is, answers `hello` with the release set in its own process, not the crate's version and not a stale value in the handoff). Fails without the fix.

Not verified: a real `launchctl bootstrap` start in the test suite (the reproduction by hand is in the pull request).
