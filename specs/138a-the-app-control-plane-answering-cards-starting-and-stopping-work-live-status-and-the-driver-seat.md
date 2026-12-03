---
id: spec-138a-the-app-control-plane-answering-cards-starting-and-stopping-work-live-status-and-the-driver-seat
title: "138a: The app control plane: answering cards, starting and stopping work, live status, and the driver seat"
author: architect
timestamp: "2026-12-03T00:00:00Z"
status: draft   # a proposal for the operator's approval; nothing here may be built until the operator approves it
reviewed_by: []   # architect and red-team seat reviews folded in 2026-12-03 (section 11); the Council or Panel section 11 asks for is not held (OD-8)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the design reads the code on main at 23c56d50 (section 6); the event channel's behaviour with a hidden window is not observed (spike X1); OS notifications from the unsigned app (X2) moved to 138b
source_mission: 2026-11-22-app-control-plane
tags: [spec, app, control-plane, approvals, driver-seat, grants, parity]
---

# Spec 138a: The app control plane

> **Status: draft**, for the operator's approval. Re-drafted under the parity posture of [`specs/137`](137-parity-with-the-host-agent-no-local-defence-beyond-it-a-clean-daemon-environment-and-a-service-manager-start.md) §2 and GOVERNANCE §5.4 as amended and §5.13. It replaces sections 2.8 and 5.3 of the control-plane plan (`missions/2026-11-22-app-control-plane/design.md`, PR #878): no action-class table, no arming, no daemon dialogs, no dialog probes, no merge classifier in this spec.
> **Builds on (on main):** spec 120 (the app key, its grants and the gate file), spec 130 and spec 120 §13.1 (discovery, pairing by code), 136 S3 and S4 (one key per home, `delphi workspaces`), 137 K (answers bound to workspace, card, exact action and expiry), 137 S1 (a clean daemon environment), 137 B and C (the broker boundary, queued tasks keep their taint).
> **Waits on (not yet on main):** 136 S2 (the driver seat), with spec 136's amendment A1 (PR #961, called 136/A1 below) merged, for slices D1 and D2; 137 S2a, then 137 S2b (`delphi daemon start`), for slice W1. 136 S5 (the list), which W1 also needs, is merged (#963).
> **Amends, when approved:** spec 120 §2 item 5 and AC-1 (pairing by `delphi app` also gives `answer` and `control`, OD-1), spec 120 §4.2 rule 2 and AC-8 (a key holding `answer` may answer a card), spec 120 §5's table (`answer` is built; `control` is added), spec 136 §3.7 item 3 (the app may hold the driver seat), spec 136 §3.2 item 5 (`take` may come from the app's "Take over" button), 136/A1 F3 and AC-20(a) (`driver` and `take` are honoured on the app socket for a key holding `control`; refused `driver_not_allowed` otherwise), spec 136 OD-3 (a Stop for a workspace, in the app), spec 130 §4 item 2 ("answer it in the console"), 137 §5.2 (the typed-lesson composer moved to 138b).
> **Leaves for spec 138b:** section 10.

---

## 1. Scope and objectives

The operator's goal (2026-11-21): the desktop app becomes Delphi's primary human interface. It answers approval cards, Red ones included; it starts and stops work; it shows what agents are doing. Never a signed Mac app.

Today (main, 23c56d50) the app reads. It attaches on the app socket with a key, and holds at most four grants: `read`, `request` (four research and page requests), `update` and `jobs` (`crates/delphi/tests/app_grants.toml`). It shows that a card waits and cannot answer it (spec 120 §4.2 rule 2). It cannot cancel a task, stop or start a daemon, or send a turn to an agent; each is a terminal command.

Since 2026-12-01 the charter allows more. GOVERNANCE §5.4 names "a desktop app paired with this daemon, running on this machine as the operator's own OS user" as a place a destructive action is approved. §5.13 says a local check stricter than the operator's own reach adds friction without security. Spec 137 slice K bound every answer to its workspace, card, exact action and expiry.

This spec gives the app the minimum that makes it a control plane:

1. **Answer cards** (`answer` grant): any card the console may answer, with one click, through the same bound check (section 2.2).
2. **Stop work** (`control` grant): cancel a task, or stop a workspace's daemon (section 2.3).
3. **Live status**: every task of the attached workspace and its state, and needs-you for every running workspace (section 2.4).
4. **Drive**: the app holds spec 136's driver seat and sends a turn to an agent, under the same seat rules as a console (section 2.5).
5. **Start a workspace** from the app through spec 137's starter (section 2.6).
6. **Friction counts**, from the event log, so the cost of the posture shows (section 2.7; 137 §10).

### 1.1 Non-goals

- **No local defence beyond the host agent's** (137 §2 item 1). Nothing here arms a session, shows a daemon dialog, or asks for a typed code before an answer.
- **No new remote channel.** The app talks to a daemon on this machine, as the operator's OS user, over the app socket (spec 120 §3). Off-machine answers stay relay answers under GOVERNANCE §5.10, unchanged.
- **No console token for the app** (spec 120 §1.1 unchanged). The app acts only through methods its key's grants list.
- **No settings, curation, review, merge classifier, lesson composer, batch accept, undo history or notifications.** Section 10 lists them for 138b.
- **No Apple code signing or notarization**, and none proposed.

### 1.2 Simpler alternative considered

- **Alternative:** a button in the app that opens a terminal with `delphi --workspace <name>`, and nothing else; every act stays at the console.
- **Why rejected:** it keeps the terminal as the interface, which is the friction the operator named (plan §1: "human operators will eventually choose the easier path"). Opening a terminal from the app is itself a new process-start site, and a card can time out (denied) while the operator switches windows. Under GOVERNANCE §5.4 as amended the app may answer, so the extra hop buys nothing.

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | two new grants on the existing app socket (`answer`, `control`), each a short list of `app.*` methods in the gate file, each method calling the same engine path as its console twin; the app claims spec 136's driver seat on its own connection | the criteria of section 5; the gate-file test |
| B | constraint removed: "the app never holds a console token" (spec 120 §1.1) | give a paired app a console token and let it call every console method | a test that the app reaches every console method; rejected: the token is a bearer secret held in the webview's process, every future console method would reach the app unreviewed, and revocation would no longer be per key |
| C | inversion: the app as a local relay | the daemon sends cards to the app as a relay channel and takes `approval.relay_resolve` back | rejected: a relay answer is narrower by design (GOVERNANCE §5.10: no Red without the authenticator code, no merge, no withheld card), the opposite of what §5.4 now allows a local app |

