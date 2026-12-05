---
state: built
date: 2026-12-03
title: "the daemon locks by path and signals readiness with an attempt id, without inherited descriptors (plan 136 S1's lock proof)"
---

Built 2026-12-03 to §4.2 items 3-6 and §4.1 item 5, on the direct (`setsid`) start; the service-manager backends are S2b.

- `crates/delphi-core/src/handoff.rs`: each start is one attempt, a public id (16 hex) and a secret (64 hex). The secret, and for a service-started daemon its environment, go in `<home>/run/<h>.<attempt>.handoff`: `O_EXCL`, 0600, no link, read once by the daemon of that attempt and deleted on read; the daemon that takes the workspace lock removes every other attempt's file.
- `crates/delphi-core/src/spawn.rs`: `start` is the one starter. Launchers are serialized by `<h>.start.lock`; the daemon is started with `--attempt <id> --started-from setsid` and no inherited descriptor; it is ready when its presence file and its answer carry the attempt id (a stale presence file is never taken as ready). `Want::Console` presents the secret in `hello` and gets the console token, as the readiness pipe did; `Want::Ready` waits on a scope-less `ping` and holds no token. A failed attempt kills only its own child, removes its own handoff file, and the error names the reason, the attempt and the daemon log. `connect_or_spawn` (the console, `delphi run`, every command that attaches) goes through it; a terminal launcher still attaches to a running daemon through the TTY challenge.
- `crates/delphi-engine/src/core_main.rs`: with `--attempt`, the daemon reads its handoff file before any other work (applying its environment when the file carries one), takes the workspace lock by path (another holder: exit 4, touching no socket or presence file of the winner), sweeps stale handoff files as the lock holder, and writes `attempt` and `started_from` to the presence file. The lock path is unchanged, so an old and a new daemon exclude each other.
- `crates/delphi-core/src/server.rs`: `hello` takes `attempt_secret` on the console socket, once, within `START_TIMEOUT` (15 s); a wrong secret or the id gets nothing; `ping` answers the attempt id and pid without authority.
- Spec 092's authorized runs keep the direct path (inherited lock, readiness pipe, grant pipe), now `spawn_granted`, with `started_from = direct-authorized`.

Verified: `crates/delphi-engine/tests/daemon_starter.rs` (AC-9 loser exits 4 and touches nothing, two concurrent starts leave one daemon; AC-10 readiness by attempt, a stale presence file not ready; AC-8 direct start: no argument list, run-folder file or error log holds the synthetic credential or the token, the handoff file is gone; AC-18 the secret once, not after the window, not the id, not a wrong secret; ping authorizes nothing), `handoff.rs` unit tests (0600, `O_EXCL`, deleted on read, another attempt's or a loose file refused, crashed attempt's file swept). The existing daemon, e2e and S1 tests run through the new start.

Not verified: a start under load slower than 15 s; the `ps` check reads argv on macOS and Linux only.
