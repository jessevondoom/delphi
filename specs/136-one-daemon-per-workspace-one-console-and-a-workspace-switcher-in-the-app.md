---
id: spec-136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app
title: "136: One daemon per workspace, one console, and a workspace switcher in the app"
author: architect
timestamp: 2026-12-01T06:46:07Z
status: draft
reviewed_by: []   # the G1 Council (2026-11-21, §11) read the plan, not this text; its record is not committed, so it is not cited here
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the facts of §2 are read from the code at main 9712d1d4; the per-home key (§3.5) is read, not tested
source_mission: 2026-11-21-one-daemon-switcher
tags: [spec, daemon, console, app, switcher, driver-seat, workspaces]
---

# Spec 136: One daemon per workspace, one console, and a workspace switcher in the app

> **Status: draft.** Written from the work plan `missions/2026-11-21-one-daemon-switcher/work-plan.md` (PR #843, merged), with the G1 Council's changes folded in (§11). It also takes three changes from the control-plane plan (PR #878, `missions/2026-11-22-app-control-plane/design.md`). Spec 137 revision 3 (PR #939, draft, `specs/137-parity-with-the-host-agent-…`; not on main yet, so it is not linked) replaces that plan's §2 and §3. This text follows 137 revision 3:
> - **`launch` is not in this spec.** Starting a workspace from the app is slice 138a-12 of spec 138a, through spec 137's `delphi daemon start` starter. The plan's slice S6b and its criteria (plan AC-8, AC-9, AC-15, the second half of AC-10) move there.
> - **The lock proof is spec 137's.** Slice S2a makes the daemon take its own lock by path and signal readiness with an attempt id; this is plan 136 S1's lock proof. Slice S2b adds `delphi daemon start` (through launchd, `systemd --user` or `setsid`) and makes every start path go through it. 137 §4.2 item 6 writes `started_from`. This spec keeps the criterion (AC-1) and only what 137 does not cover: the words a refusal prints, and how `started_from` is read.
> - **The console seat is a driver seat.** In this spec only a terminal console holds it. Spec 138a may let the app hold it later, under the same rules.
> - **Posture.** Under 137 §2 ("parity with the host agent"), every local check in this spec is a confirmation or a coordination rule. None of them defends against a local agent: the one-daemon lock, the driver seat, the console-only rule and the per-home key check are all in that class.
>
> **Amends, on approval:** [`specs/130`](130-the-desktop-app-finds-every-daemon-and-says-what-each-is-doing.md) §1.1 (second bullet), §3.1, §3.2 (after S3 passes), §4 items 3, 5 (the start command becomes `delphi daemon start`), 6 and 8, and AC-9; [`specs/111`](111-the-desktop-app-a-read-only-window-on-the-daemon.md) §2 item 6 (wording only).
>
> **Depends on:** spec 137 (draft, revision 3): slice S2a for AC-1, slices S2a and S2b and §4.2 item 6 for S1, and §5.3 for the "start it" command.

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
- **The lock mechanism itself, `delphi daemon start`, writing `started_from`.** Spec 137 slices S2a and S2b and §4.2 item 6.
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

1. **The lock (spec 137 slice S2a).** The daemon takes `<run>/<h>.lock` itself, by path, before it touches a socket, and exits with code 4 if another process holds it. It signals readiness through its socket and presence file, carrying the start attempt's id (137 §4.2 items 3 and 4). This replaces `--lock-fd` and closes §2 item 3: a daemon that cannot lock never reaches `bind_private`, so it never removes a live daemon's sockets or presence file. AC-1 states the result; 137 S2a builds and tests it. Every start path goes through `delphi daemon start` (137 S2b); spec 092 authorized runs keep the direct path (137 §4.2 item 7). If S2a slips, OD-1 decides whether this spec builds the plan's interim check (the descriptor's device and inode equal the path's, then `flock`).
2. **A hand-started `__core`** takes the lock by path like any other daemon (after 137 S2a), so it is refused while a daemon runs. Before S2a it is refused because it has no `--lock-fd` (§2 item 3).
2a. **What the lock is.** It is a coordination rule: two daemons must not race for one workspace's sockets. Under 137 §2 it is not a defence against a local agent, which runs as the operator and can stop or replace the daemon in other ways.
3. **The two-homes gap is accepted** (G1 C1). A lock inside the workspace would be a file agents can write, and the case needs one path under two homes. Revisit if it is seen.
4. **One message.** A daemon refused by the lock, and a launcher that finds a daemon it cannot attach to (no terminal, `run.rs:522`; a grant run, `spawn.rs:197`), print one paragraph from one function, and exit non-zero:

   `Delphi is already running for workspace "research" (pid 4121, since 09:14, started by launchd). Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research.`

   The facts come from the presence file. A grant run keeps its own first clause ("an authorized run needs a daemon of its own") and adds the rest.
5. **`started_from` is untrusted display text** (G1). Spec 137 §4.2 item 6 writes it as one of `launchd`, `systemd`, `setsid` or `direct-authorized`; a daemon from before 137 shows `unknown`. A reader shows any other value as `unknown`. Every reader (this message, `delphi workspaces`, the app's card) cuts it to 64 characters, drops control characters, and never uses it as anything but text. It holds no secret; spec 130 AC-2's key scan still holds.

### 3.2 One driver seat per workspace

The seat belongs to whoever types into the workspace (operator, 2026-11-21). In this spec only a terminal console can hold it. Nothing below assumes a terminal except the console's own entry points.

1. **Who claims it.** Exactly two senders: the full-screen console (`ui/src/rpc.ts` `attachAsConsole`) and the plain and inline console (`chat::connect`, `chat.rs:689`). Nothing else: not `launch_ui`'s own connection (`chat.rs:1022`), not `delphi run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status|stop|restart`, the job runner (`bridge_cmd.rs:437`), `delphi mcp`, the relay, `delphi status`, hooks, or the app. A host plugin session is never refused because a console is open. A test per caller asserts this (AC-8; G1 C8).
2. **How.** `hello` on the console socket gains an optional `driver` object: `{"tty": "<name>", "reclaim": "<seat id>"?, "take": true?}`. The daemon keeps one seat: `{seat_id, pid, tty, since}`, with `pid` from the peer credentials and `tty` cut to 32 characters, control characters dropped. A `hello` without `driver` is admitted as today. No new socket, no new scope, no new token.
3. **Refused.** A `driver` hello while the seat is held returns a new error `driver_seat_held` with `{pid, tty, since}`. The console prints this and exits with code 4, before drawing a screen:

   `A console is already open for "research" on ttys003 (since 09:14). Use that one, or take it over here with: delphi --workspace research --take. To watch without typing, use the desktop app.`
4. **`--take`** (G1 C2, in the first cut). `delphi` and `delphi chat` gain `--take`. The daemon sends the holder a `driver.taken {by_tty}` notification and frees the seat; the old console prints `taken over from ttys007` and exits with code 0; the new one gets the seat. `--take` needs a console token, so a terminal, as attaching already does. Without it a console left open in a forgotten window would lock the operator out.
5. **Freed at once** when its connection closes; a crash closes it (G1 C3). No hold timer.
6. **Reclaim by seat id** (G1 C3). The reply to a granted claim carries `seat_id` (16 random bytes, hex). The daemon remembers the last id it granted. A reconnecting console sends `reclaim`: if the seat is free and the id is the last one granted, it gets the seat back. If another console claimed the seat since, the reconnect is refused with `driver_seat_held` (or `driver_seat_lost` when the seat is free again) and prints item 3. A daemon restart forgets ids, so after a restart the first claim wins. The Ink UI's reconnect (`ui/src/rpc.ts`, `reconnected`) is the main user of this.
7. **What this rule is.** It guards against confusion, and it is not a security boundary. Under 137 §2 it is a confirmation and coordination rule, not a defence against a local agent. Any process running as the operator, a host agent included, can attach and leave `driver` out, or use `--take`. The same is true of the console-only rule: a console token needs a terminal (`server.rs:721`), but that check confirms intent and stops no agent. Authority is unchanged (spec 093; GOVERNANCE §5.4, which spec 137 §3 proposes to amend).

### 3.3 Names, not ids

1. **The key is the hash; the label is the name**: the workspace folder's base name, as the presence file already writes it (`crates/delphi-core/src/presence.rs:51`). Nothing is keyed by name.
2. **Two workspaces with one name** show the name and, under it, the shortened path. The title row shows `delphi · ~/work/delphi` only when the name is shared.
3. **A renamed folder is a new workspace** (a new hash). Its old history stays where it was. No user-chosen display names.

### 3.4 The list of workspaces

1. **Two sources, merged by hash.** Running daemons from spec 130's `discover`, unchanged. Workspaces that are not running from a scan of `<home>/workspaces/*`: at most 64 entries in name order, directories only, owned by the operator, not symbolic links, holding a regular `config.toml` (§2 item 12). The scan reads names and file types, never contents. A workspace started by path outside `<home>/workspaces/` is listed while it runs (it has a presence file) and drops off when it stops. No remembered list.
2. **States** are spec 130's (`working`, `idle`, `needs you`, `stopped`, `older daemon`) plus **`not running`**: a workspace with no daemon and no stale presence file.
3. **A terminal equivalent.** `delphi workspaces [--json] [--home <dir>]` prints the same list: name, state, path, version, needs-you count, and `started_from` (bounded). The app never knows something the terminal cannot show.
4. **Where the scan lives.** The app and `delphi` share no code (`app/src-tauri/src/key.rs`, the test vector's comment). The scan is written twice, as `discover` already is: in `delphi-core` for the command, and in the app's `locate.rs` beside `discover`. One fixture home (a symbolic link, a file, a folder without `config.toml`, a folder owned by another user where the test can make one, 65 folders) is held equal by a test on each side (AC-7). OD-2 offers the alternative.
5. **Amends** spec 130 §3.1 (one read outside the run folder: the directory entries of `<home>/workspaces/`) and §4 item 8 (the bridge gains one read, `workspaces`; it starts no process).

### 3.5 One app key per home

1. **Prove it, then correct the spec.** §2 item 7 says the daemon side is already per home. Slice S3 adds an engine test: pair a key at daemon A; connect to daemon B of another workspace in the same home and get a signed session with the same grants; a key from another home is refused. If it passes, spec 130 §3.2's sentence is corrected and nothing else changes. If it fails, the fix is in the handshake's key lookup, not the signature: binding the socket and instance is what stops a recorded exchange being replayed at another daemon, and it stays.
2. **What it means.** A grant given at any terminal of the home applies at every workspace of the home. `delphi app revoke` at any of them ends the key everywhere: the daemon that runs the revoke closes its own connections, and every other daemon refuses the key at its next call, because the record is read on each call (G1 C4). S3's test checks the next-call rule.
3. **The app's key store** is the file (§2 item 7). Nothing changes there.
4. **What the key check is.** Pairing guards against a mistake, such as an unpaired copy of the app acting. Under 137 §2 item 3 it does not stop a local agent, which can read the key file as the operator can (spec 120 §12 item 3 already says so). The key check matters most for the channels that reach beyond this machine, and they are not changed here.

### 3.6 The title row and the list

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
2. A `not running` card shows `delphi daemon start --workspace <name>` (spec 137 §5.3) with a copy button, and no button that starts a process. (138a-12 adds Start.) The empty state of spec 130 §4 item 5 shows the same command.
3. The dot is green when attached and paired, hollow when attached read-only, grey while reconnecting.
4. The list opens with one workspace too, so the name is always a button (amends spec 130 §4 item 6, "plain text with one daemon").
5. Keyboard: the name is focusable; Enter opens; arrows move; Enter attaches; Escape closes.
6. Motion: under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1` nothing in the row or the list animates, and no spinner is shown.

### 3.7 The app does more without the console doing less

1. **The app reads across workspaces; the console acts in one.** The list, the states and the needs-you counts are the app's reach. Typing to agents, answering cards, governed edits, merges, settings, pairing approvals and grant changes stay at a terminal in this spec.
2. **Every app action has a terminal equivalent**: `delphi workspaces`, `delphi daemon start --workspace <name>`, `delphi --workspace <name>` (attach), `delphi daemon stop`.
3. **The app never takes the driver seat in this spec.** It attaches on the narrator or app socket, so an open app never blocks a console and a console never blocks the app.

### 3.8 The spawn-site gate covers the app (S6a)

`spawn_sites.rs` scans `app/src-tauri/` as well as `crates/`. `spawn_sites.toml` lists the four sites already there (§2 item 10), each with what it starts. Spec 130 §1.1 and AC-9 and spec 111 §2 item 6 are corrected in words to say what is true: the app starts `delphi daemon where` and the system's `open` or `xdg-open`, and nothing else. No site is added. Both files are gate paths: the operator merges at a terminal (spec 094). Spec 137 S2b also edits `spawn_sites.toml`, for the starter's backends. Whichever of the two lands second rebases. 138a-12 adds the app's launcher site later.

## 4. Authority

This spec adds no authority. It follows spec 137 §2 (parity with the host agent). Every check it adds or relies on confirms intent or coordinates clients: the lock, the driver seat, the console-only rule, the per-home key and the workspace scan's owner check. None of them is a defence against a local agent running as the operator, and no slice may describe one that way. Slice by slice:

- **S1** changes words and reads a bounded display field. The lock that S1's words describe belongs to 137 S2a.
- **S2** adds a refusal (the seat) and a hand-over (`--take`) between consoles that each already hold a console token. It grants nothing: `--take` needs a console token, as attaching does. It is a coordination rule, not a boundary (§3.2 item 7).
- **S3** is a test and a correction of spec text. If the test passes, nothing changes in code. If it fails, the key lookup is changed to match the operator's decision Q3 (one key per home, 2026-11-21): a key then reaches daemons of its own home it did not reach before, with the grants the operator gave it at a terminal, and no more. That widening is the operator's decision, recorded here; the signature, the grants table and `app_grants.toml` are unchanged.
- **S4** reads directory entries under `<home>/workspaces/`: names and file types only, bounded, no symbolic links, owner checked. It reads no file's contents.
- **S5** draws the list. The app gains no method and no grant; `app_grants.toml` is unchanged; no button starts a process or answers a card.
- **S6a** lists process-start sites that already exist and corrects spec text. It adds none.

What stays out: `launch`, the app answering anything, the app holding the driver seat. Each is spec 138a's.

## 5. Slices

S0 is this spec. Hours are estimates, not measurements.

| Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | (the spec) | this file; `compiled/`; tracker | (docs) | none | the operator's approval |
| S3 | AC-6 | `crates/delphi-engine/tests/app_socket.rs`; spec 130 §3.2 text | 60-150 | S0 | none |
| S1 | AC-2, AC-10 | `crates/delphi-core/src/presence.rs` (the reader and the message), `spawn.rs`, `crates/delphi/src/run.rs`, `chat.rs` | 100-180 | S0, 137 S2a, S2b | spec 137's approval; OD-1 |
| S4 | AC-7 | new `crates/delphi-core/src/workspaces.rs`; `crates/delphi/src/main.rs` (`CMDS`, `workspaces`); `docs/reference/`; `app/src-tauri/src/locate.rs`, `lib.rs` (the `workspaces` read) | 250-350 | S0 | OD-2 |
| S2 | AC-3, AC-4, AC-5, AC-8, AC-9 | `crates/delphi-core/src/server.rs`, `proto.rs` (`driver_seat_held`, `driver_seat_lost`), `crates/delphi/src/chat.rs`, `main.rs` (`--take`), `ui/src/rpc.ts` and the refusal screen; tests in `crates/delphi-engine/tests/daemon.rs`, `crates/delphi/tests/e2e.rs` (pty) | 350-500 | S0 | none |
| S5 | AC-11, AC-13 | `app/src/App.tsx`, `daemons.ts`, `requests.ts`, `app/test/` | 200-300 | S4 | none |
| S6a | AC-12 | `crates/delphi/tests/spawn_sites.rs`, `spawn_sites.toml`; specs 111 and 130 text | 60-120 | S0 | none (gate file: the operator merges at a terminal) |

S2 is over the 300-line guide because each caller gets its own test (AC-8) and the seat's pty tests are long. Splitting it would leave a seat with no `--take`, which G1 refused.

| Slice | Hours |
| :-- | --: |
| S0 | 3-4 |
| S3 | 2-4 (more if the test fails) |
| S1 | 2-4 |
| S4 | 4-6 |
| S2 | 10-16 |
| S5 | 6-10 |
| S6a | 2-3 |
| **Total** | **29-47** |

**Order.** After S0: S3 first (it settles §2 item 7, read from code only). S4, S2 and S6a can run beside it. S1 waits for 137 S2a and S2b. S5 waits for S4. S2 and 137 S2a both touch the daemon's start, readiness and `hello`, and whichever lands second rebases. S6a and 137 S2b both edit `spawn_sites.toml`.

**Cut line.** S3, S4 and S5 deliver the list and the per-home key on their own. S1 and S2 deliver one daemon and one console. None of them blocks another across the line, and none adds authority.

**Moved out** (for 138a-12): the `launch` grant and its table entry, `delphi app launch`, the signing domain, the per-key limit, the bridge command and the Start button; the plan's G2 red-team pass goes with them.

## 6. Acceptance criteria

1. **AC-1:** a daemon started while another daemon of the same workspace runs exits with code 4 before binding any socket, and the first daemon's sockets still answer (start one, start a second by hand, probe the first). *Built and tested in 137 S2a (its AC-9); the test is named `specs/136 AC-1` there as well.*
2. **AC-2:** a launcher that finds a running daemon it cannot attach to (no terminal; a grant run) prints §3.1 item 4's paragraph, with the pid, the start time and `started_from` from the presence file, and exits non-zero. A daemon refused by the lock prints the same paragraph to its log.
3. **AC-3:** a second driving console is refused with `driver_seat_held`, prints §3.2 item 3, and exits with code 4 without drawing a screen. While a console holds the seat, `delphi pages`, `delphi decisions`, `delphi daemon status`, `delphi mcp`, `delphi status`, `delphi run`, a job through `bridge_cmd::with_daemon` and the app all attach.
4. **AC-4:** a console killed with SIGKILL frees the seat; the next console gets it.
5. **AC-5:** `--take` moves the seat; the old console prints the line naming the new terminal and exits with code 0; the new one drives.
6. **AC-6:** a key paired at daemon A opens a signed session at daemon B of the same home with the same grants; a key of another home is refused; after `delphi app revoke` at A, B refuses the key's next call.
7. **AC-7:** `delphi workspaces` and the app's `workspaces` read list running daemons and the scan of `<home>/workspaces/` merged by hash. A symbolic link, a file, a folder without `config.toml`, a folder owned by another user and a 65th entry are skipped. Both sides give the same list for the same fixture home.
8. **AC-8:** a test per caller: only `attachAsConsole` in `ui/src/rpc.ts` and `chat::connect` send `driver`. `launch_ui`'s own connection, `run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status|stop|restart`, the job runner, `mcp`, the relay and the app do not.
9. **AC-9:** a reconnect presenting the last granted seat id reclaims a free seat; one presenting an id after another console claimed the seat is refused.
10. **AC-10:** every reader (the message, `delphi workspaces`, the app's card) shows `started_from` as one of `launchd`, `systemd`, `setsid`, `direct-authorized` or `unknown`. A missing value, one outside that list, one longer than 64 characters, or one holding control characters is shown as `unknown`.
11. **AC-11:** under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, nothing in the title row or the list animates.
12. **AC-12:** the spawn-site gate scans `app/src-tauri/` and `spawn_sites.toml` lists exactly its four sites; adding a fifth fails the test.
13. **AC-13:** the list: `needs you` sorts first and offers no answer; the name is a button with one workspace; a shared name shows the path; a `not running` card offers `delphi daemon start --workspace <name>` with a copy button, and nothing that starts a process; `app_grants.toml` is unchanged.

## 7. Verification plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1 | spec 137 slice S2a's engine test (its AC-9, two concurrent starts), named `specs/136 AC-1` (beside `crates/delphi-engine/tests/daemon.rs`) |
| AC-2 | a unit test of the message function over fixture presence files; an e2e test of `delphi run` with no terminal against a running daemon |
| AC-3 | a pty test in `crates/delphi/tests/e2e.rs`: two consoles, the second refused with the words and code 4; then each listed client attaches while the seat is held (`crates/delphi-engine/tests/daemon.rs` for the daemon side) |
| AC-4 | a pty test: SIGKILL the holder, start another, it drives |
| AC-5 | a pty test: `--take` from a second pty; the first prints the line and exits 0 |
| AC-6 | `crates/delphi-engine/tests/app_socket.rs`: two daemons in one scratch home, one in another; pair, connect, revoke, next call |
| AC-7 | a unit test in `delphi-core` and one in `app/src-tauri/src/locate.rs` over the same fixture home, held equal by a shared expected list |
| AC-8 | a test per caller: a daemon-side recorder of `hello` params in `crates/delphi-engine/tests/daemon.rs` for the Rust callers; a `ui/test/` test of `attachAsConsole` |
| AC-9 | a daemon test: claim, drop, reclaim with the id; claim, drop, a second claim, reclaim with the old id refused |
| AC-10 | unit tests of the reader in `presence.rs` and in the app's `locate.rs`; a TypeScript test of the card text |
| AC-11 | `app/test/` reduced-motion test of the title row and the list |
| AC-12 | `crates/delphi/tests/spawn_sites.rs` with the scan extended; a planted fifth site fails it |
| AC-13 | pure TypeScript tests of the list's order and words (`app/test/`); `crates/delphi/tests/app_grants.rs` passes untouched |

By hand, once, after S5: two scratch homes (`delphi init --home <tmp>`; never the real `~/.delphi`), daemons up in two workspaces, a third not running; the built app started with `DELPHI_HOME` set; the row read, the list opened, one card attached, the copy button used.

## 8. What is not verified

- **§2 item 3** (a second daemon takes over a live one's sockets) is read from the code, not reproduced. The first time it is run is 137 S2a's test (AC-1).
- **§2 item 7** (one key works at every daemon of a home) is read from the code. S3 is the first test.
- **Whether a forgotten console is common enough for `--take` to matter**, or whether operators run two consoles on purpose (a console per monitor). Nothing measures it. If they do, the seat is a cost; the refusal text names `--take` and the app.
- **The Ink UI's reconnect timing.** Reclaim (§3.2 item 6) assumes the UI reconnects with its seat id before another console claims. Not observed.
- **Spec 137's final shape.** 137 is a draft (revision 3, PR #939) and not approved. If S2a does not lock by path, or §4.2 item 6's `started_from` values change, S1, AC-1 and AC-10 are re-cut (OD-1).
- **No red-team seat has read the design.** G1's red-team (Gemini, agy) gave an empty answer. This spec adds no authority, so GOVERNANCE §1.3's review is the operator's call (§10).

## 9. Decisions for the operator

The architect proposes whether a decision is reversible; the operator decides.

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | If spec 137 slice S2a has not merged when S2 is ready, build the plan's interim lock proof here (device and inode equal the path's, `flock`, before `bind_private`)? | **No: wait for 137 S2a.** The interim check is thrown away when S2a locks by path. Build it only if 137 is not approved within two weeks of this spec | proposed: yes | S1, AC-1 |
| OD-2 | The app's list: its own scan in `locate.rs` (recommended), or the app runs `delphi workspaces --json`? | **Its own scan.** No new process start, and it matches how `discover` already works; the cost is a second copy held equal by a fixture (AC-7) | proposed: yes | S4 |
| OD-3 | A Stop for idle workspaces in the list (plan D1)? | **No, not in this spec.** `delphi daemon stop` stays at the terminal; a Stop is a power for 138a's action table | proposed: yes | none |
| OD-4 | A `/workspace <name>` command in the console (plan D2)? | **No for now.** `delphi --workspace <name>` from the shell is enough | proposed: yes | none |
| OD-5 | Should the app reattach at start to the last workspace it used (plan D3, spec 130 §9 Q2)? | **Yes**, in S5: the list is there to fall back on when it is not running | proposed: yes | S5 (adds one AC if yes) |
| OD-6 | The `hello` field is named `driver` (this spec) rather than the plan's `interactive`, after the operator's "driver seat" | **`driver`**, so 138a can let the app claim the same seat by name | proposed: no (a protocol field) | S2 |

## 10. Review

- **G1 Council (2026-11-21)** read the plan, not this text: PROCEED-WITH-CHANGES from the architect and strategist seats; the red-team seat abstained. Its changes are in §11. The record (`missions/host-2cefcaabeb1e496a/councils/001-review-the-work-plan-for-one-daemon-per.md`) was never committed, so `reviewed_by` stays empty.
- **The control-plane Council (t_0005, 2026-11-22)** moved `launch` out and gave the lock proof to spec 137. Spec 137 revision 3 (2026-12-01, the operator's parity posture) replaces that plan's §2 and §3 and places the lock proof in S2a. This text follows revision 3.
- **Still needed:** the operator's approval. A red-team pass on this text is not asked for, since it adds no authority; the red-team pass on `launch` (the plan's G2) moves to 138a.

## 11. The G1 Council's changes, and where they are

| Question | Answer | Where |
| :-- | :-- | :-- |
| C1 workspace lock | accept the two-homes gap | §3.1 item 3 |
| C2 `--take` | in the first cut | §3.2 item 4, AC-5 |
| C3 dropped seat | free at once; reclaim by seat id; no timer | §3.2 items 5 and 6, AC-9 |
| C4 revoke across daemons | at the next call, because the record is read per call | §3.5 item 2, AC-6 |
| C5 `launch` at pairing | terminal only | moved to 138a |
| C6 signed launch challenge | keep it | moved to 138a |
| C7 where the launcher lives | in `delphi` | moved to 137 S2b (the starter) and 138a-12 |
| C8 callers the seat could break | name the senders, test each caller | §3.2 item 1, AC-8 |

Other findings applied: the lock is proved before any socket is bound (now 137 S2a, AC-1); a hand-started `__core` stays refused (§3.1 item 2); `started_from` is untrusted text (§3.1 item 5, AC-10); scope trimmed to lock, seat, list and key (§1.1); a cut line (§5).

Plan criteria, renumbered: plan AC-1, 2, 3, 4, 5, 6, 7 are AC-1 to AC-7 here; plan AC-12 is AC-8; AC-13 is AC-9; AC-14 is AC-10; AC-11 is AC-11; the first half of plan AC-10 is AC-12; AC-13 is new (the list, from the plan's §4.8). Plan AC-8, AC-9, AC-15 and the second half of AC-10 move to 138a-12.