Chosen: A. It is spec 120 §5's widening rule as written ("one grant at a time"), each method is listed and tested, and the engine path for each act is the one the console already uses. Flagged by the guard: none.

## 2. Design

### 2.1 Grants

Two grants join `app_grants.toml` and `delphi_core::app_keys::GRANTS` (spec 120 §4, §5):

| Grant | Methods | Engine path reused |
| :-- | :-- | :-- |
| `answer` | `app.approval_resolve` | `Broker::resolve_bound` (137 K) |
| `control` | `app.task_cancel`, `app.daemon_stop`, `app.task_submit`, `app.seat_release` | `EngineService::task_cancel`, the server's `daemon.shutdown`, `EngineService::task_submit`, spec 136's seat |

1. **Pairing from a terminal gives both** (OD-1, decided). A key paired by `delphi app` (spec 120 §2) gets `answer` and `control` with `read` and `request`: pairing locally is the operator, so under 137 §2 a separate grant step is friction without security. A key paired by code (spec 120 §13.1) keeps `read` only, and a key paired before this spec gains nothing by an upgrade (spec 120 §5 item 2); the operator gives either grant to such a key once per home with `delphi app grant <name> answer` and `delphi app grant <name> control`, and takes one away with `--remove`. One home's key works at every daemon of the home (136 S3), so one grant covers every workspace.
2. Each method takes ids and the operator's typed text only (spec 120 §4.2 rule 1). The daemon looks up what an id refers to.
3. Each call writes an event: the engine's own event for the act (`approval.resolved`, `task.cancelled`, `task.created`) with `by: "app:<key name>"`, and `app.request` (key name, method, ids, outcome; never text) as spec 120 §4.2 rule 4 does. `delphi app log` prints both.
4. `delphi app revoke` or taking a grant away applies at the next call, as today (spec 120 §3 item 5; 136 S3's per-call read), and closes a connection that holds the driver seat, which frees the seat (136 §3.2 item 4).
5. **No rate limits** on `answer` or `control`. The console has none; under 137 §2 a limit on the operator's own answers is friction without security.

### 2.2 Answering a card (slices A1, A2)

**Daemon (A1).** `app.approval_resolve {approval_id, workspace, payload_blake3, decision, reason?}`:

1. Calls `Broker::resolve_bound(workspace, approval_id, payload_blake3, answer, "app:<key name>")`, the one check 137 K built. So an answer for an expired card, a card of another workspace, a changed action, or a card already answered (by any client) is refused, and exactly one answer commits.
2. **The same answers as the console**: `allow`, `allow_similar`, `allow_session`, `deny` with an optional reason of at most 500 characters (OD-2, decided). From the app, `allow_session` lasts for the daemon's current run and ends at `daemon.shutdown`. `allow_similar`'s pattern is built by the daemon, carried on the card, and shown on the card before the click; the app never sends a pattern (AC-4).
3. **The same cards as the console.** A Red card, a merge card (`merge_class::console_only`), an outbound card from a tainted span (spec 145), and a card whose details were withheld from the relay (103 §4.2) may all be answered from the app. The app is not a relay: it runs on this machine and is shown the card's full details (`approval.list` is in `read`, and the app scope is not masked as the relay scope is).
4. No seat is needed and no generation fences it (136 §3.2 item 11a). Fencing is about who drives; the card's own binding is about who may answer. 136/A1's F2 fencing does not apply to answers either: they are bound by 137 K instead.
5. The answer's `by` is `app:<key name>`, so the event log, the console and `delphi app log` say which client answered.

**App (A2).** A card view, reached from the needs-you row, the Work view (2.4) or the activity line of a waiting task:

1. **Built from daemon fields**: role, task, tier, tool, target, the exact arguments the hash covers, the deadline, the reason the card was raised, and for Allow similar the daemon-built pattern. Agent-written text (a summary, a command an agent composed) is shown as quoted plain text, never as markup. So that what is drawn is what the hash covers:
   - an argument field the hash covers is never shortened silently;
   - runs of whitespace and newlines are drawn visibly (`␠×N`, `⏎`);
   - a field cut for length shows its head, its tail and "N characters hidden", with "show all";
   - an agent-written summary sits under the daemon-built action and is labelled "agent's description".
2. **One click per answer**: Allow, Allow similar, Allow for this session and Deny (with an optional reason field), each wherever the console offers it (OD-2). No second dialog, for any tier (137 §2 item 3: friction is proportional to irreversibility, and the card itself is the confirmation).
3. **No answer by surprise.** The answer buttons ignore input for 500 ms after the card is first drawn and after its layout changes. A card never opens or reorders on its own; the operator opens it. Allow never has the keyboard focus by default (AC-5).
4. **Against an older daemon.** When the attached daemon does not offer `app.approval_resolve` (an unknown method), the card says the daemon must be updated to answer from the app, and shows no answer buttons.
5. The deadline is shown as a time ("expires 09:14"), and as a countdown only when motion is allowed (`prefers-reduced-motion` and `DELPHI_REDUCE_MOTION=1` show the time alone; 136 §3.6 item 6).
6. The outcome is shown from the reply: committed; refused, with the reason in words (expired, answered elsewhere and by whom, the action changed); or not connected.
7. **The webview is a boundary for every string the operator did not type**, in every view (cards, the Work view, the list, the composer's history). Such text comes from agents, pages or the daemon's records of them, which are not the operator (137 §2 item 5.2), and the webview can call the app's commands. So it never reaches the DOM as HTML, a link is never live inside it, bidirectional and control characters are shown escaped, and the content security policy (`app/src-tauri/tauri.conf.json`) keeps `default-src 'self'` with no inline script. The answer and control commands are exposed to the `main` window only (`app/src-tauri/capabilities/default.json`), and the composer (2.5) is never pre-filled from agent or page text (AC-5).

### 2.3 Stopping work (slice C1; the buttons in L1 and W1)

1. `app.task_cancel {task_id}` or `{all: true}`: the same call as the console's `task.cancel`, for one task or every task running in the attached workspace. It needs no seat: stopping work is never fenced, so a displaced or read-only-minded operator can always stop a runaway task.
2. `app.daemon_stop {}`: the daemon shuts down as `delphi daemon stop` makes it (`daemon.shutdown`); nothing more, nothing less. Cards still open are ended as the shutdown ends them today.
3. **In the app:** Stop on a running task's row and Stop all in the Work view (built in L1, with the view); Stop workspace on a running workspace's card in the list (136 §3.6; built in W1, beside Start). C1 builds the daemon methods and the bridge call only. Stop on a task and Stop workspace are one click and never confirm. Only Stop all confirms, with one button that names how many tasks are running, and only when any are (OD-7, decided).
4. A cancelled task keeps its inputs' taint if it is resumed later (137 AC-17, unchanged).

### 2.4 Live status (slice L1)

1. **The Work view** (a new screen): every task of the attached workspace's open mission with role, state (queued, running, waiting on a card, blocked, done, failed, cancelled), elapsed time, tokens, and for a waiting task a link to its card. Built from `observe.state` and the event stream, both already in `read`. A field the view needs that `observe.state` lacks is added to `observe.state` as a read; no acting method.
2. **Rebuilt on resync.** On every reconnect, `delphi://resync` (`app/src-tauri/src/lib.rs`) and window focus, the view is rebuilt from `observe.state` and `approval.list`, never from the old event fold alone. A task the daemon reports ended is never shown as running.
3. **Needs-you across workspaces with the list closed** (136 §3.7 item 4): the title row shows the total of waiting cards in every running workspace of the home, refreshed while the window is open (every 30 s, and on focus), within spec 130's and 136 §3.4's limits. A workspace past the summary limit, or one that did not answer, counts as `not checked`, never as 0 (136 §3.4 item 6).
4. Activity in the view obeys reduce motion: no spinner, no pulsing state, no animated counters under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`.
5. How the window learns of a new card while hidden, minimized or on another Space is spike X1's question (section 6). Its answer decides whether item 2's focus refresh is enough or the bridge must also poll.

### 2.5 Driving: the app holds the driver seat (slices D1, D2)

Spec 136 §3.2 keeps one driver seat per workspace, held by a console instance plus a generation (136 OD-6, OD-7 as answered: 137 D12). This spec lets the app hold the same seat under the same rules (136 §3.2 item 12 says what they are: coordination, not a boundary).

**Daemon (D1).**

1. `app.hello` on the app socket gains the optional `driver` object of 136 §3.2 item 2, minus `tty`. Its `instance` is a random id the app makes once per process, never derived from the key or its name, so two processes holding the same key are two holders (AC-10). The daemon records the holder as `app:<key name>` in the seat's `tty` field (cut to 32 characters). Admission is the same function and table as the console's (136 §3.2 item 3) and uses 136/A1's reclaim rows (F1); the app's one connection binds the `command` role, and the seat is freed when it closes (136 §3.2 item 4).
2. A claim needs the `control` grant; there is no separate `drive` grant (OD-3, decided). A `hello` carrying `driver` (or `take`) from a key without `control` is refused `driver_not_allowed`; the same key without `driver` is admitted as a reader, as a console `hello` without `driver` is. This amends 136/A1 F3 and AC-20(a), which refuse `driver` on the app socket: it is honoured there for a key holding `control`.
3. The app sends `driver` only on the operator's action in D2 (OD-6), never when it opens. A reconnect may reclaim the seat (136/A1's reclaim rows) only within the reconnect time; after the app sleeps, is suspended or restarts, it sends no `driver` until the operator sends a turn. `take` from the app is allowed only from the app's explicit "Take over" button (D2), never on a reconnect (136 §3.2 item 5). A console's `--take` takes the seat from the app the same way, and the app's connection is closed and refused on reconnect with `driver_seat_held`, naming the console's terminal.
4. A console refused because the app holds the seat prints: `The desktop app (app-7f3k2q) is driving "research" (since 09:14). Use the app, or take it over here with: delphi --workspace research --take.` with 136 §3.3 item 4's selector.
5. `app.task_submit {target, prompt}`: the console's `task.submit` path, with its checks (an interactive role, not quarantined, 1 to 20,000 characters), **fenced at commit** by the seat's generation (136 §3.2 item 6): its generation compare and its commit share 136/A1's F2 critical section, and `app.task_submit` is on 136/A1 §12.2's seat-required list. Without the seat it is refused with `driver_seat_held` or `driver_seat_lost`. The prompt is the operator's typed text, with the same provenance as a console prompt.
6. `app.seat_release {}` frees the seat without closing the app's connection, so a console can attach without `--take`.
7. Nothing else becomes reachable by holding the seat. `ratify.apply`, `settings.set`, `budget.set`, `permissions.set` and `mission.rewind` stay console methods; a test asserts the app socket refuses them with and without the seat (AC-12).

**App (D2).**

1. A composer under the Work view: choose a role (the interactive roles the daemon lists), type, send. The app claims the seat only on the operator's action: typing in the composer, or pressing "Drive here" (OD-6, decided). It never claims on opening the app or the Work view, so it does not fight a console the operator already uses. The composer is never pre-filled from agent or page text. It keeps the seat until the app quits or the operator releases it (`app.seat_release`). The turn's output streams into the Work view from events the app already reads.
2. When a console holds the seat, the composer says so (holder and since, from the refusal) and offers "Take over", which sends `take` once.
3. When the seat is lost (a console took it), the composer is disabled with one line naming the console's terminal, and a "Take over" button.
4. Stop on the running turn is `app.task_cancel` (2.3).

### 2.6 Starting a workspace (slice W1)

Spec 136 moved `launch` here (136 §5's "moved out" list). Under 137 §2 the plan's signed launch challenge and `launch` grant are dropped: there is no running daemon to check a grant, and starting a daemon is what the operator's own reach can already do from a terminal.

1. A `not running` card in the list (136 §3.6 item 2) gains **Start**. It runs the installed `delphi` (the canonical path the app already resolves for `delphi daemon where`) with `daemon start --workspace <name>` and `--home <home>` when the home is not the default: an argument vector built by the selector function of 136 §3.3 item 4, never a shell line.
2. This is a new process-start site in `app/src-tauri/`, listed in `crates/delphi/tests/spawn_sites.toml` with this clause named (136 §3.8). Nothing else may start it.
3. The child gets what 137 §4.1 item 6 says a start with no terminal gets; the app adds nothing to its environment, and in particular no app key, key path or key material (AC-13). 137's starter does the rest: the service-manager backend, the attempt, readiness, rollback.
4. The card shows `starting` until the presence file is ready, then attaches as a pick in the list does. A refused or failed start shows the starter's own message (136 §3.1 item 4's paragraph, or the rollback reason and log path).
5. The button shows on the card of any paired workspace with no running daemon (OD-5, decided): any workspace of a home the app holds a paired key for. No grant is checked, since no daemon is running to check one and starting a daemon is within the operator's own reach (137 §2). A workspace of a home with no paired key keeps 136's copy button.

### 2.7 Friction counts (part of slice A1)

1. `delphi app log --stats [--days N]` prints, per day, from the workspace's event log only: cards raised by tier; answered, by channel (`console`, `app`, `relay`, an authorization); denied on timeout; median and 90th-percentile time to answer by channel; refused answers by reason (expired, answered elsewhere, changed action).
2. No new storage and no card text: it reads `approval.requested` and `approval.resolved` events already written. No network.
3. It is the measure 137 §10 names ("the cost of the posture is not measured"): cards that time out unanswered are the friction that matters, and the app's share of answers shows whether it is the interface in use.

## 3. Authority

What changes:

- **A paired key holding `answer` answers cards**, any card the console may answer (GOVERNANCE §5.4 as amended allows it). Spec 120 §4.2 rule 2 and AC-8 are amended for such keys only; for every other key they stand.
- **A paired key holding `control` cancels tasks, stops a daemon, holds the driver seat and sends turns.** Pairing by `delphi app` gives `answer` and `control` (OD-1). Starting a daemon from the app adds one spawn site, shown for any paired workspace with no running daemon (OD-5).

How each limit is classed under 137 §2:

| Check | Faces | Class | Test |
| :-- | :-- | :-- | :-- |
| the key's grants on the app socket | a process with the operator's reach, which can read `<home>/app/key.json` (spec 120 §12) | a confirmation: it stops an unpaired or under-granted copy of the app acting by mistake, not a process of the operator's | AC-2, AC-7 |
| the same grants, `delphi app grant`, pairing, the key file | an agent with only Delphi's tools, or a seat inside Delphi's sandbox | **a broker boundary**, kept: no Delphi tool, bridge method or token reaches an `app.*` acting method, grants itself one, issues a pairing ticket, completes a pairing, connects to the app socket, or reads the key file | AC-6 |
| the answer's binding (workspace, card, action hash, expiry, one commit) | every client | kept as built by 137 K; the app's answers go through the same function | AC-3 |
| card text rendered in the webview | agent-written text, which is not the operator | **a boundary**: agent text cannot become markup, a live link or a call to the app's commands | AC-5 |
| the app socket's file mode and peer user id | other OS users | **a boundary**, unchanged (spec 120 §8) | spec 120's tests |
| the driver seat | consoles and the app | coordination, not a boundary (136 §3.2 item 12) | AC-10 |
| Start's spawn site | the gate file | a review rule on the code: only the listed clause may start a process | AC-13 |

What it may never do:

1. Raise taint. Answering a card never raises the taint of the inputs behind it, and a cancelled task resumed later keeps its inputs' lowest taint (137 AC-17; AC-6 here repeats it for the app's path).
2. Reach the console's other methods. Holding the seat or both grants gives no `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, pairing or grant method (AC-12).
3. Answer from off the machine. The app socket is a Unix socket checked by peer user id; this spec adds no listener and no forwarding. An answer given in the app through screen sharing or remote desktop is a local answer, as one from a console over SSH is (OD-4, decided): Delphi cannot detect it, and under 137 §2 it does not pretend to.
4. Turn a host's or a seat's text into an answer or a turn. The app sends ids and the operator's typed text only.

**A stolen key file with both grants** can do what the operator's terminal can do with the console's answers: approve pending cards, start and stop work. That is the reach any process running as the operator already has (§5.13), and `delphi app revoke` ends it at the next call on every daemon of the home. So that the key does not travel by accident, `<home>/app/key.json` is excluded from `delphi debug bundle`, `/export all` and bundle export (tested in A1, AC-6).

**Gate paths.** A1 and C1 change `app_grants.toml`; W1 changes `spawn_sites.toml`. Each is merged by the operator at a terminal (spec 094), one slice per pull request.

## 4. Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| S0 | (the spec) | this file, `compiled/`, tracker | (docs) | — | none | the operator's approval |
| X | AC-1 | section 6 of this file; a throwaway probe under `scratch/` (not merged) | (docs) | 3-5 | S0 | none |
| A1 | AC-2, AC-3, AC-4, AC-6, AC-14, AC-15 | `crates/delphi-core/src/app_keys.rs`, `crates/delphi-core/src/server.rs` (`app_request` routing), `crates/delphi-engine/src/service.rs` (`app.approval_resolve`), `crates/delphi/tests/app_grants.toml`, `crates/delphi/tests/app_grants.rs`, `crates/delphi/src/main.rs` (`app log --stats`, `CMDS`; `key.json` left out of `debug bundle`, `/export all` and bundle export), `docs/reference/` regenerated | 280-330 | 8-10 | S0 | gate file: the operator merges |
| A2 | AC-5, AC-9 (cards) | `app/src/screens/Card.tsx` (new), `app/src/view.ts`, `app/src/types.ts`, `app/src/requests.ts`, `app/src-tauri/src/ask.rs`, `app/src-tauri/src/lib.rs`, `app/src-tauri/capabilities/default.json` (checked), `app/test/` | 300-350 | 7-9 | A1 (and L1, if X1's kill criterion fires) | X1's result written |
| C1 | AC-7 (daemon), AC-15 (control) | `app_keys.rs`, `server.rs`, `service.rs` (`app.task_cancel`, `app.daemon_stop`), `app_grants.toml`, `app_grants.rs`, `ask.rs` (the daemon methods and the bridge call only; no buttons) | 150-200 | 3-5 | S0 | gate file: the operator merges |
| L1 | AC-7 (Stop, Stop all), AC-8, AC-9 (status) | `app/src/screens/Work.tsx` (new, with Stop and Stop all), `app/src/work.ts` (new), `app/src/view.ts`, `app/src-tauri/src/bridge.rs` (refresh on focus and resync; needs-you summaries), `app/src-tauri/src/locate.rs`, `crates/delphi-engine/src/service.rs` (`observe.state` fields, read only), `app/test/` | 300-350 | 6-9 | X1, C1 | X1's result written |
| D1 | AC-10, AC-11, AC-12 | `crates/delphi-core/src/server.rs` (`driver` on `app.hello`, the shared admission function), `crates/delphi-core/src/presence.rs` (the refusal's words), `service.rs` (`app.task_submit`, `app.seat_release`), `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `crates/delphi-engine/tests/daemon.rs` | 280-330 | 9-11 | C1 | 136 S2 merged, with 136/A1 merged; gate file |
| D2 | AC-10 (app side), AC-11 (app side) | `app/src/screens/Work.tsx` (composer), `app/src/work.ts`, `app/src-tauri/src/bridge.rs` (the claim with a per-process instance id, `take` once), `ask.rs`, `app/test/` | 200-250 | 4-6 | D1, L1 | none |
| W1 | AC-7 (Stop workspace), AC-13 | `app/src-tauri/src/lib.rs` and a new `app/src-tauri/src/start.rs` (the spawn site), `crates/delphi/tests/spawn_sites.toml`, `app/src/screens/Start.tsx` (Start and Stop workspace on the cards), `app/test/` | 180-280 | 5-7 | C1 | 137 S2a, then 137 S2b, merged (136 S5 is merged, #963); gate file |
| | **Total** | | | **45-62, plus about 1 h per red-team read** | | |

Eight build slices, at the limit of spec 133 §2.3's guidance. Each closes its criteria with tests and fits one pull request. Order: A1 and C1 start after S0 and do not wait on X; X1 runs beside them, and its result decides A2 and L1, which start only once it is written; A2 after A1; L1 after C1. **Cut 1** (A1, A2): the app answers cards. **Cut 2** (C1, L1): it stops work and shows it. D1 and D2 follow 136 S2 with 136/A1; W1 follows 137 S2a and S2b.

Every slice's pull request carries spec 133 §2.1's table of criteria, tests and results. A1 and D1 each get a red-team read of the diff before merge (about 1 h each, outside the slice hours), as spec 120 §9 asked of its grant slices, with the fixtures named in section 5: a page or card whose text tries to become an answer, an agent span calling `app.*` methods, a replayed answer, a second app process with the same key. C1 repeats A1's grant pattern for two methods and gets no separate read.

## 5. Acceptance criteria

1. **AC-1 (spike X):** section 6 holds X1's result, measured on macOS (and on Linux where a machine is available, else marked not run), with its kill criterion applied, before L1 or A2 starts; X2 is run under 138b.
2. **AC-2 (grant):** `app.approval_resolve` is listed only under `answer`, in `GRANTS` and in `app_grants.toml`; pairing by `delphi app` gives `answer` and `control` with `read` and `request`, and pairing by code gives `read` only; a key without `answer` is refused; a key that gains it by `delphi app grant` can call it at the next call, at every daemon of the home; an upgrade gives no key the grant.
3. **AC-3 (binding):** an app answer is refused when the card has expired, was already answered (by the console, the relay or the app), belongs to another workspace, or when its action changed (another hash); of a console answer and an app answer sent at once, exactly one commits; the committed answer's `by` is `app:<key name>`.
4. **AC-4 (same answers as the console):** from the app, a Red card, a merge card, a tainted outbound card and a card withheld from the relay can each be allowed and denied; `allow_similar` and `allow_session` behave as the console's (OD-2); an app `allow_session` ends at `daemon.shutdown` and does not hold in the daemon's next run; `allow_similar` uses the pattern the daemon built and the card showed, and the call carries no pattern; `approval.relay_resolve` is unchanged and still refuses each of those.
5. **AC-5 (text not typed by the operator is data):** every string not typed by the operator, in every view (card, Work view, list, composer history), that holds HTML, a script tag, a markdown or HTML link, a `javascript:` address, or bidirectional or control characters renders as inert text with the characters escaped; no click on it calls an app command; the content security policy has no `unsafe-inline` or `unsafe-eval` in `script-src` (or `default-src`) and no remote source; `app/src-tauri/capabilities/default.json` exposes the answer and control commands to the `main` window only; the composer is never pre-filled from agent or page text. On a card: a hashed argument field is never shortened silently; runs of whitespace and newlines are drawn as `␠×N` and `⏎`; a cut field shows its head, its tail and "N characters hidden"; an agent-written summary sits under the daemon-built action, labelled "agent's description". The answer buttons ignore input for 500 ms after the card is first drawn and after a layout change; a card never opens or reorders on its own; Allow is never focused by default. Against a daemon without `app.approval_resolve`, the card says the daemon must be updated and shows no answer buttons.
6. **AC-6 (the broker boundary):** an agent with only Delphi's tools cannot, through any Delphi tool, the bridge, the host socket or its token, call `app.approval_resolve`, `app.task_cancel`, `app.daemon_stop`, `app.task_submit` or `app.seat_release`, run `delphi app grant`, issue a pairing ticket, complete a pairing, `connect()` to the app socket, or read `<home>/app/key.json`; the last four are tested inside the real sandbox profile, not only through Delphi's tools; `key.json` is absent from `delphi debug bundle`, `/export all` and bundle export; an app answer to a card does not raise the taint of the inputs behind it.
7. **AC-7 (stop):** `app.task_cancel` with a task id cancels that task and writes `task.cancelled` with `by: app:<key name>`; with `all` it cancels every running task of the attached workspace; a task id unknown to this daemon is refused; `app.daemon_stop` stops the daemon as `delphi daemon stop` does; neither needs the seat, and both are refused to a key without `control`. In the app, Stop all asks for one confirmation naming the running count, only when any task is running; Stop on a task and Stop workspace never confirm.
8. **AC-8 (live status):** the Work view lists every task with role, state, elapsed time, tokens and its waiting card; after a reconnect, a resync or a focus it is rebuilt from `observe.state` and `approval.list`, and a task the daemon reports ended is never shown as running; the title row's needs-you total counts every running workspace of the home (the total across workspaces), and one not summarized shows `not checked`, never 0.
9. **AC-9 (reduce motion):** under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, the card's deadline is a static time, the Work view shows no spinner or animation, and nothing in the title row animates.
10. **AC-10 (the seat):** the app claims the seat with `driver` on `app.hello` through the same admission function as the console, with a random instance id made per process; a second app process using the same key is a different holder and is refused (or takes only by "Take over") as a second console would be; a console started while the app holds the seat is refused with section 2.5 item 4's words and exit code 4; the app sends no `driver` on opening or on a reconnect before the operator types in the composer or presses "Drive here"; a console's `--take` takes it from the app, whose next `app.task_submit` (queued before the take) is refused with `driver_seat_lost`; of a console `--take` and an app `app.task_submit` racing, the submit commits only under the generation it was sent with; the app's "Take over" sends `take` once and a reconnect never does; a reconnect reclaims only within the reconnect time, and after the app sleeps or restarts it sends no `driver` until the operator sends a turn; a `hello` with `driver` from a key without `control` is refused `driver_not_allowed`; `app.seat_release` frees the seat; `delphi app revoke` closes a connection holding the seat and the seat is free afterwards.
11. **AC-11 (send a turn):** `app.task_submit` with the seat starts the same task as the console's `task.submit` with the same checks (interactive role, quarantine, 1 to 20,000 characters), with `by: app:<key name>`; without the seat it is refused; it takes no parameter but `target` and `prompt`.
12. **AC-12 (nothing else):** with both grants and the seat, the app socket refuses `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, `approval.resolve`, `task.submit`, every `APP_ADMIN_METHODS` entry and `auth.issue`.
13. **AC-13 (start):** Start runs the installed `delphi` with exactly `daemon start --workspace <name>` (plus `--home <home>` when not the default), from the one site listed in `spawn_sites.toml`, with no shell; shell-hostile names (spaces, quotes, `$`, a leading `-`) reach the starter as single arguments; a refused start shows the starter's message; the button shows on every paired workspace with no running daemon, whatever the key's grants, and is absent on a running one and on a workspace of a home with no paired key.
14. **AC-14 (friction counts):** `delphi app log --stats` over a fixture event log prints the counts and times of section 2.7 per channel and tier, reads no file but the event log, and prints no card text.
15. **AC-15 (record):** every `answer` and `control` call writes `app.request` with the key's name, method, ids and outcome and no text; `delphi app log` prints it.

## 6. Observed premises and spikes

**Read from the code on main (23c56d50), not run:**

| # | Premise | Where |
| :-- | :-- | :-- |
| P1 | `approval.resolve` needs the console scope and calls `Broker::resolve_bound` with workspace, id, hash and answer | `crates/delphi-engine/src/service.rs` (`approval_resolve`) |
| P2 | `task.cancel` and `task.submit` need the console scope; cancel takes one task id or all running | `service.rs` (`task_cancel`, `task_submit`) |
| P3 | the app socket routes a keyed call through `app_request`, refusing methods outside the key's grants; four grants exist | `crates/delphi-core/src/server.rs`; `crates/delphi/tests/app_grants.toml` |
| P4 | the bridge forwards daemon events to the window in batches on `delphi://events`, with `delphi://resync` and `delphi://conn` | `app/src-tauri/src/lib.rs` |
| P5 | the window's content security policy is `default-src 'self'`, styles inline only, no remote source | `app/src-tauri/tauri.conf.json` |
| P6 | the app already shows waiting cards (role, summary, since) from `observe.state` | `app/src/view.ts`, `app/src/types.ts` |

**Spike X (slice X, 3-5 h), before L1 and A2.** X1's result is written here, with the kill criterion applied, in the pull request that records it. A1 and C1 do not wait on it.

- **X1: the event channel with a hidden window.** On macOS (and Linux, WebKitGTK, where available): the time from a daemon `approval.requested` to the card drawn in the window, with the window visible, hidden, minimized, on another Space, and after 10 minutes idle (App Nap and WebKit timer throttling); whether a burst of 1,000 events loses any without a `delphi://resync`; the round trip of an `invoke` that answers a card. **Kill criterion:** if the 95th percentile exceeds 2 seconds in any hidden state, L1 adds a bridge-side refresh of `approval.list` on a timer while hidden (and the spec says so); if any event is lost without a resync, that is a bridge defect fixed in L1, and A2 then depends on L1.
- **X2 (OS notifications from the unsigned app) moved to spec 138b** (section 10), with its kill criterion: no notification code ships in 138a, so its result decides nothing here.

## 7. Verification plan

| Criterion | Test or check |
| :-- | :-- |
| AC-1 | section 6 read in X's pull request (X1 only); the tracker row for X names the machine and date |
| AC-2 | `crates/delphi/tests/app_grants.rs` (the table equals the file); `delphi_core::app_keys::tests::spec_138a_ac_2_terminal_pairing_gives_answer_and_control_and_code_pairing_does_not`; `crates/delphi-engine/tests/daemon.rs::spec_138a_ac_2_a_granted_key_answers_at_a_second_daemon_of_the_home` |
| AC-3 | `service::tests::spec_138a_ac_3_an_app_answer_is_bound_like_a_console_answer` (expired, other workspace, changed hash, already answered); `service::tests::spec_138a_ac_3_of_a_console_and_an_app_answer_exactly_one_commits` (concurrent, 20 rounds) |
| AC-4 | `service::tests::spec_138a_ac_4_the_app_answers_red_merge_tainted_and_withheld_cards`; `service::tests::spec_138a_ac_4_app_allow_session_ends_at_shutdown`; `service::tests::spec_138a_ac_4_allow_similar_uses_the_daemon_built_pattern_shown_on_the_card`; `service::tests::a_relay_can_approve_amber_deny_anything_and_never_approve_red` (existing, unchanged) |
| AC-5 | `app/test/card.test.ts::spec 138a AC-5 hostile card text renders inert`; `app/test/work.test.ts::spec 138a AC-5 text not typed by the operator renders inert in every view`; `app/test/card.test.ts::spec 138a AC-5 hashed fields are drawn whole, whitespace visible, cuts show head tail and count`; `app/test/card.test.ts::spec 138a AC-5 buttons ignore input for 500 ms after draw and layout change, and Allow is not focused`; `app/test/card.test.ts::spec 138a AC-5 an older daemon shows update needed and no buttons`; `app/src-tauri` tests `spec_138a_ac_5_the_csp_allows_no_inline_or_remote_script` and `spec_138a_ac_5_answer_and_control_commands_reach_the_main_window_only` (reads `capabilities/default.json`) |
| AC-6 | `crates/delphi-engine/tests/daemon.rs::spec_138a_ac_6_an_agent_with_only_delphi_tools_reaches_no_app_method` (host socket, bridge token, MCP tools); `daemon.rs::spec_138a_ac_6_inside_the_sandbox_profile_no_pairing_and_no_app_socket_connect` (run under the real sandbox profile); `crates/delphi/tests/debug_bundle.rs::spec_138a_ac_6_the_app_key_is_never_exported` (`debug bundle`, `/export all`, bundle export); `service::tests::spec_138a_ac_6_an_app_answer_does_not_raise_input_taint` |
| AC-7 | `service::tests::spec_138a_ac_7_app_task_cancel_one_and_all`; `daemon.rs::spec_138a_ac_7_app_daemon_stop_stops_like_the_cli`; `app_keys::tests::spec_138a_ac_7_control_is_needed`; `app/test/work.test.ts::spec 138a AC-7 Stop all confirms with the running count only when any run, other Stops never confirm` (L1, and W1 for Stop workspace) |
| AC-8 | `app/test/work.test.ts::spec 138a AC-8 the view is rebuilt on resync and never shows an ended task running`; `app/test/work.test.ts::spec 138a AC-8 total across workspaces`; `app/src-tauri` `locate` test `spec_138a_ac_8_an_unsummarized_workspace_is_not_checked` |
| AC-9 | `app/test/motion.test.ts::spec 138a AC-9` (card, Work view, title row under reduced motion) |
| AC-10 | `daemon.rs::spec_138a_ac_10_the_app_holds_the_seat_and_a_console_is_refused`, `…_a_console_take_fences_the_apps_queued_submit`, `…_a_key_without_control_does_not_drive`, `…_seat_release_frees_the_seat`, `…_a_second_process_with_the_same_key_is_another_holder`, `…_no_reclaim_after_sleep_or_restart`, `…_revoke_frees_the_seat`; `daemon.rs::spec_138a_ac_10_app_submit_fenced_across_take` (100 runs); `crates/delphi/tests/e2e.rs::spec_138a_ac_10_console_refused_while_app_drives` (pty) for the console's words and exit code 4; `app/test/work.test.ts` for "Take over" sending `take` once and for no claim before the operator types or presses "Drive here" |
| AC-11 | `service::tests::spec_138a_ac_11_app_task_submit_has_the_console_checks_and_is_fenced` |
| AC-12 | `daemon.rs::spec_138a_ac_12_the_seat_and_both_grants_reach_no_console_method` |
| AC-13 | `crates/delphi/tests/spawn_sites.rs` (the listed clause); `app/src-tauri` `start` test `spec_138a_ac_13_start_passes_hostile_names_as_single_arguments`; one live start on macOS, recorded in W1's tracker row |
| AC-14 | `crates/delphi/tests/app_log.rs::spec_138a_ac_14_stats_from_a_fixture_event_log` |
| AC-15 | `service::tests::spec_138a_ac_15_every_app_act_writes_app_request_without_text` |
| Live | after Cut 2: pair with `delphi app` (which gives `answer` and `control`), answer a real Red card from the app, cancel a running task, stop and start a workspace; recorded in L1's tracker row |
| Gates | `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo run -q --locked -p delphi -- lint --repo .`, the app's `npm test` and `cargo test` in `app/src-tauri` |

## 8. What is not verified

1. **X1** (section 6): how fast the hidden window learns of a card. X2 (notifications from the unsigned app) is 138b's.
2. **That the app becomes the interface in use.** Section 2.7's counts measure it after release; nothing measures it before.
3. **The fields `observe.state` carries for the Work view** were read from the app's types, not checked against every task state; L1 adds what is missing as a read.
4. **That `daemon.shutdown` ends open cards as a denial.** This spec relies on whatever it does today and says so (2.3 item 2); A1's builder confirms it in a test and writes the answer into C1's tracker row.
5. **Screen-sharing input** to the app cannot be told from local input; it is a local answer (OD-4, decided), as a console over SSH is.
6. **The hour ranges** are guesses for a builder who knows the code, not measurements.

## 9. Decisions for the operator

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | Should pairing from a terminal (`delphi app`) give `answer` and `control` by default, or should the operator grant them once with `delphi app grant`? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** pairing from a terminal (`delphi app`) gives `answer` and `control` by default. Pairing locally is the operator, so under parity a separate grant step is friction. Pairing by code keeps `read`; `delphi app grant` gives either grant to such a key or to one paired before this spec (§2.1 item 1). The draft had recommended a separate `delphi app grant` step. | proposed: yes | A1, C1 |
| OD-2 | Should the app offer every console answer (allow, allow similar, allow for the session, deny) or only allow and deny? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** every answer the console offers: allow, allow similar, allow for the session, deny. §5.4 lets the app answer what the console answers, and the engine path is the same (§2.2). | proposed: yes | A1, A2 |
| OD-3 | One `control` grant for cancel, stop, drive and start, or a separate `drive` grant for the seat and `app.task_submit`? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** one `control` grant, with no separate `drive` grant. The four are one power (running work), and a second grant is a second command for the operator with no gain under 137 §2 (§2.1, §2.5). | proposed: no (a protocol and gate-file shape) | C1, D1 |
| OD-4 | Is an answer given in the app through a screen-sharing or remote-desktop session a local answer, or a relay answer under §5.10? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** a LOCAL answer. It cannot be detected, and parity says don't pretend: the client runs on this machine, as a console over SSH does (§3, §8). | proposed: yes | none |
| OD-5 | What shows the Start button, given there is no running daemon to check a grant? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** the Start button shows for any paired workspace with no running daemon (§2.6 item 5). The draft had recommended showing it only for a key that held `control` at its last connection. | proposed: yes | W1 |
| OD-6 | When does the app claim the driver seat? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** only on the operator's action: typing in the composer or pressing "Drive here", never on open, so it doesn't fight the console. It keeps the seat until the app quits or the operator releases it (§2.5). | proposed: yes | D1, D2 |
| OD-7 | Should Stop workspace and Stop all confirm? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** only "Stop all" confirms (one button naming how many tasks are running, and only when any are); stopping one workspace, or one task, does not (§2.3 item 3). The draft had recommended confirming Stop workspace too. | proposed: yes | C1 |
| OD-8 | Approve this spec? | Open: approval pending the operator: waive §11's Council, or hold one. The architect and red-team seat reviews are folded in (section 11). | — | every slice but X's probe |

## 10. Deferred to spec 138b

Spec 138b (about 45-65 hours, written after 138a's Cut 2 and at least two weeks of section 2.7's counts) holds the richer controls. None is built or approved by this spec.

| Item | From | Hours (guess) |
| :-- | :-- | --: |
| Spike X2, moved from 138a: OS notifications from the unsigned app. On macOS 26 with the ad-hoc-signed `Delphi.app` of the release: whether a notification (the Tauri notification plugin, in a scratch build only) can be posted, whether the permission prompt appears, whether the permission survives an app update (spec 120 §12 found the keychain does not survive one), and whether a click focuses the window; on Linux, whether `org.freedesktop.Notifications` answers. Kill criterion: if permission is lost at every update, the needs-you signal is the Dock badge and the window title, without notifications | 138a's draft spike X | 2-3 |
| Notifications for a waiting card and a Dock badge (the Tauri plugin amends spec 111 §2 and passes the dependency gate), shaped by X2's result | plan E9; 136 §3.7 item 4 | 6-9 |
| An activity feed of what agents did since the operator last looked, with one-click undo where an act has an undo | plan E1 | 8-12 |
| Batch answers: one tier, one origin, never Red, each item shown in daemon-built text | plan E2 | 5-7 |
| "What this will execute" preview on merge and run cards (daemon-built file lists and commands) | plan E4 | 5-7 |
| Settings from the app for a fixed list of keys that never widen authority (spec 120 §5's `settings` grant) | plan 4.4 | 6-8 |
| Curation and review in the app (spec 120 §5's `curate` and `review` grants; lesson accept and unteach with history) | plan 4.4; spec 120 §5 | 6-9 |
| The typed-lesson composer in the app (137 §5.2 trim 1 left it for 138a; moved here because it reverses 129 OD-8 and needs its own method) | 137 §5.2 | 3-4 |
| Per-project trust profiles and the merge classifier for one-click project merges, if section 2.7's counts show merge cards are the friction | plan 4.3, 4.7, E3 | 4-6 |
| **Subtotal** | | **45-65** |

Dropped rather than deferred, by spec 137: the action-class table, arming and its 8-hour rule, daemon dialogs and `delphi-dialog`, dialog pairing, Touch ID arming (plan E5), per-key accept caps, the panic button as a separate lockdown (`delphi app revoke` already ends a key everywhere).

## 11. Review

**Seat reviews, 2026-12-03:** architect (Claude seat with the architect pack) and red-team (Claude seat with the red-team pack); the Gemini seat was unavailable, so neither review is cross-family. Both are folded into this text:

- **Architect:** A1 and C1 depend on S0, not on X; X2 moved to 138b and X is 3-5 h (§4, §6, AC-1). C1 is the daemon methods and the bridge call only; Stop and Stop all are built in L1, Stop workspace in W1 (§2.3, §4). D1 waits on 136 S2 with 136/A1 merged, uses its reclaim rows (F1), shares F2's critical section for `app.task_submit`, which is on its seat-required list, and amends 136/A1 F3 and AC-20(a) and 136 §3.2 item 5 (header, §2.5). W1 waits on 137 S2a then S2b; 136 S5 is merged (#963). An older daemon shows "update needed" and no buttons (§2.2 item 4). Estimate 45-62 h plus about 1 h per red-team read, for A1 and D1 only (§4). Criteria: the seat clause moved from AC-15 to AC-10; Stop all's confirmation in AC-7; named tests for AC-8 and AC-10.
- **Red-team:** F1 a key without `control` sending `driver` is refused `driver_not_allowed` (§2.5 item 2). F2 the app's `driver.instance` is a random per-process id (§2.5 item 1, AC-10). F3 no pairing or app-socket connect from inside the sandbox, tested under the real profile (§3, AC-6). F4 what is drawn is what the hash covers (§2.2 A2 item 1, AC-5). F5 no answer by surprise (§2.2 A2 item 3, AC-5). F6 every string not typed by the operator, in every view; commands for the main window only; no pre-filled composer (§2.2 A2 item 7, AC-5). F7 `allow_session` ends at `daemon.shutdown`; `allow_similar`'s pattern is the daemon's, shown first (§2.2 item 2, AC-4). F8 reclaim only within the reconnect time; `key.json` never exported; no key in W1's child (§2.5 item 3, §3, §2.6 item 3). F9 136/A1's F2 fencing does not apply to answers (§2.2 item 4).

`reviewed_by` stays empty: these are seat reviews, not the review this section asks for.

**Still asked for before approval:** a Council or a witnessed Panel with Strategist and Red-Team seats (spec 133 §2.3 rule 5), on two questions: whether any check in section 3 is classed wrongly under 137 §2, and whether section 1's minimum is the right cut between 138a and 138b. Its record is committed under `missions/2026-11-22-app-control-plane/councils/` and cited in `reviewed_by`. The operator may waive it (OD-8).
