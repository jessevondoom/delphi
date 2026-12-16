---
id: spec-136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app
title: "136: One daemon per workspace, one console, and a workspace switcher in the app"
author: architect
timestamp: 2026-12-01T06:46:07Z
status: approved   # by the operator on 2026-12-01: "yes both 137 ans 136 are approved"; the Council review on the record (t_0005) followed, and its changes are applied in §10
approved_by: "operator (2026-12-01); amendment 136-A2 (§13): operator (2026-12-13)"   # "yes both 137 ans 136 are approved"; 136-A2: "1186 and 1187 are approved, merge them."
reviewed_by: [council:t_0005]   # missions/2026-11-21-one-daemon-switcher/councils/004-review-spec-136-one-daemon-per-workspace.md (2026-12-01); the G1 Council (§11) read the plan, not this text, and its record is not committed
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the facts of §2 are read from the code at main 9712d1d4; the per-home key (§3.5) is read, not tested
source_mission: 2026-11-21-one-daemon-switcher
tags: [spec, daemon, console, app, switcher, driver-seat, workspaces]
---

# Spec 136: One daemon per workspace, one console, and a workspace switcher in the app

> **Status: approved** by the operator on 2026-12-01 ("yes both 137 ans 136 are approved"). The operator then asked for a Council review on the record. Council `t_0005` ruled PROCEED-WITH-CHANGES, and its changes are applied here (§10). The ruling: fix the driver seat (§3.2) before S2 is built; S3, S4 and S6a may proceed.
>
> **Amendment 136-A1 (§12) is approved.** Approved by the operator on 2026-12-03 ("approve and merge 961"). It comes from the red-team check of §3.2 that `t_0005` asked for (§10.4). It edits §3.2 items 2, 3, 4 and 6 in place, adds AC-18 to AC-20 and their rows in §7, and sets requirements for S2 (§12.2). Each edit is marked **136-A1 (approved)**. S2 is unblocked.
>
> Written from the work plan `missions/2026-11-21-one-daemon-switcher/work-plan.md` (PR #843, merged), with the G1 Council's changes folded in (§11). It also takes three changes from the control-plane plan (PR #878, `missions/2026-11-22-app-control-plane/design.md`). Spec 137 replaces that plan's §2 and §3. Spec 137 was approved 2026-12-01 (revision 4, PR #939, `specs/137-parity-with-the-host-agent-…`); it is not on main yet, so it is not linked. This text follows spec 137:
> - **`launch` is not in this spec.** Starting a workspace from the app is slice 138a-12 of spec 138a, through spec 137's `delphi daemon start` starter. The plan's slice S6b and its criteria (plan AC-8, AC-9, AC-15, the second half of AC-10) move there.
> - **The lock proof is spec 137's.** Slice S2a makes the daemon take its own lock by path and signal readiness with an attempt id; this is plan 136 S1's lock proof. Slice S2b adds `delphi daemon start` (through launchd, `systemd --user` or `setsid`) and makes every start path go through it. 137 §4.2 item 7 writes `started_from`. Spec 137 S2a alone owns the lock criterion (137 §4.2 item 3 and AC-9, cited here as AC-1). This spec covers only what 137 does not: the words a refusal prints, and how `started_from` is read.
> - **The console seat is a driver seat.** In this spec only a terminal console holds it. Spec 138a may let the app hold it later, under the same rules.
> - **Posture.** Under 137 §2 ("parity with the host agent"), every local check in this spec is a confirmation or a coordination rule. None of them defends against a local agent: the one-daemon lock, the driver seat, the console-only rule and the per-home key check are all in that class.
>
> **Amends, on approval:** [`specs/130`](130-the-desktop-app-finds-every-daemon-and-says-what-each-is-doing.md) §1.1 (second bullet), §3.1, §3.2 (after S3 passes), §4 items 3, 5 (the start command becomes `delphi daemon start`), 6 and 8, and AC-9; [`specs/111`](111-the-desktop-app-a-read-only-window-on-the-daemon.md) §2 item 6 (wording only).
>
> **Depends on:** spec 137 (approved, revision 4):
> - slice S2a for AC-1;
> - slice S2a for S1. S1 shows `started_from: unknown` until 137 S2b lands and §4.2 item 7 fills it, so S1 does not wait on 137's probe P16;
> - slice S2b and §5.3 before the copied "start it" command ships in S5.

## 1. Scope and objectives

A workspace has exactly one daemon and at most one driving console. A second of either stops with a clear message instead of racing the first. With that guarantee the desktop app can treat the workspace as the thing the operator picks: the title row shows its name beside the connection dot, and clicking the name lists every workspace in the home, running or not. Picking a running one attaches to it.

After this spec:

1. **One daemon per workspace** (§3.1). Spec 137's daemon locks by path; this spec says what a second daemon and a launcher that cannot attach print.
2. **One driver seat per workspace** (§3.2). The interactive console holds it. A second console is refused, or takes the seat over with `--take`. Every other client attaches as today.
3. **One app key per home** (§3.5). A test proves that one pairing works at every daemon of the home; spec 130 §3.2 is corrected to match.
4. **A list of workspaces** (§3.4): running daemons, plus the workspaces under `<home>/workspaces/` that are not running. The app and `delphi workspaces` show the same list.
5. **The title row** (§3.6): the workspace name is a button next to the dot, and opens the list.

The app gains reach across workspaces. The console keeps everything it does today. Nothing that answers, approves, edits governed files, merges or changes settings moves to the app.

### 1.1 Non-goals

- **Starting a daemon from the app** (`launch`). Spec 138a slice 138a-12. Until then a stopped workspace shows the command that starts it, `delphi daemon start --workspace <name>` (137 §5.3), with a copy button. This amends spec 130 §4 item 3's command.
- **The lock mechanism itself, `delphi daemon start`, writing `started_from`.** Spec 137 slices S2a and S2b and §4.2 item 7.
- **The app holding the driver seat.** Spec 138a.
- **Closing the two-homes gap** (§3.1 item 3). Accepted by the G1 Council (C1).
- **Stopping a workspace from the app** (OD-3), **a `/workspace` command in the console** (OD-4), **user-chosen display names** (§3.3).
- **The later candidates of the plan's §4.9**: needs-you across workspaces in the dot, "open a console here", restart when idle, the seat holder shown on a card, a Dock badge. Each is its own amendment.

### 1.2 Simpler alternative considered

- **Alternative:** no seat. Leave consoles unlimited; add only the list and the name button (S4, S5).
- **Why rejected:** the operator asked for a second console to fail (Q1, 2026-11-21). Two consoles typing into one session, and two screens answering one card, are the confusion the seat removes. The list alone is kept as the cut line (§5): S3, S4 and S5 can ship without S2.

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | a lock per workspace (137 S2a), a driver seat kept by the daemon and claimed in `hello`, a list merged from the run folder and a bounded scan of `<home>/workspaces/` | the criteria of §6 |
| B | constraint removed: "the console is one process per terminal" | a single long-lived console process per home that switches workspaces inside itself; the daemon needs no seat | a pty test that a second `delphi` joins the existing console process; rejected: it changes how every console starts, and the seat is still needed the moment the app can drive (138a) |
| C | inversion: "the client decides" | each console checks a seat file in `<home>/run/` before attaching, no daemon change | a race test of two consoles started together; rejected: a file check races, survives a crash, and any client can skip it, so it guards less than a daemon-held seat at about the same cost |
| D | analogy: a terminal multiplexer's attach and detach (`tmux attach -d`) | option A plus `--take`, which detaches the holder | the `--take` test (AC-5); **this is A as chosen**: the G1 Council asked for `--take` in the first cut (C2) |

**Chosen:** A with D's `--take`. The daemon already owns every connection, so it is the one place a seat cannot race. Flagged by the guard (a new layer with no test of its own): none.

## 2. What is true on `main` today (9712d1d4)

The plan's section 3 was read at b9c2b5f2. Re-read at 9712d1d4; corrections are marked **(changed)**.

1. **The lock is per workspace and per home.** `spawn::workspace_hash` is 12 hex characters of the blake3 hash of the canonical workspace path (`crates/delphi-core/src/spawn.rs:44`). Every daemon file sits in `<home>/run/` (0700): `<h>.lock`, `.sock`, `.narrator.sock`, `.relay.sock`, `.host.sock`, `.app.sock`, `.log` and the presence file `<h>.json` (`spawn.rs:49-52`).
2. **Only launchers are serialized.** `connect_or_spawn_once` (`spawn.rs:193`) takes `flock(LOCK_EX | LOCK_NB)` on `<h>.lock` (`spawn.rs:211`), retries `try_attach` while another launcher holds it, and passes the locked descriptor with `--lock-fd` (`spawn.rs:281-282`, kept open across exec at `spawn.rs:291`). The daemon holds it for its life and does not re-lock by path (`crates/delphi-engine/src/core_main.rs:52-54`).
3. **The daemon never checks the lock itself.** A `__core` given some other descriptor carries on: `bind_private` removes each socket path before binding (`core_main.rs:90-91`) **(changed: `bind_private` is a closure inside `core_main`, not a function)**. So a second daemon can take over a live one's sockets. Read from the code, not reproduced. A `__core` without `--lock-fd` refuses (`core_main.rs:53`).
4. **The home is part of the key.** The same path under two `DELPHI_HOME`s gets two run folders and two daemons. Workspaces normally live under `<home>/workspaces/<name>` (`app/src-tauri/src/locate.rs:140`), so the gap needs `--workspace <path>` with one path under two homes.
5. **Several consoles attach at once, and nothing tells them apart.** `try_attach` (`spawn.rs:328`) calls `auth.issue` (scope `console`) then `hello`. There is no cap. A client's kind is the socket it connected to (`crates/delphi-core/src/proto.rs:13-35`); `hello` (`crates/delphi-core/src/server.rs:614-625`) carries no "what am I" field. A console token is issued only to a client at a terminal (`server.rs:721`).
6. **Console scope is used by much more than the interactive console** **(changed: line numbers moved, one caller is new, and the full-screen console's own attach was not named)**:
   - The full-screen console is the Ink UI. `launch_ui` (`crates/delphi/src/chat.rs:1022`) starts or joins the daemon and drops that connection; the UI then attaches itself through `attachAsConsole` (`ui/src/rpc.ts:105-107`), and again after each reconnect.
   - The plain and inline consoles attach through `chat::connect` (`chat.rs:689`).
   - Short commands attach as consoles: `decisions.rs:151`, `pages_cmd.rs:87` and `:125`, `timers_cmd.rs:134`, `private_read_cmd.rs:66`, `app_cmd.rs:536`, `research_cmd.rs:134`, `delphi daemon status|stop|restart` (`chat.rs:1127`, and the restart's spawn at `chat.rs:1190`), and `delphi run` (`crates/delphi/src/run.rs:517`).
   - **New since the plan:** spec 143's job runner `bridge_cmd::with_daemon` (`crates/delphi/src/bridge_cmd.rs:437`).
   - The narrator socket serves `status.rs:26`, `hooks_cmd.rs:49` and the unpaired app; the host socket serves `delphi mcp`; the relay socket serves the relay.
7. **App keys are per home on the daemon's side.** `<home>/operator/app-keys.json` (`crates/delphi-core/src/app_keys.rs:21`, `KeyStore::at` at `:212`), read on every call (`app_keys.rs:10`). A handshake signs the daemon's nonce, instance id, protocol major and socket path (`app_keys.rs:193-195`), so a recorded key should be accepted by every daemon of the home. **Spec 130 §3.2 says the opposite** ("a key paired with one daemon is refused by another"). No test settles it. **(changed)** On the app's side the private key is now a file on every system (`app/src-tauri/src/key.rs:311-319`, spec 120 §12 item 2); the macOS keychain is read once, only to move an older key. It is kept per home (`app/src-tauri/src/lib.rs:239`). The plan's open question about which store is live is settled: the file.
8. **The title row has half of the switcher.** `app/src/App.tsx:158-160`: `workspace_name` is a button that opens spec 130's switcher when `switchable(list) > 1`, else plain text. The dot's words come from `connWords` (`app/src/requests.ts:78-85`): "daemon connected · paired as app-xxxxxx · grants" or "daemon connected · read-only".
9. **Discovery lists running daemons only.** `discover` (`locate.rs:394`, `discover_as` at `:360`) reads `<home>/run/*.json` (`locate.rs:337-342`) and probes each narrator socket. A cleanly stopped workspace has no presence file and does not appear.
10. **The app already starts processes** **(changed: four call sites, not three)**: `delphi daemon where` (`locate.rs:117`), `/usr/bin/open -R` (`lib.rs:171` and `:202`), and `open` or `xdg-open` (`lib.rs:193`). The spawn-site gate scans `crates/` only (`crates/delphi/tests/spawn_sites.rs:135`), so none is listed. Spec 130 §1.1 says "the app starts no process", which is not quite true.
11. **There is no `delphi daemon start`.** `delphi daemon status|stop|restart|where` exist (`crates/delphi/src/main.rs:190`, `chat.rs:1116-1190`). A daemon starts as a side effect of a client attaching. A launcher with no terminal that finds a running daemon is refused (`run.rs:522`; `chat.rs:585-593`).
12. **The workspace marker is `config.toml`** (new; the plan left it unnamed). `delphi update` restarts only folders under `<home>/workspaces/` that hold one (`main.rs:680`), and `start.rs:24` uses the same test.
13. **There is no `delphi workspaces` command** (the `CMDS` table, `main.rs:138` on).

## 3. Design

### 3.1 One daemon per workspace

1. **The lock (spec 137 slice S2a).** The daemon takes `<run>/<h>.lock` itself, by path, before it touches a socket, and exits with code 4 if another process holds it (137 §4.2 item 3 and AC-9). It signals readiness through its socket and presence file, carrying the start attempt's id (137 §4.2 item 5; item 4 is the attempt secret). This replaces `--lock-fd` and closes §2 item 3: a daemon that cannot lock never reaches `bind_private`, so it never removes a live daemon's sockets or presence file. AC-1 states the result; 137 S2a builds and tests it. Every start path goes through `delphi daemon start` (137 S2b); spec 092 authorized runs keep the direct path (137 §4.2 item 8). If S2a slips, OD-1 decides whether this spec builds the plan's interim check (the descriptor's device and inode equal the path's, then `flock`).
2. **A hand-started `__core`** takes the lock by path like any other daemon (after 137 S2a), so it is refused while a daemon runs. Before S2a it is refused because it has no `--lock-fd` (§2 item 3).
2a. **What the lock is.** It is a coordination rule: two daemons must not race for one workspace's sockets. Under 137 §2 it is not a defence against a local agent, which runs as the operator and can stop or replace the daemon in other ways.
3. **The two-homes gap is accepted** (G1 C1). A lock inside the workspace would be a file agents can write, and the case needs one path under two homes. Revisit if it is seen.
4. **One message.** A daemon refused by the lock, and a launcher that finds a daemon it cannot attach to (no terminal, `run.rs:522`; a grant run, `spawn.rs:197`), print one paragraph from one function, and exit non-zero:

   `Delphi is already running for workspace "research" (pid 4121, since 09:14, started by launchd). Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research.`

   The facts come from the presence file. A grant run keeps its own first clause ("an authorized run needs a daemon of its own") and adds the rest.

   **Where it is printed.** The function lives in `crates/delphi-core/src/presence.rs`. The launcher prints it from `spawn.rs`, `run.rs` and `chat.rs`. The daemon that loses the lock prints it to its log from `crates/delphi-engine/src/core_main.rs`, at the point where 137 S2a's lock fails.

   **When the presence file is missing or stale** (the winner has not written it yet, or it names a dead pid), the paragraph drops the pid, the time and `started_from`: `Delphi is already running for workspace "research" (no details yet). Open it with: … Stop it with: …`. It never reports a stale file's facts as live.

   The commands use the selector of §3.3 item 4.
5. **`started_from` is untrusted display text** (G1). Spec 137 §4.2 item 7 writes it as one of `launchd`, `systemd`, `setsid` or `direct-authorized`; a daemon from before 137 shows `unknown`. A reader shows any other value as `unknown`. Every reader (this message, `delphi workspaces`, the app's card) cuts it to 64 characters, drops control characters, and never uses it as anything but text. It holds no secret; spec 130 AC-2's key scan still holds.

### 3.2 One driver seat per workspace

The seat belongs to whoever types into the workspace (operator, 2026-11-21). In this spec only a terminal console can hold it. Nothing below assumes a terminal except the console's own entry points.

**Rewritten after Council `t_0005` (§10, P0 1 to 3).** Every console has two connections to the daemon:
- The full-screen console opens `cmd` and `ev` (`ui/src/main.tsx:76-83`). Each calls `attachAsConsole` (`ui/src/rpc.ts:105`), and each attaches again in `keepAlive`.
- The plain and inline console attaches through `connect_or_spawn` (`chat.rs:689`), then opens a second connection for its event reader (`chat.rs:708`).

So the seat belongs to a console **instance**, not to a connection.

1. **Who claims it.** Only a console's own connections claim the seat:
   - the full-screen console's `cmd` and `ev`;
   - the plain or inline console's command connection and its reader.

   `connect_or_spawn` is shared by many callers (§2 item 6), so it gains an optional claim argument. Only `chat::connect` passes one; every other caller passes none and attaches as today. That includes `launch_ui`'s own connection (`chat.rs:1022`), `delphi run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status|stop|restart`, the job runner (`bridge_cmd.rs:437`), `delphi mcp`, the relay, `delphi status`, hooks and the app. A host plugin session is never refused because a console is open. A test per caller asserts this (AC-8; G1 C8).
2. **The claim.** `hello` on the console socket gains an optional `driver` object: `{"instance": "<hex>", "role": "command" | "events", "tty": "<name>", "generation": n?, "daemon": "<daemon instance>"?, "take": true?}`.
   - `instance` is 16 random bytes, made once per console process and shared by its two connections.
   - `daemon` is the daemon instance id from the last reply this console saw, and it is sent with `generation`. When it does not match the running daemon's instance, the daemon has restarted since the console last saw it. The daemon then ignores the generation and treats the hello as a fresh claim without `take` (t_0006 P0 1). A console learns of a restart only from a reply, so without this field its old generation would be refused first.
   - The daemon keeps one seat: `{instance, generation, pid, tty, since, bound: {command, events}}`. `pid` comes from the peer credentials. `tty` is cut to 32 characters, with control characters dropped. `generation` is a counter the daemon raises at every grant and every take; it starts at 1 each time the daemon starts.
   - A granted `hello` replies with `seat: {instance, generation}` and the daemon's `instance`.
   - A `hello` without `driver` is admitted as today, as a connection that does not drive.
   - No new socket, no new scope, no new token.
   - **136-A1 (approved), F3: the daemon says who may send `driver`.** Item 1 limits the claim only on the client side. The daemon honours `driver` and `take` only on a connection admitted with a console token. On any other scope (the app key, the host scope of `delphi mcp`, the relay, the narrator socket) a `hello` carrying `driver` or `take` is refused with `driver_not_allowed`, not ignored. Callers that hold a console token and do not drive (the short commands, `delphi run`, and the job runner `bridge_cmd::with_daemon`, which attaches through `connect_or_spawn` with a console token, §2 item 6) cannot be told apart by scope. They stay covered by item 1 and AC-8. This is the broker boundary that spec 137's parity posture (137 §2) keeps: a confirmation rule, not a defence against a local agent (item 12).
3. **Admission rules.** The daemon decides each `driver` hello by one function, under one lock:

   | Seat state | The hello presents | Result |
   | :-- | :-- | :-- |
   | any | a generation with a `daemon` that is not this daemon's instance (a restart) | handled as "no generation" in the rows below; `take` is not implied |
   | free, and this instance was the last holder | no generation | **136-A1 (approved), F1:** reclaimed at the last generation, not raised |
   | free | no generation | granted; `generation` is raised; this instance holds the seat |
   | held by this instance | no generation | answered with the current generation. An older connection of the same `role` from this instance is closed first. This covers the companion connection at start and a claim whose reply was lost |
   | held by this instance | the current generation | admitted. An older connection of the same `role` is closed first, so a reconnect can arrive before the daemon sees the old connection's end |
   | held by this instance | another generation | **136-A1 (approved), F1:** admitted and rebound at the current generation, which the reply carries. An older connection of the same `role` is closed first. Only another instance can have raised the generation past this one's, so a mismatch on the holder's own instance is not a displacement |
   | held by another instance | anything without `take` | refused: `driver_seat_held {pid, tty, since}` (**136-A1 (approved), F1:** narrowed from "held by another instance, or another generation") |
   | free | the generation last granted, same instance | reclaimed at that generation |
   | free | any other generation | refused: `driver_seat_lost` (another console held it since, or the daemon does not know it) |
   | any | `take` and no generation | taken (item 5) |

   At most one connection per role is bound to the seat, so two connections can never both drive.

   **136-A1 (approved), F1: why the reclaim row.** Without it a console could lock itself out. Console A's `cmd` connection is granted generation 1 and drops before A's `ev` connection binds. Item 4 frees the seat. `ev` arrives with no generation, matches "free, no generation" and gets generation 2. `cmd` reconnects with generation 1 and is refused `driver_seat_held` by its own instance, so the console exits 4. With the reclaim row, `ev` gets generation 1 back; with the narrowed refusal row, a generation mismatch on the holder's own instance is rebound, not refused. The rows are read top to bottom and the first that matches decides. AC-18 tests a connection that drops during start and during a take.
4. **Freed** when the last connection bound to the current generation closes. A crash closes it. There is no hold timer (G1 C3). A close of a connection that is not bound to the current generation changes nothing, so a stale disconnect never clears a newer seat. **136-A1 (approved), F1:** a freed seat keeps the last holder's instance and generation, so the reclaim rows of item 3 can match; a daemon restart forgets them (generation starts at 1 again).
5. **`--take` is one atomic change of generation** (G1 C2; `t_0005` P0 2). `delphi` and `delphi chat` gain `--take`. Under the seat lock, the daemon:
   - raises the generation;
   - binds the seat to the new instance;
   - closes every connection of the old generation;
   - logs `driver.taken {from_tty, by_tty, from_generation, generation}` to the event log and the error log.

   The daemon sends no notice to the old console (t_0006 P0 2). A console cannot tell a take from a crash or a network fault by its connections closing. So a closed connection always means "reconnect" (item 8). The reconnect is then refused because the seat is held, and that refusal ends the console (item 9), naming the holder's terminal.

   `--take` needs a console token, so a terminal, as attaching already does. It is used once, on the first claim of the process, and is never replayed on a reconnect. Under 137 §2 it is visible and logged, not prevented: any process running as the operator can take the seat.
6. **The old driver is fenced at commit.** Each console connection carries the generation it was bound under. Every request that changes state and is sent on a driver connection is checked against the seat's current generation when it commits, not when it arrives: answering a card, sending a turn, `/ratify`, a setting. A mismatch is rejected with `driver_seat_lost`. So an answer the old console queued before a take is refused, even if it arrives later. **136-A1 (approved), F2:** the generation compare and the commit form one critical section with the take, under the seat lock or a read lock the take must exclude, so every commit is ordered strictly before or after each take. A check that passes and a write that lands after a take is not possible. AC-19 tests it by stalling a commit between the check and the write while a take runs.
7. **Open cards and running turns survive a take.** Cards are daemon state. They keep their identity, payload and deadline, and the new driver sees and answers them. A task an agent is running keeps running; it belongs to the mission, not to the seat. A message the daemon accepted from the old driver before the take stands. One it had not committed is refused (item 6). Text typed in the old console and not sent is lost when that console exits.
8. **Reconnect and recovery.** A closed connection, for any reason, triggers a reconnect.
   - The console presents its instance, its current generation and the last daemon instance it saw, on each connection.
   - If the daemon has not restarted, the reconnect is admitted, even before the daemon sees the old connection close (item 3).
   - If the daemon has restarted, the mismatched `daemon` field makes the hello a fresh claim without `take`. A free seat is granted, so the first console to claim after a restart wins. A seat already held by another live instance is refused.
   - After a lost claim reply, the console retries the claim with no generation: at most 3 tries within 10 seconds. The second row for "no generation" in item 3 gives it the current generation.
   - A displaced instance, whether taken over or not, is refused with `driver_seat_held` (it names the holder) or `driver_seat_lost`.
9. **Refusal and loss end the console.** A refusal at start, a refusal or loss on reconnect, or retries used up all end the same way:
   - both connections stop (`keepAlive` stops retrying; today `rpc.ts:58-72` retries forever);
   - the terminal is restored;
   - the console says why;
   - it exits with code 4.

   At start, before a screen is drawn, it prints:

   `A console is already open for "research" on ttys003 (since 09:14). Use that one, or take it over here with: delphi --workspace research --take. To watch without typing, use the desktop app.`

   On a reconnect refused because the seat is held (after a take, say), it prints `The console for "research" is now open on ttys007 (since 09:20). This one has stopped.` and exits with code 4.

   The command in the first line uses the selector of §3.3 item 4.
10. **Plumbing.**
    - `--take` is carried from `delphi` or `delphi chat` through `launch_ui`, in the UI's JSON argument (a flag, no secret), to the UI's first claim.
    - When the UI exits with code 3 (a version mismatch, before any claim) and `delphi chat` falls back to the inline console, the flag goes with it.
    - `launch_ui` treats the UI's exit code 4 as final and never falls back to the inline console on it.
    - The seat refusal (code 4, the words above) is distinct from the lock refusal of §3.1 item 4 (the launcher's words) and from the version fallback (code 3).
11. **Version skew** (`t_0005` P1). Exclusivity is **not guaranteed during an upgrade**:
    - A new console attached to an old daemon gets a reply without `seat`. It runs as today and prints once: `this daemon keeps no driver seat; another console may be open (delphi daemon restart runs the new one)`.
    - An old console attached to a new daemon sends no `driver`, so it is admitted as a connection that does not drive. A new console beside it is not refused.

    Exclusivity holds once the daemon and every open console run this release. `delphi update`'s restart (137 S2b) replaces the daemon; consoles already open keep their old program until they exit.
11a. **What needs no seat** (t_0006 P1).
    - Connections that do not drive need no seat and are never fenced by generation. These are the short console commands (`delphi decisions`, `pages`, `timers`, `app approve`, …) and `delphi run`.
    - The app's answers (spec 138a) need no seat either.
    - The card checks still apply to every answer, from any client: the card's identity, its payload hash, its deadline, and the existing rules on which channel may answer which card.
    - Only one answer to a card commits. A second answer, from any client, is refused as already answered.
    - Fencing (item 6) is about which console drives. It is not about who may answer a card.
12. **What this rule is.** It guards against confusion, and it is not a security boundary. Under 137 §2 it is a confirmation and coordination rule, not a defence against a local agent. Any process running as the operator, a host agent included, can attach and leave `driver` out, or use `--take`. The same is true of the console-only rule: a console token needs a terminal (`server.rs:721`), but that check confirms intent and stops no agent. Authority is unchanged (spec 093; GOVERNANCE §5.4, which spec 137 §3 proposes to amend).

### 3.3 Names, not ids

1. **The key is the hash; the label is the name**: the workspace folder's base name, as the presence file already writes it (`crates/delphi-core/src/presence.rs:51`). Nothing is keyed by name.
2. **Two workspaces with one name** show the name and, under it, the shortened path. The title row shows `delphi · ~/work/delphi` only when the name is shared. Within one home this happens only for a daemon whose workspace is not `<home>/workspaces/<name>`: `resolve_ws` always resolves `--workspace <name>` to that path (`crates/delphi/src/main.rs:788-815`). One case is a presence file left by a test or by an older build.
3. **A renamed folder is a new workspace** (a new hash). Its old history stays where it was. No user-chosen display names.
4. **Every printed or copied command names its workspace unambiguously** (`t_0005` P1).
   - The selector is `--workspace <name>`, plus `--home <home>` when the home is not the default.
   - Each value is quoted for a POSIX shell (single quotes, an embedded `'` written as `'\''`).
   - A workspace that is not `<home>/workspaces/<name>` gets no command, only its path, because no `--workspace` value reaches it.
   - One function builds the selector. The launcher's messages, `delphi workspaces` and the app's copy buttons all use it (the app holds its own copy, kept equal to the CLI's by a fixture of shell-hostile names: spaces, quotes, `$`, a leading `-`).

### 3.4 The list of workspaces

1. **Two sources, merged by hash.** Running daemons from spec 130's `discover`, unchanged. Workspaces that are not running from a scan of `<home>/workspaces/*`: at most 64 entries in name order, directories only, owned by the operator, not symbolic links, holding a regular `config.toml` (§2 item 12). The scan reads names and file types, never contents. A workspace started by path outside `<home>/workspaces/` is listed while it runs (it has a presence file) and drops off when it stops. No remembered list.
2. **States** are spec 130's (`working`, `idle`, `needs you`, `stopped`, `older daemon`) plus **`not running`**: a workspace with no daemon and no stale presence file.
3. **A terminal equivalent.** `delphi workspaces [--json] [--home <dir>]` prints the same list: name, state, path, version, needs-you count, and `started_from` (bounded). The app never knows something the terminal cannot show.
4. **Where the scan lives.** The app and `delphi` share no code (`app/src-tauri/src/key.rs`, the test vector's comment). The scan is written twice, as `discover` already is: in `delphi-core` for the command, and in the app's `locate.rs` beside `discover`. One fixture home (a symbolic link, a file, a folder without `config.toml`, a folder owned by another user where the test can make one, 65 folders) is held equal by a test on each side (AC-7). OD-2 offers the alternative.
5. **Amends** spec 130 §3.1 (one read outside the run folder: the directory entries of `<home>/workspaces/`) and §4 item 8 (the bridge gains one read, `workspaces`; it starts no process).
6. **Limits never hide waiting work** (`t_0005` P1). The app reads at most 32 presence files (`RUN_ENTRIES_MAX`, `app/src-tauri/src/locate.rs:163`) and summarizes at most 8 daemons (`SUMMARIES_MAX`, `:168`). The scan of this spec reads at most 64 folders. Rules:
   - A running daemon that was not summarized, or that did not answer its probe in time, is shown as **`not checked`**, never `idle`. It sorts after `needs you` and before `working`.
   - When a limit cut the list, its last line says how many were not shown and names `delphi workspaces`. That command reads up to 1,024 folders and run entries and prints the same overflow line past that.
   - Waiting work can be unknown, but it is never shown as absent. A daemon past the summary limit may have something waiting, and its card says `not checked`. Showing needs-you for every daemon with the list closed is primary-interface work for 138a and 138b (§3.7 item 4).
7. **Switching drops the old workspace's events.** The bridge tags each event with the hash of the daemon it came from. After the bridge attaches to B, the window drops any event tagged with A, including one that was already in flight.

### 3.5 One app key per home

1. **Prove it, then correct the spec.** §2 item 7 says the daemon side is already per home. Slice S3 adds an engine test: pair a key at daemon A; connect to daemon B of another workspace in the same home and get a signed session with the same grants; a key from another home is refused. If it passes, spec 130 §3.2's sentence is corrected and nothing else changes. If it fails, the fix is in the handshake's key lookup, not the signature: binding the socket and instance is what stops a recorded exchange being replayed at another daemon, and it stays.
1a. **If S3's test shows the key does not work across daemons today, S3 stops for review** (`t_0005` P1). Changing the lookup would widen an existing key's reach. It is then a spec 130 amendment (§3.2's "a key is per daemon" reversed), named as an authority change in §4, and is not built until the operator accepts it.
2. **What it means.** A grant given at any terminal of the home applies at every workspace of the home. `delphi app revoke` at any of them ends the key everywhere:
   - the daemon that runs the revoke closes its own connections;
   - every other daemon refuses the key at its next call, because the record is read on each call (G1 C4);
   - a stream already open on another daemon (an `events.subscribe` on the app socket) is closed when that daemon next reads the record: at its next call, or at its next event delivery, whichever comes first.

   S3's test checks the next call and an open stream on a second daemon.
3. **The app's key store** is the file (§2 item 7). Nothing changes there.
4. **What the key check is.** It plays two roles (t_0006 P1):
   - Against a process running as the operator, a host agent included, it guards against mistakes, such as an unpaired copy of the app acting. It does not stop such a process, which can read the key file as the operator can (spec 120 §12 item 3; 137 §2).
   - Against an agent that has only Delphi's tools, pairing and grants **remain boundaries** (137 §2 item 2). Such an agent cannot pair a key, grant itself anything, or read the key file through those tools.

   This spec changes neither role.

### 3.6 The title row and the list

> **Proposed amendment, not approved:** [`specs/062`](062-delphi-as-host-agent-mcp-server.md) §3.3.1 (062-A2, Rule 4) adds a project section and a badge under the workspace name; the list, its states, sort and keys here do not change.

The dot stays where it is. The workspace name sits next to it and is always a button. The key's name moves to the list's footer.

```
 Delphi   ● research ▾                                  delphi 0.6.6
          ┌─────────────────────────────────────────────┐
          │ ● research      needs you · 1 approval      │  ← attached
          │ ● default       working · 2 agents          │
          │ ○ delphi        idle                        │
          │   ~/work/delphi                             │  ← name shared
          │ ◌ notes         not running   copy start    │
          │ ─────────────────────────────────────────── │
          │ paired as app-7f3k2q · read, request        │
          └─────────────────────────────────────────────┘
```

1. `needs you` sorts first and says "answer it in the console" (spec 130 §4 item 2). Picking it attaches, nothing more.
2. A `not running` card shows `delphi daemon start` with the selector of §3.3 item 4 (spec 137 §5.3), with a copy button, and no button that starts a process. (138a-12 adds Start.) The empty state of spec 130 §4 item 5 shows the same command. **This command ships only once 137 S2b has merged.** Until then the card shows spec 130's present command, `delphi --workspace <name>`, with the same selector.
3. The dot is green when attached and paired, hollow when attached read-only, grey while reconnecting.
4. The list opens with one workspace too, so the name is always a button (amends spec 130 §4 item 6, "plain text with one daemon").
5. Keyboard: the name is focusable; Enter opens; arrows move; Enter attaches; Escape closes.
6. Motion: under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1` nothing in the row or the list animates, and no spinner is shown.

### 3.7 The app does more without the console doing less

1. **The app reads across workspaces; the console acts in one.** The list, the states and the needs-you counts are the app's reach. Typing to agents, answering cards, governed edits, merges, settings, pairing approvals and grant changes stay at a terminal in this spec.
2. **Every app action has a terminal equivalent**: `delphi workspaces`, `delphi daemon start --workspace <name>`, `delphi --workspace <name>` (attach), `delphi daemon stop`.
3. **The app never takes the driver seat in this spec.** It attaches on the narrator or app socket, so an open app never blocks a console and a console never blocks the app. When 138a lets the app answer cards, those answers need no seat and are not fenced by generation. The card checks and the one-answer rule still apply (§3.2 item 11a).
4. **Not yet a primary interface** (`t_0005`; not blocking this spec). The app becomes the operator's primary interface only with more work, owned by 138a and 138b:
   - starting a workspace (138a-12);
   - typing to agents and answering cards;
   - the app holding the driver seat;
   - needs-you visible for every workspace with the list closed;
   - notifications.

### 3.8 The spawn-site gate covers the app (S6a)

`spawn_sites.rs` scans `app/src-tauri/` as well as `crates/`. `spawn_sites.toml` lists the four sites already there (§2 item 10), each with what it starts. Spec 130 §1.1 and AC-9 and spec 111 §2 item 6 are corrected in words to say what is true: the app starts `delphi daemon where` and the system's `open` or `xdg-open`, and nothing else. No site is added. Both files are gate paths: the operator merges at a terminal (spec 094). Spec 137 S2b also edits `spawn_sites.toml`, for the starter's backends. Whichever of the two lands second rebases. 138a-12 adds the app's launcher site later.

## 4. Authority

This spec adds no authority unless S3's test fails (below). It follows spec 137 §2 (parity with the host agent). Every check it adds or relies on confirms intent or coordinates clients: the lock, the driver seat, the console-only rule, the per-home key and the workspace scan's owner check. None of them is a defence against a local agent running as the operator, and no slice may describe one that way. There is one exception. For an agent that has only Delphi's tools, pairing and grants (the per-home key) remain boundaries (137 §2 item 2; §3.5 item 4), and nothing here weakens them. Slice by slice:

- **S1** changes words and reads a bounded display field. The lock that S1's words describe belongs to 137 S2a.
- **S2** adds a refusal (the seat) and a hand-over (`--take`) between consoles that each already hold a console token. It grants nothing: `--take` needs a console token, as attaching does. It is a coordination rule, not a boundary (§3.2 item 12). Fencing (§3.2 item 6) only refuses requests; it grants nothing.
- **S3** is a test, a correction of spec text, and the revoke rule for open streams.
  - **If the test passes,** the key already works across daemons, and only the text changes.
  - **If it fails,** making one key work per home **widens an existing key's reach**: the key would reach daemons of its own home that it does not reach today, with the grants the operator gave it at a terminal and no more. This is an authority change and a spec 130 §3.2 amendment. S3 stops for review, and the change is built only after the operator accepts it, as an amendment to this spec that names it (§3.5 item 1a). The operator's decision Q3 (one key per home, 2026-11-21) is the reason; it does not stand in for that review.
  - In both cases the signature, the grants table and `app_grants.toml` are unchanged.
- **S4** reads directory entries under `<home>/workspaces/`: names and file types only, bounded, no symbolic links, owner checked. It reads no file's contents.
- **S5** draws the list. The app gains no method and no grant; `app_grants.toml` is unchanged; no button starts a process or answers a card.
- **S6a** lists process-start sites that already exist and corrects spec text. It adds none.

What stays out: `launch`, the app answering anything, the app holding the driver seat. Each is spec 138a's.

## 5. Slices

S0 is this spec. Hours are estimates, not measurements.

| Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | (the spec) | this file; `compiled/`; tracker | (docs) | none | none (approved 2026-12-01) |
| S3 | AC-6 | `crates/delphi-engine/tests/app_socket.rs`; the revoke check at event delivery (`crates/delphi-core/src/server.rs`); spec 130 §3.2 text | 80-180 | S0 | stops for review if its test shows the key does not work across daemons today (§3.5 item 1a) |
| S1 | AC-2, AC-10a | `crates/delphi-core/src/presence.rs` (the message, the reader, the selector), `spawn.rs`, `crates/delphi/src/run.rs`, `chat.rs`, `crates/delphi-engine/src/core_main.rs` (the lock loser's log line) | 120-200 | S0, 137 S2a | OD-1 (shows `started_from: unknown` until 137 S2b lands) |
| S4 | AC-7, AC-10b, AC-16, AC-17a | new `crates/delphi-core/src/workspaces.rs`; `crates/delphi/src/main.rs` (`CMDS`, `workspaces`); `docs/reference/`; `app/src-tauri/src/locate.rs`, `lib.rs` (the `workspaces` read) | 300-400 | S0 | OD-2 |
| S2 | AC-3, AC-4, AC-5, AC-8, AC-9, AC-14, AC-15; with 136-A1 also AC-18, AC-19, AC-20 and §12.2 | `crates/delphi-core/src/server.rs` (the seat, admission, fencing), `proto.rs` (`driver_seat_held`, `driver_seat_lost`; with 136-A1 `driver_not_allowed`, `driver_seat_required`), `spawn.rs` (the claim argument), `crates/delphi/src/chat.rs` (claim, `--take`, `launch_ui` exit 4), `main.rs` (`--take`), `ui/src/main.tsx`, `ui/src/rpc.ts` (instance, claim, terminal state); tests in `crates/delphi-engine/tests/daemon.rs`, `crates/delphi/tests/e2e.rs` (pty), `ui/test/` | 500-700 | S0 | none: amendment 136-A1 (§12), which answers the red-team check of the amended seat design (§10), was approved by the operator on 2026-12-03 ("approve and merge 961") |
| S5 | AC-10c, AC-11, AC-13, AC-17b | `app/src/App.tsx`, `daemons.ts`, `requests.ts`, the bridge's event tag (`app/src-tauri/src/bridge.rs`), `app/test/` | 250-350 | S4 | the copied `delphi daemon start` waits for 137 S2b (§3.6 item 2) |
| S6a | AC-12 | `crates/delphi/tests/spawn_sites.rs`, `spawn_sites.toml`; specs 111 and 130 text | 60-120 | S0 | none (gate file: the operator merges at a terminal) |

AC-1 is closed by no slice here. It is spec 137 S2a's (137 AC-9).

S2 is over the 300-line guide. Each caller gets its own test (AC-8), and the seat's tests drive both real consoles through pty and both connections. It may be built as two commits of one pull request: the daemon's seat and fencing, then the two consoles. It is not split further, because a seat without `--take` and fencing is what G1 and `t_0005` refused.

| Slice | Hours |
| :-- | --: |
| S0 | 3-4, plus the `t_0005` amendment, 2-3 |
| S3 | 3-5 (more, and a review, if the test fails) |
| S1 | 3-5 |
| S4 | 5-8 |
| S2 | 16-24 |
| S5 | 7-11 |
| S6a | 2-3 |
| **Total** | **41-63** |

**Order.**
1. After S0: S3, S4 and S6a may start (`t_0005`).
2. S2 waits for the red-team check of §3.2 as amended here. That check is done (§12), and amendment 136-A1 was approved by the operator on 2026-12-03 ("approve and merge 961"). S2 is unblocked.
3. S1 waits only for 137 S2a. Until 137 S2b fills `started_from`, its message shows `unknown`, so S1 does not wait on 137's probe P16.
4. S5 waits for S4. Its copied `delphi daemon start` waits for 137 S2b.
5. S2 and 137 S2a both touch the daemon's start, readiness and `hello`. Whichever lands second reruns the startup and `hello` tests (AC-1, AC-3, AC-15).
6. S6a and 137 S2b both edit `spawn_sites.toml`. Whichever lands second rebases.

**Cut line.** S3, S4 and S5 deliver the list and the per-home key. S5 can ship with spec 130's present start command until 137 S2b lands. S1 (after 137 S2a only) and S2 deliver one daemon and one console. None of these slices blocks another across the line. None adds authority, unless S3's test fails (§4).

**Moved out** (for 138a-12): the `launch` grant and its table entry, `delphi app launch`, the signing domain, the per-key limit, the bridge command and the Start button. The plan's G2 red-team pass goes with them.

## 6. Acceptance criteria

1. **AC-1 (owned by spec 137 S2a; cited, not closed here):** a daemon started while another daemon of the same workspace runs exits with code 4 before binding any socket. The first daemon's sockets and presence file are untouched. This is 137 AC-9.
2. **AC-2:** a launcher that finds a running daemon it cannot attach to (no terminal, or a grant run) prints §3.1 item 4's paragraph and exits non-zero. The paragraph carries the pid, the start time and `started_from` from the presence file. A daemon that loses the lock prints the same paragraph to its log, from `core_main.rs`. When the presence file is absent or stale, both print the "no details yet" form and no stale facts.
3. **AC-3:** a second driving console is refused with `driver_seat_held`. It prints §3.2 item 9's words and exits with code 4, without drawing a screen and without falling back to the inline console. This is tested with the full-screen and the plain console each holding the seat. While a console holds the seat, these all attach: `delphi pages`, `delphi decisions`, `delphi daemon status`, `delphi mcp`, `delphi status`, `delphi run`, a job through `bridge_cmd::with_daemon`, and the app.
4. **AC-4:** for both consoles:
   - the seat's two connections share one seat, and the console does not refuse itself;
   - killing either connection alone keeps the seat while the other lives, and the console re-binds it;
   - SIGKILL of the console frees the seat, and the next console gets it.
5. **AC-5:** `--take` raises the generation and closes every old connection, and the new console drives. The old console tries to reconnect, is refused because the seat is held, prints the line naming the new terminal, and exits with code 4. No notice is sent to the old console. `driver.taken` is in the daemon's event log. A reconnect never sends `take`.
6. **AC-6:** for the per-home key:
   - a key paired at daemon A opens a signed session at daemon B of the same home, with the same grants;
   - a key of another home is refused;
   - after `delphi app revoke` at A, B refuses the key's next call and closes the key's open event stream.

   If the cross-daemon half fails before any change, S3 stops for review (§3.5 item 1a).
7. **AC-7:** `delphi workspaces` and the app's `workspaces` read list running daemons and the scan of `<home>/workspaces/`, merged by hash. A symbolic link, a file, a folder without `config.toml`, a folder owned by another user and a 65th entry are skipped. Both sides give the same list for the same fixture home.
8. **AC-8:** a test per caller. Only the two consoles' own connections send `driver`: `attachAsConsole` on both UI connections, and `chat::connect` with its reader. None of these sends it: `launch_ui`'s own connection, `run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status|stop|restart`, the job runner, `mcp`, the relay and the app.
9. **AC-9:** reconnects:
   - a reconnect presenting the current instance and generation is admitted, including before the daemon has seen the old connection close (the old one is then closed);
   - a claim whose reply was lost is recovered within the bounded retry;
   - a second connection of the same role, from the same instance and generation, replaces the older one in both "held by this instance" rows;
   - a displaced instance is refused, and the console stops both connections, restores the terminal, names the holder's terminal and exits 4;
   - after a daemon restart, a reconnect presenting its old generation and the old daemon instance is treated as a fresh claim without `take`: it gets a free seat, and is refused when another live instance holds the seat;
   - a crash of a connection (not a take) leads to a reconnect that is admitted, not to an exit.
10. **AC-10:** `started_from` is shown as one of `launchd`, `systemd`, `setsid`, `direct-authorized` or `unknown`. A missing value, one outside the list, one longer than 64 characters, or one holding control characters is shown as `unknown`. Each reader is tested in its own slice: **(a)** the message (S1), **(b)** `delphi workspaces` and the app's scan reader (S4), **(c)** the app's card (S5).
11. **AC-11:** under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, nothing in the title row or the list animates.
12. **AC-12:** the spawn-site gate scans `app/src-tauri/`, and `spawn_sites.toml` lists exactly its four sites. Adding a fifth fails the test.
13. **AC-13:** the list:
    - `needs you` sorts first and offers no answer;
    - the name is a button even with one workspace;
    - a shared name shows the path;
    - a `not running` card offers the start command of §3.6 item 2 with a copy button, and nothing that starts a process;
    - `app_grants.toml` is unchanged.
14. **AC-14:** fencing:
    - a card answer queued by the old console and arriving after a take is rejected with `driver_seat_lost`, and the card stays open for the new driver;
    - a late close of an old-generation connection leaves the new seat held;
    - two concurrent `--take`s and two concurrent fresh claims each leave exactly one holder.
15. **AC-15:** version skew:
    - a new console against a daemon whose reply has no `seat` runs and prints the one-line notice;
    - an old console that sends no `driver` is admitted without driving, and a new console beside it is not refused.

    The spec states both as "exclusivity not guaranteed during an upgrade".
16. **AC-16:** every printed or copied command uses the selector of §3.3 item 4. For a fixture of shell-hostile names (spaces, quotes, `$`, a leading `-`) and a non-default home, `sh -c` running the copied text with `delphi` replaced by an argument printer reaches the intended workspace and home. A workspace outside `<home>/workspaces/` gets no command.
17. **AC-17:** **(a)** with 70 workspace folders and more than 8 running daemons, nothing is shown as `idle` unless it was checked; the unchecked ones say `not checked`; the overflow line names the count and `delphi workspaces`. **(b)** After switching from A to B, an event from A delivered late is not shown under B.
18. **AC-18 (136-A1, approved; F1):** a console never locks itself out.
    - **During start:** `cmd` is granted, then dropped before `ev` binds. `ev`, claiming with no generation, gets the same generation back (not a raised one). `cmd` reconnects with it and is admitted. The console keeps running; nothing exits 4.
    - **During a take:** a connection of the taking console drops after the take's grant and before its companion binds. The companion and the reconnect are admitted at the take's generation. The displaced console is still refused `driver_seat_held`.
    - **Mismatch on the holder's instance:** a connection from the holding instance that presents another generation (same daemon) is rebound at the current generation and not refused. The same hello from another instance is refused `driver_seat_held`.
19. **AC-19 (136-A1, approved; F2):** a state-changing request on a driver connection is stalled between its generation check and its write while a `--take` runs. Either it commits before the take (and the take waits for it) or it is refused `driver_seat_lost` after it. It never commits under the new generation. Run 100 times.
20. **AC-20 (136-A1, approved; F3):** a `hello` carrying `driver` or `take` on a connection without a console token is refused with `driver_not_allowed`, one row per caller:
    - **(a)** the app, on the app socket with a paired key: refused; the same app without `driver` attaches as today;
    - **(b)** `delphi mcp`, on the host socket: refused; without `driver` it attaches as today;
    - **(c)** the relay, on the relay socket: refused; without `driver` it attaches as today;
    - **(d)** the narrator socket (`delphi status`, hooks, the unpaired app): refused; without `driver` it attaches as today;
    - **(e)** the job runner (`bridge_cmd::with_daemon`), which holds a console token: sends no `driver` (AC-8) and attaches while a console holds the seat (AC-3). The daemon cannot refuse it by scope; this row checks the client side.

## 7. Verification plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1 | spec 137 S2a's engine test (137 AC-9, two concurrent starts); nothing here |
| AC-2 | unit tests of the message over fixture presence files (live, absent, stale); an e2e test of `delphi run` with no terminal against a running daemon; a daemon test that the lock loser's log holds the paragraph |
| AC-3 | pty tests in `crates/delphi/tests/e2e.rs` with the real full-screen console and the real plain console as holders; the second refused with the words and code 4, and no inline fallback; then each listed client attaches (`crates/delphi-engine/tests/daemon.rs` for the daemon side) |
| AC-4 | pty tests for each console: drop `cmd` alone, drop `ev` alone, SIGKILL the console |
| AC-5 | a pty test of `--take`: the old console's refused reconnect, its line and exit 4; the event log read |
| AC-6 | `crates/delphi-engine/tests/app_socket.rs`: two daemons in one scratch home, one in another; pair, connect, subscribe at B, revoke at A, next call and the stream at B |
| AC-7 | a unit test in `delphi-core` and one in `app/src-tauri/src/locate.rs` over the same fixture home, held equal by a shared expected list |
| AC-8 | a daemon-side recorder of `hello` params in `crates/delphi-engine/tests/daemon.rs` for the Rust callers; a `ui/test/` test of both UI connections |
| AC-9 | daemon tests of the admission table, one per row; a test hook that drops a claim reply; a `ui/test/` test that a seat refusal stops `keepAlive` and exits 4; a daemon restart test |
| AC-10 | (a) `presence.rs` unit tests; (b) `workspaces.rs` and `locate.rs` unit tests; (c) a TypeScript test of the card text |
| AC-11 | `app/test/` reduced-motion test of the title row and the list |
| AC-12 | `crates/delphi/tests/spawn_sites.rs` with the scan extended; a planted fifth site fails it |
| AC-13 | pure TypeScript tests of the list's order and words (`app/test/`); `crates/delphi/tests/app_grants.rs` passes untouched |
| AC-14 | daemon tests with a held-back request and a delayed close; concurrent take and claim from threads, run 100 times |
| AC-15 | a daemon test with an old-shaped `hello`; a console test against a stand-in daemon that replies without `seat` |
| AC-16 | unit tests of the selector on both sides over one fixture; the `sh -c` test |
| AC-17 | `app/test/` tests over a fixture of 70 folders and 10 presence files; a bridge test that tags and drops a late event |
| AC-18 | `crates/delphi-engine/tests/daemon.rs`: `seat_reclaimed_when_cmd_drops_before_ev_binds`, `seat_reclaimed_when_a_connection_drops_during_take`, `seat_rebinds_holder_on_generation_mismatch`; a pty test in `crates/delphi/tests/e2e.rs`, `console_survives_cmd_drop_at_start`, for the full-screen console |
| AC-19 | `crates/delphi-engine/tests/daemon.rs`: `fencing_commit_stalled_across_take`, with a test hook that holds a commit between its check and its write; run 100 times |
| AC-20 | `crates/delphi-engine/tests/daemon.rs`: (a) `driver_refused_on_app_socket`, (b) `driver_refused_on_host_socket`, (c) `driver_refused_on_relay_socket`, (d) `driver_refused_on_narrator_socket`; (e) `job_runner_sends_no_driver`, beside AC-8's recorder |

By hand, once, after S5: two scratch homes (`delphi init --home <tmp>`; never the real `~/.delphi`), daemons up in two workspaces, a third not running; the built app started with `DELPHI_HOME` set; the row read, the list opened, one card attached, the copy button used.

## 8. What is not verified

- **§2 item 3** (a second daemon takes over a live one's sockets) is read from the code, not reproduced. The first time it is run is 137 S2a's test (AC-1).
- **§2 item 7** (one key works at every daemon of a home) is read from the code. S3 is the first test.
- **Whether a forgotten console is common enough for `--take` to matter**, or whether operators run two consoles on purpose (a console per monitor). Nothing measures it. If they do, the seat is a cost. The refusal text names `--take` and the app.
- **The admission table (§3.2 item 3) was checked by one red-team seat only** (Claude, 2026-12-03; the Gemini seat was unavailable). Its findings are amendment 136-A1 (§12). No seat of another family has read the table.
- **Which requests count as "changes state"** for fencing (§3.2 item 6) is listed by kind, not by method name. S2 writes the method list and tests each (with 136-A1: §12.2 item 1).
- **Spec 137's final shape.** 137 is approved (revision 4, PR #939) but not built. If S2a does not lock by path, or §4.2 item 7's `started_from` values change, S1, AC-1 and AC-10 are re-cut (OD-1). Spec 137 is to add "the lock loser exits 4" to its §4.2 item 3 and AC-9; this text cites it already.

## 9. Decisions for the operator

The architect proposes whether a decision is reversible; the operator decides.

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | If spec 137 slice S2a has not merged when S1 is ready, build the plan's interim lock proof here (the descriptor's device and inode equal the path's, then `flock`, before `bind_private`)? | **No: wait for 137 S2a.** Spec 137 is approved (revision 4), and the interim check is thrown away once S2a locks by path. S1 needs only S2a, not S2b, so it does not wait on 137's probe P16. Build the interim check only if S2a has not merged within two weeks of this spec | proposed: yes | S1 |
| OD-2 | The app's list: its own scan in `locate.rs` (recommended), or the app runs `delphi workspaces --json`? | **Its own scan.** No new process start, and it matches how `discover` already works; the cost is a second copy held equal by a fixture (AC-7, AC-16) | proposed: yes | S4 |
| OD-3 | A Stop for idle workspaces in the list (plan D1)? | **No, not in this spec.** `delphi daemon stop` stays at the terminal; a Stop is a power for 138a's action table | proposed: yes | none |
| OD-4 | A `/workspace <name>` command in the console (plan D2)? | **No for now.** `delphi --workspace <name>` from the shell is enough | proposed: yes | none |
| OD-5 | Should the app reattach at start to the last workspace it used (plan D3, spec 130 §9 Q2)? | **Yes**, in S5: the list is there to fall back on when it is not running | proposed: yes | S5 (adds one AC if yes) |
| OD-6 | The `hello` field is named `driver` (this spec) rather than the plan's `interactive`, after the operator's "driver seat" | **`driver`**, so 138a can let the app claim the same seat by name | proposed: no (a protocol field) | S2 |
| OD-7 | The seat's owner model (`t_0005`): an instance id and generation shared by a console's connections, at most one bound per role (this spec), or the red-team's owner connection with bound companions? | **Instance and generation, one per role.** It needs no new message to bind a companion, and the one-per-role rule meets the red-team's concern that two connections could both drive. **Endorsed by the architect (help `t_0006`, 2026-12-01):** an owner connection would add companion binding and handling for losing the owner, for no clear gain. The decision stays the operator's | proposed: no (a protocol shape) | S2 |

## 10. Review

**Approved by the operator on 2026-12-01** ("yes both 137 ans 136 are approved"). The operator then asked for a Council review on the record ("get the council opinions on both").

### 10.1 Council `t_0005` (2026-12-01)

The record is `missions/2026-11-21-one-daemon-switcher/councils/004-review-spec-136-one-daemon-per-workspace.md`.
- Seats: architect on Claude; red-team on OpenAI. The strategist (Gemini) abstained with "Broken pipe".
- Both seats: PROCEED-WITH-CHANGES. Fix the driver seat before S2; S3, S4 and S6a may proceed.

Each finding and its change:

| # | Finding | Change |
| :-- | :-- | :-- |
| P0 1 | A console has two connections (`ui/src/main.tsx:76-83`; the plain console's reader, `chat.rs:708`), so the full-screen console could refuse itself | The seat belongs to a console instance and a generation, shared by its connections, at most one bound per role (§3.2 items 2 to 4); AC-4, OD-7 |
| P0 2 | `--take` relied on the notice; a stalled old console could commit a queued answer or clear the new seat on a late disconnect | One atomic change of generation: old connections closed, requests fenced at commit, stale disconnects ignored, logged (the client notice was later dropped, §10.3); open cards and turns stated (§3.2 items 5 to 7); AC-5, AC-14 |
| P0 3 | Reconnect before EOF, a lost claim reply, restart, and `rpc.ts` retrying forever | The admission table, bounded retry, a fresh claim after a confirmed restart, `--take` never replayed, and a terminal state that stops both connections and exits 4 (§3.2 items 3, 8, 9); AC-9 |
| P1 | AC-1 needs one owner; S1 must follow S2a and S2b; retest after rebasing | AC-1 cited from 137 AC-9 and closed by no slice; S1 depends on both; the second to land reruns the startup and `hello` tests (§5, §6) |
| P1 | AC-10 belongs to readers in three slices; AC-2's lock-loser file; absent or stale presence | AC-10 split into a, b, c; `core_main.rs` named; the "no details yet" form (§3.1 item 4; AC-2) |
| P1 | S5's copied `delphi daemon start` needs 137 S2b | gated on S2b, with spec 130's command until then; the cut line corrected (§3.6 item 2, §5) |
| P1 | Claim plumbing through the shared `connect_or_spawn`, `--take` through `launch_ui` and the fallback, exit 4 distinct from the fallback and the lock refusal | §3.2 items 1 and 10; AC-3 |
| P1 | Tests with both real consoles: either connection dropping, concurrent claim and take, stale disconnect, queued answer, restart, lost reply, version skew | §7 rows for AC-3, AC-4, AC-5, AC-9, AC-14, AC-15 |
| P1 | Version skew: old consoles omit `driver`; a new console must detect a reply without a seat | stated and tested: exclusivity is not guaranteed during an upgrade (§3.2 item 11; AC-15) |
| P1 | Names are not unique and copied commands can misparse | One quoted selector with `--home` when needed, no command for a workspace outside the home's folder (§3.3 items 2 and 4); AC-16. Checked: within one home `--workspace` always resolves to `<home>/workspaces/<name>` |
| P1 | One key per home may widen an existing key's reach; open streams after revoke | S3 stops for review if its test shows widening, named as a spec 130 amendment and an authority change (§3.5 item 1a, §4); open streams closed and tested (§3.5 item 2; AC-6) |
| P1 | List limits must not hide waiting work or show it idle; late events after a switch | `not checked`, the overflow line, and the event tag (§3.4 items 6 and 7); AC-17. The limits were checked: `locate.rs:163` (32 files) and `:168` (8 summaries) |
| note | Primary-interface readiness | Recorded as 138a and 138b work, not blocking (§3.7 item 4) |
| record | Draft metadata, empty `reviewed_by`, "137 draft" | Frontmatter, header, §8 and OD-1 updated |

### 10.2 Earlier reviews

- **The G1 Council (2026-11-21)** read the plan, not this text. Its changes are in §11. Its record (`missions/host-2cefcaabeb1e496a/councils/001-review-the-work-plan-for-one-daemon-per.md`) was never committed.
- **The control-plane Council (2026-11-22, another session's `t_0005`; record not committed)** moved `launch` out and gave the lock proof to spec 137. Spec 137 (revision 3 onward, the operator's parity posture) replaces that plan's §2 and §3 and places the lock proof in S2a.

### 10.3 Architect's refinements: help `t_0006` (2026-12-01)

The operator asked for one more pass from the architect as the spec was finalized ("consult [the architect] for any refinements as we finalize"; the operator named the architect by its theme name). The architect, through Delphi help `t_0006`, gave these refinements:

| # | Finding | Change |
| :-- | :-- | :-- |
| P0 1 | The console learns of a daemon restart only from the reply, so its old generation could be refused first | `driver` carries the last-seen daemon instance; on a mismatch the daemon ignores the generation and treats the hello as a fresh claim without `take` (§3.2 items 2, 3, 8; AC-9) |
| P0 2 | Closing connections and exiting 0 on a take also catches crashes, and conflicts with reconnect and with "displaced exits 4" | A closed connection always triggers a reconnect. A reconnect refused because the seat is held exits 4 and names the holder's terminal. No notice goes to the client; the daemon's log line stays. Both "held by this instance" rows replace an older connection of the same role (§3.2 items 3, 5, 8, 9; AC-5, AC-9) |
| P1 | References to spec 137 revision 4 | `started_from` is 137 §4.2 item 7, the 092 direct path item 8, readiness item 5 (item 4 is the attempt secret); the lock loser's exit 4 is cited from 137 §4.2 item 3 and AC-9 |
| P1 | App answers and non-driver console commands | They need no seat and are not fenced by generation. Card checks still apply, and only one answer commits (§3.2 item 11a, §3.7 item 3) |
| P2 | S1 needs only 137 S2a | It shows `started_from: unknown` until 137 S2b, so it does not wait on 137's probe P16 (header, §5, OD-1) |
| P2 | Pairing and grants are boundaries for agents that have only Delphi's tools | Stated in §3.5 item 4 and §4 |
| OD-7 | The owner model | The architect endorses instance plus generation, one connection per role; it stays the operator's decision (§9) |

### 10.4 Still needed

`t_0005`'s next step 3: a red-team seat checks §3.2 as amended, and its tests, against the P0 findings before S2 is built. S3, S4 and S6a do not wait for it. **Done 2026-12-03:** its findings are amendment 136-A1 (§12). Approved by the operator on 2026-12-03 ("approve and merge 961"); S2 is unblocked.

## 11. The G1 Council's changes, and where they are

| Question | Answer | Where |
| :-- | :-- | :-- |
| C1 workspace lock | accept the two-homes gap | §3.1 item 3 |
| C2 `--take` | in the first cut | §3.2 item 5, AC-5 |
| C3 dropped seat | free at once; reclaim; no timer | §3.2 items 4 and 8, AC-9 (reclaim is by instance and generation since `t_0005`) |
| C4 revoke across daemons | at the next call, because the record is read per call | §3.5 item 2, AC-6 |
| C5 `launch` at pairing | terminal only | moved to 138a |
| C6 signed launch challenge | keep it | moved to 138a |
| C7 where the launcher lives | in `delphi` | moved to 137 S2b (the starter) and 138a-12 |
| C8 callers the seat could break | name the senders, test each caller | §3.2 item 1, AC-8 |

Other findings applied: the lock is proved before any socket is bound (now 137 S2a, AC-1); a hand-started `__core` stays refused (§3.1 item 2); `started_from` is untrusted text (§3.1 item 5, AC-10); scope trimmed to lock, seat, list and key (§1.1); a cut line (§5).

Plan criteria, renumbered: plan AC-1, 2, 3, 4, 5, 6, 7 are AC-1 to AC-7 here; plan AC-12 is AC-8; AC-13 is AC-9; AC-14 is AC-10; AC-11 is AC-11; the first half of plan AC-10 is AC-12; AC-13 is new (the list, from the plan's §4.8). AC-14 to AC-17 were added after Council `t_0005` (§10.1). Plan AC-8, AC-9, AC-15 and the second half of AC-10 move to 138a-12.

## 12. Amendment 136-A1: driver-seat fixes from the red-team review

**Status: approved.** Approved by the operator on 2026-12-03 ("approve and merge 961"). Spec 136 stays approved, with its original `approved_by`. This section and every edit marked **136-A1 (approved)** above now bind S2, which is unblocked.

**Provenance:** red-team review of §3.2, 2026-12-03 (Claude seat with the red-team pack; the Gemini seat was unavailable). It is the check `t_0005` asked for (§10.4). Written into the spec by a builder agent on 2026-12-03; no Council has read it.

### 12.1 Findings changed in §3.2

| # | Finding | Change | Test |
| :-- | :-- | :-- | :-- |
| F1 | Self-lockout after a regrant. A console's `cmd` connection is granted, then drops before its `ev` connection binds. The seat is freed, `ev` is granted a raised generation, and `cmd`'s reconnect is refused `driver_seat_held` by its own instance; the console exits 4 | item 3: a row reclaims a free seat at the last generation for its last holder; the refusal row is narrowed to "held by another instance"; a generation mismatch on the holder's own instance is admitted and rebound. Item 4: a freed seat keeps its last holder | AC-18 |
| F2 | Fencing outrun by a take. Item 6 checks the generation "when it commits" but did not say under what lock, so a commit could pass its check and write after a take | item 6: the compare and the commit form one critical section with the take, under the seat lock or a read lock the take must exclude | AC-19 |
| F3 | The daemon did not say who may send `driver`. Item 1 limits the claim on the client side only; the job runner, `delphi mcp`, the relay and the app all use `connect_or_spawn` or their own sockets | item 2: `driver` and `take` are honoured only on a console-token connection; on any other scope they are refused with `driver_not_allowed`. The job runner holds a console token, so for it the rule stays client-side (AC-8) | AC-20, one row per caller |

**A note on F3.** The review named a "bridge token". There is none in the code: `Scope` in `crates/delphi-core/src/proto.rs` has `Console`, `Narrator`, `Relay`, `Host` and `App`, and the job runner attaches through `connect_or_spawn` with a console token (§2 item 6). The daemon-side rule therefore covers the app, `delphi mcp`, the relay and the narrator socket. The job runner, the short commands and `delphi run` remain distinguishable only by what they send.

### 12.2 Requirements for slice S2

These are not edits to §3.2; S2 meets them, and its pull request shows where.

1. **F4: which methods need the seat.** S2 names, by method, which requests need a connection bound to the seat: sending a turn, `/ratify`, settings, and any other method that drives. It also names which do not: the list of §3.2 item 11a, and card answers (which keep the card checks and the one-answer rule). A connection without `driver` that sends a seat-only method is refused `driver_seat_required`. The refusal is enforced once the version-skew window of §3.2 item 11 ends (when the daemon and every open console run the release that has the seat). Until then such a request is admitted as today. Tested per method in `crates/delphi-engine/tests/daemon.rs`.
2. **F5: no resend after a close.** A reconnect never resends a state-changing request that was sent before the connection closed. The console shows such a request as not sent, and the operator may send it again. Card ids are unique across daemon starts, so an answer meant for a card of an earlier daemon can never match a card of a later one. Tested by a `ui/test/` test of the reconnect path and a daemon test that a card id from before a restart is not found.
3. **F6: the daemon instance id.** The daemon's instance id (the `daemon` field of §3.2 item 2) is a fresh random id made at each start, as today (`random_token`, `crates/delphi-core/src/server.rs:413`). It is distinct from spec 137's start-attempt secret (137 §4.2 item 4) and is never a credential: it is sent in replies and compared, and it authorizes nothing. A test asserts that it differs between two starts and from the attempt secret.

### 12.3 Authority

136-A1 adds no authority. F1 changes which of a console's own reconnects are admitted; F2 orders commits against takes; F3 and F4 add refusals; F5 removes a resend; F6 constrains an existing id. All stay coordination rules under 137 §2 (§3.2 item 12).

## 13. Amendment 136-A2 (2026-12-13): the seat is a console's only

**Status: approved** by the operator on 2026-12-13 (PR #1187), in their words: "1186 and 1187 are approved, merge them." The design's cross-family read (t_0001) is folded into `specs/138a` §13; a read of this text was attempted and did not run (a socket timeout), so the approval stands on the operator's words. Asked for by the operator on 2026-12-13 in a live review of the app with the architect; written by the architect in the host session that holds the operator's turn. Spec 136 keeps its approval, and so does §12. It is the other half of the amendment in `specs/138a` §13, which removes the seat from the app. The operator's words: "the "drive/release" and general overall connectivity introduces a lot of friction and not a lot of gain [...] a user generally wouldn't think that when they have a half dozen sessions or threads in claude code all talking to delphi that they'd need exclusivity because they're suddenly working in an app." Under `specs/153` it needs a cross-family read before approval; the design's read (t_0001, 2026-12-13, verdict *changes*) is folded into `specs/138a` §13.9.

### 13.1 The change

§3.2 item 12 stands: the seat guards against confusion between consoles and is not a security boundary. This amendment follows from it:

1. **Only console instances hold or contend for the seat.** 136-A1 F3 (§3.2 item 2) applies to the app socket for every key, as first written: a `hello` on the app socket carrying `driver` or `take` is refused `driver_not_allowed`, `control` or not. The change 138a §2.5 made to F3 is withdrawn.
2. **AC-20(a) returns** to refusing `driver` on the app socket, for every key.
3. **F4's seat-required list (§12.2 item 1, `seat::SEAT_ONLY` and `seat::FENCED`)** holds no `app.*` method. App turns are ordered per mission by `specs/138a` §13 §13.2 item 2, not by the seat's generation.
4. **§3.2 item 4 and item 5** no longer name the app as a holder or a taker: a console refused because "the desktop app is driving" cannot happen, and the app has no "Take over".
5. **A console holding the seat does not refuse the app**, and the app never makes a console use `--take`. A turn the app sends while a console drives is shown on that console as one line (`specs/138a` §13 §13.2 item 4).

Nothing else in §3.2 changes. A console keeps the seat against other consoles until spec 146 retires the full-screen console; whether `delphi chat` keeps a seat is left to spec 146.

### 13.2 Authority

136-A2 adds no authority. It removes a coordination rule from one client (the app) and restores a refusal (F3) for it. The app's turns keep every check `task.submit` has, and their order is kept by `specs/138a` §13.

### 13.3 Acceptance criteria and slice

AC-20(a) as restored above. The code change is part of slice D3 of `specs/138a` (§13.8 there): `seat.rs`'s lists, `server.rs`'s refusal, the test `driver_refused_on_app_socket` returned to refusing every key. No slice of its own.

### 13.4 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Keep the app in the seat, claimed silently | the app claims on send without showing it | still refuses the app while a console drives; exclusivity with no protection |
| Remove the seat for consoles too | no seat anywhere | out of scope; the full-screen console is frozen (spec 146) and its seat logic is built and tested |

Simpler alternative considered: removing the seat everywhere; rejected above.
